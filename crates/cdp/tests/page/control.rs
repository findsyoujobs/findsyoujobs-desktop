use findsyoujobs_cdp::commands::input::MouseAction::{self, Move, Press, Release, Wheel};
use findsyoujobs_cdp::page::{Driver, Hand, Key, Page, PageError};
use serde_json::{Value, json};

use crate::rig::{Outcome, Rig, done, path, reads, refused, typed};
use crate::site::fixture;
use crate::waits::{Failure, MINUTE, within};

const HEARS: &str = "(() => {
    const heard = [];
    for (const name of ['keydown', 'keyup', 'mousemove', 'click']) {
        addEventListener(name, (event) => {
            const { type, isTrusted, buttons } = event;
            heard.push({ type, isTrusted, buttons, on: event.target.id });
        }, true);
    }
    globalThis.heard = heard;
    globalThis.rolled = new Promise((rolled) => addEventListener('wheel', ({ deltaY }) => rolled(deltaY)));
})()";

/// What the page heard, of 1 kind of event.
async fn heard(page: &Page, name: &str) -> Result<Vec<Value>, Failure> {
    let read = format!("globalThis.heard.filter(({{ type }}) => type === '{name}')");
    let heard = reads(page, &read).await?;
    Ok(heard.as_array().cloned().unwrap_or_default())
}

async fn middle_of(page: &Page, id: &str) -> Result<(f64, f64), Failure> {
    let read = format!(
        "(() => {{ const box = document.getElementById('{id}').getBoundingClientRect();
            return [(box.left + box.width / 2) / innerWidth, (box.top + box.height / 2) / innerHeight]; }})()"
    );
    Ok(serde_json::from_value(reads(page, &read).await?)?)
}

fn mouse(action: MouseAction, (x, y): (f64, f64)) -> Hand {
    Hand::Mouse {
        action,
        x,
        y,
        held: false,
        wheel: 0.0,
    }
}

fn key(down: bool, key: &str, key_code: u8) -> Hand {
    Hand::Key {
        down,
        key: key.into(),
        code: key.into(),
        key_code,
    }
}

#[tokio::test]
async fn r9_5_take_control_stops_typing_at_the_next_key_and_refuses_what_comes_after() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    reads(&page, HEARS).await?;
    let field = done(page.find("#editable")).await?;
    let message: String = "a long letter ".chars().cycle().take(600).collect();
    let typing = tokio::spawn({
        let (page, field, message) = (page.clone(), field.clone(), message.clone());
        async move { page.type_text(&field, &typed(&message)).await }
    });
    let begun = "() => (document.getElementById('editable').innerText.length > 20 &&
        document.getElementById('editable').innerText.startsWith('a long')) || null";
    done(page.wait_until::<bool>(begun)).await?;
    done(page.take_control()).await?;
    assert_eq!(page.driver(), Driver::Candidate);
    let (down, up) = (heard(&page, "keydown").await?, heard(&page, "keyup").await?);
    assert_eq!(down.len(), up.len(), "a key stayed down");
    assert_eq!(typing.await?, Err(PageError::TakenOver));
    let held = reads(&page, "document.getElementById('editable').textContent").await?;
    let held = held.as_str().ok_or("no text")?.replace('\u{a0}', " ");
    assert!(message.starts_with(&held) && held.len() < 600, "{held}");
    assert_eq!(heard(&page, "keydown").await?.len(), down.len());

    let switch = done(page.find("#switch")).await?;
    let file = done(page.find("#one-file")).await?;
    let select = done(page.find("#numbers")).await?;
    let files = [fixture("fields.html")];
    for refusal in [
        refused(page.click(&switch, &path())).await?,
        refused(page.press(&field, Key::Escape)).await?,
        refused(page.type_text(&field, &typed("more"))).await?,
        refused(page.set_checked(&switch, true, &path())).await?,
        refused(page.select_option(&select, "7")).await?,
        refused(page.upload(&file, &files)).await?,
        refused(page.drop_file(&field, &files, &path())).await?,
    ] {
        assert_eq!(refusal, PageError::TakenOver);
        assert_eq!(refusal.to_string(), "taken_over");
    }
    let untouched = "[document.getElementById('numbers').value, document.getElementById('one-file').files.length]";
    assert_eq!(reads(&page, untouched).await?, json!(["5", 0]));
    Ok(())
}

