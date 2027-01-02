//! What `applicant.save` keeps and what it refuses. The UI, Casey and these tests call the same action.

mod common;

use std::error::Error;

use common::start;
use findsyoujobs_core::dispatch::{ACTIONS, Dispatcher};
use findsyoujobs_core::error::ErrorCode;
use serde_json::{Value, json};

type Outcome = Result<(), Box<dyn Error>>;

/// The facts of a candidate who said nothing yet, with `more` in place of the same fields.
fn facts(more: &Value) -> Value {
    let mut facts = json!({
        "first_name": "",
        "last_name": "",
        "preferred_name": "",
        "email": "",
        "phone": "",
        "street": "",
        "city": "",
        "region": "",
        "postal_code": "",
        "country": "",
        "linkedin": "",
        "github": "",
        "website": "",
        "work_rights": [],
        "notice": null,
        "current_pay": null,
    });
    for (name, fact) in more.as_object().into_iter().flatten() {
        facts[name] = fact.clone();
    }
    facts
}

async fn kept(dispatcher: &Dispatcher) -> Result<Value, Box<dyn Error>> {
    let mut applicant = dispatcher.dispatch("applicant.get", json!({})).await?;
    Ok(applicant["facts"].take())
}

#[tokio::test]
async fn a_country_with_no_answer_yet_is_kept_with_no_answer() -> Outcome {
    let dispatcher = start(ACTIONS)?;
    let unsaid = facts(&json!({
        "work_rights": [
            { "country": "DE", "right": null },
            { "country": "IN", "right": "sponsorship_later" },
        ],
    }));
    dispatcher
        .dispatch("applicant.save", unsaid.clone())
        .await?;
    assert_eq!(kept(&dispatcher).await?, unsaid);
    Ok(())
}

/// Saves each `right` answer to `name`, then checks that each `wrong` one is refused with `code` and
/// leaves the kept answer as it was.
async fn takes_only(name: &str, code: ErrorCode, right: &[&str], wrong: &[&str]) -> Outcome {
    let dispatcher = start(ACTIONS)?;
    for text in ["", right[0]].iter().chain(right) {
        let said = facts(&json!({ name: text }));
        dispatcher
            .dispatch("applicant.save", said)
            .await
            .map_err(|error| format!("{name} {text:?}: {error}"))?;
        assert_eq!(kept(&dispatcher).await?[name], *text);
    }
    let before = kept(&dispatcher).await?;
    for text in wrong {
        let said = facts(&json!({ name: text, "city": "Pune" }));
        let saved = dispatcher.dispatch("applicant.save", said).await;
        let refused = saved.err().map(|error| error.code());
        assert_eq!(refused, Some(code), "{name} {text:?}");
        assert_eq!(kept(&dispatcher).await?, before, "{name} {text:?}");
    }
    Ok(())
}

#[tokio::test]
async fn an_email_that_no_mail_can_reach_is_refused_as_an_email() -> Outcome {
    let right = [
        "asha@example.com",
        "asha+jobs@mail.example.co.in",
        "o'brien@example.museum",
        "आशा@उदाहरण.भारत",
    ];
    let wrong = [
        "not an email",
        "asha",
        "asha@",
        "@example.com",
        "asha@example",
        "asha@example.",
        "asha@.com",
        "asha@example..com",
        "asha@work@example.com",
        "asha verma@example.com",
        "asha@example.com, asha@example.org",
    ];
    takes_only("email", ErrorCode::EmailInvalid, &right, &wrong).await
}

#[tokio::test]
async fn a_phone_that_no_country_has_is_refused_as_a_phone() -> Outcome {
    let right = [
        "+91 98765 43210",
        "+1 (716) 555-0143",
        "+49 30 901820 ext. 12345",
        "+44 20 7946 0958 x1234",
        "+683 4002",
        "+290 22222",
        "+86 138 0013 8000",
        "+55 11 91234-5678",
        "0171/5550143",
        "4002",
        "\u{202a}+91 98765\u{2011}43210\u{202c}",
        "+123456789012345",
    ];
    let wrong = [
        "12",
        "none",
        "+",
        "+91",
        "ext 12345",
        "asha2018@example.com",
        "+1234567890123456",
        "+91 98765 43210 / +91 98765 43211",
    ];
    takes_only("phone", ErrorCode::PhoneInvalid, &right, &wrong).await
}

