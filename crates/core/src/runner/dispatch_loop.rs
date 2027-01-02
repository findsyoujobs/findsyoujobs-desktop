use std::collections::HashMap;
use std::pin::pin;
use std::sync::{Arc, OnceLock, Weak};

use findsyoujobs_store::StoreError;
use findsyoujobs_store::holds::{self, Hold, Reason};
use findsyoujobs_store::ops::{self, Claimed, End, State};
use futures_util::future::OptionFuture;
use serde_json::Value;
use tokio::task::{Id, JoinSet};
use tokio_util::sync::CancellationToken;

use super::kinds::{OpCtx, Parking, Place};
use super::lanes::{FORMS, Lane, SCORING};
use super::{OperationId, Runner, cancelled};
use crate::apply;
use crate::clock::{Deadline, TimedOut};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::llm::settings::scores_at_once;

/// Why a run left its lane.
enum Left {
    Ended(Outcome),
    /// It waits for this hold. The token says whether the user cancelled it meanwhile.
    Held(String, CancellationToken),
}

/// How a run ended.
enum Outcome {
    Returned(Result<Value, CoreError>),
    /// With the code of a run that had to be dropped.
    Cancelled(Option<ErrorCode>),
}

#[derive(Default)]
struct Runs {
    tasks: JoinSet<Left>,
    held: HashMap<Id, (OperationId, &'static str, Arc<Place>)>,
}

impl Runs {
    fn in_lane(&self, lane: &Lane) -> usize {
        self.held.values().filter(|run| run.1 == lane.name).count()
    }

    /// Whether the lane has room for 1 more run. A form waits until each other open one waits for the candidate.
    fn has_room(&self, lane: &Lane) -> bool {
        let mut own = self.held.values().filter(|run| run.1 == lane.name);
        self.in_lane(lane) < lane.cap && (lane.name != FORMS || own.all(|run| run.2.is_aside()))
    }

    fn start(&mut self, ctx: Ctx, lane: &Lane, run: Claimed, cancel: CancellationToken) {
        let (id, place) = (run.id.clone(), Arc::<Place>::default());
        let works = run_or_cancel(ctx, run, cancel, Arc::downgrade(&place));
        let task = self.tasks.spawn(works);
        self.held.insert(task.id(), (id, lane.name, place));
    }
}

/// Runs an operation to its end, or for 2 s after its cancel. A result or an error that comes after
/// the cancel is dropped, because the candidate no longer wants the run.
async fn run_or_cancel(
    core: Ctx,
    run: Claimed,
    cancel: CancellationToken,
    place: Weak<Place>,
) -> Left {
    if cancel.is_cancelled() {
        return Left::Ended(Outcome::Cancelled(None));
    }
    let spec = match core.runner.kind(&run.kind) {
        Ok(spec) => spec,
        Err(unknown) => return Left::Ended(Outcome::Returned(Err(unknown))),
    };
    let clock = Arc::clone(&core.clock);
    let parking = Parking::default();
    let ctx = OpCtx {
        id: run.id.clone(),
        kind: spec.name,
        cancel: cancel.clone(),
        parking: parking.clone(),
        place,
        core,
    };
    let mut work = (spec.run)(ctx, run.input);
    let returned = tokio::select! {
        returned = &mut work => Ok(returned),
        hold_id = parking.hold(), if !cancel.is_cancelled() => {
            return Left::Held(hold_id, cancel);
        }
        () = cancel.cancelled() => clock.within(Deadline::CANCEL_ABORT, work).await,
    };
    Left::Ended(match returned {
        Ok(returned) if !cancel.is_cancelled() => Outcome::Returned(returned),
        Ok(_) => Outcome::Cancelled(None),
        Err(TimedOut) => {
            eprintln!(
                "the kind {} has a defect: its run {} went on for 2 s after its cancel",
                spec.name, run.id
            );
            Outcome::Cancelled(Some(ErrorCode::CancelForced))
        }
    })
}

/// Starts queued operations while their lanes have room, and keeps how each one ends. It looks at
/// the queue after each submit, each end, each wake of the computer and the recorded end of a hold.
/// Only 1 loop runs in the app.
pub async fn dispatch_loop(ctx: Ctx) {
    let runner = Arc::clone(&ctx.runner);
    let clock = Arc::clone(&ctx.clock);
    let mut runs = Runs::default();
    let mut next: Option<Hold> = None;
    let mut its_end = None;
    let mut woken = pin!(clock.woken());
    loop {
        for lane in runner.lanes {
            while runs.has_room(lane)
                && let Some((run, cancel)) = runner.claim(lane, runs.in_lane(lane)).await
            {
                runs.start(ctx.clone(), lane, run, cancel);
            }
        }
        if let Some(ends_next) = runner.lapse().await {
            let when = |hold: &Option<Hold>| {
                let hold = hold.as_ref();
                hold.map(|hold| (hold.id.clone(), hold.until_at))
            };
            if when(&ends_next) != when(&next) {
                let due = ends_next.as_ref().and_then(Hold::due);
                its_end = due.map(|due| Box::pin(clock.until(due)));
                next = ends_next;
            }
        }
        tokio::select! {
            () = runner.news.wake.notified() => {}
            () = &mut woken => {
                woken.set(clock.woken());
                runner.end_waits(|hold| hold.reason == Reason::Network).await;
            }
            Some(()) = OptionFuture::from(its_end.as_mut()) => {
                its_end = None;
                if let Some(ended) = next.take() {
                    let is_it = move |hold: &Hold| {
                        hold.id == ended.id && hold.until_at == ended.until_at
                    };
                    runner.end_waits(is_it).await;
                }
            }
            Some(ended) = runs.tasks.join_next_with_id() => {
                let (task, left) = ended.unwrap_or_else(|panic| {
                    let panicked = CoreError::new(ErrorCode::RunPanicked, panic.to_string());
                    (panic.id(), Left::Ended(Outcome::Returned(Err(panicked))))
                });
                if let Some((id, ..)) = runs.held.remove(&task) {
                    runner.finish(&id, left).await;
                }
            }
        }
    }
}

impl Runner {
    /// Ends the holds whose time came, looks at the queue again for each run that this frees, and
    /// returns the hold that ends next. The outer `None` says that
    /// the store refused.
    async fn lapse(&self) -> Option<Option<Hold>> {
        let now_ms = self.clock.now();
        let lapse = move |db: &_| {
            let moved = holds::lapse(db, now_ms)?;
            Ok((holds::next_due(db, now_ms)?, moved))
        };
        let news = Arc::clone(&self.news);
        let lapsed = self
            .store
            .write_then(lapse, move |(_, moved)| news.moved(moved));
        lapsed
            .await
            .map(|(next, _)| next)
            .inspect_err(|error| eprintln!("the queue could not look at the holds: {error}"))
            .ok()
    }

