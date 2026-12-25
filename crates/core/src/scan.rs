use std::collections::HashSet;
use std::iter;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use findsyoujobs_sources::board::Board;
use findsyoujobs_sources::filters::named;
use findsyoujobs_sources::http::SourceError;
use findsyoujobs_sources::identity::{JobKey, fingerprint, is_duplicate, role_key};
use findsyoujobs_sources::posting::{Posting, Workplace};
use findsyoujobs_sources::trust::trust_flags;
use findsyoujobs_sources::words::words;
use findsyoujobs_store::jobs::{self, Pay, ScannedJob, Twin};
use findsyoujobs_store::ops::{self, RequestedBy, State, Subject};
use findsyoujobs_store::sources::{self, Source};
use findsyoujobs_store::{Connection, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::task::JoinSet;

use crate::app::NoInput;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::places::{self, WantedPlace};
use crate::runner::kinds::OpCtx;
use crate::runner::{self, ListInput, Operation, OperationInput};
use crate::search::{self, Search};
use crate::titles;

/// The kind of operation a scan is.
pub const KIND: &str = "scan";

const BOARDS_AT_ONCE: usize = 8;
/// When a scan reaches none of this many boards, the network is gone and it asks no more of them.
const BOARDS_TO_FIND_A_NETWORK: usize = 16;
const DESCRIPTIONS_A_BOARD: usize = 100;
/// A scan reads the page of a job the app has at most this often, in milliseconds.
const PAGE_READ_EVERY: i64 = 24 * 60 * 60 * 1_000;
const SHORTEST_DESCRIPTION: usize = 200;
const JOBS_A_WRITE: usize = 200;

/// The result of a scan.
#[derive(Serialize, Deserialize)]
pub struct ScanReport {
    pub boards: Vec<BoardReport>,
    /// The titles and the places the scan looked for.
    pub titles: Vec<FoundTitle>,
    pub places: Vec<WantedPlace>,
}

impl ScanReport {
    /// Whether every board failed before it listed a job, so the scan says nothing about jobs.
    pub fn read_none(&self) -> bool {
        let mut boards = self.boards.iter();
        !self.boards.is_empty() && boards.all(|board| board.failure.is_some() && board.fetched == 0)
    }
}

/// What a scan found for 1 of the titles the user wants.
#[derive(Serialize, Deserialize)]
pub struct FoundTitle {
    pub title: String,
    /// The postings of every board that name it, wherever the job is.
    pub postings: u32,
    /// The open jobs in the app that name it and fit the rest of the search.
    pub jobs: u32,
    /// Up to 3 titles like it, when no job fits.
    pub nearest: Vec<String>,
}

/// What a scan did with 1 job board. Each job it fetched is inserted, seen again, waiting, dropped or
/// [not wanted](BoardReport::not_wanted).
#[derive(Default, Serialize, Deserialize)]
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
    /// How many of its postings name each wanted title.
    #[serde(skip)]
    pub named: Vec<u32>,
}

/// A job the board listed and the app did not keep, or 1 it has whose page it could not read again.
#[derive(Serialize, Deserialize)]
pub struct DroppedJob {
    /// The job's link, or its title when the board gave no link the app can read.
    pub job: String,
    pub reason: String,
}

impl BoardReport {
    /// How many of the board's new jobs miss what the user looks for. The app does not keep them.
    pub fn not_wanted(&self) -> u32 {
        let dropped = self.dropped.len() as u32;
        self.fetched - self.inserted - self.seen_again - self.waiting - dropped
    }

    /// Counts a job whose page this scan did not read.
    fn left_for_later(&mut self, why: Why) {
        match why {
            Why::New => self.waiting += 1,
            Why::Renamed | Why::Aged(_) => self.seen_again += 1,
        }
    }
}

#[derive(Serialize, Deserialize)]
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

/// Queues a scan. If 1 already waits in the queue, returns that one, because it reads every board
/// there is by the time it starts.
pub async fn run(ctx: Ctx, _input: NoInput) -> Result<Operation, CoreError> {
    let queued = ListInput {
        kind: Some(KIND.to_owned()),
        states: Some(vec![State::Queued]),
        offset: None,
        limit: Some(1),
    };
    if let Some(waiting) = runner::list(ctx.clone(), queued).await?.operations.pop() {
        return Ok(waiting);
    }
    let nothing = Subject::default();
    let id = ctx
        .runner
        .submit(KIND, RequestedBy::User, nothing, json!({}))
        .await?;
    runner::get(ctx, OperationInput { id }).await
}

