//! The runs that fill an employer's form and send it. The database holds the point of no return: a
//! unique index refuses a second submit of an application that went out, or may have.

use std::fmt;

use rusqlite::types::{FromSql, FromSqlResult, ValueRef};
use rusqlite::{Connection, OptionalExtension, Params, Row, named_params};
use serde::{Deserialize, Serialize};

use crate::applicant::{self, Question};
use crate::applications::{Stage, change_stage};
use crate::ops::{RequestedBy, named};
use crate::{StoreError, new_id};

macro_rules! run {
    () => {
        "SELECT id, application_id, operation_id, document_id, status, code, detail, source_url,
            final_url, evidence_from, evidence, clicks, screenshots, sends, started_at,
            submitted_at, ended_at
        FROM apply_runs"
    };
}

const START: &str = "INSERT INTO apply_runs
    (id, application_id, operation_id, document_id, status, source_url, sends, started_at)
    VALUES (?1, ?2, ?3, ?4, 'filling', ?5, ?6, ?7)";
const LEAVE: &str = "UPDATE apply_runs SET status = 'interrupted', ended_at = ?2
    WHERE application_id = ?1 AND status = 'filling'";
const SUBMITTING: &str = "UPDATE apply_runs
    SET status = 'submitting', submitted_at = ?2, clicks = clicks + ?3
    WHERE id = ?1 AND status = 'filling' AND (sends OR NOT ?3)
        AND application_id IN (SELECT id FROM applications
        WHERE removed_at IS NULL AND stage IN ('queued', 'seeking_referral'))";
const NOT_SENT: &str = "UPDATE apply_runs SET status = 'filling', submitted_at = NULL
    WHERE id = ?1 AND status = 'submitting'";
const CANCELLED: &str =
    "UPDATE apply_runs SET status = 'cancelled', code = 'cancelled', ended_at = ?2
    WHERE operation_id = ?1 AND status = 'filling'";
const PICTURED: &str = "UPDATE apply_runs SET screenshots = ?2 WHERE id = ?1";
const END: &str = "UPDATE apply_runs SET code = :code, detail = :detail,
        status = CASE WHEN status = 'submitting' AND :status NOT IN
                ('submitted', 'already_applied', 'not_submitted', 'unconfirmed', 'blocked')
            THEN 'unconfirmed' ELSE :status END,
        final_url = :final_url, evidence_from = :evidence_from, evidence = :evidence,
        ended_at = :now
    WHERE id = :id AND ended_at IS NULL RETURNING application_id";
const TELL: &str = "UPDATE apply_runs SET status = ?2, code = NULL, detail = '',
        evidence_from = 'user', ended_at = ?3
    WHERE id = ?1 AND status = 'unconfirmed' RETURNING application_id";
const TELL_BY_MAIL: &str = "UPDATE apply_runs SET status = 'submitted', code = NULL, detail = '',
        evidence_from = 'mail', evidence = mail.subject, ended_at = ?2
    FROM (SELECT m.subject, m.received_at FROM application_events AS e
        JOIN mails AS m ON m.id = e.mail_id
        WHERE e.application_id = ?1 ORDER BY m.received_at DESC LIMIT 1) AS mail
    WHERE application_id = ?1 AND status = 'unconfirmed' AND mail.received_at >= submitted_at - ?3";
const LEFT: &str = "SELECT id, status FROM apply_runs WHERE ended_at IS NULL";
const OF: &str = concat!(run!(), " WHERE application_id = ?1 ORDER BY rowid DESC");
const GET: &str = concat!(run!(), " WHERE id = ?1");
const SENT: &str = "SELECT EXISTS (SELECT 1 FROM apply_runs WHERE application_id = ?1
    AND status IN ('submitting', 'submitted', 'already_applied', 'unconfirmed'))";
