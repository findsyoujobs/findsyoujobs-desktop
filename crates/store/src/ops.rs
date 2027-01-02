//! The operations: the queue, the claim, each end, and the pages of the list.

use std::fmt;
use std::time::Duration;

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, Type, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row};
use serde::de::{DeserializeOwned, IntoDeserializer};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{DueAt, StoreError, apply, chats, llm};

macro_rules! columns {
    () => {
        "id, kind, state, requested_by, job_id, application_id, contact_id, error_code, created_at,
        started_at, finished_at, (SELECT retry.id FROM operations AS retry
            WHERE retry.retry_of = operations.id ORDER BY retry.rowid DESC LIMIT 1) AS retried_as"
    };
}

macro_rules! filtered {
    () => {
        "FROM operations WHERE (?1 IS NULL OR kind = ?1)
        AND (?2 IS NULL OR state IN (SELECT value FROM json_each(?2)))"
    };
}

macro_rules! unfinished_parent {
    () => {
        "(SELECT id FROM operations AS parent
            WHERE parent.id = operations.parent_id AND parent.finished_at IS NULL)"
    };
}

const ENQUEUE: &str = "INSERT INTO operations
    (id, kind, state, requested_by, job_id, application_id, contact_id, input, retry_of, created_at,
        batch_id, parent_id)
    SELECT ?1, kind, 'queued', requested_by, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11
    FROM kind_lanes WHERE kind = ?2 AND requested_by = ?3";
const NEXT: &str =
    "SELECT o.id FROM operations AS o JOIN kind_lanes AS l USING (kind, requested_by)
    LEFT JOIN json_each(?2) AS p ON p.key = o.kind
    WHERE o.state = 'queued' AND l.lane = ?1
        AND NOT (?3 AND o.requested_by = 'schedule')
        AND ifnull(o.batch_id <> (SELECT batch_id FROM operations AS first WHERE state = 'running'
            AND input ->> '$.price.each_usd' > 0 AND NOT EXISTS (SELECT 1 FROM operations AS b
                JOIN llm_calls AS c ON c.operation_id = b.id
                WHERE b.batch_id = first.batch_id AND c.state = 'ok')), 1)
    ORDER BY o.requested_by IN ('user', 'agent') DESC, p.value, o.rowid LIMIT 1";
const CLAIM: &str = concat!(
    "UPDATE operations SET state = 'running', started_at = ?2
    WHERE id = ?1 AND state = 'queued' RETURNING id, kind, input, ",
    unfinished_parent!()
);
const END: &str = "UPDATE operations SET state = ?3, result = ?4, error_code = ?5,
    error_detail = ?6, finished_at = ?7, finished_running_ms = ?8, hold_id = NULL
    WHERE id = ?1 AND state = ?2 RETURNING id, kind, state";
const RECOVER: &str = "UPDATE operations SET state = 'interrupted', finished_at = ?1,
    finished_running_ms = ?2 WHERE state = 'running'";
const INPUT: &str = "SELECT input FROM operations WHERE id = ?1";
const NOT_STARTED: &str = "SELECT id, state FROM operations
    WHERE kind = ?1 AND state IN ('queued', 'waiting') ORDER BY rowid";
const NOT_STARTED_OF: &str = concat!(
    "SELECT id, state FROM operations WHERE state IN ('queued', 'waiting')
        AND (id = ?1 OR parent_id = ?1 AND ?1 = ",
    unfinished_parent!(),
    ") ORDER BY rowid"
);
const REQUESTED_BY: &str = "SELECT requested_by FROM operations WHERE id = ?1";
const HURRY: &str = "UPDATE operations SET requested_by = ?2 WHERE id = ?1 AND finished_at IS NULL";
const PASS_A_LIMIT: &str = "UPDATE operations SET state = 'queued', hold_id = NULL
    WHERE id = ?1 AND requested_by = 'user' AND state = 'waiting'
        AND hold_id IN (SELECT id FROM llm_holds WHERE provider IS NULL)";
const UNFINISHED: &str = "SELECT id FROM operations
    WHERE kind = ?1 AND job_id = ?2 AND finished_at IS NULL";
const LAST_BATCH: &str = "SELECT batch_id, iif(state = 'cancelled', state, error_code) AS code, count(*),
        sum(count(*)) OVER (), sum(count(finished_at)) OVER (), sum(total(state = 'interrupted')) OVER () > 0,
        min(min(created_at)) OVER () FROM operations
    WHERE batch_id = (SELECT batch_id FROM operations
        WHERE kind = ?1 AND batch_id IS NOT NULL ORDER BY rowid DESC LIMIT 1)
    GROUP BY code";
const LAST_RESULT: &str = "SELECT finished_at, result FROM operations
    WHERE kind = ?1 AND state = 'succeeded' ORDER BY rowid DESC LIMIT 1";
const SUCCESSES: &str = "SELECT finished_at, result FROM operations
    WHERE kind = ?1 AND state = 'succeeded' ORDER BY created_at";
const IS_OPEN: &str = "SELECT EXISTS (SELECT 1 FROM operations
    WHERE kind = ?1 AND state IN ('queued', 'running', 'waiting'))";