#[tokio::test]
async fn r9_5_the_candidate_drives_only_between_take_control_and_hand_back() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    reads(&page, HEARS).await?;
    let on_switch = middle_of(&page, "switch").await?;
    let early = refused(page.forward(&[mouse(Press, on_switch)])).await?;
    assert_eq!(early.to_string(), "not_in_control");

    done(page.take_control()).await?;
    let click = [Move, Press, Release].map(|action| mouse(action, on_switch));
    done(page.forward(&click)).await?;
    let clicks = heard(&page, "click").await?;
    assert_eq!(clicks.len(), 1);
    assert_eq!(
        (&clicks[0]["on"], &clicks[0]["isTrusted"]),
        (&json!("switch"), &json!(true))
    );

    let on_text = middle_of(&page, "editable").await?;
    done(page.forward(&[mouse(Press, on_text)])).await?;
    let mut aside = mouse(Move, (on_text.0 + 0.05, on_text.1));
    if let Hand::Mouse { held, .. } = &mut aside {
        *held = true;
    }
    done(page.forward(&[aside])).await?;
    let drag = heard(&page, "mousemove").await?.pop();
    assert_eq!(drag.map(|drag| drag["buttons"].clone()), Some(json!(1)));
    let keys = [
        mouse(Release, on_text),
        key(true, "z", 90),
        key(false, "z", 90),
        key(true, "Enter", 13),
        key(false, "Enter", 13),
        key(true, "Tab", 9),
        key(false, "Tab", 9),
    ];
    done(page.forward(&keys)).await?;
    let rows = "[...document.getElementById('editable').children].length";
    assert_ne!(reads(&page, rows).await?, json!(0), "Enter began no line");
    let pasted = Hand::Text {
        text: "correct Horse, 9 \u{20ac}".into(),
    };
    done(page.forward(&[mouse(Press, on_text), mouse(Release, on_text), pasted])).await?;
    let holds =
        "document.getElementById('editable').textContent.includes('correct Horse, 9 \u{20ac}')";
    assert_eq!(reads(&page, holds).await?, json!(true));
    let mut wheel = mouse(Wheel, on_text);
    if let Hand::Mouse { wheel, .. } = &mut wheel {
        *wheel = 120.0;
    }
    done(page.forward(&[wheel])).await?;
    assert_eq!(reads(&page, "globalThis.rolled").await?, json!(120));

    done(page.hand_back()).await?;
    assert_eq!(page.driver(), Driver::HandedBack);
    let late = refused(page.forward(&[mouse(Move, on_switch)])).await?;
    assert_eq!(late, PageError::NotInControl);
    let field = done(page.find("#editable")).await?;
    let unread = refused(page.press(&field, Key::Escape)).await?;
    assert_eq!(unread, PageError::TakenOver, "the run read nothing anew");
    done(page.handed_back()).await?;
    assert_eq!(page.driver(), Driver::App);
    let held = reads(&page, "document.getElementById('editable').innerText").await?;
    assert!(held.as_str().is_some_and(|held| held.contains('z')));
    done(page.press(&field, Key::Escape)).await
}

#[tokio::test]
async fn r9_5_a_run_hears_that_the_candidate_took_the_page_and_gave_it_back() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.blank().await?;
    let run = tokio::spawn({
        let page = page.clone();
        async move {
            page.taken().await?;
            page.handed_back().await
        }
    });
    done(page.hand_back()).await?;
    assert_eq!(page.driver(), Driver::App, "nobody had taken it");
    done(page.take_control()).await?;
    assert!(!run.is_finished());
    done(page.hand_back()).await?;
    done(async { run.await.unwrap_or(Err(PageError::TakenOver)) }).await?;
    let gone = page.clone();
    done(page.close()).await?;
    let gone = refused(gone.take_control()).await?;
    assert_eq!(gone.code(), "window_closed");
    Ok(())
}

/// A candidate who moves the mouse and rolls the page only looks at it.
#[tokio::test]
async fn r9_5_a_click_a_key_and_a_paste_are_presses_and_a_look_is_none() -> Outcome {
    let middle = (0.5, 0.5);
    let pasted = Hand::Text {
        text: "Asha".into(),
    };
    let rig = Rig::start().await?;
    for press in [mouse(Press, middle), key(true, "x", 88), pasted] {
        let page = rig.at("fields.html").await?;
        done(page.take_control()).await?;
        done(page.forward(&[mouse(Move, middle), mouse(Wheel, middle)])).await?;
        assert!(!page.has_candidates_press(), "before {press:?}");
        let waits = page.clone();
        let waits = tokio::spawn(async move { waits.pressed_or_back().await });
        done(page.forward(std::slice::from_ref(&press))).await?;
        done(async { waits.await.unwrap_or(Err(PageError::TakenOver)) }).await?;
        assert!(page.has_candidates_press(), "after {press:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r9_5_a_press_that_closes_the_window_has_arrived() -> Outcome {
    const BUSY: &str = "addEventListener('keydown', () => {
        fetch('/never');
        for (const since = performance.now(); performance.now() - since < 20_000;);
    })";
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    reads(&page, BUSY).await?;
    done(page.take_control()).await?;
    let mut held = rig.site.held.subscribe();
    let presses = [key(true, "x", 88), key(false, "x", 88)];
    let (pressed, closed) = tokio::join!(done(page.forward(&presses)), async {
        within(MINUTE, held.wait_for(|held| *held > 0)).await??;
        done(page.close()).await
    });
    closed?;
    pressed?;
    let gone = refused(page.forward(&presses)).await?;
    assert_eq!(gone.code(), "window_closed");
    Ok(())
}
