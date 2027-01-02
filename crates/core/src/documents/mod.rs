//! The resume the app writes for 1 application (`coding-agent/specs/07-tailoring.md`).

mod export;
mod tailor;

use findsyoujobs_docs::{Changes, Finding, MAX_TEXT_BYTES, Master, changes, html};
use findsyoujobs_store::applications::{self, Application as Tracked};
use findsyoujobs_store::documents::{self, Document as Row, Run};
use findsyoujobs_store::jobs::{self, Job};
use findsyoujobs_store::ops::{State, Subject};
use findsyoujobs_store::resume::{self, Resume};
use findsyoujobs_store::{Connection, StoreError, holds};
#[cfg(feature = "schema")]
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::applications::{self as tracker, Application, ApplicationInput};
use crate::clock::Deadline;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::event::an_operation_ended;
use crate::jobs::{JobInput, seen};
use crate::llm::Kind;
use crate::llm::holds::Hold;
use crate::scoring::Missing;
use crate::settings::{known, stored};

pub use export::{ExportedFile, pdf as export_pdf};
pub(crate) use export::{keep, printed};
pub(crate) use tailor::run;

/// The kind of operation that writes 1 tailored resume.
pub const KIND: &str = "tailor";

const MOST_GUIDANCE_CHARACTERS: usize = 2_000;

/// The input of `documents.generate`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Generate {
    pub application_id: String,
    /// What this version should do differently, in the candidate's own words. It adds no fact.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub guidance: String,
}

/// The document that `documents.export_pdf` is about.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DocumentInput {
    pub id: String,
}

/// The input of `documents.update`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct EditDocument {
    pub id: String,
    pub markdown: String,
}

/// The resume of 1 application, and where the writing of it stands.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ApplicationResume {
    pub application_id: String,
    /// The newest one that passed every check, or null before the first.
    pub document: Option<TailoredResume>,
    /// The operation that writes a new one now.
    pub writing: Option<Writing>,
    /// How the last writing ended, when it gave no resume.
    pub failed: Option<FailedWriting>,
    /// Why the app can't write one now, or null when it can.
    pub refused: Option<ErrorCode>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Writing {
    /// `operations.cancel` stops it.
    pub operation_id: String,
    pub state: State,
    /// What it waits for before it goes on, or null.
    pub waits_for: Option<Hold>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct FailedWriting {
    /// `failed`, `cancelled` or `interrupted`.
    pub state: State,
    pub code: Option<ErrorCode>,
    /// What the candidate asked of it.
    pub guidance: String,
    /// What the checks found, when they held the resume back.
    pub findings: Vec<Finding>,
}

/// A tailored resume.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct TailoredResume {
    pub id: String,
    pub markdown: String,
    /// The same text as HTML. Every tag in it is the app's own, and the PDF has the same ones.
    pub html: String,
    /// What it does differently from the candidate's own resume.
    pub changes: Changes,
    /// What the model says about its choice.
    pub notes: Vec<String>,
    pub guidance: String,
    /// The model that chose the lines, by the provider's name for it.
    pub model: String,
    /// What its calls cost in US dollars, or null when nobody knows.
    #[cfg_attr(feature = "schema", schemars(schema_with = "dollars"))]
    pub cost_usd: Option<f64>,
    /// The candidate changed their own resume after this one was written.
    pub is_out_of_date: bool,
    /// Milliseconds since 1970, UTC, as every time here.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub created_at: i64,
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub edited_at: Option<i64>,
}

/// What a tailored resume is made from.
struct Material {
    job: Job,
    resume: Resume,
    master: Master,
}

impl Material {
    /// What there is for this job, or why the app can't write a resume for it.
    fn of_job(db: &Connection, job_id: &str) -> Result<Result<Self, CoreError>, StoreError> {
        let refused = |code, detail: &str| Ok(Err(CoreError::new(code, detail)));
        let Some((job, _)) = jobs::get(db, job_id)? else {
            return refused(ErrorCode::UnknownJob, job_id);
        };
        if let Err(error) = Missing::refuse(Missing::find(db, Kind::Tailor)?) {
            return Ok(Err(error));
        }
        if job.closed_at.is_some() {
            return refused(ErrorCode::PostingClosed, "the board closed the posting");
        }
        if job.description.trim().is_empty() {
            return refused(
                ErrorCode::PostingEmpty,
                "the app keeps no text of the posting",
            );
        }
        let Some(resume) = resume::get(db)? else {
            return refused(ErrorCode::NoResume, "the app keeps no resume");
        };
        let Some(master) = Master::read(&resume.source.markdown) else {
            return refused(ErrorCode::ResumeFlat, "the resume has no section");
        };
        Ok(Ok(Self {
            job,
            resume,
            master,
        }))
    }

    fn of_application(db: &Connection, id: &str) -> Result<Result<Self, CoreError>, StoreError> {
        match applications::get(db, id)? {
            Some((application, _)) => Self::of_job(db, &application.job_id),
            None => Ok(Err(CoreError::new(ErrorCode::UnknownApplication, id))),
        }
    }
}

