//! The Applier: it fills the employer's own form for 1 application, sends it once, and reads what the
//! page says of it (`coding-agent/specs/11-applier.md`).

mod ask;
mod fill;
mod form;
mod rules;
mod run;
mod submit;
mod words;

use findsyoujobs_store::applications::{self, Stage};
use findsyoujobs_store::apply::{self, AnswerState, EvidenceFrom, Source, Status};
use findsyoujobs_store::documents;
use findsyoujobs_store::jobs;
use findsyoujobs_store::ops::{RequestedBy, Subject};
use findsyoujobs_store::{Connection, StoreError, holds};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::applicant::FormQuestion;
use crate::applications::ApplicationInput;
use crate::dispatch::Ctx;
use crate::documents::{Writing, is_going};
use crate::error::{CoreError, ErrorCode};
use crate::llm::holds::Hold;
use crate::settings::known;

pub(crate) use run::run;

/// The kind of operation that fills and sends 1 form.
pub const KIND: &str = "apply";

/// The input of an `apply` operation.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyTo {
    pub application_id: String,
}

/// The input of `apply.settle`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Settle {
    /// The run that the app could not confirm.
    pub run_id: String,
    /// Whether the employer has the application.
    pub sent: bool,
}

/// Where the sending of 1 application stands.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ApplicationForm {
    pub application_id: String,
    /// The operation that fills the form now.
    pub going: Option<Writing>,
    /// Every try, the newest first.
    pub runs: Vec<FormRun>,
    /// What the newest try asked the candidate, in the form's order.
    pub questions: Vec<AskedQuestion>,
    /// What the newest try put in the form, in the form's order.
    pub answers: Vec<FormAnswer>,
    /// Why the app can't fill the form now, or null when it can.
    pub refused: Option<ErrorCode>,
}

/// 1 question that a form waits for.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct AskedQuestion {
    #[serde(flatten)]
    pub question: FormQuestion,
    /// The answer that the form did not take, or null when it had none.
    pub refused: Option<RefusedAnswer>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct RefusedAnswer {
    pub answer: String,
    /// The form's own words for it, or empty when it said nothing.
    pub error: String,
}

/// 1 try to fill and send a form. A time is in milliseconds since 1970, UTC.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct FormRun {
    pub id: String,
    pub status: Status,
    /// Why it did not send, or null when it did or still goes on.
    pub code: Option<ErrorCode>,
    /// What the page or the app says of that.
    pub detail: String,
    /// The page where it ended.
    pub final_url: String,
    /// Who says what became of the form.
    pub evidence_from: Option<EvidenceFrom>,
    /// The page's own words for it.
    pub evidence: String,
    /// Where the pictures of the filled form are.
    pub folder: String,
    pub screenshots: u32,
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub started_at: i64,
    /// When it pressed the button that sends the form.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub submitted_at: Option<i64>,
}

/// 1 question of a form, and what the app put there.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct FormAnswer {
    pub section: String,
    pub label: String,
    pub required: bool,
    pub source: Source,
    pub answer: String,
    pub state: AnswerState,
}

fn folder_of(ctx: &Ctx, run_id: &str) -> std::path::PathBuf {
    ctx.data_dir.join("apply_runs").join(run_id)
}

/// Why the app can't fill the form of an application, in the state it has now.
fn refusal(db: &Connection, id: &str) -> Result<Option<(ErrorCode, String)>, StoreError> {
    let because = |code, detail: &str| Ok(Some((code, detail.to_owned())));
    let Some((application, _)) = applications::get(db, id)? else {
        return because(ErrorCode::UnknownApplication, id);
    };
    if application.is_sent {
        return because(
            ErrorCode::AlreadySent,
            "the employer has it, or may have it",
        );
    }
    if application.stage == Stage::Rejected {
        return because(ErrorCode::ApplicationRejected, "it stands in Rejected");
    }
    let job = jobs::get(db, &application.job_id)?;
    if job.is_some_and(|(job, _)| job.closed_at.is_some()) {
        return because(ErrorCode::PostingClosed, "the board closed the posting");
    }
    if application.url.is_none() {
        return because(ErrorCode::NoLink, "the job has no link to its posting");
    }
    let writing = documents::last_run(db, id, crate::documents::KIND)?;
    if documents::newest(db, id)?.is_none() && !writing.as_ref().is_some_and(is_going) {
        return because(ErrorCode::ResumeNotWritten, "the application has no resume");
    }
    Ok(None)
}

fn one(application_id: &str, job_id: &str) -> (Subject, Value) {
    let subject = Subject {
        job_id: Some(job_id.to_owned()),
        application_id: Some(application_id.to_owned()),
        ..Subject::default()
    };
    (subject, json!({ "application_id": application_id }))
}

/// Whether the app can fill the form of an application now, with no run of it on the way.
fn is_free(db: &Connection, id: &str) -> Result<bool, StoreError> {
    let last = documents::last_run(db, id, KIND)?;
    Ok(!last.as_ref().is_some_and(is_going) && refusal(db, id)?.is_none())
}

