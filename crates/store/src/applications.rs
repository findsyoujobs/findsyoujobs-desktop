//! The applications the candidate tracks, 1 for each job, and the history of each.

use std::fmt;

use rusqlite::types::{FromSql, FromSqlResult, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row, named_params};
use serde::{Deserialize, Serialize};

use crate::apply;
use crate::jobs::{self, ManualJob};
use crate::mail;
use crate::ops::{RequestedBy, State, named};
use crate::{DueAt, StoreError, new_id};

const SETTLES_AFTER_MS: i64 = 7 * 24 * 60 * 60 * 1_000;

macro_rules! cards {
    () => {
        "SELECT a.id, job.title, job.company, a.stage, a.origin, a.applied_at,
            last.created_at AS stage_since, job.canonical_url, job.location_text, a.notes,
            a.job_id, job.score,
            a.archived_at IS NOT NULL AS is_archived,
            a.settled_at, a.was_needed,
            max(ifnull(a.reopened_at, 0),
                (SELECT max(e.created_at) FROM application_events AS e
                    LEFT JOIN mails AS m ON m.id = e.mail_id
                    WHERE e.application_id = a.id AND e.kind <> 'notes'
                        AND (m.id IS NULL OR m.received_at >= news_from)),
                ifnull((SELECT max(ifnull(finished_at, created_at)) FROM operations
                    WHERE application_id = a.id), 0),
                ifnull((SELECT max(made_at(m.id)) FROM mail_applications AS t
                    JOIN mails AS m ON m.id = t.mail_id
                    WHERE t.application_id = a.id AND m.received_at >= news_from), 0),
                ifnull((SELECT max(ifnull(sent_at, created_at)) FROM referral_asks
                    WHERE application_id = a.id), 0),
                ifnull((SELECT max(r.read_at) FROM referral_asks AS ask
                    JOIN replies AS r ON r.contact_id = ask.contact_id
                    WHERE ask.application_id = a.id), 0)) AS changed_at,
            EXISTS (SELECT 1 FROM operations WHERE application_id = a.id
                AND state IN ('queued', 'running', 'waiting'))
                OR EXISTS (SELECT 1 FROM due_forms WHERE id = a.id) AS has_work,
            a.applied_at IS NOT NULL OR a.stage IN ('applied', 'interviewing', 'offer')
                OR EXISTS (SELECT 1 FROM apply_runs
                    WHERE application_id = a.id AND submitted_at IS NOT NULL) AS is_sent,
            EXISTS (SELECT 1 FROM documents WHERE application_id = a.id) AS has_resume,
            EXISTS (SELECT 1 FROM documents AS d JOIN resume AS own ON own.version > d.resume_version
                WHERE d.application_id = a.id AND d.superseded_by IS NULL) AS is_resume_old,
            (SELECT state FROM operations WHERE application_id = a.id AND kind = 'tailor'
                ORDER BY rowid DESC LIMIT 1) AS tailoring,
            job.closed_at IS NOT NULL AS is_closed,
            EXISTS (SELECT 1 FROM operations WHERE application_id = a.id AND kind = 'apply'
                AND state IN ('queued', 'running', 'waiting'))
                OR EXISTS (SELECT 1 FROM due_forms WHERE id = a.id) AS is_applying,
            (SELECT id FROM operations WHERE application_id = a.id AND kind IN ('apply', 'tailor')
                AND state = 'waiting' ORDER BY kind LIMIT 1) AS waiting,
            run.status AS run_status, run.code AS run_code,
            EXISTS (SELECT 1 FROM run_questions WHERE run_id = run.id) AS has_asked,
            (SELECT count(*) FROM asks WHERE run_id = run.id AND is_open) AS open_questions,
            news.kind AS news_kind, news.received_at AS news_at, news.due_on AS news_due,
            EXISTS (SELECT 1 FROM mail_applications
                WHERE application_id = a.id AND seen_at IS NULL) AS has_new_mail,
            (SELECT m.kind FROM mail_applications AS t JOIN mails AS m ON m.id = t.mail_id
                WHERE t.application_id = a.id AND t.seen_at IS NULL
                    AND m.kind IN ('interview', 'assessment', 'offer')
                    AND m.received_at >= news_from
                ORDER BY m.received_at DESC, m.rowid DESC LIMIT 1) AS mail_to_answer,
            (SELECT unixepoch(max(m.due_on), '+1 day', 'utc') * 1000 FROM mail_applications AS t
                JOIN mails AS m ON m.id = t.mail_id
                WHERE t.application_id = a.id AND a.stage <> 'rejected') AS due_at
        FROM applications AS a JOIN jobs AS job ON job.id = a.job_id
        JOIN (SELECT ifnull(max(first_connected_at), 0) - 604800000 AS news_from FROM mail_account)
        JOIN application_events AS last ON last.rowid = (
            SELECT max(rowid) FROM application_events
            WHERE application_id = a.id AND to_stage IS NOT NULL)
        LEFT JOIN apply_runs AS run ON run.rowid = (
            SELECT max(rowid) FROM apply_runs WHERE application_id = a.id)
        LEFT JOIN mails AS news ON news.id = (
            SELECT m.id FROM mails AS m JOIN mail_applications AS t ON t.mail_id = m.id
            WHERE t.application_id = a.id AND m.kind <> 'unknown'
                AND (SELECT count(*) FROM mail_applications WHERE mail_id = m.id) = 1
            ORDER BY m.received_at DESC, m.rowid DESC LIMIT 1)
        WHERE a.removed_at IS NULL"
    };
}

