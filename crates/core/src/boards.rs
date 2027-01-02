//! How a scan reads a board: over HTTP from its own API, or in the app's Chrome, as a person would
//! (`coding-agent/specs/05-discovery.md`, R5.26).

use std::collections::{HashSet, VecDeque};
use std::iter;
use std::time::Duration;

use findsyoujobs_sources::board::{Board, Listing};
use findsyoujobs_sources::canonical::canonical_url;
use findsyoujobs_sources::filters::WantedTitle;
use findsyoujobs_sources::http::{NoChrome, SourceError};
use findsyoujobs_sources::job_boards::{Card, JobBoard, Opens, serves};
use findsyoujobs_sources::posting::Posting;
use findsyoujobs_sources::text::plain;
use findsyoujobs_store::sources::{self, pause_over};
use serde_json::json;

use crate::apply::mouse;
use crate::browser::{BrowserError, Identity, Jar, Node, Page, PageError, Tab};
use crate::clock::{Clock, Deadline};
use crate::countries;
use crate::dispatch::Ctx;
use crate::error::CoreError;
use crate::search::Search;

/// The pages of results a scan reads for 1 title in 1 place. On a board of 25 jobs a page they hold 100 jobs, as many
/// as 1 scan reads the texts of.
const PAGES_A_SEARCH: usize = 4;
/// How often a scan tries a board that says nothing of its pace.
const TRIES_A_BOARD: u32 = 2;

/// How many jobs a page of results says there are, once it shows those it has. A heading such as "1 - 20 of 451" names
/// its own ones first, and one with no number says there are none. A page that loads more results as it scrolls can hide
/// them all for a moment. On a board with no such heading the app counts the results that the page shows, and the box
/// of `none` means 0.
const TOTAL: &str = "(verbs, row) => {
    if (row.none) return verbs.find(row.none).length ? 0 : verbs.find(row.card).filter(verbs.drawn).length || null;
    const [heading] = verbs.find(row.total);
    if (!heading) return null;
    const [, total] = heading.innerText.match(/(?:\\d+ - \\d+ of )?(\\d[\\d.,]*)/) ?? ['', '0'];
    return total === '0' || verbs.find(row.card).some(verbs.drawn) ? Number(total.replace(/\\D/g, '')) : null;
}";

/// Each result that the page shows, by its link without the query, which only names the search, or by the address of its
/// id. An advert of another site has neither, so the listing names it as a job that the app can't read.
const CARDS: &str = "(verbs, row) => {
    const text = (node) => node?.innerText.trim().replace(/\\s+/g, ' ') ?? '';
    return verbs.find(row.card).map((card) => {
        const link = card.querySelector(row.link);
        const posted = row.posted && card.querySelector(row.posted);
        const id = [card, link].map((node) => row.by_id && node?.getAttribute(row.by_id.attribute)).find(Boolean)?.split(':').pop() ?? '';
        const own = row.by_id ? id && row.by_id.address.replace('{id}', id) : link ? link.origin + link.pathname : '';
        return [link ?? card, {
            id,
            link: own,
            title: text(card.querySelector(row.title)),
            company: text(card.querySelector(row.company)),
            place: text(card.querySelector(row.place)),
            facts: [...card.querySelectorAll(row.facts)].map(text),
            posted: posted?.dateTime || posted?.title || text(posted),
        }];
    }).filter(([node]) => verbs.drawn(node));
}";

/// Waits until a click reaches the node or the button that takes away the box over it, and that one stays where it is.
/// Returns whether it is the node. A node that the page replaced is no longer there to wait for.
const IN_REACH: &str = "async (verbs, node, dismiss) => {
    for (let last = {}; node.isConnected; await new Promise(requestAnimationFrame)) {
        const next = (dismiss && verbs.find(dismiss).find(verbs.drawn)) || node;
        const { x, y } = await verbs.aim(next);
        if (x !== undefined && last.next === next && last.x === x && last.y === y) return next === node;
        last = { next, x, y };
    }
    return true;
}";

