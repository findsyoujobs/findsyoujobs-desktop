use std::time::Duration;

use serde_json::json;

use crate::rig::{Outcome, Rig, click, done, reads, refused, typed};
use crate::waits::within;

#[tokio::test]
async fn a_mark_is_seen_when_it_comes_in_a_shadow_tree() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("shadow.html").await?;
    click(&page, "#add").await?;
    let added = done(page.wait_for("#added")).await?;
    assert_eq!(done(page.text_of(&added)).await?, "Added deep down");
    Ok(())
}

#[tokio::test]
async fn a_mark_is_seen_in_a_document_that_loads_later() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("shadow.html").await?;
    let (seen, loaded) = tokio::join!(done(page.wait_for(".code")), async {
        done(page.read("1")).await?;
        done(page.navigate(&rig.site.url("frames.html"))).await
    });
    loaded?;
    seen?;
    Ok(())
}

#[tokio::test]
async fn a_button_the_page_turns_on_is_pressed_once_it_is_on() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("enable.html").await?;
    let later = done(page.find("#later")).await?;
    let early = refused(page.click(&later, &crate::rig::path())).await?;
    assert_eq!(early.code(), "target_disabled");
    done(page.wait_for("#later:enabled")).await?;
    click(&page, "#later").await?;
    assert_eq!(
        reads(&page, "document.body.dataset.laters").await?,
        json!("1")
    );
    Ok(())
}

#[tokio::test]
async fn a_mark_that_never_comes_ends_at_the_callers_deadline() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("blur.html").await?;
    let wait = page.wait_for("#never-there");
    assert!(within(Duration::from_millis(300), wait).await.is_err());
    let missing = refused(page.find("#never-there")).await?;
    assert_eq!(missing.to_string(), "selector_missing: #never-there");
    let broken = refused(page.wait_for("p[")).await?;
    assert_eq!(broken.code(), "browser_failed", "{broken}");
    Ok(())
}

#[tokio::test]
async fn a_navigation_in_the_middle_of_typing_ends_the_typing() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("leaves.html").await?;
    let message = done(page.find("#message")).await?;
    let mark = page.mark();
    let gone = refused(page.type_text(&message, &typed(&"hello ".repeat(100)))).await?;
    assert_eq!(gone.code(), "node_gone", "{gone}");
    let arrival = done(page.loaded_after(mark)).await?;
    assert_eq!(arrival.url, rig.site.url("blur.html"));
    let stale = refused(page.text_of(&message)).await?;
    assert_eq!(stale.code(), "node_gone", "{stale}");
    done(page.find("#email")).await?;
    Ok(())
}
