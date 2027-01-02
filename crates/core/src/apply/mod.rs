//! The Applier: it fills the employer's own form for 1 application, sends it once, and reads what the
//! page says of it (`coding-agent/specs/11-applier.md`).

mod ask;
mod change;
mod code;
mod contact;
mod fill;
mod form;
pub mod page;
mod rules;
mod run;
mod steps;
mod submit;
mod unsent;
mod waits;
mod words;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use findsyoujobs_store::applications::{self, Stage};
use findsyoujobs_store::apply::{self, AnswerState, EvidenceFrom, Form, Source, Status};
use findsyoujobs_store::chats::Level;
use findsyoujobs_store::documents;
use findsyoujobs_store::jobs;
use findsyoujobs_store::ops::{self, Moved, New, RequestedBy, Subject};
use findsyoujobs_store::{Connection, StoreError, holds, new_id};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::app::NoOutput;
use crate::applicant::FormQuestion;
use crate::applications::{ApplicationInput, ResumeState};
use crate::dispatch::{Caller, Ctx};
use crate::documents::{Writing, is_going};
use crate::error::{CoreError, ErrorCode};
use crate::link;
use crate::llm::holds::Hold;
use crate::settings::known;

pub use change::{ChangeField, ChangeStands, ChangedField, change};
pub use code::{CodeStep, CodeWanted, Codes, TypedCode, answer, wait_for_code};
pub(crate) use form::mouse;
pub(crate) use run::run;
pub(crate) use steps::Ahead;
pub use steps::{FieldState, RunStep, RunStepState, RunSteps, StepField, StepKind, steps};
pub(crate) use unsent::may_send;
pub(crate) use waits::Wait;
pub use waits::{RunWants, Waits};

/// The kind of operation that fills and sends 1 form.
pub const KIND: &str = "apply";

/// The input of an `apply` operation.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ApplyTo {
    pub application_id: String,
    /// Whether it presses the last button, or only fills the form.
    pub sends: bool,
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

/// The input of `apply.pause`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PauseForm {
    pub id: String,
    /// Whether the app stops before it presses Submit.
    pub is_on: bool,
}

/// The input of `apply.show_pictures`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ShowPictures {
    /// The run that filled the form.
    pub run_id: String,
}

/// Where the sending of 1 application stands.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ApplicationForm {
    pub application_id: String,
    /// The operation that fills the form now.
    pub going: Option<Writing>,
    /// The mailed code that the form waits for now. The run goes on once `apply.code` brings it.
    pub code: Option<CodeWanted>,
    /// Every try, the newest first.
    pub runs: Vec<FormRun>,
    /// What the newest try asked the candidate, in the form's order.
    pub questions: Vec<AskedQuestion>,
    /// What the newest try put in the form, in the form's order.
    pub answers: Vec<FormAnswer>,
    /// Why the app can't fill the form now, or null when it can.
    pub refused: Option<ErrorCode>,
    /// Whether the user went to finish it by hand. Then no answer sends it.
    pub is_taken_over: bool,
}

/// 1 question that a form waits for.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct AskedQuestion {
    #[serde(flatten)]
    pub question: FormQuestion,
    /// The answer that the form did not take, or null when it had none.
    pub refused: Option<RefusedAnswer>,
    /// Whether the form still waits for an answer that it did not refuse.
    pub is_open: bool,
    /// What the candidate typed and has not saved, or null. Casey gets null.
    pub draft: Option<String>,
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

fn one(application_id: &str, job_id: &str, sends: bool) -> (Subject, Value) {
    let subject = Subject {
        job_id: Some(job_id.to_owned()),
        application_id: Some(application_id.to_owned()),
        ..Subject::default()
    };
    let input = json!({ "application_id": application_id, "sends": sends });
    (subject, input)
}

/// Whether the app can fill the form of an application now, with no run of it on the way.
fn is_free(db: &Connection, id: &str) -> Result<bool, StoreError> {
    let last = documents::last_run(db, id, KIND)?;
    Ok(!last.as_ref().is_some_and(is_going) && refusal(db, id)?.is_none())
}

/// Whether an answer may send the form of an application, whose resume is as new as the candidate's.
fn may_go_on(db: &Connection, id: &str) -> Result<bool, StoreError> {
    let application = applications::get(db, id)?;
    let is_old = application
        .is_some_and(|(row, _)| matches!(ResumeState::of(&row), Some(ResumeState::OutOfDate)));
    Ok(!is_old && refusal(db, id)?.is_none())
}

/// The next run of a form, which sends it when the last one was to.
fn again(form: Form) -> (Subject, Value) {
    one(&form.application_id, &form.job_id, form.sends)
}

/// Those of the forms that [`may_go_on`].
fn ready(db: &Connection, forms: Vec<Form>) -> Result<Vec<Form>, StoreError> {
    let mut ready = Vec::new();
    for form in forms {
        if may_go_on(db, &form.application_id)? {
            ready.push(form);
        }
    }
    Ok(ready)
}