const INSERT: &str = "INSERT INTO applications (id, job_id, stage, origin, notes, applied_at)
    VALUES (:id, :job_id, :stage, :origin, :notes, :applied_at) ON CONFLICT (job_id) DO UPDATE
    SET stage = :stage, origin = :origin, notes = :notes, applied_at = :applied_at, removed_at = NULL
    WHERE removed_at IS NOT NULL RETURNING id";
const START: &str = "INSERT INTO applications (id, job_id, stage, origin, form_due_at)
    SELECT ?1, ?2, ?3, ?4, ?5 WHERE NOT EXISTS (SELECT 1 FROM job_twins AS t
        JOIN applications AS a ON a.job_id = t.twin_id WHERE t.job_id = ?2 AND a.removed_at IS NULL)
    ON CONFLICT (job_id) DO UPDATE SET stage = ?3, origin = ?4, form_due_at = ?5, removed_at = NULL
    WHERE removed_at IS NOT NULL RETURNING id";
const REMOVE: &str = "UPDATE applications SET removed_at = ?2, archived_at = NULL WHERE id = ?1";
const ARCHIVE: &str = "UPDATE applications SET archived_at = ?2
    WHERE id = ?1 AND removed_at IS NULL AND archived_at IS NULL";
const SETTLE: &str = "UPDATE applications SET settled_at = iif(?2, ?3, NULL),
    reopened_at = iif(?2, NULL, ?3), was_needed = ?4 WHERE id = ?1 AND removed_at IS NULL";
const RESTORE: &str = "UPDATE applications SET removed_at = NULL, archived_at = NULL
    WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM job_twins AS t
        JOIN applications AS a ON a.job_id = t.twin_id
        WHERE t.job_id = applications.job_id AND a.removed_at IS NULL
            AND applications.removed_at IS NOT NULL)";
const STOPPED: &str = "SELECT job_id FROM applications AS a WHERE id = ?1
    AND NOT EXISTS (SELECT 1 FROM documents WHERE application_id = a.id)
    AND (SELECT state = 'cancelled' AND finished_at >= a.removed_at FROM operations
        WHERE application_id = a.id AND kind = 'tailor' ORDER BY rowid DESC LIMIT 1)";
const IS_STOPPING: &str = "SELECT EXISTS (SELECT 1 FROM applications AS a
    JOIN operations AS o ON o.application_id = a.id AND o.kind = 'tailor'
        AND o.state IN ('queued', 'running', 'waiting')
    WHERE (a.id = ?1 OR a.job_id = ?1) AND a.removed_at IS NOT NULL)";
const GOING: &str = "SELECT id FROM operations
    WHERE application_id = ?1 AND state IN ('queued', 'running', 'waiting')";
