use std::collections::HashSet;

use findsyoujobs_sources::board::{Board, is_open_board, lists_newest};
use findsyoujobs_sources::words::words;
use findsyoujobs_store::sources::{self, Source};
use findsyoujobs_store::{DueAt, chats, jobs, ops};
use serde::{Deserialize, Serialize};

use crate::agent::change;
use crate::app::{NoInput, NoOutput};
use crate::boards;
use crate::dispatch::{Caller, Ctx};
use crate::error::{CoreError, ErrorCode};
use crate::places;
use crate::prefs::{self, Prefs, spelled_out};
use crate::scan::{self, BoardReport, ScanReport};
use crate::schedule::{Plan, ScanEvery};
use crate::search::Search;

/// The company to follow: its name, or a link into its job board or its own site.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Follow {
    pub company: String,
}

/// The board that `sources.unfollow` is about: any link into it.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Unfollow {
    pub url: String,
}

/// The input of `sources.set_enabled`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Enabled {
    /// A `source` of the `job_boards` that `sources.list` returns, such as `naukri`.
    pub source: String,
    pub is_enabled: bool,
}

/// The output of `sources.follow`.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FollowedBoard {
    /// The bare link of the board, with no query and no job.
    pub url: String,
    /// The kind of job board, such as `greenhouse`.
    pub source: String,
    /// The company's name, or null until the app has 1 of its jobs.
    pub company: Option<String>,
    /// Whether the user followed it already.
    pub was_followed: bool,
}

/// The output of `sources.list`: the job boards the candidate follows, the oldest first, and the boards of many companies.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Sources {
    pub sources: Vec<FollowedSource>,
    /// The boards of many companies in the countries of the user's search, then those for every country. A scan reads
    /// each one that is on.
    pub job_boards: Vec<SearchedBoard>,
    /// How many kinds of company board a scan reads, such as Greenhouse and Lever.
    pub company_systems: u32,
    /// The job boards that the app can't read yet, for each country of the user's search that has some.
    pub missing: Vec<MissingBoards>,
    /// Null until a scan finished.
    pub last_scan: Option<LastScan>,
    pub scan_every: ScanEvery,
    /// When the app starts the next scan by itself, in milliseconds since 1970, UTC. Null while a scan is
    /// queued or runs, and when the user picked no interval.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_u64))
    )]
    pub next_scan_at: Option<i64>,
}

/// The job boards of 1 country that the app can't read there yet.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct MissingBoards {
    /// The country's ISO 3166-1 alpha-2 code.
    pub country: String,
    /// The kinds of job board, such as `seek`.
    pub boards: Vec<String>,
}

/// What the last finished scan did with all its job boards, followed or not.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LastScan {
    /// How many boards the app read whole.
    pub read: u32,
    /// How many jobs it found that fit the user's search and that the app did not have.
    pub new_jobs: u32,
    /// The boards the app did not read whole, by company. The next scan reads them again.
    pub unread: Vec<UnreadBoard>,
    /// Whether the app read no board at all, so the scan failed.
    pub read_none: bool,
    /// How many new jobs the app left out, because they miss what the user looks for.
    pub not_wanted: u32,
    /// Whether the user looks for other titles or places now.
    pub is_search_old: bool,
    /// The titles the user wants that no job of the list has.
    pub empty_titles: Vec<EmptyTitle>,
}

/// A wanted title that the last scan found no job for.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct EmptyTitle {
    pub title: String,
    /// How many postings name it that miss the rest of the user's search.
    pub postings: u32,
    /// Up to 3 titles like it that the user does not have, the nearest first.
    pub nearest: Vec<String>,
}

/// A job board that the last finished scan did not read whole.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct UnreadBoard {
    pub url: String,
    /// The kind of job board, such as `greenhouse`.
    pub source: String,
    /// The company's name, or null when the app does not know it.
    pub company: Option<String>,
    pub failure: ErrorCode,
}