type Queue = Vec<(Subject, Value)>;

/// The employers whose form the answer to `key` sends, once it is kept, and what to queue for that. A
/// form on its way needs nothing, because the end of its operation asks [`next`]. When the answer's
/// caller `may_send` nothing, each form is only filled.
pub(crate) fn answered(
    db: &Connection,
    key: &str,
    may_send: bool,
) -> Result<(Vec<String>, Queue), StoreError> {
    let (mut companies, mut forms) = (Vec::new(), Vec::new());
    for mut form in ready(db, apply::sent_by(db, key)?)? {
        if apply::answered(db, &form.application_id)?.is_none() {
            continue;
        }
        form.sends &= may_send;
        if form.sends {
            companies.push(form.company.clone());
        }
        if is_free(db, &form.application_id)? {
            forms.push(again(form));
        }
    }
    Ok((companies, forms))
}

/// What to queue in the write that ends an operation: the same form again, when the candidate answered
/// meanwhile all that it asked.
pub(crate) fn next(db: &Connection, ended: &Moved, now: i64) -> Result<Option<New>, StoreError> {
    if ended.kind == KIND
        && let Some(ops::Operation { subject, .. }) = ops::get(db, &ended.id)?
        && let Some(id) = subject.application_id
        && let Some(form) = apply::answered(db, &id)?
        && may_go_on(db, &id)?
    {
        let (subject, input) = again(form);
        return Ok(Some(New {
            id: new_id(),
            kind: KIND.to_owned(),
            requested_by: RequestedBy::App,
            subject,
            input,
            retry_of: None,
            batch_id: None,
            parent_id: None,
            created_at: now,
        }));
    }
    Ok(None)
}

/// The employers whose form an answer to `key` sends, but not that of the application `own`.
pub(crate) fn sends(
    db: &Connection,
    key: &str,
    own: Option<&str>,
) -> Result<Vec<String>, StoreError> {
    let forms = ready(db, apply::sent_by(db, key)?)?.into_iter();
    let others = forms.filter(|form| form.sends && own != Some(&form.application_id));
    Ok(others.map(|form| form.company).collect())
}

pub(crate) fn due(db: &Connection, id: &str) -> Result<Option<(Subject, Value)>, StoreError> {
    if !is_free(db, id)? || apply::is_taken_over(db, id)? {
        return Ok(None);
    }
    filling(db, id, true)
}

fn filling(db: &Connection, id: &str, sends: bool) -> Result<Option<(Subject, Value)>, StoreError> {
    let application = applications::get(db, id)?;
    Ok(application.map(|(application, _)| one(id, &application.job_id, sends)))
}

/// Queues the filling and the sending of 1 form. While one is on the way, it queues nothing. For a
/// chat of Casey's that sends nothing, the form is only filled. A form that is sent waits for no
/// referral any more.
pub async fn start(ctx: Ctx, input: ApplicationInput) -> Result<ApplicationForm, CoreError> {
    let id = input.id.clone();
    if let Some((code, detail)) = ctx.store.read(move |db| refusal(db, &id)).await? {
        return Err(CoreError::new(code, detail));
    }
    let id = input.id.clone();
    let sends = match &ctx.caller {
        Caller::User => true,
        Caller::Agent(turn) => turn.level == Level::Autopilot,
    };
    let (by, now) = (ctx.caller.requested_by(), ctx.clock.now());
    let find = move |db: &_| {
        let stage = applications::get(db, &id)?.map(|(application, _)| application.stage);
        if sends && stage == Some(Stage::SeekingReferral) {
            applications::change_stage(db, &id, Stage::Queued, by, now)?;
        }
        if !is_free(db, &id)? {
            return Ok(Vec::new());
        }
        apply::take_over(db, &id, None)?;
        Ok(filling(db, &id, sends)?.into_iter().collect())
    };
    ctx.runner.submit_batch(KIND, &ctx.caller, find).await?;
    get(ctx, input).await
}

