use std::sync::mpsc;

use super::*;
use findsyoujobs_fake_llm::{Received, Reply};
use model::{connect_to, streamed, streamed_after};

const FROM: &str = "Tideline Systems <no-reply@us.greenhouse-mail.io>";
const STOPPED: &str = "SELECT count(*) FROM operations WHERE kind = 'mail' AND state = 'cancelled'";

fn vague() -> Vec<u8> {
    let text = format!(
        "After much thought we chose another path. {}",
        "x".repeat(4_000)
    );
    written("vague", FROM, "News from Tideline Systems", &text)
}

fn asked(request: &Received) -> Outcome<String> {
    let asked = request.json()?;
    let text = asked["messages"][1]["content"]
        .as_str()
        .ok_or("no question")?;
    Ok(text.to_owned())
}

#[tokio::test]
async fn r10_13_a_model_reads_only_a_mail_that_no_rule_can_sort_and_only_when_it_may() -> Outcome {
    let app = App::connected().await?;
    let fake = FakeLlm::start().await?;
    connect_to(&fake, &app.ctx).await?;
    let id = app.queued(TIDELINE).await?;
    app.receives(2, &vague())?;
    app.arrives("greenhouse-receipt", 1)?;
    app.check().await?;
    assert_eq!(fake.requests().len(), 0);
    assert_eq!(app.stage(&id).await?, "applied");

    fake.script(streamed(r#"{"kind": "unknown"}"#));
    app.call("mail.settings.set", json!({ "uses_model": true }))
        .await?;
    app.settled().await?;
    let text = format!("We went another way. {}", "y".repeat(4_000));
    app.receives(
        5,
        &written("second", FROM, "News from Tideline Systems", &text),
    )?;
    fake.script(streamed(r#"{"kind": "rejection"}"#));
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "rejected");
    let requests = fake.requests();
    assert_eq!(requests.len(), 2);
    let question = asked(&requests[1])?;
    let head = format!("=== MAIL ===\nFrom: {FROM}\nSubject: News from Tideline Systems\n\n");
    let sent = question.strip_prefix(&head).ok_or(question.clone())?;
    assert_eq!(sent.chars().count(), 2_000);
    assert!(!question.contains(ADDRESS));
    let signals = app.signals().await?;
    assert_eq!(
        (&signals[0]["kind"], &signals[0]["sorted_by"]),
        (&json!("rejection"), &json!("model"))
    );

    let usage = app.call("usage.summary", json!({ "by": "day" })).await?;
    let kinds = usage["kinds"].as_array().ok_or("no kinds")?;
    let mail = kinds
        .iter()
        .find(|row| row["kind"] == "mail")
        .ok_or("no mail")?;
    assert_eq!(
        (&mail["runs"], &mail["used"]["calls"]),
        (&json!(2), &json!(2))
    );
    let checks = kinds
        .iter()
        .find(|row| row["kind"] == "mail_check")
        .ok_or("no check")?;
    assert_eq!(checks["used"]["calls"], 0);
    Ok(())
}

#[tokio::test]
async fn an_answer_that_names_no_kind_moves_nothing_and_says_so() -> Outcome {
    for answer in [
        "no idea",
        r#"{"kind": "hired"}"#,
        r#"{"kind": "verification"}"#,
    ] {
        let app = App::connected().await?;
        let fake = FakeLlm::start().await?;
        connect_to(&fake, &app.ctx).await?;
        app.call("mail.settings.set", json!({ "uses_model": true }))
            .await?;
        let id = app.queued(TIDELINE).await?;
        app.receives(2, &vague())?;
        fake.script(streamed(answer));
        app.check().await?;
        let failed = "SELECT count(*) FROM operations WHERE kind = 'mail' AND state = 'failed'
            AND error_code = 'mail_unparseable'";
        assert_eq!(app.count(failed).await?, 1, "{answer}");
        assert_eq!(app.stage(&id).await?, "queued");
        assert_eq!(app.signals().await?[0]["kind"], "unknown");
    }
    Ok(())
}

/// The app, with 1 vague mail and a model that answers it with `answer`.
async fn asks_a_model(answer: Reply) -> Outcome<(App, FakeLlm, String)> {
    let app = App::connected().await?;
    let fake = FakeLlm::start().await?;
    connect_to(&fake, &app.ctx).await?;
    app.call("mail.settings.set", json!({ "uses_model": true }))
        .await?;
    let id = app.queued(TIDELINE).await?;
    app.receives(2, &vague())?;
    fake.script(answer);
    app.call("mail.check_now", json!({})).await?;
    Ok((app, fake, id))
}

/// Presses `action` while a model reads a mail and the store is busy. The call must end before the store
/// has written what the candidate pressed.
async fn ends_the_call_at_once(action: &str, input: Value) -> Outcome {
    let (held, reached, _answer) = Reply::stream().hold();
    let (app, fake, _) = asks_a_model(held).await?;
    let limit = Deadline::lasting(Duration::from_secs(30));
    Clock::start(0).within(limit, reached).await??;

    let (release, released) = mpsc::channel::<()>();
    app.ctx
        .store
        .before_commit(move |_| while released.recv().is_ok() {})?;
    let press = async {
        match action {
            "mail.connect" => app.connect(PASSWORD, input).await,
            _ => app.call(action, input).await,
        }
    };
    let (pressed, left) = tokio::join!(press, async {
        let left = Clock::start(0)
            .within(limit, fake.until_a_client_left())
            .await;
        drop(release);
        left
    });
    left??;
    pressed?;
    app.settled().await?;
    assert_eq!(app.count(STOPPED).await?, 1);
    assert_eq!(fake.requests().len(), 1);
    Ok(())
}

#[tokio::test]
async fn r10_3_mail_that_is_turned_off_ends_the_call_that_reads_1_at_once() -> Outcome {
    ends_the_call_at_once("mail.disable", json!({})).await
}

#[tokio::test]
async fn r10_3_a_sign_out_ends_the_call_that_reads_a_mail_at_once() -> Outcome {
    ends_the_call_at_once("mail.disconnect", json!({})).await
}

#[tokio::test]
async fn r10_5_another_part_of_the_mailbox_ends_the_call_that_reads_a_mail_at_once() -> Outcome {
    let inbox = json!({ "reads": { "folder": "INBOX" } });
    ends_the_call_at_once("mail.settings.set", inbox).await
}

#[tokio::test]
async fn r10_4_a_new_sign_in_ends_the_call_that_reads_a_mail_at_once() -> Outcome {
    ends_the_call_at_once("mail.connect", json!({ "folder": null })).await
}

#[tokio::test]
async fn r10_13_a_model_that_may_read_no_more_mail_ends_its_call_at_once() -> Outcome {
    ends_the_call_at_once("mail.settings.set", json!({ "uses_model": false })).await
}

#[tokio::test]
async fn r10_13_a_model_that_may_still_read_mail_goes_on() -> Outcome {
    let (held, reached, answer) = Reply::stream().hold();
    let (app, _fake, id) = asks_a_model(streamed_after(held, r#"{"kind": "rejection"}"#)).await?;
    let limit = Deadline::lasting(Duration::from_secs(30));
    Clock::start(0).within(limit, reached).await??;
    app.call("mail.settings.set", json!({ "uses_model": true }))
        .await?;
    answer.send(()).map_err(|()| "the call ended")?;
    app.settled().await?;
    assert_eq!(app.stage(&id).await?, "rejected");
    Ok(())
}

#[tokio::test]
async fn r10_3_mail_that_is_turned_off_ends_a_call_that_waits_for_credits() -> Outcome {
    let no_credits = json!({ "error": { "code": 402, "message": "No." } });
    let no_credits = Reply::new(402, &[]).chunk(no_credits.to_string());
    let (app, _fake, _) = asks_a_model(no_credits).await?;
    let waits = "SELECT count(*) FROM operations WHERE kind = 'mail' AND state = 'waiting'";
    app.until(waits, 1).await?;
    app.check().await?;
    assert_eq!(app.count(waits).await?, 1, "a read that waits is open");
    app.call("mail.disable", json!({})).await?;
    assert_eq!(app.count(STOPPED).await?, 1);
    Ok(())
}
