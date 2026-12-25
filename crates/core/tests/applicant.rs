//! What `applicant.save` keeps and what it refuses. The UI, Casey and these tests call the same action.

mod common;

use std::error::Error;

use common::start;
use findsyoujobs_core::dispatch::{ACTIONS, Dispatcher};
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
