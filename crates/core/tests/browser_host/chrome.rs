use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::browser::{BrowserError, Host, Jar, Page, Tab, installed_at};
use findsyoujobs_core::clock::{Clock, Deadline};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use serde_json::json;
use tempfile::TempDir;

use crate::program::write_program;
use crate::rig::{Outcome, Rig, act, read, refused};
use crate::waits::{Failure, MINUTE, within};

const SET_COOKIE: &str = "document.cookie = 'who=asha; max-age=3600'";
const COOKIE: &str = "document.cookie";

/// Its clock stands still, so a slow computer ends no start.
fn host(chromes: Vec<PathBuf>, data: &TempDir) -> Host {
    Host::new(chromes, data.path(), Arc::new(Clock::seam(0, 0).0))
}

#[tokio::test]
async fn a_computer_without_chrome_is_told_where_the_app_looked() -> Outcome {
    let data = TempDir::new()?;
    let nowhere = data.path().join("Google Chrome");
    let missing = BrowserError::Missing {
        looked_at: vec![nowhere.clone()],
    };
    let refusal = refused(host(vec![nowhere], &data).open(Jar::Profile)).await?;
    assert_eq!(refusal.code(), "browser_missing");
    assert_eq!(refusal, missing);
    Ok(())
}

#[tokio::test]
async fn a_chrome_that_does_not_start_is_named_with_its_last_words() -> Outcome {
    let data = TempDir::new()?;
    let broken = data.path().join("broken");
    let not_a_program = data.path().join("not a program");
    write_program(&broken, "#!/bin/sh\necho 'no display' >&2\nexit 3\n")?;
    fs::write(&not_a_program, "")?;
    let refusal = refused(host(vec![broken], &data).open(Jar::Profile)).await?;
    assert_eq!(refusal.code(), "launch_failed");
    let said = refusal.to_string();
    assert!(said.contains("exit status: 3. no display"), "{said}");
    let refusal = refused(host(vec![not_a_program], &data).open(Jar::Profile)).await?;
    assert_eq!(refusal.code(), "browser_missing");
    Ok(())
}

#[tokio::test]
async fn a_close_waits_for_no_chrome_that_hangs_at_its_start() -> Outcome {
    let data = TempDir::new()?;
    let hangs = data.path().join("hangs");
    write_program(&hangs, "#!/bin/sh\nexec sleep 60\n")?;
    let (clock, hands) = Clock::seam(0, 0);
    let host = Host::new(vec![hangs], data.path(), Arc::new(clock));
    let seconds = async {
        loop {
            hands.run(Duration::from_secs(1));
            tokio::task::yield_now().await;
        }
    };
    tokio::select! {
        biased;
        started = host.open(Jar::Profile) => {
            let end = started.err().map(|error| error.to_string());
            Err(format!("the start ended before the close: {end:?}").into())
        }
        () = host.close() => Ok(()),
        () = seconds => Ok(()),
    }
}

/// A machine that never started this Chrome reads it from the disk first, for up to 43.7 s.
#[tokio::test]
async fn a_chrome_that_answers_59_seconds_after_its_start_opens_the_tab() -> Outcome {
    let data = TempDir::new()?;
    let (slow, gate) = (data.path().join("slow"), data.path().join("gate"));
    let made = Command::new("mkfifo").arg(&gate).status()?;
    assert!(made.success(), "mkfifo: {made}");
    let chrome = installed_at().into_iter().find(|chrome| chrome.is_file());
    let chrome = chrome.ok_or("this computer has no Google Chrome")?;
    let waits_at_the_gate = format!(
        "#!/bin/sh\nread -r _ <'{}'\nexec '{}' \"$@\"\n",
        gate.display(),
        chrome.display()
    );
    write_program(&slow, &waits_at_the_gate)?;
    let (clock, hands) = Clock::seam(0, 0);
    let host = Host::new(vec![slow], data.path(), Arc::new(clock));
    let mut waits = hands.waits();
    let answers_late = async {
        waits.changed().await?;
        hands.run(Duration::from_secs(59));
        let mut gate = File::options().read(true).write(true).open(&gate)?;
        gate.write_all(b"\n")?;
        Ok::<_, Failure>(gate)
    };
    let opened = async { tokio::join!(host.open(Jar::Profile), answers_late) };
    let (tab, gate) = within(MINUTE, opened).await?;
    let (tab, _gate) = (tab?, gate?);
    assert_eq!(read(&tab, "1 + 1").await?, json!(2));
    within(MINUTE, host.close()).await
}

