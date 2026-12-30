use std::time::Duration;

use findsyoujobs_core::browser::Host;
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_fake_llm::Reply;
use findsyoujobs_store::jobs;
use serde_json::{Value, json};

use crate::model::{connect_to, streamed, streamed_after};
use crate::{App, BOARD, GOOD, NOW, Outcome, POSTING, RESUME, code, messages};

const TAILORED: &str = "\
# Asha Verma
asha@example.com | +91 98765 43210 | Pune, India

## Summary

Backend engineer with 6 years in payments. Built ledgers that settle 4M transfers a day.

## Skills

- **Data:** Kafka, Postgres, Redis

## Experience

**Senior engineer, Brightwater, 2021 - Present**

- Moved 40 services to Kafka with no lost message
- Cut the nightly run from 6 h to 40 min

**Engineer, Harbour Bank, 2018 - 2021**

- Wrote the refunds service in Go

## Education

B.Tech Computer Science, COEP, 2018
";

#[tokio::test]
async fn apply_now_starts_an_application_with_a_resume_that_is_there_after_a_restart() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, resume) = app.written().await?;
    let document = &resume["document"];
    assert_eq!(document["markdown"], TAILORED);
    assert_eq!(document["notes"], json!(["Kafka leads."]));
    assert_eq!(document["model"], "a-model-2026");
    assert_eq!(document["cost_usd"], 0.0004);
    assert_eq!(document["created_at"], NOW);
    assert_eq!(document["is_out_of_date"], false);
    assert_eq!(
        document["changes"],
        json!({
            "added": [],
            "moved_up": ["Skills", "Moved 40 services to Kafka with no lost message"],
            "shortened": [
                { "before": "**Data:** Redis, PostgreSQL, Kafka", "after": "**Data:** Kafka, Postgres, Redis" },
            ],
            "left_out": ["Reported to the CTO"],
        })
    );
    let html = document["html"].as_str().ok_or("no html")?;
    assert!(
        html.starts_with("<h1 dir=\"auto\">Asha Verma</h1>"),
        "{html}"
    );

    let application = app.call("applications.get", json!({ "id": id })).await?;
    let card = &application["card"];
    assert_eq!(card["stage"], "queued");
    assert_eq!(card["origin"], "discovered");
    assert_eq!(card["applied_at"], Value::Null);
    assert_eq!(card["resume"], "ready");
    let kinds: Vec<_> = application["history"]
        .as_array()
        .ok_or("no history")?
        .iter()
        .map(|event| event["kind"].clone())
        .collect();
    assert_eq!(kinds, ["resume_written", "started"]);
    let listed = app.call("jobs.list", json!({})).await?;
    assert_eq!(listed["jobs"], json!([]));
    let paid = "SELECT count(*) FROM llm_calls JOIN operations ON operations.id = operation_id
        WHERE llm_calls.kind = 'tailor' AND cost_usd = 0.0004 AND application_id IS NOT NULL";
    assert_eq!(app.count(paid).await?, 1);

    let app = app.restarted().await?;
    assert_eq!(app.resume(&id).await?, resume);
    assert_eq!(
        app.call("applications.get", json!({ "id": id })).await?,
        application
    );
    assert_eq!(app.fake.requests().len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_second_press_of_apply_now_gives_the_same_application_and_spends_nothing() -> Outcome {
    let app = App::with(RESUME).await?;
    let job = app.job("Data engineer", POSTING).await?;
    app.fake.script(streamed(GOOD));
    let press = || app.call("jobs.apply", json!({ "id": job }));
    let (first, second) = tokio::join!(press(), press());
    let id = first?["card"]["id"].clone();
    assert_eq!(second?["card"]["id"], id);
    app.settled(id.as_str().ok_or("no id")?).await?;
    assert_eq!(press().await?["card"]["id"], id);
    assert_eq!(app.fake.requests().len(), 1);
    assert_eq!(app.count("SELECT count(*) FROM applications").await?, 1);
    assert_eq!(app.count("SELECT count(*) FROM operations").await?, 1);
    Ok(())
}

#[tokio::test]
async fn apply_now_says_what_is_missing_and_starts_nothing() -> Outcome {
    let app = App::empty().await?;
    let job = app.job("Data engineer", POSTING).await?;
    let empty = app.job("No text", "  ").await?;
    let closed = app.job("Closed", POSTING).await?;
    let trashed = app.job("Trashed", POSTING).await?;
    app.call("jobs.trash", json!({ "id": trashed })).await?;
    let of = closed.clone();
    let close = move |db: &findsyoujobs_store::Connection| {
        Ok(db.execute("UPDATE jobs SET closed_at = 1 WHERE id = ?1", [of])?)
    };
    app.ctx.store.write(close).await?;
    let refusal = async |id: &str| code(app.call("jobs.apply", json!({ "id": id })).await);
    assert_eq!(refusal(&job).await, Some(ErrorCode::NoResume));
    app.save("Asha Verma, who wrote no headings.").await?;
    assert_eq!(refusal(&job).await, Some(ErrorCode::NoModel));
    connect_to(&app.fake, &app.ctx).await?;
    assert_eq!(refusal(&job).await, Some(ErrorCode::ResumeFlat));
    app.save(RESUME).await?;
    assert_eq!(refusal(&empty).await, Some(ErrorCode::PostingEmpty));
    assert_eq!(refusal(&closed).await, Some(ErrorCode::PostingClosed));
    assert_eq!(refusal(&trashed).await, Some(ErrorCode::InvalidInput));
    assert_eq!(refusal("no such job").await, Some(ErrorCode::UnknownJob));
    assert_eq!(app.count("SELECT count(*) FROM applications").await?, 0);
    let tailored = "SELECT count(*) FROM operations WHERE kind = 'tailor'";
    assert_eq!(app.count(tailored).await?, 0);
    Ok(())
}

#[tokio::test]
async fn a_new_resume_follows_the_guidance_and_takes_the_place_of_the_edited_one() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, first) = app.written().await?;
    let edited = TAILORED.replace("in Go", "in Go and Rust");
    let input = json!({ "id": first["document"]["id"], "markdown": edited });
    let after = app.call("documents.update", input.clone()).await?;
    assert_eq!(after["document"]["markdown"], edited);
    assert_eq!(after["document"]["edited_at"], NOW);
    let added = &after["document"]["changes"]["added"];
    assert_eq!(*added, json!(["Wrote the refunds service in Go and Rust"]));

    app.fake
        .script(streamed(r#"{"lines":[{"id":3},{"id":5}]}"#));
    let going = app.again(&id, "  Lead with the Kafka work ").await?;
    assert_eq!(going["document"]["markdown"], edited);
    let second = app.settled(&id).await?;
    let document = &second["document"];
    assert_ne!(document["id"], first["document"]["id"]);
    assert_eq!(document["guidance"], "Lead with the Kafka work");
    assert_eq!(document["edited_at"], Value::Null);
    assert_eq!(document["changes"]["added"], json!([]));
    let asked = messages(&app.fake.requests()[1]);
    let (_, text) = asked.last().ok_or("no message")?;
    assert!(text.starts_with("=== GUIDANCE ===\nLead with the Kafka work\n\n=== RESUME ===\n"));
    let refused = app.call("documents.update", input).await;
    assert_eq!(code(refused), Some(ErrorCode::DocumentSuperseded));
    assert_eq!(app.count("SELECT count(*) FROM documents").await?, 2);
    Ok(())
}

#[tokio::test]
async fn an_edit_with_no_text_or_of_no_resume_is_refused() -> Outcome {
    let app = App::with(RESUME).await?;
    let (_, resume) = app.written().await?;
    let id = &resume["document"]["id"];
    for (id, markdown, refusal) in [
        (id, " \n".to_owned(), ErrorCode::InvalidInput),
        (id, "x".repeat(1_100_000), ErrorCode::DocTooLarge),
        (
            &json!("none"),
            "# Asha".to_owned(),
            ErrorCode::UnknownDocument,
        ),
    ] {
        let input = json!({ "id": id, "markdown": markdown });
        assert_eq!(
            code(app.call("documents.update", input).await),
            Some(refusal)
        );
    }
    let none = app.call("documents.get", json!({ "id": "none" })).await;
    assert_eq!(code(none), Some(ErrorCode::UnknownApplication));
    let long = app.again("none", &"x".repeat(2_001)).await;
    assert_eq!(code(long), Some(ErrorCode::InvalidInput));
    Ok(())
}

#[tokio::test]
async fn a_stop_ends_the_writing_and_keeps_the_resume_before_it() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, first) = app.written().await?;
    let (reply, reached, _let_go) = Reply::stream().hold();
    app.fake.script(streamed_after(reply, GOOD));
    app.again(&id, "Lead with Go").await?;
    reached.await?;
    assert_eq!(
        code(app.again(&id, "").await),
        Some(ErrorCode::InvalidInput)
    );
    let going = app.resume(&id).await?;
    assert_eq!(going["writing"]["state"], "running");
    let card = app.call("applications.get", json!({ "id": id })).await?;
    assert_eq!(card["card"]["resume"], "writing");
    let operation = json!({ "id": going["writing"]["operation_id"] });
    app.call("operations.cancel", operation).await?;
    let stopped = app.settled(&id).await?;
    assert_eq!(stopped["document"], first["document"]);
    assert_eq!(stopped["failed"]["state"], "cancelled");
    assert_eq!(stopped["failed"]["guidance"], "Lead with Go");
    app.fake.until_a_client_left().await?;
    let cancelled = "SELECT count(*) FROM llm_calls WHERE state = 'cancelled'";
    assert_eq!(app.count(cancelled).await?, 1);
    Ok(())
}

