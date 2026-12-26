use serde_json::Value;

use super::{App, Outcome, ends};

#[tokio::test]
async fn a_queued_application_goes_through_6_pages_with_every_job_and_degree_and_ends_sent()
-> Outcome {
    let app = App::ready().await?;
    let id = app.application("workday", "open").await?;
    let form = app.applied(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(run["status"], "submitted", "{form:#}");
    assert_eq!(run["evidence"], "Application Submitted");
    let sent = app.sent()?;
    for (field, value) in [
        ("source", "Kelpie Careers Site"),
        ("worked", "No"),
        ("country", "India"),
        ("given", "Asha"),
        ("family", "Verma"),
        ("city", "Pune"),
        ("state", "Mahārāshtra"),
        ("device", "Pers Mobile"),
        ("code", "India (+91)"),
        ("phone", "98765 43210"),
        ("work1.title", "Senior engineer"),
        ("work1.company", "Brightwater"),
        ("work1.current", "true"),
        ("work1.from.Month", "3"),
        ("work1.from.Year", "2021"),
        (
            "work1.description",
            "Moved 40 services to Kafka with no lost message",
        ),
        ("work2.title", "Engineer"),
        ("work2.company", "Harbour Bank"),
        ("work2.from.Month", "6"),
        ("work2.from.Year", "2018"),
        ("work2.to.Month", "2"),
        ("work2.to.Year", "2021"),
        ("education1.school", "COEP"),
        ("education1.degree", "Bachelors"),
        ("education1.study", "Computer Science"),
        ("education1.to.Year", "2018"),
        ("linkedin", "https://linkedin.com/in/asha-verma"),
        ("authorized", "Yes"),
        ("sponsor", "No"),
        ("years", "Yes"),
        ("notice", "1 month"),
        ("gender", "I do not wish to answer"),
        ("terms", "true"),
        ("signature", "Asha Verma"),
        ("disability", "I do not want to answer"),
    ] {
        assert_eq!(sent.value(field), Some(value), "{field}: {sent:?}");
    }
    for left in ["website", "preferred", "work1.to.Year", "work3.title"] {
        assert_eq!(sent.value(left), None, "{left}");
    }
    let signed = ["Month", "Day", "Year"].map(|part| sent.value(&format!("signed.{part}")));
    assert!(signed.iter().all(Option::is_some), "{signed:?}");
    let resume = sent.file("resume").ok_or("no resume")?;
    assert!(resume.bytes.starts_with(b"%PDF-"));
    let calls = app.asked();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(run["screenshots"], 6);
    app.close_chrome().await
}

#[tokio::test]
async fn each_failure_has_its_own_name_and_sends_no_second_form() -> Outcome {
    for (scenario, status, code, says, sent) in [
        (
            "account",
            "blocked",
            Some("account_needed"),
            "the form is behind an account|",
            0,
        ),
        (
            "applied",
            "already_applied",
            None,
            "|You have already applied to this job.",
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
            "refused",
            "not_submitted",
            Some("submit_refused"),
            "Phone Number: Error: Enter a valid phone number.|",
            0,
        ),
        (
            "closed",
            "failed",
            Some("posting_closed"),
            "The page you are looking for doesn't exist.|",
            0,
        ),
        (
            "unknown",
            "waiting_for_user",
            Some("needs_answer"),
            "What is your driving licence number?|",
            0,
        ),
    ] {
        let ended = ends("workday", scenario)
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