/// Queues the last scan again when the end of the app cut it short. It does so 1 time, so a scan that
/// ends the app can't do it at every start. The app calls it once, after the runner's own recovery
/// and before its queue starts.
pub async fn recover(ctx: &Ctx) -> Result<(), CoreError> {
    let cut_short = ctx.store.read(|db| ops::cut_short(db, KIND)).await?;
    if let Some(id) = cut_short {
        ctx.runner.retry(&id, RequestedBy::App).await?;
    }
    Ok(())
}

/// Reads every board that is turned on, until the candidate cancels. What it kept by then stays. At its end
/// it checks every job once more, because a board can change a job and the user their search meanwhile.
pub(crate) async fn scan(ctx: OpCtx, _input: NoInput) -> Result<ScanReport, CoreError> {
    let store = &ctx.core.store;
    let (index, now) = (places::index().await?, ctx.core.clock.now());
    let search = store.read(move |db| Ok(Search::read(db, index, now)));
    let search = Arc::new(search.await??);
    let boards = tokio::select! {
        boards = read_boards(&ctx, &search) => boards,
        () = ctx.cancel.cancelled() => Err(CoreError::new(ErrorCode::Cancelled, "the scan stopped")),
    };
    let checked = store.write(move |db| Ok((search::check(db, index), jobs::open_titles(db)?)));
    let (checked, open) = checked.await?;
    checked?;
    let boards = boards?;
    Ok(ScanReport {
        titles: found_titles(search.titles(), &boards, &open).await?,
        places: search.places.clone(),
        boards,
    })
}

async fn found_titles(
    wanted: &[String],
    boards: &[BoardReport],
    open: &[String],
) -> Result<Vec<FoundTitle>, CoreError> {
    let mut jobs = vec![0; wanted.len()];
    for title in open {
        count(&mut jobs, &named(title, wanted));
    }
    let mut found = Vec::new();
    for (at, (title, jobs)) in wanted.iter().zip(jobs).enumerate() {
        found.push(FoundTitle {
            title: title.clone(),
            postings: boards.iter().filter_map(|board| board.named.get(at)).sum(),
            jobs,
            nearest: match jobs {
                0 => titles::nearest(title.clone()).await?,
                _ => Vec::new(),
            },
        });
    }
    Ok(found)
}

fn count(counts: &mut [u32], named: &[bool]) {
    for (count, is_named) in counts.iter_mut().zip(named) {
        *count += u32::from(*is_named);
    }
}

async fn read_boards(ctx: &OpCtx, search: &Arc<Search>) -> Result<Vec<BoardReport>, CoreError> {
    let core = &ctx.core;
    let sources = core.store.read(sources::enabled).await?;
    let total = sources.len();
    let mut sources = sources.into_iter();
    let mut reading = JoinSet::new();
    let mut boards: Vec<BoardReport> = Vec::with_capacity(total);
    loop {
        for source in sources.by_ref().take(BOARDS_AT_ONCE - reading.len()) {
            reading.spawn(read_board(core.clone(), source, search.clone()));
        }
        let read = boards.len();
        let found = search.found.load(Ordering::Relaxed);
        ctx.progress(
            read as f32 / total.max(1) as f32,
            format!("{read}/{total}/{found}"),
        );
        if read > 0
            && read == total.min(BOARDS_TO_FIND_A_NETWORK)
            && boards.iter().all(is_unreachable)
        {
            let detail = format!("none of {read} job boards could be reached");
            return Err(CoreError::new(ErrorCode::Network, detail));
        }
        let Some(board) = reading.join_next().await else {
            return Ok(boards);
        };
        boards
            .push(board.map_err(|stopped| {
                CoreError::new(ErrorCode::RunPanicked, stopped.to_string())
            })??);
    }
}

fn is_unreachable(board: &BoardReport) -> bool {
    let failure = board.failure.as_ref();
    failure.is_some_and(|failure| failure.code == ErrorCode::BoardUnreachable)
}

/// Each board has a task of its own, so the work on a large one does not hold up the download of the others.
async fn read_board(
    ctx: Ctx,
    source: Source,
    search: Arc<Search>,
) -> Result<BoardReport, CoreError> {
    let mut report = BoardReport {
        url: source.url,
        source: source.source,
        named: vec![0; search.titles().len()],
        ..BoardReport::default()
    };
    if let Err(failure) = scan_board(&ctx, &mut report, source.company, &search).await? {
        report.failure = Some(failure.into());
    }
    Ok(report)
}

