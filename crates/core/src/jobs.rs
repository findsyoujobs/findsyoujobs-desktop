use findsyoujobs_sources::identity::same_percent;
use findsyoujobs_sources::place::names_a_place;
use findsyoujobs_sources::words::{fold, words};
use findsyoujobs_store::jobs::{self, Query, Tab};
use findsyoujobs_store::ops::{self, State};
use findsyoujobs_store::people::{self, Referrer};
use findsyoujobs_store::{Connection, StoreError};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::app::NoOutput;
use crate::applicant::contact_problem;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::llm::CallPrice;
use crate::places;
use crate::postings;
use crate::scan::{self, ScanReport};
use crate::scoring::{Fit, price};
use crate::search::SearchPart;
use crate::settings::known;

const DAY_MS: i64 = 86_400_000;
const NEW_DAYS: i64 = 1;
const OLDER_DAYS: i64 = 14;
const PAGE: u16 = 100;
#[cfg(feature = "schema")]
const MOST: i64 = (1 << 53) - 1;
#[cfg(feature = "schema")]
const LEAST: i64 = -MOST;

/// Where the work happens. `unknown` is a posting that does not say.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Workplace {
    Remote,
    Hybrid,
    Onsite,
    Unknown,
}

impl Workplace {
    fn word(self) -> &'static str {
        match self {
            Self::Remote => "remote",
            Self::Hybrid => "hybrid",
            Self::Onsite => "onsite",
            Self::Unknown => "unknown",
        }
    }
}

/// What the list puts first. A job with no score comes after those with one, and a job with no date
/// after those with one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum JobSort {
    /// The highest score, then the newest.
    #[default]
    BestMatch,
    Newest,
}

/// The input of `jobs.list`. A field it leaves out filters nothing.
#[derive(Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct JobQuery {
    /// `all` when it is left out.
    pub tab: Option<Tab>,
    /// Each word must be in the title, the company, the place or the posting's text. The text holds it only
    /// as a whole word. A city counts by each of its names.
    pub search: Option<String>,
    /// A job with no date passes.
    pub posted_within_days: Option<u16>,
    /// The workplaces to leave out.
    pub without_workplaces: Option<Vec<Workplace>>,
    pub only_with_pay: Option<bool>,
    /// Leaves out the jobs whose place is unclear. One whose place the app has not read yet stays.
    pub hide_unclear_places: Option<bool>,
    /// The lowest score that passes. A job with no score passes.
    #[cfg_attr(feature = "schema", schemars(range(max = 100)))]
    pub min_score: Option<u8>,
    /// `best_match` when it is left out.
    pub sort: Option<JobSort>,
    /// The lowest score first, or the oldest first.
    pub reversed: Option<bool>,
    /// Whether the user sees the older jobs. Then the unclear ones come after them, else all older ones come last.
    pub shows_older: Option<bool>,
    /// The ids of the jobs that the user sees now. They come first, in this order, and a new score below
    /// `min_score` takes none of them out.
    pub shown: Option<Vec<String>>,
    /// How many jobs to skip, 0 when it is left out.
    pub offset: Option<u32>,
    /// The most jobs to return, 100 when it is left out.
    pub limit: Option<u16>,
}

/// 1 page of jobs, and the counts for the same filters. Until the query shows the older jobs, they come last.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct JobList {
    pub counts: TabCounts,
    /// How many jobs of this tab are older: posted more than 14 days ago. The counts leave them out until the query
    /// shows them. It is 0 for a tab with only older jobs, which shows them all, and for the closed tab.
    pub older: u32,
    /// How many jobs of this tab match the search and are not in the list, because of the filters.
    pub hidden: u32,
    /// How many jobs in sight in this tab, on every page, have an unclear place, also when the query leaves them out.
    /// They come after the sure ones.
    pub unclear: u32,
    /// How many of the unclear ones have a posting that the app has not read yet.
    pub unclear_unread: u32,
    /// The ids of the jobs in sight in this tab, on every page, that need a score, in the order of the list.
    pub to_score: Vec<String>,
    /// The price of a score of 1 of them, or null until the app has a resume and a model.
    pub price: Option<CallPrice>,
    /// How many jobs in sight got no score in 3 tries. A press on 1 of them asks again.
    pub gave_up: u32,
    /// Why most of those got none.
    pub gave_up_by: Option<ErrorCode>,
    /// Every open job outside the trash that has no application and fits the user's search, before any filter.
    pub unfiltered: u32,
    pub jobs: Vec<JobRow>,
}

