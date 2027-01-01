//! What the app says of Google Chrome, and how it notices a Chrome that the user installs while it runs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use findsyoujobs_core::browser::{Host, installed_at};
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Dispatcher};
use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::event::Event;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::TryRecvError;

use crate::chrome_clock::chrome_clock;
use crate::common::context;
use crate::program::write_program;
use crate::rig::Outcome;
use crate::waits::{Failure, MINUTE, within};

/// An app that looks for Chrome at `chromes`. Its clock stands still, so a slow computer ends no start.
struct App {
    dispatcher: Dispatcher,
    host: Arc<Host>,
    events: Receiver<Event>,
    folder: TempDir,
}

impl App {
    fn looking_at(clock: Clock, chromes: impl Fn(&Path) -> Vec<PathBuf>) -> Result<Self, Failure> {
        let (mut ctx, folder) = context()?;
        let chromes = chromes(folder.path());
        ctx.browser = Arc::new(Host::new(chromes, folder.path(), Arc::new(clock)));
        Ok(Self {
            host: Arc::clone(&ctx.browser),
            events: ctx.events.subscribe(),
            dispatcher: Dispatcher::start(ACTIONS, || ctx)?,
            folder,
        })
    }

    async fn status(&self) -> Result<Value, ErrorCode> {
        let status = self.dispatcher.dispatch("browser.status", json!({})).await;
        status.map_err(|error| error.code())
    }

    /// Puts a program at the place where the app looks, whole from its first moment.
    fn install(&self, script: &str) -> Result<PathBuf, Failure> {
        let (half, whole) = (self.folder.path().join("half"), chrome_in(&self.folder));
        write_program(&half, script)?;
        fs::rename(half, &whole)?;
        Ok(whole)
    }
}

fn chrome_in(folder: impl AsRef<Path>) -> PathBuf {
    folder.as_ref().join("Google Chrome")
}

fn real_chrome() -> Result<PathBuf, Failure> {
    let found = installed_at().into_iter().find(|chrome| chrome.is_file());
    found.ok_or("this computer has no Google Chrome".into())
}

/// The version a Chrome prints for `--version`, which starts no browser.
fn version_of(chrome: &Path) -> Result<String, Failure> {
    let said = String::from_utf8(Command::new(chrome).arg("--version").output()?.stdout)?;
    let version = said.split_whitespace().find(|word| word.contains('.'));
    Ok(version.ok_or("Chrome printed no version")?.to_owned())
}

#[tokio::test]
async fn r9_9_the_status_names_the_chrome_the_app_found_at_its_start() -> Outcome {
    let chrome = real_chrome()?;
    let shown = if cfg!(target_os = "macos") {
        "Google Chrome.app"
    } else {
        "google-chrome"
    };
    let app = App::looking_at(chrome_clock(0).0, |_| installed_at())?;
    let status = within(MINUTE, app.status()).await?;
    let status = status.map_err(|code| format!("{code:?}"))?;
    let path = status["chrome"]["path"].as_str().ok_or("no path")?;
    assert!(path.ends_with(shown), "{path}");
    assert!(chrome.starts_with(path), "{path}");
    assert_eq!(
        status,
        json!({ "chrome": { "version": version_of(&chrome)?, "path": path, "found_at_start": true } })
    );
    app.host.close().await;
    Ok(())
}

#[tokio::test]
async fn r9_9_a_chrome_installed_while_the_app_runs_is_found_without_a_press() -> Outcome {
    let mut app = App::looking_at(chrome_clock(0).0, |folder| vec![chrome_in(folder)])?;
    let missing = Ok(json!({ "chrome": null }));
    assert_eq!(app.status().await, missing);
    assert_eq!(app.events.try_recv().err(), Some(TryRecvError::Empty));

    let chrome = real_chrome()?;
    let installed = app.install(&format!("#!/bin/sh\nexec '{}' \"$@\"\n", chrome.display()))?;
    let event = serde_json::to_value(within(MINUTE, app.events.recv()).await??)?;
    assert_eq!(event, json!({ "type": "browser.status_changed" }));
    let found =
        json!({ "version": version_of(&chrome)?, "path": installed, "found_at_start": false });
    assert_eq!(app.status().await, Ok(json!({ "chrome": found })));

    fs::remove_file(installed)?;
    assert_eq!(app.status().await, missing, "after Chrome went");
    app.host.close().await;
    Ok(())
}

/// The time of this test runs ahead whenever every task waits, so its minute takes no minute.
#[tokio::test(start_paused = true)]
async fn r9_9_a_chrome_that_does_not_start_is_reported_once_its_installer_had_a_minute() -> Outcome
{
    let mut app = App::looking_at(Clock::seam(0, 0).0, |folder| vec![chrome_in(folder)])?;
    for _ in 0..2 {
        assert_eq!(app.status().await, Ok(json!({ "chrome": null })));
    }
    let starts = app.folder.path().join("starts");
    app.install(&format!(
        "#!/bin/sh\necho start >> '{}'\nexit 3\n",
        starts.display()
    ))?;
    let event = serde_json::to_value(app.events.recv().await?)?;
    assert_eq!(event, json!({ "type": "browser.status_changed" }));
    let count = || fs::read_to_string(&starts).map(|starts| starts.lines().count());
    assert_eq!(
        count()?,
        12,
        "1 look every 5 s, though 2 calls found no Chrome"
    );
    assert_eq!(app.status().await, Err(ErrorCode::BrowserFailed));
    assert_eq!(count()?, 13);
    assert_eq!(app.events.try_recv().err(), Some(TryRecvError::Empty));
    Ok(())
}
