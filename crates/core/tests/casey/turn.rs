use std::sync::mpsc;
use std::thread;

use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_fake_llm::{Received, Reply};
use findsyoujobs_store::Connection;
use findsyoujobs_store::jobs::{self, ScannedJob};
use serde_json::{Value, json};
use tokio::sync::watch;

use super::model::{connect_to, streamed, streamed_after};
use super::plan::{cards, plans, step};
use super::{App, NOW, Outcome, calls, code, job, says, shown, within};

/// The chat as the model reads it in 1 request, without the system text.
pub fn told(request: &Received) -> Outcome<Vec<(String, String)>> {
    let body = request.json()?;
    let messages = body["messages"].as_array().ok_or("no messages")?;
    let word = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let messages = messages.iter().skip(1);
    Ok(messages
        .map(|message| (word(&message["role"]), word(&message["content"])))
        .collect())
}

fn line(role: &str, text: &str, how: &str) -> (String, String, String) {
    (role.to_owned(), text.to_owned(), how.to_owned())
}

#[tokio::test]
async fn r13_3_a_turn_runs_each_call_in_order_and_ends_at_the_reply_without_1() -> Outcome {
    let app = App::new().await?;
    let job = app.job("Data-engineer").await?;
    let chat = app
        .asked(
            "Clean up my list",
            &[
                calls("I read your list.", "jobs.list", json!({})),
                calls(
                    "I put 1 job in the trash.",
                    "jobs.trash",
                    json!({ "id": job }),
                ),
                calls("I check it.", "jobs.get", json!({ "id": job })),
                says("1 job is in the trash."),
            ],
        )
        .await?;
    assert_eq!(
        shown(&chat),
        [
            line("user", "Clean up my list", ""),
            line("tool", "I read your list.", "done"),
            line("tool", "I put 1 job in the trash.", "done"),
            line("tool", "I check it.", "done"),
            line("casey", "1 job is in the trash.", ""),
        ]
    );
    let kept = app.call("jobs.get", json!({ "id": job })).await?;
    assert!(kept["trashed_at"].is_i64(), "{kept}");
    let requests = app.fake.requests();
    let third = told(&requests[2])?;
    assert_eq!(third[0], ("user".to_owned(), "Clean up my list".to_owned()));
    let call: Value = serde_json::from_str(&third[1].1)?;
    assert_eq!(
        call["call"]["tool"], "jobs.list",
        "the model reads its own calls: {third:?}"
    );
    assert!(
        third[2].1.contains(&job),
        "and what each one returned: {third:?}"
    );
    let last = &third.last().ok_or("no last message")?.1;
    assert!(
        last.contains("autopilot"),
        "the last message says what the chat allows: {last}"
    );
    Ok(())
}

