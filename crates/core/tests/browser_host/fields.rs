use std::fs;

use findsyoujobs_core::browser::{BrowserError, Jar, Page, PageError, Tab};
use findsyoujobs_core::clock::Deadline;
use serde_json::json;

use crate::rig::{Outcome, Rig, act, click, path, read, refused, typed};
use crate::waits::{Failure, MINUTE, within};

async fn type_in(tab: &Tab, field: &str, text: &str) -> Result<String, BrowserError> {
    let type_text = |page: Page| async move {
        let field = page.find(field).await?;
        page.type_text(&field, &typed(text)).await
    };
    tab.run(Deadline::PAGE_ACTION, type_text).await
}

#[tokio::test]
async fn a_date_a_month_a_week_and_a_time_hold_what_the_app_gave() -> Outcome {
    let rig = Rig::start().await?;
    let tab = rig.at(Jar::Clean, "dates.html").await?;
    for (field, text) in [
        ("#date", "2026-12-25"),
        ("#date", "2024-02-29"),
        ("#bounded", "2026-12-31"),
        ("#month", "2019-06"),
        ("#week", "2026-W52"),
        ("#time", "09:30"),
        ("#both", "2026-12-25T09:30"),
    ] {
        let held = within(MINUTE, type_in(&tab, field, text)).await??;
        assert_eq!(held, text, "{field}");
        let selector = json!(field);
        let shown = read(&tab, &format!("document.querySelector({selector}).value")).await?;
        assert_eq!(shown, text, "{field}");
    }
    let events = read(&tab, "document.getElementById('events').textContent").await?;
    let events = events.as_str().ok_or("no events")?;
    assert!(events.ends_with("2024-02-29 true;"), "{events}");
    assert!(!events.contains("false"), "{events}");
    Ok(())
}

#[tokio::test]
async fn a_date_the_field_cannot_hold_or_does_not_keep_is_a_named_error() -> Outcome {
    let rig = Rig::start().await?;
    let tab = rig.at(Jar::Clean, "dates.html").await?;
    for (field, text) in [
        ("#date", "25/12/2026"),
        ("#date", ""),
        ("#month", "2026-13"),
    ] {
        let error = refused(type_in(&tab, field, text)).await?;
        assert_eq!(error.code(), "format_refused", "{field} {text}: {error}");
    }
    let untouched = read(&tab, "document.getElementById('date').value").await?;
    assert_eq!(untouched, "2020-01-31");
    let outside = refused(type_in(&tab, "#bounded", "2027-01-01")).await?;
    assert_eq!(outside.code(), "field_invalid", "{outside}");
    let stuck = refused(type_in(&tab, "#stuck", "2026-12-25")).await?;
    assert_eq!(stuck.code(), "value_changed", "{stuck}");
    Ok(())
}

#[tokio::test]
async fn a_selector_that_matches_2_nodes_is_a_named_error() -> Outcome {
    let rig = Rig::start().await?;
    let tab = rig.at(Jar::Clean, "twins.html").await?;
    let error = refused(type_in(&tab, ".name", "Asha")).await?;
    let ambiguous = |selector: &str| {
        BrowserError::Page(PageError::SelectorAmbiguous {
            selector: selector.into(),
            found: 2,
        })
    };
    assert_eq!(error, ambiguous(".name"));
    assert_eq!(error.code(), "selector_ambiguous");
    click(&tab, "#late").await?;
    let wait = |page: Page| async move { page.wait_for(".added").await };
    let error = refused(tab.run(Deadline::PAGE_ACTION, wait)).await?;
    assert_eq!(error, ambiguous(".added"));
    Ok(())
}

async fn heading(tab: &Tab) -> Result<String, Failure> {
    let heading = |page: Page| async move {
        let heading = page.wait_for("#next").await?;
        page.text_of(&heading).await
    };
    act(tab, heading).await
}

#[tokio::test]
async fn a_click_that_opens_a_tab_gives_that_tab() -> Outcome {
    let rig = Rig::start().await?;
    for jar in [Jar::Clean, Jar::Profile] {
        let tab = rig.at(jar, "opens.html").await?;
        for opener in ["#link", "#script"] {
            let press = |page: Page| async move {
                let opener = page.find(opener).await?;
                page.click(&opener, &path()).await
            };
            assert!(act(&tab, press).await?.opened, "{opener}");
            let opened = act(&tab, |page| async move { page.opened().await }).await?;
            let opened = tab.beside(opened);
            assert_eq!(heading(&opened).await?, "Next", "{opener}");
            within(MINUTE, opened.close()).await??;
        }
        let stay = |page: Page| async move {
            let stays = page.find("#stays").await?;
            page.click(&stays, &path()).await
        };
        assert!(!act(&tab, stay).await?.opened);
    }
    Ok(())
}

#[tokio::test]
async fn a_tab_that_opens_after_the_click_can_be_waited_for() -> Outcome {
    let rig = Rig::start().await?;
    let tab = rig.at(Jar::Profile, "opens.html").await?;
    click(&tab, "#later").await?;
    let opened = act(&tab, |page| async move { page.opened().await }).await?;
    assert_eq!(heading(&tab.beside(opened)).await?, "Next");
    Ok(())
}

#[tokio::test]
async fn a_file_the_field_does_not_accept_is_a_named_error_and_is_not_sent() -> Outcome {
    let rig = Rig::start().await?;
    let tab = rig.at(Jar::Clean, "files.html").await?;
    let file = |name: &str| {
        let file = rig.data.path().join(name);
        fs::write(&file, "a file").map(|()| file)
    };
    let (pdf, notes) = (file("Asha Rao Resume.pdf")?, file("notes.txt")?);
    let upload = |field: &'static str, file: &std::path::PathBuf| {
        let file = file.clone();
        let upload = move |page: Page| async move {
            let field = page.find(field).await?;
            page.upload(&field, &[file]).await
        };
        tab.run(Deadline::PAGE_ACTION, upload)
    };
    for (field, file) in [
        ("#by-ending", &notes),
        ("#by-type", &notes),
        ("#by-family", &pdf),
    ] {
        let error = refused(upload(field, file)).await?;
        assert_eq!(error.code(), "file_type_refused", "{field}: {error}");
        let count = format!("document.querySelector('{field}').files.length");
        assert_eq!(read(&tab, &count).await?, 0, "{field}");
    }
    for (field, file) in [("#by-ending", &pdf), ("#by-type", &pdf), ("#any", &notes)] {
        within(MINUTE, upload(field, file)).await??;
    }
    Ok(())
}
