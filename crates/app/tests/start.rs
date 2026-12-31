//! The app's own binary, launched as the user's OS launches it. The test skips macOS, where its
//! window would open on the screen of whoever runs the tests.
#![cfg(not(target_os = "macos"))]

#[expect(
    dead_code,
    reason = "the binary opens its own window, so this file needs only the X server"
)]
mod real_window;

use std::error::Error;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;

use real_window::{HANG, Helper, Screen};
use tempfile::TempDir;

enum Did {
    ComeForward,
    End,
}

#[expect(
    clippy::disallowed_methods,
    reason = "the wait is on what an app does, and an app that does nothing fails the test after `HANG` instead of hanging it"
)]
fn next(events: &mpsc::Receiver<(usize, Did)>) -> Result<(usize, Did), mpsc::RecvTimeoutError> {
    events.recv_timeout(HANG)
}

fn launch(
    index: usize,
    home: &Path,
    screen: &Screen,
    tell: mpsc::Sender<(usize, Did)>,
) -> Result<Helper, Box<dyn Error>> {
    let mut app = Command::new(env!("CARGO_BIN_EXE_findsyoujobs"))
        .env("HOME", home)
        .env_remove("XDG_DATA_HOME")
        .envs(screen.env())
        .stderr(Stdio::piped())
        .spawn()?;
    let said = app.stderr.take().ok_or("the app has no stderr")?;
    thread::spawn(move || {
        for line in BufReader::new(said).lines().map_while(Result::ok) {
            eprintln!("launch {index}: {line}");
            if line == "a second launch brought this window forward" {
                tell.send((index, Did::ComeForward))?;
            }
        }
        tell.send((index, Did::End))
    });
    Ok(Helper(app))
}

#[test]
fn r1_8_of_2_launches_of_the_app_1_ends_and_the_other_comes_forward() -> Result<(), Box<dyn Error>>
{
    let home = TempDir::new()?;
    let screen = Screen::start()?;
    let (tell, told) = mpsc::channel();
    let mut launches = [
        launch(0, home.path(), &screen, tell.clone())?,
        launch(1, home.path(), &screen, tell)?,
    ];
    let (mut forward, mut ended) = (None, None);
    while forward.is_none() || ended.is_none() {
        let event = next(&told).map_err(|error| {
            format!(
                "came forward: {forward:?}, ended: {ended:?}, and nothing else in {HANG:?}: {error}"
            )
        })?;
        match event {
            (index, Did::ComeForward) => forward = Some(index),
            (index, Did::End) => ended = Some(index),
        }
    }
    let ended = ended.ok_or("no launch ended")?;
    assert_eq!(forward, Some(1 - ended));
    assert!(launches[ended].0.wait()?.success());
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn with_no_display_the_app_fails_loud_at_its_window() -> Result<(), Box<dyn Error>> {
    let home = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-display-home");
    let output = Command::new(env!("CARGO_BIN_EXE_findsyoujobs"))
        .env_clear()
        .env("HOME", &home)
        .output()?;
    let stderr = String::from_utf8(output.stderr)?;
    assert!(!output.status.success(), "the app exited 0 with no display");
    assert!(
        stderr.contains("Failed to initialize gtk backend"),
        "the app failed before its window: {stderr}"
    );
    Ok(())
}
