//! What the candidate's answers do. The questions are those of real forms, word for word
//! (`fixtures/apply/PROVENANCE.md`). No form is open here, so each run of a form is written as the app
//! writes it.

use findsyoujobs_core::apply::page::OpenPage;
use findsyoujobs_core::dispatch::{ACTIONS, Caller, Ctx, Turn, call};
use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_store::applicant::{self, Asking};
use findsyoujobs_store::applications::{self, Stage};
use findsyoujobs_store::apply::{self, End, EvidenceFrom, Kind, Refused, Status};
use findsyoujobs_store::chats::Level;
use findsyoujobs_store::ops::RequestedBy;
use serde_json::{Value, json};

use super::{Opened, Outcome, ended, queued, started};

const BETA: &str = "Fake Beta";
const GAMMA: &str = "Fake Gamma";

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
    async fn another(&self, company: &'static str) -> Outcome<String> {
        let id = self.store.write(move |db| queued(db, company)).await?;
        Ok(id.ok_or("no application")?)
    }

    /// Ends a run of the form of `id` that asked each of `asks`, and gives their keys.
    async fn asked(&self, id: &str, asks: Vec<(Asking, Option<Refused>)>) -> Outcome<Vec<String>> {
        let id = id.to_owned();
        let ask = move |db: &_| {
            let run = started(db, &id, 2)?;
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

    /// Saves an answer, and gives the employers whose form the app says it sends.
    async fn answer(&self, key: &str, answer: &str) -> Outcome<Value> {
        let input = json!({ "key": key, "answer": answer });
        let saved = self.dispatcher.dispatch("applicant.answer", input).await?;
        Ok(saved["sends"].clone())
    }

    /// The applications whose form the app is about to fill.
    async fn on_the_way(&self) -> Outcome<Vec<String>> {
        let read = |db: &findsyoujobs_store::Connection| {
            let mut query = db.prepare(
                "SELECT application_id FROM operations WHERE kind = 'apply' AND state = 'queued'
                ORDER BY rowid",
            )?;
            let ids = query.query_map([], |row| row.get(0))?;
            Ok(ids.collect::<Result<_, _>>()?)
        };
        Ok(self.store.read(read).await?)
    }

    /// Whether the run on its way sends the form, and who asked for it.
    async fn next_run(&self) -> Outcome<(bool, String)> {
        let read = |db: &findsyoujobs_store::Connection| {
            let next = "SELECT input ->> 'sends', requested_by FROM operations
                WHERE kind = 'apply' AND state = 'queued'";
            Ok(db.query_row(next, [], |row| Ok((row.get(0)?, row.get(1)?)))?)
        };
        Ok(self.store.read(read).await?)
    }

    /// The employers that Applicant details names beside the question `key`.
    async fn named(&self, key: &str) -> Outcome<Value> {
        let details = self.dispatcher.dispatch("applicant.get", json!({})).await?;
        let mut questions = details["questions"].as_array().into_iter().flatten();
        let question = questions.find(|one| one["key"] == key);
        Ok(question.ok_or("no question")?["sends"].clone())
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

#[tokio::test]
async fn the_last_answer_sends_the_form_and_no_earlier_one_does() -> Outcome {
    let app = Opened::queued().await?;
    let asks = vec![(first_day()?, None), (non_compete()?, None)];
    let keys = app.asked(&app.id, asks).await?;
    let card = app.application().await?["card"].clone();
    assert_eq!(
        (&card["form"], &card["open_questions"]),
        (&json!("questions"), &json!(2))
    );
    app.stands_after_years(true).await?;
    assert_eq!(app.answer(&keys[0], "In 3 weeks").await?, json!([]));
    assert!(app.on_the_way().await?.is_empty());
    assert_eq!(app.application().await?["card"]["open_questions"], 1);
    assert_eq!(app.answer(&keys[1], "No").await?, json!(["Kelpie Pay"]));
    assert_eq!(app.on_the_way().await?, [app.id.as_str()]);
    assert_eq!(app.form().await?, "filling");
    let card = app.application().await?["card"].clone();
    assert_eq!([&card["needs_user"], &card["is_settled"]], [false, false]);
    assert_eq!(app.answer(&keys[1], "No").await?, json!(["Kelpie Pay"]));
    assert_eq!(app.on_the_way().await?.len(), 1, "it is on its way already");
    Ok(())
}

#[tokio::test]
async fn one_answer_sends_each_form_that_waits_for_it_alone_and_names_its_employer() -> Outcome {
    let app = Opened::queued().await?;
    let (beta, gamma) = (app.another(BETA).await?, app.another(GAMMA).await?);
    let keys = app.asked(&beta, vec![(first_day()?, None)]).await?;
    let same = app.asked(&gamma, vec![(first_day()?, None)]).await?;
    assert_eq!(keys, same, "2 forms that ask the same share a question");
    let two = vec![(first_day()?, None), (degree()?, None)];
    app.asked(&app.id, two).await?;
    assert_eq!(app.named(&keys[0]).await?, json!([BETA, GAMMA]));
    let form = app.call("apply.get", &beta).await?;
    let others = &form["questions"][0]["sends"];
    assert_eq!(*others, json!([GAMMA]), "its own form says so itself");
    let sends = app.answer(&keys[0], "In 3 weeks").await?;
    assert_eq!(sends, json!([BETA, GAMMA]));
    assert_eq!(app.on_the_way().await?, [beta, gamma]);
    let nobody = app.answer("nobody asked", "x").await;
    let nobody = nobody.map_err(|error| error.to_string()).err();
    assert!(nobody.is_some_and(|error| error.contains("nobody asked")));
    Ok(())
}

#[tokio::test]
async fn the_answer_that_the_form_refused_does_not_send_it_again() -> Outcome {
    let app = Opened::queued().await?;
    let refused = Refused {
        answer: "Soon".to_owned(),
        error: "Enter a date.".to_owned(),
    };
    let keys = app
        .asked(&app.id, vec![(first_day()?, Some(refused))])
        .await?;
    assert_eq!(app.answer(&keys[0], "Soon").await?, json!([]));
    assert!(app.on_the_way().await?.is_empty());
    assert_eq!(app.form().await?, "questions");
    let sends = app.answer(&keys[0], "1 February 2027").await?;
    assert_eq!(sends, json!(["Kelpie Pay"]));
    assert_eq!(app.on_the_way().await?, [app.id.as_str()]);
    Ok(())
}

#[tokio::test]
async fn no_answer_sends_a_form_that_is_the_candidates_or_whose_application_moved_on() -> Outcome {
    for (moved, shown) in [
        ("taken over", json!("answered")),
        ("behind the resume", json!("answered")),
        ("archived", json!("answered")),
        ("rejected", Value::Null),
        ("applied", Value::Null),
    ] {
        let app = Opened::queued().await?;
        let keys = app.asked(&app.id, vec![(non_compete()?, None)]).await?;
        let stage = match moved {
            "rejected" => Some(Stage::Rejected),
            "applied" => Some(Stage::Applied),
            _ => None,
        };
        if let Some(stage) = stage {
            app.write(move |db, id| {
                applications::change_stage(db, id, stage, RequestedBy::User, 5)
            })
            .await?;
        }
        if moved == "taken over" {
            let form = app.call("apply.take_over", &app.id).await?;
            assert_eq!(form["is_taken_over"], true);
        }
        if moved == "archived" {
            app.call("applications.archive", &app.id).await?;
        }
        if moved == "behind the resume" {
            for markdown in ["# Asha", "# Asha Verma"] {
                let resume = json!({ "markdown": markdown, "source_format": "typed",
                    "source_filename": null });
                app.dispatcher.dispatch("resume.save", resume).await?;
            }
        }
        assert_eq!(app.named(&keys[0]).await?, json!([]), "{moved}");
        assert_eq!(app.answer(&keys[0], "No").await?, json!([]), "{moved}");
        assert!(app.on_the_way().await?.is_empty(), "{moved}");
        assert_eq!(app.form().await?, shown, "{moved}");
        findsyoujobs_core::apply::recover(&app.ctx).await?;
        assert!(app.on_the_way().await?.is_empty(), "{moved}, and a restart");
    }
    Ok(())
}

#[tokio::test]
async fn a_form_taken_over_is_the_apps_again_when_the_candidate_sends_it_and_not_before() -> Outcome
{
    let app = Opened::queued().await?;
    app.call("apply.take_over", &app.id).await?;
    let form = app.call("apply.start", &app.id).await?;
    assert_eq!(form["is_taken_over"], false);
    assert_eq!(app.on_the_way().await?, [app.id.as_str()]);
    let input = json!({ "id": app.id });
    let taken = app.dispatcher.dispatch("apply.take_over", input).await;
    let taken = taken.map_err(|error| error.code()).err();
    assert_eq!(taken, Some(ErrorCode::FormOnItsWay));
    Ok(())
}

fn casey(app: &Opened, level: Level) -> Ctx {
    let turn = Turn {
        operation_id: "a-turn".to_owned(),
        level,
        page: OpenPage::default(),
    };
    Ctx {
        caller: Caller::Agent(turn),
        ..app.ctx.clone()
    }
}

#[tokio::test]
async fn casey_reads_how_a_form_ended_and_none_of_the_words_of_its_page() -> Outcome {
    let app = Opened::queued().await?;
    let refused = |db: &_, id: &str| {
        let run = started(db, id, 2)?;
        let end = End {
            status: Status::NotSubmitted,
            code: Some("submit_refused".to_owned()),
            detail: "Dear Asha, your form needs corrections".to_owned(),
            final_url: String::new(),
            evidence_from: Some(EvidenceFrom::Page),
            evidence: "Missing entry for required field: Name".to_owned(),
        };
        apply::end(db, &run, &end, 3).map(drop)
    };
    app.write(refused).await?;
    for (ctx, is_user) in [
        (app.ctx.clone(), true),
        (casey(&app, Level::Autopilot), false),
    ] {
        let of = json!({ "id": app.id });
        let form = call(ACTIONS, ctx.clone(), "apply.get", of.clone()).await?;
        let run = &form["runs"][0];
        assert_eq!(
            [&run["status"], &run["code"]],
            ["not_submitted", "submit_refused"]
        );
        let application = call(ACTIONS, ctx, "applications.get", of).await?;
        let tried = &application["history"][0]["form"];
        assert_eq!(tried["code"], "submit_refused");
        for words in [&run["detail"], &run["evidence"], &tried["evidence"]] {
            assert_eq!(words != "", is_user, "{words}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn a_form_that_is_sent_ends_the_wait_for_a_referral_and_one_that_is_only_filled_does_not()
-> Outcome {
    for (level, stage, sends, by) in [
        (None, "queued", true, "user"),
        (Some(Level::Autopilot), "queued", true, "agent"),
        (Some(Level::NoSending), "seeking_referral", false, "agent"),
    ] {
        let app = Opened::queued().await?;
        app.write(|db, id| {
            applications::change_stage(db, id, Stage::SeekingReferral, RequestedBy::User, 5)
        })
        .await?;
        let caller = level.map_or(app.ctx.clone(), |level| casey(&app, level));
        call(ACTIONS, caller, "apply.start", json!({ "id": app.id })).await?;
        let application = app.application().await?;
        assert_eq!(application["card"]["stage"], stage, "{level:?}");
        assert_eq!(app.next_run().await?, (sends, by.to_owned()), "{level:?}");
    }
    Ok(())
}

#[tokio::test]
async fn a_restart_sends_the_answered_form_whose_run_the_end_of_the_app_cut_off() -> Outcome {
    let app = Opened::queued().await?;
    let keys = app.asked(&app.id, vec![(non_compete()?, None)]).await?;
    app.answer(&keys[0], "No").await?;
    app.write(|db, _| {
        db.execute_batch("UPDATE operations SET state = 'interrupted' WHERE kind = 'apply'")?;
        Ok(())
    })
    .await?;
    assert!(app.on_the_way().await?.is_empty());
    findsyoujobs_core::apply::recover(&app.ctx).await?;
    assert_eq!(app.on_the_way().await?, [app.id.as_str()]);
    Ok(())
}

#[tokio::test]
async fn r13_18_an_answer_from_casey_sends_a_form_only_when_casey_may_apply() -> Outcome {
    for (level, is_on, sends) in [
        (Level::Autopilot, true, true),
        (Level::Autopilot, false, false),
        (Level::NoSending, true, false),
    ] {
        let app = Opened::queued().await?;
        let keys = app.asked(&app.id, vec![(non_compete()?, None)]).await?;
        let switch = json!({ "autopilot_apply": is_on });
        app.dispatcher.dispatch("settings.update", switch).await?;
        let input = json!({ "key": keys[0], "answer": "No" });
        let saved = call(ACTIONS, casey(&app, level), "applicant.answer", input).await?;
        let named = match sends {
            true => json!(["Kelpie Pay"]),
            false => json!([]),
        };
        assert_eq!(saved["sends"], named, "{level:?}, switch {is_on}");
        let next = app.next_run().await?;
        assert_eq!(next, (sends, "agent".to_owned()), "{level:?}, {is_on}");
    }
    Ok(())
}

#[tokio::test]
async fn r13_18_an_answer_to_a_form_that_was_only_filled_fills_it_again_and_sends_nothing()
-> Outcome {
    let app = Opened::queued().await?;
    let keys = app.asked(&app.id, vec![(non_compete()?, None)]).await?;
    app.write(|db, _| {
        db.execute("UPDATE apply_runs SET sends = 0", [])?;
        Ok(())
    })
    .await?;
    assert_eq!(app.named(&keys[0]).await?, json!([]));
    assert_eq!(app.answer(&keys[0], "No").await?, json!([]));
    assert_eq!(app.next_run().await?, (false, "user".to_owned()));
    Ok(())
}

#[tokio::test]
async fn r11_7_a_half_typed_answer_stays_and_goes_in_no_form() -> Outcome {
    let app = Opened::queued().await?;
    let keys = app.asked(&app.id, vec![(non_compete()?, None)]).await?;
    let draft = async |key: &str, draft: &str| {
        let input = json!({ "key": key, "draft": draft });
        let kept = app.dispatcher.dispatch("applicant.draft", input).await;
        kept.map(drop).map_err(|error| error.code())
    };
    for words in ["Ye", ""] {
        assert_eq!(draft(&keys[0], words).await, Ok(()));
        let asked = &app.call("apply.get", &app.id).await?["questions"][0];
        let held = [&asked["draft"], &asked["is_open"], &asked["answer"]];
        assert_eq!(held, [&json!(words), &json!(true), &Value::Null]);
    }
    draft(&keys[0], "Ye")
        .await
        .map_err(|code| code.to_string())?;
    let beta = app.another(BETA).await?;
    app.asked(&beta, vec![(non_compete()?, None)]).await?;
    assert_eq!(app.on_the_way().await?, Vec::<String>::new());
    let of = json!({ "id": app.id });
    let read = call(
        ACTIONS,
        casey(&app, Level::Autopilot),
        "apply.get",
        of.clone(),
    )
    .await?;
    assert_eq!(read["questions"][0]["draft"], Value::Null, "Casey reads it");

    let unknown = draft("no question", "Ye").await;
    let long = draft(&keys[0], &"y".repeat(2_001)).await;
    assert_eq!(
        [unknown, long],
        [
            Err(ErrorCode::UnknownQuestion),
            Err(ErrorCode::InvalidInput)
        ]
    );
    app.answer(&keys[0], "Yes").await?;
    let asked = &app.call("apply.get", &app.id).await?["questions"][0];
    assert_eq!(
        [&asked["answer"], &asked["draft"]],
        [&json!("Yes"), &Value::Null]
    );
    Ok(())
}