/// Leaves a form to the candidate, who finishes it in their own browser. Only [`start`] lets the app
/// send it after that. While the app fills it, this fails.
pub async fn take_over(ctx: Ctx, input: ApplicationInput) -> Result<ApplicationForm, CoreError> {
    let (id, now) = (input.id.clone(), ctx.clock.now());
    let take = move |db: &_| {
        let last = documents::last_run(db, &id, KIND)?;
        if last.as_ref().is_some_and(is_going) {
            return Ok(false);
        }
        apply::take_over(db, &id, Some(now)).map(|()| true)
    };
    if !ctx.store.write(take).await? {
        return Err(CoreError::new(ErrorCode::FormOnItsWay, input.id));
    }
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
        let asked = questions.into_iter().map(|ask| {
            let sends = sends(db, &ask.question.key, Some(&id))?;
            Ok((ask, sends))
        });
        let asked = asked.collect::<Result<Vec<_>, StoreError>>()?;
        let now = (last, hold, apply::is_taken_over(db, &id)?);
        Ok((refusal(db, &id)?, now, runs, asked, answers))
    };
    let (refused, (going, hold, is_taken_over), runs, questions, answers) =
        ctx.store.read(read).await?;
    let is_candidate = matches!(ctx.caller, Caller::User);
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
        code: ctx.codes.wanted(&input.id),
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
                    detail: ctx.caller.page_words(run.detail),
                    final_url: run.final_url,
                    evidence_from: run.evidence_from,
                    evidence: ctx.caller.page_words(run.evidence),
                    screenshots: run.screenshots,
                    started_at: run.started_at,
                    submitted_at: run.submitted_at,
                })
            })
            .collect::<Result<_, CoreError>>()?,
        questions: questions
            .into_iter()
            .map(|(ask, sends)| {
                Ok(AskedQuestion {
                    question: FormQuestion::of(ask.question, sends),
                    refused: ask.refused.map(|refused| RefusedAnswer {
                        answer: refused.answer,
                        error: refused.error,
                    }),
                    is_open: ask.is_open,
                    draft: ask.draft.filter(|_| is_candidate),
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
        is_taken_over,
    })
}

/// The output of `apply.picture`.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct LastPicture {
    /// Null while no run took one.
    pub picture: Option<FormPicture>,
}

/// The last picture of a form that the app filled.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct FormPicture {
    /// The PNG file in base64.
    pub png: String,
    /// When its run ended, or when it began while it goes on.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub at: i64,
}

/// Reads the last picture of the newest run that took one.
pub async fn picture(ctx: Ctx, input: ApplicationInput) -> Result<LastPicture, CoreError> {
    let read = move |db: &_| apply::of_application(db, &input.id);
    let runs = ctx.store.read(read).await?;
    let Some(run) = runs.into_iter().find(|run| run.screenshots > 0) else {
        return Ok(LastPicture { picture: None });
    };
    let path = folder_of(&ctx, &run.id).join(format!("{}.png", run.screenshots));
    let gone = |error: String| CoreError::new(ErrorCode::StoreFailed, error);
    let bytes = tokio::task::spawn_blocking(move || std::fs::read(path))
        .await
        .map_err(|error| gone(error.to_string()))?
        .map_err(|error| gone(error.to_string()))?;
    Ok(LastPicture {
        picture: Some(FormPicture {
            png: STANDARD.encode(bytes),
            at: run.ended_at.unwrap_or(run.started_at),
        }),
    })
}

/// Keeps what the candidate found out about a submit that the app could not confirm. Only this lets
/// the app send that application again. A run that waits for the candidate goes on when they say that nothing
/// went out.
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
    ctx.told.notify_waiters();
    ctx.live.changed();
    let id = run.application_id;
    get(ctx, ApplicationInput { id }).await
}

/// Asks the app to stop before it presses Submit on the form of an application, or takes that back while the app is
/// not there yet. A later run of the same form keeps it.
pub async fn pause(ctx: Ctx, input: PauseForm) -> Result<NoOutput, CoreError> {
    let id = input.id.clone();
    let keep = move |db: &_| apply::pause(db, &id, input.is_on);
    if !ctx.store.write(keep).await? {
        return Err(CoreError::new(ErrorCode::UnknownApplication, input.id));
    }
    ctx.live.changed();
    Ok(NoOutput {})
}

/// Opens the folder that holds the pictures of 1 run. Only a run that the app knows has one.
pub async fn show_pictures(ctx: Ctx, input: ShowPictures) -> Result<NoOutput, CoreError> {
    let id = input.run_id;
    let Some(run) = ctx.store.read(move |db| apply::get(db, &id)).await? else {
        return Err(CoreError::new(
            ErrorCode::InvalidInput,
            "the app knows no such run",
        ));
    };
    let folder = folder_of(&ctx, &run.id);
    link::opened(move || (ctx.open_folder)(&folder))
        .await
        .map(|()| NoOutput {})
        .map_err(|reason| CoreError::new(ErrorCode::FolderNotOpened, reason))
}

/// Ends the runs that an earlier app left open, and starts those again that stopped before the click.
/// The app calls it once, after the runner's own recovery and before its queue starts.
pub async fn recover(ctx: &Ctx) -> Result<(), CoreError> {
    let now = ctx.clock.now();
    ctx.store.write(move |db| apply::recover(db, now)).await?;
    let find = |db: &_| {
        let left = ready(db, apply::to_resume(db)?)?.into_iter();
        Ok(left.map(again).collect())
    };
    ctx.runner.submit_batch(KIND, RequestedBy::App, find).await
}
