//! What a form asks the candidate, what it does with the reply, and which later form may use it.

use findsyoujobs_store::Connection;
use findsyoujobs_store::applicant::{self, Question};
use serde_json::{Value, json};

use super::{App, NOW, Outcome, facts};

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

#[tokio::test]
async fn the_only_option_below_a_branch_is_read_too() -> Outcome {
    let app = App::ready().await?;
    let referred = "I was referred by an employee";
    let heard = "Careers Website: How Did You Hear About Us? (India)";
    let (asked, _) = told(&app, ("workday", "branch", PUNE), &[(heard, referred)]).await?;
    assert_eq!(asked, [ask(heard, &[referred])]);
    assert_eq!(app.sent()?.value("source"), Some(referred));
    app.close_chrome().await
}

const MAY: &str = "Are you legally authorized to work in the country where this job is located?";

/// The replies of a candidate to the questions of the form, for a job in 1 country. The app has their
/// pay in rupees.
fn legal(
    may: &'static str,
    german: &'static str,
    pay: &'static str,
) -> Vec<(&'static str, &'static str)> {
    vec![
        (MAY, may),
        ("Are you legally authorized to work in India?", "Yes"),
        ("Will you now or in the future require", "No"),
        ("What is your nationality?", "Indian"),
        ("Haben Sie", german),
        ("RTW?", may),
        ("What are your salary expectations?", pay),
        ("What is your expected annual CTC, in LPA?", "85"),
        ("Do you have 8+ years of experience with Kafka?", "No"),
        ("Did you use AI tools to write this application?", "Yes"),
    ]
}

#[tokio::test]
async fn a_reply_fills_the_next_form_of_its_country_and_no_form_of_another() -> Outcome {
    let app = App::ready().await?;
    let mut unsaid = facts();
    unsaid["work_rights"] = json!([]);
    app.call("applicant.save", unsaid).await?;
    let (indian, german) = (
        legal("Yes", "Ja", "INR 1,800,000"),
        legal("No", "Nein", "90000 EUR"),
    );
    let mut counts = Vec::new();
    for (scenario, place, replies) in [
        ("legal-1", PUNE, &indian),
        ("legal-2", "Mumbai, Maharashtra, India", &indian),
        ("legal-3", "Berlin, Germany", &german),
        ("legal-4", "Munich, Germany", &german),
    ] {
        let (asked, _) = told(&app, ("greenhouse", scenario, place), replies).await?;
        counts.push(asked.len());
        let sent = app.ats.sent().pop().ok_or("nothing came")?;
        let says = |start: &str| {
            replies
                .iter()
                .find(|(own, _)| *own == start)
                .map(|(_, reply)| *reply)
        };
        for (field, start) in [
            ("question_41", MAY),
            ("question_42", "What is your nationality?"),
            ("question_43", "Haben Sie"),
            ("question_44", "RTW?"),
            ("question_45", "What are your salary expectations?"),
        ] {
            assert_eq!(sent.value(field), says(start), "{scenario} {field}");
        }
    }
    assert_eq!(counts, [5, 0, 8, 0]);
    app.close_chrome().await
}

#[tokio::test]
async fn an_explanation_stays_under_its_own_heading() -> Outcome {
    let app = App::ready().await?;
    let crime = "Criminal history: If yes, please explain (India)";
    let conflict = "Conflict of interest: If yes, please explain (India)";
    for (scenario, label, reply) in [
        ("crime-1", crime, "Dismissed in 2019"),
        ("conflict-1", conflict, "My cousin works in sales"),
    ] {
        let (asked, _) = told(&app, ("greenhouse", scenario, PUNE), &[(label, reply)]).await?;
        assert_eq!(asked, [ask(label, &[])]);
        let sent = app.ats.sent().pop().ok_or("nothing came")?;
        assert_eq!(sent.value("question_51"), Some(reply));
    }
    app.close_chrome().await
}

#[tokio::test]
async fn a_right_that_changes_ends_the_legal_replies_of_its_country() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "open").await?;
    for (key, country, is_legal) in [
        ("visa", "IN", true),
        ("visa", "DE", true),
        ("shirt", "IN", false),
    ] {
        let question = Question {
            key: format!("{key} {country}"),
            label: key.to_owned(),
            country: Some(country.to_owned()),
            is_legal,
            options: json!([]),
            answer: None,
            application_ids: vec![id.clone()],
        };
        let keep = move |db: &Connection| applicant::ask(db, &question, NOW);
        app.ctx.store.write(keep).await?;
        let told = json!({ "key": format!("{key} {country}"), "answer": "M" });
        app.call("applicant.answer", told).await?;
    }
    let mut kept = Vec::new();
    for right in ["unrestricted", "sponsorship_now"] {
        let mut facts = facts();
        facts["work_rights"][0]["right"] = json!(right);
        let applicant = app.call("applicant.save", facts).await?;
        let questions = applicant["questions"].as_array().ok_or("no questions")?;
        let keys = questions.iter().filter_map(|one| one["key"].as_str());
        let mut keys: Vec<String> = keys
            .filter(|key| key.starts_with(['v', 's']))
            .map(str::to_owned)
            .collect();
        keys.sort();
        kept.push(keys);
    }
    assert_eq!(kept[0], ["shirt IN", "visa DE", "visa IN"]);
    assert_eq!(kept[1], ["shirt IN", "visa DE"]);
    Ok(())
}

#[tokio::test]
async fn a_form_asks_only_what_the_resume_does_not_say() -> Outcome {
    let app = App::ready().await?;
    let cobol = "Do you have experience with COBOL?";
    let (asked, form) = told(&app, ("greenhouse", "cuts", PUNE), &[(cobol, "No")]).await?;
    assert_eq!(asked, [ask(&format!("{cobol} (India)"), &["Yes", "No"])]);
    let sent = app.sent()?;
    for (field, said) in [
        ("question_81", "No"),
        ("question_82", "Yes"),
        ("question_83", "Yes"),
        ("question_84", "No"),
    ] {
        assert_eq!(sent.value(field), Some(said), "{field} {form:#}");
    }
    app.close_chrome().await
}