/// The job boards in Chrome that can have a job for this search.
pub(crate) fn serving(ctx: &Ctx, search: &Search) -> impl Iterator<Item = &'static JobBoard> {
    let boards = ctx.job_boards.iter();
    boards.filter(|board| !search.places_on(board).is_empty())
}

/// The job board at this link where only the candidate can apply.
pub(crate) fn by_hand(ctx: &Ctx, link: Option<&str>) -> Option<&'static JobBoard> {
    let mut boards = ctx.job_boards.iter();
    link.and_then(|link| boards.find(|board| board.applies_by_hand(link)))
}

/// The names of the job boards with jobs in this country that the app can't read there yet.
pub(crate) fn missing(ctx: &Ctx, country: &str) -> Vec<String> {
    let planned = ctx.planned_boards.iter();
    let missing = planned.filter(|(_, countries)| serves(countries, country));
    missing.map(|(name, _)| name.clone()).collect()
}

/// 1 board, and how the app reads it.
pub(crate) enum Reader {
    Api(Board),
    Chrome(Box<InChrome>),
}

impl Reader {
    pub async fn of(
        ctx: &Ctx,
        url: &str,
        search: &Search,
    ) -> Result<Result<Self, SourceError>, CoreError> {
        match InChrome::at(ctx, url) {
            Some(mut board) => {
                board.look_for(search, ctx).await?;
                Ok(Ok(Self::Chrome(Box::new(board))))
            }
            None => Ok(Board::find(url).map(Self::Api)),
        }
    }

    /// Every job that the board lists. In Chrome, those of the first page of results.
    pub async fn list(&mut self, ctx: &Ctx) -> Result<Result<Listing, SourceError>, CoreError> {
        match self {
            Self::Api(board) => Ok(board.list(&ctx.http).await),
            Self::Chrome(board) => {
                let mut listing = Listing::default();
                board.go_on(&mut listing, ctx).await?;
                Ok(match &listing.stopped_by {
                    Some(unread) if listing.jobs() == 0 => Err(unread.clone()),
                    _ => Ok(listing),
                })
            }
        }
    }

    pub async fn go_on(&mut self, listing: &mut Listing, ctx: &Ctx) -> Result<(), CoreError> {
        match self {
            Self::Api(board) => {
                board.go_on(listing, &ctx.http).await;
                Ok(())
            }
            Self::Chrome(board) => board.go_on(listing, ctx).await,
        }
    }

    /// Whether the board has pages of results that this scan still reads.
    pub fn has_more(&self) -> bool {
        matches!(self, Self::Chrome(board) if !board.rests && !board.left.is_empty())
    }

    /// Whether the app asks nothing more of the board in this scan.
    pub fn rests(&self) -> bool {
        matches!(self, Self::Chrome(board) if board.rests)
    }

    /// How many pages of results the app did not read yet.
    pub fn unread(&self) -> usize {
        match self {
            Self::Api(_) => 0,
            Self::Chrome(board) => board.left.len(),
        }
    }

    /// How often a scan tries the board.
    pub fn tries(&self) -> u32 {
        match self {
            Self::Chrome(board) if board.board.pages_an_hour.is_some() => 1,
            _ => TRIES_A_BOARD,
        }
    }

    pub async fn company(&self, ctx: &Ctx) -> Result<Option<String>, SourceError> {
        match self {
            Self::Api(board) => board.company(&ctx.http).await,
            Self::Chrome(_) => Ok(None),
        }
    }

    pub async fn detail(
        &mut self,
        posting: Posting,
        ctx: &Ctx,
    ) -> Result<Result<Posting, SourceError>, CoreError> {
        match self {
            Self::Api(board) => Ok(board.detail(posting, &ctx.http).await),
            Self::Chrome(board) => board.detail(posting, ctx).await,
        }
    }
}

/// 1 page of the results of a search.
#[derive(Clone)]
struct Results {
    title: String,
    place: String,
    page: usize,
    /// How many jobs the pages before it listed.
    listed: usize,
}

/// The page of results that the app reads: its address, and the clock that ends the wait for its load.
#[derive(Clone, Copy)]
struct Shown<'a> {
    url: &'a str,
    clock: &'a Clock,
}