#[tokio::test]
async fn a_chat_takes_the_first_line_of_its_first_message_as_its_name_up_to_the_last_whole_word()
-> Outcome {
    let sixty = "Find software jobs in Bengaluru and score the 2 newest ones.";
    assert_eq!(sixty.len(), 60);
    let word = "n".repeat(61);
    for (text, name) in [
        ("Find jobs\nin Pune", "Find jobs"),
        (sixty, sixty),
        (&format!("{sixty} Then stop."), sixty),
        (
            &sixty.replace("2 newest", "20 newest"),
            "Find software jobs in Bengaluru and score the 20 newest",
        ),
        (&word, &word[..60]),
    ] {
        let app = App::new().await?;
        let chat = app.asked(text, &[says("Yes.")]).await?;
        assert_eq!(chat["card"]["title"], name, "{text:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r13_4_the_9th_call_of_a_turn_does_not_run() -> Outcome {
    let app = App::new().await?;
    let looks: Vec<String> = (1..=9)
        .map(|step| calls(&format!("Step {step}."), "settings.get", json!({})))
        .collect();
    let chat = app.asked("Loop", &looks).await?;
    let shown = shown(&chat);
    assert_eq!(shown.len(), 10);
    assert_eq!(shown[8], line("tool", "Step 8.", "done"));
    assert_eq!(shown[9], line("casey", "", "too_many_calls"));
    Ok(())
}

#[tokio::test]
async fn r13_4_the_model_gets_40_messages_and_6_000_characters_of_a_result() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    for message in 1..=25 {
        app.fake
            .script(streamed(&says(&format!("Answer {message}."))));
        app.send(&chat, &format!("Question {message}.")).await?;
        app.rested(&chat).await?;
    }
    let last = app.fake.requests().pop().ok_or("no request")?;
    let messages = told(&last)?;
    assert_eq!(messages[0].1, says("Answer 5."), "{messages:?}");
    assert_eq!(messages.len(), 40);

    let notes = "n".repeat(10_000);
    let log = json!({ "title": "Data engineer", "company": "Kelpie Pay", "stage": "applied", "applied_at": 0, "text": "We run payments.", "notes": notes });
    let logged = app.call("applications.add_manual", log).await?;
    app.asked(
        "Read it",
        &[
            calls(
                "I read.",
                "applications.get",
                json!({ "id": logged["card"]["id"] }),
            ),
            says("Read."),
        ],
    )
    .await?;
    let read = returned(&app)?;
    let notes = read["notes"].as_str().ok_or("no notes")?;
    assert!(notes.ends_with("nnn... (the rest is left out)"), "{notes}");
    assert_eq!(read["card"], logged["card"]);
    Ok(())
}

/// What the model reads of the last tool, which has at most 6,000 characters.
fn returned(app: &App) -> Outcome<Value> {
    let last = app.fake.requests().pop().ok_or("no request")?;
    let messages = told(&last)?;
    let mut results = messages
        .iter()
        .filter_map(|(_, text)| text.split_once("returned]\n"));
    let (_, result) = results.next_back().ok_or("no result")?;
    let result = result.split("\n\n").next().unwrap_or_default();
    assert!(result.chars().count() <= 6_000, "{result}");
    Ok(serde_json::from_str(result)?)
}

#[tokio::test]
async fn r13_1_a_long_list_still_names_the_jobs_to_score_and_the_price() -> Outcome {
    let app = App::new().await?;
    let keep = |db: &Connection| {
        db.execute_batch(
            "INSERT INTO resume (id, markdown, version, source_format, updated_at)
            VALUES (1, '# Asha', 1, 'typed', 0);",
        )?;
        (1..=60).try_for_each(|number| {
            let long = ScannedJob {
                description: "We run payments on Kafka and Postgres. ".repeat(10),
                posted_at: Some(NOW),
                ..job(&format!("Data-engineer-{number}"))
            };
            jobs::insert(db, &long, NOW).map(|_| ())
        })
    };
    app.ctx.store.write(keep).await?;
    let look = [calls("I look.", "jobs.list", json!({})), says("60 jobs.")];
    app.asked("What is new?", &look).await?;
    let read = returned(&app)?;
    let whole = app.call("jobs.list", json!({})).await?;
    assert_eq!(whole["to_score"].as_array().map(Vec::len), Some(60));
    assert_eq!(read["to_score"], whole["to_score"]);
    assert_eq!(read["price"], whole["price"]);
    let rows = read["jobs"].as_array().ok_or("no jobs")?;
    let left = whole["jobs"].as_array().ok_or("no jobs")?.len() + 1 - rows.len();
    assert!(rows.len() > 3, "{read}");
    assert_eq!(
        rows.last(),
        Some(&json!(format!("{left} more are left out")))
    );
    Ok(())
}

#[tokio::test]
async fn r13_3_a_reply_that_is_no_reply_gets_1_more_try_that_says_why() -> Outcome {
    let app = App::new().await?;
    let chat = app
        .asked("Hello", &["Sure!".to_owned(), says("Hello.")])
        .await?;
    assert_eq!(shown(&chat)[1..], [line("casey", "Hello.", "")]);
    let second = told(&app.fake.requests()[1])?;
    let [.., (_, wrong), (role, why)] = second.as_slice() else {
        return Err("the model got too little".into());
    };
    assert_eq!(wrong, "Sure!");
    assert_eq!(role, "user");
    assert!(why.contains("the reply has no JSON object"), "{why}");

    let chat = app
        .asked("Hello", &["Sure!".to_owned(), "Yes!".to_owned()])
        .await?;
    assert_eq!(shown(&chat)[1..], [line("casey", "", "agent_unparseable")]);
    assert_eq!(app.fake.requests().len(), 4);
    Ok(())
}

#[tokio::test]
async fn r13_7_what_casey_queues_is_the_agents_and_names_the_turn() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    app.fake.script(streamed(&calls(
        "I test it.",
        "llm.providers.test",
        json!({ "provider": "openrouter" }),
    )));
    app.fake.script(streamed("ok"));
    app.fake.script(streamed(&says("It works.")));
    app.send(&chat, "Does my model work?").await?;
    app.rested(&chat).await?;
    let read = |db: &Connection| {
        let mut rows = db.prepare("SELECT kind, requested_by, parent_id, id FROM operations")?;
        let rows = rows.query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?;
        Ok(rows.collect::<Result<Vec<(String, String, Option<String>, String)>, _>>()?)
    };
    let rows = app.ctx.store.read(read).await?;
    let [
        (chat, by_casey, None, turn),
        (test, by_it_too, Some(parent), _),
    ] = rows.as_slice()
    else {
        return Err(format!("not a turn and its test: {rows:?}").into());
    };
    assert_eq!((chat.as_str(), by_casey.as_str()), ("chat", "agent"));
    assert_eq!((test.as_str(), by_it_too.as_str()), ("llm_test", "agent"));
    assert_eq!(parent, turn);
    let last = told(&app.fake.requests().pop().ok_or("no request")?)?;
    assert!(
        last[2].1.contains("1 llm_test succeeded"),
        "Casey reads how it ended: {last:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_stop_ends_the_turn_and_the_work_it_queued() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    app.fake.script(streamed(&calls(
        "I test it.",
        "llm.providers.test",
        json!({ "provider": "openrouter" }),
    )));
    let (held, reached, _release) = Reply::stream().hold();
    app.fake.script(held);
    app.send(&chat, "Does my model work?").await?;
    reached.await?;
    let running = app.call("chats.get", json!({ "id": chat })).await?;
    assert_eq!(running["card"]["mood"], "think");
    assert_eq!(shown(&running)[1], line("tool", "I test it.", "running"));
    let turn = running["card"]["turn"]["operation_id"].clone();
    app.call("operations.cancel", json!({ "id": turn })).await?;
    let stopped = app.rested(&chat).await?;
    assert_eq!(
        shown(&stopped)[1..],
        [
            line("tool", "I test it.", "stopped"),
            line("casey", "", "turn_stopped"),
        ]
    );
    let none_goes_on = async {
        app.fake.until_a_client_left().await?;
        let mut events = app.ctx.events.subscribe();
        let goes_on = json!({ "states": ["running", "queued"] });
        while app.call("operations.list", goes_on.clone()).await?["total"] != 0 {
            events.recv().await?;
        }
        Ok(())
    };
    within(none_goes_on).await?;
    let list = app
        .call("operations.list", json!({ "states": ["cancelled"] }))
        .await?;
    assert_eq!(list["total"], 2, "{list}");
    Ok(())
}

