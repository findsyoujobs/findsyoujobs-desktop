//! How well a job fits the candidate (`coding-agent/specs/06-scoring.md`).

mod by_itself;
mod llm;

use findsyoujobs_store::jobs::{self, Score, Tally};
use findsyoujobs_store::ops::{self, Batch, RequestedBy, Subject};
use findsyoujobs_store::{Connection, StoreError, holds, llm as models, resume};
#[cfg(feature = "schema")]
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::app::{NoInput, NoOutput};
use crate::dispatch::{Caller, Ctx};
use crate::error::{CoreError, ErrorCode};
use crate::jobs::{Job, JobInput, get, older_before};
use crate::llm::holds::Hold;
use crate::llm::{CallPrice, Kind, at_most, complete};
use crate::runner::Asker;
use crate::runner::kinds::OpCtx;
use crate::settings::{known, stored};

pub use by_itself::watch;

/// The kind of operation that scores 1 job.
pub const KIND: &str = "score";

/// A shorter description says too little to judge a job by.
const MIN_DESCRIPTION: usize = 200;

/// The input of `scoring.score`: 1 job and the resume it is judged against, as text.
#[derive(Default, Deserialize)]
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
#[derive(Default, Deserialize)]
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
    /// The `to_score` of `jobs.list`. The run takes these and no other, and leaves out one that needs no score now.
    pub jobs: Vec<String>,
    /// The `price` of `jobs.list`. Once the run cost its `each_usd` for each job, it starts no call.
    pub price: CallPrice,
}

/// The input of `scoring.rescore`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ScoreAgain {
    pub id: String,
    /// The `price` of `jobs.get`.
    pub price: CallPrice,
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
    /// How many of its jobs did not, or how many jobs have no score yet when the app started the run by itself.
    pub left: u32,
    /// The error that stopped the run, `cancelled` when the user did, or else the one that most of its jobs got. Null
    /// when the app closed during its last calls.
    pub error: Option<ErrorCode>,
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
    /// How many jobs have no score yet, when the app scores the new jobs by itself. Null for the run of a press.
    pub left: Option<u32>,
    /// Once all of its calls cost this together, it starts no more. Null when a plan pays or nobody knows the price.
    #[cfg_attr(feature = "schema", schemars(schema_with = "dollars"))]
    pub most_usd: Option<f64>,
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
        let model = route.provider.and(route.model);
        Ok(model.is_none().then_some(Self::Model))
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

/// The price of a score of 1 of the jobs, or `None` until the app has a resume and a model.
pub(crate) fn price(db: &Connection, ids: &[String]) -> Result<Option<CallPrice>, StoreError> {
    let (resume, route) = (resume::get(db)?, models::route(db, Kind::Score.name())?);
    let (Some(resume), Some(provider), Some(model)) = (resume, route.provider, route.model) else {
        return Ok(None);
    };
    let request = llm::request(&ScoreInput {
        resume: resume.source.markdown,
        ..ScoreInput::default()
    });
    let bytes = jobs::longest(db, ids)?;
    let dearest = models::dearest_score(db, &provider, &model)?;
    let each_usd = at_most(&provider, &model, &request, bytes).map(|usd| usd.max(dearest));
    Ok(Some(CallPrice {
        provider,
        model,
        each_usd,
    }))
}

/// The input of an operation: the job, and the price that the user agreed to.
#[derive(Deserialize)]
pub(crate) struct Asked {
    id: String,
    price: CallPrice,
}

fn asked(ids: Vec<String>, price: &CallPrice) -> Vec<(Subject, Value)> {
    let ask = |id: String| {
        let subject = Subject {
            job_id: Some(id.clone()),
            ..Subject::default()
        };
        (subject, json!({ "id": id, "price": price }))
    };
    ids.into_iter().map(ask).collect()
}

/// Queues 1 operation for each of the named jobs that still needs a score.
pub async fn run(ctx: Ctx, input: ScoreJobs) -> Result<Scoring, CoreError> {
    let missing = |db: &_| Missing::find(db, Kind::Score);
    Missing::refuse(ctx.store.read(missing).await?)?;
    let find = move |db: &_| {
        let ids = jobs::still_to_score(db, &input.jobs)?;
        Ok(asked(ids, &input.price))
    };
    let asker = match &ctx.caller {
        Caller::User => Asker::from(RequestedBy::App),
        casey @ Caller::Agent(_) => casey.into(),
    };
    ctx.runner.submit_batch(KIND, asker, find).await?;
    status(ctx, NoInput {}).await
}

/// Queues 1 job before the jobs of a run. If it waits in one, it moves ahead of the others.
pub async fn rescore(ctx: Ctx, input: ScoreAgain) -> Result<Job, CoreError> {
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
    let (id, price) = (input.id.clone(), input.price);
    let by = ctx.caller.requested_by();
    let find = move |db: &_| {
        let Some((job, _)) = jobs::get(db, &id)? else {
            return Ok(Vec::new());
        };
        if let Some(asked) = ops::unfinished(db, KIND, &id)? {
            ops::hurry(db, &asked, by)?;
        }
        let is_needed = job.scoring.is_none() && !job.is_score_current;
        Ok(asked(is_needed.then_some(id).into_iter().collect(), &price))
    };
    ctx.runner.submit_batch(KIND, &ctx.caller, find).await?;
    get(ctx, JobInput { id: input.id }).await
}

