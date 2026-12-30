//! What a form asked the candidate. The questions are those of real forms, word for word
//! (`fixtures/apply/PROVENANCE.md`). No form is open here, so each run of a form is written as the app
//! writes it.

use findsyoujobs_store::applicant::{self, Asking};
use findsyoujobs_store::apply::{self, Kind, Refused, Status};
use serde_json::{Value, json};

use super::{FORM, Opened, Outcome, PAPER, ended};

/// The question of the form of `source` that starts with the given words.
fn captured(source: &str, starts: &str) -> Outcome<Asking> {
    let forms: Value =
        serde_json::from_str(include_str!("../../../../fixtures/apply/captured.json"))?;
    let forms = forms.as_array().into_iter().flatten();
    let forms = forms.filter(|form| {
        let url = form["source"].as_str();
        url.is_some_and(|url| url.contains(source))
    });
    let mut reads = forms.flat_map(|form| form["fields"].as_array().into_iter().flatten());
    let read = reads.find(|read| {
        let label = read["field"]["label"].as_str();
        label.is_some_and(|label| label.starts_with(starts))
    });
    let read = read.ok_or(format!("{source} asks no {starts}"))?;
    let label: String = serde_json::from_value(read["field"]["label"].clone())?;
    let options: Vec<String> = serde_json::from_value(read["options"].clone())?;
    Ok(Asking {
        words: label.to_lowercase(),
        label,
        kind: match options.is_empty() {
            true => Kind::Text,
            false => Kind::Choice,
        },
        options,
        nth: 0,
    })
}

fn non_compete() -> Outcome<Asking> {
    captured("airbnb", "Are you currently subject to any non-compete")
}

fn first_day() -> Outcome<Asking> {
    captured("yipitdata", "When is the earliest you can start")
}

fn degree() -> Outcome<Asking> {
    captured("instacart", "Do you have a degree")
}

impl Opened {
    /// Ends a run of the form of `id` that asked each of `asks`, and gives their keys.
    async fn asked(&self, id: &str, asks: Vec<(Asking, Option<Refused>)>) -> Outcome<Vec<String>> {
        let id = id.to_owned();
        let ask = move |db: &_| {
            let run = apply::start(db, &id, "an-operation", PAPER, FORM, 2)?;
            let mut keys = Vec::new();
            for (asking, refused) in asks {
                keys.push((applicant::ask(db, &asking, 3)?, refused));
            }
            apply::asks(db, &run, &keys)?;
            ended(db, &run, Status::WaitingForUser, Some("needs_answer"), 4)?;
            Ok(keys.into_iter().map(|(key, _)| key).collect())
        };
        Ok(self.store.write(ask).await?)
    }

    async fn call(&self, action: &str, id: &str) -> Outcome<Value> {
        Ok(self
            .dispatcher
            .dispatch(action, json!({ "id": id }))
            .await?)
    }

    async fn answer(&self, key: &str, answer: &str) -> Outcome {
        let input = json!({ "key": key, "answer": answer });
        self.dispatcher.dispatch("applicant.answer", input).await?;
        Ok(())
    }
}

#[tokio::test]
async fn a_form_shows_what_it_asked_in_its_own_order_with_the_answer_it_refused() -> Outcome {
    let app = Opened::queued().await?;
    let refused = Refused {
        answer: "Soon".to_owned(),
        error: "Enter a date.".to_owned(),
    };
    let asks = vec![
        (first_day()?, Some(refused)),
        (non_compete()?, None),
        (degree()?, None),
    ];
    let keys = app.asked(&app.id, asks).await?;
    app.answer(&keys[2], "Yes").await?;
    let form = app.call("apply.get", &app.id).await?;
    let questions = form["questions"].as_array().ok_or("no questions")?;
    let shown: Vec<_> = questions.iter().map(|one| &one["key"]).collect();
    assert_eq!(shown, [&keys[0], &keys[1], &keys[2]]);
    assert_eq!(
        questions[0]["refused"],
        json!({ "answer": "Soon", "error": "Enter a date." })
    );
    assert_eq!(questions[0]["kind"], "text");
    assert_eq!(questions[1]["kind"], "choice");
    assert_eq!(questions[1]["options"], json!(["Yes", "No"]));
    let open: Vec<_> = questions.iter().map(|one| &one["is_open"]).collect();
    assert_eq!(open, [&json!(true), &json!(true), &json!(false)]);
    assert_eq!(questions[2]["answer"], "Yes");
    Ok(())
}