async fn stop(app: &App, chat: &str) -> Outcome<Value> {
    let running = app.call("chats.get", json!({ "id": chat })).await?;
    let turn = &running["card"]["turn"]["operation_id"];
    app.call("operations.cancel", json!({ "id": turn })).await?;
    app.rested(chat).await
}

#[tokio::test]
async fn a_stop_before_the_first_step_leaves_a_line_that_the_user_stopped_casey() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    let (held, reached, _release) = Reply::stream().hold();
    app.fake.script(held);
    app.send(&chat, "Hello").await?;
    reached.await?;
    let stopped = stop(&app, &chat).await?;
    assert_eq!(
        shown(&stopped),
        [line("user", "Hello", ""), line("casey", "", "turn_stopped")]
    );
    app.fake.script(streamed(&says("Hello.")));
    app.send(&chat, "Go on").await?;
    let answered = app.rested(&chat).await?;
    assert_eq!(shown(&answered)[3], line("casey", "Hello.", ""));
    let last = told(&app.fake.requests().pop().ok_or("no request")?)?;
    assert!(last[0].1.contains("turn_stopped"), "{last:?}");
    Ok(())
}

/// Casey's plan to score 1 job and then to count the jobs. The score waits, because the user's limit for a day is $0.
async fn scores_at_the_limit(app: &App) -> Outcome<String> {
    app.application("An older job").await?;
    let long = ScannedJob {
        description: "We run payments on Kafka and Postgres.\n".repeat(40),
        ..job("Data engineer")
    };
    let keep = move |db: &Connection| jobs::insert(db, &long, NOW);
    let job = app.ctx.store.write(keep).await?;
    app.call("settings.update", json!({ "spend_limit_day_usd": 0.0 }))
        .await?;
    let list = app.call("jobs.list", json!({})).await?;
    let of_1 = json!({ "jobs": [job], "price": list["price"] });
    let plan = [("Score the job", "scoring.run"), ("Count", "jobs.list")];
    Ok(plans("I score it.", &plan, of_1))
}

