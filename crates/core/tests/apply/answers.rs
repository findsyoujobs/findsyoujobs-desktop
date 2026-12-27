//! What the app does with the candidate's answers: it goes on by itself after the last one, and it
//! asks again, with the form's words, when the form does not take one.

use std::sync::atomic::{AtomicUsize, Ordering};

use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_store::applications::{Stage, change_stage};
use findsyoujobs_store::ops::RequestedBy;
use serde_json::{Value, json};

use super::model::streamed;
use super::{App, NOW, Outcome, answers};

pub fn labels(form: &Value) -> Vec<String> {
    let questions = form["questions"].as_array().into_iter().flatten();
    let labels = questions.filter_map(|one| Some(one["label"].as_str()?.to_owned()));
    labels.collect()
}

pub async fn answer(app: &App, question: &Value, words: &str) -> Outcome {
    let told = json!({ "key": question["key"], "answer": words });
    app.call("applicant.answer", told).await?;
    Ok(())
}

/// What the candidate says to `question`: no to a visa, or else the first option, or a text.
fn said(question: &Value) -> &str {
    let label = question["label"].as_str().unwrap_or_default();
    match label.contains("sponsorship") {
        true => "No",
        false => question["options"][0].as_str().unwrap_or("2027"),
    }
}

#[tokio::test]
async fn the_questions_keep_their_order_through_every_answer_and_the_last_one_sends_the_form()
-> Outcome {
    let app = App::untold().await?;
    let resume = json!({ "markdown": super::RESUME.replace(" | +91 98765 43210", ""),
        "source_format": "typed", "source_filename": null });
    app.call("resume.save", resume).await?;
    let id = app.application("greenhouse", "unknown").await?;
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "waiting_for_user", "{form:#}");
    let order = labels(&form);
    assert!(order.len() >= 8, "{order:?}");
    let questions = form["questions"].as_array().ok_or("no questions")?;
    for (at, question) in questions.iter().enumerate() {
        let before = app.form(&id).await?;
        assert_eq!(before["going"], Value::Null, "{at} answers are enough");
        assert_eq!(before["runs"].as_array().map(Vec::len), Some(1));
        assert_eq!(labels(&before), order);
        assert_eq!(before["questions"][at]["answer"], Value::Null);
        answer(&app, question, said(question)).await?;
    }
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"].as_array().map(Vec::len), Some(2));
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    assert_eq!(app.sent()?.value("question_12"), Some("2027"));
    app.close_chrome().await
}

#[tokio::test]
async fn an_answer_the_form_refuses_is_asked_again_with_the_words_of_the_form() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "licence").await?;
    let form = app.applied(&id).await?;
    let question = &form["questions"][0];
    assert_eq!(question["refused"], Value::Null);
    answer(&app, question, "none").await?;
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "waiting_for_user", "{form:#}");
    assert_eq!(form["runs"][0]["code"], "needs_answer");
    assert_eq!(app.ats.sent().len(), 0);
    let question = &form["questions"][0];
    assert_eq!(question["answer"], "none", "only the candidate changes it");
    assert_eq!(question["is_open"], true);
    let refused = json!({ "answer": "none", "error": "Enter it as MH12 0001." });
    assert_eq!(question["refused"], refused);
    answer(&app, question, "MH12 0001").await?;
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    assert_eq!(app.sent()?.value("question_12"), Some("MH12 0001"));
    app.close_chrome().await
}

#[tokio::test]
async fn a_fact_the_form_refuses_becomes_a_question_and_a_second_refusal_is_no_dead_end() -> Outcome
{
    for (system, label) in [("greenhouse", "Phone"), ("workday", "Phone Number")] {
        let app = App::ready().await?;
        let id = app.application(system, "refused").await?;
        let mut form = app.applied(&id).await?;
        for phone in ["98765 00000", "98765 11111"] {
            assert_eq!(form["runs"][0]["status"], "waiting_for_user", "{form:#}");
            assert_eq!(labels(&form), [label]);
            let refused = &form["questions"][0]["refused"];
            assert_ne!(refused["answer"], phone);
            let error = refused["error"].as_str().unwrap_or_default();
            assert!(error.contains("Enter a valid phone number."), "{form:#}");
            answer(&app, &form["questions"][0], phone).await?;
            form = app.ended(&id).await?;
            assert_eq!(form["questions"][0]["refused"]["answer"], phone);
        }
        assert_eq!(app.ats.sent().len(), 0);
        app.close_chrome().await?;
    }
    Ok(())
}