const IS_REMOVED: &str = "SELECT removed_at IS NOT NULL FROM applications WHERE id = ?1";
const EVENT: &str = "INSERT INTO application_events
    (id, application_id, kind, from_stage, to_stage, made_by, created_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
const FOLLOW: &str = "INSERT INTO application_events
    (id, application_id, kind, from_stage, to_stage, made_by, created_at, mail_id)
    VALUES (?1, ?2, 'stage_change', ?3, ?4, 'app', ?5, ?6)";
const OF_JOB: &str = "SELECT id FROM applications WHERE job_id = ?1 AND removed_at IS NULL";
const LIST: &str = concat!(cards!(), " ORDER BY last.rowid DESC");
const GET: &str = concat!(cards!(), " AND a.id = ?1");
const HISTORY: &str = "SELECT e.kind, e.from_stage, e.to_stage, e.made_by, e.created_at,
      m.sender, m.sender_name, m.subject, m.received_at, e.score, e.min_score
    FROM application_events AS e LEFT JOIN mails AS m ON m.id = e.mail_id
    WHERE e.application_id = ?1 ORDER BY e.rowid DESC";
const PICKED: &str = "UPDATE application_events
    SET (score, min_score) = (SELECT job.score, autopilot_min_score FROM jobs AS job JOIN settings WHERE job.id = ?1)
    WHERE rowid = last_insert_rowid()";
const LAST_WORD: &str = "SELECT max(ifnull(m.received_at, e.created_at))
    FROM application_events AS e LEFT JOIN mails AS m ON m.id = e.mail_id
    WHERE e.application_id = ?1 AND e.kind = 'stage_change'
      AND (e.made_by = 'user' OR e.mail_id IS NOT NULL)";
const STAGE: &str = "SELECT stage FROM applications WHERE id = ?1 AND removed_at IS NULL";
const MOVE: &str = "UPDATE applications SET stage = ?2,
    applied_at = CASE WHEN ?2 = 'applied' THEN ifnull(applied_at, ?3) ELSE applied_at END,
    archived_at = CASE WHEN ?2 = 'rejected' THEN archived_at END
    WHERE id = ?1";
const WRITE_NOTES: &str = "UPDATE applications SET notes = ?2
    WHERE id = ?1 AND notes <> ?2 AND removed_at IS NULL";
const SAME_CHANGE: &str = "UPDATE application_events SET created_at = ?3
    WHERE rowid = (SELECT max(rowid) FROM application_events WHERE application_id = ?1)
        AND kind = ?4 AND made_by = ?2";

pub(crate) const STATEMENTS: &[&str] = &[
    INSERT,
    START,
    REMOVE,
    ARCHIVE,
    SETTLE,
    RESTORE,
    STOPPED,
    IS_STOPPING,
    GOING,
    IS_REMOVED,
    EVENT,
    LIST,
    GET,
    HISTORY,
    LAST_WORD,
    FOLLOW,
    STAGE,
    MOVE,
    WRITE_NOTES,
    SAME_CHANGE,
    OF_JOB,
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
    /// The candidate, Casey or autopilot started it from a job the app found.
    Started,
    StageChange,
    Notes,
    /// The app wrote a tailored resume.
    ResumeWritten,
    ResumeEdited,
    /// A try to send its form ended. `apply_runs` holds it, so no event is ever stored for it.
    FormTried,
    /// A person whom the app asked for a referral wrote back. `replies` holds it, so no event is ever
    /// stored for it.
    PersonReplied,
    /// The form that went out said who referred the candidate. `form_answers` holds it, so no event is
    /// ever stored for it.
    ReferralAnswered,
}

impl fmt::Display for Stage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

impl fmt::Display for Origin {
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
    pub job_id: String,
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
    /// How well its job fits the candidate, from 0 to 100.
    pub score: Option<u8>,
    /// Whether the candidate put it away.
    pub is_archived: bool,
    /// When the candidate marked it as settled.
    pub settled_at: Option<i64>,
    /// Whether it needed them at that mark.
    pub was_needed: bool,
    /// When something last changed about it, the candidate's own notes left out.
    pub changed_at: i64,
    /// Whether an operation for it is on its way, or autopilot is to start one.
    pub has_work: bool,
    /// Whether the employer has it, or may have it.
    pub is_sent: bool,
    /// Whether the app keeps a tailored resume for it.
    pub has_resume: bool,
    /// Whether the candidate changed their own resume after the app wrote this one.
    pub is_resume_old: bool,
    /// The state of the newest operation that was to write one.
    pub tailoring: Option<State>,
    /// Whether an operation that fills its form is on the way, or autopilot is to start one.
    pub is_applying: bool,
    /// The operation that waits, of those that fill its form or write its resume.
    pub waiting: Option<String>,
    /// Whether the board closed its posting.
    pub is_closed: bool,
    /// The newest try to send its form.
    pub last_run: Option<LastRun>,
    /// The newest mail that is about it and no other application.
    pub news: Option<News>,
    /// Whether a mail came that the candidate did not see beside it.
    pub has_new_mail: bool,
    /// What the newest such mail wants that asks for an interview or a test, or makes an offer.
    pub mail_to_answer: Option<mail::Kind>,
    /// When the last day of its newest test ends.
    pub due_at: Option<i64>,
}

impl Application {
    /// Whether nothing is expected of it at `now`. Since the candidate marked it nothing changed and no need
    /// began, or nothing changed for 7 days, in which it did not need them and no test was open.
    pub fn is_settled(&self, now: i64, needs_user: bool) -> bool {
        let is_marked = self.settled_at.is_some_and(|at| at >= self.changed_at);
        (is_marked && (self.was_needed || !needs_user))
            || (!needs_user && self.settles_at(now).is_some_and(|due| due.at_ms() <= now))
    }

    /// When it settles by itself if nothing changes and no need begins, or `None` while the app works on it.
    pub fn settles_at(&self, now: i64) -> Option<DueAt> {
        let week_ends = self.changed_at.saturating_add(SETTLES_AFTER_MS);
        let at = week_ends.max(self.due_at.unwrap_or(0));
        (!self.has_work).then(|| DueAt::kept(at, at.saturating_sub(now)))
    }
}

/// How the newest try to send a form ended, or where it is.
#[derive(Clone, Debug)]
pub struct LastRun {
    pub status: apply::Status,
    pub code: Option<String>,
    /// Whether the app knows what it asked.
    pub has_asked: bool,
    /// How many questions it asked that wait for an answer.
    pub open_questions: u32,
}

/// What a mail said of an application.
#[derive(Clone, Debug)]
pub struct News {
    pub kind: mail::Kind,
    pub received_at: i64,
    /// The last day of an assessment, such as `2026-12-23`.
    pub due_on: Option<String>,
}

/// The mail behind a change.
#[derive(Clone, Debug)]
pub struct Cause {
    pub sender: String,
    pub sender_name: String,
    pub subject: String,
    pub received_at: i64,
}

/// 1 change in an application's history. Only a stage change and the first event name a stage.
#[derive(Clone, Debug)]
pub struct Event {
    pub kind: EventKind,
    pub from_stage: Option<Stage>,
    pub to_stage: Option<Stage>,
    pub made_by: RequestedBy,
    pub created_at: i64,
    pub mail: Option<Cause>,
    pub picked: Option<Picked>,
}

/// Why autopilot started an application.
#[derive(Clone, Copy, Debug, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Picked {
    /// The score of the job at that moment.
    pub score: u8,
    /// The lowest score that autopilot took then.
    pub min_score: u8,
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
            mail: cause(row)?,
            picked: picked(row)?,
        })
    })?;
    Ok(Some((found, history.collect::<Result<_, _>>()?)))
}

