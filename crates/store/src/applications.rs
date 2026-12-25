//! The applications the candidate tracks, 1 for each job, and the history of each.

use std::fmt;

use rusqlite::types::{FromSql, FromSqlResult, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row, named_params};
use serde::{Deserialize, Serialize};

use crate::jobs::{self, ManualJob};
use crate::ops::{RequestedBy, named};
use crate::{StoreError, new_id};

macro_rules! cards {
    () => {
        "SELECT a.id, job.title, job.company, a.stage, a.origin, a.applied_at,
            last.created_at AS stage_since, job.canonical_url, job.location_text, a.notes
        FROM applications AS a JOIN jobs AS job ON job.id = a.job_id
        JOIN application_events AS last ON last.rowid = (
            SELECT max(rowid) FROM application_events
            WHERE application_id = a.id AND to_stage IS NOT NULL)"
    };
}

const INSERT: &str = "INSERT INTO applications (id, job_id, stage, origin, notes, applied_at)
    VALUES (:id, :job_id, :stage, 'manual', :notes, :applied_at) ON CONFLICT (job_id) DO NOTHING";
const EVENT: &str = "INSERT INTO application_events
    (id, application_id, kind, from_stage, to_stage, made_by, created_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
const LIST: &str = concat!(cards!(), " ORDER BY last.rowid DESC");
const GET: &str = concat!(cards!(), " WHERE a.id = ?1");
const HISTORY: &str = "SELECT kind, from_stage, to_stage, made_by, created_at
    FROM application_events WHERE application_id = ?1 ORDER BY rowid DESC";
const STAGE: &str = "SELECT stage FROM applications WHERE id = ?1";
const MOVE: &str = "UPDATE applications SET stage = ?2,
    applied_at = CASE WHEN ?2 = 'applied' THEN ifnull(applied_at, ?3) ELSE applied_at END
    WHERE id = ?1";
const WRITE_NOTES: &str = "UPDATE applications SET notes = ?2 WHERE id = ?1 AND notes <> ?2";
const SAME_NOTE: &str = "UPDATE application_events SET created_at = ?3
    WHERE rowid = (SELECT max(rowid) FROM application_events WHERE application_id = ?1)
        AND kind = 'notes' AND made_by = ?2";

pub(crate) const STATEMENTS: &[&str] = &[
    INSERT,
    EVENT,
    LIST,
    GET,
    HISTORY,
    STAGE,
    MOVE,
    WRITE_NOTES,
    SAME_NOTE,
];

/// The column an application sits in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "ApplicationStage")
)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Queued,
    SeekingReferral,
    Applied,
    Interviewing,
    Offer,
    Rejected,
}

/// How an application came to be: from a job the app found, or logged by the candidate, who sent it
/// outside the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "ApplicationOrigin")
)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Discovered,
    Manual,
}

/// What an event in an application's history records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "ApplicationEventKind")
)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    Logged,
    StageChange,
    Notes,
}

impl fmt::Display for Stage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

impl fmt::Display for EventKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

impl FromSql for Stage {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        named(value)
    }
}

impl FromSql for Origin {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        named(value)
    }
}

impl FromSql for EventKind {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        named(value)
    }
}

/// An application the candidate sent outside the app.
#[derive(Clone, Debug)]
pub struct Logged {
    pub job: ManualJob,
    pub stage: Stage,
    pub notes: String,
    /// Milliseconds since the Unix epoch, as every time in these tables.
    pub applied_at: i64,
}

/// An application with its job's own words.
#[derive(Clone, Debug)]
pub struct Application {
    pub id: String,
    pub title: String,
    pub company: String,
    pub stage: Stage,
    pub origin: Origin,
    pub applied_at: Option<i64>,
    /// When it came to its stage.
    pub stage_since: i64,
    pub url: Option<String>,
    pub location: String,
    pub notes: String,
}

/// 1 change in an application's history. Only a stage change and the first event name a stage.
#[derive(Clone, Debug)]
pub struct Event {
    pub kind: EventKind,
    pub from_stage: Option<Stage>,
    pub to_stage: Option<Stage>,
    pub made_by: RequestedBy,
    pub created_at: i64,
}

