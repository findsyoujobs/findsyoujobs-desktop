//! The runner: every piece of long work is an operation that it queues, runs and reports
//! (`coding-agent/specs/02-store-and-runner.md` section 5.3).

mod dispatch_loop;
pub mod kinds;
pub mod lanes;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use findsyoujobs_store::ops::{self, Claimed, End, Moved, New, RequestedBy, State, Subject};
use findsyoujobs_store::{Connection, Store, StoreError, llm as calls, new_id};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::de::IntoDeserializer;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tokio::sync::{Notify, Semaphore, broadcast, watch};
use tokio_util::sync::CancellationToken;

use crate::clock::Clock;
use crate::dispatch::{Caller, Ctx};
use crate::error::{CoreError, ErrorCode};
use crate::event::Event;
use crate::{llm, people};

pub use dispatch_loop::dispatch_loop;
use kinds::{KindSpec, Retry};
use lanes::Lane;

pub type OperationId = String;

const PAGE: u8 = 50;

/// Who asks for an operation, and the turn of a chat it is part of.
#[derive(Clone)]
pub struct Asker {
    requested_by: RequestedBy,
    turn: Option<OperationId>,
}

impl From<RequestedBy> for Asker {
    fn from(requested_by: RequestedBy) -> Self {
        Self {
            requested_by,
            turn: None,
        }
    }
}

impl From<&Caller> for Asker {
    fn from(caller: &Caller) -> Self {
        let turn = match caller {
            Caller::User => None,
            Caller::Agent(turn) => Some(turn.operation_id.clone()),
        };
        Self {
            requested_by: caller.requested_by(),
            turn,
        }
    }
}

/// The queue's 1 way in, and what [`dispatch_loop`] needs to run it.
pub struct Runner {
    kinds: &'static [KindSpec],
    lanes: &'static [Lane],
    priorities: String,
    store: Arc<Store>,
    clock: Arc<Clock>,
    /// An operation that is older than this waited through a start of the app.
    pub(crate) started_at: i64,
    /// Held by the 1 run that works on its form.
    forms: Arc<Semaphore>,
    news: Arc<News>,
}

impl Runner {
    pub fn new(
        kinds: &'static [KindSpec],
        lanes: &'static [Lane],
        store: Arc<Store>,
        clock: Arc<Clock>,
        events: broadcast::Sender<Event>,
    ) -> Self {
        let priorities: Map<String, Value> = kinds
            .iter()
            .map(|kind| (kind.name.to_owned(), kind.priority.into()))
            .collect();
        Self {
            kinds,
            lanes,
            priorities: Value::Object(priorities).to_string(),
            store,
            started_at: clock.now(),
            clock,
            forms: Arc::new(Semaphore::new(1)),
            news: Arc::new(News {
                events,
                wake: Notify::new(),
                now: watch::Sender::default(),
            }),
        }
    }

    /// Queues 1 operation. Its row is on the disk when this returns, and it runs even if the
    /// caller leaves before that.
    pub async fn submit(
        &self,
        kind: &str,
        asker: impl Into<Asker>,
        subject: Subject,
        input: Value,
    ) -> Result<OperationId, CoreError> {
        let new = self.new_operation(kind, asker.into(), subject, input)?;
        let id = new.id.clone();
        self.enqueue(|_| Ok(vec![new])).await?;
        Ok(id)
    }

    /// Queues 1 operation when `claim` says so. `claim` gets its id and runs in the write that queues
    /// it, so 2 callers never both queue what only 1 may.
    pub async fn submit_if(
        &self,
        kind: &str,
        asker: impl Into<Asker>,
        input: Value,
        claim: impl FnOnce(&Connection, &str) -> Result<bool, StoreError> + Send + 'static,
    ) -> Result<(), CoreError> {
        let new = self.new_operation(kind, asker.into(), Subject::default(), input)?;
        self.enqueue(move |db| Ok(claim(db, &new.id)?.then_some(new).into_iter().collect()))
            .await
    }