/// A job board the candidate follows, and what the last scan got from it.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FollowedSource {
    pub url: String,
    /// The kind of job board, such as `greenhouse`.
    pub source: String,
    /// The company's name, or null until the app has 1 of its jobs, and for a board of many companies.
    pub company: Option<String>,
    /// Null when the last finished scan did not include this board.
    pub last_read: Option<LastRead>,
}

/// A job board of many companies. A scan searches it for the user's titles and places, or reads its newest jobs.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SearchedBoard {
    /// The kind of job board, such as `naukri`.
    pub source: String,
    /// The countries it has jobs in, by their ISO 3166-1 alpha-2 codes. Empty when it has jobs in every country.
    pub countries: Vec<String>,
    /// False once the user turned it off.
    pub is_enabled: bool,
    /// How many of its jobs are in the user's list, whatever the filters.
    pub in_list: u32,
    /// Null when the last finished scan did not include this board.
    pub last_read: Option<LastRead>,
}

impl SearchedBoard {
    fn add_site(&mut self, other: Self) {
        self.countries.extend(other.countries);
        let read = self.last_read.take().into_iter().chain(other.last_read);
        self.last_read = read.reduce(|one, other| LastRead {
            at: one.at,
            jobs: one.jobs + other.jobs,
            not_wanted: one.not_wanted + other.not_wanted,
            unread: one.unread + other.unread,
            failure: one.failure.or(other.failure),
        });
    }
}

/// What the last finished scan got from 1 job board.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LastRead {
    /// Milliseconds since 1970, UTC.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_u64))
    )]
    pub at: i64,
    /// How many jobs the board listed.
    pub jobs: u32,
    /// How many new jobs the app left out, because they miss what the user looks for.
    pub not_wanted: u32,
    /// How many pages of results wait for a later scan, because the board gives only some in an hour.
    pub unread: u32,
    /// Why the app did not read the whole board, or null when it did.
    pub failure: Option<ErrorCode>,
}

pub async fn follow(ctx: Ctx, input: Follow) -> Result<FollowedBoard, CoreError> {
    let now = ctx.clock.now();
    let known = ctx.store.read(sources::enabled).await?;
    let typed = input.company.trim();
    let shipped = |url: &str| known.iter().find(|board| board.url == url).cloned();
    let board = match Board::find(typed).or_else(|_| Board::find(&format!("https://{typed}"))) {
        Ok(board) => shipped(&board.url).unwrap_or(Source {
            url: board.url,
            source: board.source.name.to_owned(),
            company: None,
        }),
        Err(unknown) => match named(&known, typed) {
            Some(board) => board.clone(),
            None => return Err(unknown.into()),
        },
    };
    let (caller, followed) = (ctx.caller, board.clone());
    let follow = move |db: &_| {
        let Source {
            url,
            source,
            company,
        } = &followed;
        let was_followed = sources::followed(db)?.iter().any(|other| other.url == *url);
        let act = || sources::follow(db, url, source, now);
        match &caller {
            Caller::User => {
                act()?;
                chats::keep_switch(db, source, true)?;
            }
            Caller::Agent(turn) => {
                let about = company.as_ref().unwrap_or(url);
                change::of_board(db, turn, about, (Some(url), source), act)?;
            }
        }
        Ok(was_followed)
    };
    Ok(FollowedBoard {
        was_followed: ctx.store.write(follow).await?,
        url: board.url,
        source: board.source,
        company: board.company,
    })
}

/// The board of the company whose name, or whose site, the user typed.
fn named<'a>(boards: &'a [Source], typed: &str) -> Option<&'a Source> {
    let site = site_name(typed);
    called(boards, typed).or_else(|| match site {
        Some(name) => called(boards, name),
        None => started(boards, typed),
    })
}