const LAST_END: &str = "SELECT id, finished_at FROM operations
    WHERE kind = ?1 AND finished_at IS NOT NULL
    ORDER BY finished_running_ms DESC, rowid DESC LIMIT 1";
const CUT_SHORT: &str = "SELECT id FROM operations
    WHERE rowid = (SELECT max(rowid) FROM operations WHERE kind = ?1)
        AND state = 'interrupted' AND retry_of IS NULL";
const RESULT: &str = "SELECT result FROM operations WHERE id = ?1";
const NEWEST: &str = "SELECT ifnull(max(rowid), 0) FROM operations";
const WORK_OF: &str = "SELECT kind, state, count(*), error_code, max(error_detail),
        sum((SELECT sum(cost_usd) FROM llm_calls WHERE operation_id = operations.id))
    FROM operations WHERE parent_id = ?1 AND rowid > ?2 GROUP BY kind, state, error_code ORDER BY min(rowid)";
const SET_RUNNING_MS: &str = "UPDATE app_clock SET running_ms = ?1";
const RUNNING_MS: &str = "SELECT running_ms FROM app_clock";
const GET: &str = concat!("SELECT ", columns!(), " FROM operations WHERE id = ?1");
const COUNT: &str = concat!("SELECT count(*) ", filtered!());
const LIST: &str = concat!(
    "SELECT ",
    columns!(),
    " ",
    filtered!(),
    " ORDER BY finished_at IS NOT NULL, finished_running_ms DESC, state = 'queued', rowid DESC
    LIMIT ?3 OFFSET ?4"
);

pub(crate) const STATEMENTS: &[&str] = &[
    ENQUEUE,
    NEXT,
    CLAIM,
    END,
    RECOVER,
    INPUT,
    NOT_STARTED,
    NOT_STARTED_OF,
    REQUESTED_BY,
    HURRY,
    PASS_A_LIMIT,
    UNFINISHED,
    LAST_BATCH,
    LAST_RESULT,
    SUCCESSES,
    IS_OPEN,
    LAST_END,
    CUT_SHORT,
    RESULT,
    NEWEST,
    WORK_OF,
    SET_RUNNING_MS,
    RUNNING_MS,
    GET,
    COUNT,
    LIST,
];

/// Where an operation is, from the queue to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "OperationState")
)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Queued,
    Running,
    Waiting,
    Unconfirmed,
    Succeeded,
    Failed,
    Cancelled,
    Interrupted,
}

/// Who asked for an operation or changed an application: the candidate, Casey, a schedule, or the app itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RequestedBy {
    User,
    Agent,
    Schedule,
    App,
}

impl fmt::Display for State {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

impl fmt::Display for RequestedBy {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

impl FromSql for State {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        named(value)
    }
}

impl FromSql for RequestedBy {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        named(value)
    }
}

pub(crate) fn named<'a, T: Deserialize<'a>>(value: ValueRef<'a>) -> FromSqlResult<T> {
    T::deserialize(value.as_str()?.into_deserializer())
        .map_err(|error: serde::de::value::Error| FromSqlError::other(error))
}

/// What an operation is about.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Subject {
    pub job_id: Option<String>,
    pub application_id: Option<String>,
    pub contact_id: Option<String>,
}

/// An operation to put in the queue.
#[derive(Clone)]
pub struct New {
    pub id: String,
    pub kind: String,
    pub requested_by: RequestedBy,
    pub subject: Subject,
    pub input: Value,
    /// The operation that this one runs again.
    pub retry_of: Option<String>,
    /// What the operations of 1 request share.
    pub batch_id: Option<String>,
    /// The turn of a chat that asked for it.
    pub parent_id: Option<String>,
    pub created_at: i64,
}