/// Keeps an application the candidate sent, and returns its id. If its job already has an
/// application, it changes nothing and returns `None`. A removed application comes back as this one.
pub fn log(db: &Connection, logged: &Logged, now: i64) -> Result<Option<String>, StoreError> {
    let job_id = jobs::find_or_insert(db, &logged.job, now)?;
    let added = db.query_row(
        INSERT,
        named_params! {
            ":id": new_id(),
            ":job_id": job_id,
            ":stage": logged.stage.to_string(),
            ":origin": Origin::Manual.to_string(),
            ":notes": logged.notes,
            ":applied_at": logged.applied_at,
        },
        |row| row.get::<_, String>(0),
    );
    let Some(id) = added.optional()? else {
        return Ok(None);
    };
    let stages = (None, Some(logged.stage));
    write_event(db, &id, EventKind::Logged, stages, RequestedBy::User, now)?;
    Ok(Some(id))
}

/// The application of a job.
pub fn of_job(db: &Connection, job_id: &str) -> Result<Option<String>, StoreError> {
    let found = db.query_row(OF_JOB, [job_id], |row| row.get(0));
    Ok(found.optional()?)
}

/// Starts an application for a job the app found, and returns its id. If the job has an application,
/// or another posting of the same role has one, it changes nothing and returns `None`. A removed
/// application of the job starts again. The form of one that autopilot started is due at once.
pub fn start(
    db: &Connection,
    job_id: &str,
    made_by: RequestedBy,
    now: i64,
) -> Result<Option<String>, StoreError> {
    let stage = Stage::Queued;
    let origin = Origin::Discovered.to_string();
    let form_due_at = (made_by == RequestedBy::Schedule).then_some(now);
    let of = (new_id(), job_id, stage.to_string(), origin, form_due_at);
    let started = db.query_row(START, of, |row| row.get::<_, String>(0));
    let Some(id) = started.optional()? else {
        return Ok(None);
    };
    write_event(
        db,
        &id,
        EventKind::Started,
        (None, Some(stage)),
        made_by,
        now,
    )?;
    if made_by == RequestedBy::Schedule {
        db.execute(PICKED, [job_id])?;
    }
    Ok(Some(id))
}

