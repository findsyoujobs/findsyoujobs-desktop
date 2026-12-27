//! How well a job fits the candidate (`coding-agent/specs/06-scoring.md`).

mod llm;

use findsyoujobs_store::jobs::{self, Pick, Score};
use findsyoujobs_store::ops::{self, RequestedBy, Subject};
use findsyoujobs_store::{Connection, StoreError, holds, llm as models, resume};
#[cfg(feature = "schema")]
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::app::NoInput;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::jobs::{Job, JobInput, JobQuery, get, query};
use crate::llm::holds::Hold;
use crate::llm::{Kind, complete};
use crate::runner::kinds::OpCtx;
use crate::scan::{self, ScanInput};
use crate::settings::{known, stored};

/// The kind of operation that scores 1 job.
pub const KIND: &str = "score";

/// A shorter description says too little to judge a job by.
const MIN_DESCRIPTION: usize = 200;

/// The input of `scoring.score`: 1 job and the resume it is judged against, as text.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ScoreInput {
    /// The resume, in markdown.
    pub resume: String,
    pub posting: PostingText,
    /// What the candidate wants, in their own words: locations, roles, work authorization.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub preferences: String,
}

/// A job as its posting words it.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PostingText {
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub company: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub location: String,
    pub description: String,
}

/// How well 1 job fits the candidate.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct JobScore {
    /// From 0 to 100.
    #[cfg_attr(feature = "schema", schemars(range(max = 100)))]
    pub score: u8,
    pub method: Method,
    /// Up to 3 that fit and then up to 3 gaps, the most useful of each first, and never none.
    pub reasons: Vec<Reason>,
    /// The match table, the gaps and what changed the score, in markdown.
    pub breakdown_md: String,
    /// The axes the method could judge. One it could not judge is absent.
    pub factors: Vec<Factor>,
    /// The model that answered, by the provider's name for it.
    pub model: String,
    /// What the call cost in US dollars, or null when nobody knows.
    #[cfg_attr(feature = "schema", schemars(schema_with = "dollars"))]
    pub cost_usd: Option<f64>,
}

/// 1 fact behind a score.
#[derive(Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Reason {
    pub kind: ReasonKind,
    pub text: String,
    /// The words of the posting that it is about.
    pub quote: String,
}

/// Whether the resume shows what the posting asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ReasonKind {
    Fit,
    Gap,
}

/// How a score was made.
#[derive(Clone, Copy, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Llm,
}

/// 1 axis of a score.
#[derive(Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Factor {
    pub axis: Axis,
    /// From 0 to 1, where 1 is a full match.
    pub value: f64,
    pub evidence: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    HardRequirements,
    CoreStack,
    Years,
    Level,
    LocationPreference,
    Logistics,
    NiceToHaves,
}

/// Asks the connected model for the score. It stores nothing.
pub async fn score(ctx: Ctx, input: ScoreInput) -> Result<JobScore, CoreError> {
    if input.resume.trim().is_empty() {
        return Err(CoreError::new(
            ErrorCode::InvalidInput,
            "the resume is empty",
        ));
    }
    let length = input.posting.description.trim().chars().count();
    if length < MIN_DESCRIPTION {
        return Err(CoreError::new(
            ErrorCode::InvalidInput,
            format!("the description has {length} characters, and a score needs {MIN_DESCRIPTION}"),
        ));
    }
    let reply = complete(&ctx, &llm::request(&input)).await?;
    llm::read(reply, &input.posting)
}

/// How well a job of the list fits the user's resume.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Fit {
    /// From 0 to 100.
    #[cfg_attr(feature = "schema", schemars(range(max = 100)))]
    pub score: u8,
    /// Up to 3 that fit and then up to 3 gaps, and never none.
    pub reasons: Vec<Reason>,
    /// The axes the model could judge.
    pub factors: Vec<Factor>,
    /// The match table, the gaps and what changed the score, in markdown.
    pub breakdown_md: String,
    /// The model that answered, by the provider's name for it.
    pub model: String,
    /// Milliseconds since 1970, UTC.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub scored_at: i64,
    /// What changed after the score, or null while it stands.
    pub out_of_date: Option<Changed>,
}

/// What makes a score old.
#[derive(Clone, Copy, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Changed {
    Posting,
    Resume,
}