impl Shown<'_> {
    /// Loads the page of results. A page can draw its jobs and never end its load.
    async fn load(self, page: &Page) -> Result<(), PageError> {
        page.go_to(self.url).await?;
        let loaded = self.clock.within(Deadline::LOAD_END, page.loaded()).await;
        loaded.unwrap_or(Ok(()))
    }
}

/// A job board in a tab of the app's Chrome, and how far the app has read it.
pub(crate) struct InChrome {
    board: &'static JobBoard,
    left: VecDeque<Results>,
    /// The address of the page of results whose jobs the app reads.
    shown: Option<String>,
    /// The tab that shows it. A failed read ends its tab, because a job can still lie over the results there.
    tab: Option<Tab>,
    /// Whether the hour has no page of the board left, or the board refused the app in it.
    rests: bool,
}

impl InChrome {
    /// The job board with this address, or `None` when the app reads none there in Chrome.
    pub fn at(ctx: &Ctx, url: &str) -> Option<Self> {
        let board = ctx.job_boards.iter().find(|board| board.url == url)?;
        Some(Self {
            board,
            left: VecDeque::new(),
            shown: None,
            tab: None,
            rests: false,
        })
    }

    /// Lines up the searches. On a board that gives a number of pages an hour, those come first that the app read the
    /// longest ago, because a scan can read only some of them.
    async fn look_for(&mut self, search: &Search, ctx: &Ctx) -> Result<(), CoreError> {
        let board = self.board;
        let places = search.places_on(self.board);
        for WantedTitle { text, .. } in search.titles() {
            self.left.extend(places.iter().map(|place| Results {
                title: text.clone(),
                place: place.clone(),
                page: 1,
                listed: 0,
            }));
        }
        if board.pages_an_hour.is_some() {
            let reads = ctx.store.read(|db| sources::last_reads(db, &board.name));
            let reads = reads.await?;
            let last_read =
                |Results {
                     title, place, page, ..
                 }: &Results| reads.get(&board.results(title, place, *page));
            (self.left.make_contiguous()).sort_by_key(last_read);
        }
        Ok(())
    }

    /// Adds the jobs of the next page of results. The first page of each search comes before any second one.
    async fn go_on(&mut self, listing: &mut Listing, ctx: &Ctx) -> Result<(), CoreError> {
        let Some(results) = self.left.front().cloned() else {
            return Ok(());
        };
        let url = (self.board).results(&results.title, &results.place, results.page);
        listing.stopped_by = match self.take_page(&url, ctx).await? {
            sources::Page::Taken => {
                self.shown = Some(url);
                let read = self.next(&results, listing, ctx).await;
                match self.rested(read, ctx).await? {
                    Ok(()) => {
                        self.left.pop_front();
                        listing.none_readable(&self.board.url)
                    }
                    Err(broken) => Some(broken),
                }
            }
            sources::Page::NoneLeft(_) => None,
            sources::Page::Refused(left) => Some(self.cooling_down(left)),
        };
        Ok(())
    }

    /// Takes the page that the app loads next from those that the board gives in an hour.
    async fn take_page(&mut self, url: &str, ctx: &Ctx) -> Result<sources::Page, CoreError> {
        let Some(most) = self.board.pages_an_hour else {
            return Ok(sources::Page::Taken);
        };
        let (board, url, now) = (self.board, url.to_owned(), ctx.clock.now());
        let take = move |db: &_| sources::take_page(db, &board.name, &url, most, now);
        let page = ctx.store.write(take).await?;
        self.rests = page != sources::Page::Taken;
        Ok(page)
    }

    /// Lets a board rest that gives a number of pages an hour, once it refused the app or gave no answer.
    async fn rested<T>(
        &mut self,
        read: Result<T, SourceError>,
        ctx: &Ctx,
    ) -> Result<Result<T, SourceError>, CoreError> {
        let is_refused = matches!(
            read,
            Err(SourceError::Status { .. }
                | SourceError::Walled { .. }
                | SourceError::Timeout { .. })
        );
        if is_refused && self.board.pages_an_hour.is_some() {
            self.rests = true;
            let url = self.shown.clone().unwrap_or_default();
            let (board, now) = (self.board, ctx.clock.now());
            let keep = move |db: &_| sources::page_refused(db, &board.name, &url, now);
            ctx.store.write(keep).await?;
        }
        Ok(read)
    }