#[tokio::test]
async fn a_crash_leaves_the_application_and_no_half_resume_and_it_can_be_written_again() -> Outcome
{
    let app = App::with(RESUME).await?;
    let (reply, reached, _let_go) = Reply::stream().hold();
    app.fake.script(streamed_after(reply, GOOD));
    let id = app.applied().await?;
    reached.await?;
    let app = app.restarted().await?;
    let resume = app.settled(&id).await?;
    assert_eq!(resume["document"], Value::Null);
    assert_eq!(resume["failed"]["state"], "interrupted");
    assert_eq!(app.fake.requests().len(), 1);
    app.fake.script(streamed(GOOD));
    app.again(&id, "").await?;
    let resume = app.settled(&id).await?;
    assert_eq!(resume["document"]["markdown"], TAILORED);
    assert_eq!(resume["failed"], Value::Null);
    Ok(())
}

#[tokio::test]
async fn a_failed_call_says_why_and_a_posting_that_closed_makes_no_call() -> Outcome {
    let app = App::with(RESUME).await?;
    let refused = Reply::new(400, &[])
        .chunk(json!({ "error": { "code": 400, "message": "no such field" } }).to_string());
    app.fake.script(refused);
    let id = app.applied().await?;
    let resume = app.settled(&id).await?;
    assert_eq!(resume["document"], Value::Null);
    assert_eq!(resume["failed"]["state"], "failed");
    assert_eq!(resume["failed"]["code"], "bad_request");
    let card = app.call("applications.get", json!({ "id": id })).await?;
    assert_eq!(card["card"]["resume"], "not_written");
    let close = |db: &_| jobs::close_unlisted(db, BOARD, NOW + 1, &[]);
    assert_eq!(app.ctx.store.write(close).await?, 1);
    assert_eq!(app.resume(&id).await?["refused"], "posting_closed");
    assert_eq!(
        code(app.again(&id, "").await),
        Some(ErrorCode::PostingClosed)
    );
    assert_eq!(app.fake.requests().len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_writing_waits_for_a_provider_that_is_busy_and_says_so() -> Outcome {
    let app = App::with(RESUME).await?;
    let busy = Reply::new(429, &[("retry-after", "600")])
        .chunk(json!({ "error": { "code": 429, "message": "slow down" } }).to_string());
    app.fake.script(busy);
    let id = app.applied().await?;
    let waiting = app.until_it_waits(&id).await?;
    let hold = &waiting["writing"]["waits_for"];
    assert_eq!(hold["reason"], "rate_limited");
    assert_eq!(hold["until"], app.ctx.clock.now() + 600_000);
    assert_eq!(waiting["failed"], Value::Null);
    let card = app.call("applications.get", json!({ "id": id })).await?;
    assert_eq!(card["card"]["resume"], "writing");
    assert_eq!(
        code(app.again(&id, "").await),
        Some(ErrorCode::InvalidInput)
    );
    app.fake.script(streamed(GOOD));
    app.seam.run(Duration::from_mins(10));
    let resume = app.settled(&id).await?;
    assert_eq!(resume["document"]["markdown"], TAILORED);
    assert_eq!(app.fake.requests().len(), 2);
    Ok(())
}

#[tokio::test]
async fn a_new_resume_of_the_user_makes_the_tailored_one_out_of_date() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, first) = app.written().await?;
    app.save(&RESUME.replace("40 services", "41 services"))
        .await?;
    app.seam.move_wall(1_000);
    let old = app.resume(&id).await?;
    assert_eq!(old["document"]["is_out_of_date"], true);
    assert_eq!(old["document"]["changes"], first["document"]["changes"]);
    app.fake.script(streamed(GOOD));
    app.again(&id, "").await?;
    let new = app.settled(&id).await?;
    assert_eq!(new["document"]["is_out_of_date"], false);
    let text = new["document"]["markdown"].as_str().ok_or("no text")?;
    assert!(text.contains("41 services"));
    Ok(())
}