impl Fit {
    pub(crate) fn of(
        score: Score,
        is_current: bool,
        has_posting_changed: bool,
    ) -> Result<Self, CoreError> {
        Ok(Self {
            score: score.score,
            reasons: stored("score_reasons", score.reasons)?,
            factors: stored("score_factors", score.factors)?,
            breakdown_md: score.breakdown_md,
            model: score.model,
            scored_at: score.scored_at,
            out_of_date: match (is_current, has_posting_changed) {
                (true, _) => None,
                (false, true) => Some(Changed::Posting),
                (false, false) => Some(Changed::Resume),
            },
        })
    }
}

/// The input of `scoring.run`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ScoreJobs {
    /// The tab, the filters and the order of the list. The run takes the jobs on every page, and the older ones
    /// only while the user sees them.
    pub jobs: JobQuery,
    /// The number of jobs that the user agreed to pay for, which `jobs.list` gives as `to_score`. If a scan goes
    /// on, the jobs that it adds to the list join the run beyond this number.
    pub most: u32,
}

/// Where the scoring of the jobs stands.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Scoring {
    /// What the user must set before a job can be scored.
    pub missing: Option<Missing>,
    /// The run that goes on, or null.
    pub run: Option<ScoringRun>,
    /// Why the last run stopped before its end, when every call after it would fail too.
    pub stopped_by: Option<ErrorCode>,
    /// How the last run ended, while some of its jobs still need a score.
    pub ended: Option<ScoringEnd>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ScoringEnd {
    /// How many of its jobs got their score in it.
    pub scored: u32,
    /// How many of its jobs a new run would score, wherever the list shows them.
    pub left: u32,
    /// What cut the run short, or null when its calls failed.
    pub by: Option<EndedBy>,
}

#[derive(Clone, Copy, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum EndedBy {
    User,
    /// The app closed during its last calls.
    Quit,
}

#[derive(Clone, Copy, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Missing {
    Resume,
    Model,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ScoringRun {
    /// How many of its jobs ended, with or without a score.
    pub done: u32,
    pub total: u32,
    /// What all of its other jobs wait for, or null while 1 of them goes on.
    pub waits_for: Option<Hold>,
    /// Whether a scan goes on whose new jobs join it.
    pub follows_scan: bool,
}

impl Missing {
    /// What the work `kind` needs and does not have.
    pub(crate) fn find(db: &Connection, kind: Kind) -> Result<Option<Self>, StoreError> {
        if resume::get(db)?.is_none() {
            return Ok(Some(Self::Resume));
        }
        let route = models::route(db, kind.name())?;
        Ok(route.provider.is_none().then_some(Self::Model))
    }

    pub(crate) fn refuse(missing: Option<Self>) -> Result<(), CoreError> {
        match missing {
            Some(Self::Resume) => Err(no_resume()),
            Some(Self::Model) => {
                let detail = "no model does this work";
                Err(CoreError::new(ErrorCode::NoModel, detail))
            }
            None => Ok(()),
        }
    }
}

pub(crate) fn no_resume() -> CoreError {
    CoreError::new(ErrorCode::NoResume, "the app keeps no resume")
}

fn one(id: String) -> (Subject, Value) {
    let input = json!({ "id": id });
    let subject = Subject {
        job_id: Some(id),
        ..Subject::default()
    };
    (subject, input)
}

/// Queues 1 operation for each job of the list that needs a score. A scan that goes on keeps the query, so
/// [`join`] adds its new jobs.
pub async fn run(ctx: Ctx, input: ScoreJobs) -> Result<Scoring, CoreError> {
    let missing = |db: &_| Missing::find(db, Kind::Score);
    Missing::refuse(ctx.store.read(missing).await?)?;
    let scan = json!(ScanInput {
        scores: Some(JobQuery {
            shown: None,
            ..input.jobs.clone()
        }),
    });
    let query = query(input.jobs, ctx.clock.now()).await?;
    let find = move |db: &_| {
        let pick = Pick {
            most: input.most,
            besides: None,
            only_sure: false,
        };
        let ids = jobs::to_score(db, &query, &pick)?;
        if !ids.is_empty() {
            ops::set_inputs(db, scan::KIND, &scan)?;
        }
        Ok(ids.into_iter().map(one).collect())
    };
    ctx.runner
        .submit_to_batch(KIND, RequestedBy::App, follows_scan, find)
        .await?;
    status(ctx, NoInput {}).await
}

