use findsyoujobs_cdp::page::PageError;
use serde_json::json;

use crate::rig::{Outcome, Rig, done, path, reads, refused, typed};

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

#[tokio::test]
async fn a_page_that_asks_for_a_file_opens_no_dialog_of_the_computer() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    crate::rig::click(&page, "#one-file").await?;
    assert_eq!(reads(&page, "document.title").await?, json!("fields"));
    Ok(())
}

const EDITABLE: &str = "() => {
    const own = document.querySelector('#editable');
    return own && !document.body.dataset.other ? [[own, null]] : [];
}";

#[tokio::test]
async fn a_key_goes_only_into_the_node_that_the_script_still_gives() -> Outcome {
    const BOXES: &str = "const own = document.querySelector('#editable');
        own.textContent = '';
        const other = document.body.appendChild(document.createElement('div'));
        other.id = 'other';
        other.contentEditable = true;
        const frame = document.body.appendChild(document.createElement('iframe'));
        const framed = frame.contentDocument.body;
        framed.contentEditable = true;
        globalThis.held = () => [own, other, framed].map((box) => box.innerText);
        const gives_another = () => (document.body.dataset.other = 'yes');
        const after = (letters, change) =>
            own.addEventListener('input', () => own.innerText.length === letters && change());
        const at = (letter, change) =>
            own.addEventListener('keydown', ({ key }) => key === letter && change());
        const during = (event, letter, change) =>
            own.addEventListener(event, ({ key, data }) => (key ?? data) === letter && change());
        const gives_another_during = (letter) => {
            addEventListener('keydown', ({ key }) => key === letter && gives_another(), true);
            addEventListener('keyup', () => delete document.body.dataset.other, true);
        };";
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    for (change, held) in [
        ("after(3, () => other.focus())", "abc"),
        ("after(3, () => framed.focus())", "abc"),
        ("after(3, () => own.blur())", "abc"),
        ("after(3, gives_another)", "abc"),
        ("after(3, () => { own.remove(); other.focus(); })", "abc"),
        ("at('d', () => other.focus())", "abc"),
        ("at('d', gives_another)", "abc"),
        ("during('keypress', 'd', () => other.focus())", "abc"),
        ("during('beforeinput', 'd', () => other.focus())", "abc"),
        ("during('keypress', 'd', () => framed.focus())", "abc"),
        ("during('beforeinput', 'd', () => own.blur())", "abc"),
        ("during('beforeinput', 'é', () => other.focus())", "abcd"),
        ("gives_another_during('d')", "abc"),
        ("after(4, () => other.focus())", "abcd"),
        ("after(5, gives_another)", "abcdé"),
    ] {
        done(page.navigate(&rig.site.url("fields.html"))).await?;
        reads(&page, &format!("{{ {BOXES} {change}; }}")).await?;
        let editable = done(page.find("#editable")).await?;
        let plan = typed("abcdéf🚀gh").staying();
        let stopped = refused(page.type_if(&editable, &plan, EDITABLE)).await?;
        assert_eq!(stopped, PageError::HeldBack, "{change}");
        let now = reads(&page, "held()").await?;
        assert_eq!(now, json!([held, "", ""]), "{change}");
        let other = done(page.find("#other")).await?;
        assert_eq!(done(page.type_text(&other, &typed("free"))).await?, "free");
    }
    Ok(())
}

#[tokio::test]
async fn a_field_that_has_the_keyboard_between_2_looks_gets_no_letter() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    for (takes, gives_back) in [
        ("keydown", "keypress"),
        ("keypress", "beforeinput"),
        ("beforeinput", "textInput"),
    ] {
        done(page.navigate(&rig.site.url("fields.html"))).await?;
        let borrow = format!(
            "{{ const own = document.querySelector('#editable');
                own.textContent = '';
                const other = document.body.appendChild(document.createElement('div'));
                other.id = 'other';
                other.contentEditable = true;
                own.addEventListener('{takes}', () => other.focus());
                addEventListener('{gives_back}', () => own.focus(), true); }}"
        );
        reads(&page, &borrow).await?;
        let editable = done(page.find("#editable")).await?;
        let text = typed("aaa").staying();
        let typing = page.type_if(&editable, &text, EDITABLE);
        assert_eq!(done(typing).await?, "aaa", "{takes}");
        let other = reads(&page, "document.querySelector('#other').innerText").await?;
        assert_eq!(other, json!(""), "{takes}");
    }
    Ok(())
}

#[tokio::test]
async fn a_text_goes_whole_into_a_node_that_the_script_gives_to_the_end() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    let editable = done(page.find("#editable")).await?;
    let (text, other) = ("Zoë 🚀 #1. (a;b)", "another text");
    let plan = typed(text).staying();
    assert_eq!(done(page.type_if(&editable, &plan, EDITABLE)).await?, text);
    reads(&page, "document.body.dataset.other = 'yes'").await?;
    let plan = typed(other).staying();
    let held_back = refused(page.type_if(&editable, &plan, EDITABLE)).await?;
    assert_eq!(held_back, PageError::HeldBack);
    let holds = "document.querySelector('#editable').innerText";
    assert_eq!(reads(&page, holds).await?, json!(text));
    Ok(())
}
