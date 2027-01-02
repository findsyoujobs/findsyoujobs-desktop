pub mod steps;

use std::collections::{HashSet, VecDeque};
use std::iter;
use std::mem;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use findsyoujobs_sources::board::{Listing, lists_newest};
use findsyoujobs_sources::filters::{WantedTitle, named};
use findsyoujobs_sources::http::SourceError;
use findsyoujobs_sources::identity::{JobKey, fingerprint, is_duplicate, role_key};
use findsyoujobs_sources::posting::{Posting, Workplace};
use findsyoujobs_sources::trust::trust_flags;
use findsyoujobs_sources::words::words;
use findsyoujobs_store::jobs::{self, Kept, Pay, ScannedJob, Twin};
use findsyoujobs_store::ops::{self, RequestedBy, State, Subject};
use findsyoujobs_store::sources::{self, Source};
use findsyoujobs_store::{Connection, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::task::{JoinError, JoinSet};

use crate::app::NoInput;
use crate::boards::{self, Reader};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::places::{self, WantedPlace};
use crate::runner::kinds::OpCtx;
use crate::runner::{self, ListInput, Operation, OperationInput};
use crate::search::{self, Fits, Search, SearchPart};
use crate::titles;
use steps::{Going, Planned};

/// The kind of operation a scan is.
pub const KIND: &str = "scan";

const BOARDS_AT_ONCE: usize = 8;
/// When a scan reaches none of this many boards, the network is gone and it asks no more of them.
const BOARDS_TO_FIND_A_NETWORK: usize = 16;
const TRIES_A_BOARD: u32 = 2;
/// A scan waits at most this long in all for 1 board whose host asks for pauses.
const LONGEST_WAIT: Duration = Duration::from_mins(5);
const DESCRIPTIONS_A_BOARD: usize = 100;
/// A scan reads the page of a job the app has at most this often, in milliseconds.
const PAGE_READ_EVERY: i64 = 24 * 60 * 60 * 1_000;
const SHORTEST_DESCRIPTION: usize = 200;
const JOBS_A_WRITE: usize = 200;
/// A write of a scan takes no further job once it has held the store this long, in milliseconds.
const LONGEST_WRITE: i64 = 50;

/// The result of a scan.
#[derive(Serialize, Deserialize)]
pub struct ScanReport {
    pub boards: Vec<BoardReport>,
    /// The titles and the places the scan looked for.
    pub titles: Vec<FoundTitle>,
    pub places: Vec<WantedPlace>,
}

impl ScanReport {
    /// Whether every board failed before it listed a job the app can read, so the scan says nothing about jobs.
    pub fn read_none(&self) -> bool {
        let mut boards = self.boards.iter();
        !self.boards.is_empty()
            && boards.all(|board| {
                board.failure.is_some() && board.fetched as usize == board.dropped.len()
            })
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
/// [not wanted](BoardReport::not_wanted). The app keeps every one but the dropped ones and those with no wanted
/// title.
#[derive(Default, Serialize, Deserialize)]
pub struct BoardReport {
    pub url: String,
    /// The kind of job board, such as `greenhouse`.
    pub source: String,
    pub fetched: u32,
    /// The new jobs that fit the user's search and whose texts it looked for. A page that failed gave none.
    pub inserted: u32,
    /// The jobs the app already had and did not leave out.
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

/// A job the board listed and the app did not keep, because it can't read what the list says of it.
#[derive(Serialize, Deserialize)]
pub struct DroppedJob {
    /// The job's link, or its title when the board gave no link the app can read.
    pub job: String,
    pub reason: String,
}

impl BoardReport {
    /// How many of the board's jobs miss what the user looks for.
    pub fn not_wanted(&self) -> u32 {
        let dropped = self.dropped.len() as u32;
        self.fetched - self.inserted - self.seen_again - self.waiting - dropped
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
        .submit(KIND, &ctx.caller, nothing, json!({}))
        .await?;
    runner::get(ctx, OperationInput { id }).await
}

/// Checks the stored jobs again after an update. Then it queues the last scan again when the end of the app cut it
/// short. It does so 1 time, so a scan that ends the app can't do it at every start. The app calls it once, after the
/// runner's own recovery and before its queue starts.
pub async fn recover(ctx: &Ctx) -> Result<(), CoreError> {
    search::check_after_update(&ctx.store).await?;
    let cut_short = ctx.store.read(|db| ops::cut_short(db, KIND)).await?;
    if let Some(id) = cut_short {
        ctx.runner.retry(&id, RequestedBy::App).await?;
    }
    Ok(())
}

/// Reads every board that is turned on, until the candidate cancels. What it kept by then stays. At its end
/// it checks every job once more, because a board can change a job and the user their search meanwhile.
pub(crate) async fn scan(ctx: OpCtx, _input: NoInput) -> Result<ScanReport, CoreError> {
    let scanned = Arc::clone(&ctx.core.scanned);
    let going = scanned.begin();
    let report = read(ctx, &going).await;
    going.ends(report.as_ref().err().map(CoreError::code));
    report
}

async fn read(ctx: OpCtx, going: &Going<'_>) -> Result<ScanReport, CoreError> {
    let store = &ctx.core.store;
    let (index, now) = (places::index().await?, ctx.core.clock.now());
    let search = store.read(move |db| Ok(Search::read(db, index, now)));
    let search = Arc::new(search.await??);
    let boards = tokio::select! {
        boards = read_boards(&ctx, &search, going) => boards,
        () = ctx.cancel.cancelled() => Err(CoreError::new(ErrorCode::Cancelled, "the scan stopped")),
    };
    let mut next = Some(String::new());
    while let Some(last) = next {
        let clock = Arc::clone(&ctx.core.clock);
        let some = move |db: &_| {
            let ends_at = clock.running() + LONGEST_WRITE;
            let goes_on = || clock.running() < ends_at;
            Ok(search::check_after(db, index, &last, goes_on))
        };
        next = store.write(some).await??;
    }
    let boards = boards?;
    let open = store.read(jobs::open_titles).await?;
    Ok(ScanReport {
        titles: found_titles(search.titles(), &boards, &open).await?,
        places: search.places.clone(),
        boards,
    })
}

async fn found_titles(
    wanted: &[WantedTitle],
    boards: &[BoardReport],
    open: &[String],
) -> Result<Vec<FoundTitle>, CoreError> {
    let mut jobs = vec![0; wanted.len()];
    for title in open {
        count(&mut jobs, &named(title, wanted));
    }
    let mut found = Vec::new();
    for (at, (WantedTitle { text, .. }, jobs)) in wanted.iter().zip(jobs).enumerate() {
        found.push(FoundTitle {
            title: text.clone(),
            postings: boards.iter().filter_map(|board| board.named.get(at)).sum(),
            jobs,
            nearest: match jobs {
                0 => titles::nearest(text.clone()).await?,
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

async fn read_boards(
    ctx: &OpCtx,
    search: &Arc<Search>,
    going: &Going<'_>,
) -> Result<Vec<BoardReport>, CoreError> {
    let core = &ctx.core;
    let read = |db: &_| Ok((sources::enabled(db)?, sources::turned_off(db)?));
    let (mut sources, off) = core.store.read(read).await?;
    sources.extend(boards::serving(core, search).map(|board| Source {
        url: board.url.clone(),
        source: board.name.clone(),
        company: None,
    }));
    sources.retain(|board| !off.contains(&board.source));
    let total = sources.len();
    going.reads(sources.iter().map(|source| planned(core, source)).collect());
    let mut waiting: VecDeque<Turn> = sources
        .into_iter()
        .map(|source| Turn::new(source, search))
        .collect();
    let mut reading = JoinSet::new();
    let mut resting = JoinSet::new();
    let mut boards: Vec<BoardReport> = Vec::with_capacity(total);
    let mut silent_turns = Some(0);
    loop {
        while reading.len() < BOARDS_AT_ONCE
            && let Some(turn) = waiting.pop_front()
        {
            core.scanned.starts(&turn.report.url);
            reading.spawn(read_board(core.clone(), turn, search.clone()));
        }
        let read = boards.len();
        let found = search.found.load(Ordering::Relaxed);
        ctx.progress(
            read as f32 / total.max(1) as f32,
            format!("{read}/{total}/{found}"),
        );
        let is_over = reading.is_empty() && resting.is_empty();
        if let Some(silent @ 1..) = silent_turns
            && (is_over || silent >= BOARDS_TO_FIND_A_NETWORK)
        {
            let detail = format!("{silent} tries reached no job board");
            return Err(CoreError::new(ErrorCode::Network, detail));
        }
        let (turn, next) = tokio::select! {
            Some(read) = reading.join_next() => read.map_err(panicked)??,
            Some(rested) = resting.join_next() => {
                waiting.push_back(rested.map_err(panicked)?);
                continue;
            }
            else => return Ok(boards),
        };
        silent_turns = silent_turns
            .filter(|_| turn.is_silent())
            .map(|silent| silent + 1);
        match &next {
            Next::Over => {
                let failure = turn.report.failure.as_ref().map(|failure| failure.code);
                core.scanned.is_over(&turn.report.url, failure);
            }
            Next::Again | Next::After(_) => core.scanned.rests(&turn.report.url),
        }
        match next {
            Next::Over => boards.push(turn.report),
            Next::Again => waiting.push_back(turn),
            Next::After(pause) => {
                resting.spawn(rest(core.clone(), turn, pause));
            }
        }
    }
}

fn planned(ctx: &Ctx, Source { url, source, .. }: &Source) -> Planned {
    let board = ctx.job_boards.iter().find(|board| board.url == *url);
    let country = board.and_then(|board| match &board.countries[..] {
        [only] => Some(only.clone()),
        _ => None,
    });
    Planned::new(url.clone(), source.clone(), country, board.is_some())
}

fn panicked(stopped: JoinError) -> CoreError {
    CoreError::new(ErrorCode::RunPanicked, stopped.to_string())
}

/// Gives the turn back once the pause that the board's host asked for is over.
async fn rest(ctx: Ctx, turn: Turn, pause: Duration) -> Turn {
    let over = sources::pause_over(ctx.clock.now(), pause);
    ctx.clock.until(over).await;
    turn
}

/// 1 board on its way through a scan. Each turn goes on where the last one stopped.
struct Turn {
    company: Option<String>,
    report: BoardReport,
    /// What reads the board, from its first turn on.
    reader: Option<Reader>,
    /// The part of the list that the earlier turns read. Its new jobs move on to `pages`, and their links stay.
    listing: Option<Listing>,
    /// The jobs whose pages are still to be read, once the list is done.
    pages: Option<Vec<(Why, Posting)>>,
    /// Why the list, or the company's name, stays unread.
    lacks: Option<SourceError>,
    /// The link of the last job whose page gave no answer.
    silent: Option<String>,
    pages_read: usize,
    tries: u32,
    waited: Duration,
}

/// What a board does after a turn.
enum Next {
    Over,
    Again,
    After(Duration),
}

impl Turn {
    fn new(source: Source, search: &Search) -> Self {
        Self {
            company: source.company,
            report: BoardReport {
                url: source.url,
                source: source.source,
                named: vec![0; search.titles().len()],
                ..BoardReport::default()
            },
            reader: None,
            listing: None,
            pages: None,
            lacks: None,
            silent: None,
            pages_read: 0,
            tries: 0,
            waited: Duration::ZERO,
        }
    }

    /// Notes the error that ended a turn. A turn that asked for nothing, because the host still
    /// rests, is no try.
    fn stop(&mut self, broken: &SourceError) -> Next {
        self.report.failure = Some(broken.clone().into());
        if !matches!(broken, SourceError::CoolingDown { .. }) {
            self.tries += 1;
        }
        let pause = broken.pause();
        self.waited += pause;
        if !broken.may_pass() || self.tries >= TRIES_A_BOARD || self.waited > LONGEST_WAIT {
            Next::Over
        } else if pause.is_zero() {
            Next::Again
        } else {
            Next::After(pause)
        }
    }

    /// Whether nothing of the board reached the app.
    fn is_silent(&self) -> bool {
        let failure = self.report.failure.as_ref();
        self.listing.is_none()
            && self.pages.is_none()
            && failure.is_some_and(|failure| {
                matches!(
                    failure.code,
                    ErrorCode::BoardUnreachable | ErrorCode::BoardTimedOut
                )
            })
    }
}

/// Each board has a task of its own, so the work on a large one does not hold up the download of the others.
async fn read_board(
    ctx: Ctx,
    mut turn: Turn,
    search: Arc<Search>,
) -> Result<(Turn, Next), CoreError> {
    let known = turn.reader.take().map(Ok);
    let mut reader = match known.unwrap_or_else(|| Reader::of(&ctx, &turn.report.url, &search)) {
        Ok(reader) => reader,
        Err(unknown) => {
            let next = turn.stop(&unknown);
            return Ok((turn, next));
        }
    };
    let next = take_turn(&ctx, &mut reader, &mut turn, &search).await?;
    turn.reader = Some(reader);
    Ok((turn, next))
}

async fn take_turn(
    ctx: &Ctx,
    reader: &mut Reader,
    turn: &mut Turn,
    search: &Search,
) -> Result<Next, CoreError> {
    loop {
        if turn.pages.is_none() {
            let mut listing = match turn.listing.take() {
                Some(mut listing) => {
                    reader.go_on(&mut listing, ctx).await;
                    listing
                }
                None => match reader.list(ctx).await {
                    Ok(listing) => listing,
                    Err(unread) => return Ok(turn.stop(&unread)),
                },
            };
            turn.lacks.clone_from(&listing.stopped_by);
            if turn.company.is_none() {
                match company_of(ctx, reader, &turn.report.url, search).await? {
                    Ok(company) => turn.company = company,
                    Err(unread) => turn.lacks = turn.lacks.take().or(Some(unread)),
                }
            }
            if let Some(lacks) = turn.lacks.clone() {
                let next = turn.stop(&lacks);
                if !matches!(next, Next::Over) {
                    turn.listing = Some(listing);
                    return Ok(next);
                }
            }
            if let Some(company) = &turn.company {
                for posting in &mut listing.postings {
                    posting.company.clone_from(company);
                }
            }
            let pages = keep_listed(ctx, &mut listing, &mut turn.report, search);
            turn.pages = Some(pages.await?);
            turn.listing = reader.has_more().then_some(listing);
        }
        let next = describe(ctx, reader, turn, search).await?;
        let is_read = matches!(next, Next::Over) && turn.report.failure.is_none();
        if !is_read || !reader.has_more() {
            return Ok(next);
        }
        turn.pages = None;
    }
}

/// Keeps what the list says of its jobs, and closes the jobs that a whole list misses, except on a board that lists
/// only its newest ones. Returns the jobs whose pages the scan reads, in that order.
async fn keep_listed(
    ctx: &Ctx,
    listing: &mut Listing,
    report: &mut BoardReport,
    search: &Search,
) -> Result<Vec<(Why, Posting)>, CoreError> {
    let is_every_job = listing.is_complete() && !lists_newest(&report.source);
    report.fetched += listing.jobs() as u32;
    let unreadable: Vec<String> = listing.rejected.iter().map(|job| job.job.clone()).collect();
    let dropped = listing.rejected.drain(..).map(|rejected| DroppedJob {
        job: rejected.job,
        reason: rejected.reason,
    });
    report.dropped.extend(dropped);
    let (whole, mut on_pages): (Vec<_>, Vec<_>) =
        to_read(ctx, mem::take(&mut listing.postings), report, search)
            .await?
            .into_iter()
            .partition(|(_, posting)| is_described(posting));
    let whole = whole.into_iter().map(|(_, posting)| posting).collect();
    for batch in batches(whole) {
        keep(ctx, batch, TextFrom::List, report, search).await?;
    }
    if is_every_job {
        let (url, now) = (report.url.clone(), search.now);
        let close = move |db: &_| jobs::close_unlisted(db, &url, now, &unreadable);
        report.closed = write(ctx, search, close).await? as u32;
    }
    on_pages.sort_by_cached_key(|(why, posting)| (*why, search.fits(posting).is_place_unclear));
    Ok(on_pages)
}

/// The company's name from the board's own page. The app keeps it, so no later scan asks for that page.
async fn company_of(
    ctx: &Ctx,
    reader: &Reader,
    url: &str,
    search: &Search,
) -> Result<Result<Option<String>, SourceError>, CoreError> {
    let named = reader.company(ctx).await;
    if let Ok(Some(company)) = &named {
        let (url, company) = (url.to_owned(), company.clone());
        write(ctx, search, move |db| sources::name(db, &url, &company)).await?;
    }
    Ok(named)
}

/// Why a scan reads the text of a job, in the order it reads them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Why {
    New,
    /// A job the app kept with no text fits the user's search now.
    Unread,
    /// The board lists a job the app has under another title.
    Renamed,
    /// The app read the page of a job it has at this time, a day ago or more. No list of a board
    /// says that a posting's text changed.
    Aged(i64),
}

/// Marks the jobs the app has as listed again, with what the board says of them now, and adds the new ones that
/// have a wanted title and miss the rest of the search. Returns the new ones the user wants, and those the app has
/// whose page it reads. If a board lists 1 link more than 1 time, its first posting counts.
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
        type Left = (Vec<(Why, Posting)>, usize);
        let batch = fitted(batch, search);
        let left = write_each(
            ctx,
            search,
            batch,
            move |db, (fits, posting), left: &mut Left| {
                let (left, not_wanted) = left;
                let Some(kept) = jobs::see(db, posting.url.as_deref(), now)? else {
                    match fits.misses {
                        None => left.push((Why::New, posting)),
                        Some(misses) => {
                            *not_wanted += 1;
                            leave_out(db, posting, misses, now)?;
                        }
                    }
                    return Ok(());
                };
                let misses = still_misses(fits, &kept);
                let is_left_unread = misses.is_some() && !kept.has_words;
                if is_described(&posting) || is_left_unread && kept.page_read_at.is_none() {
                    let is_unread = stays_on_board(misses, posting.source) && !kept.has_words;
                    refresh(db, &scanned(posting, is_unread, now), now)?;
                } else if let Some(why) = why_read(&kept, &posting.title, now)
                    && !is_left_unread
                {
                    left.push((why, posting));
                    return Ok(());
                }
                *not_wanted += usize::from(kept.is_left_out);
                Ok(())
            },
        );
        let (left, missed) = left.await?;
        to_read.extend(left);
        not_wanted += missed;
    }
    report.seen_again += (total - to_read.len() - not_wanted) as u32;
    Ok(to_read)
}

/// The part of the user's search that a job the app has misses now. A job in the list that only grew old stays
/// there.
fn still_misses(fits: Fits, kept: &Kept) -> Option<SearchPart> {
    let grew_old = fits.misses == Some(SearchPart::Age) && !kept.is_left_out;
    fits.misses.filter(|_| !grew_old)
}

/// Whether the text of a job that misses this part stays on its board. A job that misses a word of the text needs
/// it, because the app judges the job by the text it has. A board that lists only its newest jobs can't give it later.
fn stays_on_board(misses: Option<SearchPart>, source: &str) -> bool {
    misses.is_some_and(|part| part != SearchPart::Keyword) && !lists_newest(source)
}

/// Keeps a new job that misses a part of the search other than the title, under that part.
fn leave_out(
    db: &Connection,
    posting: Posting,
    misses: SearchPart,
    now: i64,
) -> Result<(), StoreError> {
    if misses != SearchPart::Title {
        let is_unread = stays_on_board(Some(misses), posting.source);
        let job = scanned(posting, is_unread, now);
        let id = jobs::insert(db, &job, now)?;
        jobs::set_fit(db, &id, Some(&misses.to_string()), false)?;
    }
    Ok(())
}

/// Why a scan reads the page of a job the app has, or `None` when it does not.
fn why_read(kept: &Kept, title: &str, now: i64) -> Option<Why> {
    match kept.page_read_at {
        _ if kept.title != title => Some(Why::Renamed),
        _ if kept.is_trashed => None,
        None => (!kept.has_words).then_some(Why::Unread),
        Some(_) if !(kept.has_words || kept.is_left_out || kept.has_failed) => Some(Why::Unread),
        Some(read_at) => (read_at <= now - PAGE_READ_EVERY).then_some(Why::Aged(read_at)),
    }
}

/// Whether the board gave no answer for now. Such an error says nothing of the posting.
pub(crate) fn is_silent(error: &SourceError) -> bool {
    matches!(
        error,
        SourceError::RateLimited { .. }
            | SourceError::CoolingDown { .. }
            | SourceError::Timeout { .. }
            | SourceError::Unreachable { .. }
    )
}

/// Reads the page of each job whose listing has no description, and keeps the job at once, also when the page
/// fails. If the board stops answering, its next turn goes on with the rest. A job whose page gives no answer comes
/// last then, and if it gives none again, the board's next page of results is read without it. The last turn keeps the
/// new jobs that it leaves with no description, and a later scan reads them.
async fn describe(
    ctx: &Ctx,
    reader: &mut Reader,
    turn: &mut Turn,
    search: &Search,
) -> Result<Next, CoreError> {
    let now = search.now;
    let mut left: VecDeque<(Why, Posting)> = turn.pages.take().unwrap_or_default().into();
    let mut stopped_by = turn.lacks.clone();
    let mut next = Next::Over;
    while turn.pages_read < DESCRIPTIONS_A_BOARD
        && let Some((_, listed)) = left.front()
    {
        let (posting, error) = match reader.detail(listed.clone(), ctx).await {
            Ok(posting) if has_words(&posting) => (posting, None),
            Ok(posting) => (posting, Some(ErrorCode::PostingEmpty)),
            Err(silent) if is_silent(&silent) => {
                if turn.silent == listed.url && reader.has_more() {
                    break;
                }
                next = turn.stop(&silent);
                if silent.pause().is_zero() {
                    turn.silent.clone_from(&listed.url);
                    left.rotate_left(1);
                }
                stopped_by = Some(silent);
                break;
            }
            Err(unread) => (listed.clone(), Some(CoreError::from(unread).code())),
        };
        let (text, report) = (TextFrom::Page { error }, &mut turn.report);
        keep(ctx, vec![posting], text, report, search).await?;
        turn.pages_read += 1;
        left.pop_front();
    }
    if matches!(next, Next::Over) {
        turn.report.failure = stopped_by.map(BoardFailure::from);
        turn.report.seen_again += left.len() as u32;
        let new = left.iter().filter(|(why, _)| *why == Why::New);
        let new: Vec<Posting> = new.map(|(_, posting)| posting.clone()).collect();
        for batch in batches(new) {
            let batch = fitted(batch, search);
            let add_unread = move |db: &_, (fits, posting): (Fits, Posting), added: &mut u32| {
                if jobs::see(db, posting.url.as_deref(), now)?.is_none() {
                    let job = scanned(posting, true, now);
                    add(db, &job, fits.is_place_unclear, now)?;
                    *added += 1;
                }
                Ok(())
            };
            let added = write_each(ctx, search, batch, add_unread).await?;
            found(ctx, search, &turn.report.url, added);
            turn.report.waiting += added;
            turn.report.seen_again -= added;
        }
    }
    turn.pages = Some(left.into());
    Ok(next)
}

fn fitted(batch: Vec<Posting>, search: &Search) -> Vec<(Fits, Posting)> {
    batch
        .into_iter()
        .map(|posting| (search.fits(&posting), posting))
        .collect()
}

/// Adds a new job that misses nothing. Returns its id.
fn add(
    db: &Connection,
    job: &ScannedJob,
    is_place_unclear: bool,
    now: i64,
) -> Result<String, StoreError> {
    let id = jobs::insert(db, job, now)?;
    jobs::set_fit(db, &id, None, is_place_unclear)?;
    Ok(id)
}

/// Where a board keeps the text of a posting.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TextFrom {
    List,
    /// Its own page, and why that page gave no text.
    Page {
        error: Option<ErrorCode>,
    },
}

/// Adds each new job, under "Left out" when it misses the search, and refreshes each one the app has. A posting
/// that says less than the text of a job changes nothing of it.
async fn keep(
    ctx: &Ctx,
    batch: Vec<Posting>,
    text: TextFrom,
    report: &mut BoardReport,
    search: &Search,
) -> Result<(), CoreError> {
    let now = search.now;
    let batch = fitted(batch, search);
    let kept = write_each(
        ctx,
        search,
        batch,
        move |db, (fits, posting), kept: &mut (u32, u32)| {
            let (inserted, seen_again) = kept;
            let url = posting.url.clone();
            if let Some(kept) = jobs::see(db, url.as_deref(), now)? {
                let says_less = !is_described(&posting)
                    && (kept.has_text || kept.has_words && !has_words(&posting));
                if !says_less {
                    let misses = still_misses(fits, &kept);
                    let is_unread = stays_on_board(misses, posting.source) && !kept.has_words;
                    refresh(db, &scanned(posting, is_unread, now), now)?;
                }
                *seen_again += 1;
            } else if let Some(misses) = fits.misses {
                leave_out(db, posting, misses, now)?;
            } else {
                let job = scanned(posting, false, now);
                let id = add(db, &job, fits.is_place_unclear, now)?;
                pair_twins(db, &id, &job, now)?;
                *inserted += 1;
            }
            if let TextFrom::Page { error } = text {
                let error = error.map(|code| code.to_string());
                jobs::page_read(db, url.as_deref(), now, error.as_deref())?;
            }
            Ok(())
        },
    );
    let (inserted, seen_again) = kept.await?;
    found(ctx, search, &report.url, inserted);
    report.inserted += inserted;
    report.seen_again += seen_again;
    Ok(())
}

fn found(ctx: &Ctx, search: &Search, board: &str, new_jobs: u32) {
    search.found.fetch_add(new_jobs, Ordering::Relaxed);
    ctx.scanned.found(board, new_jobs);
}

/// Runs `job` once no other board of this scan writes, so the rest of the app waits for 1 write of the scan at most.
async fn write<T: Send + 'static>(
    ctx: &Ctx,
    search: &Search,
    job: impl FnOnce(&Connection) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, CoreError> {
    let _turn = search.writing.lock().await;
    Ok(ctx.store.write(job).await?)
}

/// Runs `job` on each item and returns what they add up to. It begins a new write whenever 1 has held the store for
/// [`LONGEST_WRITE`], and never in the middle of an item.
async fn write_each<T: Send + 'static, S: Default + Send + 'static>(
    ctx: &Ctx,
    search: &Search,
    items: Vec<T>,
    job: impl Fn(&Connection, T, &mut S) -> Result<(), StoreError> + Copy + Send + 'static,
) -> Result<S, CoreError> {
    let (mut left, mut sum) = (VecDeque::from(items), S::default());
    while !left.is_empty() {
        let clock = Arc::clone(&ctx.clock);
        let some = move |db: &Connection| {
            let ends_at = clock.running() + LONGEST_WRITE;
            while let Some(item) = left.pop_front() {
                job(db, item, &mut sum)?;
                if clock.running() >= ends_at {
                    break;
                }
            }
            Ok((left, sum))
        };
        (left, sum) = write(ctx, search, some).await?;
    }
    Ok(sum)
}

/// Writes what the board changed of a job the app has.
pub(crate) fn refresh(db: &Connection, job: &ScannedJob, now: i64) -> Result<(), StoreError> {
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

/// The posting as the app keeps it. An `unread` one leaves its text on the board.
pub(crate) fn scanned(posting: Posting, unread: bool, now: i64) -> ScannedJob {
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
        job_types: json!(posting.job_types).to_string(),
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
        description: if unread {
            String::new()
        } else {
            posting.description
        },
        posted_at: posting.posted_at,
        posted_text: posting.posted_text,
        source: posting.source,
        board_url: posting.board_url,
    }
}

fn has_words(posting: &Posting) -> bool {
    !posting.description.trim().is_empty()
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