/// How many jobs each tab shows: those that pass the filters, without the older ones until the query shows them.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct TabCounts {
    pub all: u32,
    pub new: u32,
    pub closed: u32,
    pub trashed: u32,
    /// The open jobs that miss a part of the user's search. The tabs `all` and `new` hold none of them.
    pub left_out: u32,
}

/// 1 job in the list.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct JobRow {
    pub id: String,
    pub title: String,
    pub company: String,
    pub location: String,
    /// False when the board states no place, or only a word such as "Remote".
    pub names_place: bool,
    pub workplace: Workplace,
    #[cfg_attr(feature = "schema", schemars(range(min = LEAST, max = MOST)))]
    pub posted_at: Option<i64>,
    /// The kind of job board, such as `greenhouse`.
    pub source: String,
    pub pay: Option<Pay>,
    /// The app found it in the last 24 hours, after its first scan ended, and it is open.
    pub is_new: bool,
    pub is_older: bool,
    pub is_closed: bool,
    pub is_trashed: bool,
    /// The part of the user's search that it misses, or null when it fits.
    pub misses: Option<SearchPart>,
    /// The app can't read a word of the place, or the place may be a wanted one and may be another one.
    pub is_place_unclear: bool,
    /// The board lists no place, and the app has not read the posting's page yet.
    pub is_place_unread: bool,
    /// Why the app has no text of the posting, when its page failed. A scan tries the page again a day later.
    pub text_error: Option<ErrorCode>,
    /// The posting says too little to judge the job by.
    pub is_text_short: bool,
    pub is_duplicate: bool,
    /// From 0 to 100, or null before its first score.
    #[cfg_attr(feature = "schema", schemars(range(max = 100)))]
    pub score: Option<u8>,
    /// The posting or the resume changed after the score.
    pub is_score_old: bool,
    /// The last try to score it failed. `jobs.get` says why.
    pub has_score_failed: bool,
    /// Its score waits in the queue or runs.
    pub is_scoring: bool,
}

/// The pay a posting states.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Pay {
    /// A year's pay. Null when the posting's words state no amount the app is sure of.
    #[cfg_attr(feature = "schema", schemars(range(min = LEAST, max = MOST)))]
    pub min: Option<i64>,
    #[cfg_attr(feature = "schema", schemars(range(min = LEAST, max = MOST)))]
    pub max: Option<i64>,
    pub currency: Option<String>,
    /// The posting's own words.
    pub text: String,
}

