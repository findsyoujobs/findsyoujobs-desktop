use std::time::Duration;

use findsyoujobs_cdp::CdpError;
use findsyoujobs_cdp::commands::page::DialogKind;
use findsyoujobs_cdp::page::{Dialog, DialogAnswer, Page, PageError};
use serde_json::json;

use crate::rig::{Outcome, Rig, click, done, reads, refused};
use crate::waits::{Failure, MINUTE, within};

#[tokio::test]
async fn a_load_ends_where_the_redirects_end_with_the_status() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.blank().await?;
    let arrival = done(page.navigate(&rig.site.url("moved"))).await?;
    assert_eq!(arrival.url, rig.site.url("blur.html"));
    assert_eq!(arrival.status, 200);
    let by_script = done(page.navigate(&rig.site.url("script-moves.html"))).await?;
    assert_eq!(by_script.url, rig.site.url("blur.html"));
    let inside = done(page.navigate(&rig.site.url("blur.html#email"))).await?;
    assert_eq!(inside.url, rig.site.url("blur.html#email"));
    Ok(())
}

#[tokio::test]
async fn f6_each_failed_load_has_its_own_name_and_the_page_loads_again() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.blank().await?;
    let url = rig.site.url("status-999");
    let away = refused(page.navigate(&url)).await?;
    assert_eq!(away, PageError::HttpStatus { url, status: 999 });
    let missing = refused(page.navigate(&rig.site.url("not-there"))).await?;
    assert_eq!(missing.code(), "http_status", "{missing}");
    let empty = refused(page.navigate(&rig.site.url("empty-500"))).await?;
    let (url, status) = (rig.site.url("empty-500"), 500);
    assert_eq!(empty, PageError::HttpStatus { url, status });
    let nowhere = refused(page.navigate("http://nowhere.invalid/")).await?;
    assert_eq!(nowhere.code(), "dns", "{nowhere}");
    let plain = rig.site.url("blur.html").replace("http:", "https:");
    let tls = refused(page.navigate(&plain)).await?;
    assert_eq!(tls.code(), "tls", "{tls}");
    let closed = refused(page.navigate("http://127.0.0.1:1/")).await?;
    assert_eq!(closed.code(), "load_failed", "{closed}");
    done(page.navigate(&rig.site.url("blur.html"))).await?;
    assert_eq!(reads(&page, "document.title").await?, json!("blur"));
    Ok(())
}

#[tokio::test]
async fn a_page_that_never_loads_ends_at_the_callers_deadline_and_the_tab_loads_again() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.blank().await?;
    for stuck in ["never", "stuck.html"] {
        let url = rig.site.url(stuck);
        let load = page.navigate(&url);
        assert!(within(Duration::from_millis(500), load).await.is_err());
        done(page.stop_loading()).await?;
        done(page.navigate(&rig.site.url("blur.html"))).await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_document_arrives_with_its_status_before_what_it_asks_for() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.blank().await?;
    let stuck = rig.site.url("stuck.html");
    let arrival = done(page.go_to(&stuck)).await?;
    assert_eq!((arrival.url, arrival.status), (stuck, 200));
    let loaded = within(Duration::from_millis(500), page.loaded()).await;
    assert!(loaded.is_err(), "a request of it still runs");
    let missing = refused(page.go_to(&rig.site.url("not-there"))).await?;
    assert_eq!(missing.code(), "http_status", "{missing}");
    let never = rig.site.url("never");
    let load = page.go_to(&never);
    assert!(within(Duration::from_millis(500), load).await.is_err());
    done(page.stop_loading()).await?;
    let blur = rig.site.url("blur.html");
    assert_eq!(done(page.go_to(&blur)).await?.url, blur);
    done(page.loaded()).await
}

#[tokio::test]
async fn a_load_stops_also_while_its_document_takes_the_page() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.blank().await?;
    let stuck = rig.site.url("stuck.html");
    for step in 0..60 {
        let load = page.navigate(&stuck);
        assert!(
            within(Duration::from_micros(step * 150), load)
                .await
                .is_err()
        );
        done(page.stop_loading()).await?;
        done(page.navigate(&rig.site.url("blur.html"))).await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_document_is_quiet_once_each_of_its_requests_has_ended() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.blank().await?;
    let url = rig.site.url("stuck.html");
    let load = page.navigate(&url);
    assert!(within(Duration::from_millis(500), load).await.is_err());
    let there = done(page.wait_for("#there")).await?;
    let waits = within(Duration::from_secs(3), page.quiet(&there)).await;
    assert!(waits.is_err(), "quiet with a request that still runs");
    done(page.stop_loading()).await?;
    done(page.quiet(&there)).await
}

#[tokio::test]
async fn a_wait_for_a_quiet_document_ends_when_the_document_leaves() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.blank().await?;
    let url = rig.site.url("stuck.html");
    let load = page.navigate(&url);
    assert!(within(Duration::from_millis(500), load).await.is_err());
    let there = done(page.wait_for("#there")).await?;
    let blur = rig.site.url("blur.html");
    let (left, next) = tokio::join!(done(page.quiet(&there)), done(page.navigate(&blur)));
    next?;
    left
}

#[tokio::test]
async fn a_download_is_refused_and_the_page_stays() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("download.html").await?;
    let url = rig.site.url("report.pdf");
    let refusal = refused(page.navigate(&url)).await?;
    assert_eq!(refusal, PageError::DownloadRefused { url: url.clone() });
    assert_eq!(reads(&page, "document.title").await?, json!("download"));
    click(&page, "#get").await?;
    done(page.downloaded(&url)).await?;
    assert_eq!(reads(&page, "document.title").await?, json!("download"));
    Ok(())
}