async fn waiting(app: &App) -> Outcome<Value> {
    let waits = json!({ "states": ["waiting"] });
    Ok(app.call("operations.list", waits).await?["total"].take())
}

#[tokio::test]
async fn a_stop_while_casey_waits_for_credits_says_so_and_stops_the_work_that_waits_too() -> Outcome
{
    let app = App::new().await?;
    let chat = app.chat().await?;
    app.fake.script(streamed(&scores_at_the_limit(&app).await?));
    app.fake.script(refused(402));
    app.send(&chat, "Score the job").await?;
    app.until(&chat, |chat| chat["card"]["turn"]["state"] == "waiting")
        .await?;
    assert_eq!(waiting(&app).await?, 2, "the turn and its score");
    let stopped = stop(&app, &chat).await?;
    assert_eq!(
        shown(&stopped)[1..],
        [
            line("tool", "I score it.", "stopped"),
            line("casey", "", "turn_stopped"),
        ]
    );
    assert_eq!(
        cards(&stopped),
        [[
            step("Score the job", "scoring.run", "stopped"),
            step("Count", "jobs.list", "todo"),
        ]]
    );
    assert_eq!(waiting(&app).await?, 0);
    Ok(())
}

#[tokio::test]
async fn a_stop_that_comes_after_the_answer_changes_nothing() -> Outcome {
    let app = App::new().await?;
    let replies = [
        scores_at_the_limit(&app).await?,
        says("It waits for your limit."),
    ];
    let chat = app.asked("Score the job", &replies).await?;
    assert_eq!(chat["waits_for"]["reason"], "spend_limit_day", "{chat}");
    let turn = &chat["messages"][1]["turn_id"];
    app.call("operations.cancel", json!({ "id": turn })).await?;
    let id = json!({ "id": chat["card"]["id"] });
    assert_eq!(app.call("chats.get", id).await?, chat);
    assert_eq!(waiting(&app).await?, 1);
    Ok(())
}

/// Asks Casey to score 1 job at a limit of $0, and holds the store in the first write after which `sql`
/// counts a row. Returns the chat, its turn, and what lets the store go on.
async fn held_at(app: &App, sql: &'static str) -> Outcome<(String, String, mpsc::Sender<()>)> {
    let chat = app.chat().await?;
    app.fake.script(streamed(&scores_at_the_limit(app).await?));
    app.fake.script(streamed(&says("It waits for your limit.")));
    let (writes, mut written) = watch::channel(false);
    let (release, released) = mpsc::channel::<()>();
    app.ctx.store.before_commit(move |db| {
        if db.query_row(sql, [], |row| row.get(0)) == Ok(1) {
            writes.send_replace(true);
            while released.recv().is_ok() {}
        }
    })?;
    app.send(&chat, "Score the job").await?;
    within(async { Ok(written.wait_for(|written| *written).await.map(|_| ())?) }).await?;
    let running = app.call("chats.get", json!({ "id": chat })).await?;
    let turn = running["card"]["turn"]["operation_id"].as_str();
    Ok((chat, turn.ok_or("no turn")?.to_owned(), release))
}

const ANSWERS: &str = "SELECT count(*) FROM chat_messages WHERE body = 'It waits for your limit.'";
const SCORES: &str = "SELECT count(*) FROM operations WHERE kind = 'score'";

/// Fails unless the chat ends with Casey's answer and the score that Casey queued still waits.
async fn goes_on_with_its_score(app: &App, chat: &str) -> Outcome {
    app.until_idle().await?;
    let answered = app.rested(chat).await?;
    let answer = line("casey", "It waits for your limit.", "");
    assert_eq!(shown(&answered).last(), Some(&answer));
    assert_eq!(waiting(app).await?, 1);
    Ok(())
}

#[tokio::test]
async fn a_stop_while_the_app_saves_the_answer_changes_nothing() -> Outcome {
    let app = App::new().await?;
    let (chat, turn, release) = held_at(&app, ANSWERS).await?;
    app.ctx.runner.cancel(&turn).await?;
    drop(release);
    goes_on_with_its_score(&app, &chat).await
}