    /// Queues 1 operation of `kind` for each item, all of them or none, and returns their ids in
    /// the same order.
    pub async fn submit_many(
        &self,
        kind: &str,
        asker: impl Into<Asker>,
        items: Vec<(Subject, Value)>,
    ) -> Result<Vec<OperationId>, CoreError> {
        let asker = asker.into();
        let new = items
            .into_iter()
            .map(|(subject, input)| self.new_operation(kind, asker.clone(), subject, input))
            .collect::<Result<Vec<_>, _>>()?;
        let ids = new.iter().map(|new| new.id.clone()).collect();
        self.enqueue(|_| Ok(new)).await?;
        Ok(ids)
    }

    /// Queues 1 operation of `kind` for each item that `find` returns, as 1 batch. `find` looks in
    /// the write that queues them, so nothing changes in between. While a batch of the kind still
    /// runs, the new operations join it.
    pub async fn submit_batch(
        &self,
        kind: &str,
        asker: impl Into<Asker>,
        find: impl FnOnce(&Connection) -> Result<Vec<(Subject, Value)>, StoreError> + Send + 'static,
    ) -> Result<(), CoreError> {
        let model = self.new_operation(kind, asker.into(), Subject::default(), Value::Null)?;
        self.enqueue(move |db| {
            let batch_id = match ops::last_batch(db, &model.kind)? {
                Some(batch) if batch.done < batch.total => batch.id,
                _ => model.id.clone(),
            };
            let items = find(db)?.into_iter();
            Ok(items
                .map(|(subject, input)| New {
                    id: new_id(),
                    subject,
                    input,
                    batch_id: Some(batch_id.clone()),
                    ..model.clone()
                })
                .collect())
        })
        .await
    }

    /// Marks each operation that an earlier app left `running`, and each model call it left without
    /// an end, as `interrupted`. The app calls it
    /// once, before its [`dispatch_loop`] starts, and starts no loop if it fails.
    pub async fn recover(&self) -> Result<(), CoreError> {
        let (now_ms, running_ms) = (self.clock.now(), self.clock.running());
        let recovered = self.store.write(move |db| {
            calls::settle_the_rest(db, llm::interrupted)?;
            ops::recover(db, now_ms, running_ms)
        });
        Ok(recovered.await?)
    }

    /// Stops a queued operation at once, and tells a running one to stop, each with the work it queued. A
    /// turn that saves its last words stops only if the store does not keep them. The runner drops a run
    /// that goes on for 2 s. An operation that has ended stays as it is.
    pub async fn cancel(&self, id: &str) -> Result<(), CoreError> {
        if self.news.stop(id) {
            return Ok(());
        }
        let stop = Stop {
            news: Arc::clone(&self.news),
            stopped: Stopped::One(id.to_owned()),
        };
        Ok(self.end_what_waits_then(id, move || drop(stop)).await?)
    }

    /// Gives an unfinished operation to `requested_by`, in the caller's write. Once it is the user's, a
    /// Stop of the turn that queued it no longer reaches it.
    pub(crate) fn hurry(
        &self,
        db: &Connection,
        id: &str,
        requested_by: RequestedBy,
    ) -> Result<(), StoreError> {
        ops::hurry(db, id, requested_by)?;
        if requested_by == RequestedBy::User {
            self.news.leaves_its_turn(id);
        }
        Ok(())
    }

    /// Every operation that was told to stop, up to its end in the store.
    pub(crate) fn told_to_stop(&self) -> HashSet<OperationId> {
        self.news.told_to_stop()
    }

    async fn end_what_waits(&self, id: &str) -> Result<(), StoreError> {
        self.end_what_waits_then(id, || ()).await
    }

    async fn end_what_waits_then(
        &self,
        id: &str,
        then: impl FnOnce() + Send + 'static,
    ) -> Result<(), StoreError> {
        let id = id.to_owned();
        let waits = move |db: &Connection| ops::not_started_of(db, &id);
        self.cancel_each(waits, then).await
    }

