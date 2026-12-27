//! Each form keeps its own asks: 1 answer never spoils another form, and no answer sends a form that
//! the candidate took over or whose resume is old.

use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_fake_llm::Reply;
use serde_json::{Value, json};

use super::answers::{answer, labels};
use super::{App, Outcome, RESUME};

const SHIFT: &str = "Which shift can you work?";
const LICENCE: &str = "What is your driving licence number?";

fn runs(form: &Value) -> usize {
    form["runs"].as_array().map_or(0, Vec::len)
}

/// Sends the form of `scenario` once, which ends with 1 question.
async fn asked(app: &App, scenario: &str, label: &str) -> Outcome<(String, Value)> {
    let id = app.application("greenhouse", scenario).await?;
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "waiting_for_user", "{form:#}");
    assert_eq!(labels(&form), [label]);
    let question = form["questions"][0].clone();
    Ok((id, question))
}

async fn details(app: &App, label: &str) -> Outcome<Vec<Value>> {
    let applicant = app.call("applicant.get", json!({})).await?;
    let all = applicant["questions"].as_array().ok_or("no questions")?;
    let of = all.iter().filter(|one| one["label"] == label);
    Ok(of.cloned().collect())
}

async fn card(app: &App, id: &str) -> Outcome<Value> {
    let application = app.call("applications.get", json!({ "id": id })).await?;
    Ok(application["card"].clone())
}

#[tokio::test]
async fn the_same_words_with_another_list_are_another_question_with_its_own_answer() -> Outcome {
    let app = App::ready().await?;
    let (day, days) = asked(&app, "officea", SHIFT).await?;
    let (hour, hours) = asked(&app, "officeb", SHIFT).await?;
    assert_eq!(days["options"], json!(["Day shift", "Night shift"]));
    assert_eq!(hours["options"], json!(["Mornings", "Evenings", "Any"]));
    let still = app.form(&day).await?;
    assert_eq!(still["questions"][0]["options"], days["options"]);
    answer(&app, &hours, "Evenings").await?;
    let form = app.ended(&hour).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    let still = app.form(&day).await?;
    assert_eq!((runs(&still), &still["going"]), (1, &Value::Null));
    assert_eq!(still["questions"][0]["answer"], Value::Null);
    answer(&app, &days, "Night shift").await?;
    let form = app.ended(&day).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    assert_eq!((runs(&form), app.ats.sent().len()), (2, 2));
    let kept = details(&app, SHIFT).await?;
    let mut kept: Vec<_> = kept
        .iter()
        .filter_map(|one| one["answer"].as_str())
        .collect();
    kept.sort_unstable();
    assert_eq!(kept, ["Evenings", "Night shift"]);
    app.close_chrome().await
}

#[tokio::test]
async fn an_answer_saved_while_another_form_runs_stays_and_sends_both_forms() -> Outcome {
    let app = App::ready().await?;
    let (first, question) = asked(&app, "licence", LICENCE).await?;
    let second = app.application("greenhouse", "unknown").await?;
    app.call("apply.start", json!({ "id": second })).await?;
    app.until(&second, |form| form["runs"][0]["status"] == "filling")
        .await?;
    answer(&app, &question, "MH12 0001").await?;
    for id in [&first, &second] {
        let form = app.ended(id).await?;
        assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    }
    assert_eq!(details(&app, LICENCE).await?[0]["answer"], "MH12 0001");
    app.close_chrome().await
}

#[tokio::test]
async fn a_form_the_candidate_took_over_goes_out_only_when_they_send_it() -> Outcome {
    let app = App::ready().await?;
    let (own, question) = asked(&app, "licence", LICENCE).await?;
    answer(&app, &question, "MH12").await?;
    let refused = app.ended(&own).await?;
    assert_eq!(refused["questions"][0]["is_open"], true, "{refused:#}");
    let taken = app.call("apply.take_over", json!({ "id": own })).await?;
    assert_eq!(taken["is_taken_over"], true);
    let other = app.application("greenhouse", "unknown").await?;
    let form = app.applied(&other).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "MH12 fits it");
    assert_eq!(details(&app, LICENCE).await?[0]["sends"], json!([]));
    answer(&app, &question, "MH12 0001").await?;
    let still = app.form(&own).await?;
    assert_eq!((runs(&still), &still["going"]), (2, &Value::Null));
    assert_eq!(app.ats.sent().len(), 1);
    assert_eq!(card(&app, &own).await?["form"], "answered");
    let form = app.applied(&own).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    assert_eq!(form["is_taken_over"], false);
    app.close_chrome().await
}