const NO_LINES: &str = "{\"lines\":[]}";

/// A bad first answer, then a provider that asks for 60 s. A model that hears what was wrong gives a
/// good answer, and one that is asked the first question again gives the bad one again.
async fn held_after_an_answer() -> Outcome<(App, String)> {
    let app = App::with(RESUME).await?;
    app.fake.script(streamed(NO_LINES));
    app.fake
        .script(Reply::new(429, &[("retry-after", "60")]).chunk("{}"));
    app.fake.otherwise(|request| {
        let hears_what_was_wrong = messages(request).len() > 2;
        streamed(if hears_what_was_wrong { GOOD } else { NO_LINES })
    });
    let id = app.applied().await?;
    app.until_it_waits(&id).await?;
    assert_eq!(app.fake.requests().len(), 2);
    Ok((app, id))
}

const ANSWERS_KEPT: &str = "SELECT count(*) FROM llm_calls WHERE answer IS NOT NULL";

async fn goes_on_from_its_second_question(app: App, id: &str) -> Outcome {
    app.seam.run(Duration::from_mins(1));
    let resume = app.settled(id).await?;
    assert_eq!(resume["document"]["markdown"], TAILORED);
    let asked = app.fake.requests();
    assert_eq!(asked.len(), 3);
    assert_eq!(messages(&asked[2]), messages(&asked[1]));
    let cost = resume["document"]["cost_usd"].as_f64().ok_or("no cost")?;
    assert!((cost - 0.0008).abs() < 1e-9, "{cost}");
    assert_eq!(
        app.count(ANSWERS_KEPT).await?,
        0,
        "a run that ended needs none"
    );
    Ok(())
}