const TO_RESUME: &str = "SELECT a.id, a.job_id, job.company,
        (SELECT sends FROM apply_runs WHERE application_id = a.id ORDER BY rowid DESC LIMIT 1)
    FROM applications AS a JOIN jobs AS job ON job.id = a.job_id
    WHERE a.removed_at IS NULL AND a.archived_at IS NULL AND a.taken_over_at IS NULL
        AND (SELECT status FROM apply_runs WHERE application_id = a.id ORDER BY rowid DESC LIMIT 1)
            = 'interrupted'
        AND (SELECT status FROM apply_runs WHERE application_id = a.id
            ORDER BY rowid DESC LIMIT 1 OFFSET 1) IS NOT 'interrupted'
        AND NOT EXISTS (SELECT 1 FROM operations WHERE application_id = a.id AND kind = 'apply'
            AND state IN ('queued', 'running', 'waiting'))
    UNION ALL SELECT id, job_id, company, sends FROM waiting_forms
    WHERE open_questions = 0 AND state = 'interrupted'";
const PLAN: &str = "INSERT INTO form_answers
        (run_id, page, position, section, label, required, source, answer, state, filled_at)
    VALUES (:run_id, :page, :position, :section, :label, :required, :source, :answer, :state,
        :filled_at)
    ON CONFLICT (run_id, page, position) DO UPDATE SET section = excluded.section,
        label = excluded.label, required = excluded.required, source = excluded.source,
        answer = excluded.answer, state = excluded.state, filled_at = excluded.filled_at";
const CLEAR_PAGE: &str = "DELETE FROM form_answers WHERE run_id = ?1 AND page = ?2";
const ANSWERS: &str = "SELECT page, position, section, label, required, source, answer, state,
        filled_at
    FROM form_answers WHERE run_id = ?1 ORDER BY page, position";
const DID: &str = "INSERT INTO run_steps (run_id, kind, page, at) VALUES (?1, ?2, ?3, ?4)
    ON CONFLICT (run_id, page) DO NOTHING";
const STEPS: &str = "SELECT kind, page, at FROM run_steps WHERE run_id = ?1 ORDER BY id";
const NEVER_PRESSED: &str = "DELETE FROM run_steps WHERE id =
    (SELECT MAX(id) FROM run_steps WHERE run_id = ?1 AND kind = 'pressed')";
const ASKS: &str = "INSERT INTO run_questions (run_id, key, position, refused, error)
    VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO NOTHING";
const QUESTIONS: &str = "SELECT * FROM asks WHERE run_id = ?1 ORDER BY position";
const SENT_BY: &str = "SELECT id, job_id, company, sends FROM waiting_forms AS form
    WHERE run_id IN (SELECT run_id FROM run_questions WHERE key = ?1)
        AND NOT EXISTS (SELECT 1 FROM asks WHERE run_id = form.run_id AND key <> ?1 AND is_open)";
const ANSWERED: &str = "SELECT id, job_id, company, sends FROM waiting_forms
    WHERE id = ?1 AND open_questions = 0";
const TAKE_OVER: &str = "UPDATE applications SET taken_over_at = ?2 WHERE id = ?1";
const IS_TAKEN_OVER: &str = "SELECT taken_over_at IS NOT NULL FROM applications WHERE id = ?1";
const COMPANIES: &str = "SELECT DISTINCT job.company FROM applications AS a
    JOIN jobs AS job ON job.id = a.job_id
    WHERE a.id <> ?1 AND a.applied_at IS NOT NULL";

pub(crate) const STATEMENTS: &[&str] = &[
    START,
    LEAVE,
    SUBMITTING,
    NOT_SENT,
    CANCELLED,
    PICTURED,
    END,
    TELL,
    TELL_BY_MAIL,
    LEFT,
    OF,
    GET,
    SENT,
    TO_RESUME,
    PLAN,
    CLEAR_PAGE,
    ANSWERS,
    DID,
    STEPS,
    NEVER_PRESSED,
    ASKS,
    QUESTIONS,
    SENT_BY,
    ANSWERED,
    TAKE_OVER,
    IS_TAKEN_OVER,
    COMPANIES,
];

/// How much earlier than the click the mail server's clock may date the mail that answers it.
const CLOCKS_DIFFER: i64 = 60 * 1_000;

/// Where a run is. Only `submitting`, `submitted`, `already_applied` and `unconfirmed` say that the
/// form went out or may have, and an application has 1 such run at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "ApplyStatus")
)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Filling,
    /// The app is past the submit click, or the candidate has the page, so the form may be out.
    Submitting,
    Submitted,
    /// The page says that the employer had this application before.
    AlreadyApplied,
    /// The page says that the form did not go through.
    NotSubmitted,
    /// The app clicked submit and cannot tell whether the form went out. It never clicks again.
    Unconfirmed,
    /// A question only the candidate can answer. Nothing was sent.
    WaitingForUser,
    /// The page wants what the app does not do, such as an account. Nothing was sent.
    Blocked,
    Failed,
    Cancelled,
    Interrupted,
}

