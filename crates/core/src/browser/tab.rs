use std::sync::Arc;

use findsyoujobs_cdp::CdpError;
use findsyoujobs_cdp::commands::browser::SetDownloadBehavior;
use findsyoujobs_cdp::commands::target::{
    BrowserContextId, CreateBrowserContext, DisposeBrowserContext,
};
use findsyoujobs_cdp::page::{Page, PageError};
use tokio::runtime::Handle;
use tokio::select;
use tokio::sync::{Mutex, watch};

use super::chrome::{InUse, Profile};
use super::hang::end_hang;
use super::held_back::HeldBack;
use super::{BrowserError, Identity, Jar};
use crate::clock::{Clock, Deadline};

/// A page and its lane: the queue of what the app does there, 1 thing at a time. Dropping it closes
/// the page.
pub struct Tab {
    page: Page,
    lane: Arc<Mutex<()>>,
    hung: watch::Sender<()>,
    clock: Arc<Clock>,
    jar: Option<Arc<CleanJar>>,
    chrome: InUse,
}

struct CleanJar {
    chrome: InUse,
    id: BrowserContextId,
}

impl Drop for CleanJar {
    fn drop(&mut self) {
        let dispose = DisposeBrowserContext {
            browser_context_id: self.id.clone(),
        };
        let (client, busy) = (self.chrome.0.client.clone(), self.chrome.0.busy());
        if client.is_open()
            && let Ok(runtime) = Handle::try_current()
        {
            runtime.spawn(async move {
                if let Err(error) = client.call(None, &dispose).await {
                    eprintln!("a clean jar did not go: {error}");
                }
                drop(busy);
            });
        }
    }
}

impl CleanJar {
    async fn new(chrome: &InUse) -> Result<Self, CdpError> {
        let client = &chrome.0.client;
        let context = client.call(None, &CreateBrowserContext {}).await?;
        let jar = Self {
            chrome: InUse::new(&chrome.0),
            id: context.browser_context_id,
        };
        let refuse = SetDownloadBehavior::refuse(Some(jar.id.clone()));
        client.call(None, &refuse).await?;
        Ok(jar)
    }
}

impl Tab {
    pub(super) async fn open(
        profile: &Arc<Profile>,
        jar: Jar,
        clock: &Arc<Clock>,
    ) -> Result<Self, BrowserError> {
        let chrome = profile.use_chrome().await?;
        let client = &chrome.0.client;
        let open = async {
            let jar = match jar {
                Jar::Profile => None,
                Jar::Clean => Some(CleanJar::new(&chrome).await?),
            };
            let context = jar.as_ref().map(|jar| jar.id.clone());
            Ok::<_, PageError>((Page::open(client, context).await?, jar))
        };
        let opened = clock.within(Deadline::PAGE_ACTION, open).await;
        let (page, jar) = opened.map_err(|_| BrowserError::Deadline)??;
        Ok(Self {
            page,
            lane: Arc::default(),
            hung: watch::Sender::new(()),
            clock: Arc::clone(clock),
            jar: jar.map(Arc::new),
            chrome,
        })
    }

    /// A tab for a page that this one opened, with the same cookies.
    pub fn beside(&self, page: Page) -> Self {
        Self {
            page,
            lane: Arc::default(),
            hung: watch::Sender::new(()),
            clock: Arc::clone(&self.clock),
            jar: self.jar.clone(),
            chrome: InUse::new(&self.chrome.0),
        }
    }

    /// What its pages read of the Chrome that it is in.
    pub fn identity(&self) -> Identity {
        self.chrome.0.identity
    }

    /// The page, for a view of it beside its lane. The tab closes only once this drops too.
    pub fn page(&self) -> &Page {
        &self.page
    }

    /// Runs `action` on the page once those before it have ended, for `deadline` at most.
    ///
    /// Past the deadline it fails at once, and so does every action that waits behind it. The host
    /// then ends what hangs with the smallest step that works, and the page stays open if it can.
    pub async fn run<T, F>(
        &self,
        deadline: Deadline,
        action: impl FnOnce(Page) -> F,
    ) -> Result<T, BrowserError>
    where
        F: Future<Output = Result<T, PageError>>,
    {
        let mut hung = self.hung.subscribe();
        let turn = select! {
            biased;
            _ = hung.changed() => return Err(BrowserError::Deadline),
            turn = Arc::clone(&self.lane).lock_owned() => turn,
        };
        match self.page.ended() {
            Some(crash @ CdpError::BrowserCrashed { .. }) => return Err(crash.into()),
            Some(_) => return Err(BrowserError::PageClosed),
            None => {}
        }
        let done = self.clock.within(deadline, action(self.page.clone()));
        let Ok(done) = done.await else {
            self.hung.send_replace(());
            let chrome = Arc::clone(&self.chrome.0);
            let (page, clock) = (self.page.clone(), Arc::clone(&self.clock));
            tokio::spawn(async move {
                end_hang(&page, &chrome, &clock).await;
                drop(turn);
            });
            return Err(BrowserError::Deadline);
        };
        self.page.expect_dialog(None);
        done.map_err(|error| match self.page.ended() {
            Some(ended) => ended.into(),
            None => error.into(),
        })
    }

    /// Has this Chrome send nothing that holds `email`, from any tab, until the last [`HeldBack`] is gone
    /// and [`Tab::hold_nothing_back`] comes, or until its end.
    pub async fn hold_back(&self, email: &str) -> Result<HeldBack, BrowserError> {
        let chrome = &self.chrome.0;
        let hold = chrome.gate.hold_back(&chrome.client, email);
        let held = self.clock.within(Deadline::PAGE_ACTION, hold).await;
        Ok(held.map_err(|_| BrowserError::Deadline)??)
    }

    /// The same for each line of `text` that is long enough, while this Chrome holds back an email.
    pub fn hold_back_too(&self, text: &str) {
        self.chrome.0.gate.hold_back_too(text);
    }

    /// Lets everything go again, but for a [`HeldBack`] that still lives.
    pub async fn hold_nothing_back(&self) -> Result<(), BrowserError> {
        let chrome = &self.chrome.0;
        let end = chrome.gate.hold_nothing_back(&chrome.client);
        let ended = self.clock.within(Deadline::PAGE_ACTION, end).await;
        Ok(ended.map_err(|_| BrowserError::Deadline)??)
    }

    /// Closes the page, and returns once it is gone.
    pub async fn close(self) -> Result<(), BrowserError> {
        let _turn = self.lane.lock().await;
        let closed = self.clock.within(Deadline::BROWSER_END, self.page.close());
        if let Ok(closed) = closed.await {
            return Ok(closed?);
        }
        end_hang(&self.page, &self.chrome.0, &self.clock).await;
        Ok(())
    }
}
