use std::cell::Cell;
use std::error::Error;
use std::pin::pin;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use findsyoujobs_fake_llm::{Received, Reply};
use findsyoujobs_store::Connection;
use findsyoujobs_store::jobs::{self, ScannedJob};
use findsyoujobs_store::ops::State;
use futures_util::FutureExt;
use serde_json::{Value, json};
use tokio::runtime::Builder;
use tokio::sync::{oneshot, watch};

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

type Line = (String, String, String);

fn line(role: &str, text: &str, how: &str) -> Line {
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
    came(reached).await?;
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
    came(reached).await?;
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

async fn scores(app: &App) -> Outcome<String> {
    app.application("An older job").await?;
    let long = ScannedJob {
        description: "We run payments on Kafka and Postgres.\n".repeat(40),
        ..job("Data engineer")
    };
    let keep = move |db: &Connection| jobs::insert(db, &long, NOW);
    let job = app.ctx.store.write(keep).await?;
    let list = app.call("jobs.list", json!({})).await?;
    let of_1 = json!({ "jobs": [job], "price": list["price"] });
    let plan = [("Score the job", "scoring.run"), ("Count", "jobs.list")];
    Ok(plans("I score it.", &plan, of_1))
}

async fn limit(app: &App, usd: f64) -> Result<Value, CoreError> {
    app.call("settings.update", json!({ "spend_limit_day_usd": usd }))
        .await
}

/// Casey's plan to score 1 job and then to count the jobs. The score waits, because the user's limit for a day is $0.
async fn scores_at_the_limit(app: &App) -> Outcome<String> {
    limit(app, 0.0).await?;
    scores(app).await
}

async fn score(app: &App) -> Outcome<Value> {
    let list = app
        .call("operations.list", json!({ "kind": "score" }))
        .await?;
    assert_eq!(list["total"], 1, "{list}");
    Ok(list["operations"][0]["state"].clone())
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
    app.until_idle().await?;
    let turn = &chat["messages"][1]["turn_id"];
    app.call("operations.cancel", json!({ "id": turn })).await?;
    let id = json!({ "id": chat["card"]["id"] });
    assert_eq!(app.call("chats.get", id).await?, chat);
    assert_eq!(waiting(&app).await?, 1);
    Ok(())
}

struct Held {
    written: watch::Receiver<bool>,
    release: mpsc::Sender<()>,
}

impl Held {
    fn at(app: &App, sql: &'static str) -> Outcome<Self> {
        let (writes, written) = watch::channel(false);
        let (release, released) = mpsc::channel::<()>();
        app.ctx.store.before_commit(move |db| {
            let rows = db.query_row(sql, [], |row| row.get(0));
            assert!(rows.is_ok(), "{sql}: {rows:?}");
            if rows == Ok(1) {
                writes.send_replace(true);
                assert!(released.recv().is_err(), "the test breaks this write");
            }
        })?;
        Ok(Self { written, release })
    }

    async fn reached(&mut self) -> Outcome {
        within(async {
            Ok(self
                .written
                .wait_for(|written| *written)
                .await
                .map(|_| ())?)
        })
        .await
    }

    fn breaks(self) -> Outcome {
        Ok(self.release.send(())?)
    }

    fn saved(self, app: &App) -> Outcome {
        let mut events = app.ctx.events.subscribe();
        drop(self.release);
        let told = thread::spawn(move || {
            let runtime = Builder::new_current_thread().enable_all().build();
            let runtime = runtime.map_err(|error| error.to_string())?;
            runtime
                .block_on(within(async { Ok(events.recv().await.map(|_| ())?) }))
                .map_err(|error| error.to_string())
        });
        Ok(told.join().map_err(|_| "the wait broke")??)
    }
}

const ANSWER: &str = "SELECT count(*) FROM chat_messages WHERE body = 'It waits for your limit.'";
const ANSWERED: &str = "SELECT count(*) = 2 FROM llm_calls WHERE kind = 'chat' AND state = 'ok'";
const QUEUED: &str = "SELECT count(*) FROM operations WHERE kind = 'score'";
const WAITS: &str = "SELECT count(*) FROM operations WHERE kind = 'chat' AND state = 'waiting'";
const CLAIMED: &str =
    "SELECT count(*) FROM operations WHERE kind = 'score' AND started_at IS NOT NULL";
const CALLED: &str = "SELECT count(*) FROM llm_calls WHERE kind = 'score'";
const BEGINS: &str = "SELECT count(*) FROM operations WHERE kind = 'chat' AND state = 'running'";
const ANY: &str = "SELECT 1";

async fn came(signal: oneshot::Receiver<()>) -> Outcome {
    within(async { Ok(signal.await?) }).await
}

struct Asked {
    chat: String,
    turn: String,
}

impl Asked {
    async fn of(app: &App, chat: String) -> Outcome<Self> {
        let running = app.call("chats.get", json!({ "id": chat })).await?;
        let turn = running["card"]["turn"]["operation_id"].as_str();
        let turn = turn.ok_or("no turn")?.to_owned();
        Ok(Self { chat, turn })
    }

    async fn stop(&self, app: &App) -> Outcome {
        within(async { Ok(app.ctx.runner.cancel(&self.turn).await?) }).await
    }

    /// Waits for the end of the turn, and returns its state.
    async fn turn_ends(&self, app: &App) -> Outcome<Value> {
        let of_turn = json!({ "id": self.turn });
        within(async {
            let mut events = app.ctx.events.subscribe();
            loop {
                let turn = app.call("operations.get", of_turn.clone()).await?;
                if !turn["finished_at"].is_null() {
                    return Ok(turn["state"].clone());
                }
                events.recv().await?;
            }
        })
        .await
    }

    async fn ends(&self, app: &App) -> Outcome<(Option<Line>, Value, Value)> {
        let turn = self.turn_ends(app).await?;
        let chat = app.rested(&self.chat).await?;
        Ok((shown(&chat).pop(), turn, score(app).await?))
    }

    async fn ends_with_its_answer(&self, app: &App, score: &str) -> Outcome {
        let answer = line("casey", "It waits for your limit.", "");
        let ends = (Some(answer), json!("succeeded"), json!(score));
        assert_eq!(self.ends(app).await?, ends);
        Ok(())
    }

    /// The turn ends with its Stop, and the score goes on to its own end.
    async fn leaves_the_score(&self, app: &App, scored: GoesOn) -> Outcome {
        let (last, turn, _) = self.ends(app).await?;
        let stop = line("casey", "", "turn_stopped");
        assert_eq!((last, turn), (Some(stop), json!("cancelled")));
        scored.send(()).map_err(|()| "the server left")?;
        app.until_idle().await?;
        assert_eq!(score(app).await?, "succeeded");
        Ok(())
    }

    async fn ends_with_its_stop(&self, app: &App) -> Outcome {
        app.until_idle().await?;
        let stop = line("casey", "", "turn_stopped");
        let ends = (Some(stop), json!("cancelled"), json!("cancelled"));
        assert_eq!(self.ends(app).await?, ends);
        Ok(())
    }
}

async fn asked_until(app: &App, plan: &str, held: &mut Held) -> Outcome<Asked> {
    let chat = app.chat().await?;
    app.fake.script(streamed(plan));
    app.fake.script(streamed(&says("It waits for your limit.")));
    app.send(&chat, "Score the job").await?;
    held.reached().await?;
    Asked::of(app, chat).await
}

#[tokio::test]
async fn a_stop_while_the_app_saves_the_answer_changes_nothing() -> Outcome {
    let app = App::new().await?;
    let plan = scores_at_the_limit(&app).await?;
    let mut held = Held::at(&app, ANSWER)?;
    let asked = asked_until(&app, &plan, &mut held).await?;
    asked.stop(&app).await?;
    drop(held);
    app.until_idle().await?;
    asked.ends_with_its_answer(&app, "waiting").await
}

#[tokio::test]
async fn a_stop_after_the_saved_answer_and_before_the_turn_s_end_changes_nothing() -> Outcome {
    let app = App::new().await?;
    let plan = scores_at_the_limit(&app).await?;
    let mut held = Held::at(&app, ANSWER)?;
    let asked = asked_until(&app, &plan, &mut held).await?;
    held.saved(&app)?;
    asked.stop(&app).await?;
    app.until_idle().await?;
    asked.ends_with_its_answer(&app, "waiting").await
}

type GoesOn = oneshot::Sender<()>;

async fn scored_while_casey_answers(app: &App) -> Outcome<(Asked, [GoesOn; 2])> {
    let (answer, answers, goes_on) = Reply::stream().hold();
    let answer = streamed_after(answer, &says("It waits for your limit."));
    let (asked, score) = scored_while(app, answer, answers).await?;
    Ok((asked, [goes_on, score]))
}

const SCORED: &str = "===SCORE===\n72\n===REASONS===\n- fit | You ran payments | \"We run payments\"\n\
    ===BREAKDOWN===\nData, senior\n===FACTORS===\ncore_stack: 0.9 | Kafka\n";

/// Scripts a score that the model gives once the test says so.
fn held_score(app: &App) -> (oneshot::Receiver<()>, GoesOn) {
    let (scored, scoring, score) = Reply::stream().hold();
    app.fake.script(streamed_after(scored, SCORED));
    (scoring, score)
}

/// Casey's score runs, and Casey waits for `answer`.
async fn scored_while(
    app: &App,
    answer: Reply,
    answers: oneshot::Receiver<()>,
) -> Outcome<(Asked, GoesOn)> {
    let chat = app.chat().await?;
    app.fake.script(streamed(&scores_at_the_limit(app).await?));
    app.fake.script(answer);
    let (scoring, score) = held_score(app);
    app.send(&chat, "Score the job").await?;
    came(answers).await?;
    limit(app, 3.0).await?;
    came(scoring).await?;
    Ok((Asked::of(app, chat).await?, score))
}

async fn held_in_the_answer(app: &App, answer: GoesOn) -> Outcome<Held> {
    let mut held = Held::at(app, ANSWER)?;
    answer.send(()).map_err(|()| "the server left")?;
    held.reached().await?;
    Ok(held)
}

#[tokio::test]
async fn a_stop_while_the_app_saves_the_answer_lets_a_score_that_runs_go_on() -> Outcome {
    let app = App::new().await?;
    let (asked, [answer, _score]) = scored_while_casey_answers(&app).await?;
    let held = held_in_the_answer(&app, answer).await?;
    asked.stop(&app).await?;
    drop(held);
    asked.ends_with_its_answer(&app, "running").await?;
    assert_eq!(app.fake.clients_left(), 0);
    Ok(())
}

#[tokio::test]
async fn a_stop_as_the_store_starts_a_score_ahead_of_the_answer_lets_it_go_on() -> Outcome {
    let app = App::new().await?;
    let plan = scores_at_the_limit(&app).await?;
    let (scored, scoring, _score) = Reply::stream().hold();
    let mut answered = Held::at(&app, ANSWERED)?;
    let asked = asked_until(&app, &plan, &mut answered).await?;
    app.fake.script(scored);
    let stopped = async {
        let mut claimed = Held::at(&app, CLAIMED)?;
        drop(answered);
        claimed.reached().await?;
        let (stopped, ()) = tokio::join!(asked.stop(&app), async { drop(claimed) });
        stopped
    };
    let (raised, stopped) = tokio::join!(limit(&app, 3.0), stopped);
    raised?;
    stopped?;
    asked.ends_with_its_answer(&app, "running").await?;
    came(scoring).await?;
    assert_eq!(app.fake.clients_left(), 0);
    Ok(())
}

#[tokio::test]
async fn a_stop_while_the_app_saves_the_answer_stops_the_score_once_the_store_refused_it() -> Outcome
{
    let app = App::new().await?;
    let (asked, [answer, _score]) = scored_while_casey_answers(&app).await?;
    let held = held_in_the_answer(&app, answer).await?;
    asked.stop(&app).await?;
    assert_eq!(score(&app).await?, "running");
    assert_eq!(app.fake.clients_left(), 0);
    held.breaks()?;
    asked.ends_with_its_stop(&app).await
}

#[tokio::test]
async fn a_stop_while_the_app_saves_an_answer_that_the_user_wrote_after_stops_the_score() -> Outcome
{
    let app = App::new().await?;
    let (asked, [answer, _score]) = scored_while_casey_answers(&app).await?;
    app.send(&asked.chat, "Never mind").await?;
    let held = held_in_the_answer(&app, answer).await?;
    asked.stop(&app).await?;
    drop(held);
    asked.ends_with_its_stop(&app).await?;
    assert_eq!(app.fake.requests().len(), 3, "Casey asked no more");
    Ok(())
}

#[tokio::test]
async fn a_stop_after_the_saved_answer_lets_a_score_that_runs_go_on() -> Outcome {
    let app = App::new().await?;
    let (asked, [answer, _score]) = scored_while_casey_answers(&app).await?;
    held_in_the_answer(&app, answer).await?.saved(&app)?;
    for _ in 0..2 {
        asked.stop(&app).await?;
        asked.ends_with_its_answer(&app, "running").await?;
    }
    assert_eq!(app.fake.clients_left(), 0);
    Ok(())
}

#[tokio::test]
async fn a_stop_after_the_answer_does_not_reach_a_score_that_starts_later() -> Outcome {
    let app = App::new().await?;
    let plan = scores_at_the_limit(&app).await?;
    let mut held = Held::at(&app, ANSWER)?;
    let asked = asked_until(&app, &plan, &mut held).await?;
    drop(held);
    app.until_idle().await?;
    let (scored, scoring, _score) = Reply::stream().hold();
    app.fake.script(scored);
    limit(&app, 3.0).await?;
    came(scoring).await?;
    asked.stop(&app).await?;
    asked.ends_with_its_answer(&app, "running").await?;
    assert_eq!(app.fake.clients_left(), 0);
    Ok(())
}

#[tokio::test]
async fn a_stop_while_casey_answers_stops_a_score_that_runs() -> Outcome {
    let app = App::new().await?;
    let (asked, _replies) = scored_while_casey_answers(&app).await?;
    asked.stop(&app).await?;
    asked.ends_with_its_stop(&app).await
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
    came(answers).await?;
    app.send(&chat, "Never mind").await?;
    release.send(()).map_err(|()| "the server left")?;
    came(reached).await?;
    let asked = Asked::of(&app, chat).await?;
    asked.stop(&app).await?;
    asked.ends_with_its_stop(&app).await?;
    let stopped = app.rested(&asked.chat).await?;
    let answer = line("casey", "It waits for your limit.", "");
    assert_eq!(shown(&stopped)[3], answer);
    Ok(())
}

/// Sends a message while the store is held, and does `then` once the store has the message in its queue.
/// A message reads 2 times before its write. The store has 1 reader, so each `chats.get` ends after the
/// read that the message asked for.
async fn sent_meanwhile<T>(app: &App, asked: &Asked, then: impl Future<Output = T>) -> Outcome<T> {
    let mut sent = pin!(app.send(&asked.chat, "Count them"));
    for _ in 0..2 {
        assert!(sent.as_mut().now_or_never().is_none(), "it read nothing");
        app.call("chats.get", json!({ "id": asked.chat })).await?;
    }
    assert!(sent.as_mut().now_or_never().is_none(), "it wrote nothing");
    let then = then.await;
    sent.await?;
    Ok(then)
}

impl Asked {
    /// The stopped turn keeps its own lines, and a turn of its own answers the message that came after.
    async fn ends_with_an_answer_to_the_next_message(&self, app: &App, steps: &[Line]) -> Outcome {
        app.until_idle().await?;
        let mut lines = vec![line("user", "Score the job", "")];
        lines.extend_from_slice(steps);
        lines.extend([
            line("casey", "", "turn_stopped"),
            line("user", "Count them", ""),
            line("casey", "I count them.", ""),
        ]);
        assert_eq!(shown(&app.rested(&self.chat).await?), lines);
        let turn = app
            .call("operations.get", json!({ "id": self.turn }))
            .await?;
        assert_eq!(turn["state"], "cancelled");
        let last = told(&app.fake.requests().pop().ok_or("no request")?)?;
        let last = last.last().ok_or("no message")?;
        assert!(last.1.contains("Count them"), "{last:?}");
        Ok(())
    }
}

/// Casey's score waits for the limit, and Casey waits for `answer`.
async fn score_that_waits(app: &App, answer: Reply) -> Outcome<(Asked, GoesOn)> {
    let chat = app.chat().await?;
    let (answer, answers, goes_on) = answer.hold();
    app.fake.script(streamed(&scores_at_the_limit(app).await?));
    app.fake.script(answer);
    app.send(&chat, "Score the job").await?;
    came(answers).await?;
    assert_eq!(score(app).await?, "waiting");
    Ok((Asked::of(app, chat).await?, goes_on))
}

#[tokio::test]
async fn a_stop_while_the_store_is_busy_for_2_s_ends_the_turn_and_its_score_with_no_error()
-> Outcome {
    let app = App::new().await?;
    let (asked, _answer) = score_that_waits(&app, Reply::stream()).await?;
    let mut store = Held::at(&app, ANY)?;
    let mut events = app.ctx.events.subscribe();
    asked.stop(&app).await?;
    store.reached().await?;
    app.hands.run(Duration::from_secs(2));
    for _ in 0..2 {
        app.call("chats.get", json!({ "id": asked.chat })).await?;
    }
    drop(store);
    asked.ends_with_its_stop(&app).await?;
    let turn = json!({ "id": asked.turn });
    let turn = app.call("operations.get", turn).await?;
    assert_eq!(turn["error_code"], Value::Null);
    let heard = within(async {
        let mut heard = Vec::new();
        while heard.len() < 2 {
            let event = events.recv().await?;
            if let Event::OperationChanged {
                kind,
                state: State::Cancelled,
                ..
            } = event
            {
                heard.push(kind);
            }
        }
        Ok(heard)
    });
    assert_eq!(heard.await?, ["score", "chat"]);
    Ok(())
}

/// What a press of "Score this job" sends.
async fn the_press(app: &App) -> Outcome<Value> {
    let sql = "SELECT id FROM jobs WHERE title = 'Data engineer'";
    let find = move |db: &Connection| Ok(db.query_row(sql, [], |row| row.get::<_, String>(0))?);
    let id = app.ctx.store.read(find).await?;
    let job = app.call("jobs.get", json!({ "id": id })).await?;
    Ok(json!({ "id": id, "price": job["price"] }))
}

async fn the_user_asks_for_the_score(app: &App) -> Outcome {
    let press = the_press(app).await?;
    app.call("scoring.rescore", press).await?;
    Ok(())
}

#[tokio::test]
async fn a_stop_leaves_a_score_that_waited_until_the_user_asked_for_it() -> Outcome {
    let app = App::new().await?;
    let (asked, _answer) = score_that_waits(&app, Reply::stream()).await?;
    let (scoring, scored) = held_score(&app);
    the_user_asks_for_the_score(&app).await?;
    came(scoring).await?;
    asked.stop(&app).await?;
    asked.leaves_the_score(&app, scored).await
}

#[tokio::test]
async fn a_stop_leaves_a_score_that_ran_as_the_user_asked_for_it() -> Outcome {
    let app = App::new().await?;
    let (asked, [_answer, scored]) = scored_while_casey_answers(&app).await?;
    the_user_asks_for_the_score(&app).await?;
    asked.stop(&app).await?;
    asked.leaves_the_score(&app, scored).await
}

#[tokio::test]
async fn a_stop_as_the_store_starts_a_score_that_the_user_asked_for_leaves_it() -> Outcome {
    let app = App::new().await?;
    let (asked, _answer) = score_that_waits(&app, Reply::stream()).await?;
    let (_scoring, scored) = held_score(&app);
    let mut held = Held::at(&app, CLAIMED)?;
    the_user_asks_for_the_score(&app).await?;
    held.reached().await?;
    asked.stop(&app).await?;
    drop(held);
    asked.leaves_the_score(&app, scored).await
}

#[tokio::test]
async fn casey_does_not_take_over_a_score_that_the_user_asked_for() -> Outcome {
    let app = App::new().await?;
    scores(&app).await?;
    let (scoring, _scored) = held_score(&app);
    the_user_asks_for_the_score(&app).await?;
    came(scoring).await?;
    let press = the_press(&app).await?;
    let replies = [
        calls("I score it.", "scoring.rescore", press),
        says("It runs."),
    ];
    let chat = app.asked("Score the job", &replies).await?;
    assert_eq!(shown(&chat)[1], line("tool", "I score it.", "done"));
    let scores = app
        .call("operations.list", json!({ "kind": "score" }))
        .await?;
    assert_eq!(scores["operations"][0]["requested_by"], "user", "{scores}");
    assert_eq!(scores["total"], 1);
    Ok(())
}

const ANOTHER_SCORE: &str = "INSERT INTO operations
    (id, kind, state, requested_by, job_id, parent_id, input, created_at, hold_id)
    SELECT ?1, kind, state, ?2, ?1, ?3, input, created_at, hold_id FROM operations
    WHERE kind = 'score' ORDER BY rowid LIMIT 1";

#[tokio::test]
async fn a_stop_ends_all_the_work_of_its_turn_and_no_other() -> Outcome {
    let app = App::new().await?;
    let (asked, _answer) = score_that_waits(&app, Reply::stream()).await?;
    let turn = Some(asked.turn.clone());
    let add = move |db: &Connection| {
        for (id, by, turn) in [
            ("casey's 2nd", "agent", turn.clone()),
            (
                "casey's in another chat",
                "agent",
                Some("another".to_owned()),
            ),
            ("the app's", "app", None),
            ("the user's", "user", None),
            ("the user's, once casey's", "user", turn),
        ] {
            db.execute(ANOTHER_SCORE, (id, by, turn))?;
        }
        Ok(())
    };
    app.ctx.store.write(add).await?;
    asked.stop(&app).await?;
    assert_eq!(asked.turn_ends(&app).await?, "cancelled");
    let read = |db: &Connection| {
        let mut left = db.prepare(
            "SELECT id FROM operations WHERE kind = 'score' AND state = 'waiting' ORDER BY id",
        )?;
        let left = left.query_map([], |row| row.get::<_, String>(0))?;
        Ok(left.collect::<Result<Vec<_>, _>>()?)
    };
    let left = [
        "casey's in another chat",
        "the app's",
        "the user's",
        "the user's, once casey's",
    ];
    assert_eq!(app.ctx.store.read(read).await?, left);
    Ok(())
}

const STOPPED: &str = "SELECT count(*) FROM operations WHERE state = 'cancelled'";

/// Calls `first` in each write, and refuses the first `times` writes that stop something. The
/// receiver says how many such writes came.
fn refuses(
    app: &App,
    times: u8,
    first: impl Fn(&Connection) + Send + 'static,
) -> Outcome<watch::Receiver<u8>> {
    let (stops, tried) = watch::channel(0);
    app.ctx.store.before_commit(move |db| {
        first(db);
        if db.query_row(STOPPED, [], |row| row.get(0)) != Ok(0) {
            stops.send_modify(|stops| *stops += 1);
            assert!(*stops.borrow() > times, "the test refuses this write");
        }
    })?;
    Ok(tried)
}

/// The store refused both writes of a Stop. The limit goes up, and the score ends with no call.
async fn ends_the_score_as_it_starts(app: &App, mut tried: watch::Receiver<u8>) -> Outcome {
    within(async { Ok(tried.wait_for(|tried| *tried == 2).await.map(|_| ())?) }).await?;
    limit(app, 3.0).await?;
    within(async {
        loop {
            let mut events = app.ctx.events.subscribe();
            if score(app).await? == "cancelled" {
                return Ok(());
            }
            events.recv().await?;
        }
    })
    .await?;
    assert_eq!(app.fake.requests().len(), 2, "only Casey asked its model");
    Ok(())
}

#[tokio::test]
async fn a_stop_that_the_store_refused_once_ends_the_turn_and_its_score() -> Outcome {
    let app = App::new().await?;
    let (asked, _answer) = score_that_waits(&app, Reply::stream()).await?;
    refuses(&app, 1, |_| ())?;
    asked.stop(&app).await?;
    asked.ends_with_its_stop(&app).await?;
    limit(&app, 3.0).await?;
    asked.ends_with_its_stop(&app).await?;
    assert_eq!(app.fake.requests().len(), 2, "only Casey asked its model");
    Ok(())
}

#[tokio::test]
async fn a_stop_that_the_store_refused_twice_lets_no_score_of_the_turn_begin() -> Outcome {
    let app = App::new().await?;
    let (asked, _answer) = score_that_waits(&app, Reply::stream()).await?;
    let tried = refuses(&app, 2, |_| ())?;
    asked.stop(&app).await?;
    ends_the_score_as_it_starts(&app, tried).await
}

/// The user stops the turn in the write that says it waits for credits. The store then refuses the
/// first `times` writes of the Stop.
async fn stopped_as_it_starts_to_wait(
    app: &App,
    times: u8,
) -> Outcome<(Asked, watch::Receiver<u8>)> {
    let (asked, no_credits) = score_that_waits(app, refused(402)).await?;
    let (runner, turn) = (Arc::clone(&app.ctx.runner), asked.turn.clone());
    let is_told = Cell::new(false);
    let tried = refuses(app, times, move |db| {
        if db.query_row(WAITS, [], |row| row.get(0)) == Ok(1) && !is_told.replace(true) {
            assert_eq!(runner.cancel(&turn).now_or_never(), Some(Ok(())));
        }
    })?;
    no_credits.send(()).map_err(|()| "the server left")?;
    Ok((asked, tried))
}

#[tokio::test]
async fn a_stop_that_the_store_refused_once_as_the_turn_starts_to_wait_ends_both() -> Outcome {
    let app = App::new().await?;
    let (asked, _) = stopped_as_it_starts_to_wait(&app, 1).await?;
    asked.ends_with_its_stop(&app).await
}

#[tokio::test]
async fn a_stop_that_the_store_refused_twice_as_the_turn_starts_to_wait_lets_no_score_begin()
-> Outcome {
    let app = App::new().await?;
    let (_, tried) = stopped_as_it_starts_to_wait(&app, 2).await?;
    ends_the_score_as_it_starts(&app, tried).await
}

#[tokio::test]
async fn a_message_after_a_stop_gets_its_own_turn_while_the_store_is_busy() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    let (held, reached, _release) = Reply::stream().hold();
    app.fake.script(streamed(&scores_at_the_limit(&app).await?));
    app.fake.script(held);
    app.fake.script(streamed(&says("I count them.")));
    app.send(&chat, "Score the job").await?;
    came(reached).await?;
    let asked = Asked::of(&app, chat).await?;
    let store = Held::at(&app, ANY)?;
    asked.stop(&app).await?;
    sent_meanwhile(&app, &asked, async { drop(store) }).await?;
    let step = line("tool", "I score it.", "stopped");
    asked
        .ends_with_an_answer_to_the_next_message(&app, &[step])
        .await?;
    assert_eq!(score(&app).await?, "cancelled");
    Ok(())
}