    pub(crate) fn last_words_of(&self, turn: &str) -> Option<LastWords> {
        self.news.saves_the_last_words_of(turn).then(|| LastWords {
            news: Arc::clone(&self.news),
            turn: turn.to_owned(),
            end_the_turn: false,
        })
    }

    /// Stops every operation of `kind` that is queued or waits for a hold. The running ones go on.
    pub async fn cancel_queued(&self, kind: &str) -> Result<(), CoreError> {
        let kind = kind.to_owned();
        let queued = move |db: &Connection| ops::not_started(db, &kind);
        Ok(self.cancel_each(queued, || ()).await?)
    }

    /// Tells every running operation of `kind` to stop, also one that the store starts meanwhile, and
    /// stops each one that is queued or waits for a hold.
    pub async fn cancel_all(&self, kind: &str) -> Result<(), CoreError> {
        let stop = self.stop_all(kind);
        let kind = kind.to_owned();
        let queued = move |db: &Connection| ops::not_started(db, &kind);
        Ok(self.cancel_each(queued, move || drop(stop)).await?)
    }

    /// Tells every running operation of `kind` to stop, and each one that starts before the answer
    /// drops.
    pub(crate) fn stop_all(&self, kind: &str) -> Stop {
        self.news.stop_all(kind)
    }

    pub(crate) async fn cancel_each(
        &self,
        waits: impl FnOnce(&Connection) -> Result<Vec<(String, State)>, StoreError> + Send + 'static,
        then: impl FnOnce() + Send + 'static,
    ) -> Result<(), StoreError> {
        let (now_ms, running_ms) = (self.clock.now(), self.clock.running());
        let news = Arc::clone(&self.news);
        self.store
            .write_then(
                move |db| cancelled(db, &waits(db)?, now_ms, running_ms),
                move |ended| {
                    for ended in ended {
                        news.ended(ended, None);
                    }
                    then();
                },
            )
            .await?;
        Ok(())
    }

