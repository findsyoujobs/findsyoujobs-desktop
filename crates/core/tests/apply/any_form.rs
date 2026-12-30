//! Forms with fields that no copy of a real form has: boxes that state a legal fact, and the same words
//! over other kinds of field.

use findsyoujobs_store::Connection;
use serde_json::{Value, json};

use super::answers::{answer, labels};
use super::{App, Outcome};

/// The scenario of the fixture page whose form also has `fields`.
pub fn with(fields: &Value) -> String {
    let json = fields.to_string();
    let hex: String = json.bytes().map(|byte| format!("{byte:02x}")).collect();
    format!("x-{hex}")
}

/// Sends a form with `fields` once, and gives its application and where it stands.
async fn sent(app: &App, fields: &Value) -> Outcome<(String, Value)> {
    let id = app.application("greenhouse", &with(fields)).await?;
    let form = app.applied(&id).await?;
    Ok((id, form))
}

fn boxes(labels: &[&str]) -> Value {
    let one = |label| json!({ "t": "tick", "label": label });
    labels.iter().map(one).collect()
}

fn runs(form: &Value) -> usize {
    form["runs"].as_array().map_or(0, Vec::len)
}

const LEGAL: [&str; 24] = [
    "I confirm that my current pay is below 20 LPA",
    "I am paid less than 20 LPA",
    "I confirm that I have never been convicted of a crime",
    "I confirm that I have no criminal record",
    "I have lived in this country for 5 years",
    "I certify that I have never been arrested",
    "I declare that I have no unspent convictions",
    "I confirm that I have a clean record",
    "I confirm that no charges are pending against me in any court",
    "I am a citizen of this country",
    "I have been a citizen of this country for 5 years",
    "I confirm that I am a national of an EU country",
    "I am a permanent resident here",
    "I currently reside in India",
    "I confirm that I hold a valid visa",
    "I confirm that I have never been deported or refused entry to a country",
    "I have never overstayed a visa",
    "I confirm that my national insurance number is correct",
    "I confirm that I gave the right ID number",
    "I confirm that my current salary is below 20 LPA",
    "I accept that my last pay was as stated",
    "I confirm that I am a U.S. person under ITAR",
    "I have never been terminated by an employer",
    "I am not bound by a non-compete agreement",
];

const CONSENT: [&str; 18] = [
    "I consent to Mango Pay processing the answers I gave above",
    "I agree to pay attention to the safety rules",
    "I agree to the privacy policy",
    "I confirm the above is true",
    "I have read and accept the terms and conditions",
    "I certify that my answers are true and complete to the best of my knowledge",
    "I understand that a false statement may lead to my application being rejected or my employment being terminated",
    "I consent to Kelpie Pay processing my personal data",
    "I agree that Kelpie Pay may keep a record of my application for 2 years",
    "I acknowledge the candidate privacy notice",
    "I authorize Kelpie Pay to contact my references",
    "I consent to a background check",
    "I understand that this role is based in Pune and needs 3 days a week in the office",
    "I agree to take part in a video interview",
    "I confirm that I am over 18",
    "I accept the code of conduct",
    "I agree to receive email about this application",
    "I declare that this application is my own work",
];

#[tokio::test]
async fn a_box_that_states_a_legal_fact_waits_for_the_candidate_and_a_consent_box_is_ticked()
-> Outcome {
    let app = App::ready().await?;
    let (legal, form) = sent(&app, &boxes(&LEGAL)).await?;
    assert_eq!(form["runs"][0]["status"], "waiting_for_user", "{form:#}");
    let asked = labels(&form).into_iter();
    let asked: Vec<String> = asked.map(|label| label.replace(" (India)", "")).collect();
    assert_eq!(asked, LEGAL);
    let (_, form) = sent(&app, &boxes(&CONSENT)).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    let went = app.sent()?;
    for (at, label) in CONSENT.iter().enumerate() {
        assert_eq!(went.value(&format!("extra_{at}")), Some("1"), "{label}");
    }
    let grid = boxes(&["I consent to National Grid processing my personal data"]);
    let grid = app
        .application_at("National Grid", "greenhouse", &with(&grid))
        .await?;
    let form = app.applied(&grid).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    let still = app.form(&legal).await?;
    assert_eq!(still["runs"][0]["status"], "waiting_for_user");
    app.close_chrome().await
}