/// The board whose company or whose link has this name, whatever its capitals, spaces and marks.
fn called<'a>(boards: &'a [Source], name: &str) -> Option<&'a Source> {
    let name = words(name, &[]).concat();
    boards.iter().find(|board| {
        let slug = board.url.rsplit('/').next();
        let names = [board.company.as_deref(), slug];
        let mut names = names.into_iter().flatten();
        !name.is_empty() && names.any(|other| words(other, &[]).concat() == name)
    })
}

/// The board of the 1 company whose name starts with the typed words, as "Scale" does "Scale AI", or whose
/// whole name starts them, as in "GitLab Inc."
fn started<'a>(boards: &'a [Source], typed: &str) -> Option<&'a Source> {
    let typed = words(typed, &[]);
    let mut started = boards.iter().filter(|board| {
        let company = words(board.company.as_deref().unwrap_or_default(), &[]);
        let is_empty = company.is_empty() || typed.is_empty();
        !is_empty && (company.starts_with(&typed) || typed.starts_with(&company))
    });
    started.next().filter(|_| started.next().is_none())
}

/// The name in a site's address, such as "gitlab" of `https://about.gitlab.com/jobs/`.
fn site_name(typed: &str) -> Option<&str> {
    let address = typed.split_once("://").map_or(typed, |(_, rest)| rest);
    let host = address.split(['/', '?', '#']).next()?;
    let mut labels = host.rsplit('.').skip(1).peekable();
    if host.contains(char::is_whitespace) || labels.peek().is_none() {
        return None;
    }
    let is_ending = |label: &&str| ["co", "com", "org", "net", "ac"].contains(label);
    labels.find(|label| !is_ending(label))
}

pub async fn unfollow(ctx: Ctx, input: Unfollow) -> Result<NoOutput, CoreError> {
    let Board { source, url, .. } = Board::find(&input.url)?;
    let caller = ctx.caller;
    let unfollow = move |db: &_| {
        let act = || sources::unfollow(db, &url);
        match &caller {
            Caller::User => act(),
            Caller::Agent(turn) => {
                change::of_board(db, turn, &input.url, (Some(&url), source.name), act)
            }
        }
    };
    ctx.store.write(unfollow).await?;
    Ok(NoOutput {})
}

pub async fn set_enabled(ctx: Ctx, input: Enabled) -> Result<NoOutput, CoreError> {
    let Enabled { source, is_enabled } = input;
    let is_in_chrome = ctx.job_boards.iter().any(|board| board.name == source);
    if !is_in_chrome && !is_open_board(&source) {
        let unknown = format!("the app reads no job board named {source}");
        return Err(CoreError::new(ErrorCode::BoardUnknown, unknown));
    }
    let caller = ctx.caller;
    let switch = move |db: &_| {
        let act = || sources::set_enabled(db, &source, is_enabled);
        match &caller {
            Caller::User => {
                act()?;
                chats::keep_switch(db, &source, is_enabled)
            }
            Caller::Agent(turn) => change::of_board(db, turn, &source, (None, &source), act),
        }
    };
    ctx.store.write(switch).await?;
    Ok(NoOutput {})
}