/// How far the operations of 1 request are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    pub id: String,
    pub total: u32,
    /// How many ended, whatever their end.
    pub done: u32,
    /// Whether the end of the app cut 1 of them short.
    pub is_cut: bool,
    /// When the first of them was asked for.
    pub created_at: i64,
    /// Each error code of those that failed, and `cancelled` for those that were, with how many got it.
    pub errors: Vec<(String, u32)>,
}

/// A row as the lists read it.
pub struct Operation {
    pub id: String,
    pub kind: String,
    pub state: State,
    pub requested_by: RequestedBy,
    pub subject: Subject,
    pub error_code: Option<String>,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    /// The newest row that retries this one.
    pub retried_as: Option<String>,
}

/// A run that may start, because its row says `running`.
pub struct Claimed {
    pub id: String,
    pub kind: String,
    pub input: Value,
    pub turn: Option<String>,
}

/// The operations of 1 kind that a turn queued and that stand alike.
pub struct Work {
    pub kind: String,
    pub state: State,
    pub count: u32,
    pub code: Option<String>,
    pub detail: Option<String>,
    /// What its model calls cost together, or none when the app knows of no cost.
    pub usd: Option<f64>,
}

/// How an operation ends.
pub enum End {
    Succeeded(Value),
    Failed {
        code: String,
        detail: String,
    },
    /// The candidate stopped it. The code says why a run had to be dropped.
    Cancelled {
        code: Option<String>,
    },
}

/// A row that just got another state.
pub struct Moved {
    pub id: String,
    pub kind: String,
    pub state: State,
}

/// The operations a list asks for. `None` asks for all.
pub struct Filter {
    pub kind: Option<String>,
    pub states: Option<Vec<State>>,
}

/// Adds a `queued` row. A kind with no lane for whoever asks is refused.
pub fn enqueue(db: &Connection, new: &New) -> Result<(), StoreError> {
    let added = db.prepare_cached(ENQUEUE)?.execute((
        &new.id,
        &new.kind,
        new.requested_by.to_string(),
        &new.subject.job_id,
        &new.subject.application_id,
        &new.subject.contact_id,
        new.input.to_string(),
        &new.retry_of,
        new.created_at,
        &new.batch_id,
        &new.parent_id,
    ))?;
    if added == 0 {
        return Err(StoreError::NoLane {
            kind: new.kind.clone(),
            requested_by: new.requested_by,
        });
    }
    Ok(())
}

/// The id of the queued operation that starts next in `lane`: the candidate's and Casey's first,
/// then by `priorities`, a JSON object of each kind's number with the lowest first, then the oldest.
/// The order of the rows says which is oldest, because a clock set back gives a newer row an older
/// `created_at`. A run with a price starts 1 operation, and the others only once a call said what the provider takes.
/// A lane that `gives_way` hands out nothing that the schedule asked for.
pub fn next(
    db: &Connection,
    lane: &str,
    priorities: &str,
    gives_way: bool,
) -> Result<Option<String>, StoreError> {
    let mut next = db.prepare_cached(NEXT)?;
    Ok(next
        .query_row((lane, priorities, gives_way), |row| row.get(0))
        .optional()?)
}

/// Marks a queued operation `running`. Any other row is an error, so no operation runs twice.
pub fn claim(db: &Connection, id: &str, now_ms: i64) -> Result<Claimed, StoreError> {
    Ok(db.query_row(CLAIM, (id, now_ms), |row| {
        Ok(Claimed {
            id: row.get(0)?,
            kind: row.get(1)?,
            input: row.get(2)?,
            turn: row.get(3)?,
        })
    })?)
}

/// Gives an operation in the state `from` its final state, and keeps the app's running time. A row
/// in any other state is an error, so no end is written over another. A form whose operation is
/// cancelled ends with it.
pub fn end(
    db: &Connection,
    id: &str,
    from: State,
    end: &End,
    now_ms: i64,
    running_ms: i64,
) -> Result<Moved, StoreError> {
    let (state, result, code, detail) = match end {
        End::Succeeded(result) => (State::Succeeded, Some(result.to_string()), None, None),
        End::Failed { code, detail } => (State::Failed, None, Some(code), Some(detail)),
        End::Cancelled { code } => (State::Cancelled, None, code.as_ref(), None),
    };
    let row = (
        id,
        from.to_string(),
        state.to_string(),
        result,
        code,
        detail,
        now_ms,
        running_ms,
    );
    let ended = db.query_row(END, row, moved)?;
    if state == State::Cancelled {
        apply::cancelled(db, id, now_ms)?;
        chats::stopped(db, id, now_ms)?;
    }
    db.execute(SET_RUNNING_MS, [running_ms])?;
    llm::forget_answers(db)?;
    Ok(ended)
}

