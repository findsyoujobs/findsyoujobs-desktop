use std::pin::pin;
use std::process::Command;
use std::time::{Duration, Instant};

use findsyoujobs_core::browser::{BrowserError, Jar, Page, Tab};
use findsyoujobs_core::clock::{Clock, Deadline};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use serde_json::json;
use tokio::select;

use crate::chrome_clock::chrome_clock;
use crate::closing::close_without_a_wait;
use crate::rig::{Outcome, Rig, click, read, refused};
use crate::waits::{Failure, MINUTE, within};

const AFTER_THE_HANG_BEGAN: &str = "new Promise((done) => setTimeout(done, 10))";
const HALF_A_SECOND: Deadline = Deadline::lasting(Duration::from_millis(500));

pub async fn still_works(tab: &Tab) -> Outcome {
    assert_eq!(read(tab, "1 + 1").await?, json!(2));
    Ok(())
}

/// Stops the 1 process of `running`. Nothing but SIGKILL ends a process that is stopped.
pub fn stop(running: &[String]) -> Outcome {
    signal("-STOP", running)
}

fn signal(name: &str, running: &[String]) -> Outcome {
    let [process] = running else {
        return Err(format!("1 process is expected, not {running:?}").into());
    };
    let sent = Command::new("kill").args([name, process]).status()?;
    assert!(sent.success(), "{name}: {sent}");
    Ok(())
}