#[tokio::test]
async fn a_message_after_a_stop_of_a_turn_that_the_store_starts_gets_its_own_turn() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    app.fake.script(streamed(&says("I count them.")));
    let mut claim = Held::at(&app, BEGINS)?;
    let stopped = async {
        claim.reached().await?;
        let asked = Asked::of(&app, chat.clone()).await?;
        let sent = sent_meanwhile(&app, &asked, async { drop(claim) });
        let (stopped, sent) = tokio::join!(asked.stop(&app), sent);
        stopped?;
        sent?;
        Ok::<_, Box<dyn Error>>(asked)
    };
    let (first, asked) = tokio::join!(app.send(&chat, "Score the job"), stopped);
    first?;
    asked?
        .ends_with_an_answer_to_the_next_message(&app, &[])
        .await?;
    assert_eq!(app.fake.requests().len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_message_after_a_stop_gets_its_own_turn_once_the_store_refused_the_answer() -> Outcome {
    let app = App::new().await?;
    let (asked, [answer, _score]) = scored_while_casey_answers(&app).await?;
    app.fake.script(streamed(&says("I count them.")));
    let held = held_in_the_answer(&app, answer).await?;
    asked.stop(&app).await?;
    sent_meanwhile(&app, &asked, async { held.breaks() }).await??;
    let step = line("tool", "I score it.", "stopped");
    asked
        .ends_with_an_answer_to_the_next_message(&app, &[step])
        .await
}

#[tokio::test]
async fn a_stop_after_a_message_stops_the_turn_that_would_read_it() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    let (held, reached, _release) = Reply::stream().hold();
    app.fake.script(held);
    app.send(&chat, "Score the job").await?;
    came(reached).await?;
    let asked = Asked::of(&app, chat).await?;
    let mut store = Held::at(&app, ANY)?;
    let sent = async {
        store.reached().await?;
        let stop = async {
            let stopped = asked.stop(&app).await;
            drop(store);
            stopped
        };
        sent_meanwhile(&app, &asked, stop).await?
    };
    let (written, sent) = tokio::join!(app.ctx.store.write(|_| Ok(())), sent);
    written?;
    sent?;
    app.until_idle().await?;
    let lines = [
        line("user", "Score the job", ""),
        line("user", "Count them", ""),
        line("casey", "", "turn_stopped"),
    ];
    assert_eq!(shown(&app.rested(&asked.chat).await?), lines);
    assert_eq!(app.fake.requests().len(), 1);
    Ok(())
}