    fn cooling_down(&self, left: Duration) -> SourceError {
        SourceError::CoolingDown {
            host: self.board.url.clone(),
            left,
        }
    }

    async fn next(
        &mut self,
        results: &Results,
        listing: &mut Listing,
        ctx: &Ctx,
    ) -> Result<(), SourceError> {
        let Results { page, .. } = results;
        self.show(ctx).await?;
        let read = self.run("read its results", |page, board| async move {
            cards(&page, board).await
        });
        let (total, cards) = read.await?;
        let cards: Vec<Card> = cards.into_iter().map(|(_, card)| card).collect();
        let links: HashSet<&String> = cards.iter().map(|card| &card.link).collect();
        let listed = results.listed + links.len();
        if self.board.is_paged() && listed < total && *page < PAGES_A_SEARCH {
            self.left.push_back(Results {
                page: page + 1,
                listed,
                ..results.clone()
            });
        }
        let country = match &self.board.countries[..] {
            [only] => countries::find(only).ok().map(|country| country.name),
            _ => None,
        };
        (self.board).add(listing, cards, country, ctx.clock.now());
        Ok(())
    }

    /// The job with the text that a click on its result opens. The app finds a job that no scan just listed by its
    /// title.
    pub async fn detail(
        &mut self,
        posting: Posting,
        ctx: &Ctx,
    ) -> Result<Result<Posting, SourceError>, CoreError> {
        if let Some(seconds) = self.board.seconds_a_job {
            let next = (ctx.next_paced_job.lock().await)
                .entry(&self.board.name)
                .or_default()
                .clone();
            let mut next = next.lock().await;
            if let Some(due) = *next {
                ctx.clock.until(due).await;
            }
            *next = Some(pause_over(ctx.clock.now(), Duration::from_secs(seconds)));
        }
        let place = match self.board.with_country {
            true => &*posting.location_text,
            false => "",
        };
        let by_title = || self.board.results(&posting.title, place, 1);
        let url = self.shown.get_or_insert_with(by_title).clone();
        if self.tab.is_none() {
            match self.take_page(&url, ctx).await? {
                sources::Page::Taken => {}
                sources::Page::NoneLeft(left) | sources::Page::Refused(left) => {
                    return Ok(Err(self.cooling_down(left)));
                }
            }
            let shown = self.show(ctx).await;
            if let Err(unread) = self.rested(shown, ctx).await? {
                return Ok(Err(unread));
            }
        }
        let read = self.text_at(url, posting, ctx).await;
        self.rested(read, ctx).await
    }

    /// The job with the text that a click on its result opens in the page of results at `url`.
    async fn text_at(
        &mut self,
        url: String,
        posting: Posting,
        ctx: &Ctx,
    ) -> Result<Posting, SourceError> {
        let link = posting.url.clone().unwrap_or_default();
        let results = url.clone();
        let clock = &ctx.clock;
        let open = |page, board| async move {
            let results = Shown {
                url: &results,
                clock,
            };
            open(&page, board, results, &link).await
        };
        let html = self
            .run("open a job", open)
            .await?
            .ok_or_else(|| SourceError::BadReply {
                url,
                reason: "the results do not list the job".to_owned(),
            })?;
        Ok(Posting {
            description: plain(&html),
            ..posting
        })
    }

    /// Shows the page of results. A board that refuses the headless Chrome gets the candidate's own from then on, and so
    /// does every other site (`coding-agent/specs/09-browser.md`, R9.3). One that gives a number of pages an hour gets
    /// no second try.
    async fn show(&mut self, ctx: &Ctx) -> Result<(), SourceError> {
        let seen = self.open_tab(ctx).await?;
        let shown = self.load(ctx).await;
        let is_refused = matches!(shown, Err(SourceError::Status { status: 403, .. }));
        if !is_refused || seen == Identity::Chrome || self.board.pages_an_hour.is_some() {
            return shown;
        }
        let changed = ctx.browser.set_identity(Identity::Chrome).await;
        changed.map_err(|broken| self.unread(broken))?;
        self.open_tab(ctx).await?;
        self.load(ctx).await
    }