    /// Writes, tells the window of each operation that the write moved, and looks at the queue and
    /// the holds again.
    pub(crate) async fn moving<T: Send + 'static>(
        &self,
        job: impl FnOnce(&Connection) -> Result<(T, Vec<Moved>), StoreError> + Send + 'static,
    ) -> Result<T, StoreError> {
        let news = Arc::clone(&self.news);
        let written = self.store.write_then(job, move |(_, moved)| {
            news.moved(moved);
            news.wake.notify_one();
        });
        written.await.map(|(answer, _)| answer)
    }

    /// Queues a failed, cancelled or interrupted operation again, as a new one that asks the same.
    pub async fn retry(&self, id: &str, asker: impl Into<Asker>) -> Result<OperationId, CoreError> {
        let asked = id.to_owned();
        let old = self.store.read(move |db| {
            let Some(row) = ops::get(db, &asked)? else {
                return Ok(None);
            };
            Ok(Some((row, ops::input(db, &asked)?)))
        });
        let Some((old, input)) = old.await? else {
            return Err(CoreError::new(ErrorCode::UnknownOperation, id));
        };
        if !matches!(
            old.state,
            State::Failed | State::Cancelled | State::Interrupted
        ) {
            let detail = format!("operation {id} is {}", old.state);
            return Err(CoreError::new(ErrorCode::NotRetryable, detail));
        }
        if let Retry::FromSurface(surface) = self.kind(&old.kind)?.retry {
            return Err(CoreError::new(ErrorCode::RetryFromSurface, surface));
        }
        let retry = New {
            retry_of: Some(old.id),
            ..self.new_operation(&old.kind, asker.into(), old.subject, input)?
        };
        let id = retry.id.clone();
        self.enqueue(|_| Ok(vec![retry])).await?;
        Ok(id)
    }

    /// Queues an operation again for whoever asked for it first, if `is_due` says so in the write that
    /// queues it.
    pub(crate) async fn repeat_if(
        &self,
        id: &str,
        is_due: impl FnOnce(&Connection) -> Result<bool, StoreError> + Send + 'static,
    ) -> Result<(), CoreError> {
        let (id, created_at) = (id.to_owned(), self.clock.now());
        self.enqueue(move |db| {
            let (true, Some(old)) = (is_due(db)?, ops::get(db, &id)?) else {
                return Ok(Vec::new());
            };
            let input = ops::input(db, &id)?;
            Ok(vec![New {
                id: new_id(),
                kind: old.kind,
                requested_by: old.requested_by,
                subject: old.subject,
                input,
                retry_of: Some(id),
                batch_id: None,
                parent_id: None,
                created_at,
            }])
        })
        .await
    }

    fn new_operation(
        &self,
        kind: &str,
        asker: Asker,
        subject: Subject,
        input: Value,
    ) -> Result<New, CoreError> {
        Ok(New {
            id: new_id(),
            kind: self.kind(kind)?.name.to_owned(),
            requested_by: asker.requested_by,
            subject,
            input,
            retry_of: None,
            batch_id: None,
            parent_id: asker.turn,
            created_at: self.clock.now(),
        })
    }

    async fn enqueue(
        &self,
        find: impl FnOnce(&Connection) -> Result<Vec<New>, StoreError> + Send + 'static,
    ) -> Result<(), CoreError> {
        let news = Arc::clone(&self.news);
        self.store
            .write_then(
                move |db| {
                    let new = find(db)?;
                    for new in &new {
                        ops::enqueue(db, new)?;
                    }
                    Ok(new)
                },
                move |new| news.queued(new),
            )
            .await?;
        Ok(())
    }

    fn kind(&self, name: &str) -> Result<&'static KindSpec, CoreError> {
        self.kinds
            .iter()
            .find(|kind| kind.name == name)
            .ok_or_else(|| CoreError::new(ErrorCode::UnknownKind, name))
    }
}

pub(crate) struct Stop {
    news: Arc<News>,
    stopped: Stopped,
}

impl Drop for Stop {
    fn drop(&mut self) {
        self.news.forget(&self.stopped);
    }
}

#[derive(Clone, PartialEq)]
enum Stopped {
    One(OperationId),
    All(String),
}

impl Stopped {
    fn reaches(&self, id: &str, kind: &str, turn: Option<&str>) -> bool {
        match self {
            Self::One(stopped) => stopped == id || turn == Some(stopped.as_str()),
            Self::All(stopped) => stopped == kind,
        }
    }
}

pub(crate) struct LastWords {
    news: Arc<News>,
    turn: OperationId,
    end_the_turn: bool,
}

impl LastWords {
    pub(crate) fn are_saved(mut self, end_the_turn: bool) {
        self.end_the_turn = end_the_turn;
    }
}

impl Drop for LastWords {
    fn drop(&mut self) {
        if !self.end_the_turn {
            self.news.goes_on(&self.turn);
        }
    }
}

struct News {
    events: broadcast::Sender<Event>,
    wake: Notify,
    now: watch::Sender<Now>,
}

#[derive(Default)]
struct Now {
    running: HashMap<OperationId, Running>,
    stopped: Vec<Stopped>,
}

struct Running {
    kind: String,
    cancel: CancellationToken,
    progress: Option<Progress>,
    turn: Option<OperationId>,
    last_words: Option<BeingSaved>,
}

struct BeingSaved {
    a_stop_waits: bool,
}

impl Now {
    fn stop(&mut self, id: &str) -> bool {
        let run = self.running.get_mut(id);
        let runs = run.is_some();
        if let Some(last_words) = run.and_then(|run| run.last_words.as_mut()) {
            last_words.a_stop_waits = true;
            return runs;
        }
        self.tell(Stopped::One(id.to_owned()));
        runs
    }

