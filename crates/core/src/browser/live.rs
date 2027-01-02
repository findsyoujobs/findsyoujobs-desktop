//! The pages that runs work on, and the pictures of the 1 that the candidate watches
//! (`coding-agent/specs/09-browser.md` section 5.3).

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex as Lock, MutexGuard, PoisonError};

use findsyoujobs_cdp::page::{Cast, Driver, Hand, Page, PageError};
use findsyoujobs_store::apply as store;
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tokio::select;
use tokio::sync::{Mutex, broadcast, watch};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use super::BrowserError;
use crate::app::{NoInput, NoOutput};
use crate::apply::{Ahead, may_send};
use crate::clock::{Clock, Deadline};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::event::Event;

/// Every page the candidate can watch.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct LivePages {
    /// The oldest first.
    pub pages: Vec<LivePage>,
}

/// 1 page that a run works on.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct LivePage {
    pub id: u32,
    /// The application whose form it holds, or null for any other page.
    pub application_id: Option<String>,
    /// The address of the job board that a scan reads there, as `scan.steps` has it. The candidate can only watch such a
    /// page.
    pub board: Option<String>,
    /// Its address.
    pub url: String,
    /// How many pictures of it the window got in the last second. A page that stands still sends none.
    pub frames_a_second: u32,
    /// How far the form is, or null while the app has not read it yet.
    pub answers: Option<Answers>,
    /// Whether the candidate drives it now, and not the app.
    pub is_taken: bool,
    pub pause: Pause,
}

/// Whether the app stops before it presses Submit on a page, because the candidate asked for that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Pause {
    #[default]
    No,
    /// The app goes on up to Submit and stops there.
    Asked,
    /// The form is full, and the candidate has the page. The app presses Submit once they give it back.
    Reached,
}

/// How many answers a form has got and still wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Answers {
    /// On every page of the form so far.
    pub filled: u32,
    /// On the page that the app fills now.
    pub left: u32,
}

/// The input of `browser.show`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ShowPage {
    pub page: u32,
    /// The room for the picture, in the display's own pixels.
    pub width: u32,
    pub height: u32,
}

/// The input of `browser.take_control` and `browser.hand_back`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DrivePage {
    pub page: u32,
}

/// The input of `browser.input`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PageInput {
    pub page: u32,
    pub events: Vec<Hand>,
}

/// 1 picture of a live page.
#[derive(Clone, Debug)]
pub struct Frame {
    pub page: u32,
    pub jpeg: Arc<[u8]>,
}

struct Open {
    id: u32,
    application_id: Option<String>,
    board: Option<String>,
    page: Page,
    ended: CancellationToken,
    frames_a_second: u32,
    answers: Option<Answers>,
    ahead: Option<Ahead>,
    /// The app stopped before Submit as the candidate asked, and they have not given the page back.
    is_at_pause: bool,
}

struct View {
    asked: ShowPage,
    stop: CancellationToken,
    cast: JoinHandle<()>,
}

/// Knows each live page. The window shows 1 at a time.
pub struct Live {
    clock: Arc<Clock>,
    events: broadcast::Sender<Event>,
    next: AtomicU32,
    open: Lock<Vec<Open>>,
    view: Mutex<Option<View>>,
    frames: watch::Sender<Option<Frame>>,
}

/// Keeps the page of a run live. When it drops, the page is not live any more.
pub struct Watched {
    live: Arc<Live>,
    id: u32,
}

impl Watched {
    /// How far the form is now.
    pub fn answered(&self, answers: Answers) {
        self.live.keep(self.id, |open| {
            open.answers.replace(answers) != Some(answers)
        });
    }

    /// What the run does on this page of the form.
    pub(crate) fn plans(&self, ahead: Ahead) {
        self.live.keep(self.id, |open| {
            let is_new = open.ahead.as_ref() != Some(&ahead);
            open.ahead = Some(ahead);
            is_new
        });
    }

    /// Gives the page to the candidate, who asked for a pause before the press on Submit.
    pub(crate) async fn pauses(&self) -> Result<(), PageError> {
        let page = {
            let mut open = self.live.open();
            open.iter_mut().find(|open| open.id == self.id).map(|own| {
                own.is_at_pause = true;
                own.page.clone()
            })
        };
        if let Some(page) = page {
            page.take_control().await?;
        }
        self.live.changed();
        Ok(())
    }

    /// The run goes on in another tab.
    pub async fn moved_to(&self, page: &Page) {
        self.live.keep(self.id, |open| {
            open.page = page.clone();
            true
        });
        let mut view = self.live.view.lock().await;
        if let Some(old) = view.take_if(|view| view.asked.page == self.id)
            && let Err(error) = self.live.start(&mut view, old.end().await).await
        {
            eprintln!("the window lost the page of a run that moved to a new tab: {error}");
        }
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        self.live.open().retain(|open| {
            if open.id == self.id {
                open.ended.cancel();
            }
            open.id != self.id
        });
        self.live.changed();
    }
}

impl View {
    async fn end(self) -> ShowPage {
        self.stop.cancel();
        if let Err(error) = self.cast.await {
            eprintln!("the pictures of a page broke off: {error}");
        }
        self.asked
    }
}