/// A whole job. A time is in milliseconds since 1970, UTC.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Job {
    pub id: String,
    pub url: Option<String>,
    pub title: String,
    pub company: String,
    pub location: String,
    /// False when the board states no place, or only a word such as "Remote".
    pub names_place: bool,
    pub workplace: Workplace,
    /// The posting's text, 1 line for each paragraph and "- " before a list item.
    pub description: String,
    /// Whether the app left the text on the job's board. `jobs.read` gets it.
    pub is_unread: bool,
    #[cfg_attr(feature = "schema", schemars(range(min = LEAST, max = MOST)))]
    pub posted_at: Option<i64>,
    /// The kind of job board, such as `greenhouse`.
    pub source: String,
    pub pay: Option<Pay>,
    /// When a scan last saw it on its board.
    #[cfg_attr(feature = "schema", schemars(range(min = LEAST, max = MOST)))]
    pub last_seen_at: Option<i64>,
    #[cfg_attr(feature = "schema", schemars(range(min = LEAST, max = MOST)))]
    pub closed_at: Option<i64>,
    #[cfg_attr(feature = "schema", schemars(range(min = LEAST, max = MOST)))]
    pub trashed_at: Option<i64>,
    /// The part of the user's search that it misses, or null when it fits.
    pub misses: Option<SearchPart>,
    /// The app can't read a word of the place, or the place may be a wanted one and may be another one.
    pub is_place_unclear: bool,
    /// The board lists no place, and the app has not read the posting's page yet.
    pub is_place_unread: bool,
    /// The jobs of other boards that may be the same role.
    pub duplicates: Vec<Duplicate>,
    /// Whether the user has an application for it, so the list leaves it out.
    pub is_tracked: bool,
    /// Whether `scoring.rescore` takes it: it is open, out of the trash, has no application, and its
    /// text is long enough to judge.
    pub can_score: bool,
    /// Its score and why, or null before its first score.
    pub fit: Option<Fit>,
    /// `queued` or `running` while its score is on the way.
    pub scoring: Option<State>,
    /// Why the last try to score it failed.
    pub score_error: Option<ErrorCode>,
    /// The price of a score of it, or null until the app has a resume and a model.
    pub price: Option<CallPrice>,
    /// The person outside the people site whom the user entered for it.
    pub referrer: Option<Referrer>,
}

/// Another job that may be the same role.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Duplicate {
    pub id: String,
    pub company: String,
    pub source: String,
    #[cfg_attr(feature = "schema", schemars(range(min = LEAST, max = MOST)))]
    pub found_at: i64,
    /// Whether the user has an application for it, so the list leaves it out.
    pub is_tracked: bool,
    /// How much of the 2 texts is the same.
    pub same_percent: u8,
}

/// The job that `jobs.get`, `jobs.read`, `jobs.trash` or `jobs.restore` is about.
#[derive(Clone, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct JobInput {
    pub id: String,
}

/// The input of `jobs.set_referrer`: who refers the user for 1 job, or null for nobody.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct JobReferrer {
    pub id: String,
    pub referrer: Option<Referrer>,
}

/// The input of `jobs.dismiss_duplicate`: 2 jobs that are different.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct JobPair {
    pub id: String,
    pub other_id: String,
}

impl Pay {
    fn of(pay: jobs::Pay) -> Option<Self> {
        (!pay.text.is_empty()).then_some(Self {
            min: pay.min,
            max: pay.max,
            currency: pay.currency,
            text: pay.text,
        })
    }
}

pub(crate) async fn query(input: JobQuery, now: i64) -> Result<Query, CoreError> {
    let without = input.without_workplaces.unwrap_or_default();
    let mut sought = Vec::new();
    for word in words(&input.search.unwrap_or_default(), &[]) {
        let names = places::index().await?.other_names(&fold(&word));
        sought.push([vec![word], names].concat());
    }
    Ok(Query {
        tab: input.tab.unwrap_or_default(),
        words: sought,
        posted_since: input
            .posted_within_days
            .map(|days| now - i64::from(days) * DAY_MS),
        without_workplaces: without
            .iter()
            .map(|place| place.word().to_owned())
            .collect(),
        only_with_pay: input.only_with_pay.unwrap_or_default(),
        hide_unclear_places: input.hide_unclear_places.unwrap_or_default(),
        min_score: input.min_score,
        by_score: input.sort.unwrap_or_default() == JobSort::BestMatch,
        reversed: input.reversed.unwrap_or_default(),
        shows_older: input.shows_older.unwrap_or_default(),
        new_since: now - NEW_DAYS * DAY_MS,
        older_before: now - OLDER_DAYS * DAY_MS,
        shown: input.shown.unwrap_or_default(),
        offset: input.offset.unwrap_or_default(),
        limit: input.limit.unwrap_or(PAGE),
    })
}