    fn tell(&mut self, stopped: Stopped) {
        for (id, run) in &self.running {
            if stopped.reaches(id, &run.kind, run.turn.as_deref()) {
                run.cancel.cancel();
            }
        }
        self.stopped.push(stopped);
    }
}

#[derive(Clone)]
struct Progress {
    done: f32,
    note: String,
}

impl News {
    fn queued(&self, new: &[New]) {
        for new in new {
            self.changed(&new.id, &new.kind, State::Queued, None, None);
        }
        self.wake.notify_one();
    }

    fn started(&self, run: &Claimed, cancel: CancellationToken) {
        self.now.send_modify(|now| {
            let reaches = |stopped: &Stopped| {
                let turn = run.turn.as_deref();
                stopped.reaches(&run.id, &run.kind, turn)
            };
            if now.stopped.iter().any(reaches) {
                cancel.cancel();
            }
            let started = Running {
                kind: run.kind.clone(),
                cancel,
                progress: None,
                turn: run.turn.clone(),
                last_words: None,
            };
            now.running.insert(run.id.clone(), started);
        });
        self.changed(&run.id, &run.kind, State::Running, None, None);
    }

    fn progress(&self, id: &str, kind: &str, done: f32, note: String) {
        self.now.send_if_modified(|now| {
            let Some(run) = now.running.get_mut(id) else {
                return false;
            };
            let made = Progress { done, note };
            run.progress = Some(made.clone());
            self.changed(id, kind, State::Running, Some(made), None);
            true
        });
    }

    fn ended(&self, ended: &Moved, error_code: Option<ErrorCode>) {
        self.now.send_modify(|now| {
            now.running.remove(&ended.id);
            if ended.state != State::Waiting {
                now.stopped
                    .retain(|stopped| !matches!(stopped, Stopped::One(id) if *id == ended.id));
                let of_turn = |run: &&mut Running| run.turn.as_ref() == Some(&ended.id);
                for run in now.running.values_mut().filter(of_turn) {
                    run.turn = None;
                }
            }
        });
        self.changed(&ended.id, &ended.kind, ended.state, None, error_code);
    }

    fn moved(&self, moved: &[Moved]) {
        for moved in moved {
            self.changed(&moved.id, &moved.kind, moved.state, None, None);
            self.wake.notify_one();
        }
    }

    /// Tells a run to stop. `false` says that no run has this id.
    fn stop(&self, id: &str) -> bool {
        let mut runs = false;
        self.now.send_modify(|now| runs = now.stop(id));
        runs
    }

    fn told_to_stop(&self) -> HashSet<OperationId> {
        let now = self.now.borrow();
        let was_told = |run: &Running| {
            let last_words = run.last_words.as_ref();
            run.cancel.is_cancelled()
                || last_words.is_some_and(|last_words| last_words.a_stop_waits)
        };
        let runs = now.running.iter().filter(|(_, run)| was_told(run));
        let runs = runs.map(|(id, _)| id);
        let ahead_of_a_claim = now.stopped.iter().filter_map(|stopped| match stopped {
            Stopped::One(id) => Some(id),
            Stopped::All(_) => None,
        });
        runs.chain(ahead_of_a_claim).cloned().collect()
    }

    fn stop_all(self: &Arc<Self>, kind: &str) -> Stop {
        let stopped = Stopped::All(kind.to_owned());
        self.now.send_modify(|now| now.tell(stopped.clone()));
        Stop {
            news: Arc::clone(self),
            stopped,
        }
    }

    fn forget(&self, stopped: &Stopped) {
        self.now.send_modify(|now| {
            if let Some(at) = now.stopped.iter().position(|each| each == stopped) {
                now.stopped.swap_remove(at);
            }
        });
    }

    fn saves_the_last_words_of(&self, turn: &str) -> bool {
        self.now.send_if_modified(|now| {
            let Some(run) = now.running.get_mut(turn) else {
                return false;
            };
            if run.cancel.is_cancelled() {
                return false;
            }
            run.last_words = Some(BeingSaved {
                a_stop_waits: false,
            });
            true
        })
    }

