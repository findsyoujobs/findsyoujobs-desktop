use serde_json::Value;

use super::{App, Outcome, WHY, ends};

#[tokio::test]
async fn a_queued_application_ends_sent_with_its_buttons_its_date_and_its_lists_answered() -> Outcome
{
    let app = App::ready().await?;
    let id = app.application("ashby", "open").await?;
    let form = app.applied(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(run["status"], "submitted", "{form:#}");
    assert_eq!(run["evidence"], "Success");
    let sent = app.sent()?;
    for (field, value) in [
        ("_systemfield_name", "Asha Verma"),
        ("_systemfield_email", "asha@example.com"),
        ("9c51", "+91 98765 43210"),
        ("6d2e", "https://linkedin.com/in/asha-verma"),
        ("_systemfield_location", "Pune, Maharashtra, India"),
        ("71aa", "Yes"),
        ("3f0a", "No"),
        ("2e77", "30 days"),
        ("a1f3", WHY),
        ("f00d", "No"),
        ("_systemfield_eeoc_gender", "Decline to self-identify"),
        ("_systemfield_eeoc_race", "I decline to self-identify"),
        (
            "_systemfield_eeoc_veteran_status",
            "I decline to self-identify",
        ),
    ] {
        assert_eq!(sent.value(field), Some(value), "{field}: {sent:?}");
    }
    assert_eq!(sent.all("c0de"), ["Kafka", "PostgreSQL"]);
    let start = sent.value("84b0").ok_or("no start date")?;
    assert_eq!(start, in_30_days(&app).await?);
    for left in ["b7d4", "5b1c"] {
        assert_eq!(sent.value(left), None, "{left}");
    }
    let resume = sent.file("_systemfield_resume").ok_or("no resume")?;
    assert!(resume.bytes.starts_with(b"%PDF-"));
    assert_eq!(app.asked().len(), 1);
    app.close_chrome().await
}

/// The day the candidate's notice ends, as the store counts days.
async fn in_30_days(app: &App) -> Outcome<String> {
    let read = "SELECT date('now', 'localtime', '+30 days')";
    let day = move |db: &findsyoujobs_store::Connection| {
        Ok(db.query_row(read, [], |row| row.get::<_, String>(0))?)
    };
    Ok(app.ctx.store.read(day).await?)
}

#[tokio::test]
async fn each_failure_has_its_own_name_and_sends_no_second_form() -> Outcome {
    let cap = "You have reached the maximum number of applications allowed within 60 days.";
    let twice = |text: &str| format!("{text}|{text}");
    for (scenario, status, code, says, sent) in [
        (
            "applied",
            "already_applied",
            None,
            "|You have already applied to this job.".to_owned(),
            1,
        ),
        (
            "spam",
            "not_submitted",
            Some("submit_refused"),
            twice("We couldn't submit your application."),
            1,
        ),
        (
            "cap",
            "not_submitted",
            Some("submit_refused"),
            twice(cap),
            1,
        ),
        (
            "captcha",
            "blocked",
            Some("captcha_shown"),
            "the page shows a CAPTCHA|".to_owned(),
            0,
        ),
        (
            "closed",
            "failed",
            Some("posting_closed"),
            "Job not found|".to_owned(),
            0,
        ),
        (
            "unknown",
            "waiting_for_user",
            Some("needs_answer"),
            "What is your date of birth?|".to_owned(),
            0,
        ),
    ] {
        let ended = ends("ashby", scenario)
            .await
            .map_err(|error| format!("{scenario}: {error}"))?;
        let code = code.map_or(Value::Null, Value::from);
        assert_eq!(ended, (status.into(), code, says, sent), "{scenario}");
    }
    Ok(())
}

#[tokio::test]
async fn a_field_that_only_the_list_of_errors_names_is_filled_and_the_form_goes_out_once() -> Outcome
{
    let app = App::ready().await?;
    let id = app.application("ashby", "unmarked").await?;
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    assert!(app.sent()?.value("e402").is_some());
    app.close_chrome().await
}
