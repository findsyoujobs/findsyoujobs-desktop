//! Forms with fields that no copy of a real form has: boxes that state a fact, and the same words over
//! other kinds of field.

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

const FACTS: [&str; 35] = [
    "I swear that I have never been held in a jail or a prison",
    "I confirm that no police case is open against me",
    "I have never been taken into custody by the police",
    "I confirm that I have no FIR registered against me",
    "I have never been found guilty of a crime in any country",
    "I confirm that I hold a clean police clearance certificate",
    "I have never been charged with theft, fraud or assault",
    "I confirm that I am not on any government sanctions list",
    "I hold a valid H-1B visa for this job",
    "I confirm that I need no visa to work in this country",
    "I am allowed to work in India with no restriction",
    "I am a citizen of India",
    "I confirm that my nationality is Indian",
    "I have lived in this country for the last 10 years",
    "I confirm that I am a resident of India for tax",
    "I hold a valid passport of this country",
    "I confirm that my Aadhaar number is active",
    "I confirm that my PAN is linked to my Aadhaar",
    "My national identity number is current",
    "I confirm that the pay I named is my true current pay",
    "I have never earned less than the wage I wrote on this form",
    "I confirm that I was never dismissed for misconduct",
    "I have never been deported or refused entry",
    "I confirm that I have never overstayed a visa",
    "I am not a U.S. person under ITAR",
    "I confirm that I have no unspent conviction",
    "I have never been arrested, even if the case was dropped",
    "I confirm that I hold a valid work permit for this job",
    "I am paid less than 20 LPA",
    "I authorize Kelpie Pay to contact my references",
    "I consent to a background check",
    "I confirm that I am over 18",
    "I agree to take part in a video interview",
    "I agree to the privacy policy and I have never been arrested",
    "I consent to Mango Pay processing the answers I gave above",
];

const CONSENT: [&str; 35] = [
    "I agree to the privacy policy of this application",
    "I consent to the company keeping the answers I typed",
    "I acknowledge that I have read the candidate notice",
    "I certify that the details on this form are my own",
    "I confirm that I want to apply for this role",
    "I accept the terms of this application form",
    "I have read the job description in full",
    "I understand that a person will read this application",
    "I declare that I completed this form myself",
    "I attest that I chose to send this application",
    "I agree that the company may email me about this role",
    "I consent to a recruiter calling the phone number I gave",
    "I acknowledge the cookie notice on this careers site",
    "I certify that I attached the resume I meant to send",
    "I confirm that I have read the instructions above",
    "I accept that this form is the way to apply",
    "I have read the equal opportunity statement",
    "I understand that sending this form starts my application",
    "I declare that I am the person named on this form",
    "I agree to the processing of this application",
    "I consent to storage of this form until the role is filled",
    "I acknowledge that I can ask the company to delete this form",
    "I certify that I am applying of my own choice",
    "I confirm that I have reviewed every page of this form",
    "I accept the applicant privacy notice",
    "I have read how the company uses applicant data",
    "I understand that this application is for 1 job only",
    "I declare that the files I attached are mine",
    "I agree to be contacted about this application",
    "I consent to Kelpie Pay processing the answers I gave above",
    "I agree to the privacy policy",
    "I have read and accept the terms and conditions",
    "I certify that my answers are true and complete to the best of my knowledge",
    "I agree that Kelpie Pay may keep a record of my application for 2 years",
    "I authorize Kelpie Pay to keep my data",
];

#[tokio::test]
async fn a_box_that_a_rule_does_not_know_waits_for_the_candidate_and_a_consent_box_is_ticked()
-> Outcome {
    let app = App::ready().await?;
    let (waiting, form) = sent(&app, &boxes(&FACTS)).await?;
    assert_eq!(form["runs"][0]["status"], "waiting_for_user", "{form:#}");
    let asked = labels(&form).into_iter();
    let asked: Vec<String> = asked.map(|label| label.replace(" (India)", "")).collect();
    assert_eq!(asked, FACTS);
    let (_, form) = sent(&app, &boxes(&CONSENT)).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    let went = app.sent()?;
    for (at, label) in CONSENT.iter().enumerate() {
        assert_eq!(went.value(&format!("extra_{at}")), Some("1"), "{label}");
    }
    let still = app.form(&waiting).await?;
    assert_eq!(still["runs"][0]["status"], "waiting_for_user");
    app.close_chrome().await
}

#[tokio::test]
async fn a_box_that_only_agrees_asks_with_the_words_around_it_and_its_answer_stays_with_them()
-> Outcome {
    let app = App::ready().await?;
    let arrested =
        json!([{ "t": "tick", "label": "I confirm", "above": "I have never been arrested." }]);
    let (id, form) = sent(&app, &arrested).await?;
    let whole = "I have never been arrested. I confirm";
    assert_eq!(labels(&form), [whole], "{form:#}");
    answer(&app, &form["questions"][0], "Yes").await?;
    assert_eq!(app.ended(&id).await?["runs"][0]["status"], "submitted");
    let again = json!([
        { "t": "text", "label": "Team", "optional": true },
        { "t": "tick", "label": "I confirm", "above": "I have never been arrested.", "of": "another job" },
    ]);
    let (_, form) = sent(&app, &again).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    let others = json!([
        { "t": "tick", "label": "I accept", "above": "Please read our privacy policy." },
        { "t": "tick", "label": "I confirm", "above": "I am a citizen of India." },
        { "t": "tick", "label": "I agree to the privacy policy", "below": "I have no police case against me." },
    ]);
    let (_, form) = sent(&app, &others).await?;
    let asked = [
        "I am a citizen of India. I confirm",
        "I agree to the privacy policy I have no police case against me.",
    ];
    assert_eq!(labels(&form), asked, "{form:#}");
    assert_eq!(form["runs"][0]["detail"], asked.join("; "));
    let list = json!([{ "t": "list", "label": "Please confirm", "above": "I have never been married.", "options": ["I confirm"] }]);
    let (_, form) = sent(&app, &list).await?;
    let asked = ["I have never been married. Please confirm"];
    assert_eq!(labels(&form), asked, "{form:#}");
    app.close_chrome().await
}

#[tokio::test]
async fn a_list_with_1_way_to_agree_waits_for_the_candidate_unless_it_is_plain_consent() -> Outcome
{
    let app = App::ready().await?;
    let lists = json!([
        { "t": "list", "label": "Please confirm", "options": ["I confirm that I have never committed a crime"] },
        { "t": "list", "label": "I confirm that I live in India", "options": ["I confirm"] },
        { "t": "list", "label": "I confirm that no police case is open against me", "options": ["Yes", "No"] },
        { "t": "list", "label": "Do you accept our terms?", "options": ["I accept"] },
        { "t": "list", "label": "Do you agree to our privacy policy?", "options": ["No", "Yes"] },
    ]);
    let (id, form) = sent(&app, &lists).await?;
    let asked = [
        "Please confirm",
        "I confirm that I live in India",
        "I confirm that no police case is open against me",
    ];
    assert_eq!(labels(&form), asked, "{form:#}");
    for (question, says) in form["questions"].as_array().into_iter().flatten().zip([
        "I confirm that I have never committed a crime",
        "I confirm",
        "Yes",
    ]) {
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