/// Who says what became of a submit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "ApplyEvidence")
)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceFrom {
    Page,
    User,
    /// A mail of the employer that moved the application after the click.
    Mail,
}

/// Where an answer in a form came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "AnswerSource")
)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The candidate's applicant details.
    Applicant,
    Resume,
    Posting,
    /// What the candidate looks for, such as the pay floor.
    Search,
    /// Who refers the candidate for this job.
    Referral,
    /// A rule of the app, such as the decline option of a question about gender.
    Rule,
    /// The candidate's answer to the same question on an earlier form.
    Candidate,
    Model,
    LeftEmpty,
}

/// What became of an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "AnswerState")
)]
#[serde(rename_all = "snake_case")]
pub enum AnswerState {
    Planned,
    /// The page holds it, as the app read back.
    Filled,
    Empty,
    Failed,
}

/// How a field takes its answer. Each but the 2 choices is the type of an HTML input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "AnswerKind")
)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Text,
    Number,
    Date,
    Month,
    Week,
    Time,
    DatetimeLocal,
    Choice,
    Choices,
}

/// What a run did that is no answer to a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    /// The form is on the screen.
    Opened,
    /// The app read a page of the form.
    Page,
    /// The candidate took the page.
    Taken,
    HandedBack,
    /// The page showed a CAPTCHA.
    Puzzle,
    /// The app pressed the button that sends the form.
    Pressed,
    /// The form stayed open after the press and named what to put right.
    Refused,
    /// The page wants the code that its site mailed.
    CodeAsked,
    CodeTyped,
}

macro_rules! stored_by_name {
    ($($name:ty),*) => {$(
        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.serialize(formatter)
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                named(value)
            }
        }
    )*};
}

stored_by_name!(Status, EvidenceFrom, Source, AnswerState, StepKind, Kind);

/// 1 try to fill and send the form of an application.
#[derive(Clone, Debug)]
pub struct Run {
    pub id: String,
    pub application_id: String,
    pub operation_id: String,
    pub document_id: Option<String>,
    pub status: Status,
    /// Why it did not submit, as the core's word for it.
    pub code: Option<String>,
    /// What the page or the app says of that.
    pub detail: String,
    pub source_url: String,
    pub final_url: String,
    pub evidence_from: Option<EvidenceFrom>,
    /// The words of the page that say what became of the form.
    pub evidence: String,
    /// How often it clicked submit. A second click follows only a refusal the form itself showed.
    pub clicks: u32,
    /// How many pictures of the form it took.
    pub screenshots: u32,
    /// Whether it was to send the form, or only to fill it.
    pub sends: bool,
    /// Milliseconds since the Unix epoch, as every time in this table.
    pub started_at: i64,
    /// When it clicked submit last.
    pub submitted_at: Option<i64>,
    pub ended_at: Option<i64>,
}

/// How a run ended.
#[derive(Clone, Debug)]
pub struct End {
    pub status: Status,
    pub code: Option<String>,
    pub detail: String,
    pub final_url: String,
    pub evidence_from: Option<EvidenceFrom>,
    pub evidence: String,
}

/// 1 answer of a form.
#[derive(Clone, Debug)]
pub struct Answer {
    pub page: u32,
    pub position: u32,
    pub section: String,
    pub label: String,
    pub required: bool,
    pub source: Source,
    pub answer: String,
    pub state: AnswerState,
    /// When the page held it, or `None` while it does not.
    pub filled_at: Option<i64>,
}

impl Answer {
    /// Whether the run saw the field and has not decided what goes in it.
    pub fn is_undecided(&self) -> bool {
        self.state == AnswerState::Planned && self.source == Source::LeftEmpty
    }
}

/// 1 thing that a run did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub kind: StepKind,
    /// The number of the form's page, for [`StepKind::Page`] alone.
    pub page: Option<u32>,
    pub at: i64,
}

/// The form of an application that the app may fill again by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    pub application_id: String,
    pub job_id: String,
    pub company: String,
    /// Whether its last run was to send it, or only to fill it.
    pub sends: bool,
}