/// The query with no job of the first scan that read a board as a new one, because it found every job there was.
pub(crate) fn after_first_scan(db: &Connection, mut query: Query) -> Result<Query, StoreError> {
    let first = ops::first_success(db, scan::KIND, |report: ScanReport| !report.read_none())?;
    query.new_since = query.new_since.max(first.map_or(i64::MAX, |end| end + 1));
    Ok(query)
}

pub async fn list(ctx: Ctx, input: JobQuery) -> Result<JobList, CoreError> {
    let query = query(input, ctx.clock.now()).await?;
    let read = move |db: &_| {
        let query = after_first_scan(db, query)?;
        let (counts, rows) = jobs::list(db, &query)?;
        let price = price(db, &counts.to_score)?;
        Ok((counts, rows, price))
    };
    let (counts, rows, price) = ctx.store.read(read).await?;
    let gave_up_by = counts.gave_up_by.as_deref();
    let gave_up_by = gave_up_by.map(|code| known("score_error", code));
    let jobs = rows.into_iter().map(|row| {
        Ok(JobRow {
            workplace: known("workplace", &row.workplace)?,
            id: row.id,
            title: row.title,
            company: row.company,
            names_place: names_a_place(&row.location_text),
            location: row.location_text,
            posted_at: row.posted_at,
            source: row.source,
            pay: Pay::of(row.pay),
            is_new: row.is_new,
            is_older: row.is_older,
            is_closed: row.is_closed,
            is_trashed: row.is_trashed,
            misses: missed(row.misses)?,
            is_place_unclear: row.is_place_unclear,
            is_place_unread: row.is_place_unread,
            text_error: row
                .text_error
                .map(|code| known("text_error", &code))
                .transpose()?,
            is_text_short: row.is_text_short,
            is_duplicate: row.is_duplicate,
            score: row.score,
            is_score_old: row.is_score_old,
            has_score_failed: row.has_score_failed,
            is_scoring: row.is_scoring,
        })
    });
    Ok(JobList {
        jobs: jobs.collect::<Result<_, CoreError>>()?,
        counts: TabCounts {
            all: counts.all,
            new: counts.new,
            closed: counts.closed,
            trashed: counts.trashed,
            left_out: counts.left_out,
        },
        older: counts.older,
        hidden: counts.hidden,
        unclear: counts.unclear,
        unclear_unread: counts.unclear_unread,
        to_score: counts.to_score,
        price,
        gave_up: counts.gave_up,
        gave_up_by: gave_up_by.transpose()?,
        unfiltered: counts.unfiltered,
    })
}

fn missed(part: Option<String>) -> Result<Option<SearchPart>, CoreError> {
    part.map(|part| known("misses", &part)).transpose()
}

pub async fn get(ctx: Ctx, input: JobInput) -> Result<Job, CoreError> {
    Ok(ctx.store.read(move |db| find(db, &input.id)).await?)
}

/// What a card of Casey's reads of a job.
pub(crate) fn seen(db: &Connection, id: &str) -> Result<Value, StoreError> {
    Ok(json!(find(db, id)?))
}

fn find(db: &Connection, id: &str) -> Result<Job, StoreError> {
    let Some((job, twins)) = jobs::get(db, id)? else {
        return Err(CoreError::new(ErrorCode::UnknownJob, id).into());
    };
    let (referrer, price) = (people::referrer(db, id)?, price(db, &[id.to_owned()])?);
    let duplicates = twins.into_iter().map(|twin| Duplicate {
        same_percent: match (job.fingerprint, twin.fingerprint) {
            (Some(one), Some(other)) => same_percent(one, other),
            _ => 0,
        },
        id: twin.id,
        company: twin.company,
        source: twin.source,
        found_at: twin.ingested_at,
        is_tracked: twin.is_tracked,
    });
    let (is_current, has_changed) = (job.is_score_current, job.has_posting_changed);
    let fit = job
        .score
        .map(|score| Fit::of(score, is_current, has_changed));
    let score_error = job
        .score_error
        .map(|code| known::<ErrorCode>("score_error", &code));
    Ok(Job {
        duplicates: duplicates.collect(),
        workplace: known("workplace", &job.workplace)?,
        id: job.id,
        url: job.canonical_url,
        title: job.title,
        company: job.company,
        names_place: names_a_place(&job.location_text),
        location: job.location_text,
        description: job.description,
        is_unread: job.is_unread,
        posted_at: job.posted_at,
        source: job.source,
        pay: Pay::of(job.pay),
        last_seen_at: job.last_seen_at,
        closed_at: job.closed_at,
        trashed_at: job.trashed_at,
        misses: missed(job.misses)?,
        is_place_unclear: job.is_place_unclear,
        is_place_unread: job.is_place_unread,
        is_tracked: job.is_tracked,
        can_score: job.can_score,
        fit: fit.transpose()?,
        scoring: job.scoring,
        score_error: score_error.transpose()?,
        price,
        referrer,
    })
}

