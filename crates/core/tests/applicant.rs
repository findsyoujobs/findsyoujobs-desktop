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