#[tokio::test]
async fn a_dialog_never_blocks_the_page_and_only_a_named_one_is_accepted() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("dialogs.html").await?;
    let answer = "document.getElementById('answer').textContent";
    click(&page, "#alert").await?;
    assert_eq!(reads(&page, answer).await?, json!("alert closed"));
    click(&page, "#confirm").await?;
    assert_eq!(reads(&page, answer).await?, json!("confirm false"));
    page.expect_dialog(Some(DialogAnswer {
        message: "Submit now?".into(),
        accept: true,
        prompt_text: None,
    }));
    click(&page, "#confirm").await?;
    assert_eq!(reads(&page, answer).await?, json!("confirm true"));
    page.expect_dialog(Some(DialogAnswer {
        message: "Your name?".into(),
        accept: true,
        prompt_text: Some("Ada".into()),
    }));
    click(&page, "#prompt").await?;
    assert_eq!(reads(&page, answer).await?, json!("prompt Ada"));
    let first = Dialog {
        kind: DialogKind::Alert,
        message: "Saved".into(),
        accepted: true,
    };
    assert_eq!(page.dialogs().first(), Some(&first));
    assert_eq!(page.dialogs().len(), 4);
    Ok(())
}

#[tokio::test]
async fn the_app_leaves_and_closes_a_page_that_asks_before_leaving() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("dialogs.html").await?;
    click(&page, "#stay").await?;
    done(page.navigate(&rig.site.url("dialogs.html"))).await?;
    click(&page, "#stay").await?;
    done(page.close()).await?;
    let later = refused(page.read("1")).await?;
    assert_eq!(later.code(), "window_closed", "{later}");
    Ok(())
}

#[tokio::test]
async fn a_dropped_page_closes_its_tab() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("blur.html").await?;
    let mut events = rig.client.events()?;
    drop(page);
    within(MINUTE, async {
        while events.recv().await?.method != "Target.targetDestroyed" {}
        Ok::<_, Failure>(())
    })
    .await?
}

#[tokio::test]
async fn f2_a_killed_chrome_ends_every_wait_of_the_page() -> Outcome {
    let mut rig = Rig::start().await?;
    let page = rig.at("blur.html").await?;
    let wait = page.wait_for("#never-there");
    let load = rig.site.url("never");
    let (waited, killed) = tokio::join!(refused(wait), async {
        done(page.read("1")).await?;
        rig.kill()
    });
    killed?;
    assert_eq!(waited?.code(), "browser_crashed");
    assert!(matches!(
        page.ended(),
        Some(CdpError::BrowserCrashed { .. })
    ));
    let later = refused(page.navigate(&load)).await?;
    assert_eq!(later.code(), "browser_crashed");
    done(page.close()).await?;
    Ok(())
}

#[tokio::test]
async fn a_crashed_page_ends_its_wait_and_still_closes() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("blur.html").await?;
    let (waited, crashed) = tokio::join!(refused(page.wait_for("#never-there")), async {
        done(page.read("1")).await?;
        done(page.crash()).await
    });
    crashed?;
    assert_eq!(waited?.code(), "page_crashed");
    done(page.close()).await?;
    Ok(())
}

#[tokio::test]
async fn a_page_has_ended_by_the_time_its_call_fails() -> Outcome {
    let mut rig = Rig::start().await?;
    let waits = |page: Page| async move {
        let failed = page.read("new Promise(() => {})").await.err();
        (failed, page.ended().map(PageError::from))
    };
    let page = rig.at("blur.html").await?;
    let crashed = tokio::spawn(waits(page.clone()));
    done(page.read("1")).await?;
    done(page.crash()).await?;
    let (failed, ended) = crashed.await?;
    assert_eq!(ended, Some(CdpError::TargetCrashed.into()));
    assert_eq!(ended, failed);

    let page = rig.at("blur.html").await?;
    let killed = tokio::spawn(waits(page.clone()));
    done(page.read("1")).await?;
    rig.kill()?;
    let (failed, ended) = killed.await?;
    assert_eq!(ended.as_ref().map(PageError::code), Some("browser_crashed"));
    assert_eq!(ended, failed);
    Ok(())
}

#[tokio::test]
async fn a_tab_in_the_background_acts_as_the_one_in_front() -> Outcome {
    let rig = Rig::start().await?;
    let pages = [rig.at("blur.html").await?, rig.at("blur.html").await?];
    for page in &pages {
        let shown = "[document.visibilityState, document.hasFocus()]";
        assert_eq!(reads(page, shown).await?, json!(["visible", true]));
    }
    Ok(())
}

/// Chrome lets a page it takes for hidden draw 1 frame a second at most, for as long as it is hidden. On
/// a starved computer it slows a page in sight too, and that one is soon back at full speed.
#[tokio::test]
async fn r9_12_every_open_tab_draws_at_full_speed_after_its_first_load() -> Outcome {
    let rig = Rig::start().await?;
    let mut pages = Vec::new();
    for _ in 0..6 {
        pages.push(rig.at("frames.html").await?);
    }
    for page in &pages {
        let ms_for_10_frames = "(async () => {
            const start = performance.now();
            for (let frame = 0; frame < 10; frame += 1) await new Promise(requestAnimationFrame);
            return performance.now() - start;
        })()";
        let full_speed = async {
            loop {
                let ms = reads(page, ms_for_10_frames).await?.as_f64();
                if ms.ok_or("no time")? < 5000.0 {
                    return Ok::<_, Failure>(());
                }
            }
        };
        let full_speed = within(MINUTE, full_speed).await;
        assert!(
            matches!(full_speed, Ok(Ok(()))),
            "the page stays slow: {full_speed:?}"
        );
    }
    Ok(())
}
