use findsyoujobs_cdp::page::PageError;
use serde_json::json;

use crate::rig::{Outcome, Rig, click, done, path, reads, refused, typed};
use crate::site::fixture;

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
    let slow =
        findsyoujobs_cdp::page::TypingPlan::even("ada", std::time::Duration::from_millis(80));
    let cleared = refused(page.type_text(&name, &slow)).await?;
    assert_eq!(cleared.code(), "value_changed", "{cleared}");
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
