use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use findsyoujobs_store::StoreError;
use findsyoujobs_store::ops::{self, Claimed, End, State};
use serde_json::Value;
use tokio::task::{Id, JoinSet};

use super::kinds::OpCtx;
use super::lanes::Lane;
use super::{OperationId, Runner};
use crate::dispatch::Ctx;
use crate::error::CoreError;

type Outcome = Result<Value, CoreError>;

#[derive(Default)]
struct Runs {
    tasks: JoinSet<Outcome>,
    held: HashMap<Id, (OperationId, &'static str)>,
}

impl Runs {
    fn in_lane(&self, lane: &Lane) -> usize {
        self.held.values().filter(|run| run.1 == lane.name).count()
    }

    fn start(&mut self, ctx: Ctx, lane: &Lane, run: Claimed) {
        let id = run.id.clone();
        let task = self.tasks.spawn(async move {
            let spec = ctx.runner.kind(&run.kind)?;
            let ctx = OpCtx {
                id: run.id,
                kind: spec.name,
                core: ctx,
            };
            (spec.run)(ctx, run.input).await
        });
        self.held.insert(task.id(), (id, lane.name));
    }
}

/// Starts queued operations while their lanes have room, and keeps how each one ends. It looks at
/// the queue after each submit, each end and each wake of the computer, and never on a timer.
/// Only 1 loop runs in the app.
pub async fn dispatch_loop(ctx: Ctx) {
    let runner = Arc::clone(&ctx.runner);
    let mut runs = Runs::default();
    loop {
        let woken = ctx.clock.woken();
        for lane in runner.lanes {
            while runs.in_lane(lane) < lane.cap
                && let Some(run) = runner.claim(lane).await
            {
                runs.start(ctx.clone(), lane, run);
            }
        }
        tokio::select! {
            () = runner.news.wake.notified() => {}
            () = woken => {}
            Some(ended) = runs.tasks.join_next_with_id() => match ended {
                Ok((task, outcome)) => {
                    if let Some((id, _)) = runs.held.remove(&task)
                        && let Err(error) = runner.end(&id, State::Running, outcome).await
                    {
                        eprintln!("the store did not keep how operation {id} ended: {error}");
                    }
                }
                Err(error) => {
                    let run = runs.held.remove(&error.id());
                    eprintln!("the run {run:?} did not end: {error}");
                }
            },
        }
    }
}

impl Runner {
    async fn claim(&self, lane: &'static Lane) -> Option<Claimed> {
        loop {
            let picked = Arc::new(OnceLock::new());
            let claimed = {
                let (picked, priorities) = (Arc::clone(&picked), self.priorities.clone());
                let (clock, news) = (Arc::clone(&self.clock), Arc::clone(&self.news));
                self.store.write_then(
                    move |db| {
                        let Some(id) = ops::next(db, lane.name, &priorities)? else {
                            return Ok(None);
                        };
                        ops::claim(db, picked.get_or_init(|| id), clock.now()).map(Some)
                    },
                    move |claimed| {
                        if let Some(run) = claimed {
                            news.started(run);
                        }
                    },
                )
            };
            let error = match claimed.await {
                Ok(claimed) => return claimed,
                Err(error) => error,
            };
            eprintln!("the lane {} could not claim {picked:?}: {error}", lane.name);
            let ended = match picked.get() {
                Some(id) => self.end(id, State::Queued, Err(error.into())).await,
                None => return None,
            };
            if let Err(error) = ended {
                eprintln!("the store did not keep that the claim failed: {error}");
                return None;
            }
        }
    }

    async fn end(&self, id: &str, from: State, outcome: Outcome) -> Result<(), StoreError> {
        let (id, now_ms, running_ms) = (id.to_owned(), self.clock.now(), self.clock.running());
        let error_code = outcome.as_ref().err().map(CoreError::code);
        let end = match outcome {
            Ok(result) => End::Succeeded(result),
            Err(error) => End::Failed {
                code: error.code().to_string(),
                detail: error.detail().to_owned(),
            },
        };
        let news = Arc::clone(&self.news);
        self.store
            .write_then(
                move |db| ops::end(db, &id, from, &end, now_ms, running_ms),
                move |ended| news.ended(ended, error_code),
            )
            .await?;
        Ok(())
    }
}
