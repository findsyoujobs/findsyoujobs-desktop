use std::iter;
use std::time::{SystemTime, UNIX_EPOCH};

use findsyoujobs_sources::board::Board;
use findsyoujobs_sources::http::SourceError;
use findsyoujobs_sources::identity::fingerprint;
use findsyoujobs_sources::posting::{Posting, Workplace};
use findsyoujobs_sources::trust::trust_flags;
use findsyoujobs_store::jobs::{self, ScannedJob};
use findsyoujobs_store::sources::{self, Source};
use futures_util::{StreamExt, TryStreamExt, stream};
use serde::Serialize;
use serde_json::json;

use crate::app::NoInput;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

const BOARDS_AT_ONCE: usize = 8;
const DESCRIPTIONS_A_BOARD: usize = 100;
const SHORTEST_DESCRIPTION: usize = 200;
const JOBS_A_WRITE: usize = 200;

/// The output of `scan.run`.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ScanReport {
    pub boards: Vec<BoardReport>,
}

/// What a scan did with 1 job board. Each job it fetched is inserted, seen again, waiting or dropped.
#[derive(Default, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BoardReport {
    pub url: String,
    /// The kind of job board, such as `greenhouse`.
    pub source: String,
    pub fetched: u32,
    /// The new jobs the app kept.
    pub inserted: u32,
    /// The jobs the app already had.
    pub seen_again: u32,
    /// The new jobs whose descriptions a later scan reads, because 1 scan reads at most 100 a board.
    pub waiting: u32,
    pub dropped: Vec<DroppedJob>,
    /// The jobs the app had that the board no longer lists.
    pub closed: u32,
    /// Why the app did not read the whole board, or null when it did.
    pub failure: Option<BoardFailure>,
}

/// A job the board listed and the app did not keep.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DroppedJob {
    /// The job's link, or its title when the board gave no link the app can read.
    pub job: String,
    pub reason: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BoardFailure {
    pub code: ErrorCode,
    /// For the log, never for a screen.
    pub detail: String,
}

impl From<SourceError> for BoardFailure {
    fn from(error: SourceError) -> Self {
        let error = CoreError::from(error);
        Self {
            code: error.code(),
            detail: error.detail().to_owned(),
        }
    }
}

/// Milliseconds since the Unix epoch.
pub(crate) fn now() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(since) => since.as_millis() as i64,
        Err(before) => -(before.duration().as_millis() as i64),
    }
}

/// Reads every board that is turned on. A scan asked while another runs starts after it.
pub async fn run(ctx: Ctx, _input: NoInput) -> Result<ScanReport, CoreError> {
    let _turn = ctx.scanning.lock().await;
    let boards = stream::iter(ctx.store.read(sources::enabled).await?)
        .map(|source| read_board(ctx.clone(), source))
        .buffered(BOARDS_AT_ONCE)
        .try_collect()
        .await?;
    Ok(ScanReport { boards })
}

async fn read_board(ctx: Ctx, source: Source) -> Result<BoardReport, CoreError> {
    let mut report = BoardReport {
        url: source.url,
        source: source.source,
        ..BoardReport::default()
    };
    if let Err(failure) = scan_board(&ctx, &mut report).await? {
        report.failure = Some(failure.into());
    }
    Ok(report)
}

/// The outer error is the store's and ends the scan. The inner one is the board's.
async fn scan_board(
    ctx: &Ctx,
    report: &mut BoardReport,
) -> Result<Result<(), SourceError>, CoreError> {
    let now = now();
    let board = match Board::find(&report.url) {
        Ok(board) => board,
        Err(unknown) => return Ok(Err(unknown)),
    };
    let listing = match board.list(&ctx.http).await {
        Ok(listing) => listing,
        Err(unread) => return Ok(Err(unread)),
    };
    let is_complete = listing.is_complete();
    report.fetched = (listing.postings.len() + listing.rejected.len()) as u32;
    report.dropped = listing
        .rejected
        .into_iter()
        .map(|rejected| DroppedJob {
            job: rejected.job,
            reason: rejected.reason,
        })
        .collect();
    let (whole, short): (Vec<_>, Vec<_>) = unseen(ctx, listing.postings, now)
        .await?
        .into_iter()
        .partition(is_described);
    report.seen_again = report.fetched - (report.dropped.len() + whole.len() + short.len()) as u32;
    for batch in batches(whole) {
        report.inserted += keep(ctx, batch, now).await?;
    }
    let described = describe(ctx, &board, short, report, now).await?;
    if is_complete {
        let closed = ctx
            .store
            .write(move |db| jobs::close_unlisted(db, &board.url, now));
        report.closed = closed.await? as u32;
    }
    Ok(described.and(listing.stopped_by.map_or(Ok(()), Err)))
}