fn follows_scan(db: &Connection) -> Result<bool, StoreError> {
    ops::has_input(db, scan::KIND)
}

/// Adds the jobs that a scan found to the run that follows it, each job once. Until the scan `is_over`, a job with an
/// unclear place and an older one wait, because the scan can still move them out of sight.
pub(crate) async fn join(ctx: &Ctx, scan_id: &str, is_over: bool) -> Result<(), CoreError> {
    let id = scan_id.to_owned();
    let input = ctx.store.read(move |db| ops::input(db, &id)).await?;
    let Some(jobs) = stored::<ScanInput>("input", input)?.scores else {
        return Ok(());
    };
    let query = query(jobs, ctx.clock.now()).await?;
    let id = scan_id.to_owned();
    let find = move |db: &_| {
        if !follows_scan(db)? {
            return Ok(Vec::new());
        }
        if is_over {
            ops::set_input(db, &id, &json!({}))?;
        }
        let pick = Pick {
            most: u32::MAX,
            besides: ops::last_batch(db, KIND)?.map(|batch| batch.id),
            only_sure: !is_over,
        };
        let ids = jobs::to_score(db, &query, &pick)?;
        Ok(ids.into_iter().map(one).collect())
    };
    ctx.runner
        .submit_to_batch(KIND, RequestedBy::App, follows_scan, find)
        .await
}

/// Ends the run's hold on a scan, so the jobs that the scan adds stay out of it.
async fn let_go(ctx: &Ctx) -> Result<(), CoreError> {
    let forget = |db: &_| ops::set_inputs(db, scan::KIND, &json!({}));
    Ok(ctx.store.write(forget).await?)
}

/// Queues 1 job before the jobs of a run. If it waits in one, it moves ahead of the others.
pub async fn rescore(ctx: Ctx, input: JobInput) -> Result<Job, CoreError> {
    let id = input.id.clone();
    let read = move |db: &_| Ok((jobs::get(db, &id)?, Missing::find(db, Kind::Score)?));
    let (found, missing) = ctx.store.read(read).await?;
    let Some((job, _)) = found else {
        return Err(CoreError::new(ErrorCode::UnknownJob, input.id));
    };
    if !job.can_score {
        let detail = "the job is closed, in the trash, tracked or too short to judge";
        return Err(CoreError::new(ErrorCode::InvalidInput, detail));
    }
    Missing::refuse(missing)?;
    let id = input.id.clone();
    let find = move |db: &_| {
        let Some((job, _)) = jobs::get(db, &id)? else {
            return Ok(Vec::new());
        };
        if let Some(asked) = ops::unfinished(db, KIND, &id)? {
            ops::hurry(db, &asked, RequestedBy::User)?;
        }
        let is_needed = job.scoring.is_none() && !job.is_score_current;
        Ok(is_needed.then(|| one(id)).into_iter().collect())
    };
    ctx.runner
        .submit_to_batch(KIND, RequestedBy::User, follows_scan, find)
        .await?;
    get(ctx, input).await
}

pub async fn status(ctx: Ctx, _input: NoInput) -> Result<Scoring, CoreError> {
    let read = |db: &_| {
        let batch = ops::last_batch(db, KIND)?;
        let ended = batch.as_ref().map(|batch| jobs::of_batch(db, &batch.id));
        Ok((
            Missing::find(db, Kind::Score)?,
            ended.transpose()?.zip(batch),
            holds::of_waiting(db, KIND)?,
            follows_scan(db)?,
        ))
    };
    let (missing, batch, hold, follows_scan) = ctx.store.read(read).await?;
    let mut scoring = Scoring {
        missing,
        run: None,
        stopped_by: None,
        ended: None,
    };
    let Some(((scored, left), batch)) = batch else {
        return Ok(scoring);
    };
    if batch.done < batch.total || follows_scan {
        scoring.run = Some(ScoringRun {
            done: batch.done,
            total: batch.total,
            waits_for: hold.map(Hold::of).transpose()?,
            follows_scan,
        });
        return Ok(scoring);
    }
    for (code, _) in batch.errors {
        let code = known::<ErrorCode>("error_code", &code)?;
        if fails_every_call(code) {
            scoring.stopped_by = Some(code);
        }
    }
    let by = match scoring.stopped_by {
        Some(_) => None,
        None if batch.interrupted > 0 => Some(EndedBy::Quit),
        None => (batch.cancelled > 0).then_some(EndedBy::User),
    };
    scoring.ended = (left > 0).then_some(ScoringEnd { scored, left, by });
    Ok(scoring)
}