#[tokio::test]
async fn a_stop_after_the_saved_answer_and_before_the_turn_s_end_changes_nothing() -> Outcome {
    let app = App::new().await?;
    let (chat, turn, release) = held_at(&app, ANSWERS).await?;
    let mut events = app.ctx.events.subscribe();
    drop(release);
    let saved = thread::spawn(move || events.blocking_recv());
    saved.join().map_err(|_| "the wait broke")??;
    app.ctx.runner.cancel(&turn).await?;
    goes_on_with_its_score(&app, &chat).await
}

#[tokio::test]
async fn a_stop_while_casey_reads_what_the_user_wrote_after_the_answer_stops_the_score() -> Outcome
{
    let app = App::new().await?;
    let chat = app.chat().await?;
    let (answer, answers, release) = Reply::stream().hold();
    let (held, reached, _release) = Reply::stream().hold();
    app.fake.script(streamed(&scores_at_the_limit(&app).await?));
    app.fake
        .script(streamed_after(answer, &says("It waits for your limit.")));
    app.fake.script(held);
    app.send(&chat, "Score the job").await?;
    answers.await?;
    app.send(&chat, "Never mind").await?;
    release.send(()).map_err(|()| "the server left")?;
    reached.await?;
    let stopped = stop(&app, &chat).await?;
    assert_eq!(
        shown(&stopped)[3..],
        [
            line("casey", "It waits for your limit.", ""),
            line("casey", "", "turn_stopped"),
        ]
    );
    assert_eq!(waiting(&app).await?, 0);
    Ok(())
}

#[tokio::test]
async fn a_stop_that_comes_as_casey_queues_a_score_stops_the_score() -> Outcome {
    let app = App::new().await?;
    let (chat, turn, release) = held_at(&app, SCORES).await?;
    app.ctx.runner.cancel(&turn).await?;
    for _ in 0..2 {
        app.call("chats.get", json!({ "id": chat })).await?;
    }
    drop(release);
    app.until_idle().await?;
    let stopped = app.rested(&chat).await?;
    let stop = line("casey", "", "turn_stopped");
    assert_eq!(shown(&stopped).last(), Some(&stop));
    assert_eq!(waiting(&app).await?, 0);
    Ok(())
}

#[tokio::test]
async fn a_chat_deleted_while_casey_works_leaves_no_score_that_waits() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    let (held, reached, _release) = Reply::stream().hold();
    app.fake.script(streamed(&scores_at_the_limit(&app).await?));
    app.fake.script(held);
    app.send(&chat, "Score the job").await?;
    reached.await?;
    assert_eq!(waiting(&app).await?, 1);
    app.call("chats.delete", json!({ "id": chat })).await?;
    app.until_idle().await?;
    assert_eq!(waiting(&app).await?, 0);
    Ok(())
}

#[tokio::test]
async fn a_message_sent_while_casey_answers_is_answered_in_the_same_turn() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    let (held, reached, release) = Reply::stream().hold();
    app.fake.script(streamed_after(held, &says("Hello.")));
    app.fake.script(streamed(&says("Pune it is.")));
    app.send(&chat, "Hello").await?;
    reached.await?;
    app.send(&chat, "I live in Pune").await?;
    release.send(()).map_err(|()| "the server left")?;
    let chat = app.rested(&chat).await?;
    assert_eq!(
        shown(&chat),
        [
            line("user", "Hello", ""),
            line("user", "I live in Pune", ""),
            line("casey", "Hello.", ""),
            line("casey", "Pune it is.", ""),
        ]
    );
    let list = app
        .call("operations.list", json!({ "kind": "chat" }))
        .await?;
    assert_eq!(list["total"], 1, "{list}");
    Ok(())
}

/// The provider refuses the call, as OpenRouter does.
fn refused(status: u16) -> Reply {
    Reply::new(status, &[])
        .chunk(json!({ "error": { "message": "No.", "code": status } }).to_string())
}

