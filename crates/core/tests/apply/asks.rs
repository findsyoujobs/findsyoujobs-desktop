//! What a form asks the candidate, what it does with the reply, and which later form may use it.

use serde_json::{Value, json};

use super::{App, Outcome};

const PUNE: &str = "Pune, Maharashtra, India";

/// 1 question that a form asked, as the candidate sees it.
#[derive(Debug, PartialEq, Eq)]
struct Ask {
    label: String,
    options: Vec<String>,
}

/// Runs the form of `scenario` to its end. The candidate gives the next of `replies` to each question
/// that begins with its words. It gives the questions that came, and what the server then got.
async fn told(
    app: &App,
    (system, scenario, place): (&str, &str, &str),
    replies: &[(&str, &str)],
) -> Outcome<(Vec<Ask>, Value)> {
    let before = app.ats.sent().len();
    let id = app.application_in(system, scenario, place).await?;
    let mut replies = replies.to_vec();
    let mut asked = Vec::new();
    let mut form = app.applied(&id).await?;
    while form["runs"][0]["status"] == "waiting_for_user" {
        assert_eq!(app.ats.sent().len(), before, "a paused form went out");
        let applicant = app.call("applicant.get", json!({})).await?;
        let questions = applicant["questions"].as_array().ok_or("no questions")?;
        let open: Vec<&Value> = questions
            .iter()
            .filter(|one| one["answer"].is_null())
            .collect();
        assert!(!open.is_empty(), "it waits for nothing: {form:#}");
        for question in open {
            let label = question["label"].as_str().ok_or("no label")?.to_owned();
            let at = replies
                .iter()
                .position(|(start, _)| label.starts_with(start));
            let at = at.ok_or_else(|| format!("no reply to {question:#}"))?;
            let (_, reply) = replies.remove(at);
            let told = json!({ "key": question["key"], "answer": reply });
            app.call("applicant.answer", told).await?;
            asked.push(Ask {
                label,
                options: serde_json::from_value(question["options"].clone())?,
            });
        }
        form = app.applied(&id).await?;
    }
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    Ok((asked, form))
}

fn ask(label: &str, options: &[&str]) -> Ask {
    Ask {
        label: label.to_owned(),
        options: options.iter().map(|&option| option.to_owned()).collect(),
    }
}

#[tokio::test]
async fn an_option_that_the_list_no_longer_has_is_asked_again_and_never_swapped() -> Outcome {
    let app = App::ready().await?;
    let status = "What is your work authorization status in the country of this job?";
    let replies = [(status, "Citizen"), (status, "Citizen or national")];
    let (asked, _) = told(&app, ("greenhouse", "menu", PUNE), &replies).await?;
    let label = format!("{status} (India)");
    let asks = [
        ask(&label, &["Citizen", "Permit", "Other"]),
        ask(&label, &["Citizen or national", "Permit holder", "Other"]),
    ];
    assert_eq!(asked, asks);
    assert_eq!(
        app.sent()?.value("question_61"),
        Some("Citizen or national")
    );
    app.close_chrome().await
}

#[tokio::test]
async fn an_option_that_shows_only_after_typing_is_read_before_it_is_an_answer() -> Outcome {
    let app = App::ready().await?;
    let right = "Do you have the right to work in the country where this job is located?";
    let (asked, _) = told(&app, ("greenhouse", "late", PUNE), &[(right, "No")]).await?;
    assert_eq!(asked, [ask(&format!("{right} (India)"), &[])]);
    assert_eq!(app.sent()?.value("question_71"), Some("No"));
    app.close_chrome().await
}