#[tokio::test]
async fn a_link_that_opens_no_page_is_refused_as_a_link() -> Outcome {
    let right = [
        "https://www.linkedin.com/in/asha-verma",
        "http://asha.example",
        "https://in.linkedin.com/in/asha?trk=a#top",
        "https://\u{909}\u{926}\u{93e}\u{939}\u{930}\u{923}.\u{92d}\u{93e}\u{930}\u{924}/a",
    ];
    let wrong = [
        "my linkedin",
        "asha-verma",
        "https://",
        "https://linkedin",
        "https://my linkedin.com",
        "https://asha:secret@example.com",
        "mailto:asha@example.com",
        "asha@example.com",
        "javascript:alert(1)",
        "www.example.",
    ];
    for name in ["linkedin", "github", "website"] {
        takes_only(name, ErrorCode::NotAWebLink, &right, &wrong).await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_link_with_no_scheme_is_kept_with_one_so_a_form_takes_it() -> Outcome {
    let dispatcher = start(ACTIONS)?;
    let said =
        facts(&json!({ "linkedin": "linkedin.com/in/asha-verma", "github": " github.com/asha " }));
    let saved = dispatcher.dispatch("applicant.save", said).await?;
    assert_eq!(
        saved["facts"]["linkedin"],
        "https://linkedin.com/in/asha-verma"
    );
    assert_eq!(saved["facts"]["github"], "https://github.com/asha");
    Ok(())
}

#[tokio::test]
async fn a_notice_with_no_days_or_no_last_day_yet_is_kept_as_the_candidate_picked_it() -> Outcome {
    let dispatcher = start(ACTIONS)?;
    for notice in [
        json!({ "type": "working", "days": null }),
        json!({ "type": "working", "days": 0 }),
        json!({ "type": "working", "days": 730 }),
        json!({ "type": "serving", "last_day": null }),
        json!({ "type": "serving", "last_day": "2027-01-31" }),
    ] {
        let said = facts(&json!({ "notice": notice }));
        dispatcher.dispatch("applicant.save", said).await?;
        assert_eq!(kept(&dispatcher).await?["notice"], notice);
    }
    for wrong in [
        json!({ "type": "working", "days": 731 }),
        json!({ "type": "serving", "last_day": "" }),
        json!({ "type": "serving", "last_day": "soon" }),
    ] {
        let said = facts(&json!({ "notice": wrong }));
        let refused = dispatcher.dispatch("applicant.save", said).await;
        let code = refused.err().map(|error| error.code());
        assert_eq!(code, Some(ErrorCode::InvalidInput), "{wrong}");
    }
    Ok(())
}

#[tokio::test]
async fn r11_48_a_changed_fact_passes_the_same_checks_and_leaves_the_others() -> Outcome {
    let dispatcher = start(ACTIONS)?;
    let before = facts(&json!({
        "city": "Pune",
        "notice": { "type": "working", "days": 30 },
    }));
    dispatcher
        .dispatch("applicant.save", before.clone())
        .await?;
    for (wrong, code) in [
        (
            json!({ "notice": { "type": "working", "days": 9_999 } }),
            ErrorCode::InvalidInput,
        ),
        (json!({ "notice": "60 days" }), ErrorCode::InvalidInput),
        (json!({ "shoe_size": "42" }), ErrorCode::InvalidInput),
        (json!({ "phone": "12" }), ErrorCode::PhoneInvalid),
    ] {
        let change = json!({ "facts": wrong });
        let refused = dispatcher.dispatch("applicant.change", change).await.err();
        assert_eq!(refused.map(|error| error.code()), Some(code), "{wrong}");
        assert_eq!(kept(&dispatcher).await?, before, "{wrong}");
    }
    let change = json!({ "facts": { "notice": { "type": "working", "days": 60 } } });
    dispatcher.dispatch("applicant.change", change).await?;
    let after = facts(&json!({
        "city": "Pune",
        "notice": { "type": "working", "days": 60 },
    }));
    assert_eq!(kept(&dispatcher).await?, after);
    Ok(())
}