fn one(job_id: &str, application_id: &str, guidance: &str) -> (Subject, Value) {
    let subject = Subject {
        job_id: Some(job_id.to_owned()),
        application_id: Some(application_id.to_owned()),
        ..Subject::default()
    };
    let input = json!({ "application_id": application_id, "guidance": guidance });
    (subject, input)
}

pub(crate) fn is_going(run: &Run) -> bool {
    matches!(run.state, State::Queued | State::Running | State::Waiting)
}

/// Starts the application of a job and queues its resume, both or none. A job that has an
/// application gives that one back, and nothing is queued. A role that has one through another
/// posting is refused.
pub async fn apply(ctx: Ctx, input: JobInput) -> Result<Application, CoreError> {
    let id = input.id.clone();
    let read = move |db: &_| {
        let is_trashed = jobs::get(db, &id)?.is_some_and(|(job, _)| job.trashed_at.is_some());
        let is_tracked = applications::of_job(db, &id)?.is_some();
        Ok((is_trashed, is_tracked, Material::of_job(db, &id)?))
    };
    let (is_trashed, is_tracked, material) = ctx.store.read(read).await?;
    if !is_tracked {
        material?;
        if is_trashed {
            let detail = "the job is in the trash";
            return Err(CoreError::new(ErrorCode::InvalidInput, detail));
        }
        the_stopped_writing_ended(&ctx, &input.id).await?;
        let (id, by, now) = (input.id.clone(), ctx.caller.requested_by(), ctx.clock.now());
        let leaves = ctx.leaves.clone();
        let start = move |db: &_| {
            let seen = || {
                let (mut seen, tracked) = (seen(db, &id)?, applications::of_job(db, &id)?);
                seen["application"] = json!(tracked);
                Ok(seen)
            };
            let started = leaves.with(db, seen, || applications::start(db, &id, by, now))?;
            let Some(application) = started else {
                return Ok(Vec::new());
            };
            let has_resume = documents::newest(db, &application)?.is_some();
            let new = (!has_resume).then(|| one(&id, &application, ""));
            Ok(new.into_iter().collect())
        };
        ctx.runner.submit_batch(KIND, &ctx.caller, start).await?;
    }
    let (id, now) = (input.id.clone(), ctx.clock.now());
    let read = move |db: &_| {
        let application = applications::of_job(db, &id)?;
        application.map_or(Ok(None), |id| tracker::find(db, &id, now))
    };
    let started = ctx.store.read(read).await?;
    started
        .ok_or_else(|| CoreError::new(ErrorCode::AlreadyTracked, input.id))?
        .told(&ctx)
}

/// Brings back an application that was removed or archived. If the app stopped the writing of its resume
/// for that, it starts again.
pub async fn restore(ctx: Ctx, input: ApplicationInput) -> Result<Application, CoreError> {
    the_stopped_writing_ended(&ctx, &input.id).await?;
    let (id, leaving) = (input.id.clone(), ctx.clone());
    let restore = move |db: &_| {
        let back = || {
            let stopped = applications::restore(db, &id)?;
            match applications::is_removed(db, &id)? {
                true => Err(CoreError::new(ErrorCode::AlreadyTracked, &id).into()),
                false => Ok(stopped),
            }
        };
        let stopped = leaving
            .leaves
            .with(db, || tracker::seen(&leaving, db, &id), back)?;
        let again = stopped.map(|writing| one(&writing.job_id, &id, &writing.guidance));
        Ok(again.into_iter().collect())
    };
    ctx.runner.submit_batch(KIND, &ctx.caller, restore).await?;
    let (id, now) = (input.id.clone(), ctx.clock.now());
    let found = ctx
        .store
        .read(move |db| tracker::find(db, &id, now))
        .await?;
    tracker::known(&ctx, found, input.id)
}

async fn the_stopped_writing_ended(ctx: &Ctx, id: &str) -> Result<(), CoreError> {
    let mut events = ctx.events.subscribe();
    let ended = async {
        loop {
            let id = id.to_owned();
            let once_it_left = move |db: &_| applications::is_stopping(db, &id);
            if !ctx.store.write(once_it_left).await? {
                return Ok(());
            }
            an_operation_ended(&mut events).await?;
        }
    };
    let unsaved = |_| {
        let detail = "the store did not keep the end of the stopped writing";
        CoreError::new(ErrorCode::StoreFailed, detail)
    };
    let ended = ctx.clock.within(Deadline::STOP_SAVED, ended).await;
    ended.map_err(unsaved)?
}