    fn leaves_its_turn(&self, id: &str) {
        self.now.send_modify(|now| {
            if let Some(run) = now.running.get_mut(id) {
                run.turn = None;
            }
        });
    }

    fn goes_on(&self, turn: &str) {
        self.now.send_modify(|now| {
            let run = now.running.get_mut(turn);
            let last_words = run.and_then(|run| run.last_words.take());
            if last_words.is_some_and(|last_words| last_words.a_stop_waits) {
                now.stop(turn);
            }
        });
    }

    fn progress_of(&self, id: &str) -> Option<Progress> {
        self.now.borrow().running.get(id)?.progress.clone()
    }

    fn changed(
        &self,
        id: &str,
        kind: &str,
        state: State,
        progress: Option<Progress>,
        error_code: Option<ErrorCode>,
    ) {
        let (progress, progress_note) = split(progress);
        let event = Event::OperationChanged {
            id: id.to_owned(),
            kind: kind.to_owned(),
            state,
            progress,
            progress_note,
            error_code,
        };
        if let Err(error) = self.events.send(event) {
            eprintln!("no window heard that operation {id} is {state}: {error}");
        }
    }
}

/// Ends operations that did not start, or that wait, because the user stopped them.
fn cancelled(
    db: &Connection,
    waits: &[(OperationId, State)],
    now_ms: i64,
    running_ms: i64,
) -> Result<Vec<Moved>, StoreError> {
    let end = End::Cancelled { code: None };
    let each = waits.iter();
    each.map(|(id, state)| ops::end(db, id, *state, &end, now_ms, running_ms))
        .collect()
}

fn split(progress: Option<Progress>) -> (Option<f32>, Option<String>) {
    progress
        .map(|progress| (progress.done, progress.note))
        .unzip()
}

/// 1 operation. A time is in milliseconds since 1970, UTC.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Operation {
    pub id: OperationId,
    pub kind: String,
    pub state: State,
    pub requested_by: RequestedBy,
    pub job_id: Option<String>,
    pub application_id: Option<String>,
    pub contact_id: Option<String>,
    /// How far a run is, from 0 to 1. It is null until the run reports it, and after the run's end.
    pub progress: Option<f32>,
    pub progress_note: Option<String>,
    pub error_code: Option<ErrorCode>,
    #[cfg_attr(feature = "schema", schemars(range(min = LEAST_MS, max = MOST_MS)))]
    pub created_at: i64,
    #[cfg_attr(feature = "schema", schemars(range(min = LEAST_MS, max = MOST_MS)))]
    pub started_at: Option<i64>,
    #[cfg_attr(feature = "schema", schemars(range(min = LEAST_MS, max = MOST_MS)))]
    pub finished_at: Option<i64>,
    /// The newest operation that retries this one.
    pub retried_as: Option<OperationId>,
}

#[cfg(feature = "schema")]
const MOST_MS: i64 = (1 << 53) - 1;
#[cfg(feature = "schema")]
const LEAST_MS: i64 = -MOST_MS;

impl Operation {
    fn of(row: ops::Operation, news: &News) -> Result<Self, CoreError> {
        let error_code = row.error_code.as_deref().map(|code| {
            ErrorCode::deserialize(code.into_deserializer()).map_err(
                |error: serde::de::value::Error| {
                    let detail = format!("the error code of operation {}: {error}", row.id);
                    CoreError::new(ErrorCode::InvalidOutput, detail)
                },
            )
        });
        let (progress, progress_note) = split(news.progress_of(&row.id));
        Ok(Self {
            error_code: error_code.transpose()?,
            id: row.id,
            kind: row.kind,
            state: row.state,
            requested_by: row.requested_by,
            job_id: row.subject.job_id,
            application_id: row.subject.application_id,
            contact_id: row.subject.contact_id,
            progress,
            progress_note,
            created_at: row.created_at,
            started_at: row.started_at,
            finished_at: row.finished_at,
            retried_as: row.retried_as,
        })
    }
}