#[tokio::test]
async fn when_the_form_refuses_every_try_of_the_model_the_candidate_says_it() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "stubborn").await?;
    let tries = AtomicUsize::new(0);
    app.llm.otherwise(move |received| {
        let said = answers(received);
        let at = tries.fetch_add(1, Ordering::Relaxed);
        let team = format!(
            "\"answer\":\"{} team\"",
            ["Payments", "Ledger", "Platform", "Search"][at.min(3)]
        );
        let said = said.replace("\"answer\":\"The team that runs Kafka.\"", &team);
        streamed(&said.replace("\"answer\":\"Kafka\"", &team))
    });
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "waiting_for_user", "{form:#}");
    assert_eq!(labels(&form), ["Which team do you want to join?"]);
    let refused = json!({ "answer": "Platform team", "error": "We have no Platform team." });
    assert_eq!(form["questions"][0]["refused"], refused);
    answer(&app, &form["questions"][0], "The data team").await?;
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    app.close_chrome().await
}

#[tokio::test]
async fn an_answer_that_the_form_does_not_offer_is_asked_again_and_named() -> Outcome {
    let app = App::ready().await?;
    let label = "Do you have 8+ years of experience with Kafka?";
    app.tell(label, "Almost").await?;
    let id = app.application("greenhouse", "plain").await?;
    let form = app.applied(&id).await?;
    assert_eq!(labels(&form), [label], "{form:#}");
    let question = &form["questions"][0];
    assert_eq!(question["options"], json!(["Yes", "No"]));
    assert_eq!(
        question["refused"],
        json!({ "answer": "Almost", "error": "" })
    );
    answer(&app, question, "No").await?;
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    app.close_chrome().await
}

#[tokio::test]
async fn one_answer_moves_every_application_that_waits_for_it_and_no_other() -> Outcome {
    let app = App::ready().await?;
    let mut waiting = Vec::new();
    for (system, scenario) in [
        ("greenhouse", "licence"),
        ("greenhouse", "unknown"),
        ("lever", "unknown"),
    ] {
        let id = app.application(system, scenario).await?;
        let form = app.applied(&id).await?;
        assert_eq!(form["runs"][0]["status"], "waiting_for_user", "{form:#}");
        waiting.push((id, form));
    }
    answer(&app, &waiting[0].1["questions"][0], "MH12 0001").await?;
    for (id, _) in &waiting[..2] {
        let form = app.ended(id).await?;
        assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    }
    let (id, asked) = &waiting[2];
    let still = app.form(id).await?;
    assert_eq!(still["runs"].as_array().map(Vec::len), Some(1));
    assert_eq!(still["going"], Value::Null);
    for (stage, refused) in [
        (Stage::Rejected, "application_rejected"),
        (Stage::Applied, "already_sent"),
    ] {
        let id = id.clone();
        let away = id.clone();
        let move_away = move |db: &_| change_stage(db, &away, stage, RequestedBy::User, NOW);
        app.ctx.store.write(move_away).await?;
        answer(&app, &asked["questions"][0], "Z1234567").await?;
        let still = app.form(&id).await?;
        assert_eq!(still["refused"], refused);
        assert_eq!(still["runs"].as_array().map(Vec::len), Some(1));
        assert_eq!(still["going"], Value::Null);
    }
    let nothing = json!({ "key": "nobody asked", "answer": "x" });
    let refused = app.call("applicant.answer", nothing).await;
    assert_eq!(
        refused.map_err(|error| error.code()),
        Err(ErrorCode::UnknownQuestion)
    );
    app.close_chrome().await
}