/// The outer error is the store's and ends the scan. The inner one is the board's.
async fn scan_board(
    ctx: &Ctx,
    report: &mut BoardReport,
    company: Option<String>,
    search: &Search,
) -> Result<Result<(), SourceError>, CoreError> {
    let now = search.now;
    let board = match Board::find(&report.url) {
        Ok(board) => board,
        Err(unknown) => return Ok(Err(unknown)),
    };
    let mut listing = match board.list(&ctx.http).await {
        Ok(listing) => listing,
        Err(unread) => return Ok(Err(unread)),
    };
    let company = match company {
        Some(company) => Some(company),
        None => match company_of(ctx, &board).await? {
            Ok(company) => company,
            Err(unread) => return Ok(Err(unread)),
        },
    };
    if let Some(company) = company {
        for posting in &mut listing.postings {
            posting.company.clone_from(&company);
        }
    }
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
    let (whole, mut on_pages): (Vec<_>, Vec<_>) = to_read(ctx, listing.postings, report, search)
        .await?
        .into_iter()
        .partition(|(_, posting)| is_described(posting));
    let whole = whole.into_iter().map(|(_, posting)| posting).collect();
    for batch in batches(whole) {
        keep(ctx, batch, TextFrom::List, report, search).await?;
    }
    on_pages.sort_by_key(|(why, _)| *why);
    let described = describe(ctx, &board, on_pages, report, search).await?;
    if is_complete {
        let closed = ctx
            .store
            .write(move |db| jobs::close_unlisted(db, &board.url, now));
        report.closed = closed.await? as u32;
    }
    Ok(described.and(listing.stopped_by.map_or(Ok(()), Err)))
}

/// The company's name from the board's own page. The app keeps it, so no later scan asks for that page.
async fn company_of(
    ctx: &Ctx,
    board: &Board,
) -> Result<Result<Option<String>, SourceError>, CoreError> {
    let named = board.company(&ctx.http).await;
    if let Ok(Some(company)) = &named {
        let (url, company) = (board.url.clone(), company.clone());
        let kept = ctx.store.write(move |db| sources::name(db, &url, &company));
        kept.await?;
    }
    Ok(named)
}

/// Why a scan reads the text of a job, in the order it reads them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Why {
    New,
    /// The board lists a job the app has under another title.
    Renamed,
    /// The app read the page of a job it has at this time, a day ago or more. No list of a board
    /// says that a posting's text changed.
    Aged(i64),
}

/// Marks the jobs the app has as listed again, with what the board says of them now. Returns the
/// new ones the user wants, and those the app has whose page it reads again. If a board lists 1 link
/// more than 1 time, its first posting counts.
async fn to_read(
    ctx: &Ctx,
    postings: Vec<Posting>,
    report: &mut BoardReport,
    search: &Search,
) -> Result<Vec<(Why, Posting)>, CoreError> {
    let now = search.now;
    let total = postings.len();
    let mut links = HashSet::new();
    let mut to_read = Vec::new();
    let mut not_wanted: usize = 0;
    let is_first = |posting: &Posting| links.insert(posting.url.clone());
    for batch in batches(postings.into_iter().filter(is_first).collect()) {
        for posting in &batch {
            count(&mut report.named, &named(&posting.title, search.titles()));
        }
        let batch: Vec<(bool, Posting)> = batch
            .into_iter()
            .map(|posting| (search.misses(&posting).is_none(), posting))
            .collect();
        let left = ctx.store.write(move |db| {
            let mut left = Vec::new();
            let mut not_wanted = 0;
            for (is_wanted, posting) in batch {
                let Some(kept) = jobs::see(db, posting.url.as_deref(), now)? else {
                    match is_wanted {
                        true => left.push((Why::New, posting)),
                        false => not_wanted += 1,
                    }
                    continue;
                };
                if is_described(&posting) {
                    refresh(db, &scanned(posting, now), now)?;
                } else if kept.title != posting.title {
                    left.push((Why::Renamed, posting));
                } else if let Some(read_at) = kept.page_read_at
                    && read_at <= now - PAGE_READ_EVERY
                {
                    left.push((Why::Aged(read_at), posting));
                }
            }
            Ok((left, not_wanted))
        });
        let (left, missed) = left.await?;
        to_read.extend(left);
        not_wanted += missed;
    }
    report.seen_again = (total - to_read.len() - not_wanted) as u32;
    Ok(to_read)
}