#[tokio::test]
async fn a_chrome_that_never_answers_fails_after_a_minute_and_the_error_says_so() -> Outcome {
    let data = TempDir::new()?;
    let silent = data.path().join("silent");
    write_program(&silent, "#!/bin/sh\nexec tail -f /dev/null\n")?;
    let (clock, hands) = Clock::seam(0, 0);
    let host = Host::new(vec![silent], data.path(), Arc::new(clock));
    let mut waits = hands.waits();
    let a_minute_passes = async {
        waits.changed().await?;
        hands.run(Duration::from_mins(1));
        Ok::<_, Failure>(())
    };
    let (refusal, passed) = tokio::join!(refused(host.open(Jar::Profile)), a_minute_passes);
    passed?;
    let refusal = refusal?;
    assert_eq!(refusal, BrowserError::NoAnswer { waited_ms: 60_000 });
    let said = "deadline: Chrome gave no answer in the 60 s since its start";
    assert_eq!(refusal.to_string(), said);
    let shown = CoreError::from(refusal);
    assert_eq!(shown.code(), ErrorCode::BrowserTimedOut);
    Ok(())
}

fn signal(name: &str, chrome: &str) -> Outcome {
    let sent = Command::new("kill").args([name, chrome]).status()?;
    assert!(sent.success(), "kill {name}: {sent}");
    Ok(())
}

/// A Chrome that cannot close until it gets `SIGCONT`. It holds a sign-in that is new, and Chrome
/// writes that to its profile only every 30 s and as it closes.
async fn stopped_with_a_new_sign_in(rig: &Rig) -> Result<(Tab, String), Failure> {
    let tab = rig.at(Jar::Profile, "blur.html").await?;
    read(&tab, SET_COOKIE).await?;
    let chromes = rig.chromes("chrome")?;
    let [chrome] = chromes.as_slice() else {
        return Err(format!("the host runs {chromes:?}").into());
    };
    signal("-STOP", chrome)?;
    Ok((tab, chrome.clone()))
}

#[tokio::test]
async fn a_chrome_that_takes_2_seconds_to_close_keeps_a_new_sign_in() -> Outcome {
    let (clock, hands) = Clock::seam(0, 0);
    let rig = Rig::with_clock(clock).await?;
    let (_tab, chrome) = stopped_with_a_new_sign_in(&rig).await?;
    let mut waits = hands.waits();
    let goes_on = async {
        waits.changed().await?;
        hands.run(Duration::from_secs(2));
        signal("-CONT", &chrome)
    };
    let host = rig.host()?;
    let ((), went_on) = within(MINUTE, async { tokio::join!(host.close(), goes_on) }).await?;
    went_on?;
    let again = rig.at(Jar::Profile, "blur.html").await?;
    assert_eq!(read(&again, COOKIE).await?, json!("who=asha"));
    Ok(())
}

#[tokio::test]
async fn a_chrome_that_does_not_close_is_gone_after_3_seconds_and_starts_again() -> Outcome {
    let (clock, hands) = Clock::seam(0, 0);
    let rig = Rig::with_clock(clock).await?;
    let _tab = stopped_with_a_new_sign_in(&rig).await?;
    let mut waits = hands.waits();
    let passes = async {
        waits.changed().await?;
        hands.run(Duration::from_secs(3));
        Ok::<_, Failure>(())
    };
    let host = rig.host()?;
    let ((), passed) = within(MINUTE, async { tokio::join!(host.close(), passes) }).await?;
    passed?;
    assert_eq!(rig.chromes("chrome")?, Vec::<String>::new());
    let again = rig.at(Jar::Profile, "blur.html").await?;
    assert_eq!(read(&again, "1 + 1").await?, json!(2));
    Ok(())
}