/// An answer of the candidate that a form did not take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub answer: String,
    /// The form's own words for it, or empty when it said nothing.
    pub error: String,
}

/// 1 question that a run asked the candidate.
#[derive(Clone, Debug)]
pub struct Ask {
    pub question: Question,
    pub refused: Option<Refused>,
    /// Whether the form still waits for its answer.
    pub is_open: bool,
}

/// Starts a run and returns its id. A run that waited for a model provider starts again from the top,
/// so the one it left open before the click ends here. The database refuses a second run beside one
/// that is past the click. One that does not `sends` only fills the form.
pub fn start(
    db: &Connection,
    application_id: &str,
    operation_id: &str,
    document_id: &str,
    source_url: &str,
    sends: bool,
    now: i64,
) -> Result<String, StoreError> {
    let id = new_id();
    db.execute(LEAVE, (application_id, now))?;
    let of = (&id, application_id, operation_id, document_id);
    db.execute(START, (of.0, of.1, of.2, of.3, source_url, sends, now))?;
    Ok(id)
}

/// Passes the point of no return, for the app's click or the candidate's hands. `false` says that
/// the run clicked before, that its application was removed or moved to a stage that sends nothing,
/// or that the app would click in a run that only fills the form.
pub fn submitting(db: &Connection, id: &str, now: i64, clicks: bool) -> Result<bool, StoreError> {
    let passes = db.execute(SUBMITTING, (id, now, clicks))? == 1;
    if passes && clicks {
        did(db, id, StepKind::Pressed, now)?;
    }
    Ok(passes)
}

/// Goes back before the point of no return, when it is certain that nothing went out.
pub fn not_sent(db: &Connection, id: &str) -> Result<(), StoreError> {
    db.execute(NOT_SENT, [id])?;
    Ok(())
}

/// Goes back before the point of no return, when it is certain that nobody pressed the button.
pub fn never_pressed(db: &Connection, id: &str) -> Result<(), StoreError> {
    not_sent(db, id)?;
    db.execute(NEVER_PRESSED, [id])?;
    Ok(())
}

/// Keeps what a run did, but for the pages it turned to and its presses, which [`submitting`] keeps.
pub fn did(db: &Connection, run_id: &str, kind: StepKind, at: i64) -> Result<(), StoreError> {
    db.execute(DID, (run_id, kind.to_string(), None::<u32>, at))?;
    Ok(())
}

/// Keeps that a run read a page of its form, the first time that it did.
pub fn turned(db: &Connection, run_id: &str, page: u32, at: i64) -> Result<(), StoreError> {
    db.execute(DID, (run_id, StepKind::Page.to_string(), page, at))?;
    Ok(())
}