#[tokio::test]
async fn a_question_names_each_form_that_its_answer_sends_and_not_the_one_it_stands_in() -> Outcome
{
    let app = App::ready().await?;
    let (first, question) = asked(&app, "licence", LICENCE).await?;
    assert_eq!(question["sends"], json!([]), "its own form says so itself");
    let (_, second) = asked(&app, "unknown", LICENCE).await?;
    assert_eq!(second["sends"], json!(["Kelpie Pay"]));
    let both = json!(["Kelpie Pay", "Kelpie Pay"]);
    assert_eq!(details(&app, LICENCE).await?[0]["sends"], both);
    app.call("apply.take_over", json!({ "id": first })).await?;
    assert_eq!(
        details(&app, LICENCE).await?[0]["sends"],
        json!(["Kelpie Pay"])
    );
    app.close_chrome().await
}

#[tokio::test]
async fn the_last_answer_does_not_send_a_resume_that_is_older_than_the_candidates() -> Outcome {
    let app = App::ready().await?;
    let (id, question) = asked(&app, "unknown", LICENCE).await?;
    change_resume(&app).await?;
    assert_eq!(details(&app, LICENCE).await?[0]["sends"], json!([]));
    answer(&app, &question, "MH12 0001").await?;
    let form = app.form(&id).await?;
    assert_eq!((runs(&form), &form["going"]), (1, &Value::Null));
    let card = card(&app, &id).await?;
    assert_eq!(
        (&card["form"], &card["resume"]),
        (&json!("answered"), &json!("out_of_date"))
    );
    assert_eq!(app.ats.sent().len(), 0);
    app.close_chrome().await
}

#[tokio::test]
async fn a_file_the_form_refuses_is_no_question() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "paper").await?;
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "not_submitted", "{form:#}");
    assert_eq!(form["runs"][0]["code"], "submit_refused");
    assert_eq!(
        form["runs"][0]["detail"],
        "Resume/CV: This file is not accepted."
    );
    assert_eq!(form["questions"], json!([]));
    assert_eq!(card(&app, &id).await?["form"], "not_sent");
    app.close_chrome().await
}

#[tokio::test]
async fn after_its_own_last_try_the_app_asks_the_candidate() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "city").await?;
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "waiting_for_user", "{form:#}");
    assert_eq!(labels(&form), ["Location (City)"]);
    let refused = &form["questions"][0]["refused"];
    assert_eq!(refused["error"], "We have no office there.");
    assert_eq!(app.ats.sent().len(), 0);
    answer(&app, &form["questions"][0], "Mumbai").await?;
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    app.close_chrome().await
}

#[tokio::test]
async fn the_questions_stand_in_the_order_of_the_form() -> Outcome {
    let app = App::untold().await?;
    let id = app.application("greenhouse", "unknown").await?;
    let form = app.applied(&id).await?;
    let asked = labels(&form);
    let order = [
        "Country",
        "Are you legally authorized to work in India?",
        "Will you now or in the future require visa sponsorship to work in India?",
        "Do you have 8+ years of experience with Kafka?",
        "What is your notice period, in days?",
        "What is your expected annual CTC, in LPA?",
        "Did you use AI tools to write this application?",
        LICENCE,
    ];
    let known: Vec<_> = order
        .into_iter()
        .filter(|one| asked.iter().any(|own| own == one))
        .collect();
    assert!(known.len() > 5, "{asked:?}");
    assert_eq!(asked, known);
    app.close_chrome().await
}

#[tokio::test]
async fn a_form_stopped_while_it_waits_for_a_model_says_so_and_no_restart_sends_it() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "open").await?;
    app.llm
        .script(Reply::new(429, &[("retry-after", "600")]).chunk("{}"));
    app.call("apply.start", json!({ "id": id })).await?;
    let form = app
        .until(&id, |form| !form["going"]["waits_for"].is_null())
        .await?;
    assert_eq!(card(&app, &id).await?["form"], "filling");
    let operation = &form["going"]["operation_id"];
    app.call("operations.cancel", json!({ "id": operation }))
        .await?;
    let form = app.form(&id).await?;
    assert_eq!(form["runs"][0]["status"], "cancelled", "{form:#}");
    let stopped = card(&app, &id).await?;
    assert_eq!(
        (&stopped["form"], &stopped["waits_for"]),
        (&json!("stopped"), &Value::Null)
    );
    let app = app.restarted().await?;
    let form = app.form(&id).await?;
    assert_eq!((runs(&form), &form["going"]), (1, &Value::Null));
    assert_eq!(app.ats.sent().len(), 0);
    app.close_chrome().await
}

/// Saves the candidate's resume with another line, so every tailored one is older.
async fn change_resume(app: &App) -> Outcome {
    let markdown = RESUME.replace("40 services", "41 services");
    let resume = json!({ "markdown": markdown, "source_format": "typed", "source_filename": null });
    app.call("resume.save", resume).await?;
    Ok(())
}