/// Reads the page of each job whose listing has no description, and keeps the job at once. It stops when the
/// board stops answering, and leaves the rest for a later scan.
async fn describe(
    ctx: &Ctx,
    board: &Board,
    on_pages: Vec<(Why, Posting)>,
    report: &mut BoardReport,
    search: &Search,
) -> Result<Result<(), SourceError>, CoreError> {
    let now = search.now;
    let mut end = Ok(());
    let mut left = on_pages.into_iter();
    for (why, posting) in left.by_ref().take(DESCRIPTIONS_A_BOARD) {
        let url = posting.url.clone();
        let job = url.clone().unwrap_or_else(|| posting.title.clone());
        let reason = match board.detail(posting, &ctx.http).await {
            Ok(posting) if is_described(&posting) => {
                keep(ctx, vec![posting], TextFrom::Page, report, search).await?;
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
                report.left_for_later(why);
                end = Err(silent);
                break;
            }
            Err(unread) => Some(unread.to_string()),
        };
        if let Some(reason) = reason {
            let mark = move |db: &_| jobs::page_read(db, url.as_deref(), now);
            ctx.store.write(mark).await?;
            report.dropped.push(DroppedJob { job, reason });
        }
    }
    left.for_each(|(why, _)| report.left_for_later(why));
    Ok(end)
}

/// Where a board keeps the text of a posting.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TextFrom {
    List,
    Page,
}

/// Adds each new job the user wants, and refreshes each one the app has.
async fn keep(
    ctx: &Ctx,
    batch: Vec<Posting>,
    text: TextFrom,
    report: &mut BoardReport,
    search: &Search,
) -> Result<(), CoreError> {
    let now = search.now;
    let batch: Vec<(bool, ScannedJob)> = batch
        .into_iter()
        .map(|posting| (search.misses(&posting).is_none(), scanned(posting, now)))
        .collect();
    let kept = ctx.store.write(move |db| {
        let (mut inserted, mut seen_again) = (0, 0);
        for (is_wanted, job) in batch {
            if jobs::see(db, job.canonical_url.as_deref(), now)?.is_some() {
                refresh(db, &job, now)?;
                seen_again += 1;
            } else if is_wanted {
                let id = jobs::insert(db, &job, now)?;
                pair_twins(db, &id, &job, now)?;
                inserted += 1;
            }
            if text == TextFrom::Page {
                jobs::page_read(db, job.canonical_url.as_deref(), now)?;
            }
        }
        Ok((inserted, seen_again))
    });
    let (inserted, seen_again) = kept.await?;
    search.found.fetch_add(inserted, Ordering::Relaxed);
    report.inserted += inserted;
    report.seen_again += seen_again;
    Ok(())
}

/// Writes what the board changed of a job the app has.
fn refresh(db: &Connection, job: &ScannedJob, now: i64) -> Result<(), StoreError> {
    match jobs::refresh(db, job)? {
        Some(id) => pair_twins(db, &id, job, now),
        None => Ok(()),
    }
}

fn pair_twins(db: &Connection, id: &str, job: &ScannedJob, now: i64) -> Result<(), StoreError> {
    for twin in jobs::same_role(db, id)? {
        if is_twin(job, &twin) {
            jobs::pair(db, id, &twin.id, now)?;
        }
    }
    Ok(())
}

fn is_twin(job: &ScannedJob, twin: &Twin) -> bool {
    is_duplicate(
        &JobKey {
            company: &job.company,
            title: &job.title,
            fingerprint: job.fingerprint,
        },
        &JobKey {
            company: &twin.company,
            title: &twin.title,
            fingerprint: twin.fingerprint,
        },
    )
}

fn scanned(posting: Posting, now: i64) -> ScannedJob {
    let salary = posting.salary.as_ref();
    let pay = Pay {
        min: salary.and_then(|salary| salary.min),
        max: salary.and_then(|salary| salary.max),
        currency: salary.and_then(|salary| salary.currency.clone()),
        text: posting.salary_text.clone(),
    };
    let named = [
        posting.title.as_str(),
        &posting.company,
        &posting.location_text,
    ];
    ScannedJob {
        search_text: words(&named.join(" "), &[]).join(" "),
        role_key: role_key(&posting.company, &posting.title),
        pay,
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
