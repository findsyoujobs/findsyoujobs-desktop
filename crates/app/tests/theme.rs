//! The app's real window in the kept theme. It runs in a child process on the real event loop,
//! because the loop takes the main thread. The child's window stays hidden.

mod listed;
mod real_window;

use std::error::Error;
use std::process::{self, Command};
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Instant;
use std::{env, thread};

use findsyoujobs::with_core;
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_store::Store;
use listed::has_listed;
use real_window::{HANG, Screen, keep_out_of_the_dock, unseen_context};
use serde_json::json;
use tauri::async_runtime::block_on;
use tauri::{AppHandle, Builder, Manager, RunEvent, Theme};
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

/// The theme that the child finds kept.
const KEPT: &str = "FINDSYOUJOBS_THEME_TEST_KEPT";
const TEST: &str = "sri_176_the_real_window_opens_in_the_kept_theme_and_takes_each_new_one";

#[expect(
    clippy::disallowed_methods,
    reason = "the wait is on the event, and a window that never changes fails the test after `HANG` instead of hanging it"
)]
fn arrived(themes: &mpsc::Receiver<Theme>, until: Instant) -> Result<Theme, RecvTimeoutError> {
    themes.recv_timeout(until.saturating_duration_since(Instant::now()))
}

fn main() -> Outcome {
    if let Ok(kept) = env::var(KEPT) {
        return app(&kept);
    }
    if has_listed(TEST) {
        return Ok(());
    }
    let of_the_system = child("system");
    let tested = of_the_system.and_then(|theme| {
        let other = opposite(&theme);
        let opened = child(other)?;
        if opened != other {
            return Err(format!("{other} is kept, and the window opened in {opened}").into());
        }
        Ok(())
    });
    let word = if tested.is_ok() { "ok" } else { "FAILED" };
    println!("test {TEST} ... {word}");
    tested
}

fn opposite(theme: &str) -> &'static str {
    if theme == "dark" { "light" } else { "dark" }
}

/// Runs the app on a store that keeps `kept`, and returns the theme its window opened in.
fn child(kept: &str) -> Result<String, Box<dyn Error>> {
    let screen = Screen::start()?;
    let run = Command::new(env::current_exe()?)
        .env(KEPT, kept)
        .envs(screen.env())
        .output()?;
    if !run.status.success() {
        let log = String::from_utf8_lossy(&run.stderr);
        return Err(format!("the app with {kept} ended {}: {log}", run.status).into());
    }
    Ok(String::from_utf8(run.stdout)?.trim().to_owned())
}

fn app(kept: &str) -> Outcome {
    let folder = TempDir::new()?;
    let ctx = Ctx::new(
        folder.path().into(),
        Arc::new(Store::open(folder.path())?),
        Arc::new(Clock::start(0)),
    )?;
    let dispatcher = Dispatcher::start(ACTIONS, || ctx)?;
    block_on(dispatcher.dispatch("settings.update", json!({ "theme": kept })))?;
    let mut app = with_core(Builder::default(), dispatcher).build(unseen_context())?;
    keep_out_of_the_dock(&mut app);

    let (see, seen) = mpsc::channel();
    let (handle, kept) = (app.handle().clone(), kept.to_owned());
    thread::spawn(move || {
        if let Err(error) = change_and_change_back(&handle, &kept, &seen) {
            eprintln!("{error}");
            process::exit(1);
        }
        handle.exit(0);
    });
    app.run(move |app, event| {
        if let RunEvent::MainEventsCleared = event
            && let Some(Ok(theme)) = app.get_webview_window("main").map(|main| main.theme())
            && let Err(error) = see.send(theme)
        {
            eprintln!("the test is over, and the window still draws: {error}");
        }
    });
    Ok(())
}

fn change_and_change_back(app: &AppHandle, kept: &str, themes: &mpsc::Receiver<Theme>) -> Outcome {
    let until = Instant::now() + HANG;
    let first = arrived(themes, until)?.to_string();
    println!("{first}");
    let other = opposite(&first);
    let dispatcher = app.state::<Dispatcher>();
    for (keep, drawn) in [(other, other), (kept, first.as_str())] {
        block_on(dispatcher.dispatch("settings.update", json!({ "theme": keep })))?;
        loop {
            match arrived(themes, until) {
                Ok(theme) if theme.to_string() == drawn => break,
                Ok(_) => (),
                Err(error) => return Err(format!("{keep} is kept, no {drawn}: {error}").into()),
            }
        }
    }
    Ok(())
}