/// Stops the run. The scores it has by then stay.
pub async fn stop(ctx: Ctx, input: NoInput) -> Result<Scoring, CoreError> {
    let_go(&ctx).await?;
    ctx.runner.cancel_all(KIND).await?;
    status(ctx, input).await
}

/// What 1 operation did.
#[derive(Serialize)]
pub(crate) struct Scored {
    scored: bool,
}

/// Scores 1 job and keeps the score. It makes no call if the job's score still stands, or if the
/// user no longer looks at the job.
pub(crate) async fn run_one(run: OpCtx, input: JobInput) -> Result<Scored, CoreError> {
    let id = input.id.clone();
    let scored = score_kept(&run, input).await;
    let Err(error) = &scored else {
        return scored;
    };
    let code = error.code();
    if code != ErrorCode::Cancelled {
        let is_of_the_provider = matches!(code, ErrorCode::AuthFailed | ErrorCode::RateLimited);
        let counts = !is_of_the_provider && !fails_every_call(code);
        let keep = move |db: &_| {
            let code = code.to_string();
            jobs::score_failed(db, &id, &code, counts)
        };
        run.core.store.write(keep).await?;
        if fails_every_call(code) {
            let_go(&run.core).await?;
            run.core.runner.cancel_queued(KIND).await?;
        }
    }
    scored
}

async fn score_kept(run: &OpCtx, JobInput { id }: JobInput) -> Result<Scored, CoreError> {
    let (wanted, operation) = (id.clone(), run.id.clone());
    let read = move |db: &_| {
        let asked_by = ops::requested_by(db, &operation)?;
        Ok((jobs::get(db, &wanted)?, resume::get(db)?, asked_by))
    };
    let (job, resume, asked_by) = run.core.store.read(read).await?;
    let Some((job, _)) = job else {
        return Err(CoreError::new(ErrorCode::UnknownJob, id));
    };
    let is_out_of_sight = job.misses.is_some() && asked_by == RequestedBy::App;
    if job.is_score_current || !job.can_score || is_out_of_sight {
        return Ok(Scored { scored: false });
    }
    let resume = resume.ok_or_else(no_resume)?;
    let input = ScoreInput {
        resume: resume.source.markdown,
        posting: PostingText {
            title: job.title,
            company: job.company,
            location: job.location_text,
            description: job.description,
        },
        preferences: String::new(),
    };
    let reply = complete(run, &llm::request(&input)).await?;
    let fit = llm::read(reply, &input.posting)?;
    let score = Score {
        score: fit.score,
        reasons: json!(fit.reasons),
        factors: json!(fit.factors),
        breakdown_md: fit.breakdown_md,
        model: fit.model,
        scored_at: run.core.clock.now(),
        resume_version: resume.version,
        posting_version: job.posting_version,
    };
    let keep = move |db: &_| jobs::set_score(db, &id, &score);
    run.core.store.write(keep).await?;
    Ok(Scored { scored: true })
}

/// Whether the failure has nothing to do with the job, so the next job fails too. A provider that
/// can't serve is not one: the run waits for it.
fn fails_every_call(code: ErrorCode) -> bool {
    matches!(
        code,
        ErrorCode::NoResume
            | ErrorCode::NoModel
            | ErrorCode::KeyMissing
            | ErrorCode::CliMissing
            | ErrorCode::CliSignedOut
            | ErrorCode::CliPaysPerCall
            | ErrorCode::CliOverridden
            | ErrorCode::CliStartedOnKey
            | ErrorCode::CliUnsupported
            | ErrorCode::KeychainUnavailable
            | ErrorCode::AddressInvalid
    )
}

#[cfg(feature = "schema")]
fn dollars(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": ["number", "null"] })
}