/// Queues a new resume for an application. The one before it stays until the new one passes every
/// check.
pub async fn generate(ctx: Ctx, input: Generate) -> Result<ApplicationResume, CoreError> {
    let guidance = input.guidance.trim().to_owned();
    if guidance.chars().count() > MOST_GUIDANCE_CHARACTERS {
        let detail = format!("the guidance has over {MOST_GUIDANCE_CHARACTERS} characters");
        return Err(CoreError::new(ErrorCode::InvalidInput, detail));
    }
    let id = input.application_id.clone();
    let read = move |db: &_| {
        let last = documents::last_run(db, &id, KIND)?;
        Ok((Material::of_application(db, &id)?, last))
    };
    let (material, last) = ctx.store.read(read).await?;
    let job_id = material?.job.id;
    if last.as_ref().is_some_and(is_going) {
        let detail = "a resume for this application is on the way";
        return Err(CoreError::new(ErrorCode::InvalidInput, detail));
    }
    let id = input.application_id.clone();
    let find = move |db: &_| {
        let last = documents::last_run(db, &id, KIND)?;
        let is_free = !last.as_ref().is_some_and(is_going);
        Ok(is_free
            .then(|| one(&job_id, &id, &guidance))
            .into_iter()
            .collect())
    };
    ctx.runner.submit_batch(KIND, &ctx.caller, find).await?;
    let id = input.application_id;
    get(ctx, ApplicationInput { id }).await
}

pub async fn get(ctx: Ctx, input: ApplicationInput) -> Result<ApplicationResume, CoreError> {
    let id = input.id.clone();
    let read = move |db: &_| {
        let last = documents::last_run(db, &id, KIND)?;
        let hold = match &last {
            Some(run) => holds::of(db, &run.operation_id)?,
            None => None,
        };
        Ok((
            Material::of_application(db, &id)?.err(),
            documents::newest(db, &id)?,
            last,
            hold,
            resume::get(db)?.map(|resume| resume.version),
        ))
    };
    let (refused, newest, last, hold, version) = ctx.store.read(read).await?;
    let refused = refused.map(|error| error.code());
    if refused == Some(ErrorCode::UnknownApplication) {
        return Err(CoreError::new(ErrorCode::UnknownApplication, input.id));
    }
    let written_by = newest.as_ref().map(|row| &row.written.operation_id);
    let last = last.filter(|run| Some(&run.operation_id) != written_by);
    let (mut writing, mut failed) = (None, None);
    match last {
        Some(run) if is_going(&run) => {
            writing = Some(Writing {
                operation_id: run.operation_id,
                state: run.state,
                waits_for: hold.map(Hold::of).transpose()?,
            });
        }
        Some(run) => {
            let code = run.error_code.as_deref();
            failed = Some(FailedWriting {
                state: run.state,
                code: code.map(|code| known("error_code", code)).transpose()?,
                guidance: stored::<Generate>("input", run.input)?.guidance,
                findings: match run.findings {
                    Some(findings) => stored("findings", findings)?,
                    None => Vec::new(),
                },
            });
        }
        None => {}
    }
    Ok(ApplicationResume {
        application_id: input.id,
        document: newest
            .map(|row| TailoredResume::of(row, version))
            .transpose()?,
        writing,
        failed,
        refused,
    })
}

impl TailoredResume {
    fn of(row: Row, resume_version: Option<u32>) -> Result<Self, CoreError> {
        let written = row.written;
        Ok(Self {
            id: row.id,
            html: html(&written.markdown),
            changes: changes(&written.resume_markdown, &written.markdown),
            markdown: written.markdown,
            notes: stored("notes", written.notes)?,
            guidance: written.guidance,
            model: written.model,
            cost_usd: row.cost_usd,
            is_out_of_date: resume_version.is_some_and(|now| now > written.resume_version),
            created_at: row.created_at,
            edited_at: row.edited_at,
        })
    }
}

/// Replaces the text of the newest resume with the candidate's own. The app does not judge it.
pub async fn update(ctx: Ctx, input: EditDocument) -> Result<ApplicationResume, CoreError> {
    if input.markdown.trim().is_empty() {
        let detail = "the resume has no text";
        return Err(CoreError::new(ErrorCode::InvalidInput, detail));
    }
    if input.markdown.len() > MAX_TEXT_BYTES {
        let detail = format!("the most is {MAX_TEXT_BYTES} bytes of text");
        return Err(CoreError::new(ErrorCode::DocTooLarge, detail));
    }
    let (id, by, now) = (input.id.clone(), ctx.caller.requested_by(), ctx.clock.now());
    let edit = move |db: &_| {
        let found = documents::get(db, &id)?;
        if found.as_ref().is_some_and(|row| !row.is_superseded) {
            documents::edit(db, &id, &input.markdown, by, now)?;
        }
        Ok(found)
    };
    let Some(row) = ctx.store.write(edit).await? else {
        return Err(CoreError::new(ErrorCode::UnknownDocument, input.id));
    };
    if row.is_superseded {
        return Err(CoreError::new(ErrorCode::DocumentSuperseded, input.id));
    }
    let id = row.written.application_id;
    get(ctx, ApplicationInput { id }).await
}

async fn found(ctx: &Ctx, id: String) -> Result<(Row, Tracked), CoreError> {
    let wanted = id.clone();
    let read = move |db: &_| {
        let Some(row) = documents::get(db, &wanted)? else {
            return Ok(None);
        };
        let application = applications::get(db, &row.written.application_id)?;
        Ok(application.map(|(application, _)| (row, application)))
    };
    let found = ctx.store.read(read).await?;
    found.ok_or_else(|| CoreError::new(ErrorCode::UnknownDocument, id))
}

#[cfg(feature = "schema")]
fn dollars(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": ["number", "null"] })
}