#[tokio::test]
async fn a_list_with_1_way_to_confirm_a_legal_fact_waits_for_the_candidate() -> Outcome {
    let app = App::ready().await?;
    let lists = json!([
        { "t": "list", "label": "Please confirm", "options": ["I confirm that I have never committed a crime"] },
        { "t": "list", "label": "I confirm that I live in India", "options": ["I confirm"] },
        { "t": "list", "label": "Do you accept our terms?", "options": ["I accept"] },
    ]);
    let (id, form) = sent(&app, &lists).await?;
    let asked = ["Please confirm", "I confirm that I live in India"];
    assert_eq!(labels(&form), asked, "{form:#}");
    for (question, says) in form["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .zip(["I confirm that I have never committed a crime", "I confirm"])
    {
        answer(&app, question, says).await?;
    }
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    app.close_chrome().await
}

#[tokio::test]
async fn a_text_a_number_and_a_date_with_the_same_words_are_3_questions() -> Outcome {
    let app = App::ready().await?;
    let label = "Badge for the first morning";
    let mut waiting = Vec::new();
    for (kind, says) in [
        ("text", "In 3 weeks"),
        ("number", "21"),
        ("date", "2027-02-01"),
    ] {
        let (id, form) = sent(&app, &json!([{ "t": kind, "label": label }])).await?;
        assert_eq!(labels(&form), [label]);
        assert_eq!(form["questions"][0]["kind"], kind);
        waiting.push((id, form, says));
    }
    for (at, (id, form, says)) in waiting.iter().enumerate() {
        let before = app.form(id).await?;
        assert_eq!(before["questions"][0]["answer"], Value::Null);
        assert_eq!(runs(&before), 1);
        answer(&app, &form["questions"][0], says).await?;
        let form = app.ended(id).await?;
        assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
        let went = app.ats.sent();
        assert_eq!(went.len(), at + 1);
        assert_eq!(went[at].value("extra_0"), Some(*says));
    }
    let (_, form) = sent(
        &app,
        &json!([{ "t": "text", "label": label, "of": "another job" }]),
    )
    .await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    let went = app.ats.sent();
    assert_eq!(went[3].value("extra_0"), Some("In 3 weeks"));
    app.close_chrome().await
}

#[tokio::test]
async fn one_choice_and_several_choices_of_the_same_list_are_2_questions() -> Outcome {
    let app = App::ready().await?;
    let mut waiting = Vec::new();
    for (list, kind) in [("list", "choice"), ("lists", "choices")] {
        let options = ["Red", "Green", "Blue"];
        let field =
            json!([{ "t": list, "label": "Which badge colours suit you?", "options": options }]);
        let (id, form) = sent(&app, &field).await?;
        assert_eq!(form["questions"][0]["kind"], kind, "{form:#}");
        waiting.push((id, form));
    }
    for (at, says) in ["Green", "Blue"].into_iter().enumerate() {
        let (id, form) = &waiting[at];
        answer(&app, &form["questions"][0], says).await?;
        let form = app.ended(id).await?;
        assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
        let went = app.ats.sent();
        assert_eq!(
            (went.len(), went[at].value("extra_0")),
            (at + 1, Some(says))
        );
    }
    app.close_chrome().await
}

#[tokio::test]
async fn an_answer_that_an_older_version_kept_for_a_list_fills_it_and_is_asked_no_more() -> Outcome
{
    let app = App::ready().await?;
    let list = |of: &str| json!([{ "t": "lists", "label": "Which badge colours suit you?", "options": ["Red", "Green"], "of": of }]);
    let (_, form) = sent(&app, &list("a job")).await?;
    let key = form["questions"][0]["key"].as_str().unwrap_or_default();
    let key = key.to_owned();
    let as_before = move |db: &Connection| {
        let old =
            "UPDATE questions SET kind = NULL, answer = 'Green', answered_at = 1 WHERE key = ?1";
        Ok(db.execute(old, [key])?)
    };
    assert_eq!(app.ctx.store.write(as_before).await?, 1);
    let (_, form) = sent(&app, &list("another job")).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    assert_eq!(app.sent()?.value("extra_0"), Some("Green"));
    let badge = |kind: &str| json!([{ "t": kind, "label": "Badge for the first morning" }]);
    let (_, form) = sent(&app, &badge("text")).await?;
    let key = form["questions"][0]["key"].clone();
    let as_before = |db: &Connection| {
        let old = "UPDATE questions SET kind = NULL, answer = 'In 3 weeks', answered_at = 1 WHERE kind = 'text'";
        Ok(db.execute(old, [])?)
    };
    assert_eq!(app.ctx.store.write(as_before).await?, 1);
    let (id, form) = sent(&app, &badge("date")).await?;
    let question = &form["questions"][0];
    assert_eq!(
        (&question["key"], &question["kind"]),
        (&key, &json!("date"))
    );
    answer(&app, question, "2027-02-01").await?;
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    app.close_chrome().await
}

#[tokio::test]
async fn the_same_words_in_2_fields_of_1_form_are_2_questions() -> Outcome {
    let app = App::ready().await?;
    let fields = json!([
        { "t": "text", "label": "Code of your badge", "accept": "^A", "says": "It starts with A." },
        { "t": "text", "label": "Code of your badge", "accept": "^B", "says": "It starts with B." },
    ]);
    let (id, form) = sent(&app, &fields).await?;
    let asked = ["Code of your badge", "Code of your badge (2)"];
    assert_eq!(labels(&form), asked, "{form:#}");
    for (at, says) in ["A1", "B1"].into_iter().enumerate() {
        assert_eq!(runs(&app.form(&id).await?), 1);
        answer(&app, &form["questions"][at], says).await?;
    }
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    let went = app.sent()?;
    let went = ["extra_0", "extra_1"].map(|field| went.value(field));
    assert_eq!(went, [Some("A1"), Some("B1")]);
    app.close_chrome().await
}
