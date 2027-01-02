//! What autopilot starts by itself (`coding-agent/specs/11-applier.md` section 5.8).

use rusqlite::{Connection, OptionalExtension};

use crate::StoreError;

macro_rules! is_wanted {
    () => {
        "job.closed_at IS NULL AND job.trashed_at IS NULL AND job.misses IS NULL
        AND job.canonical_url IS NOT NULL
        AND (SELECT autopilot_apply AND job.score >= autopilot_min_score FROM settings)
        AND job.source NOT IN (SELECT source FROM boards_off)
        AND NOT EXISTS (SELECT 1 FROM json_each(job.trust_flags)
            WHERE value = 'insecure-url' OR value LIKE 'red-flag-term:%')
        AND NOT EXISTS (SELECT 1 FROM applications WHERE job_id = job.id
            OR job_id IN (SELECT twin_id FROM job_twins WHERE job_id = job.id))"
    };
}

const WANTED: &str = concat!(
    "SELECT id FROM jobs AS job WHERE ",
    is_wanted!(),
    " ORDER BY score DESC, ifnull(posted_at, ingested_at) DESC, rowid"
);
const IS_WANTED: &str = concat!(
    "SELECT EXISTS (SELECT 1 FROM jobs AS job WHERE id = ?1 AND ",
    is_wanted!(),
    ")"
);
const NEXT_FORM: &str = "SELECT id, needs_resume FROM due_forms
    WHERE due_at <= ?1 AND NOT is_writing AND NOT EXISTS (
        SELECT 1 FROM operations WHERE kind = 'apply' AND state IN ('queued', 'running'))
    ORDER BY score DESC, due_at, id LIMIT 1";
const IS_DUE: &str = "SELECT EXISTS (SELECT 1 FROM due_forms WHERE id = ?1 AND due_at <= ?2)";
const SET_DUE: &str = "UPDATE applications SET form_due_at = ?2 WHERE id = ?1";
const TRY_AGAIN: &str = "UPDATE applications SET form_due_at = ?2 WHERE id = ?1
    AND (SELECT count(*) FROM operations
        WHERE application_id = ?1 AND kind = ?3 AND state = 'failed') < ?4";
const TAKE_BACK: &str = "UPDATE applications SET form_due_at = ?2 WHERE id = ?1
    AND (SELECT requested_by FROM operations WHERE application_id = ?1 AND kind = 'apply'
        ORDER BY rowid DESC LIMIT 1) = 'schedule'";
const OPEN: &str = "SELECT id, application_id FROM operations WHERE kind = 'apply'
    AND requested_by = 'schedule' AND state IN ('queued', 'running', 'waiting')";
const STARTED: &str = "SELECT count(*) FROM application_events
    WHERE kind = 'started' AND made_by = 'schedule' AND created_at > ?1";

pub(crate) const STATEMENTS: &[&str] = &[
    WANTED, IS_WANTED, NEXT_FORM, IS_DUE, SET_DUE, TRY_AGAIN, TAKE_BACK, OPEN, STARTED,
];

/// An application whose form autopilot may start now.
pub struct DueForm {
    pub application_id: String,
    /// Whether the app is to write its resume first: it has none, or the candidate changed their own after that.
    pub needs_resume: bool,
}

/// The jobs that autopilot is to start an application for, the best score first.
pub fn wanted(db: &Connection) -> Result<Vec<String>, StoreError> {
    let mut query = db.prepare(WANTED)?;
    let rows = query.query_map([], |row| row.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Whether autopilot is to start an application for this job.
pub fn is_wanted(db: &Connection, job_id: &str) -> Result<bool, StoreError> {
    Ok(db.query_row(IS_WANTED, [job_id], |row| row.get(0))?)
}

/// The due form of the best score whose resume is not on its way, or `None` while another form is queued or runs.
pub fn next_form(db: &Connection, now: i64) -> Result<Option<DueForm>, StoreError> {
    let next = db.query_row(NEXT_FORM, [now], |row| {
        Ok(DueForm {
            application_id: row.get(0)?,
            needs_resume: row.get(1)?,
        })
    });
    Ok(next.optional()?)
}

/// Whether autopilot owes the form of this application at `now`.
pub fn is_due(db: &Connection, application_id: &str, now: i64) -> Result<bool, StoreError> {
    Ok(db.query_row(IS_DUE, (application_id, now), |row| row.get(0))?)
}

/// How many applications autopilot started after `since`.
pub fn started(db: &Connection, since: i64) -> Result<u32, StoreError> {
    Ok(db.query_row(STARTED, [since], |row| row.get(0))?)
}

/// From when autopilot may start the form of an application, or `None` when it owes none.
pub fn set_due(db: &Connection, application_id: &str, at: Option<i64>) -> Result<(), StoreError> {
    db.execute(SET_DUE, (application_id, at))?;
    Ok(())
}

/// Makes the form due at `at` if fewer than `tries` operations of `kind` failed for the application.
pub fn try_again(
    db: &Connection,
    application_id: &str,
    at: i64,
    kind: &str,
    tries: u32,
) -> Result<(), StoreError> {
    db.execute(TRY_AGAIN, (application_id, at, kind, tries))?;
    Ok(())
}

/// Makes the form due at `now` if autopilot asked for its last run. It says whether it did.
pub fn take_back(db: &Connection, application_id: &str, now: i64) -> Result<bool, StoreError> {
    Ok(db.execute(TAKE_BACK, (application_id, now))? == 1)
}

/// Each operation that fills a form for autopilot, with its application.
pub fn open(db: &Connection) -> Result<Vec<(String, String)>, StoreError> {
    let mut query = db.prepare(OPEN)?;
    let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}