    /// Makes the holds that `ends` picks due now. A wait that ended counts even when the user set
    /// the clock back meanwhile.
    async fn end_waits(&self, ends: impl Fn(&Hold) -> bool + Send + 'static) {
        let now_ms = self.clock.now();
        let end = move |db: &_| {
            let open = holds::open(db)?.into_iter();
            open.filter(|hold| !hold.is_due(now_ms) && ends(hold))
                .try_for_each(|hold| holds::end_wait(db, &hold.id, now_ms))
        };
        if let Err(error) = self.store.write(end).await {
            eprintln!("the store did not keep that a hold ended: {error}");
        }
    }

    /// Starts the operation that comes next in a lane where `running` go on.
    async fn claim(
        &self,
        lane: &'static Lane,
        running: usize,
    ) -> Option<(Claimed, CancellationToken)> {
        loop {
            let cancel = CancellationToken::new();
            let picked = Arc::new(OnceLock::new());
            let claimed = {
                let (picked, priorities) = (Arc::clone(&picked), self.priorities.clone());
                let (clock, news) = (Arc::clone(&self.clock), Arc::clone(&self.news));
                let cancel = cancel.clone();
                self.store.write_then(
                    move |db| {
                        if lane.name == SCORING && running >= scores_at_once(db)? {
                            return Ok(None);
                        }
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
    /// error, and one that the user stopped is cancelled again, because work that it queued would
    /// outlive a failure. If the store refuses that too, the row stays `running` until the next start,
    /// and a Stop stays in memory for the work that the store starts meanwhile.
    async fn finish(&self, id: &str, left: Left) {
        let stopped = match left {
            Left::Ended(Outcome::Cancelled(forced)) => Some(forced),
            Left::Ended(Outcome::Returned(_)) | Left::Held(..) => None,
        };
        let kept = match left {
            Left::Held(hold_id, cancel) => self.park(id, hold_id, &cancel).await,
            Left::Ended(outcome) => self.end(id, State::Running, outcome).await,
        };
        let Err(refused) = kept else {
            return;
        };
        eprintln!("the store did not keep how operation {id} ended: {refused}");
        let again = stopped.map_or_else(
            || Outcome::Returned(Err(refused.into())),
            Outcome::Cancelled,
        );
        if let Err(error) = self.end(id, State::Running, again).await {
            eprintln!("the store did not keep the end of operation {id} again: {error}");
        }
    }

    /// Frees the lane of a run and keeps what it waits for. A cancel that came before the row says
    /// `waiting` reached only the run, so it ends the operation here.
    async fn park(
        &self,
        id: &str,
        hold_id: String,
        cancel: &CancellationToken,
    ) -> Result<(), StoreError> {
        let (parked, news) = (id.to_owned(), Arc::clone(&self.news));
        let moved = self.store.write_then(
            move |db| holds::park(db, &parked, &hold_id),
            move |moved| news.ended(moved, None),
        );
        moved.await?;
        if cancel.is_cancelled()
            && let Err(refused) = self.end_what_waits(id).await
        {
            eprintln!("the store did not keep that the user stopped operation {id}: {refused}");
            self.end_what_waits(id).await?;
        }
        Ok(())
    }

    /// Keeps how an operation ended. A cancelled one ends in 1 write with the work that it queued.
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
                move |db| {
                    let waits = match end {
                        End::Cancelled { .. } => ops::not_started_of(db, &id)?,
                        End::Succeeded(_) | End::Failed { .. } => Vec::new(),
                    };
                    let stopped = cancelled(db, &waits, now_ms, running_ms)?;
                    let ended = ops::end(db, &id, from, &end, now_ms, running_ms)?;
                    let next = apply::next(db, &ended, now_ms)?;
                    if let Some(next) = &next {
                        ops::enqueue(db, next)?;
                    }
                    Ok((stopped, ended, next))
                },
                move |(stopped, ended, next)| {
                    for stopped in stopped {
                        news.ended(stopped, None);
                    }
                    news.ended(ended, error_code);
                    news.queued(next.as_slice());
                },
            )
            .await?;
        Ok(())
    }
}
