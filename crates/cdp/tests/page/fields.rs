use findsyoujobs_cdp::page::PageError;
use serde_json::json;

use crate::rig::{Outcome, Rig, done, path, reads, refused, typed};

const EVENTS: &str = "document.getElementById('events').textContent";

#[tokio::test]
async fn text_of_every_kind_replaces_what_the_field_held() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("apply.html").await?;
    let marks = "Zoë 🚀 #1. (a;b) \"c\" <d> {e}|~ 100%";
    let cases = [
        ("#name", marks),
        ("#phone", "+1 555-0123"),
        ("#why", "First line\nsecond line"),
        ("#phone", ""),
    ];
    for (field, text) in cases {
        let field = done(page.find(field)).await?;
        assert_eq!(done(page.type_text(&field, &typed(text))).await?, text);
    }
    let message = done(page.navigate(&rig.site.url("fields.html"))).await;
    message?;
    let editable = done(page.find("#editable")).await?;
    let read = done(page.type_text(&editable, &typed("new text"))).await?;
    assert_eq!(read, "new text");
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
async fn an_option_is_found_among_others_that_start_the_same() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("apply.html").await?;
    let country = done(page.find("#country")).await?;
    for (label, value) in [("United States", "US"), ("India", "IN")] {
        done(page.select_option(&country, label)).await?;
        assert_eq!(done(page.value_of(&country)).await?, Some(value.into()));
    }
    Ok(())
}

#[tokio::test]
async fn a_choice_is_turned_on_and_off_and_one_that_does_not_turn_is_named() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("apply.html").await?;
    for (field, on) in [
        ("#visa-yes", true),
        ("#visa-no", true),
        ("#visa-no", true),
        ("#terms", true),
        ("#terms", false),
    ] {
        let node = done(page.find(field)).await?;
        done(page.set_checked(&node, on, &path())).await?;
        let checked = format!("document.querySelector('{field}').checked");
        assert_eq!(reads(&page, &checked).await?, json!(on), "{field}");
    }
    done(page.navigate(&rig.site.url("fields.html"))).await?;
    let switch = done(page.find("#switch")).await?;
    done(page.set_checked(&switch, true, &path())).await?;
    let stuck = done(page.find("#stuck")).await?;
    let stuck = refused(page.set_checked(&stuck, true, &path())).await?;
    assert_eq!(stuck.code(), "value_changed", "{stuck}");
    let editable = done(page.find("#editable")).await?;
    let text = refused(page.set_checked(&editable, true, &path())).await?;
    assert_eq!(text.code(), "wrong_field", "{text}");
    Ok(())
}

#[tokio::test]
async fn a_file_goes_in_a_hidden_input_and_a_missing_one_goes_nowhere() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("apply.html").await?;
    let file = rig.profile.folder.join("resume.pdf");
    std::fs::write(&file, "a resume")?;
    let resume = done(page.find("#resume")).await?;
    let missing = file.with_file_name("no-such-resume.pdf");
    for path in [missing, "resume.pdf".into(), rig.profile.folder.clone()] {
        let refusal = refused(page.upload(&resume, &[path])).await?;
        assert_eq!(refusal.code(), "file_missing", "{refusal}");
    }
    let count = "document.getElementById('resume').files.length";
    assert_eq!(reads(&page, count).await?, json!(0));
    done(page.upload(&resume, std::slice::from_ref(&file))).await?;
    done(page.upload(&resume, std::slice::from_ref(&file))).await?;
    let attached = "document.getElementById('attached').textContent";
    assert_eq!(reads(&page, attached).await?, json!("resume.pdf"));
    done(page.navigate(&rig.site.url("fields.html"))).await?;
    let forgetful = done(page.find("#forgetful")).await?;
    done(page.upload(&forgetful, std::slice::from_ref(&file))).await?;
    assert_eq!(reads(&page, EVENTS).await?, json!("resume.pdf"));
    let one = done(page.find("#one-file")).await?;
    let two = refused(page.upload(&one, &[file.clone(), file])).await?;
    assert_eq!(two.code(), "wrong_field", "{two}");
    Ok(())
}

#[tokio::test]
async fn a_page_that_asks_for_a_file_opens_no_dialog_of_the_computer() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("apply.html").await?;
    crate::rig::click(&page, "#choose-file").await?;
    assert_eq!(
        reads(&page, "document.title.slice(0, 5)").await?,
        json!("Apply")
    );
    Ok(())
}