/// What a run did, the oldest first.
pub fn steps(db: &Connection, run_id: &str) -> Result<Vec<Step>, StoreError> {
    let mut query = db.prepare(STEPS)?;
    let rows = query.query_map([run_id], |row| {
        Ok(Step {
            kind: row.get(0)?,
            page: row.get(1)?,
            at: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Ends the run of an operation that the candidate stopped before the click. One past the click stays
/// open, because the app still reads what became of it.
pub fn cancelled(db: &Connection, operation_id: &str, now: i64) -> Result<(), StoreError> {
    db.execute(CANCELLED, (operation_id, now))?;
    Ok(())
}

pub fn pictured(db: &Connection, id: &str, screenshots: u32) -> Result<(), StoreError> {
    db.execute(PICTURED, (id, screenshots))?;
    Ok(())
}

/// Keeps how a run ended. A form that went out moves its application to Applied. A run that has
/// ended stays as it is, and one that breaks off past the click is unconfirmed whatever `end` says.
pub fn end(db: &Connection, id: &str, end: &End, now: i64) -> Result<(), StoreError> {
    let of = db.query_row(
        END,
        named_params! {
            ":id": id,
            ":status": end.status.to_string(),
            ":code": end.code,
            ":detail": end.detail,
            ":final_url": end.final_url,
            ":evidence_from": end.evidence_from.map(|from| from.to_string()),
            ":evidence": end.evidence,
            ":now": now,
        },
        |row| row.get::<_, String>(0),
    );
    match of.optional()? {
        Some(application) => {
            arrived(db, &application, end.status, RequestedBy::App, now)?;
            tell_by_mail(db, &application, now)
        }
        None => Ok(()),
    }
}

/// Confirms a run that the app could not confirm, once a mail moved its application after the click.
/// The mail may come before the run ends, so both ask.
pub(crate) fn tell_by_mail(db: &Connection, application: &str, now: i64) -> Result<(), StoreError> {
    db.execute(TELL_BY_MAIL, (application, now, CLOCKS_DIFFER))?;
    Ok(())
}

/// Keeps what the candidate found out about a run the app could not confirm. `false` says that the
/// run waits for no such word.
pub fn tell(db: &Connection, id: &str, was_sent: bool, now: i64) -> Result<bool, StoreError> {
    let status = if was_sent {
        Status::Submitted
    } else {
        Status::NotSubmitted
    };
    let of = db.query_row(TELL, (id, status.to_string(), now), |row| {
        row.get::<_, String>(0)
    });
    let Some(application) = of.optional()? else {
        return Ok(false);
    };
    arrived(db, &application, status, RequestedBy::User, now)?;
    Ok(true)
}

fn arrived(
    db: &Connection,
    application: &str,
    status: Status,
    made_by: RequestedBy,
    now: i64,
) -> Result<(), StoreError> {
    if matches!(status, Status::Submitted | Status::AlreadyApplied) {
        change_stage(db, application, Stage::Applied, made_by, now)?;
    }
    Ok(())
}

/// Ends the runs that an earlier app left open. One that was past the click is unconfirmed, with
/// `code`, and any other is interrupted.
pub fn recover(db: &Connection, code: &str, now: i64) -> Result<(), StoreError> {
    let left = {
        let mut query = db.prepare(LEFT)?;
        let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect::<Result<Vec<(String, Status)>, _>>()?
    };
    for (id, status) in left {
        let (status, code) = match status {
            Status::Submitting => (Status::Unconfirmed, Some(code.to_owned())),
            _ => (Status::Interrupted, None),
        };
        let ended = End {
            status,
            code,
            detail: String::new(),
            final_url: String::new(),
            evidence_from: None,
            evidence: String::new(),
        };
        end(db, &id, &ended, now)?;
    }
    Ok(())
}

/// Each application whose last run the app's end cut off before the click, or whose last answer it cut
/// off from the run that was to follow. A run that was cut off twice in a row is not among them.
pub fn to_resume(db: &Connection) -> Result<Vec<Form>, StoreError> {
    forms(db, TO_RESUME, [])
}

fn forms(db: &Connection, sql: &str, of: impl Params) -> Result<Vec<Form>, StoreError> {
    let mut query = db.prepare(sql)?;
    let rows = query.query_map(of, |row| {
        Ok(Form {
            application_id: row.get(0)?,
            job_id: row.get(1)?,
            company: row.get(2)?,
            sends: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Whether the form of an application went out, or may have.
pub fn is_sent(db: &Connection, application_id: &str) -> Result<bool, StoreError> {
    Ok(db.query_row(SENT, [application_id], |row| row.get(0))?)
}

/// The runs of an application, the newest first.
pub fn of_application(db: &Connection, application_id: &str) -> Result<Vec<Run>, StoreError> {
    let mut query = db.prepare(OF)?;
    let rows = query.query_map([application_id], run)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get(db: &Connection, id: &str) -> Result<Option<Run>, StoreError> {
    Ok(db.query_row(GET, [id], run).optional()?)
}

/// Keeps the answers of 1 page of a form, before and after they go in.
pub fn write_answers(db: &Connection, run_id: &str, answers: &[Answer]) -> Result<(), StoreError> {
    let mut plan = db.prepare(PLAN)?;
    for answer in answers {
        plan.execute(named_params! {
            ":run_id": run_id,
            ":page": answer.page,
            ":position": answer.position,
            ":section": answer.section,
            ":label": answer.label,
            ":required": answer.required,
            ":source": answer.source.to_string(),
            ":answer": answer.answer,
            ":state": answer.state.to_string(),
            ":filled_at": answer.filled_at,
        })?;
    }
    Ok(())
}

/// Keeps `fields` as all that a page has.
pub fn write_page(
    db: &Connection,
    run_id: &str,
    page: u32,
    fields: &[Answer],
) -> Result<(), StoreError> {
    db.execute(CLEAR_PAGE, (run_id, page))?;
    write_answers(db, run_id, fields)
}

/// What a run decided for each field.
pub fn answers(db: &Connection, run_id: &str) -> Result<Vec<Answer>, StoreError> {
    let mut answers = fields(db, run_id)?;
    answers.retain(|answer| !answer.is_undecided());
    Ok(answers)
}

/// Each field that a run saw, with its answer if the run decided on one.
pub fn fields(db: &Connection, run_id: &str) -> Result<Vec<Answer>, StoreError> {
    let mut query = db.prepare(ANSWERS)?;
    let rows = query.query_map([run_id], |row| {
        Ok(Answer {
            page: row.get(0)?,
            position: row.get(1)?,
            section: row.get(2)?,
            label: row.get(3)?,
            required: row.get(4)?,
            source: row.get(5)?,
            answer: row.get(6)?,
            state: row.get(7)?,
            filled_at: row.get(8)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Keeps which questions a run asked the candidate, in the form's order, each with the answer that
/// the form refused. A form that asks 1 thing twice asks 1 question.
pub fn asks(
    db: &Connection,
    run_id: &str,
    questions: &[(String, Option<Refused>)],
) -> Result<(), StoreError> {
    let mut ask = db.prepare(ASKS)?;
    for (position, (key, refused)) in (0_u32..).zip(questions) {
        let answer = refused.as_ref().map(|refused| &refused.answer);
        let error = refused.as_ref().map_or("", |refused| &refused.error);
        ask.execute((run_id, key, position, answer, error))?;
    }
    Ok(())
}

/// What a run asked the candidate, in the form's order.
pub fn questions(db: &Connection, run_id: &str) -> Result<Vec<Ask>, StoreError> {
    let mut query = db.prepare(QUESTIONS)?;
    let rows = query.query_map([run_id], |row| {
        let error = row.get("error")?;
        let answer: Option<String> = row.get("refused")?;
        Ok(Ask {
            question: applicant::question(row)?,
            refused: answer.map(|answer| Refused { answer, error }),
            is_open: row.get("is_open")?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The applications whose form waits for the answer to `key` and for no other.
pub fn sent_by(db: &Connection, key: &str) -> Result<Vec<Form>, StoreError> {
    forms(db, SENT_BY, [key])
}

/// The form of an application, when it has every answer it waited for.
pub fn answered(db: &Connection, application_id: &str) -> Result<Option<Form>, StoreError> {
    Ok(forms(db, ANSWERED, [application_id])?.pop())
}

/// Keeps that the candidate finishes the form by hand since `at`, or that the app may send it again.
/// Until then no answer sends it.
pub fn take_over(db: &Connection, application_id: &str, at: Option<i64>) -> Result<(), StoreError> {
    db.execute(TAKE_OVER, (application_id, at))?;
    Ok(())
}

pub fn is_taken_over(db: &Connection, application_id: &str) -> Result<bool, StoreError> {
    let taken = db.query_row(IS_TAKEN_OVER, [application_id], |row| row.get(0));
    Ok(taken.optional()?.unwrap_or(false))
}

/// The employers the candidate applied to with another application.
pub fn applied_to(db: &Connection, application_id: &str) -> Result<Vec<String>, StoreError> {
    let mut query = db.prepare(COMPANIES)?;
    let rows = query.query_map([application_id], |row| row.get(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn run(row: &Row<'_>) -> rusqlite::Result<Run> {
    Ok(Run {
        id: row.get("id")?,
        application_id: row.get("application_id")?,
        operation_id: row.get("operation_id")?,
        document_id: row.get("document_id")?,
        status: row.get("status")?,
        code: row.get("code")?,
        detail: row.get("detail")?,
        source_url: row.get("source_url")?,
        final_url: row.get("final_url")?,
        evidence_from: row.get("evidence_from")?,
        evidence: row.get("evidence")?,
        clicks: row.get("clicks")?,
        screenshots: row.get("screenshots")?,
        sends: row.get("sends")?,
        started_at: row.get("started_at")?,
        submitted_at: row.get("submitted_at")?,
        ended_at: row.get("ended_at")?,
    })
}
