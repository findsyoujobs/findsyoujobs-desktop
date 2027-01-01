//! A Chrome that started and answered, and then opens no tab.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::browser::{BrowserError, Host, Jar};
use findsyoujobs_core::clock::{Clock, Seam};
use tempfile::TempDir;
use tokio::select;

use crate::chrome_clock::chrome_clock;
use crate::hangs::{still_works, stop};
use crate::program::write_program;
use crate::rig::{Outcome, Rig, refused};
use crate::waits::{Failure, MINUTE, within};

/// How long the app gives a tab to open.
const TAB_OPENS: Duration = Duration::from_secs(10);
/// How long the app gives a Chrome to close, before it kills it.
const CLOSES: Duration = Duration::from_secs(3);
/// It answers all that the app asks of a Chrome, but it never opens a tab. It writes down what the app asked.
const OPENS_NO_TAB: &str = r#"#!/bin/bash
while IFS= read -r -d '' message <&3; do
  printf '%s\n' "$message" >>"$0.asked"
  case $message in *'"Target.createTarget"'*) continue ;; esac
  id=${message#*\"id\":}; id=${id%%[,\}]*}
  printf '{"id":%s,"result":{"product":"HeadlessChrome/160.0.0.0","userAgent":"HeadlessChrome"}}\0' "$id" >&4
  case $message in *'"Browser.close"'*) exit 0 ;; esac
done
"#;

/// The app with a program in the place of Chrome that opens no tab.
struct NoTab {
    host: Host,
    hands: Seam,
    program: PathBuf,
    _data: TempDir,
}

impl NoTab {
    fn new() -> Result<Self, Failure> {
        let data = TempDir::new()?;
        let program = data.path().join("opens-no-tab");
        write_program(&program, OPENS_NO_TAB)?;
        let (clock, hands) = Clock::seam(0, 0);
        Ok(Self {
            host: Host::new(vec![program.clone()], data.path(), Arc::new(clock)),
            hands,
            program,
            _data: data,
        })
    }

    fn times_asked(&self, method: &str) -> Result<usize, Failure> {
        let asked = fs::read_to_string(self.program.with_extension("asked"))?;
        let named = format!("\"{method}\"");
        Ok(asked.lines().filter(|line| line.contains(&named)).count())
    }
}

/// Ends once `count` tabs wait to open.
async fn tabs_wait(hands: &Seam, count: usize) -> Outcome {
    let mut waits = hands.waits();
    let are_there =
        |waits: &Vec<Duration>| waits.iter().filter(|wait| **wait == TAB_OPENS).count() == count;
    within(MINUTE, waits.wait_for(are_there)).await??;
    Ok(())
}

/// Passes the time that a Chrome has to close once the app asks it to.
async fn passes_the_close(hands: &Seam) -> Outcome {
    let mut waits = hands.waits();
    within(MINUTE, waits.wait_for(|waits| waits.contains(&CLOSES))).await??;
    hands.run(CLOSES);
    Ok(())
}

#[tokio::test]
async fn a_tab_opens_in_a_new_chrome_when_the_first_one_opens_none() -> Outcome {
    for jar in [Jar::Profile, Jar::Clean] {
        let (clock, hands) = chrome_clock(0);
        let rig = Rig::with_clock(clock).await?;
        rig.at(jar, "blur.html").await?.close().await?;
        let first = rig.chromes("chrome")?;
        stop(&first)?;
        let passes = async {
            tabs_wait(&hands, 1).await?;
            hands.run(TAB_OPENS);
            passes_the_close(&hands).await
        };
        let (tab, passed) = tokio::join!(rig.at(jar, "blur.html"), passes);
        passed?;
        still_works(&tab?).await?;
        let second = rig.chromes("chrome")?;
        assert_eq!(second.len(), 1, "{jar:?}: {second:?}");
        assert_ne!(second, first, "{jar:?}");
    }
    Ok(())
}

/// The second one asks for its tab at the same moment as the first one, and then 4 s later.
#[tokio::test]
async fn two_that_wait_for_a_tab_at_once_get_1_new_chrome() -> Outcome {
    for later in [Duration::ZERO, Duration::from_secs(4)] {
        let (clock, hands) = chrome_clock(0);
        let rig = Rig::with_clock(clock).await?;
        rig.at(Jar::Profile, "blur.html").await?.close().await?;
        let stuck = rig.chromes("chrome")?;
        stop(&stuck)?;
        let second = async {
            tabs_wait(&hands, 1).await?;
            hands.run(later);
            rig.at(Jar::Clean, "blur.html").await
        };
        let passes = async {
            tabs_wait(&hands, 2).await?;
            hands.run(TAB_OPENS - later);
            passes_the_close(&hands).await
        };
        let (first, second, passed) =
            tokio::join!(rig.at(Jar::Profile, "blur.html"), second, passes);
        passed?;
        still_works(&first?).await?;
        still_works(&second?).await?;
        let now = rig.chromes("chrome")?;
        assert_eq!(now.len(), 1, "{later:?}: {now:?}");
        assert_ne!(now, stuck, "{later:?}");
    }
    Ok(())
}

#[tokio::test]
async fn a_second_chrome_that_opens_no_tab_ends_the_try_and_the_next_try_gets_a_new_one() -> Outcome
{
    let app = NoTab::new()?;
    for chromes in [2, 3] {
        let passes = async {
            loop {
                tabs_wait(&app.hands, 1).await?;
                app.hands.run(TAB_OPENS);
                tabs_wait(&app.hands, 0).await?;
            }
        };
        let refusal = select! {
            refusal = refused(app.host.open(Jar::Profile)) => refusal?,
            ended = passes => return ended,
        };
        assert_eq!(refusal, BrowserError::Deadline);
        assert_eq!(app.times_asked("Browser.getVersion")?, chromes);
    }
    app.host.close().await;
    assert_eq!(app.times_asked("Target.createTarget")?, 4);
    Ok(())
}

#[tokio::test]
async fn a_quit_while_no_tab_opens_starts_no_other_chrome() -> Outcome {
    let app = NoTab::new()?;
    let quits = async {
        tabs_wait(&app.hands, 1).await?;
        app.host.close().await;
        Ok::<_, Failure>(())
    };
    let (refusal, quit) = tokio::join!(refused(app.host.open(Jar::Profile)), quits);
    quit?;
    assert_eq!(refusal?.code(), "browser_crashed");
    assert_eq!(app.times_asked("Browser.getVersion")?, 1);
    Ok(())
}