async fn stops_the_score(app: &App, plan: &str, sql: &'static str) -> Outcome {
    let mut held = Held::at(app, sql)?;
    let asked = asked_until(app, plan, &mut held).await?;
    asked.stop(app).await?;
    for _ in 0..2 {
        app.call("chats.get", json!({ "id": asked.chat })).await?;
    }
    drop(held);
    asked.ends_with_its_stop(app).await?;
    assert_eq!(app.fake.requests().len(), 1, "only Casey asked its model");
    Ok(())
}

#[tokio::test]
async fn a_stop_as_casey_queues_a_score_stops_the_score() -> Outcome {
    let app = App::new().await?;
    let plan = scores_at_the_limit(&app).await?;
    stops_the_score(&app, &plan, QUEUED).await
}

#[tokio::test]
async fn a_stop_as_the_store_starts_a_score_asks_no_model() -> Outcome {
    let app = App::new().await?;
    let plan = scores(&app).await?;
    stops_the_score(&app, &plan, CLAIMED).await
}

#[tokio::test]
async fn a_stop_as_the_store_lets_the_call_of_a_score_through_asks_no_model() -> Outcome {
    let app = App::new().await?;
    let plan = scores(&app).await?;
    stops_the_score(&app, &plan, CALLED).await
}

#[tokio::test]
async fn a_stop_as_the_turn_starts_to_wait_for_credits_stops_the_score() -> Outcome {
    let app = App::new().await?;
    let mut held = Held::at(&app, WAITS)?;
    let chat = app.chat().await?;
    app.fake.script(streamed(&scores_at_the_limit(&app).await?));
    app.fake.script(refused(402));
    app.send(&chat, "Score the job").await?;
    held.reached().await?;
    let asked = Asked::of(&app, chat).await?;
    asked.stop(&app).await?;
    drop(held);
    asked.ends_with_its_stop(&app).await
}

#[tokio::test]
async fn a_stop_while_casey_waits_for_credits_stops_a_score_that_runs() -> Outcome {
    let app = App::new().await?;
    let (no_credits, answers, goes_on) = refused(402).hold();
    let (asked, _score) = scored_while(&app, no_credits, answers).await?;
    goes_on.send(()).map_err(|()| "the server left")?;
    app.until(&asked.chat, |chat| {
        chat["card"]["turn"]["state"] == "waiting"
    })
    .await?;
    assert_eq!(score(&app).await?, "running");
    asked.stop(&app).await?;
    asked.ends_with_its_stop(&app).await
}

#[tokio::test]
async fn a_chat_deleted_while_casey_works_stops_its_score() -> Outcome {
    let app = App::new().await?;
    let (Asked { chat, .. }, _answer) = score_that_waits(&app, Reply::stream()).await?;
    app.call("chats.delete", json!({ "id": chat })).await?;
    app.until_idle().await?;
    let gone = app.call("chats.get", json!({ "id": chat })).await;
    assert_eq!(code(gone), Some(ErrorCode::UnknownChat));
    assert_eq!(score(&app).await?, "cancelled");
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
    came(reached).await?;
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
    came(reached).await?;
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