/// Every application, the one that changed its stage last first.
pub fn list(db: &Connection) -> Result<Vec<Application>, StoreError> {
    let mut query = db.prepare(LIST)?;
    let rows = query.query_map([], application)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// 1 application and its history, the newest event first.
pub fn get(db: &Connection, id: &str) -> Result<Option<(Application, Vec<Event>)>, StoreError> {
    let Some(found) = db.query_row(GET, [id], application).optional()? else {
        return Ok(None);
    };
    let mut query = db.prepare(HISTORY)?;
    let history = query.query_map([id], |row| {
        Ok(Event {
            kind: row.get(0)?,
            from_stage: row.get(1)?,
            to_stage: row.get(2)?,
            made_by: row.get(3)?,
            created_at: row.get(4)?,
        })
    })?;
    Ok(Some((found, history.collect::<Result<_, _>>()?)))
}

/// Keeps an application the candidate sent, and returns its id. If its job already has an
/// application, it changes nothing and returns `None`.
pub fn log(db: &Connection, logged: &Logged, now: i64) -> Result<Option<String>, StoreError> {
    let id = new_id();
    let job_id = jobs::find_or_insert(db, &logged.job, now)?;
    let added = db.execute(
        INSERT,
        named_params! {
            ":id": id,
            ":job_id": job_id,
            ":stage": logged.stage.to_string(),
            ":notes": logged.notes,
            ":applied_at": logged.applied_at,
        },
    )?;
    if added == 0 {
        return Ok(None);
    }
    let stages = (None, Some(logged.stage));
    write_event(db, &id, EventKind::Logged, stages, RequestedBy::User, now)?;
    Ok(Some(id))
}

/// Moves an application to `to` and writes the move in its history. The first move into Applied
/// dates the application. A move to its own stage changes nothing.
pub fn change_stage(
    db: &Connection,
    id: &str,
    to: Stage,
    made_by: RequestedBy,
    now: i64,
) -> Result<(), StoreError> {
    let from: Option<Stage> = db.query_row(STAGE, [id], |row| row.get(0)).optional()?;
    if from.is_none_or(|from| from == to) {
        return Ok(());
    }
    db.execute(MOVE, (id, to.to_string(), now))?;
    write_event(
        db,
        id,
        EventKind::StageChange,
        (from, Some(to)),
        made_by,
        now,
    )
}

/// Replaces an application's notes. Changes by the same hand with no other event between them are 1
/// event, at the time of the last.
pub fn write_notes(
    db: &Connection,
    id: &str,
    notes: &str,
    made_by: RequestedBy,
    now: i64,
) -> Result<(), StoreError> {
    if db.execute(WRITE_NOTES, (id, notes))? == 0
        || db.execute(SAME_NOTE, (id, made_by.to_string(), now))? == 1
    {
        return Ok(());
    }
    write_event(db, id, EventKind::Notes, (None, None), made_by, now)
}

fn write_event(
    db: &Connection,
    application_id: &str,
    kind: EventKind,
    (from, to): (Option<Stage>, Option<Stage>),
    made_by: RequestedBy,
    now: i64,
) -> Result<(), StoreError> {
    db.execute(
        EVENT,
        (
            new_id(),
            application_id,
            kind.to_string(),
            from.map(|stage| stage.to_string()),
            to.map(|stage| stage.to_string()),
            made_by.to_string(),
            now,
        ),
    )?;
    Ok(())
}

fn application(row: &Row<'_>) -> rusqlite::Result<Application> {
    Ok(Application {
        id: row.get("id")?,
        title: row.get("title")?,
        company: row.get("company")?,
        stage: row.get("stage")?,
        origin: row.get("origin")?,
        applied_at: row.get("applied_at")?,
        stage_since: row.get("stage_since")?,
        url: row.get("canonical_url")?,
        location: row.get("location_text")?,
        notes: row.get("notes")?,
    })
}
