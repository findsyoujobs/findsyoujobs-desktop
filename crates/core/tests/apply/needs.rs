//! What the board says that an application needs, after a real run on each kind of page that stops
//! the app.

use std::collections::HashSet;
use std::time::Duration;

use serde_json::{Value, json};

use super::{App, Outcome, soon};

const PAST_THE_DEADLINE: Duration = Duration::from_secs(61);

async fn card(app: &App, id: &str) -> Outcome<Value> {
    let listed = app.call("applications.list", json!({})).await?;
    let mut cards = listed["applications"]
        .as_array()
        .ok_or("no list")?
        .iter()
        .cloned();
    cards
        .find(|card| card["id"] == id)
        .ok_or_else(|| "no card".into())
}

async fn answer_all(app: &App, answer: &str) -> Outcome {
    let applicant = app.call("applicant.get", json!({})).await?;
    let questions = applicant["questions"].as_array().ok_or("no questions")?;
    for question in questions.iter().filter(|one| one["answer"].is_null()) {
        let told = json!({ "key": question["key"], "answer": answer });
        app.call("applicant.answer", told).await?;
    }
    Ok(())
}

#[tokio::test]
async fn each_kind_of_stop_has_its_own_name_on_the_board_and_in_the_history() -> Outcome {
    let app = App::ready().await?;
    let mut shown = HashSet::new();
    for (scenario, form, open, status, code) in [
        (
            "unknown",
            "questions",
            1,
            "waiting_for_user",
            "needs_answer",
        ),
        ("captcha", "captcha", 0, "blocked", "captcha_shown"),
        ("code", "email_code", 0, "blocked", "email_code_needed"),
        ("account", "account", 0, "blocked", "account_needed"),
        (
            "silent",
            "unconfirmed",
            0,
            "unconfirmed",
            "submit_unconfirmed",
        ),
        ("spam", "not_sent", 0, "not_submitted", "submit_refused"),
        ("closed", "closed", 0, "failed", "posting_closed"),
    ] {
        let id = app.application("greenhouse", scenario).await?;
        assert_eq!(card(&app, &id).await?["form"], Value::Null, "{scenario}");
        if scenario == "silent" {
            let came = app.ats.sent().len() + 1;
            app.sending(&id).await?;
            soon(&app.seam, async { Ok(app.ats.until_sent(came).await?) }).await??;
            app.seam.run(PAST_THE_DEADLINE);
            app.ended(&id).await?;
        } else {
            app.applied(&id).await?;
        }
        let card = card(&app, &id).await?;
        assert_eq!(card["form"], form, "{scenario}");
        assert_eq!(card["open_questions"], open, "{scenario}");
        let application = app.call("applications.get", json!({ "id": id })).await?;
        let last = &application["history"][0];
        assert_eq!(last["kind"], "form_tried", "{scenario}: {application:#}");
        assert_eq!(last["form"]["status"], status, "{scenario}");
        assert_eq!(last["form"]["code"], code, "{scenario}");
        shown.insert(form);
    }
    assert_eq!(shown.len(), 7);
    app.close_chrome().await
}

#[tokio::test]
async fn a_form_that_stopped_and_then_went_out_needs_nothing_and_its_history_keeps_both() -> Outcome
{
    let app = App::ready().await?;
    let id = app.application("greenhouse", "unknown").await?;
    app.applied(&id).await?;
    assert_eq!(card(&app, &id).await?["form"], "questions");
    answer_all(&app, "MH12 0001").await?;
    let answered = card(&app, &id).await?;
    assert_eq!(answered["form"], "answered");
    assert_eq!(answered["open_questions"], 0);
    app.applied(&id).await?;
    let sent = card(&app, &id).await?;
    assert_eq!(sent["form"], Value::Null);
    assert_eq!(sent["stage"], "applied");
    let application = app.call("applications.get", json!({ "id": id })).await?;
    let history = application["history"].as_array().ok_or("no history")?;
    let tries: Vec<_> = history.iter().map(|event| &event["form"]).collect();
    let said = |at: usize| (tries[at]["status"].clone(), tries[at]["evidence"].clone());
    assert_eq!(history[0]["to_stage"], "applied", "{history:#?}");
    assert_eq!(
        said(1),
        (json!("submitted"), json!("Thank you for applying."))
    );
    assert_eq!(said(2), (json!("waiting_for_user"), json!("")));
    app.close_chrome().await
}