pub async fn list(ctx: Ctx, _input: NoInput) -> Result<Sources, CoreError> {
    let (index, now) = (places::index().await?, ctx.clock.now());
    let read = move |db: &_| {
        let last = ops::last_result(db, scan::KIND)?;
        Ok((
            sources::followed(db)?,
            sources::enabled(db)?,
            last,
            prefs::read(db),
            Plan::read(db)?,
            sources::turned_off(db)?,
            jobs::by_source(db)?,
            Search::read(db, index, now),
        ))
    };
    let (followed, boards, last, wanted, plan, off, in_list, search) = ctx.store.read(read).await?;
    let (wanted, plan, search) = (wanted?, plan?, search?);
    let last: Option<(i64, ScanReport)> = last
        .map(|(at, result)| serde_json::from_value(result).map(|report| (at, report)))
        .transpose()
        .map_err(|error| CoreError::new(ErrorCode::InvalidOutput, error.to_string()))?;
    let last_read = |url: &str| {
        let (at, report) = last.as_ref()?;
        let board = report.boards.iter().find(|board| board.url == url)?;
        Some(LastRead {
            at: *at,
            jobs: board.fetched,
            not_wanted: board.not_wanted(),
            unread: board.unread,
            failure: board.failure.as_ref().map(|failure| failure.code),
        })
    };
    let sources = followed
        .into_iter()
        .map(|board| FollowedSource {
            last_read: last_read(&board.url),
            url: board.url,
            company: board.company.filter(|_| !lists_newest(&board.source)),
            source: board.source,
        })
        .collect();
    let job_board = |source: &str, url: &str, countries: &[String]| SearchedBoard {
        source: source.to_owned(),
        countries: countries.to_owned(),
        is_enabled: !off.contains(source),
        in_list: in_list.get(source).copied().unwrap_or_default(),
        last_read: last_read(url),
    };
    let mut job_boards: Vec<SearchedBoard> = Vec::new();
    for board in boards::serving(&ctx, &search) {
        let on_site = job_board(&board.name, &board.url, &board.countries);
        match job_boards
            .last_mut()
            .filter(|last| last.source == on_site.source)
        {
            Some(board) => board.add_site(on_site),
            None => job_boards.push(on_site),
        }
    }
    let open = boards.iter().filter(|board| is_open_board(&board.source));
    job_boards.extend(open.map(|board| job_board(&board.source, &board.url, &[])));
    let of_companies = boards.iter().map(|board| &board.source);
    let of_companies: HashSet<_> = of_companies.filter(|kind| !lists_newest(kind)).collect();
    let missing = search.countries().into_iter().map(|country| MissingBoards {
        country: country.to_owned(),
        boards: boards::missing(&ctx, country),
    });
    let last_scan = last.map(|(_, report)| LastScan::of(report, &boards, &wanted));
    Ok(Sources {
        sources,
        job_boards,
        company_systems: of_companies.len() as u32,
        missing: missing.filter(|gap| !gap.boards.is_empty()).collect(),
        last_scan,
        scan_every: plan.every,
        next_scan_at: plan.next(now).map(DueAt::at_ms),
    })
}

impl LastScan {
    fn of(report: ScanReport, boards: &[Source], wanted: &Prefs) -> Self {
        let looked_for = report.titles.iter().map(|found| &found.title);
        let read_none = report.read_none();
        let is_search_old = !looked_for.eq(&wanted.titles) || report.places != wanted.places;
        let company = |url: &str| {
            let board = boards.iter().find(|board| board.url == url)?;
            board.company.clone()
        };
        let mut unread: Vec<UnreadBoard> = report
            .boards
            .iter()
            .filter_map(|board| {
                Some(UnreadBoard {
                    url: board.url.clone(),
                    source: board.source.clone(),
                    company: company(&board.url),
                    failure: board.failure.as_ref()?.code,
                })
            })
            .collect();
        unread.sort_by_key(|board| {
            let link = board.url.trim_start_matches("https://");
            board.company.as_deref().unwrap_or(link).to_lowercase()
        });
        let is_wanted = |title: &String| {
            let title = spelled_out(title);
            wanted.titles.iter().any(|kept| spelled_out(kept) == title)
        };
        let empty = report.titles.into_iter();
        let empty = empty.filter(|found| found.jobs == 0 && is_wanted(&found.title));
        let new_jobs = |board: &BoardReport| board.inserted + board.waiting;
        Self {
            read: (report.boards.len() - unread.len()) as u32,
            new_jobs: report.boards.iter().map(new_jobs).sum(),
            unread,
            read_none,
            not_wanted: report.boards.iter().map(BoardReport::not_wanted).sum(),
            is_search_old,
            empty_titles: empty
                .map(|found| EmptyTitle {
                    title: found.title,
                    postings: found.postings,
                    nearest: found
                        .nearest
                        .into_iter()
                        .filter(|title| !is_wanted(title))
                        .collect(),
                })
                .collect(),
        }
    }
}