    /// Opens the board's tab when it has none, and returns what the board sees there.
    async fn open_tab(&mut self, ctx: &Ctx) -> Result<Identity, SourceError> {
        if let Some(tab) = &self.tab {
            return Ok(tab.identity());
        }
        let jar = match self.board.needs_sign_in {
            true => Jar::Profile,
            false => Jar::Clean,
        };
        let opened = ctx.browser.open(jar).await;
        let opened = opened.map_err(|broken| self.unread(broken))?;
        Ok(self.tab.insert(opened).identity())
    }

    async fn load(&mut self, ctx: &Ctx) -> Result<(), SourceError> {
        ctx.http.page_pause().await;
        let url = self.shown.clone().unwrap_or_default();
        let clock = &ctx.clock;
        let load = |page: Page, _| async move { Shown { url: &url, clock }.load(&page).await };
        self.run("load its results", load).await
    }

    async fn run<T, F>(
        &mut self,
        step: &str,
        act: impl FnOnce(Page, &'static JobBoard) -> F,
    ) -> Result<T, SourceError>
    where
        F: Future<Output = Result<T, PageError>>,
    {
        let board = self.board;
        let before_a_wall = |page: Page| {
            let act = act(page.clone(), board);
            async move {
                tokio::select! {
                    biased;
                    done = act => done.map(Ok),
                    url = wall(&page, board) => url.map(|url| Err(SourceError::Walled { url })),
                }
            }
        };
        let done = match &self.tab {
            Some(tab) => tab.run(Deadline::PAGE_LOAD, before_a_wall).await,
            None => Err(BrowserError::PageClosed),
        };
        let done = done.unwrap_or_else(|broken| Err(self.unread(broken)));
        done.inspect_err(|unread| {
            self.tab = None;
            eprintln!("{}: the app could not {step}: {unread}", board.name);
        })
    }

    fn unread(&self, broken: BrowserError) -> SourceError {
        let url = self.shown.clone().unwrap_or_default();
        let reason = broken.to_string();
        match broken {
            BrowserError::Missing { .. } => SourceError::NoChrome {
                why: NoChrome::Missing,
                reason,
            },
            BrowserError::TooOld { .. } => SourceError::NoChrome {
                why: NoChrome::TooOld,
                reason,
            },
            BrowserError::ProfileInUse
            | BrowserError::LaunchFailed { .. }
            | BrowserError::NoAnswer { .. }
            | BrowserError::IdentityNotApplied { .. } => SourceError::NoChrome {
                why: NoChrome::NotStarted,
                reason,
            },
            BrowserError::Deadline => SourceError::Timeout { url },
            BrowserError::Page(PageError::HttpStatus { status, .. }) => {
                SourceError::Status { url, status }
            }
            BrowserError::Page(PageError::Dns { .. } | PageError::LoadFailed { .. }) => {
                SourceError::Unreachable { url, reason }
            }
            BrowserError::PageClosed | BrowserError::Page(_) => {
                SourceError::BadReply { url, reason }
            }
        }
    }
}

/// Ends once the page stands where the board wants a sign-in or a check, and returns that address.
async fn wall(page: &Page, board: &JobBoard) -> Result<String, PageError> {
    let mut url = page.url();
    while !board.is_wall(&url) {
        url = page.moved_from(&url).await?;
    }
    Ok(url)
}

/// The script with the row's selectors, for a call that gives it the page's helpers.
fn of_row(script: &str, board: &JobBoard) -> String {
    format!("(verbs) => ({script})(verbs, {})", json!(board))
}

/// How many jobs the search found, and the results of this page.
async fn cards(page: &Page, board: &JobBoard) -> Result<(usize, Vec<(Node, Card)>), PageError> {
    let total = page.wait_until(&of_row(TOTAL, board)).await?;
    let cards = match total {
        0 => Vec::new(),
        _ => page.survey(&of_row(CARDS, board)).await?,
    };
    Ok((total, cards))
}

/// Clicks the result with this link, and returns the text that opens, as HTML. `None` when no result has the link.
async fn open(
    page: &Page,
    board: &JobBoard,
    results: Shown<'_>,
    link: &str,
) -> Result<Option<String>, PageError> {
    while let Some((result, card)) = result_of(page, board, link).await? {
        if press(page, &result, board, results).await? {
            let text = board.text.replace("{id}", &card.id);
            return text_of(page, board, &text, results).await.map(Some);
        }
    }
    Ok(None)
}

async fn result_of(
    page: &Page,
    board: &JobBoard,
    link: &str,
) -> Result<Option<(Node, Card)>, PageError> {
    let (_, cards) = cards(page, board).await?;
    let is_wanted = |card: &Card| canonical_url(&card.link).is_ok_and(|other| other == link);
    Ok(cards.into_iter().find(|(_, card)| is_wanted(card)))
}

/// Clicks a node, or takes away the box over it. Returns whether the node got the click. The page can change while the
/// app moves the mouse, so the caller looks for the node again after a `false`. A click on what the page moved there
/// can have opened anything, so the app then loads the results again.
async fn press(
    page: &Page,
    node: &Node,
    board: &JobBoard,
    results: Shown<'_>,
) -> Result<bool, PageError> {
    let dismiss = vec![json!(board.dismiss)];
    let pressed = match page.ask(node, IN_REACH, dismiss).await {
        Ok(true) => page.click(node, &mouse()).await.map(|_| true),
        Ok(false) => clear(page, board).await.map(|()| false),
        Err(broken) => Err(broken),
    };
    match pressed {
        Err(PageError::ClickNotReceived) if board.pages_an_hour.is_none() => {
            results.load(page).await.map(|()| false)
        }
        Err(
            PageError::NodeGone { .. } | PageError::TargetHidden | PageError::ClickBlocked { .. },
        ) => Ok(false),
        pressed => pressed,
    }
}

/// Clicks the button that takes away the box over the page, and waits until the page draws it no more.
async fn clear(page: &Page, board: &JobBoard) -> Result<(), PageError> {
    let drawn = format!(
        "(verbs) => verbs.find({}).filter(verbs.drawn).map((node) => [node, null])",
        json!(board.dismiss)
    );
    let Some((button, ())) = page.survey(&drawn).await?.into_iter().next() else {
        return Ok(());
    };
    page.click(&button, &mouse()).await?;
    let gone = "async (verbs, node) => {
        while (node.isConnected && verbs.drawn(node)) await new Promise(requestAnimationFrame);
    }";
    page.ask(&button, gone, Vec::new()).await
}