#[tokio::test]
async fn work_on_a_page_that_hangs_fails_at_the_deadline_and_no_neighbour_waits() -> Outcome {
    let rig = Rig::with_clock(Clock::start(0)).await?;
    let neighbour = rig.at(Jar::Profile, "blur.html").await?;
    for (hang, page_stays) in [("loop", true), ("request", false)] {
        let tab = rig.at(Jar::Profile, "hang.html").await?;
        let press = format!("document.getElementById('{hang}').click()");
        let started = Instant::now();
        let stuck = tab.run(HALF_A_SECOND, |page| async move {
            page.read(&press).await?;
            page.read(AFTER_THE_HANG_BEGAN).await
        });
        let queued = tab.run(
            Deadline::PAGE_ACTION,
            |page| async move { page.read("1").await },
        );
        let (stuck, queued) = tokio::join!(refused(stuck), refused(queued));
        assert_eq!(stuck?, BrowserError::Deadline, "{hang}");
        assert_eq!(queued?, BrowserError::Deadline, "{hang}");
        assert!(started.elapsed() < Duration::from_secs(2), "{hang}");
        still_works(&neighbour).await?;
        if page_stays {
            still_works(&tab).await?;
            click(&tab, "#fine").await?;
        } else {
            let later = tab.run(
                Deadline::PAGE_ACTION,
                |page| async move { page.read("1").await },
            );
            assert_eq!(refused(later).await?, BrowserError::PageClosed);
        }
    }
    still_works(&neighbour).await?;
    assert_eq!(rig.chromes("chrome")?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_load_that_never_ends_stops_at_its_deadline() -> Outcome {
    let (clock, hands) = chrome_clock(0);
    let rig = Rig::with_clock(clock).await?;
    let tab = rig.at(Jar::Profile, "blur.html").await?;
    for path in ["never", "stuck.html"] {
        let url = rig.site.url(path);
        let load = |page: Page| async move { page.navigate(&url).await };
        let mut held = rig.site.held.subscribe();
        let loads = async {
            within(MINUTE, held.changed()).await??;
            hands.run(Duration::from_millis(500));
            Ok::<_, Failure>(())
        };
        let (refusal, loaded) = tokio::join!(refused(tab.run(HALF_A_SECOND, load)), loads);
        loaded?;
        assert_eq!(refusal?, BrowserError::Deadline, "{path}");
        still_works(&tab).await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_tab_that_does_not_open_beside_another_ends_with_browser_timed_out_after_10_s() -> Outcome
{
    const LIMIT: Duration = Duration::from_secs(10);
    const MOMENT: Duration = Duration::from_millis(1);
    let (clock, hands) = chrome_clock(0);
    let mut waits = hands.waits();
    let rig = Rig::with_clock(clock).await?;
    let neighbour = rig.at(Jar::Profile, "blur.html").await?;
    let chrome = rig.chromes("chrome")?;
    stop(&chrome)?;
    let mut opens = pin!(refused(rig.host()?.open(Jar::Profile)));
    let limit = waits.wait_for(|waits| waits.contains(&LIMIT));
    select! {
        ended = &mut opens => return Err(format!("the tab ended at once: {ended:?}").into()),
        begun = within(MINUTE, limit) => drop(begun??),
    }
    hands.run(LIMIT - MOMENT);
    select! {
        biased;
        ended = &mut opens => return Err(format!("the tab ended early: {ended:?}").into()),
        () = async {} => {}
    }
    hands.run(MOMENT);
    let refusal = within(MINUTE, opens).await??;
    assert_eq!(CoreError::from(refusal).code(), ErrorCode::BrowserTimedOut);
    assert_eq!(rig.chromes("chrome")?, chrome);
    signal("-CONT", &chrome)?;
    still_works(&neighbour).await
}

#[tokio::test]
async fn a_tab_that_ends_during_its_work_is_named_and_its_neighbour_stays() -> Outcome {
    let rig = Rig::start().await?;
    let neighbour = rig.at(Jar::Profile, "blur.html").await?;
    let read_one = |page: Page| async move { page.read("1").await };
    let closes = |page: Page| async move {
        page.close().await?;
        page.read("1").await
    };
    let crashes = |page: Page| async move {
        page.crash().await?;
        page.read("1").await
    };
    let closed = rig.at(Jar::Profile, "blur.html").await?;
    let refusal = refused(closed.run(Deadline::PAGE_ACTION, closes)).await?;
    assert_eq!(refusal.code(), "window_closed");
    let crashed = rig.at(Jar::Profile, "blur.html").await?;
    let refusal = refused(crashed.run(Deadline::PAGE_ACTION, crashes)).await?;
    assert_eq!(refusal.code(), "page_crashed");
    for tab in [closed, crashed] {
        let later = refused(tab.run(Deadline::PAGE_ACTION, read_one)).await?;
        assert_eq!(later, BrowserError::PageClosed);
        tab.close().await?;
    }
    still_works(&neighbour).await
}

#[tokio::test]
async fn a_chrome_that_answers_nothing_is_killed_and_every_tab_of_it_says_so() -> Outcome {
    let (clock, hands) = chrome_clock(0);
    let mut waits = hands.waits();
    let rig = Rig::with_clock(clock).await?;
    let tab = rig.at(Jar::Profile, "blur.html").await?;
    let neighbour = rig.at(Jar::Profile, "blur.html").await?;
    stop(&rig.chromes("chrome")?)?;
    let read_one = |page: Page| async move { page.read("1").await };
    let refusals = async {
        let stuck = refused(tab.run(HALF_A_SECOND, read_one)).await?;
        let later = refused(tab.run(Deadline::PAGE_ACTION, read_one)).await?;
        let beside = refused(neighbour.run(Deadline::PAGE_ACTION, read_one)).await?;
        Ok::<_, Failure>([stuck, later, beside])
    };
    let each_wait_passes = async {
        while waits.changed().await.is_ok() {
            hands.run(Duration::from_secs(1));
        }
    };
    let refusals = select! {
        refusals = refusals => refusals?,
        () = each_wait_passes => return Err("the host is gone".into()),
    };
    let codes = refusals.map(|refusal| refusal.code());
    assert_eq!(codes, ["deadline", "browser_crashed", "browser_crashed"]);
    still_works(&rig.at(Jar::Profile, "blur.html").await?).await
}

/// Under load, Chrome's network service ran on for minutes after the app killed Chrome.
#[tokio::test]
async fn a_chrome_that_the_app_kills_takes_a_helper_that_hangs_with_it() -> Outcome {
    let (clock, hands) = chrome_clock(0);
    let mut rig = Rig::with_clock(clock).await?;
    let tab = rig.at(Jar::Profile, "blur.html").await?;
    stop(&rig.network_services("chrome")?)?;
    stop(&rig.chromes("chrome")?)?;
    close_without_a_wait(rig.host()?, &hands).await?;
    drop(tab);
    rig.every_chrome_is_gone().await?;
    assert_eq!(rig.network_services("chrome")?, Vec::<String>::new());
    Ok(())
}