/// Takes an application off the board.
pub fn remove(db: &Connection, id: &str, now: i64) -> Result<(), StoreError> {
    db.execute(REMOVE, (id, now))?;
    Ok(())
}

/// The operations of an application that are queued, run or wait.
pub fn going(db: &Connection, id: &str) -> Result<Vec<String>, StoreError> {
    let mut going = db.prepare(GOING)?;
    let rows = going.query_map([id], |row| row.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Puts an application away. It keeps its stage and its job.
pub fn archive(db: &Connection, id: &str, now: i64) -> Result<(), StoreError> {
    db.execute(ARCHIVE, (id, now))?;
    Ok(())
}

/// Keeps the candidate's word that the row of an application is settled, or that it is not, and whether
/// it needs them now.
pub fn set_settled(
    db: &Connection,
    id: &str,
    is_settled: bool,
    needs_user: bool,
    now: i64,
) -> Result<(), StoreError> {
    db.execute(SETTLE, (id, is_settled, now, needs_user))?;
    Ok(())
}

/// Brings back an application that was removed or archived. A removed one stays gone when another
/// posting of the same role has an application since. It returns the job whose resume the removal
/// stopped, once that writing has ended.
pub fn restore(db: &Connection, id: &str) -> Result<Option<String>, StoreError> {
    let stopped = db.query_row(STOPPED, [id], |row| row.get(0)).optional()?;
    let is_back = db.execute(RESTORE, [id])? == 1;
    Ok(stopped.filter(|_| is_back))
}

/// Whether the app removed the application that `id` or its job names, and the writing of its resume
/// has yet to end.
pub fn is_stopping(db: &Connection, id: &str) -> Result<bool, StoreError> {
    Ok(db.query_row(IS_STOPPING, [id], |row| row.get(0))?)
}

/// Whether the app keeps this application out of sight, as one the candidate removed.
pub fn is_removed(db: &Connection, id: &str) -> Result<bool, StoreError> {
    let found = db.query_row(IS_REMOVED, [id], |row| row.get(0));
    Ok(found.optional()?.unwrap_or(false))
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

/// Moves an application where a mail that came at `received_at` says it is. A mail never moves it
/// back, or out of Rejected, and never overrules a newer mail or a later move by the candidate.
pub(crate) fn follow_mail(
    db: &Connection,
    id: &str,
    to: Stage,
    mail: &str,
    received_at: i64,
    now: i64,
) -> Result<(), StoreError> {
    let from: Option<Stage> = db.query_row(STAGE, [id], |row| row.get(0)).optional()?;
    let last_word: Option<i64> = db.query_row(LAST_WORD, [id], |row| row.get(0))?;
    let is_old = last_word.is_some_and(|at| received_at <= at);
    let Some(from) = from.filter(|from| !is_old && goes_on(*from, to)) else {
        return Ok(());
    };
    db.execute(MOVE, (id, to.to_string(), received_at))?;
    let (from, to) = (from.to_string(), to.to_string());
    db.execute(FOLLOW, (new_id(), id, from, to, now, mail))?;
    Ok(())
}

fn goes_on(from: Stage, to: Stage) -> bool {
    let place = |stage: Stage| match stage {
        Stage::Queued | Stage::SeekingReferral => 0,
        Stage::Applied => 1,
        Stage::Interviewing => 2,
        Stage::Offer => 3,
        Stage::Rejected => 4,
    };
    place(from) < place(to)
}

/// Replaces an application's notes.
pub fn write_notes(
    db: &Connection,
    id: &str,
    notes: &str,
    made_by: RequestedBy,
    now: i64,
) -> Result<(), StoreError> {
    if db.execute(WRITE_NOTES, (id, notes))? == 0 {
        return Ok(());
    }
    write_change(db, id, EventKind::Notes, made_by, now)
}

/// Writes a change that moves no stage in the history. The same change by the same hand, with no
/// other event between them, is 1 event, at the time of the last.
pub(crate) fn write_change(
    db: &Connection,
    id: &str,
    kind: EventKind,
    made_by: RequestedBy,
    now: i64,
) -> Result<(), StoreError> {
    let same = (id, made_by.to_string(), now, kind.to_string());
    if db.execute(SAME_CHANGE, same)? == 1 {
        return Ok(());
    }
    write_event(db, id, kind, (None, None), made_by, now)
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

fn picked(row: &Row<'_>) -> rusqlite::Result<Option<Picked>> {
    let scores: (Option<u8>, Option<u8>) = (row.get("score")?, row.get("min_score")?);
    Ok(scores
        .0
        .zip(scores.1)
        .map(|(score, min_score)| Picked { score, min_score }))
}

fn cause(row: &Row<'_>) -> rusqlite::Result<Option<Cause>> {
    let Some(sender) = row.get("sender")? else {
        return Ok(None);
    };
    Ok(Some(Cause {
        sender,
        sender_name: row.get("sender_name")?,
        subject: row.get("subject")?,
        received_at: row.get("received_at")?,
    }))
}

fn news(row: &Row<'_>) -> rusqlite::Result<Option<News>> {
    let Some(kind) = row.get("news_kind")? else {
        return Ok(None);
    };
    Ok(Some(News {
        kind,
        received_at: row.get("news_at")?,
        due_on: row.get("news_due")?,
    }))
}

fn last_run(row: &Row<'_>) -> rusqlite::Result<Option<LastRun>> {
    let Some(status) = row.get("run_status")? else {
        return Ok(None);
    };
    Ok(Some(LastRun {
        status,
        code: row.get("run_code")?,
        has_asked: row.get("has_asked")?,
        open_questions: row.get("open_questions")?,
    }))
}

fn application(row: &Row<'_>) -> rusqlite::Result<Application> {
    Ok(Application {
        id: row.get("id")?,
        job_id: row.get("job_id")?,
        title: row.get("title")?,
        company: row.get("company")?,
        stage: row.get("stage")?,
        origin: row.get("origin")?,
        applied_at: row.get("applied_at")?,
        stage_since: row.get("stage_since")?,
        url: row.get("canonical_url")?,
        location: row.get("location_text")?,
        notes: row.get("notes")?,
        score: row.get("score")?,
        is_archived: row.get("is_archived")?,
        settled_at: row.get("settled_at")?,
        was_needed: row.get("was_needed")?,
        changed_at: row.get("changed_at")?,
        has_work: row.get("has_work")?,
        is_sent: row.get("is_sent")?,
        has_resume: row.get("has_resume")?,
        is_resume_old: row.get("is_resume_old")?,
        tailoring: row.get("tailoring")?,
        is_applying: row.get("is_applying")?,
        waiting: row.get("waiting")?,
        is_closed: row.get("is_closed")?,
        last_run: last_run(row)?,
        news: news(row)?,
        has_new_mail: row.get("has_new_mail")?,
        mail_to_answer: row.get("mail_to_answer")?,
        due_at: row.get("due_at")?,
    })
}
