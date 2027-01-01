use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::browser::{
    BrowserError, Host, Identity, Jar, Page, Screen, Tab, installed_at,
};
use findsyoujobs_core::clock::{Clock, Deadline};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use serde_json::json;
use tempfile::TempDir;
use tokio::io::AsyncReadExt;
use tokio::net::unix::pipe::{self, Receiver};

use crate::chrome_clock::chrome_clock;
use crate::chrome_log::Log;
use crate::program::write_program;
use crate::rig::{Outcome, Rig, act, chrome_itself, read, refused};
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

/// It says that it started, and then waits until its test opens the gate.
const AT_THE_GATE: &str = r#"echo >"$starts"
read -r _ <"$gate""#;
/// The first start answers 1 command, and says that it started once it got the next one. It holds 1 GB by then, so
/// its end takes about 30 ms, and a second start that does not wait for that end finds it still there.
const ANSWERS_ONCE: &str = r#"if mkdir "$data/first" 2>/dev/null; then
  IFS= read -r -d '' _ <&3
  printf '{"id":1,"result":{}}\0' >&4
  IFS= read -r -d '' _ <&3
  exec perl -e '$held = "a" x 2**30; open(STARTS, ">", $ARGV[0]); print STARTS "1"; close(STARTS); sleep 600' "$starts"
fi"#;

/// A program that is Chrome once it has done what its test says. It notes each start at which an earlier
/// one still ran.
struct Gated {
    starts: Receiver,
    held_open: [File; 2],
    gate: PathBuf,
    log: Log,
    data: TempDir,
}

impl Gated {
    fn start(clock: Clock, first: &str) -> Result<(Self, Host), Failure> {
        let data = TempDir::new()?;
        let [program, starts, gate] =
            ["gated", "starts", "gate"].map(|name| data.path().join(name));
        let made = Command::new("mkfifo").args([&starts, &gate]).status()?;
        assert!(made.success(), "mkfifo: {made}");
        let chrome = chrome_itself().into_iter().find(|chrome| chrome.is_file());
        let chrome = chrome.ok_or("this computer has no Google Chrome")?;
        let script = format!(
            r#"#!/bin/bash
data='{}' starts='{}' gate='{}'
if [ -e "$data/last" ] && kill -0 "$(cat "$data/last")" 2>/dev/null; then echo 1 >"$data/together"; fi
echo $$ >"$data/last"
{first}
exec '{}' "$@"
"#,
            data.path().display(),
            starts.display(),
            gate.display(),
            chrome.display()
        );
        write_program(&program, &script)?;
        let (log, writes) = Log::new(&data.path().join("chrome.log"))?;
        let host = Host::new(vec![program], data.path(), Arc::new(clock));
        let hears = File::options().read(true).write(true).open(&starts)?;
        let gated = Self {
            starts: pipe::OpenOptions::new().open_receiver(starts)?,
            held_open: [writes, hears],
            gate,
            log,
            data,
        };
        Ok((gated, host))
    }

    async fn has_started(&mut self) -> Outcome {
        let mut line = [0];
        within(MINUTE, self.starts.read_exact(&mut line)).await??;
        Ok(())
    }

