//! How well a job fits the candidate (`coding-agent/specs/06-scoring.md`).

mod llm;

use findsyoujobs_store::jobs::{self, Score, Tally};
use findsyoujobs_store::ops::{self, Batch, RequestedBy, Subject};
use findsyoujobs_store::{Connection, StoreError, holds, llm as models, resume};
#[cfg(feature = "schema")]
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::app::NoInput;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::jobs::{Job, JobInput, get};
use crate::llm::holds::Hold;
use crate::llm::{Caller, Kind, complete};
use crate::runner::kinds::OpCtx;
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
    /// The ids of the jobs that the user agreed to pay for, which `jobs.list` gives as `to_score`. The run takes
    /// these and no other, and leaves out one that needs no score any more.
    pub jobs: Vec<String>,
}

/// Where the scoring of the jobs stands.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Scoring {
    /// What the user must set before a job can be scored.
    pub missing: Option<Missing>,
    /// The run that goes on, or null.
    pub run: Option<ScoringRun>,
    /// How the last run ended, while some of its jobs still need a score.
    pub ended: Option<ScoringEnd>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ScoringEnd {
    /// How many of its jobs got their score in it.
    pub scored: u32,
    /// How many of its jobs still need one, wherever the list shows them.
    pub left: u32,
    /// Who cut the run short, or null when its calls failed.
    pub by: Option<EndedBy>,
    /// Why its calls failed, by the error that stopped the run or else the one that most of its jobs got.
    pub error: Option<ErrorCode>,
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
    /// How many of its jobs got their score in it.
    pub scored: u32,
    pub total: u32,
    /// What all of its other jobs wait for, or null while 1 of them goes on.
    pub waits_for: Option<Hold>,
    /// Whether it goes on from before the app's last start.
    pub is_resumed: bool,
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

/// The input of an operation: the job, and the provider that the user agreed to pay for it.
#[derive(Deserialize, Serialize)]
pub(crate) struct Asked {
    id: String,
    provider: String,
}

fn asked(db: &Connection, ids: Vec<String>) -> Result<Vec<(Subject, Value)>, StoreError> {
    let Some(provider) = models::route(db, Kind::Score.name())?.provider else {
        return Ok(Vec::new());
    };
    let ask = |id: String| {
        let subject = Subject {
            job_id: Some(id.clone()),
            ..Subject::default()
        };
        let provider = provider.clone();
        (subject, json!(Asked { id, provider }))
    };
    Ok(ids.into_iter().map(ask).collect())
}

/// Queues 1 operation for each of the named jobs that still needs a score.
pub async fn run(ctx: Ctx, input: ScoreJobs) -> Result<Scoring, CoreError> {
    let missing = |db: &_| Missing::find(db, Kind::Score);
    Missing::refuse(ctx.store.read(missing).await?)?;
    let find = move |db: &_| {
        let ids = jobs::still_to_score(db, &input.jobs)?;
        asked(db, ids)
    };
    ctx.runner
        .submit_batch(KIND, RequestedBy::App, find)
        .await?;
    status(ctx, NoInput {}).await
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
        asked(db, is_needed.then_some(id).into_iter().collect())
    };
    ctx.runner
        .submit_batch(KIND, RequestedBy::User, find)
        .await?;
    get(ctx, input).await
}

pub async fn status(ctx: Ctx, _input: NoInput) -> Result<Scoring, CoreError> {
    let read = |db: &_| {
        let batch = ops::last_batch(db, KIND)?;
        let tally = batch.as_ref().map(|batch| jobs::tally(db, &batch.id));
        Ok((
            Missing::find(db, Kind::Score)?,
            tally.transpose()?.zip(batch),
            holds::of_waiting(db, KIND)?,
        ))
    };
    let (missing, last, hold) = ctx.store.read(read).await?;
    let mut scoring = Scoring {
        missing,
        run: None,
        ended: None,
    };
    let Some((tally, batch)) = last else {
        return Ok(scoring);
    };
    if batch.done < batch.total {
        scoring.run = Some(ScoringRun {
            scored: tally.scored,
            total: tally.total,
            waits_for: hold.map(Hold::of).transpose()?,
            is_resumed: batch.created_at < ctx.runner.started_at,
        });
    } else if tally.left > 0 {
        scoring.ended = Some(ScoringEnd::of(&tally, &batch)?);
    }
    Ok(scoring)
}

impl ScoringEnd {
    fn of(tally: &Tally, batch: &Batch) -> Result<Self, CoreError> {
        let errors = batch.errors.iter().map(|(code, count)| {
            let code = known::<ErrorCode>("error_code", code)?;
            Ok((stops_the_run(code), *count, code))
        });
        let errors = errors.collect::<Result<Vec<_>, CoreError>>()?;
        let worst = errors
            .into_iter()
            .max_by_key(|(stops, count, _)| (*stops, *count));
        let by = match worst {
            Some((true, _, _)) => None,
            _ if batch.interrupted > 0 => Some(EndedBy::Quit),
            _ => (batch.cancelled > 0).then_some(EndedBy::User),
        };
        Ok(Self {
            scored: tally.scored,
            left: tally.left,
            by,
            error: worst.filter(|_| by.is_none()).map(|(_, _, error)| error),
        })
    }
}

/// Stops the run. The scores it has by then stay.
pub async fn stop(ctx: Ctx, input: NoInput) -> Result<Scoring, CoreError> {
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
pub(crate) async fn run_one(run: OpCtx, input: Asked) -> Result<Scored, CoreError> {
    let id = input.id.clone();
    let scored = score_kept(&run, input).await;
    let Err(error) = &scored else {
        return scored;
    };
    let code = error.code();
    if !matches!(code, ErrorCode::Cancelled | ErrorCode::ProviderChanged) {
        let is_of_the_provider = matches!(code, ErrorCode::AuthFailed | ErrorCode::RateLimited);
        let counts = !is_of_the_provider && !fails_every_call(code);
        let keep = move |db: &_| {
            let code = code.to_string();
            jobs::score_failed(db, &id, &code, counts)
        };
        run.core.store.write(keep).await?;
        if fails_every_call(code) {
            run.core.runner.cancel_queued(KIND).await?;
        }
    }
    scored
}

async fn score_kept(run: &OpCtx, Asked { id, provider }: Asked) -> Result<Scored, CoreError> {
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
    let caller = Caller::from(run).only(&provider);
    let reply = complete(caller, &llm::request(&input)).await?;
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

fn stops_the_run(code: ErrorCode) -> bool {
    code == ErrorCode::ProviderChanged || fails_every_call(code)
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
