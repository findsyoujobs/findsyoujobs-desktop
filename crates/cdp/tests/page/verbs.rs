use std::time::Duration;

use findsyoujobs_cdp::page::{MousePath, PageError, WheelTurn};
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
async fn the_wheel_scrolls_the_page_with_events_the_page_trusts() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("veil.html").await?;
    let hear = "addEventListener('wheel', (turn) => {
        document.body.dataset.wheel = `${turn.isTrusted} ${turn.deltaY}`;
    })";
    reads(&page, hear).await?;
    let gap = Duration::from_millis(5);
    let turns = [120, 80].map(|down| WheelTurn { gap, down });
    done(page.wheel(&turns)).await?;
    let scrolled = "new Promise((read) => {
        const look = () => (scrollY >= 200 ? read(document.body.dataset.wheel) : requestAnimationFrame(look));
        look();
    })";
    assert_eq!(reads(&page, scrolled).await?, json!("true 80"));
    Ok(())
}

#[tokio::test]
async fn a_site_that_the_app_forgets_keeps_no_cookie_and_the_others_keep_theirs() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("veil.html").await?;
    let set = "(() => {
        document.cookie = 'who=asha; max-age=3600; path=/';
        document.cookie = 'deep=1; max-age=3600; path=/veil.html';
        localStorage.setItem('seen', 'yes');
        return document.cookie;
    })()";
    assert_eq!(reads(&page, set).await?, json!("deep=1; who=asha"));
    let other = rig.site.url("veil.html").replace("127.0.0.1", "localhost");
    done(page.navigate(&other)).await?;
    reads(&page, "document.cookie = 'who=other; max-age=3600'").await?;
    let origin = rig.site.url("").trim_end_matches('/').to_owned();
    done(rig.blank().await?.forget(&origin)).await?;
    assert_eq!(reads(&page, "document.cookie").await?, json!("who=other"));
    done(page.navigate(&rig.site.url("veil.html"))).await?;
    let left = "document.cookie + (localStorage.getItem('seen') ?? '')";
    assert_eq!(reads(&page, left).await?, json!(""));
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

const NEXT: &str =
    "() => (document.body.dataset.other ? [] : [[document.querySelector('#next'), null]])";

#[tokio::test]
async fn a_click_asks_for_its_yes_with_the_mouse_on_the_node_and_a_no_presses_nothing() -> Outcome {
    const HEARS: &str = "globalThis.heard = []; for (const name of ['mouseover', 'mousedown'])
        document.querySelector('#next').addEventListener(name, () => heard.push(name))";
    let rig = Rig::start().await?;
    let page = rig.at("next.html").await?;
    let before = page.mark();
    reads(&page, HEARS).await?;
    let next = done(page.find("#next")).await?;
    let mut heard = Vec::new();
    let no = async {
        heard.push(page.read("[...heard]").await);
        false
    };
    let held_back = refused(page.click_if(&next, &path(), NEXT, no)).await?;
    assert_eq!(held_back, PageError::HeldBack);
    let yes = async {
        heard.push(page.read("[...heard]").await);
        true
    };
    done(page.click_if(&next, &path(), NEXT, yes)).await?;
    done(page.loaded_after(before)).await?;
    let on_the_node = Ok(json!(["mouseover"]));
    assert_eq!(heard, [on_the_node.clone(), on_the_node]);
    Ok(())
}

