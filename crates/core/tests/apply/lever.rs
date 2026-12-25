use serde_json::Value;

use super::{App, Outcome, WHY, ends};

const CARD: &str = "cards[7c1e0f52-3a77-4d0c-9d3e-000000000001]";

#[tokio::test]
async fn a_queued_application_ends_sent_with_what_the_resume_reader_wrote_put_right() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("lever", "open").await?;
    let form = app.applied(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(run["status"], "submitted", "{form:#}");
    assert_eq!(run["evidence"], "Application submitted!");
    assert_eq!(app.ats.parsed(), 1);
    let sent = app.sent()?;
    for (field, value) in [
        ("name", "Asha Verma"),
        ("email", "asha@example.com"),
        ("phone", "+91 98765 43210"),
        ("location", "Pune, Maharashtra, India"),
        (
            "selectedLocation",
            r#"{"name":"Pune, Maharashtra, India","id":"0"}"#,
        ),
        ("org", "Brightwater"),
        ("urls[LinkedIn]", "https://linkedin.com/in/asha-verma"),
        ("urls[GitHub]", ""),
        ("urls[Portfolio]", ""),
        ("urls[Other]", ""),
        ("comments", ""),
        ("eeo[gender]", "Decline to self-identify"),
        ("eeo[race]", "Decline to self-identify"),
        ("eeo[veteran]", "Decline to self-identify"),
        ("eeo[disability]", "I do not want to answer"),
        ("eeo[disabilitySignature]", "Asha Verma"),
    ] {
        assert_eq!(sent.value(field), Some(value), "{field}: {sent:?}");
    }
    for (at, value) in [
        "Yes",
        "No",
        "30 days",
        "Kafka",
        WHY,
        "INR 1,800,000",
        "I agree",
    ]
    .into_iter()
    .enumerate()
    {
        let field = format!("{CARD}[field{at}]");
        assert_eq!(sent.value(&field), Some(value), "{field}: {sent:?}");
    }
    assert_eq!(
        sent.all(&format!("{CARD}[field3]")),
        ["Kafka", "PostgreSQL"]
    );
    let signed = sent
        .value("eeo[disabilitySignatureDate]")
        .ok_or("no date")?;
    assert_eq!(
        signed.split('/').map(str::len).collect::<Vec<_>>(),
        [2, 2, 4]
    );
    for left in ["pronouns", "consent[marketing]"] {
        assert_eq!(sent.value(left), None, "{left}");
    }
    let resume = sent.file("resume").ok_or("no resume")?;
    assert_eq!(resume.name, "Asha Verma Resume.pdf");
    assert!(resume.bytes.starts_with(b"%PDF-"));
    assert_eq!(app.asked().len(), 1);
    app.close_chrome().await
}

#[tokio::test]
async fn each_failure_has_its_own_name_and_sends_no_second_form() -> Outcome {
    for (scenario, status, code, says, sent) in [
        (
            "applied",
            "already_applied",
            None,
            "|We've already received your application",
            1,
        ),
        (
            "spam",
            "unconfirmed",
            Some("submit_unconfirmed"),
            "There was an error verifying your application.|",
            1,
        ),
        (
            "captcha",
            "blocked",
            Some("captcha_shown"),
            "the page shows a CAPTCHA|",
            0,
        ),
        (
            "closed",
            "failed",
            Some("posting_closed"),
            "The job posting you're looking for might have closed, or it has been removed. (404 error).|",
            0,
        ),
        (
            "unknown",
            "waiting_for_user",
            Some("needs_answer"),
            "What is your passport number?|",
            0,
        ),
    ] {
        let ended = ends("lever", scenario)
            .await
            .map_err(|error| format!("{scenario}: {error}"))?;
        let code = code.map_or(Value::Null, Value::from);
        assert_eq!(
            ended,
            (status.into(), code, says.to_owned(), sent),
            "{scenario}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn an_answer_the_browser_would_not_send_is_put_right_before_the_click() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("lever", "strict").await?;
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    let sent = app.sent()?;
    assert_eq!(sent.value(&format!("{CARD}[field8]")), Some("Kafka"));
    assert_eq!(app.asked().len(), 2);
    app.close_chrome().await
}
