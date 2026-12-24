use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use findsyoujobs_store::StoreError;
use findsyoujobs_store::ops::{self, Claimed, End, State};
use serde_json::Value;
use tokio::task::{Id, JoinSet};
use tokio_util::sync::CancellationToken;

use super::kinds::OpCtx;
use super::lanes::Lane;
use super::{OperationId, Runner};
use crate::clock::{Deadline, TimedOut};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

/// How a run ended.
enum Outcome {
    Returned(Result<Value, CoreError>),
    /// With the code of a run that had to be dropped.
    Cancelled(Option<ErrorCode>),
}

#[derive(Default)]
struct Runs {
    tasks: JoinSet<Outcome>,
    held: HashMap<Id, (OperationId, &'static str)>,
}

impl Runs {
    fn in_lane(&self, lane: &Lane) -> usize {
        self.held.values().filter(|run| run.1 == lane.name).count()
    }

    fn start(&mut self, ctx: Ctx, lane: &Lane, run: Claimed, cancel: CancellationToken) {
        let id = run.id.clone();
        let task = self.tasks.spawn(run_or_cancel(ctx, run, cancel));
        self.held.insert(task.id(), (id, lane.name));
    }
}

/// Runs an operation to its end, or for 2 s after its cancel. A result or an error that comes after
/// the cancel is dropped, because the candidate no longer wants the run.
async fn run_or_cancel(core: Ctx, run: Claimed, cancel: CancellationToken) -> Outcome {
    let spec = match core.runner.kind(&run.kind) {
        Ok(spec) => spec,
        Err(unknown) => return Outcome::Returned(Err(unknown)),
    };
    let clock = Arc::clone(&core.clock);
    let ctx = OpCtx {
        id: run.id.clone(),
        kind: spec.name,
        cancel: cancel.clone(),
        core,
    };
    let mut work = (spec.run)(ctx, run.input);
    let returned = tokio::select! {
        returned = &mut work => Ok(returned),
        () = cancel.cancelled() => clock.within(Deadline::CANCEL_ABORT, work).await,
    };
    match returned {
        Ok(returned) if !cancel.is_cancelled() => Outcome::Returned(returned),
        Ok(_) => Outcome::Cancelled(None),
        Err(TimedOut) => {
            eprintln!(
                "the kind {} has a defect: its run {} went on for 2 s after its cancel",
                spec.name, run.id
            );
            Outcome::Cancelled(Some(ErrorCode::CancelForced))
        }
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
                && let Some((run, cancel)) = runner.claim(lane).await
            {
                runs.start(ctx.clone(), lane, run, cancel);
            }
        }
        tokio::select! {
            () = runner.news.wake.notified() => {}
            () = woken => {}
            Some(ended) = runs.tasks.join_next_with_id() => {
                let (task, outcome) = ended.unwrap_or_else(|panic| {
                    let panicked = CoreError::new(ErrorCode::RunPanicked, panic.to_string());
                    (panic.id(), Outcome::Returned(Err(panicked)))
                });
                if let Some((id, _)) = runs.held.remove(&task) {
                    runner.finish(&id, outcome).await;
                }
            }
        }
    }
}

impl Runner {
    async fn claim(&self, lane: &'static Lane) -> Option<(Claimed, CancellationToken)> {
        loop {
            let cancel = CancellationToken::new();
            let picked = Arc::new(OnceLock::new());
            let claimed = {
                let (picked, priorities) = (Arc::clone(&picked), self.priorities.clone());
                let (clock, news) = (Arc::clone(&self.clock), Arc::clone(&self.news));
                let cancel = cancel.clone();
                self.store.write_then(
                    move |db| {
                        let Some(id) = ops::next(db, lane.name, &priorities)? else {
                            return Ok(None);
                        };
                        ops::claim(db, picked.get_or_init(|| id), clock.now()).map(Some)
                    },
                    move |claimed| {
                        if let Some(run) = claimed {
                            news.started(run, cancel);
                        }
                    },
                )
            };
            let error = match claimed.await {
                Ok(claimed) => return claimed.map(|run| (run, cancel)),
                Err(error) => error,
            };
            eprintln!("the lane {} could not claim {picked:?}: {error}", lane.name);
            let ended = match picked.get() {
                Some(id) => {
                    let failed = Outcome::Returned(Err(error.into()));
                    self.end(id, State::Queued, failed).await
                }
                None => return None,
            };
            if let Err(error) = ended {
                eprintln!("the store did not keep that the claim failed: {error}");
                return None;
            }
        }
    }

    /// Keeps how a run ended. If the store refuses that end, the operation fails with the store's
    /// error. If it refuses that too, the row stays `running` until the next start.
    async fn finish(&self, id: &str, outcome: Outcome) {
        let Err(refused) = self.end(id, State::Running, outcome).await else {
            return;
        };
        eprintln!("the store did not keep how operation {id} ended: {refused}");
        let failed = Outcome::Returned(Err(refused.into()));
        if let Err(error) = self.end(id, State::Running, failed).await {
            eprintln!("the store did not keep that operation {id} failed: {error}");
        }
    }

    async fn end(&self, id: &str, from: State, outcome: Outcome) -> Result<(), StoreError> {
        let (id, now_ms, running_ms) = (id.to_owned(), self.clock.now(), self.clock.running());
        let (end, error_code) = match outcome {
            Outcome::Returned(Ok(result)) => (End::Succeeded(result), None),
            Outcome::Returned(Err(error)) => {
                let end = End::Failed {
                    code: error.code().to_string(),
                    detail: error.detail().to_owned(),
                };
                (end, Some(error.code()))
            }
            Outcome::Cancelled(forced) => {
                let code = forced.map(|code| code.to_string());
                (End::Cancelled { code }, forced)
            }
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
