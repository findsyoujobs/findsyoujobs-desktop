//! The holds: what stops the model calls to a provider, to 1 of its models or to all of them, until
//! when, and the runs that wait for its end.

use std::fmt;

use rusqlite::types::{FromSql, FromSqlResult, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::ops::{Moved, moved, named};
use crate::{DueAt, StoreError, new_id};

/// A probe lives while its operation can still call, or while its own call is on its way.
macro_rules! open {
    () => {
        "SELECT id, provider, model, reason, detail, until_at, wait_ms,
            EXISTS (SELECT 1 FROM operations
                WHERE operations.id = probe_id AND state IN ('queued', 'running'))
            OR EXISTS (SELECT 1 FROM llm_calls
                WHERE llm_calls.id = probe_id AND state = 'sent') AS is_probed,
            probe_id,
            (SELECT count(*) FROM operations
                WHERE hold_id = llm_holds.id AND state = 'waiting') AS waiting,
            ifnull((SELECT min(kind = 'score' AND requested_by = 'schedule') FROM operations
                WHERE hold_id = llm_holds.id AND state = 'waiting'), 0) AS holds_only_unasked
        FROM llm_holds WHERE cleared_at IS NULL"
    };
}

const OPEN: &str = concat!(open!(), " ORDER BY rowid");
const OVER: &str = concat!(
    open!(),
    " AND provider = ?1 AND (model IS NULL OR model = ?2) ORDER BY model IS NOT NULL"
);
const AT: &str = concat!(open!(), " AND provider IS ?1 AND model IS ?2");
const GET: &str = concat!(open!(), " AND id = ?1");
const OF: &str = concat!(
    open!(),
    " AND id = (SELECT hold_id FROM operations WHERE id = ?1 AND state = 'waiting')"
);
const OF_CHAT: &str = concat!(
    open!(),
    " AND id = (SELECT hold_id FROM operations WHERE state = 'waiting' AND hold_id IS NOT NULL
        AND (id = (SELECT turn_id FROM chats WHERE id = ?1) OR parent_id IN
            (SELECT operation_id FROM chat_messages WHERE chat_id = ?1 AND role = 'tool'))
        ORDER BY parent_id IS NULL DESC, rowid DESC LIMIT 1)"
);
const ADD: &str = "INSERT INTO llm_holds
    (id, provider, model, reason, detail, until_at, wait_ms, created_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)";
const REPLACE: &str = "UPDATE llm_holds SET reason = ?2, detail = ?3, until_at = ?4, wait_ms = ?5,
    probe_id = iif(?6, NULL, probe_id) WHERE id = ?1";
const SET_PROBE: &str = "UPDATE llm_holds SET probe_id = ?2 WHERE id = ?1";
const CLEAR: &str = "UPDATE llm_holds SET cleared_at = ?2 WHERE id = ?1 AND cleared_at IS NULL";
const END_WAIT: &str = "UPDATE llm_holds SET until_at = ?2, wait_ms = 0 WHERE id = ?1";
const FREE: &str = "UPDATE operations SET state = 'queued', hold_id = NULL
    WHERE hold_id = ?1 AND state = 'waiting' RETURNING id, kind, state";
const FREE_ALL: &str = "UPDATE operations SET state = 'queued', hold_id = NULL
    WHERE hold_id IS NOT NULL AND state = 'waiting' RETURNING id, kind, state";
const FREE_1: &str = "UPDATE operations SET state = 'queued', hold_id = NULL
    WHERE id = (SELECT id FROM operations WHERE hold_id = ?1 AND state = 'waiting'
        ORDER BY requested_by IN ('user', 'agent') DESC, rowid LIMIT 1)
    RETURNING id, kind, state";
const PARK: &str = "UPDATE operations SET started_at = NULL,
    (state, hold_id) = (SELECT iif(stops, 'waiting', 'queued'), iif(stops, ?2, NULL)
        FROM (SELECT EXISTS (SELECT 1 FROM llm_holds WHERE id = ?2 AND cleared_at IS NULL
            AND (provider IS NOT NULL OR requested_by <> 'user')) AS stops))
    WHERE id = ?1 AND state = 'running' RETURNING id, kind, state";
const OF_WAITING: &str = "SELECT hold_id FROM operations
    WHERE kind = ?1 AND state = 'waiting' AND hold_id IS NOT NULL
        AND NOT EXISTS (SELECT 1 FROM operations WHERE kind = ?1 AND state IN ('queued', 'running'))
    ORDER BY rowid LIMIT 1";