/// The text of the job that a click opened, as HTML, or nothing when the board has only a link to it. After it the page
/// shows the results again. A click that comes before the page's own script is ready leads to the job's own page, which
/// has no button to close it.
async fn text_of(
    page: &Page,
    board: &JobBoard,
    text: &str,
    results: Shown<'_>,
) -> Result<String, PageError> {
    let own = match &board.opens {
        Opens::Tab => page.opened().await?,
        Opens::Beside | Opens::Over(_) => page.clone(),
    };
    let texts: Vec<&str> = iter::once(text).chain(board.elsewhere.as_deref()).collect();
    let texts = texts.join(", ");
    let opened = own.wait_for(&texts).await?;
    let read = "(_, node, text) => node.matches(text) ? node.innerHTML : ''";
    let html = own.ask(&opened, read, vec![json!(text)]).await?;
    let close = match &board.opens {
        Opens::Tab => {
            own.close().await?;
            return Ok(html);
        }
        Opens::Beside => return Ok(html),
        Opens::Over(close) => close,
    };
    while let Some(button) = page.query(close).await?.first() {
        if press(page, button, board, results).await? {
            let gone = format!(
                "(async () => {{
                    const isShown = () => [...document.querySelectorAll({})].some((text) => text.checkVisibility());
                    while (isShown()) await new Promise(requestAnimationFrame);
                }})()",
                json!(texts)
            );
            page.read(&gone).await?;
            return Ok(html);
        }
    }
    results.load(page).await?;
    Ok(html)
}