pub async fn status(ctx: Ctx, _input: NoInput) -> Result<Scoring, CoreError> {
    let older_before = older_before(ctx.clock.now());
    let read = move |db: &_| {
        let batch = ops::last_batch(db, KIND)?;
        let tally = batch.as_ref().map(|batch| jobs::tally(db, &batch.id));
        let tally = tally.transpose()?;
        let is_unasked = tally.as_ref().is_some_and(|tally| tally.is_unasked);
        let unscored = is_unasked.then(|| jobs::count_unscored(db, older_before));
        Ok((
            Missing::find(db, Kind::Score)?,
            tally.zip(batch),
            unscored.transpose()?,
            holds::of_waiting(db, KIND)?,
        ))
    };
    let (missing, last, unscored, hold) = ctx.store.read(read).await?;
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
            left: unscored,
            most_usd: tally.most_usd,
            waits_for: hold.map(Hold::of).transpose()?,
            is_resumed: batch.created_at < ctx.runner.started_at,
        });
    } else if tally.is_open {
        scoring.ended = Some(ScoringEnd::of(&tally, &batch, unscored)?);
    }
    Ok(scoring)
}

impl ScoringEnd {
    fn of(tally: &Tally, batch: &Batch, unscored: Option<u32>) -> Result<Self, CoreError> {
        let errors = batch.errors.iter();
        let errors = errors.map(|(code, count)| Ok((known("error_code", code)?, *count)));
        let errors = errors.collect::<Result<Vec<(ErrorCode, u32)>, CoreError>>()?;
        let worst = errors.into_iter().max_by_key(|(code, count)| {
            (stops_the_run(*code), *code == ErrorCode::Cancelled, *count)
        });
        Ok(Self {
            scored: tally.scored,
            left: unscored.unwrap_or(tally.total - tally.scored),
            error: worst
                .map(|(code, _)| code)
                .filter(|code| !batch.is_cut || stops_the_run(*code)),
        })
    }
}

/// Stops the run. The scores it has by then stay.
pub async fn stop(ctx: Ctx, input: NoInput) -> Result<Scoring, CoreError> {
    ctx.runner.cancel_all(KIND).await?;
    status(ctx, input).await
}

/// Scores 1 job and keeps the score. It makes no call if the job's score still stands, or if the
/// user no longer looks at the job.
pub(crate) async fn run_one(run: OpCtx, input: Asked) -> Result<NoOutput, CoreError> {
    let id = input.id.clone();
    let scored = score_kept(&run, input).await;
    let Err(error) = &scored else {
        return scored;
    };
    let code = error.code();
    if code != ErrorCode::Cancelled && (fails_every_call(code) || !stops_the_run(code)) {
        let counts = is_a_try(code);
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

async fn score_kept(run: &OpCtx, Asked { id, price }: Asked) -> Result<NoOutput, CoreError> {
    let (wanted, operation) = (id.clone(), run.id.clone());
    let read = move |db: &_| {
        let route = models::route(db, Kind::Score.name())?;
        let asked_by = ops::requested_by(db, &operation)?;
        Ok((jobs::get(db, &wanted)?, resume::get(db)?, route, asked_by))
    };
    let (job, resume, route, asked_by) = run.core.store.read(read).await?;
    let Some((job, _)) = job else {
        return Err(CoreError::new(ErrorCode::UnknownJob, id));
    };
    let is_asked = matches!(asked_by, RequestedBy::User | RequestedBy::Agent);
    let is_out_of_sight = job.misses.is_some() && !is_asked;
    if job.is_score_current || !job.can_score || is_out_of_sight {
        return Ok(NoOutput {});
    }
    let resume = resume.ok_or_else(no_resume)?;
    let now = route.provider.zip(route.model);
    if now.is_some_and(|now| now != (price.provider, price.model)) {
        let detail = "the work went to another provider or model";
        return Err(CoreError::new(ErrorCode::ProviderChanged, detail));
    }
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
    Ok(NoOutput {})
}

/// Whether a call that failed this way is 1 of the 3 tries that the app makes at a piece of AI work.
pub(crate) fn is_a_try(code: ErrorCode) -> bool {
    let is_no_answer = matches!(
        code,
        ErrorCode::Cancelled | ErrorCode::AuthFailed | ErrorCode::RateLimited
    );
    !is_no_answer && !stops_the_run(code)
}

/// The failures that have nothing to do with the job, so the next job fails too. A provider that can't serve is
/// not one: the run waits for it.
const FAIL_EVERY_CALL: [ErrorCode; 11] = [
    ErrorCode::NoResume,
    ErrorCode::NoModel,
    ErrorCode::KeyMissing,
    ErrorCode::CliMissing,
    ErrorCode::CliSignedOut,
    ErrorCode::CliPaysPerCall,
    ErrorCode::CliOverridden,
    ErrorCode::CliStartedOnKey,
    ErrorCode::CliUnsupported,
    ErrorCode::KeychainUnavailable,
    ErrorCode::AddressInvalid,
];

fn stops_the_run(code: ErrorCode) -> bool {
    matches!(code, ErrorCode::ProviderChanged | ErrorCode::PriceReached) || fails_every_call(code)
}

fn fails_every_call(code: ErrorCode) -> bool {
    FAIL_EVERY_CALL.contains(&code)
}

#[cfg(feature = "schema")]
fn dollars(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": ["number", "null"] })
}
