//! What the app says of Google Chrome, and how it notices a Chrome that the user installs while it runs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::browser::{BrowserError, Host, Jar, installed_at};
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::TryRecvError;

use crate::chrome_clock::chrome_clock;
use crate::common::context;
use crate::processes::chrome_is_gone;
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
    fn looking_at(chromes: impl Fn(&Path) -> Vec<PathBuf>) -> Result<Self, Failure> {
        Self::with_clock(Clock::seam(0, 0).0, chromes)
    }

    fn with_clock(clock: Clock, chromes: impl Fn(&Path) -> Vec<PathBuf>) -> Result<Self, Failure> {
        let (mut ctx, folder) = context()?;
        let (chromes, clock) = (chromes(folder.path()), Arc::new(clock));
        ctx.browser = Arc::new(Host::new(chromes, folder.path(), clock));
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
    let app = App::with_clock(chrome_clock(0).0, |_| installed_at())?;
    let status = within(MINUTE, app.status()).await?;
    let status = status.map_err(|code| format!("{code:?}"))?;
    let path = status["chrome"]["path"].as_str().ok_or("no path")?;
    assert!(path.ends_with(shown), "{path}");
    assert!(chrome.starts_with(path), "{path}");
    assert_eq!(
        status,
        json!({ "chrome": { "version": version_of(&chrome)?, "path": path, "found_at_start": true, "needs": null } })
    );
    app.host.close().await;
    Ok(())
}

#[tokio::test]
async fn r9_9_a_chrome_installed_while_the_app_runs_is_found_without_a_press() -> Outcome {
    let mut app = App::with_clock(chrome_clock(0).0, |folder| vec![chrome_in(folder)])?;
    let missing = Ok(json!({ "chrome": null }));
    assert_eq!(app.status().await, missing);
    assert_eq!(app.events.try_recv().err(), Some(TryRecvError::Empty));

    let chrome = real_chrome()?;
    let installed = app.install(&format!("#!/bin/sh\nexec '{}' \"$@\"\n", chrome.display()))?;
    let event = serde_json::to_value(within(MINUTE, app.events.recv()).await??)?;
    assert_eq!(event, json!({ "type": "browser.status_changed" }));
    let found = json!({ "version": version_of(&chrome)?, "path": installed, "found_at_start": false, "needs": null });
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
    let mut app = App::looking_at(|folder| vec![chrome_in(folder)])?;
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

/// A program that answers the app as a Chrome of `version` does, writes what it was asked, and ends when the
/// app asks it to close.
fn answers_as(version: &str, asked: &Path) -> String {
    let asked = asked.display();
    format!(
        r#"#!/bin/bash
while IFS= read -r -d '' message <&3; do
  id=${{message#*\"id\":}}; id=${{id%%[,\}}]*}}
  printf '%s\n' "$message" >>'{asked}'
  printf '{{"id":%s,"result":{{"product":"HeadlessChrome/{version}","userAgent":"HeadlessChrome"}}}}\0' "$id" >&4
  case $message in *Browser.close*) exit 0 ;; esac
done
"#
    )
}

#[tokio::test]
async fn r9_9_a_chrome_that_is_too_old_opens_no_page_and_the_status_names_the_version_it_needs()
-> Outcome {
    let app = App::looking_at(|folder| vec![chrome_in(folder)])?;
    let asked = app.folder.path().join("asked");
    let installed = app.install(&answers_as("159.0.8154.106", &asked))?;
    let refusal = within(MINUTE, app.host.open(Jar::Profile)).await?.err();
    let version = "159.0.8154.106".to_owned();
    assert_eq!(refusal, Some(BrowserError::TooOld { version }));
    let started = within(MINUTE, app.host.start(false))
        .await?
        .map_err(CoreError::from);
    let code = started.err().map(|error| error.code());
    assert_eq!(code, Some(ErrorCode::BrowserTooOld));
    let old = json!({
        "version": "159.0.8154.106",
        "path": installed,
        "found_at_start": false,
        "needs": "159.0.8154.107",
    });
    assert_eq!(app.status().await, Ok(json!({ "chrome": old })));
    let asked = fs::read_to_string(asked)?;
    let methods = asked.lines().filter_map(|line| {
        let message: Value = serde_json::from_str(line).ok()?;
        message["method"].as_str().map(str::to_owned)
    });
    let once = [
        "Target.setDiscoverTargets",
        "Browser.setDownloadBehavior",
        "Browser.getVersion",
        "Browser.close",
    ];
    assert_eq!(methods.collect::<Vec<_>>(), [once, once, once].concat());
    Ok(())
}

/// It gives its version, and stands still once the app asks it to close.
#[tokio::test]
async fn r9_9_a_chrome_that_is_too_old_and_does_not_close_is_gone_after_3_seconds() -> Outcome {
    let (clock, hands) = Clock::seam(0, 0);
    let app = App::with_clock(clock, |folder| vec![chrome_in(folder)])?;
    let asked = app.folder.path().join("asked");
    let version = "159.0.8154.106".to_owned();
    app.install(&answers_as(&version, &asked).replace("exit 0", "kill -STOP $$"))?;
    let limit = Duration::from_secs(3);
    let mut waits = hands.waits();
    let passes = async {
        waits.wait_for(|waits| waits.contains(&limit)).await?;
        hands.run(limit);
        Ok::<_, Failure>(())
    };
    let refused = async { tokio::join!(app.host.open(Jar::Profile), passes) };
    let (refused, passed) = within(MINUTE, refused).await?;
    passed?;
    assert_eq!(refused.err(), Some(BrowserError::TooOld { version }));
    chrome_is_gone(app.folder.path()).await
}

#[tokio::test]
async fn r9_9_the_oldest_chrome_the_app_works_with_and_a_newer_one_need_no_update() -> Outcome {
    for version in ["159.0.8154.107", "160.0.8101.0"] {
        let app = App::looking_at(|folder| vec![chrome_in(folder)])?;
        let asked = app.folder.path().join("asked");
        app.install(&answers_as(version, &asked))?;
        let status = within(MINUTE, app.status()).await?;
        let status = status.map_err(|code| format!("{version}: {code:?}"))?;
        let chrome = &status["chrome"];
        assert_eq!(
            (&chrome["version"], &chrome["needs"]),
            (&json!(version), &Value::Null)
        );
        app.host.close().await;
    }
    Ok(())
}

#[tokio::test]
async fn r9_9_a_chrome_whose_version_the_app_cannot_read_is_a_failure_that_names_it() -> Outcome {
    let app = App::looking_at(|folder| vec![chrome_in(folder)])?;
    let asked = app.folder.path().join("asked");
    app.install(&answers_as("Canary", &asked))?;
    let refusal = within(MINUTE, app.host.open(Jar::Profile)).await?.err();
    let refusal = refusal.ok_or("the app took that Chrome")?;
    assert_eq!(refusal.code(), "launch_failed");
    assert!(refusal.to_string().contains("\"Canary\""), "{refusal}");
    assert_eq!(app.status().await, Err(ErrorCode::BrowserFailed));
    Ok(())
}
