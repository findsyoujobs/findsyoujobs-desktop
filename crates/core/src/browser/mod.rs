//! The browser host: the 1 part of the app that starts, drives and ends Chrome. It runs headless, on
//! folders of the app's own, and talks to Chrome over a pipe that no other program can open.

mod chrome;
mod error;
mod hang;
mod installed;
mod tab;

use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use findsyoujobs_cdp::page::{
    Arrival, AxEntry, Dialog, DialogAnswer, Key, Keystroke, Leave, MousePath, Node, Page,
    PageError, Paper, PathStep, PdfOptions, Pressed, TypingPlan,
};

pub use chrome::installed_at;
pub use error::BrowserError;
pub use installed::{BrowserStatus, InstalledChrome, status};
pub use tab::Tab;

use crate::clock::{Clock, Deadline, TimedOut};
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

    /// Opens a blank tab for a site, and starts Chrome when it does not run.
    pub async fn open(&self, jar: Jar) -> Result<Tab, BrowserError> {
        Tab::open(&self.sites, jar, &self.clock).await
    }

    /// Prints `html` to a PDF, in a Chrome that visits no site.
    pub async fn print_pdf(
        &self,
        html: String,
        options: PdfOptions,
    ) -> Result<Vec<u8>, BrowserError> {
        let tab = Tab::open(&self.printer, Jar::Clean, &self.clock).await?;
        let print = |page: Page| async move { page.print_pdf(&html, &options).await };
        let pdf = tab.run(Deadline::PDF_PRINT, print).await?;
        tab.close().await?;
        Ok(pdf)
    }

    /// Closes every Chrome, and returns once each is gone. The next use starts it again.
    pub async fn close(&self) {
        tokio::join!(self.sites.close(), self.printer.close());
    }

    /// Closes every Chrome when the app quits, so the next start finds its profiles free. A Chrome that
    /// hangs at its own start ends once the app is gone, because its pipe ends then.
    pub async fn quit(&self) {
        if let Err(TimedOut) = self
            .clock
            .within(Deadline::BROWSER_QUIT, self.close())
            .await
        {
            eprintln!("Chrome did not close before the app quit");
        }
    }
}