/// The place of the newest operation. Every later one comes after it.
pub fn newest(db: &Connection) -> Result<i64, StoreError> {
    Ok(db.query_row(NEWEST, [], |row| row.get(0))?)
}

/// How the operations stand that a turn queued after the place `after`.
pub fn work_of(db: &Connection, turn: &str, after: i64) -> Result<Vec<Work>, StoreError> {
    let mut work = db.prepare_cached(WORK_OF)?;
    let rows = work.query_map((turn, after), |row| {
        Ok(Work {
            kind: row.get(0)?,
            state: row.get(1)?,
            count: row.get(2)?,
            code: row.get(3)?,
            detail: row.get(4)?,
            usd: row.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Marks every `running` row `interrupted`. It runs before the app starts any operation, so each such
/// row is of a run that ended with an app before this one.
pub fn recover(db: &Connection, now_ms: i64, running_ms: i64) -> Result<(), StoreError> {
    db.execute(RECOVER, [now_ms, running_ms])?;
    llm::forget_answers(db)
}

/// What an operation was asked.
pub fn input(db: &Connection, id: &str) -> Result<Value, StoreError> {
    Ok(db.query_row(INPUT, [id], |row| row.get(0))?)
}

/// The operations of `kind` that are queued or wait on a hold, with which of both, the oldest first.
pub fn not_started(db: &Connection, kind: &str) -> Result<Vec<(String, State)>, StoreError> {
    ids_and_states(db, NOT_STARTED, kind)
}

pub fn not_started_of(db: &Connection, id: &str) -> Result<Vec<(String, State)>, StoreError> {
    ids_and_states(db, NOT_STARTED_OF, id)
}

fn ids_and_states(
    db: &Connection,
    sql: &str,
    of: &str,
) -> Result<Vec<(String, State)>, StoreError> {
    let mut found = db.prepare(sql)?;
    let rows = found.query_map([of], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Who an operation is for now.
pub fn requested_by(db: &Connection, id: &str) -> Result<RequestedBy, StoreError> {
    Ok(db.query_row(REQUESTED_BY, [id], |row| row.get(0))?)
}

/// Gives an unfinished operation to `requested_by`, so it goes on in their lane. One that waits on a
/// spend limit is queued again for the user, whom no limit stops.
pub fn hurry(db: &Connection, id: &str, requested_by: RequestedBy) -> Result<(), StoreError> {
    db.execute(HURRY, (id, requested_by.to_string()))?;
    db.execute(PASS_A_LIMIT, [id])?;
    Ok(())
}

/// The operation of `kind` about this job that has not ended.
pub fn unfinished(db: &Connection, kind: &str, job_id: &str) -> Result<Option<String>, StoreError> {
    let id = db.query_row(UNFINISHED, (kind, job_id), |row| row.get(0));
    Ok(id.optional()?)
}

/// The newest batch of `kind`.
pub fn last_batch(db: &Connection, kind: &str) -> Result<Option<Batch>, StoreError> {
    let mut groups = db.prepare(LAST_BATCH)?;
    let groups = groups.query_map([kind], |row| {
        Ok(Batch {
            id: row.get(0)?,
            total: row.get(3)?,
            done: row.get(4)?,
            is_cut: row.get(5)?,
            created_at: row.get(6)?,
            errors: match row.get(1)? {
                Some(code) => vec![(code, row.get(2)?)],
                None => Vec::new(),
            },
        })
    })?;
    let mut last: Option<Batch> = None;
    for group in groups {
        let group = group?;
        match &mut last {
            Some(batch) => batch.errors.extend(group.errors),
            None => last = Some(group),
        }
    }
    Ok(last)
}

/// When the newest operation of `kind` that succeeded ended, and what it gave.
pub fn last_result(db: &Connection, kind: &str) -> Result<Option<(i64, Value)>, StoreError> {
    let last = db.query_row(LAST_RESULT, [kind], |row| Ok((row.get(0)?, row.get(1)?)));
    Ok(last.optional()?)
}

/// When the first operation of `kind` that succeeded with a result that `counts` ended.
pub fn first_success<R: DeserializeOwned>(
    db: &Connection,
    kind: &str,
    counts: impl Fn(R) -> bool,
) -> Result<Option<i64>, StoreError> {
    let mut successes = db.prepare_cached(SUCCESSES)?;
    let mut successes = successes.query([kind])?;
    while let Some(row) = successes.next()? {
        let result = R::deserialize(row.get::<_, Value>(1)?).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(1, Type::Text, error.into())
        })?;
        if counts(result) {
            return Ok(Some(row.get(0)?));
        }
    }
    Ok(None)
}

/// Whether an operation of `kind` waits or runs.
pub fn is_open(db: &Connection, kind: &str) -> Result<bool, StoreError> {
    Ok(db.query_row(IS_OPEN, [kind], |row| row.get(0))?)
}

/// The operation of `kind` that ended last, whatever its end, and when. The app's running time says which
/// one that is, because a clock set back gives a later end an earlier time.
pub fn last_end(db: &Connection, kind: &str) -> Result<Option<(String, i64)>, StoreError> {
    let last = db.query_row(LAST_END, [kind], |row| Ok((row.get(0)?, row.get(1)?)));
    Ok(last.optional()?)
}

/// When work that runs once in each `every` is due after its run that ended at `last`. It is due now when it
/// never ran, or when `last` is so far ahead of `now_ms` that the clock was wrong at that end.
pub fn next_run(last: Option<i64>, every: Duration, now_ms: i64) -> DueAt {
    let is_near = |at: &i64| u128::from(at.abs_diff(now_ms)) < every.as_millis();
    match last.filter(is_near) {
        Some(at) => DueAt::after(at, every),
        None => DueAt::after(now_ms, Duration::ZERO),
    }
}

/// The newest operation of `kind`, when the end of the app cut it short and it retries no other one.
pub fn cut_short(db: &Connection, kind: &str) -> Result<Option<String>, StoreError> {
    Ok(db
        .query_row(CUT_SHORT, [kind], |row| row.get(0))
        .optional()?)
}

/// What an operation returned, or `None` when it has not succeeded.
pub fn result(db: &Connection, id: &str) -> Result<Option<Value>, StoreError> {
    Ok(db.query_row(RESULT, [id], |row| row.get(0))?)
}

/// The app's running time at the last end, in milliseconds.
pub fn running_ms(db: &Connection) -> Result<i64, StoreError> {
    Ok(db.query_row(RUNNING_MS, [], |row| row.get(0))?)
}

pub fn get(db: &Connection, id: &str) -> Result<Option<Operation>, StoreError> {
    Ok(db.query_row(GET, [id], operation).optional()?)
}

/// How many operations match `filter`, and 1 page of them: those that run or wait for an answer,
/// then the queued ones, then the finished ones, each newest first.
pub fn list(
    db: &Connection,
    filter: &Filter,
    offset: u32,
    limit: u8,
) -> Result<(u32, Vec<Operation>), StoreError> {
    let states = filter.states.as_ref();
    let states = states.map(|states| json!(states).to_string());
    let total = db.query_row(COUNT, (&filter.kind, &states), |row| row.get(0))?;
    let page = db
        .prepare(LIST)?
        .query_map((&filter.kind, &states, limit, offset), operation)?
        .collect::<rusqlite::Result<_>>()?;
    Ok((total, page))
}

pub(crate) fn moved(row: &Row<'_>) -> rusqlite::Result<Moved> {
    Ok(Moved {
        id: row.get("id")?,
        kind: row.get("kind")?,
        state: row.get("state")?,
    })
}

fn operation(row: &Row<'_>) -> rusqlite::Result<Operation> {
    Ok(Operation {
        id: row.get("id")?,
        kind: row.get("kind")?,
        state: row.get("state")?,
        requested_by: row.get("requested_by")?,
        subject: Subject {
            job_id: row.get("job_id")?,
            application_id: row.get("application_id")?,
            contact_id: row.get("contact_id")?,
        },
        error_code: row.get("error_code")?,
        created_at: row.get("created_at")?,
        started_at: row.get("started_at")?,
        finished_at: row.get("finished_at")?,
        retried_as: row.get("retried_as")?,
    })
}