    fn has_started_again(&self) -> Result<bool, Failure> {
        match self.starts.try_read(&mut [0]) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == ErrorKind::WouldBlock => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    /// The gate is open for as long as the test holds it.
    fn open(&self) -> Result<File, Failure> {
        let mut gate = File::options().read(true).write(true).open(&self.gate)?;
        gate.write_all(b"\n")?;
        Ok(gate)
    }

    fn every_start_is_gone(self) -> Outcome {
        let together = self.data.path().join("together");
        assert!(!together.exists(), "2 Chromes ran on 1 profile");
        drop(self.held_open);
        self.log.wait_until_every_process_is_gone()?;
        Ok(self.data.close()?)
    }
}

/// 12,352 of the 12,417 Chromes that answered in 1 night on 1 Mac took under 15 s.
#[tokio::test]
async fn a_chrome_that_answers_14_seconds_after_its_start_is_the_only_one_and_opens_the_tab()
-> Outcome {
    let (clock, hands) = Clock::seam(0, 0);
    let (mut gated, host) = Gated::start(clock, AT_THE_GATE)?;
    let answers_late = async {
        gated.has_started().await?;
        hands.run(Duration::from_secs(14));
        gated.open()
    };
    let opened = async { tokio::join!(host.open(Jar::Profile), answers_late) };
    let (tab, gate) = within(MINUTE, opened).await?;
    let (tab, _gate) = (tab?, gate?);
    assert_eq!(read(&tab, "1 + 1").await?, json!(2));
    assert!(!gated.has_started_again()?);
    within(MINUTE, host.close()).await?;
    gated.every_start_is_gone()
}

/// The second start has a whole minute, because a Chrome took up to 44.3 s on a Mac with a busy disk.
#[tokio::test]
async fn a_chrome_that_stands_still_is_ended_after_15_seconds_and_a_second_one_opens_the_tab()
-> Outcome {
    let (clock, hands) = Clock::seam(0, 0);
    let (mut gated, host) = Gated::start(clock, AT_THE_GATE)?;
    let the_second_answers_late = async {
        gated.has_started().await?;
        hands.run(Duration::from_secs(15));
        gated.has_started().await?;
        hands.run(Duration::from_secs(59));
        gated.open()
    };
    let opened = async { tokio::join!(host.open(Jar::Profile), the_second_answers_late) };
    let (tab, gate) = within(MINUTE, opened).await?;
    let (tab, _gate) = (tab?, gate?);
    assert_eq!(read(&tab, "1 + 1").await?, json!(2));
    within(MINUTE, host.close()).await?;
    gated.every_start_is_gone()
}

#[tokio::test]
async fn a_chrome_that_answers_once_and_then_stands_still_is_ended_after_15_seconds_too() -> Outcome
{
    let (clock, hands) = Clock::seam(0, 0);
    let (mut gated, host) = Gated::start(clock, ANSWERS_ONCE)?;
    let stands_still = async {
        gated.has_started().await?;
        hands.run(Duration::from_secs(15));
        Ok::<_, Failure>(())
    };
    let opened = async { tokio::join!(host.open(Jar::Profile), stands_still) };
    let (tab, stood_still) = within(MINUTE, opened).await?;
    stood_still?;
    assert_eq!(read(&tab?, "1 + 1").await?, json!(2));
    within(MINUTE, host.close()).await?;
    gated.every_start_is_gone()
}

/// The `chrome` identity takes 2 Chromes, 1 after the other. Each one has its own 75 s.
#[tokio::test]
async fn a_slow_computer_gets_a_chrome_in_the_candidates_own_identity() -> Outcome {
    let (clock, hands) = Clock::seam(0, 0);
    let (mut gated, host) = Gated::start(clock, AT_THE_GATE)?;
    host.is_on(Screen {
        width: 2560,
        height: 1600,
        scale: 2.0,
    });
    let each_answers_late = async {
        let mut gates = Vec::new();
        for _identity in [Identity::Headless, Identity::Chrome] {
            gated.has_started().await?;
            hands.run(Duration::from_secs(15));
            gated.has_started().await?;
            hands.run(Duration::from_secs(44));
            gates.push(gated.open()?);
        }
        Ok::<_, Failure>(gates)
    };
    let changed = async { tokio::join!(host.set_identity(Identity::Chrome), each_answers_late) };
    let (changed, gates) = within(MINUTE, changed).await?;
    let _gates = (changed?, gates?);
    let tab = within(MINUTE, host.open(Jar::Profile)).await??;
    let is_headless = "navigator.userAgent.includes('Headless')";
    assert_eq!(read(&tab, is_headless).await?, json!(false));
    drop(tab);
    within(MINUTE, host.close()).await?;
    gated.every_start_is_gone()
}

#[tokio::test]
async fn a_chrome_that_stands_still_2_times_fails_after_75_seconds() -> Outcome {
    let (clock, hands) = Clock::seam(0, 0);
    let (mut gated, host) = Gated::start(clock, AT_THE_GATE)?;
    let both_stand_still = async {
        gated.has_started().await?;
        hands.run(Duration::from_secs(15));
        gated.has_started().await?;
        hands.run(Duration::from_mins(1));
        Ok::<_, Failure>(())
    };
    let (refusal, passed) = tokio::join!(refused(host.open(Jar::Profile)), both_stand_still);
    passed?;
    let refusal = refusal?;
    assert_eq!(refusal, BrowserError::NoAnswer { waited_ms: 75_000 });
    let said = "deadline: Chrome gave no answer in the 75 s since its first start";
    assert_eq!(refusal.to_string(), said);
    let shown = CoreError::from(refusal);
    assert_eq!(shown.code(), ErrorCode::BrowserTimedOut);
    gated.every_start_is_gone()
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
    let (clock, hands) = chrome_clock(0);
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
    let (clock, hands) = chrome_clock(0);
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
    let of_chrome = Arc::new(chrome_clock(0).0);
    let second = Host::new(installed_at(), rig.data.path(), of_chrome);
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
    let (clock, hands) = chrome_clock(0);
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