#[tokio::test]
async fn a_turn_that_waited_for_credits_goes_on_from_the_step_it_was_at() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    app.fake
        .script(streamed(&calls("I look.", "settings.get", json!({}))));
    app.fake.script(refused(402));
    app.send(&chat, "What is my language?").await?;
    let waits = app
        .until(&chat, |chat| !chat["waits_for"].is_null())
        .await?;
    assert_eq!(waits["waits_for"]["reason"], "credits_out");
    assert_eq!(waits["card"]["turn"]["state"], "waiting");
    app.fake.script(streamed(&says("English.")));
    connect_to(&app.fake, &app.ctx).await?;
    let chat = app.rested(&chat).await?;
    assert_eq!(
        shown(&chat)[1..],
        [
            line("tool", "I look.", "done"),
            line("casey", "English.", "")
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_turn_that_fails_says_why_in_the_chat_and_the_next_message_asks_again() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    app.fake.script(refused(401));
    app.send(&chat, "Hello").await?;
    let failed = app.rested(&chat).await?;
    assert_eq!(shown(&failed)[1], line("casey", "", "auth_failed"));
    assert_eq!(failed["card"]["last_error"], "auth_failed");
    app.fake.script(streamed(&says("Hello.")));
    app.send(&chat, "Again").await?;
    let answered = app.rested(&chat).await?;
    assert_eq!(shown(&answered)[3], line("casey", "Hello.", ""));
    Ok(())
}

#[tokio::test]
async fn a_turn_that_the_app_s_end_cut_off_shows_so_and_the_next_message_goes_on() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    app.fake.script(streamed(&calls(
        "I test it.",
        "llm.providers.test",
        json!({ "provider": "openrouter" }),
    )));
    let (held, reached, _release) = Reply::stream().hold();
    app.fake.script(held);
    app.send(&chat, "Does my model work?").await?;
    reached.await?;
    let app = app.restarted().await?;
    let left = app.rested(&chat).await?;
    assert_eq!(shown(&left)[1], line("tool", "I test it.", "stopped"));
    app.fake.script(streamed(&says("I don't know yet.")));
    app.send(&chat, "And?").await?;
    app.rested(&chat).await?;
    let last = told(&app.fake.requests().pop().ok_or("no request")?)?;
    assert!(last[2].1.contains("was cut off"), "{last:?}");
    Ok(())
}

#[tokio::test]
async fn r13_14_a_chat_needs_a_model_of_its_own_and_keeps_no_message_without_1() -> Outcome {
    let app = App::new().await?;
    app.call(
        "llm.routes.set",
        json!({ "kind": "chat", "provider": "openrouter", "model": "chat-model" }),
    )
    .await?;
    app.asked("Hello", &[says("Hello.")]).await?;
    let request = app.fake.requests().pop().ok_or("no request")?.json()?;
    assert_eq!(request["model"], "chat-model");
    app.call("llm.routes.set", json!({ "kind": "chat" }))
        .await?;
    let chat = app.chat().await?;
    assert_eq!(
        code(app.send(&chat, "Hello").await),
        Some(ErrorCode::NoModel)
    );
    let chat = app.call("chats.get", json!({ "id": chat })).await?;
    assert_eq!(chat["messages"], json!([]));
    assert_eq!(chat["card"]["mood"], "calm");
    Ok(())
}

#[tokio::test]
async fn the_first_message_names_the_chat_until_the_user_does() -> Outcome {
    let app = App::new().await?;
    let long = format!("Find {}\nand more", "backend ".repeat(20));
    let chat = app.asked(&long, &[says("Yes.")]).await?;
    let title = chat["card"]["title"].as_str().ok_or("no title")?;
    assert_eq!(title.chars().count(), 60);
    let id = chat["card"]["id"].as_str().ok_or("no id")?;
    app.call("chats.rename", json!({ "id": id, "title": "Berlin" }))
        .await?;
    app.fake.script(streamed(&says("Yes.")));
    app.send(id, "And in Pune?").await?;
    assert_eq!(app.rested(id).await?["card"]["title"], "Berlin");
    app.call("chats.delete", json!({ "id": id })).await?;
    let sent = app.send(id, "Hello").await;
    assert_eq!(code(sent), Some(ErrorCode::UnknownChat));
    Ok(())
}

#[tokio::test]
async fn casey_knows_the_chats_job_and_what_the_user_looks_at() -> Outcome {
    let app = App::new().await?;
    let job = app.job("Data-engineer").await?;
    let about = app.call("chats.new", json!({ "job_id": job })).await?;
    let id = about["id"].as_str().ok_or("no id")?;
    app.fake.script(streamed(&says("Yes.")));
    let sees = json!({ "screen": "discover", "job_id": job, "application_id": null });
    let asks = json!({ "id": id, "text": "Is it fair?", "sees": sees });
    app.call("chats.send", asks).await?;
    app.rested(id).await?;
    let request = app.fake.requests().pop().ok_or("no request")?;
    let said = &told(&request)?[0].1;
    assert!(said.contains("Data-engineer at Kelpie Pay"), "{said}");
    assert!(said.contains("\"screen\":\"discover\""), "{said}");
    Ok(())
}