/// The forms that the answer to `key` lets go on.
pub(crate) fn answered(db: &Connection, key: &str) -> Result<Vec<(Subject, Value)>, StoreError> {
    let mut forms = Vec::new();
    for (id, job) in apply::answered(db, key)? {
        if is_free(db, &id)? {
            forms.push(one(&id, &job));
        }
    }
    Ok(forms)
}

/// Queues the filling and the sending of 1 form. While one is on the way, it queues nothing.
pub async fn start(ctx: Ctx, input: ApplicationInput) -> Result<ApplicationForm, CoreError> {
    let id = input.id.clone();
    if let Some((code, detail)) = ctx.store.read(move |db| refusal(db, &id)).await? {
        return Err(CoreError::new(code, detail));
    }
    let id = input.id.clone();
    let find = move |db: &_| {
        if !is_free(db, &id)? {
            return Ok(Vec::new());
        }
        let application = applications::get(db, &id)?;
        Ok(application
            .map(|(application, _)| one(&id, &application.job_id))
            .into_iter()
            .collect())
    };
    ctx.runner
        .submit_batch(KIND, RequestedBy::User, find)
        .await?;
    get(ctx, input).await
}

pub async fn get(ctx: Ctx, input: ApplicationInput) -> Result<ApplicationForm, CoreError> {
    let id = input.id.clone();
    let read = move |db: &_| {
        let last = documents::last_run(db, &id, KIND)?.filter(is_going);
        let hold = match &last {
            Some(run) => holds::of(db, &run.operation_id)?,
            None => None,
        };
        let runs = apply::of_application(db, &id)?;
        let (questions, answers) = match runs.first() {
            Some(run) => (apply::questions(db, &run.id)?, apply::answers(db, &run.id)?),
            None => (Vec::new(), Vec::new()),
        };
        Ok((refusal(db, &id)?, last, hold, runs, questions, answers))
    };
    let (refused, going, hold, runs, questions, answers) = ctx.store.read(read).await?;
    let refused = refused.map(|(code, _)| code);
    if refused == Some(ErrorCode::UnknownApplication) {
        return Err(CoreError::new(ErrorCode::UnknownApplication, input.id));
    }
    let going = match going {
        Some(run) => Some(Writing {
            operation_id: run.operation_id,
            state: run.state,
            waits_for: hold.map(Hold::of).transpose()?,
        }),
        None => None,
    };
    Ok(ApplicationForm {
        application_id: input.id,
        going,
        runs: runs
            .into_iter()
            .map(|run| {
                let code = run.code.as_deref();
                Ok(FormRun {
                    code: code.map(|code| known("code", code)).transpose()?,
                    folder: folder_of(&ctx, &run.id).to_string_lossy().into_owned(),
                    id: run.id,
                    status: run.status,
                    detail: run.detail,
                    final_url: run.final_url,
                    evidence_from: run.evidence_from,
                    evidence: run.evidence,
                    screenshots: run.screenshots,
                    started_at: run.started_at,
                    submitted_at: run.submitted_at,
                })
            })
            .collect::<Result<_, CoreError>>()?,
        questions: questions
            .into_iter()
            .map(|(question, refused)| {
                Ok(AskedQuestion {
                    question: FormQuestion::of(question)?,
                    refused: refused.map(|refused| RefusedAnswer {
                        answer: refused.answer,
                        error: refused.error,
                    }),
                })
            })
            .collect::<Result<_, CoreError>>()?,
        answers: answers
            .into_iter()
            .map(|answer| FormAnswer {
                section: answer.section,
                label: answer.label,
                required: answer.required,
                source: answer.source,
                answer: answer.answer,
                state: answer.state,
            })
            .collect(),
        refused,
    })
}

/// Keeps what the candidate found out about a submit that the app could not confirm. Only this lets
/// the app send that application again.
pub async fn settle(ctx: Ctx, input: Settle) -> Result<ApplicationForm, CoreError> {
    let (id, now) = (input.run_id.clone(), ctx.clock.now());
    let tell = move |db: &_| {
        let is_told = apply::tell(db, &id, input.sent, now)?;
        Ok(apply::get(db, &id)?.filter(|_| is_told))
    };
    let Some(run) = ctx.store.write(tell).await? else {
        let detail = format!("the run {} waits for no word", input.run_id);
        return Err(CoreError::new(ErrorCode::InvalidInput, detail));
    };
    let id = run.application_id;
    get(ctx, ApplicationInput { id }).await
}

/// Ends the runs that an earlier app left open, and starts those again that stopped before the click.
/// The app calls it once, after the runner's own recovery and before its queue starts.
pub async fn recover(ctx: &Ctx) -> Result<(), CoreError> {
    let now = ctx.clock.now();
    let code = ErrorCode::SubmitUnconfirmed.to_string();
    ctx.store
        .write(move |db| apply::recover(db, &code, now))
        .await?;
    let find = |db: &_| {
        let left = apply::to_resume(db)?;
        Ok(left.iter().map(|(id, job)| one(id, job)).collect())
    };
    ctx.runner.submit_batch(KIND, RequestedBy::App, find).await
}
