//! The browser host: the 1 part of the app that starts, drives and ends Chrome. It runs headless, on
//! folders of the app's own, and talks to Chrome over a pipe that no other program can open.

mod chrome;
mod error;
mod hang;
mod held_back;
mod identity;
mod installed;
pub mod live;
mod tab;

use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use findsyoujobs_cdp::page::{
    Answered, Arrival, AxEntry, Dialog, DialogAnswer, Driver, Key, Keystroke, Leave, MousePath,
    Node, Page, PageError, Paper, PathStep, PdfOptions, Pressed, TypingPlan,
};

pub use chrome::installed_at;
pub use error::BrowserError;
pub use held_back::HeldBack;
pub use identity::{Identity, Screen};
pub use installed::{BrowserStatus, InstalledChrome, status};
pub use live::{Answers, Frame, Live, Watched};
pub use tab::Tab;

use crate::clock::{Clock, Deadline};
use chrome::Profile;
use tokio::sync::Mutex;

/// Whose cookies a tab has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jar {
    /// Those of the app's own profile, with every site the candidate signed in to.
    Profile,
    /// None, and what the tab gathers goes with it.
    Clean,
}

/// Owns every Chrome the app runs: 1 for sites, and 1 that only prints. Each starts at its first use
/// and closes after 5 minutes with no tab.
pub struct Host {
    clock: Arc<Clock>,
    sites: Arc<Profile>,
    printer: Arc<Profile>,
    found_at_start: Option<PathBuf>,
    search: Arc<Mutex<()>>,
}

impl Host {
    /// A host that starts the first Chrome it finds at `chromes`, which [`installed_at`] lists. The
    /// profiles live in `data_dir`.
    pub fn new(chromes: Vec<PathBuf>, data_dir: &Path, clock: Arc<Clock>) -> Self {
        let profile = |name: &str| {
            let (chromes, clock) = (chromes.clone(), Arc::clone(&clock));
            Arc::new(Profile::new(chromes, data_dir, name, clock))
        };
        let printer = profile("chrome-pdf");
        Self {
            sites: profile("chrome"),
            found_at_start: printer.installed().ok().map(Path::to_owned),
            printer,
            search: Arc::default(),
            clock,
        }
    }

    /// Starts the Chrome that prints and the one that visits sites, unless they run. The second waits for the
    /// first, because only the first start has to read Chrome from the disk.
    pub async fn start(&self, is_test_run: bool) -> Result<(), BrowserError> {
        self.printer.use_chrome(false).await?;
        self.sites.use_chrome(is_test_run).await?;
        Ok(())
    }

    /// Opens a blank tab for a site, and starts Chrome when it does not run.
    pub async fn open(&self, jar: Jar) -> Result<Tab, BrowserError> {
        Tab::open(self.sites.use_chrome(false).await?, jar, &self.clock).await
    }

    /// Opens a blank tab for a form that a test run fills and never sends, with the cookies of the app's own
    /// profile. Its Chrome holds back what can carry a form, from [`Tab::writes`] until its own end, so this
    /// waits for the other tabs to close when it needs a Chrome that nobody wrote in.
    pub async fn open_for_test_run(&self) -> Result<Tab, BrowserError> {
        Tab::open(
            self.sites.use_chrome(true).await?,
            Jar::Profile,
            &self.clock,
        )
        .await
    }

    /// Names the candidate's main display, once, before a site has to see the candidate's own Chrome.
    pub fn is_on(&self, display: Screen) {
        self.sites.display.get_or_init(|| display);
    }

    /// Shows every site this identity from now on, also after the app starts again. It waits until each open tab has
    /// closed, so no caller may hold 1.
    pub async fn set_identity(&self, identity: Identity) -> Result<(), BrowserError> {
        self.sites.set_identity(identity).await
    }

    /// Prints `html` to a PDF, in a Chrome that visits no site.
    pub async fn print_pdf(
        &self,
        html: String,
        options: PdfOptions,
    ) -> Result<Vec<u8>, BrowserError> {
        let chrome = self.printer.use_chrome(false).await?;
        let tab = Tab::open(chrome, Jar::Clean, &self.clock).await?;
        let print = |page: Page| async move { page.print_pdf(&html, &options).await };
        let pdf = tab.run(Deadline::PDF_PRINT, print).await?;
        tab.close().await?;
        Ok(pdf)
    }

    /// Closes every Chrome, and returns once each is gone. The next use starts it again. The app calls this
    /// as it quits, so the next start finds the profiles free.
    pub async fn close(&self) {
        tokio::join!(self.sites.close(), self.printer.close());
    }
}