/// The input of `operations.list`. A field it leaves out filters nothing.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ListInput {
    pub kind: Option<String>,
    pub states: Option<Vec<State>>,
    /// How many operations to skip, 0 when it is left out.
    pub offset: Option<u32>,
    /// The most operations to return, 50 when it is left out.
    pub limit: Option<u8>,
}

/// 1 page of operations.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Operations {
    /// How many operations match, on every page together.
    pub total: u32,
    pub operations: Vec<Operation>,
}

pub async fn list(ctx: Ctx, input: ListInput) -> Result<Operations, CoreError> {
    let filter = ops::Filter {
        kind: input.kind,
        states: input.states,
    };
    let (offset, limit) = (input.offset.unwrap_or(0), input.limit.unwrap_or(PAGE));
    let read = move |db: &_| ops::list(db, &filter, offset, limit);
    let (total, rows) = ctx.store.read(read).await?;
    let operations = rows
        .into_iter()
        .map(|row| Operation::of(row, &ctx.runner.news))
        .collect::<Result<_, _>>()?;
    Ok(Operations { total, operations })
}

/// The operation that `operations.get`, `operations.cancel` or `operations.retry` is about.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct OperationInput {
    pub id: OperationId,
}

pub async fn cancel(ctx: Ctx, input: OperationInput) -> Result<Operation, CoreError> {
    ctx.runner.cancel(&input.id).await?;
    people::give_up(&ctx, &input.id).await?;
    get(ctx, input).await
}

pub async fn retry(ctx: Ctx, input: OperationInput) -> Result<Operation, CoreError> {
    let id = ctx.runner.retry(&input.id, &ctx.caller).await?;
    get(ctx, OperationInput { id }).await
}

pub async fn get(ctx: Ctx, input: OperationInput) -> Result<Operation, CoreError> {
    let id = input.id.clone();
    match ctx.store.read(move |db| ops::get(db, &id)).await? {
        Some(row) => Operation::of(row, &ctx.runner.news),
        None => Err(CoreError::new(ErrorCode::UnknownOperation, input.id)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn news() -> News {
        News {
            events: broadcast::channel(8).0,
            wake: Notify::new(),
            now: watch::Sender::default(),
        }
    }

    fn starts_a_turn(news: &News) -> CancellationToken {
        let turn = Claimed {
            id: "turn".to_owned(),
            kind: "chat".to_owned(),
            input: Value::Null,
            turn: None,
        };
        let cancel = CancellationToken::new();
        news.started(&turn, cancel.clone());
        cancel
    }

    fn a_turn_runs() -> (News, CancellationToken) {
        let news = news();
        let cancel = starts_a_turn(&news);
        (news, cancel)
    }

    #[test]
    fn a_turn_that_started_stopped_counts_as_told_after_the_write_of_its_stop() {
        let news = news();
        assert!(!news.stop("turn"));
        assert!(starts_a_turn(&news).is_cancelled());
        news.forget(&Stopped::One("turn".to_owned()));
        assert_eq!(news.told_to_stop(), HashSet::from(["turn".to_owned()]));
    }

    #[test]
    fn a_turn_that_was_stopped_hands_no_last_words_to_the_store() {
        let (news, cancel) = a_turn_runs();
        assert!(news.stop("turn"));
        assert!(!news.saves_the_last_words_of("turn"));
        assert!(cancel.is_cancelled());
    }

    #[test]
    fn a_stop_waits_only_while_the_store_saves_the_last_words() {
        let (news, cancel) = a_turn_runs();
        assert!(news.saves_the_last_words_of("turn"));
        news.goes_on("turn");
        assert!(!cancel.is_cancelled());
        assert!(news.stop("turn"));
        assert!(cancel.is_cancelled());
    }
}