impl Live {
    pub fn new(clock: Arc<Clock>, events: broadcast::Sender<Event>) -> Self {
        Self {
            clock,
            events,
            next: AtomicU32::new(1),
            open: Lock::default(),
            view: Mutex::default(),
            frames: watch::Sender::new(None),
        }
    }

    /// Makes `page` live for as long as the run on it keeps what this returns.
    pub fn watch(self: &Arc<Self>, application_id: Option<String>, page: &Page) -> Watched {
        self.add(application_id, None, page)
    }

    /// Makes the page of a job board live while a scan reads it.
    pub(crate) fn watch_board(self: &Arc<Self>, board: &str, page: &Page) -> Watched {
        self.add(None, Some(board.to_owned()), page)
    }

    fn add(
        self: &Arc<Self>,
        application_id: Option<String>,
        board: Option<String>,
        page: &Page,
    ) -> Watched {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.open().push(Open {
            id,
            application_id,
            board,
            page: page.clone(),
            ended: CancellationToken::new(),
            frames_a_second: 0,
            answers: None,
            ahead: None,
            is_at_pause: false,
        });
        self.changed();
        Watched {
            live: Arc::clone(self),
            id,
        }
    }

    /// The newest picture of the page on screen, or `None` while the window shows no page.
    pub fn frames(&self) -> watch::Receiver<Option<Frame>> {
        self.frames.subscribe()
    }

    fn open(&self) -> MutexGuard<'_, Vec<Open>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the run of an application does on the page of its form.
    pub(crate) fn ahead(&self, application_id: &str) -> Option<Ahead> {
        let open = self.open();
        let mut own = open.iter();
        let own = own.find(|open| open.application_id.as_deref() == Some(application_id))?;
        own.ahead.clone()
    }

    /// Who drives the page of an application's form, or `None` while no run has one open.
    pub(crate) fn driver(&self, application_id: &str) -> Option<Driver> {
        let open = self.open();
        let mut own = open.iter();
        let own = own.find(|open| open.application_id.as_deref() == Some(application_id))?;
        Some(own.page.driver())
    }

    /// Lets the app go on from a pause before Submit, and stop there again. It does nothing where the run
    /// has not reached its pause.
    pub(crate) async fn goes_up_to_the_pause_again(
        &self,
        application_id: &str,
    ) -> Result<(), CoreError> {
        let page = {
            let mut open = self.open();
            let mut own = open.iter_mut();
            let own = own.find(|open| open.application_id.as_deref() == Some(application_id));
            let Some(own) = own.filter(|own| own.is_at_pause) else {
                return Ok(());
            };
            own.is_at_pause = false;
            own.page.clone()
        };
        self.acted(page.hand_back()).await?;
        self.changed();
        Ok(())
    }

    pub(crate) fn changed(&self) {
        if let Err(error) = self.events.send(Event::PagesChanged) {
            eprintln!("no window heard that the live pages changed: {error}");
        }
    }

    /// Changes what the app says of a page, and tells the window when `change` says that it did.
    fn keep(&self, id: u32, change: impl FnOnce(&mut Open) -> bool) {
        let is_new = self
            .open()
            .iter_mut()
            .find(|open| open.id == id)
            .is_some_and(change);
        if is_new {
            self.changed();
        }
    }

    fn found(&self, id: u32) -> Result<(Page, CancellationToken), CoreError> {
        let open = self.open();
        let found = open.iter().find(|open| open.id == id);
        let found = found.map(|open| (open.page.clone(), open.ended.child_token()));
        let detail = format!("no run works on page {id} any more");
        found.ok_or_else(|| CoreError::new(ErrorCode::PageClosed, detail))
    }

    /// The page with this id, where the candidate can do something.
    fn drivable(&self, id: u32) -> Result<Page, CoreError> {
        let (page, _) = self.found(id)?;
        let is_of_a_scan = |open: &Open| open.id == id && open.board.is_some();
        if self.open().iter().any(is_of_a_scan) {
            let detail = format!("a scan reads page {id}, and nobody can take control there");
            return Err(CoreError::new(ErrorCode::InvalidInput, detail));
        }
        Ok(page)
    }

    /// The application whose form the app stopped before Submit on this page, as the candidate asked.
    fn at_pause(&self, id: u32) -> Option<String> {
        let open = self.open();
        let own = open.iter().find(|open| open.id == id && open.is_at_pause)?;
        own.application_id.clone()
    }

    async fn acted<T>(
        &self,
        act: impl Future<Output = Result<T, PageError>>,
    ) -> Result<T, CoreError> {
        let done = self.clock.within(Deadline::PAGE_ACTION, act).await;
        let done = done.map_err(|_| BrowserError::Deadline)?;
        Ok(done.map_err(BrowserError::from)?)
    }

    async fn start(
        self: &Arc<Self>,
        view: &mut Option<View>,
        asked: ShowPage,
    ) -> Result<(), CoreError> {
        let (page, stop) = self.found(asked.page)?;
        let cast = self.acted(page.cast(asked.width, asked.height)).await?;
        *view = Some(View {
            cast: tokio::spawn(Arc::clone(self).show(cast, page, asked.page, stop.clone())),
            stop,
            asked,
        });
        Ok(())
    }

