//! Questions of real forms on how much the candidate can do, and on a degree, which an employer
//! verifies. The fixture page asks them in the words of `fixtures/apply/captured.json`.

use findsyoujobs_fake_llm::{Received, Reply};
use serde_json::{Value, json};

use super::answers::labels;
use super::any_form::with;
use super::model::streamed;
use super::{App, Outcome, answer, questions};

/// A question that a real form asked, as a field of the fixture page.
fn captured(source: &str, starts: &str) -> Outcome<Value> {
    let forms: Value =
        serde_json::from_str(include_str!("../../../../fixtures/apply/captured.json"))?;
    let forms = forms.as_array().into_iter().flatten();
    let asks = forms.filter(|form| {
        form["source"]
            .as_str()
            .is_some_and(|url| url.contains(source))
    });
    let mut reads = asks.flat_map(|form| form["fields"].as_array().into_iter().flatten());
    let read = reads.find(|read| {
        let label = read["field"]["label"].as_str();
        label.is_some_and(|label| label.starts_with(starts))
    });
    let read = read.ok_or(format!("{source} asks no {starts}"))?;
    let options = &read["options"];
    let kind = if options == &json!([]) {
        "text"
    } else {
        "list"
    };
    Ok(json!({ "t": kind, "label": read["field"]["label"], "options": options }))
}

/// What a model says when it proves only the degree, with `proof`.
fn said(received: &Received, proof: &str) -> Reply {
    let says = |question: &Value| {
        let label = question["question"].as_str().unwrap_or_default();
        let (said, evidence) = match label {
            _ if label.contains("Oracle Database") => (json!("5+ years"), ""),
            _ if label.contains("AI agentic") => (json!("5"), ""),
            _ if label.contains("degree in") => (json!("Yes"), proof),
            _ => return answer(question),
        };
        json!({ "answer": said, "evidence": evidence })
    };
    let answers = questions(received).into_iter().map(|question| {
        let mut said = says(&question);
        said["id"] = question["id"].clone();
        said
    });
    streamed(&json!({ "answers": answers.collect::<Vec<_>>() }).to_string())
}

#[tokio::test]
async fn a_threshold_needs_no_proof_and_a_degree_does() -> Outcome {
    let app = App::ready().await?;
    let fields = json!([
        captured("BoschGroup", "How many years of hands-on experience")?,
        captured("convera", "How many years of experience")?,
        captured("instacart", "Do you have a degree")?,
    ]);
    let [oracle, agentic, degree] = [0, 1, 2].map(|at| fields[at]["label"].clone());
    let scenario = with(&fields);
    app.llm.otherwise(|received| said(received, ""));
    let id = app.application("greenhouse", &scenario).await?;
    let form = app.applied(&id).await?;
    assert_eq!(json!(labels(&form)), json!([degree]), "{form:#}");
    let requests = app.llm.requests();
    let asked: Vec<Value> = requests.iter().flat_map(questions).collect();
    for (label, is_marked) in [(oracle, true), (agentic, true), (degree, false)] {
        let mut asked = asked.iter().filter(|one| one["question"] == label);
        let one = asked.next().ok_or(format!("no model read {label}"))?;
        assert_eq!(one["threshold"] == true, is_marked, "{label}");
    }
    app.llm
        .otherwise(|received| said(received, "B.Tech Computer Science, COEP, 2018"));
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    let sent = app.sent()?;
    let sent = ["extra_0", "extra_1", "extra_2"].map(|field| sent.value(field));
    assert_eq!(sent, [Some("5+ years"), Some("5"), Some("Yes")]);
    app.close_chrome().await
}
