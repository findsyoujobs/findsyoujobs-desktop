//! What the app says of the Google Chrome on this computer (`coding-agent/specs/09-browser.md`, R9.9).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_cdp::pace;
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::Serialize;

use super::chrome::oldest;
use super::{BrowserError, Host};
use crate::app::NoInput;
use crate::dispatch::Ctx;
use crate::error::CoreError;
use crate::event::Event;

const LOOK_EVERY: Duration = Duration::from_secs(5);
/// An installer writes Chrome's program before every part it needs, so the first starts can fail.
const STARTS_WHILE_IT_INSTALLS: u32 = 12;

/// The output of `browser.status`.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct BrowserStatus {
    /// `null` when Google Chrome is at none of the places its installer uses.
    pub chrome: Option<InstalledChrome>,
}

/// A Google Chrome that started and answered.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct InstalledChrome {
    /// Its full version, such as `143.0.7499.110`.
    pub version: String,
    /// The app on macOS, and the program on any other operating system.
    pub path: PathBuf,
    /// Whether it was there when the app started.
    pub found_at_start: bool,
    /// The oldest version that the app works with, when this one is older.
    pub needs: Option<String>,
}

/// Starts Chrome and asks for its version. When the computer has none, the app looks again by itself
/// until it has 1.
pub async fn status(ctx: Ctx, _input: NoInput) -> Result<BrowserStatus, CoreError> {
    let chrome = match ctx.browser.chrome().await {
        Ok(chrome) => Some(chrome),
        Err(BrowserError::Missing { .. }) => {
            look_again(&ctx);
            None
        }
        Err(error) => return Err(error.into()),
    };
    Ok(BrowserStatus { chrome })
}

impl Host {
    async fn chrome(&self) -> Result<InstalledChrome, BrowserError> {
        let program = self.printer.installed()?;
        let (version, needs) = match self.printer.use_chrome(false).await {
            Ok(chrome) => (chrome.0.version.clone(), None),
            Err(BrowserError::TooOld { version }) => (version, Some(oldest())),
            Err(error) => return Err(error),
        };
        Ok(InstalledChrome {
            version,
            needs,
            path: app_of(program).to_owned(),
            found_at_start: self.found_at_start.as_deref() == Some(program),
        })
    }
}

/// The app that holds `program`, as Finder shows it.
fn app_of(program: &Path) -> &Path {
    let is_app = |folder: &&Path| folder.extension().is_some_and(|end| end == "app");
    program.ancestors().find(is_app).unwrap_or(program)
}

/// Looks for Chrome until it answers, or until it is there and does not start, and says so. Only 1 such
/// search runs in the app.
fn look_again(ctx: &Ctx) {
    let Ok(turn) = Arc::clone(&ctx.browser.search).try_lock_owned() else {
        return;
    };
    let ctx = ctx.clone();
    tokio::spawn(async move {
        let mut starts = 0;
        while starts < STARTS_WHILE_IT_INSTALLS {
            pace(LOOK_EVERY).await;
            match ctx.browser.chrome().await {
                Ok(_) => break,
                Err(BrowserError::Missing { .. }) => {}
                Err(error) => {
                    starts += 1;
                    eprintln!("the new Chrome did not start: {error}");
                }
            }
        }
        drop(turn);
        if let Err(error) = ctx.events.send(Event::BrowserStatusChanged) {
            eprintln!("no window heard that Chrome is there: {error}");
        }
    });
}