#[tokio::test]
async fn a_node_that_the_page_gave_away_after_the_yes_gets_no_press() -> Outcome {
    const HEARS: &str = "globalThis.heard = []; for (const name of ['mousedown', 'click'])
        document.querySelector('#next').addEventListener(name, () => heard.push(name))";
    const CHANGES: &str = "document.body.dataset.other = 'yes'";
    const CHANGES_UNDER_THE_PRESS: &str = "delete document.body.dataset.other;
        document.querySelector('#next').addEventListener('mousedown', () => (document.body.dataset.other = 'yes'))";
    let rig = Rig::start().await?;
    let page = rig.at("next.html").await?;
    let before = page.mark();
    reads(&page, HEARS).await?;
    let next = done(page.find("#next")).await?;
    let changes = async { page.read(CHANGES).await.is_ok() };
    let held_back = refused(page.click_if(&next, &path(), NEXT, changes)).await?;
    assert_eq!(held_back, PageError::HeldBack);
    assert_eq!(reads(&page, "heard").await?, json!([]));

    reads(&page, CHANGES_UNDER_THE_PRESS).await?;
    let stopped = refused(page.click_if(&next, &path(), NEXT, async { true })).await?;
    assert_eq!(stopped, PageError::ClickNotReceived);
    assert_eq!(reads(&page, "heard").await?, json!(["mousedown"]));

    done(page.click(&next, &path())).await?;
    done(page.loaded_after(before)).await?;
    Ok(())
}

#[tokio::test]
async fn a_press_that_lands_on_another_button_reaches_neither() -> Outcome {
    const TWO_BUTTONS: &str = "globalThis.heard = [];
        const next = document.querySelector('#next');
        const other = document.body.appendChild(document.createElement('button'));
        other.textContent = 'Other';
        other.style = 'position: fixed; left: -500px; top: 0';
        for (const node of [next, other])
            for (const name of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click'])
                node.addEventListener(name, () => heard.push(`${name} on ${node.textContent}`));
        globalThis.move = (left) => {
            next.style = `position: fixed; top: 0; left: ${left ? 300 : 0}px; width: 100px; height: 40px`;
            other.style = `position: fixed; top: 0; left: ${left ? 0 : 300}px; width: 100px; height: 40px`;
        };
        move(false)";
    const COMES_BACK: &str =
        "void addEventListener('pointerdown', () => move(false), { capture: true })";
    let rig = Rig::start().await?;
    let page = rig.at("next.html").await?;
    reads(&page, &format!("{{ {TWO_BUTTONS}; }}")).await?;
    let next = done(page.find("#next")).await?;
    for comes_back in [false, true] {
        if comes_back {
            reads(&page, &format!("move(false); {COMES_BACK}")).await?;
        }
        let moves = async { page.read("move(true)").await.is_ok() };
        let stopped = refused(page.click_if(&next, &path(), NEXT, moves)).await?;
        assert_eq!(stopped, PageError::ClickNotReceived, "{comes_back}");
        assert_eq!(reads(&page, "heard").await?, json!([]), "{comes_back}");
    }
    Ok(())
}

#[tokio::test]
async fn a_press_goes_through_what_stands_in_the_button_of_a_recorded_page() -> Outcome {
    const JOBVITE: &str = include_str!("../../../../fixtures/apply/jobvite-2-addresses.html");
    const WORKABLE: &str = include_str!("../../../../fixtures/apply/workable-hidden-required.html");
    const TEAMTAILOR: &str =
        include_str!("../../../../fixtures/apply/teamtailor-consent-boxes.html");
    const LINKEDIN: &str = include_str!("../../../../fixtures/linkedin/profile.html");
    let rig = Rig::start().await?;
    for (recorded, button, lands_on) in [
        (JOBVITE, "button[type=submit]", "SPAN"),
        (WORKABLE, "button[aria-haspopup=true]", "SPAN"),
        (TEAMTAILOR, ".iti__selected-country", "DIV"),
        (LINKEDIN, "[aria-label='Profile photo']", "IMG"),
    ] {
        let page = rig.at("next.html").await?;
        let draw = format!(
            "{{ document.open(); document.write({}); document.close();
                addEventListener('click', (click) => {{
                    click.preventDefault();
                    document.body.dataset.hit = click.target.tagName;
                }}); }}",
            json!(recorded)
        );
        reads(&page, &draw).await?;
        let node = done(page.find(button)).await?;
        let find = format!("() => [[document.querySelector({}), null]]", json!(button));
        let pressed = done(page.click_if(&node, &path(), &find, async { true })).await;
        pressed.map_err(|error| format!("{button}: {error}"))?;
        let hit = reads(&page, "document.body.dataset.hit").await?;
        assert_eq!(hit, json!(lands_on), "{button}");
    }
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
