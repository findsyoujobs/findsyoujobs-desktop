use serde_json::Value;

use super::{App, Outcome, WHY};

#[tokio::test]
async fn a_queued_application_ends_sent_with_every_field_right_and_the_resume_attached() -> Outcome
{
    let app = App::ready().await?;
    let id = app.application("greenhouse", "open").await?;
    let form = app.applied(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(run["status"], "submitted", "{form:#}");
    assert_eq!(run["evidence"], "Thank you for applying.");
    assert_eq!(run["evidence_from"], "page");
    assert_eq!(run["code"], Value::Null);
    let sent = app.sent()?;
    for (field, value) in [
        ("first_name", "Asha"),
        ("last_name", "Verma"),
        ("email", "asha@example.com"),
        ("country", "India +91"),
        ("phone", "+91 98765 43210"),
        ("candidate-location", "Pune, Maharashtra, India"),
        ("school--0", "COEP Pune"),
        ("degree--0", "Bachelor's Degree"),
        ("end-year--0", "2018"),
        ("question_1", "https://linkedin.com/in/asha-verma"),
        ("question_2", "Yes"),
        ("question_3", "No"),
        ("question_4", "Company website"),
        ("question_5", "No"),
        ("question_7", "30"),
        ("question_8", "18"),
        ("question_9", WHY),
        ("question_10", "Yes"),
        ("gender", "Decline To Self Identify"),
        ("hispanic_ethnicity", "Decline To Self Identify"),
        ("veteran_status", "I don't wish to answer"),
        ("disability_status", "I do not want to answer"),
        ("gdpr_demographic_data_consent_given_1", "1"),
    ] {
        assert_eq!(sent.value(field), Some(value), "{field}: {sent:?}");
    }
    assert_eq!(sent.all("question_6[]"), ["Kafka", "PostgreSQL"]);
    for left in ["hp_7f2b", "question_31", "race"] {
        assert_eq!(sent.value(left), None, "{left}");
    }
    let resume = sent.file("resume").ok_or("no resume")?;
    assert_eq!(resume.name, "Asha Verma Resume.pdf");
    assert_eq!(resume.kind, "application/pdf");
    assert!(
        resume.bytes.starts_with(b"%PDF-"),
        "{} bytes",
        resume.bytes.len()
    );
    assert_eq!(sent.files.len(), 1);
    let calls = app.asked();
    assert_eq!(calls.len(), 1, "{calls:?}");
    let application = app
        .call("applications.get", serde_json::json!({ "id": id }))
        .await?;
    assert_eq!(application["card"]["stage"], "applied");
    app.close_chrome().await
}

/// How the 1 run of a scenario ended: its status, its code, what it says of that, and how many forms
/// the server got.
async fn ends(scenario: &str) -> Outcome<(Value, Value, String, usize)> {
    let app = App::ready().await?;
    let id = app.application("greenhouse", scenario).await?;
    let form = app.applied(&id).await?;
    let run = &form["runs"][0];
    let says = [&run["detail"], &run["evidence"]].map(|text| text.as_str().unwrap_or_default());
    let ended = (
        run["status"].clone(),
        run["code"].clone(),
        says.join("|"),
        app.ats.sent().len(),
    );
    app.close_chrome().await?;
    Ok(ended)
}

#[tokio::test]
async fn each_failure_has_its_own_name_and_sends_no_second_form() -> Outcome {
    for (scenario, status, code, says, sent) in [
        (
            "applied",
            "already_applied",
            None,
            "|You have already applied to this job.",
            1,
        ),
        (
            "spam",
            "not_submitted",
            Some("submit_refused"),
            "We couldn't submit your application.|We couldn't submit your application.",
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
            "code",
            "blocked",
            Some("email_code_needed"),
            "A verification code was sent to your email.|",
            1,
        ),
        (
            "account",
            "blocked",
            Some("account_needed"),
            "the form is behind an account|",
            0,
        ),
        (
            "refused",
            "not_submitted",
            Some("submit_refused"),
            "Phone: Enter a valid phone number.|",
            0,
        ),
        (
            "closed",
            "failed",
            Some("posting_closed"),
            "The job you are looking for is no longer open.|",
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
        let ended = ends(scenario)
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
async fn a_form_in_an_iframe_in_a_shadow_tree_or_under_a_banner_is_filled_too() -> Outcome {
    for scenario in ["embed", "shadow", "banner"] {
        let app = App::ready().await?;
        let id = app.application("greenhouse", scenario).await?;
        let form = app.applied(&id).await?;
        assert_eq!(
            form["runs"][0]["status"], "submitted",
            "{scenario} {form:#}"
        );
        let sent = app.sent()?;
        assert_eq!(sent.value("first_name"), Some("Asha"), "{scenario}");
        assert!(sent.file("resume").is_some(), "{scenario}");
        if scenario == "banner" {
            assert_eq!(sent.value("cookies"), Some("Reject all"));
        }
        app.close_chrome().await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_field_with_no_mark_that_the_form_asks_for_after_the_click_is_filled_then() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "unmarked").await?;
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    let team = app.sent()?;
    assert_eq!(team.value("question_11"), Some("The team that runs Kafka."));
    app.close_chrome().await
}

#[tokio::test]
async fn an_answer_the_candidate_gives_once_fills_the_form_that_asked_and_every_later_one()
-> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "unknown").await?;
    app.applied(&id).await?;
    let asked = app.call("applicant.get", serde_json::json!({})).await?;
    let question = &asked["questions"][0];
    assert_eq!(question["label"], "What is your driving licence number?");
    assert_eq!(question["application_id"], id.as_str());
    assert_eq!(question["answer"], Value::Null);
    let told = serde_json::json!({ "key": question["key"], "answer": "MH12 0001" });
    app.call("applicant.answer", told).await?;
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    assert_eq!(app.sent()?.value("question_12"), Some("MH12 0001"));
    app.close_chrome().await
}

#[tokio::test]
async fn a_page_that_is_gone_is_a_closed_posting() -> Outcome {
    let (status, code, _, sent) = ends("gone").await?;
    assert_eq!(
        (status, code, sent),
        ("failed".into(), "posting_closed".into(), 0)
    );
    Ok(())
}