    async fn show(self: Arc<Self>, mut cast: Cast, page: Page, id: u32, stop: CancellationToken) {
        let ended = select! {
            biased;
            () = stop.cancelled() => cast.stop().await.err(),
            error = self.send(&mut cast, id) => Some(error),
            error = self.follow(&page) => Some(error),
        };
        if let Some(error) = ended {
            eprintln!("the pictures of a page ended: {error}");
        }
        self.frames.send_replace(None);
        self.paced(id, 0);
    }

    /// Sends each picture on and counts those of each second. The count stops with the pictures, so a
    /// page that stands still costs nothing.
    async fn send(&self, cast: &mut Cast, page: u32) -> PageError {
        loop {
            if let Err(error) = self.next(cast, page).await {
                return error;
            }
            let mut count = 1;
            loop {
                let pictures = async {
                    loop {
                        match self.next(cast, page).await {
                            Ok(()) => count += 1,
                            Err(error) => return error,
                        }
                    }
                };
                let second = self.clock.within(Deadline::PICTURES_COUNTED, pictures);
                if let Ok(error) = second.await {
                    return error;
                }
                self.paced(page, count);
                if count == 0 {
                    break;
                }
                count = 0;
            }
        }
    }

    async fn next(&self, cast: &mut Cast, page: u32) -> Result<(), PageError> {
        let jpeg = cast.next().await?.into();
        self.frames.send_replace(Some(Frame { page, jpeg }));
        Ok(())
    }

    fn paced(&self, page: u32, count: u32) {
        self.keep(page, |open| {
            std::mem::replace(&mut open.frames_a_second, count) != count
        });
    }

    /// Tells the window each time the page goes to another address.
    async fn follow(&self, page: &Page) -> PageError {
        let mut url = page.url();
        loop {
            match page.moved_from(&url).await {
                Ok(next) => url = next,
                Err(error) => return error,
            }
            self.changed();
        }
    }
}

/// The pages the candidate can watch now.
pub async fn pages(ctx: Ctx, _input: NoInput) -> Result<LivePages, CoreError> {
    let now = |open: &Open| LivePage {
        id: open.id,
        application_id: open.application_id.clone(),
        board: open.board.clone(),
        url: open.page.url(),
        frames_a_second: open.frames_a_second,
        answers: open.answers,
        is_taken: open.page.driver() == Driver::Candidate,
        pause: match open.is_at_pause {
            true => Pause::Reached,
            false => Pause::No,
        },
    };
    let mut pages: Vec<_> = ctx.live.open().iter().map(now).collect();
    let read = move |db: &_| {
        for page in pages.iter_mut().filter(|page| page.pause == Pause::No) {
            if let Some(id) = &page.application_id
                && store::pause_of(db, id)?.is_some()
            {
                page.pause = Pause::Asked;
            }
        }
        Ok(pages)
    };
    Ok(LivePages {
        pages: ctx.store.read(read).await?,
    })
}

/// Sends the pictures of 1 page to the window, and ends those of the page before it.
pub async fn show_page(ctx: Ctx, input: ShowPage) -> Result<NoOutput, CoreError> {
    let mut view = ctx.live.view.lock().await;
    if let Some(old) = view.take() {
        old.end().await;
    }
    ctx.live.start(&mut view, input).await?;
    Ok(NoOutput {})
}

/// Ends the pictures. The run goes on.
pub async fn hide_page(ctx: Ctx, _input: NoInput) -> Result<NoOutput, CoreError> {
    if let Some(old) = ctx.live.view.lock().await.take() {
        old.end().await;
    }
    Ok(NoOutput {})
}

/// Gives a page to the candidate. The input that the app sends now ends first, and then the app waits.
pub async fn take_control(ctx: Ctx, input: DrivePage) -> Result<NoOutput, CoreError> {
    may_send(&ctx).await?;
    let page = ctx.live.drivable(input.page)?;
    ctx.live.acted(page.take_control()).await?;
    ctx.live.changed();
    Ok(NoOutput {})
}

/// Gives a page back to the app, which reads it anew and goes on. At a pause this lets the app press Submit.
pub async fn hand_back(ctx: Ctx, input: DrivePage) -> Result<NoOutput, CoreError> {
    let (page, _) = ctx.live.found(input.page)?;
    if let Some(id) = ctx.live.at_pause(input.page) {
        ctx.store
            .write(move |db| store::pause(db, &id, false))
            .await?;
    }
    ctx.live.acted(page.hand_back()).await?;
    ctx.live.keep(input.page, |open| {
        open.is_at_pause = false;
        true
    });
    Ok(NoOutput {})
}

/// Sends what the candidate does over the picture of a page to the page itself.
pub async fn input(ctx: Ctx, input: PageInput) -> Result<NoOutput, CoreError> {
    let (page, _) = ctx.live.found(input.page)?;
    ctx.live.acted(page.forward(&input.events)).await?;
    Ok(NoOutput {})
}
