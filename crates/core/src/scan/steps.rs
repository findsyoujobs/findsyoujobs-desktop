//! What the newest scan did, does now and will do, for the candidate to watch
//! (`coding-agent/specs/05-discovery.md`, R5.41).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex as Lock, MutexGuard, PoisonError};

#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::Serialize;
use tokio::sync::broadcast;

use crate::app::NoInput;
use crate::clock::Clock;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::event::Event;

/// The steps of the newest scan, or nothing when none started since the app did.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ScanSteps {
    pub scan: Option<ScanRun>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ScanRun {
    /// How it ended, or null while it goes on.
    pub end: Option<ScanEnd>,
    /// The boards that the app reads with no browser.
    pub companies: CompanyBoards,
    /// The job boards that it reads in Chrome, in the order of their turns.
    pub boards: Vec<ScannedBoard>,
}

#[derive(Clone, Copy, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ScanEnd {
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub at: i64,
    /// Why it ended early, or null when it read every board it could.
    pub error: Option<ErrorCode>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct CompanyBoards {
    pub total: u32,
    /// How many had their last turn, with those that failed.
    pub over: u32,
    /// How many of those the app could not read whole.
    pub failed: u32,
    /// When the newest of them had its last turn.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub at: Option<i64>,
    /// The kinds of board that had new jobs, the most first.
    pub kinds: Vec<KindOfBoard>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct KindOfBoard {
    /// Such as `greenhouse`.
    pub source: String,
    pub new_jobs: u32,
}

#[derive(Clone, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ScannedBoard {
    /// The board's address. The live page that holds it has the same one.
    pub url: String,
    /// Such as `indeed`.
    pub source: String,
    /// The only country that it serves, or null when it serves more.
    pub country: Option<String>,
    pub state: BoardState,
    /// When it had its last turn.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub at: Option<i64>,
    pub new_jobs: u32,
    /// What the app reads there now.
    pub reading: Option<Reading>,
    /// Why the app could not read it whole.
    pub failure: Option<ErrorCode>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum BoardState {
    /// Its turn comes, or its host asked for a pause.
    Waiting,
    Now,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Reading {
    pub what: ReadingOf,
    /// The title that the app looks for, or the title of the job.
    pub title: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ReadingOf {
    /// A page of results for a title.
    Results,
    Job,
}

/// 1 board of a scan, and whether the app reads it in Chrome.
pub(super) struct Planned {
    pub board: ScannedBoard,
    pub is_in_chrome: bool,
}

impl Planned {
    pub fn new(url: String, source: String, country: Option<String>, is_in_chrome: bool) -> Self {
        Self {
            board: ScannedBoard {
                url,
                source,
                country,
                state: BoardState::Waiting,
                at: None,
                new_jobs: 0,
                reading: None,
                failure: None,
            },
            is_in_chrome,
        }
    }
}

#[derive(Default)]
struct Run {
    end: Option<ScanEnd>,
    boards: Vec<Planned>,
}

/// Remembers the newest scan. It tells the window each time that it knows more.
pub struct Scanned {
    clock: Arc<Clock>,
    events: broadcast::Sender<Event>,
    run: Lock<Option<Run>>,
}

/// The scan that goes on. If it drops with no word of its end, the scan panicked.
pub(super) struct Going<'a> {
    scanned: &'a Scanned,
    error: Option<ErrorCode>,
}

impl Going<'_> {
    pub fn reads(&self, boards: Vec<Planned>) {
        self.scanned.change(|run| run.boards = boards);
    }

    pub fn ends(mut self, error: Option<ErrorCode>) {
        self.error = error;
    }
}

impl Drop for Going<'_> {
    fn drop(&mut self) {
        let end = ScanEnd {
            at: self.scanned.clock.now(),
            error: self.error,
        };
        self.scanned.change(|run| run.end = Some(end));
    }
}

impl Scanned {
    pub fn new(clock: Arc<Clock>, events: broadcast::Sender<Event>) -> Self {
        Self {
            clock,
            events,
            run: Lock::default(),
        }
    }

    pub(super) fn begin(&self) -> Going<'_> {
        *self.run() = Some(Run::default());
        self.changed();
        Going {
            scanned: self,
            error: Some(ErrorCode::RunPanicked),
        }
    }

    pub(super) fn starts(&self, url: &str) {
        self.on(url, |board| board.state = BoardState::Now);
    }

    /// A turn of the board ended, and another one comes.
    pub(super) fn rests(&self, url: &str) {
        self.on(url, |board| {
            board.state = BoardState::Waiting;
            board.reading = None;
        });
    }

    pub(super) fn is_over(&self, url: &str, failure: Option<ErrorCode>) {
        let now = self.clock.now();
        self.on(url, |board| {
            board.state = match failure {
                Some(_) => BoardState::Failed,
                None => BoardState::Done,
            };
            board.at = Some(now);
            board.reading = None;
            board.failure = failure;
        });
    }

    pub(super) fn found(&self, url: &str, new_jobs: u32) {
        if new_jobs > 0 {
            self.on(url, |board| board.new_jobs += new_jobs);
        }
    }

    pub(crate) fn is_reading(&self, url: &str, what: ReadingOf, title: &str) {
        let title = title.to_owned();
        self.on(url, |board| board.reading = Some(Reading { what, title }));
    }

    fn on(&self, url: &str, change: impl FnOnce(&mut ScannedBoard)) {
        self.change(|run| {
            let mut boards = run.boards.iter_mut();
            if let Some(planned) = boards.find(|planned| planned.board.url == url) {
                change(&mut planned.board);
            }
        });
    }

    fn change(&self, change: impl FnOnce(&mut Run)) {
        if let Some(run) = &mut *self.run() {
            change(run);
        }
        self.changed();
    }

    fn run(&self) -> MutexGuard<'_, Option<Run>> {
        self.run.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn changed(&self) {
        if let Err(error) = self.events.send(Event::ScanChanged) {
            eprintln!("no window heard that the scan went on: {error}");
        }
    }
}

impl CompanyBoards {
    fn of<'a>(boards: impl Iterator<Item = &'a ScannedBoard>) -> Self {
        let mut all = Self {
            total: 0,
            over: 0,
            failed: 0,
            at: None,
            kinds: Vec::new(),
        };
        let mut kinds: BTreeMap<&str, u32> = BTreeMap::new();
        for board in boards {
            all.total += 1;
            all.over += u32::from(board.at.is_some());
            all.failed += u32::from(board.failure.is_some());
            all.at = all.at.max(board.at);
            *kinds.entry(&board.source).or_default() += board.new_jobs;
        }
        let kinds = kinds.into_iter().filter(|(_, new_jobs)| *new_jobs > 0);
        all.kinds
            .extend(kinds.map(|(source, new_jobs)| KindOfBoard {
                source: source.to_owned(),
                new_jobs,
            }));
        all.kinds
            .sort_by_key(|kind| std::cmp::Reverse(kind.new_jobs));
        all
    }
}

/// The steps of the newest scan.
pub async fn steps(ctx: Ctx, _input: NoInput) -> Result<ScanSteps, CoreError> {
    let run = ctx.scanned.run();
    let scan = run.as_ref().map(|run| {
        let (chrome, rest): (Vec<_>, Vec<_>) =
            run.boards.iter().partition(|planned| planned.is_in_chrome);
        ScanRun {
            end: run.end,
            companies: CompanyBoards::of(rest.iter().map(|planned| &planned.board)),
            boards: chrome.iter().map(|planned| planned.board.clone()).collect(),
        }
    });
    Ok(ScanSteps { scan })
}
