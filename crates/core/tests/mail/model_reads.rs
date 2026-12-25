use super::*;
use findsyoujobs_fake_llm::Received;
use model::{connect_to, streamed};

const FROM: &str = "Tideline Systems <no-reply@us.greenhouse-mail.io>";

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

    app.call("mail.settings.set", json!({ "uses_model": true }))
        .await?;
    let text = format!("We went another way. {}", "y".repeat(4_000));
    app.receives(
        5,
        &written("second", FROM, "News from Tideline Systems", &text),
    )?;
    fake.script(streamed(r#"{"kind": "rejection"}"#));
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "rejected");
    let requests = fake.requests();
    assert_eq!(requests.len(), 1);
    let question = asked(&requests[0])?;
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
        (&json!(1), &json!(1))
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