pub(crate) const STATEMENTS: &[&str] = &[
    OPEN, OVER, AT, GET, OF, OF_CHAT, ADD, REPLACE, SET_PROBE, CLEAR, END_WAIT, FREE, FREE_ALL,
    FREE_1, PARK, OF_WAITING,
];

/// Why calls to a model wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "HoldReason")
)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// The provider refused the key.
    AuthFailed,
    /// The key used up its own limit at the provider.
    KeyLimit,
    CreditsOut,
    /// The plan has no use left.
    QuotaExceeded,
    /// The plan has no use left, and the user did not allow the app to pay for more.
    ExtraUsageOff,
    /// The provider asked the app to wait.
    RateLimited,
    /// The provider kept failing.
    Paused,
    Network,
    ModelUnavailable,
    /// The user's own limit for a day.
    SpendLimitDay,
    /// The user's own limit for a month.
    SpendLimitMonth,
}

impl fmt::Display for Reason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

impl FromSql for Reason {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        named(value)
    }
}

/// A hold that is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hold {
    pub id: String,
    /// `None` for a spend limit, which holds every provider that costs money.
    pub provider: Option<String>,
    /// The 1 model it holds, or `None` for all of the provider's.
    pub model: Option<String>,
    pub reason: Reason,
    /// The provider's own words, or what the app counted.
    pub detail: String,
    /// When the app tries again by itself. `None` waits for the user.
    pub until_at: Option<i64>,
    /// How long that wait was when it was set.
    pub wait_ms: Option<i64>,
    /// A run is on its way to try the provider again.
    pub is_probed: bool,
    pub probe_id: Option<String>,
    /// How many runs wait for its end.
    pub waiting: u32,
    /// Whether runs wait for its end, and each of them is a score that the schedule asked for.
    pub holds_only_unasked: bool,
}

impl Hold {
    /// Whether its wait is over, so 1 call may try the provider again.
    pub fn is_due(&self, now_ms: i64) -> bool {
        self.until_at.is_some_and(|until| until <= now_ms)
    }

    /// Its end as a time to wait for.
    pub fn due(&self) -> Option<DueAt> {
        Some(DueAt::kept(self.until_at?, self.wait_ms?))
    }
}

/// What a hold is about, and how it stands from now on.
pub struct Put<'a> {
    pub provider: Option<&'a str>,
    pub model: Option<&'a str>,
    pub reason: Reason,
    pub detail: &'a str,
    /// `None` waits for the user.
    pub wait_ms: Option<i64>,
}

/// Opens a hold, and returns its id. When 1 is open for the same provider and model, that one goes
/// on: a failed probe gives it the new reason and the new wait, and any other call only makes it
/// longer, because its reply can be older than the hold.
pub fn put(
    db: &Connection,
    put: &Put<'_>,
    is_probe: bool,
    now_ms: i64,
) -> Result<String, StoreError> {
    let until_at = put.wait_ms.map(|wait| now_ms.saturating_add(wait));
    let reason = put.reason.to_string();
    let old = db
        .query_row(AT, (put.provider, put.model), hold)
        .optional()?;
    let Some(old) = old else {
        let id = new_id();
        let row = (
            &id,
            put.provider,
            put.model,
            reason,
            put.detail,
            until_at,
            put.wait_ms,
            now_ms,
        );
        db.execute(ADD, row)?;
        return Ok(id);
    };
    let is_longer = match (old.until_at, until_at) {
        (None, _) => false,
        (Some(_), None) => true,
        (Some(old), Some(new)) => new > old,
    };
    if is_probe || is_longer {
        let row = (&old.id, reason, put.detail, until_at, put.wait_ms, is_probe);
        db.execute(REPLACE, row)?;
    }
    Ok(old.id)
}

