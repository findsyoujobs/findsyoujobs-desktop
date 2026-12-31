use std::time::Duration;

use findsyoujobs_cdp::page::{MousePath, PageError};
use serde_json::json;

use crate::rig::{Outcome, Rig, click, done, path, reads, refused, typed};
use crate::site::fixture;

const FRAMES_A_SECOND: &str = "new Promise((read) => {
    const began = performance.now();
    const draw = (left) =>
        left === 0
            ? read(60_000 / (performance.now() - began))
            : requestAnimationFrame(() => draw(left - 1));
    draw(60);
})";

#[tokio::test]
async fn j9_36_a_covered_button_is_never_pressed_and_the_cover_is_named() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("veil.html").await?;
    let tap = done(page.find("#tap")).await?;
    let blocked = refused(page.click(&tap, &path())).await?;
    let by = "div#veil".into();
    assert_eq!(blocked, PageError::ClickBlocked { by });
    let hidden = done(page.find("#hidden")).await?;
    let hidden = refused(page.click(&hidden, &path())).await?;
    assert_eq!(hidden, PageError::TargetHidden);
    assert_eq!(
        reads(&page, "document.body.dataset.tap ?? null").await?,
        json!(null)
    );
    click(&page, "#far").await?;
    assert_eq!(
        reads(&page, "document.body.dataset.far").await?,
        json!("clicked")
    );
    Ok(())
}

#[tokio::test]
async fn j9_36_a_button_that_goes_as_the_mouse_comes_is_hidden_and_not_covered() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("veil.html").await?;
    let far = done(page.find("#far")).await?;
    let hides =
        "void addEventListener('scroll', () => (document.querySelector('#far').hidden = true))";
    reads(&page, hides).await?;
    let hidden = refused(page.click(&far, &path())).await?;
    assert_eq!(hidden, PageError::TargetHidden);
    Ok(())
}

#[tokio::test]
async fn a_node_that_the_page_takes_away_as_it_scrolls_there_is_hidden() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("veil.html").await?;
    let far = done(page.find("#far")).await?;
    let taken =
        "document.addEventListener('scroll', () => document.querySelector('#far').remove())";
    reads(&page, taken).await?;
    let hidden = refused(page.click(&far, &path())).await?;
    assert_eq!(hidden, PageError::TargetHidden);
    Ok(())
}

#[tokio::test]
async fn j9_36_a_field_the_page_clears_or_reformats_reads_as_changed() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("mask.html").await?;
    let phone = done(page.find("#phone")).await?;
    let masked = refused(page.type_text(&phone, &typed("5555550123"))).await?;
    let read = "(555) 555-0123".into();
    assert_eq!(masked, PageError::ValueChanged { read });
    assert_eq!(
        masked.to_string(),
        "value_changed: the field reads 14 characters"
    );
    done(page.navigate(&rig.site.url("veil.html"))).await?;
    let name = done(page.find("#name")).await?;
    let cleared = refused(page.type_text(&name, &typed("ada"))).await?;
    let read = String::new();
    assert_eq!(cleared, PageError::ValueChanged { read });
    Ok(())
}

#[tokio::test]
async fn j9_36_a_field_the_page_marks_wrong_after_it_is_left_says_why() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("blur.html").await?;
    let email = done(page.find("#email")).await?;
    let wrong = refused(page.type_text(&email, &typed("ada"))).await?;
    let message = "Enter a valid email address".into();
    assert_eq!(wrong, PageError::FieldInvalid { message });
    let right = done(page.type_text(&email, &typed("ada@example.com"))).await?;
    assert_eq!(right, "ada@example.com");
    Ok(())
}

#[tokio::test]
async fn j9_36_a_button_is_pressed_only_once_it_is_on() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("enable.html").await?;
    let send = done(page.find("#send")).await?;
    let early = refused(page.click(&send, &path())).await?;
    assert_eq!(early, PageError::TargetDisabled);
    let name = done(page.find("#name")).await?;
    done(page.type_text(&name, &typed("Ada"))).await?;
    done(page.click(&send, &path())).await?;
    assert_eq!(
        reads(&page, "document.body.dataset.sends").await?,
        json!("1")
    );
    Ok(())
}

#[tokio::test]
async fn a_file_is_dropped_on_a_zone_and_a_deaf_zone_is_named() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("drop.html").await?;
    let files = [fixture("resume.html").canonicalize()?];
    let zone = done(page.find("#zone")).await?;
    done(page.drop_file(&zone, &files, &path())).await?;
    let size = files[0].metadata()?.len();
    let log = reads(&page, "document.getElementById('log').textContent").await?;
    assert_eq!(log, json!(format!("resume.html {size}")));
    let deaf = done(page.find("#deaf")).await?;
    let deaf = refused(page.drop_file(&deaf, &files, &path())).await?;
    assert_eq!(deaf, PageError::DropNotReceived);
    Ok(())
}

#[tokio::test]
async fn a_click_that_sends_a_form_ends_before_the_server_answers() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("slow-form.html").await?;
    let at_once = MousePath::straight(0, Duration::ZERO);
    for turn in 0..30 {
        let send = done(page.find("#send")).await?;
        let clicked = done(page.click(&send, &at_once)).await;
        clicked.map_err(|error| format!("click {turn}: {error}"))?;
        done(page.stop_loading()).await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_click_that_leaves_the_page_is_received_every_time() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("next.html").await?;
    let at_once = MousePath::straight(0, Duration::ZERO);
    for turn in 0..30 {
        let before = page.mark();
        let next = done(page.find("#next")).await?;
        let clicked = done(page.click(&next, &at_once)).await;
        clicked.map_err(|error| format!("click {turn}: {error}"))?;
        done(page.loaded_after(before)).await?;
    }
    Ok(())
}

#[tokio::test]
async fn r9_12_a_page_draws_at_full_rate_after_a_press_while_other_pages_are_open() -> Outcome {
    let rig = Rig::start().await?;
    let first = rig.at("opens.html").await?;
    let second = rig.at("opens.html").await?;
    for page in [&first, &second] {
        click(page, "#stays").await?;
    }
    click(&first, "#link").await?;
    let opened = done(first.opened()).await?;
    done(opened.wait_for("#next")).await?;
    let before = opened.mark();
    click(&opened, "#next").await?;
    done(opened.loaded_after(before)).await?;
    for (name, page) in [("first", &first), ("second", &second), ("opened", &opened)] {
        let rate = reads(page, FRAMES_A_SECOND).await?;
        let rate = rate.as_f64().ok_or("no rate")?;
        assert!(rate > 10.0, "the {name} page draws {rate} frames a second");
    }
    Ok(())
}
