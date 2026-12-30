//! Forms with fields that no copy of a real form has: the same words over other kinds of field.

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

fn runs(form: &Value) -> usize {
    form["runs"].as_array().map_or(0, Vec::len)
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
