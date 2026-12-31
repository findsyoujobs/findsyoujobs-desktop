use serde_json::json;

use crate::rig::{Outcome, Rig, done, path, reads, refused, typed};
use crate::site::fixture;

#[tokio::test]
async fn every_frame_is_read_filled_and_clicked() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("frames.html").await?;
    let email = done(page.wait_for("#middle-email")).await?;
    done(page.type_text(&email, &typed("ada@example.com"))).await?;
    let file = done(page.find("#middle-resume")).await?;
    done(page.upload(&file, &[fixture("resume.html").canonicalize()?])).await?;
    let mut buttons = done(page.query(".verify")).await?;
    while buttons.len() < 2 {
        buttons = done(page.query(".verify")).await?;
    }
    for button in &buttons {
        done(page.click(button, &path())).await?;
        assert_eq!(done(page.text_of(button)).await?, "Verified true");
    }
    for code in done(page.query(".code")).await? {
        assert_eq!(done(page.type_text(&code, &typed("1234"))).await?, "1234");
    }
    assert_eq!(
        done(page.value_of(&email)).await?,
        Some("ada@example.com".into())
    );
    Ok(())
}

#[tokio::test]
async fn the_reading_tree_holds_each_iframe_below_its_place() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("frames.html").await?;
    done(page.wait_for("#middle-email")).await?;
    let mut tree = done(page.ax_tree()).await?;
    while tree.iter().filter(|entry| entry.name == "Verify").count() < 2 {
        tree = done(page.ax_tree()).await?;
    }
    let at = |role: &str, name: &str| {
        let found = tree
            .iter()
            .position(|entry| entry.role == role && entry.name == name);
        found.ok_or(format!("no {role} named {name} in {tree:#?}"))
    };
    let (middle, near) = (at("Iframe", "Middle")?, at("Iframe", "Near")?);
    let (email, leaf) = (at("textbox", "Middle email")?, at("Iframe", "Leaf")?);
    assert!(middle < email && email < leaf && leaf < near);
    assert!(tree[email].depth > tree[middle].depth);
    let node = tree[email].node.clone().ok_or("the entry has no node")?;
    done(page.type_text(&node, &typed("from the tree"))).await?;
    let tree = done(page.ax_tree()).await?;
    let field = tree.iter().find(|entry| entry.name == "Middle email");
    let field = field.ok_or("the field is gone")?;
    assert_eq!(field.value, "from the tree");
    assert_eq!(field.states.get("editable"), Some(&json!("plaintext")));
    Ok(())
}

#[tokio::test]
async fn a_dialog_of_an_iframe_is_answered() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("asks.html").await?;
    let ask = done(page.wait_for("#ask")).await?;
    done(page.click(&ask, &path())).await?;
    assert_eq!(done(page.text_of(&ask)).await?, "Asked");
    assert_eq!(page.dialogs().len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_field_of_an_iframe_that_left_is_gone_and_the_page_goes_on() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("asks.html").await?;
    let ask = done(page.wait_for("#ask")).await?;
    reads(&page, "document.querySelector('iframe').remove()").await?;
    let gone = refused(page.click(&ask, &path())).await?;
    assert_eq!(gone.code(), "node_gone", "{gone}");
    assert_eq!(done(page.query("#ask")).await?, []);
    assert_eq!(reads(&page, "document.title").await?, json!("asks"));
    Ok(())
}

#[tokio::test]
async fn a_field_in_a_closed_shadow_tree_is_reached_through_the_reading_tree() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("shadow.html").await?;
    let deep = done(page.find("#deep")).await?;
    done(page.type_text(&deep, &typed("open"))).await?;
    let tree = done(page.ax_tree()).await?;
    let entry = |name: &str| tree.iter().find(|entry| entry.name == name);
    let secret = entry("Secret").and_then(|entry| entry.node.clone());
    let secret = secret.ok_or("the tree has no secret field")?;
    assert_eq!(
        done(page.type_text(&secret, &typed("closed"))).await?,
        "closed"
    );
    let tap = entry("Tap").and_then(|entry| entry.node.clone());
    done(page.click(&tap.ok_or("the tree has no button")?, &path())).await?;
    assert_eq!(reads(&page, "document.title").await?, json!("tapped"));
    Ok(())
}

#[tokio::test]
async fn a_field_of_an_iframe_the_page_scrolls_away_is_filled() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("frames.html").await?;
    let email = done(page.wait_for("#middle-email")).await?;
    reads(
        &page,
        "void addEventListener('scroll', () => scrollTo(0, 0))",
    )
    .await?;
    let read = done(page.type_text(&email, &typed("ada@example.com"))).await?;
    assert_eq!(read, "ada@example.com");
    Ok(())
}