/// Marks the jobs the app has as listed again, and returns the others.
async fn unseen(ctx: &Ctx, postings: Vec<Posting>, now: i64) -> Result<Vec<Posting>, CoreError> {
    let mut unseen = Vec::new();
    for batch in batches(postings) {
        let new = ctx.store.write(move |db| {
            let mut new = Vec::new();
            for posting in batch {
                if !jobs::see(db, posting.url.as_deref(), now)? {
                    new.push(posting);
                }
            }
            Ok(new)
        });
        unseen.extend(new.await?);
    }
    Ok(unseen)
}

/// Reads the page of each job whose listing has no description, and keeps the job at once. It stops when the
/// board stops answering, and leaves the rest for a later scan.
async fn describe(
    ctx: &Ctx,
    board: &Board,
    short: Vec<Posting>,
    report: &mut BoardReport,
    now: i64,
) -> Result<Result<(), SourceError>, CoreError> {
    let mut left = short.len();
    for posting in short.into_iter().take(DESCRIPTIONS_A_BOARD) {
        let job = posting.url.clone().unwrap_or_else(|| posting.title.clone());
        let reason = match board.detail(posting, &ctx.http).await {
            Ok(posting) if is_described(&posting) => {
                report.inserted += keep(ctx, vec![posting], now).await?;
                None
            }
            Ok(_) => Some(format!(
                "its description has under {SHORTEST_DESCRIPTION} characters"
            )),
            Err(
                silent @ (SourceError::RateLimited { .. }
                | SourceError::CoolingDown { .. }
                | SourceError::Timeout { .. }
                | SourceError::Unreachable { .. }),
            ) => {
                report.waiting = left as u32;
                return Ok(Err(silent));
            }
            Err(unread) => Some(unread.to_string()),
        };
        left -= 1;
        report
            .dropped
            .extend(reason.map(|reason| DroppedJob { job, reason }));
    }
    report.waiting = left as u32;
    Ok(Ok(()))
}

async fn keep(ctx: &Ctx, batch: Vec<Posting>, now: i64) -> Result<u32, CoreError> {
    let count = batch.len() as u32;
    let kept = ctx.store.write(move |db| {
        for posting in batch {
            jobs::insert(db, &scanned(posting, now), now)?;
        }
        Ok(count)
    });
    Ok(kept.await?)
}

fn scanned(posting: Posting, now: i64) -> ScannedJob {
    let (salary_min, salary_max, salary_currency) = posting
        .salary
        .as_ref()
        .map(|salary| (salary.min, salary.max, salary.currency.clone()))
        .unwrap_or_default();
    ScannedJob {
        fingerprint: fingerprint(&posting.description),
        trust_flags: json!(trust_flags(&posting, now)).to_string(),
        canonical_url: posting.url,
        title: posting.title,
        company: posting.company,
        location_text: posting.location_text,
        workplace: match posting.workplace {
            Workplace::Remote => "remote",
            Workplace::Hybrid => "hybrid",
            Workplace::Onsite => "onsite",
            Workplace::Unknown => "unknown",
        },
        description: posting.description,
        posted_at: posting.posted_at,
        posted_text: posting.posted_text,
        salary_text: posting.salary_text,
        salary_min,
        salary_max,
        salary_currency,
        source: posting.source,
        board_url: posting.board_url,
    }
}

fn is_described(posting: &Posting) -> bool {
    posting.description.chars().count() >= SHORTEST_DESCRIPTION
}

fn batches<T>(items: Vec<T>) -> impl Iterator<Item = Vec<T>> {
    let mut items = items.into_iter();
    iter::from_fn(move || {
        let batch: Vec<T> = items.by_ref().take(JOBS_A_WRITE).collect();
        (!batch.is_empty()).then_some(batch)
    })
}
