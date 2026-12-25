use serde_json::Value;

use super::{App, Outcome, WHY, ends};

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
        let ended = ends("greenhouse", scenario)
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
async fn a_country_with_no_answer_stops_the_form_until_the_candidate_answers_each_question()
-> Outcome {
    let app = App::ready().await?;
    let mut unsaid = super::facts();
    unsaid["work_rights"][0]["right"] = Value::Null;
    app.call("applicant.save", unsaid).await?;
    let id = app.application("greenhouse", "permit").await?;
    let yes_no = serde_json::json!(["Yes", "No"]);
    let mut asked = Vec::new();
    let mut form = app.applied(&id).await?;
    while form["runs"][0]["status"] == "waiting_for_user" {
        assert_eq!(app.ats.sent().len(), 0);
        let applicant = app.call("applicant.get", serde_json::json!({})).await?;
        let questions = applicant["questions"].as_array().ok_or("no questions")?;
        for question in questions.iter().filter(|one| one["answer"].is_null()) {
            let answer = match question["options"] == yes_no {
                true => "Yes",
                false => "Employment",
            };
            let told = serde_json::json!({ "key": question["key"], "answer": answer });
            app.call("applicant.answer", told).await?;
            assert!(!asked.contains(&question["label"]), "asked twice: {form:#}");
            asked.push(question["label"].clone());
        }
        form = app.applied(&id).await?;
    }
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    let permits = [
        "I confirm that I am authorized to work in the country of this job (India)",
        "I am legally entitled to work in India",
        "Are you legally authorized to work in India?",
        "Will you now or in the future require visa sponsorship to work in India?",
        "Are you able to live and work in India?",
        "Do you have full working rights in India?",
        "Which visa do you need? (India)",
    ];
    assert_eq!(asked, permits);
    let guessed = app.asked().concat();
    let is_permit = |label: &String| permits.iter().any(|permit| permit.starts_with(label));
    assert!(!guessed.iter().any(is_permit), "{guessed:?}");
    let sent = app.sent()?;
    for (field, value) in [
        ("question_2", "Yes"),
        ("question_3", "Yes"),
        ("question_13", "1"),
        ("question_14", "1"),
        ("question_15", "Yes"),
        ("question_16", "Yes"),
        ("question_31", "Employment"),
    ] {
        assert_eq!(sent.value(field), Some(value), "{field}: {sent:?}");
    }
    app.close_chrome().await
}

#[tokio::test]
async fn a_remote_job_takes_no_permit_answer_of_the_country_the_candidate_lives_in() -> Outcome {
    let app = App::ready().await?;
    let id = app.application_in("Remote", "greenhouse", "permit").await?;
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "waiting_for_user", "{form:#}");
    assert_eq!(app.ats.sent().len(), 0);
    let applicant = app.call("applicant.get", serde_json::json!({})).await?;
    let questions = applicant["questions"].as_array().ok_or("no questions")?;
    let open = questions.iter().filter(|one| one["answer"].is_null());
    let asked: Vec<&Value> = open.map(|one| &one["label"]).collect();
    assert_eq!(
        asked,
        [
            "I confirm that I am authorized to work in the country of this job (Kelpie Pay)",
            "I am legally entitled to work in India",
        ]
    );
    app.close_chrome().await
}

#[tokio::test]
async fn a_page_that_is_gone_is_a_closed_posting() -> Outcome {
    let (status, code, _, sent) = ends("greenhouse", "gone").await?;
    assert_eq!(
        (status, code, sent),
        ("failed".into(), "posting_closed".into(), 0)
    );
    Ok(())
}
