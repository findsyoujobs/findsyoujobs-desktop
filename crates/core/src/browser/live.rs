//! The pages that runs work on, and the pictures of the 1 that the candidate watches
//! (`coding-agent/specs/09-browser.md` section 5.3).

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex as Lock, MutexGuard, PoisonError};

use findsyoujobs_cdp::page::{Cast, Page, PageError};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tokio::select;
use tokio::sync::{Mutex, broadcast, watch};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use super::BrowserError;
use crate::app::{NoInput, NoOutput};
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
    /// The application whose form it holds, or null for a page that the candidate signs in on.
    pub application_id: Option<String>,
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

/// 1 picture of a live page.
#[derive(Clone, Debug)]
pub struct Frame {
    pub page: u32,
    pub jpeg: Arc<[u8]>,
}

struct Open {
    id: u32,
    application_id: Option<String>,
    page: Page,
    ended: CancellationToken,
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
    /// The run goes on in another tab.
    pub async fn moved_to(&self, page: &Page) {
        for open in self.live.open().iter_mut() {
            if open.id == self.id {
                open.page = page.clone();
            }
        }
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
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.open().push(Open {
            id,
            application_id,
            page: page.clone(),
            ended: CancellationToken::new(),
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

    fn changed(&self) {
        if let Err(error) = self.events.send(Event::PagesChanged) {
            eprintln!("no window heard that the live pages changed: {error}");
        }
    }

    fn found(&self, id: u32) -> Option<(Page, CancellationToken)> {
        let open = self.open();
        let found = open.iter().find(|open| open.id == id)?;
        Some((found.page.clone(), found.ended.child_token()))
    }

    async fn start(&self, view: &mut Option<View>, asked: ShowPage) -> Result<(), CoreError> {
        let Some((page, stop)) = self.found(asked.page) else {
            let detail = format!("no run works on page {} any more", asked.page);
            return Err(CoreError::new(ErrorCode::PageClosed, detail));
        };
        let cast = page.cast(asked.width, asked.height);
        let cast = self.clock.within(Deadline::PAGE_ACTION, cast).await;
        let cast = cast
            .map_err(|_| BrowserError::Deadline)?
            .map_err(BrowserError::from)?;
        *view = Some(View {
            cast: tokio::spawn(show(cast, asked.page, stop.clone(), self.frames.clone())),
            stop,
            asked,
        });
        Ok(())
    }
}

async fn show(
    mut cast: Cast,
    page: u32,
    stop: CancellationToken,
    frames: watch::Sender<Option<Frame>>,
) {
    let ended = select! {
        biased;
        () = stop.cancelled() => cast.stop().await.err(),
        error = send(&mut cast, page, &frames) => Some(error),
    };
    if let Some(error) = ended {
        eprintln!("the pictures of a page ended: {error}");
    }
    frames.send_replace(None);
}

async fn send(cast: &mut Cast, page: u32, frames: &watch::Sender<Option<Frame>>) -> PageError {
    loop {
        match cast.next().await {
            Ok(jpeg) => {
                let jpeg = jpeg.into();
                frames.send_replace(Some(Frame { page, jpeg }));
            }
            Err(error) => return error,
        }
    }
}

/// The pages the candidate can watch now.
pub async fn pages(ctx: Ctx, _input: NoInput) -> Result<LivePages, CoreError> {
    let open = ctx.live.open();
    let pages = open.iter().map(|open| LivePage {
        id: open.id,
        application_id: open.application_id.clone(),
    });
    Ok(LivePages {
        pages: pages.collect(),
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