#[tokio::test]
async fn r3_17_a_writing_that_waited_goes_on_from_the_answer_it_has() -> Outcome {
    let (app, id) = held_after_an_answer().await?;
    goes_on_from_its_second_question(app, &id).await
}

#[tokio::test]
async fn r3_17_a_writing_that_waited_through_a_restart_goes_on_from_the_answer_it_has() -> Outcome {
    let (app, id) = held_after_an_answer().await?;
    let app = app.restarted().await?;
    goes_on_from_its_second_question(app, &id).await
}

/// The answer names lines of the old resume by their numbers, so it says nothing about the new one.
#[tokio::test]
async fn r3_17_an_answer_about_another_resume_is_not_used_after_a_wait() -> Outcome {
    let (app, id) = held_after_an_answer().await?;
    app.save(&RESUME.replace("40 services", "41 services"))
        .await?;
    app.seam.run(Duration::from_mins(1));
    let resume = app.settled(&id).await?;
    let text = resume["document"]["markdown"].as_str().ok_or("no text")?;
    assert!(text.contains("41 services"));
    assert_eq!(app.fake.requests().len(), 4);
    Ok(())
}

#[tokio::test]
async fn an_export_with_no_chrome_or_of_no_resume_says_so() -> Outcome {
    let mut app = App::with(RESUME).await?;
    let (_, resume) = app.written().await?;
    let input = json!({ "id": resume["document"]["id"] });
    let nowhere = vec![app.folder().join("no-chrome")];
    let host = Host::new(nowhere, app.folder(), Clock::start(0).into());
    app.ctx.browser = host.into();
    let export = findsyoujobs_core::documents::export_pdf;
    let of = |input: &Value| serde_json::from_value(input.clone());
    let missing = export(app.ctx.clone(), of(&input)?).await;
    assert_eq!(code(missing), Some(ErrorCode::BrowserMissing));
    let none = json!({ "id": "none" });
    let unknown = export(app.ctx.clone(), of(&none)?).await;
    assert_eq!(code(unknown), Some(ErrorCode::UnknownDocument));
    Ok(())
}
