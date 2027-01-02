use findsyoujobs_cdp::page::{Answered, PageError, Sent};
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

/// The page gives up its first request, and then sends the second one.
#[tokio::test]
async fn a_page_names_each_request_with_data_that_it_sent_after_a_file_went_in() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    let none = done(page.answered()).await?;
    assert_eq!(
        (none.requests, none.last),
        (0, None),
        "the app did not listen"
    );
    let sends = "document.getElementById('one-file').addEventListener('change', async () => {
        await fetch('/fields.html');
        globalThis.request = new AbortController();
        const post = (signal) => fetch('/never', { method: 'POST', body: 'a resume', signal });
        await post(request.signal).catch(String);
        post();
    })";
    reads(&page, sends).await?;
    let file = rig.profile.folder.join("resume.pdf");
    std::fs::write(&file, "a resume")?;
    let one = done(page.find("#one-file")).await?;
    done(page.upload(&one, &[file])).await?;
    done(page.sends_after(none)).await?;
    assert!(page.uploads(), "a request to the page's own site runs");
    reads(&page, "request.abort()").await?;
    let first = Sent {
        requests: 1,
        ..none
    };
    done(page.sends_after(first)).await?;
    assert!(page.uploads(), "the page tries again");
    done(page.listen(Some(&one))).await?;
    let sent = done(page.answered()).await?;
    assert_eq!(
        (sent.requests, sent.has_failed),
        (0, false),
        "it heard of older ones"
    );
    Ok(())
}

/// The page sends data to 2 addresses while the app fills it, and to those and a third once the app listens.
#[tokio::test]
async fn r11_16_a_page_sends_news_to_an_address_that_it_did_not_use_before() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    let one = done(page.find("#one-file")).await?;
    let posts = |to: &str| format!("fetch('{to}', {{ method: 'POST', body: '1' }}).then(String)");
    done(page.learn(Some(&one))).await?;
    for to in ["/fields.html", "/fields.html?op=a"] {
        reads(&page, &posts(to)).await?;
    }
    assert_eq!(done(page.answered()).await?.last, None, "it only learns");
    done(page.listen(Some(&one))).await?;
    for (to, news) in [
        ("/fields.html", 0),
        ("/fields.html?op=a", 0),
        ("/fields.html?op=b", 1),
    ] {
        reads(&page, &posts(to)).await?;
        assert_eq!(page.news(), news, "{to}");
    }
    done(page.learn(Some(&one))).await?;
    reads(&page, &posts("/fields.html?op=c")).await?;
    done(page.listen(Some(&one))).await?;
    assert_eq!((page.news(), page.requests()), (1, 0));
    done(page.learn(Some(&one))).await?;
    done(page.take_control()).await?;
    reads(&page, &posts("/fields.html?op=d")).await?;
    assert_eq!(page.news(), 2, "the candidate has the page");
    Ok(())
}

/// A worker that the page has before the app listens, and one that it starts later. Then the page opens a tab.
#[tokio::test]
async fn r11_16_a_page_answers_for_its_workers_and_for_the_tabs_it_opens() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("fields.html").await?;
    let starts = r#"globalThis.sends = () => {
        const script = 'onmessage = async ({ data }) => postMessage((await fetch(data, { method: "POST", body: "1" })).status)';
        const worker = new Worker(URL.createObjectURL(new Blob([script])));
        return () => new Promise((done) => {
            worker.onmessage = ({ data }) => done(data);
            worker.postMessage(`${location.origin}/fields.html`);
        });
    }; globalThis.early = sends(); early()"#;
    let status = reads(&page, starts).await?;
    let one = done(page.find("#one-file")).await?;
    for worker in ["early()", "sends()()"] {
        done(page.listen(Some(&one))).await?;
        assert_eq!(page.answers(), Answered::NoRequest);
        assert_eq!(reads(&page, worker).await?, status);
        done(page.answered()).await?;
        assert_eq!(json!(page.statuses()), json!([status]), "{worker}");
    }
    done(page.listen(Some(&one))).await?;
    let opens = r#"document.body.insertAdjacentHTML('afterbegin', '<button id=opens onclick="window.open(location)">Open</button>')"#;
    reads(&page, opens).await?;
    crate::rig::click(&page, "#opens").await?;
    done(page.opened()).await?;
    assert_eq!(page.answers(), Answered::Unclear);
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