#[tokio::test]
async fn a_profile_another_chrome_uses_is_named() -> Outcome {
    let rig = Rig::start().await?;
    let _tab = rig.at(Jar::Profile, "blur.html").await?;
    let second = host(installed_at(), &rig.data);
    let refusal = refused(second.open(Jar::Profile)).await?;
    assert_eq!(refusal, BrowserError::ProfileInUse);
    Ok(())
}

#[tokio::test]
async fn a_chrome_that_dies_fails_the_work_and_the_next_tab_starts_it_again() -> Outcome {
    let rig = Rig::start().await?;
    let tab = rig.at(Jar::Profile, "blur.html").await?;
    let before = rig.chromes("chrome")?;
    let [chrome] = before.as_slice() else {
        return Err(format!("the host runs {before:?}").into());
    };
    let killed = tab.run(Deadline::PAGE_ACTION, |page: Page| async move {
        let killed = Command::new("kill").args(["-9", chrome]).status();
        assert!(killed.is_ok_and(|status| status.success()));
        page.wait_for("#never").await
    });
    let sends_nothing = || tab.run(Deadline::PAGE_ACTION, |_| async { Ok(()) });
    let (killed, queued) = tokio::join!(refused(killed), refused(sends_nothing()));
    assert_eq!(killed?.code(), "browser_crashed");
    assert_eq!(queued?.code(), "browser_crashed");
    assert_eq!(refused(sends_nothing()).await?.code(), "browser_crashed");
    let again = rig.at(Jar::Profile, "blur.html").await?;
    assert_eq!(read(&again, "1 + 1").await?, json!(2));
    let after = rig.chromes("chrome")?;
    assert_eq!(after.len(), 1);
    assert_ne!(after, before);
    Ok(())
}

#[tokio::test]
async fn tabs_opened_together_share_1_chrome() -> Outcome {
    let rig = Rig::start().await?;
    let open = || rig.at(Jar::Profile, "blur.html");
    let (first, second, third) = tokio::try_join!(open(), open(), open())?;
    assert_eq!(rig.chromes("chrome")?.len(), 1);
    for tab in [first, second, third] {
        within(MINUTE, tab.close()).await??;
    }
    Ok(())
}

#[tokio::test]
async fn the_profile_keeps_a_sign_in_through_a_restart_and_a_clean_jar_never_sees_it() -> Outcome {
    let rig = Rig::start().await?;
    let profile = rig.at(Jar::Profile, "blur.html").await?;
    read(&profile, SET_COOKIE).await?;
    let clean = rig.at(Jar::Clean, "blur.html").await?;
    assert_eq!(read(&clean, COOKIE).await?, json!(""));
    read(&clean, "document.cookie = 'who=nobody; max-age=3600'").await?;
    let other = rig.at(Jar::Clean, "blur.html").await?;
    assert_eq!(read(&other, COOKIE).await?, json!(""));
    within(MINUTE, rig.host()?.close()).await?;
    assert_eq!(rig.chromes("chrome")?, Vec::<String>::new());
    let again = rig.at(Jar::Profile, "blur.html").await?;
    assert_eq!(read(&again, COOKIE).await?, json!("who=asha"));
    Ok(())
}

#[tokio::test]
async fn chrome_closes_after_5_minutes_with_no_tab_and_not_before() -> Outcome {
    let (clock, hands) = Clock::seam(0, 0);
    let mut rig = Rig::with_clock(clock).await?;
    let tab = rig.at(Jar::Profile, "blur.html").await?;
    for _ in 0..10 {
        hands.run(Duration::from_mins(5));
        tokio::task::yield_now().await;
    }
    assert_eq!(
        act(&tab, |page| async move { page.read("1").await }).await?,
        json!(1)
    );
    within(MINUTE, tab.close()).await??;
    let closed = async {
        while !rig.chromes("chrome")?.is_empty() {
            hands.run(Duration::from_mins(1));
            tokio::task::yield_now().await;
        }
        Ok::<_, Failure>(())
    };
    within(MINUTE, closed).await??;
    rig.every_chrome_is_gone().await
}