/// Every open hold, the oldest first.
pub fn open(db: &Connection) -> Result<Vec<Hold>, StoreError> {
    let mut open = db.prepare(OPEN)?;
    let rows = open.query_map([], hold)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The open holds that a call to this model meets.
pub fn over(db: &Connection, provider: &str, model: &str) -> Result<Vec<Hold>, StoreError> {
    let mut over = db.prepare(OVER)?;
    let rows = over.query_map((provider, model), hold)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn get(db: &Connection, id: &str) -> Result<Option<Hold>, StoreError> {
    Ok(db.query_row(GET, [id], hold).optional()?)
}

/// The hold that 1 operation waits for.
pub fn of(db: &Connection, operation_id: &str) -> Result<Option<Hold>, StoreError> {
    Ok(db.query_row(OF, [operation_id], hold).optional()?)
}

/// The hold that a chat's turn waits for, or else the newest work that its turns queued.
pub fn of_chat(db: &Connection, chat_id: &str) -> Result<Option<Hold>, StoreError> {
    Ok(db.query_row(OF_CHAT, [chat_id], hold).optional()?)
}

/// The hold that every unfinished operation of `kind` waits for.
pub fn of_waiting(db: &Connection, kind: &str) -> Result<Option<Hold>, StoreError> {
    let id: Option<String> = db
        .query_row(OF_WAITING, [kind], |row| row.get(0))
        .optional()?;
    id.map_or(Ok(None), |id| get(db, &id))
}

/// Lets 1 operation, or 1 call of the user, through the hold.
pub fn set_probe(db: &Connection, id: &str, probe_id: &str) -> Result<(), StoreError> {
    db.execute(SET_PROBE, (id, probe_id))?;
    Ok(())
}

/// Ends a hold, and queues the runs that waited for it.
pub fn clear(db: &Connection, id: &str, now_ms: i64) -> Result<Vec<Moved>, StoreError> {
    db.execute(CLEAR, (id, now_ms))?;
    let mut free = db.prepare(FREE)?;
    let freed = free.query_map([id], moved)?;
    Ok(freed.collect::<rusqlite::Result<_>>()?)
}

/// Ends every hold of a provider, or those of the spend limits for `None`.
pub fn clear_all(
    db: &Connection,
    provider: Option<&str>,
    now_ms: i64,
) -> Result<Vec<Moved>, StoreError> {
    let mut freed = Vec::new();
    for hold in open(db)? {
        if hold.provider.as_deref() == provider {
            freed.extend(clear(db, &hold.id, now_ms)?);
        }
    }
    Ok(freed)
}

/// Queues every run that waits for a hold. Each one looks at the holds again before it calls.
pub fn free_all(db: &Connection) -> Result<Vec<Moved>, StoreError> {
    let mut free = db.prepare(FREE_ALL)?;
    let freed = free.query_map([], moved)?;
    Ok(freed.collect::<rusqlite::Result<_>>()?)
}

/// Makes a hold due now.
pub fn end_wait(db: &Connection, id: &str, now_ms: i64) -> Result<(), StoreError> {
    db.execute(END_WAIT, (id, now_ms))?;
    Ok(())
}

/// Ends each spend limit whose period is over. Of each other hold whose wait is over, it queues 1
/// run to try the provider again, the candidate's and Casey's before the app's.
pub fn lapse(db: &Connection, now_ms: i64) -> Result<Vec<Moved>, StoreError> {
    let mut freed = Vec::new();
    for hold in open(db)? {
        if !hold.is_due(now_ms) {
            continue;
        }
        if hold.provider.is_none() {
            freed.extend(clear(db, &hold.id, now_ms)?);
        } else if !hold.is_probed
            && let Some(run) = db.query_row(FREE_1, [&hold.id], moved).optional()?
        {
            set_probe(db, &hold.id, &run.id)?;
            freed.push(run);
        }
    }
    Ok(freed)
}

/// The hold that ends next after `now_ms`.
pub fn next_due(db: &Connection, now_ms: i64) -> Result<Option<Hold>, StoreError> {
    let open = open(db)?.into_iter();
    Ok(open
        .filter(|hold| hold.until_at.is_some() && !hold.is_due(now_ms))
        .min_by_key(|hold| hold.until_at))
}

/// Makes a running operation wait for a hold. If the hold ended by now, the operation is queued. So is
/// one that the user took over just now at a spend limit, which never stops what they ask for.
pub fn park(db: &Connection, operation_id: &str, id: &str) -> Result<Moved, StoreError> {
    Ok(db.query_row(PARK, (operation_id, id), moved)?)
}

fn hold(row: &Row<'_>) -> rusqlite::Result<Hold> {
    Ok(Hold {
        id: row.get("id")?,
        provider: row.get("provider")?,
        model: row.get("model")?,
        reason: row.get("reason")?,
        detail: row.get("detail")?,
        until_at: row.get("until_at")?,
        wait_ms: row.get("wait_ms")?,
        is_probed: row.get("is_probed")?,
        probe_id: row.get("probe_id")?,
        waiting: row.get("waiting")?,
        holds_only_unasked: row.get("holds_only_unasked")?,
    })
}