pub async fn trash(ctx: Ctx, input: JobInput) -> Result<Job, CoreError> {
    let (id, now, leaves) = (input.id.clone(), ctx.clock.now(), ctx.leaves.clone());
    let trash = move |db: &_| leaves.with(db, || seen(db, &id), || jobs::trash(db, &id, now));
    ctx.store.write(trash).await?;
    get(ctx, input).await
}

/// Takes a job out of the trash, or brings 1 that the search left out into the list, with its text.
pub async fn restore(ctx: Ctx, input: JobInput) -> Result<Job, CoreError> {
    let was = Hidden::of(&get(ctx.clone(), input.clone()).await?);
    if was == Some(Hidden::LeftOut) {
        postings::read(ctx.clone(), input.clone()).await?;
    }
    let (id, now, leaves) = (input.id.clone(), ctx.clock.now(), ctx.leaves.clone());
    let restore = move |db: &_| {
        let is = Hidden::of(&find(db, &id)?);
        if is.is_some() && is != was {
            let detail = "the job went in or out of the trash while the app read it";
            return Err(CoreError::new(ErrorCode::InvalidInput, detail).into());
        }
        leaves.with(db, || seen(db, &id), || jobs::restore(db, &id, now))
    };
    ctx.store.write(restore).await?;
    get(ctx, input).await
}

/// Why the list does not show a job.
#[derive(PartialEq)]
enum Hidden {
    InTrash,
    /// The search left it out.
    LeftOut,
}

impl Hidden {
    fn of(job: &Job) -> Option<Self> {
        match (job.trashed_at, &job.misses) {
            (Some(_), _) => Some(Self::InTrash),
            (None, Some(_)) => Some(Self::LeftOut),
            (None, None) => None,
        }
    }
}

pub async fn dismiss_duplicate(ctx: Ctx, input: JobPair) -> Result<NoOutput, CoreError> {
    let now = ctx.clock.now();
    ctx.store
        .write(move |db| jobs::dismiss_pair(db, &input.id, &input.other_id, now))
        .await?;
    Ok(NoOutput {})
}

/// Keeps who refers the user for 1 job. The name and the contact lose the spaces around them.
pub async fn set_referrer(ctx: Ctx, input: JobReferrer) -> Result<Job, CoreError> {
    let JobReferrer { id, mut referrer } = input;
    let job = JobInput { id: id.clone() };
    get(ctx.clone(), job.clone()).await?;
    if let Some(Referrer { name, contact, .. }) = &mut referrer {
        *name = name.trim().to_owned();
        *contact = contact.trim().to_owned();
        if name.is_empty() {
            return Err(CoreError::new(
                ErrorCode::InvalidInput,
                "a referrer needs a name",
            ));
        }
        if let Some(problem) = contact_problem(contact) {
            return Err(problem);
        }
    }
    let leaves = ctx.leaves.clone();
    let set = move |db: &_| {
        let set = || people::set_referrer(db, &id, referrer.as_ref());
        leaves.with(db, || seen(db, &id), set)
    };
    ctx.store.write(set).await?;
    get(ctx, job).await
}