#[tokio::test]
async fn an_answer_saved_as_a_run_ends_still_sends_the_form() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "unknown").await?;
    let late = "CREATE TRIGGER late BEFORE UPDATE OF state ON operations
        WHEN old.kind = 'apply' AND new.state = 'failed'
        BEGIN UPDATE questions SET answer = 'MH12 0001', answered_at = 1 WHERE answer IS NULL; END";
    let install = move |db: &findsyoujobs_store::Connection| Ok(db.execute_batch(late)?);
    app.ctx.store.write(install).await?;
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    assert_eq!((runs(&form), app.ats.sent().len()), (2, 1));
    app.close_chrome().await
}

#[tokio::test]
async fn a_run_whose_resume_got_old_goes_on_by_no_answer() -> Outcome {
    let app = App::ready().await?;
    let (_, question) = asked(&app, "licence", LICENCE).await?;
    let id = app.application("greenhouse", "unknown").await?;
    app.call("apply.start", json!({ "id": id })).await?;
    app.until(&id, |form| form["runs"][0]["status"] == "filling")
        .await?;
    change_resume(&app).await?;
    answer(&app, &question, "MH12 0001").await?;
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "waiting_for_user", "{form:#}");
    assert_eq!(runs(&form), 1);
    assert_eq!(card(&app, &id).await?["form"], "answered");
    assert_eq!(app.ats.sent().len(), 0);
    app.close_chrome().await
}

#[tokio::test]
async fn the_answer_that_a_form_refused_sends_it_no_second_time() -> Outcome {
    let app = App::ready().await?;
    let (id, question) = asked(&app, "licence", LICENCE).await?;
    answer(&app, &question, "none").await?;
    let form = app.ended(&id).await?;
    assert_eq!(form["questions"][0]["refused"]["answer"], "none");
    let again = json!({ "key": question["key"], "answer": "none" });
    let saved = app.call("applicant.answer", again).await?;
    assert_eq!(saved["sends"], json!([]));
    let form = app.form(&id).await?;
    assert_eq!((runs(&form), &form["going"]), (2, &Value::Null));
    app.close_chrome().await
}

#[tokio::test]
async fn an_archived_application_is_sent_by_no_answer_and_no_restart() -> Outcome {
    let app = App::ready().await?;
    let (away, _) = asked(&app, "unknown", LICENCE).await?;
    let (id, question) = asked(&app, "licence", LICENCE).await?;
    app.call("applications.archive", json!({ "id": away }))
        .await?;
    assert_eq!(app.form(&id).await?["questions"][0]["sends"], json!([]));
    answer(&app, &question, "MH12 0001").await?;
    app.ended(&id).await?;
    let app = app.restarted().await?;
    let still = app.form(&away).await?;
    assert_eq!((runs(&still), &still["going"]), (1, &Value::Null));
    assert_eq!(app.ats.sent().len(), 1);
    app.close_chrome().await
}

#[tokio::test]
async fn no_one_takes_over_a_form_while_the_app_fills_it() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "open").await?;
    let take = async || app.call("apply.take_over", json!({ "id": id })).await;
    app.call("apply.start", json!({ "id": id })).await?;
    let queued = take().await.map_err(|error| error.code());
    assert_eq!(queued.err(), Some(ErrorCode::FormOnItsWay));
    app.until(&id, |form| form["runs"][0]["status"] == "filling")
        .await?;
    let filling = take().await.map_err(|error| error.code());
    assert_eq!(filling.err(), Some(ErrorCode::FormOnItsWay));
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    assert_eq!(form["is_taken_over"], false);
    app.close_chrome().await
}

#[tokio::test]
async fn a_save_names_each_form_it_sends_the_one_on_its_way_too() -> Outcome {
    let app = App::ready().await?;
    let mut waiting = Vec::new();
    for (scenario, company) in [("licence", "Fake Beta"), ("unknown", "Fake Gamma")] {
        let (id, question) = asked(&app, scenario, LICENCE).await?;
        let of = id.clone();
        let name = move |db: &findsyoujobs_store::Connection| {
            let sql = "UPDATE jobs SET company = ?1
                WHERE id = (SELECT job_id FROM applications WHERE id = ?2)";
            Ok(db.execute(sql, (company, of))?)
        };
        app.ctx.store.write(name).await?;
        waiting.push((id, question));
    }
    app.queue.abort();
    let (beta, question) = &waiting[0];
    app.call("apply.start", json!({ "id": beta })).await?;
    let told = json!({ "key": question["key"], "answer": "MH12 0001" });
    let saved = app.call("applicant.answer", told).await?;
    assert_eq!(saved["sends"], json!(["Fake Beta", "Fake Gamma"]));
    let kept = saved["applicant"]["questions"].as_array();
    let is_kept = |one: &Value| one["label"] == LICENCE && one["answer"] == "MH12 0001";
    assert!(kept.is_some_and(|all| all.iter().any(is_kept)), "{saved:#}");
    let queued = app
        .call(
            "operations.list",
            json!({ "kind": "apply", "states": ["queued"] }),
        )
        .await?;
    assert_eq!(queued["total"], 2, "1 for each form");
    app.close_chrome().await
}
