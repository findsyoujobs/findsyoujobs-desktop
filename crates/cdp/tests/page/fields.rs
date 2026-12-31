use findsyoujobs_cdp::page::PageError;
use serde_json::json;

use crate::rig::{Outcome, Rig, done, path, reads, refused, typed};
use crate::waits::{Failure, MINUTE, within};

const EVENTS: &str = "document.getElementById('events').textContent";

#[tokio::test]
async fn text_of_every_kind_replaces_what_the_field_held() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("enable.html").await?;
    let name = done(page.find("#name")).await?;
    let marks = "Zoë 🚀 #1. (a;b) \"c\" <d> {e}|~ 100%";
    for text in [marks, "+1 555-0123", ""] {
        assert_eq!(done(page.type_text(&name, &typed(text))).await?, text);
    }
    done(page.navigate(&rig.site.url("fields.html"))).await?;
    let editable = done(page.find("#editable")).await?;
    for text in ["new text", "First line\nsecond line"] {
        assert_eq!(done(page.type_text(&editable, &typed(text))).await?, text);
    }
    Ok(())
}

#[tokio::test]
async fn a_field_that_cannot_hold_the_text_is_named() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    let cases = [
        ("#read-only", "x", PageError::TargetDisabled),
        ("#off", "x", PageError::TargetDisabled),
        ("#number", "1\n2", PageError::LineBreakRefused),
        (
            "#short",
            "four",
            PageError::ValueChanged { read: "fou".into() },
        ),
        (
            "#stuck",
            "x",
            PageError::WrongField {
                wanted: "a field to type in",
                found: "input checkbox".into(),
            },
        ),
    ];
    for (field, text, failure) in cases {
        let field = done(page.find(field)).await?;
        assert_eq!(
            refused(page.type_text(&field, &typed(text))).await?,
            failure
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_select_takes_an_option_by_its_label_and_the_page_hears_it_once() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    let numbers = done(page.find("#numbers")).await?;
    for label in ["7", "7", "Ötzi", "5"] {
        done(page.select_option(&numbers, label)).await?;
    }
    assert_eq!(
        reads(&page, EVENTS).await?,
        json!("7 true;Ötzi true;5 true;")
    );
    let off = refused(page.select_option(&numbers, "6")).await?;
    let missing = PageError::OptionMissing {
        label: "6".into(),
        offered: vec!["5".into(), "7".into(), "Ötzi".into()],
    };
    assert_eq!(off, missing);
    let single = done(page.find("#single")).await?;
    done(page.select_option(&single, "Only")).await?;
    let undo = done(page.find("#undo")).await?;
    let undone = refused(page.select_option(&undo, "Second")).await?;
    assert_eq!(
        undone,
        PageError::ValueChanged {
            read: "First".into()
        }
    );
    let many = done(page.find("#many")).await?;
    let many = refused(page.select_option(&many, "One")).await?;
    assert_eq!(many.code(), "wrong_field", "{many}");
    let pressed = refused(page.click(&numbers, &path())).await?;
    assert_eq!(pressed.code(), "wrong_field", "{pressed}");
    Ok(())
}

#[tokio::test]
async fn a_choice_is_turned_on_and_off_and_one_that_does_not_turn_is_named() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    let switch = done(page.find("#switch")).await?;
    let checked = "document.getElementById('switch').ariaChecked";
    for on in [true, true, false] {
        done(page.set_checked(&switch, on, &path())).await?;
        assert_eq!(reads(&page, checked).await?, json!(on.to_string()));
    }
    let stuck = done(page.find("#stuck")).await?;
    let stuck = refused(page.set_checked(&stuck, true, &path())).await?;
    assert_eq!(stuck.code(), "value_changed", "{stuck}");
    let editable = done(page.find("#editable")).await?;
    let text = refused(page.set_checked(&editable, true, &path())).await?;
    assert_eq!(text.code(), "wrong_field", "{text}");
    Ok(())
}

#[tokio::test]
async fn a_file_goes_in_a_file_input_and_a_missing_one_goes_nowhere() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    let file = rig.profile.folder.join("resume.pdf");
    std::fs::write(&file, "a resume")?;
    let one = done(page.find("#one-file")).await?;
    let missing = file.with_file_name("no-such-resume.pdf");
    for path in [missing, "resume.pdf".into(), rig.profile.folder.clone()] {
        let refusal = refused(page.upload(&one, &[path])).await?;
        assert_eq!(refusal.code(), "file_missing", "{refusal}");
    }
    let held = "[...document.getElementById('one-file').files].map((file) => file.name)";
    assert_eq!(reads(&page, held).await?, json!([]));
    done(page.upload(&one, std::slice::from_ref(&file))).await?;
    done(page.upload(&one, std::slice::from_ref(&file))).await?;
    assert_eq!(reads(&page, held).await?, json!(["resume.pdf"]));
    let forgetful = done(page.find("#forgetful")).await?;
    done(page.upload(&forgetful, std::slice::from_ref(&file))).await?;
    assert_eq!(reads(&page, EVENTS).await?, json!("resume.pdf"));
    let two = refused(page.upload(&one, &[file.clone(), file])).await?;
    assert_eq!(two.code(), "wrong_field", "{two}");
    Ok(())
}

/// Ashby's form sends a file in 3 requests, each after the answer to the one before. This page starts each
/// next one in a task of its own, and works for 200 ms before it. Each request stays open until the page has
/// answered 2 whole surveys, so a wait that ends between 2 requests ends before the last one.
#[tokio::test]
async fn a_page_has_sent_a_file_once_the_last_request_of_the_upload_has_ended() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    done(page.sent()).await?;
    let sends = "const { port1, port2 } = new MessageChannel();
    document.getElementById('one-file').addEventListener('change', async () => {
        for (let step = 0; step < 3; step += 1) {
            globalThis.request = new AbortController();
            await fetch('/never', { signal: request.signal }).catch(String);
            await new Promise((next) => { port1.onmessage = next; port2.postMessage(0); });
            for (const end = performance.now() + 200; performance.now() < end;);
        }
    })";
    reads(&page, sends).await?;
    let file = rig.profile.folder.join("resume.pdf");
    std::fs::write(&file, "a resume")?;
    let one = done(page.find("#one-file")).await?;
    done(page.upload(&one, &[file])).await?;
    let ends = async {
        for step in 1..=3 {
            let mut held = rig.site.held.subscribe();
            within(MINUTE, held.wait_for(|held| *held == step)).await??;
            for _ in 0..2 {
                done(page.survey::<()>("() => []")).await?;
            }
            reads(&page, "request.abort()").await?;
        }
        Outcome::Ok(())
    };
    let sent = async {
        done(page.sent()).await?;
        Ok::<_, Failure>(*rig.site.held.borrow())
    };
    let (sent, ended) = tokio::join!(sent, ends);
    ended?;
    assert_eq!(sent?, 3, "the wait ended before the last request");
    Ok(())
}

#[tokio::test]
async fn a_page_that_asks_for_a_file_opens_no_dialog_of_the_computer() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    crate::rig::click(&page, "#one-file").await?;
    assert_eq!(reads(&page, "document.title").await?, json!("fields"));
    Ok(())
}
