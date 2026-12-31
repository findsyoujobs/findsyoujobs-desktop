use serde_json::{Value, json};

use super::model::streamed;
use super::turn::told;
use super::{App, NOW, Outcome, calls, job, says};
use findsyoujobs_fake_llm::Reply;
use findsyoujobs_store::Connection;
use findsyoujobs_store::jobs::{self, ScannedJob};

/// Casey's reply that shows a plan of steps and tools, and calls the tool of the first one.
pub fn plans(say: &str, plan: &[(&str, &str)], args: Value) -> String {
    let steps: Vec<Value> = plan
        .iter()
        .map(|(step, tool)| json!({ "step": step, "tool": tool }))
        .collect();
    let tool = plan[0].1;
    json!({ "say": say, "plan": steps, "call": { "tool": tool, "args": args } }).to_string()
}

fn model() -> Value {
    json!({ "provider": "openrouter" })
}

/// Each plan card of the chat, as the text, the tool and the state of its steps.
pub fn cards(chat: &Value) -> Vec<Vec<(String, String, String)>> {
    let word = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let messages = chat["messages"].as_array().into_iter().flatten();
    let plans = messages.filter_map(|message| message["plan"]["steps"].as_array());
    plans
        .map(|steps| {
            let step = |step: &Value| {
                (
                    word(&step["text"]),
                    word(&step["tool"]),
                    word(&step["state"]),
                )
            };
            steps.iter().map(step).collect()
        })
        .collect()
}

pub fn step(text: &str, tool: &str, state: &str) -> (String, String, String) {
    (text.to_owned(), tool.to_owned(), state.to_owned())
}

#[tokio::test]
async fn r13_5_a_plan_shows_before_it_spends_and_reports_each_step() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    let plan = [
        ("Ask the model 1 question", "llm.providers.test"),
        ("Count your jobs", "jobs.list"),
    ];
    app.fake
        .script(streamed(&plans("I test it.", &plan, model())));
    let (held, reached, release) = Reply::stream().hold();
    app.fake.script(super::model::streamed_after(held, "ok"));
    app.fake
        .script(streamed(&calls("I count.", "jobs.list", json!({}))));
    app.fake
        .script(streamed(&says("It works, and you have 0 jobs.")));
    app.send(&chat, "Does it work?").await?;
    reached.await?;
    let going = app.call("chats.get", json!({ "id": chat })).await?;
    let [asks, counts] = plan;
    assert_eq!(
        cards(&going),
        [[
            step(asks.0, asks.1, "running"),
            step(counts.0, counts.1, "todo")
        ]],
        "the user sees the plan while its first step runs"
    );
    release.send(()).map_err(|()| "the server left")?;
    let ended = app.rested(&chat).await?;
    let [plan] = cards(&ended).try_into().map_err(|_| "not 1 plan")?;
    assert_eq!(
        plan,
        [
            step(asks.0, asks.1, "done"),
            step(counts.0, counts.1, "done")
        ]
    );
    assert_eq!(ended["card"]["mood"], "joy");
    let messages = ended["messages"].as_array().into_iter().flatten();
    let roles: Vec<_> = messages.map(|message| &message["role"]).collect();
    assert_eq!(roles, ["user", "casey", "tool", "tool", "casey"]);
    let steps = &ended["messages"][1]["plan"]["steps"];
    assert!(steps[0]["usd"].is_f64(), "what it cost: {steps}");
    let last = told(&app.fake.requests().pop().ok_or("no request")?)?;
    let last = format!("{last:?}");
    assert!(last.contains("Count your jobs (jobs.list): done"), "{last}");
    Ok(())
}

#[tokio::test]
async fn r13_5_a_call_that_spends_with_no_plan_still_shows_as_1() -> Outcome {
    let app = App::new().await?;
    let test = calls("I test it.", "llm.providers.test", model());
    let look = calls("I look.", "jobs.list", json!({}));
    let replies = [
        look,
        test.clone(),
        "ok".to_owned(),
        test,
        "ok".to_owned(),
        says("Yes."),
    ];
    let chat = app.asked("Does it work?", &replies).await?;
    let once = step("I test it.", "llm.providers.test", "done");
    assert_eq!(
        cards(&chat),
        [[once.clone(), once]],
        "a free call is no step of it"
    );
    Ok(())
}

#[tokio::test]
async fn a_new_plan_keeps_what_ran_and_replaces_what_did_not() -> Outcome {
    let app = App::new().await?;
    let first = [
        ("Test the model", "llm.providers.test"),
        ("Score 5 jobs", "scoring.run"),
    ];
    let second = [("Count your jobs", "jobs.list"), ("Say it", "app.info")];
    let replies = [
        plans("I test it.", &first, model()),
        "ok".to_owned(),
        plans("You have none to score.", &second, json!({})),
        says("0 jobs."),
    ];
    let chat = app.asked("Score my jobs", &replies).await?;
    assert_eq!(
        cards(&chat),
        [[
            step("Test the model", "llm.providers.test", "done"),
            step("Count your jobs", "jobs.list", "done"),
            step("Say it", "app.info", "todo"),
        ]]
    );
    assert_eq!(chat["card"]["mood"], "happy", "the plan is not done");
    Ok(())
}

#[tokio::test]
async fn a_step_whose_work_failed_is_failed_and_the_plan_is_not_done() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    let plan = [("Test the model", "llm.providers.test")];
    app.fake
        .script(streamed(&plans("I test it.", &plan, model())));
    app.fake
        .script(Reply::new(400, &[]).chunk("{\"error\":{\"message\":\"no\",\"code\":400}}"));
    app.fake.script(streamed(&says("It does not work.")));
    app.send(&chat, "Does it work?").await?;
    let chat = app.rested(&chat).await?;
    assert_eq!(cards(&chat), [[step(plan[0].0, plan[0].1, "failed")]]);
    let log = &chat["messages"][2]["step"];
    assert_eq!(log["state"], "failed", "{log}");
    assert!(log["error_code"].is_string(), "and it says why: {log}");
    assert_eq!(chat["card"]["mood"], "happy");
    Ok(())
}

#[tokio::test]
async fn a_plan_that_names_no_tool_of_caseys_gets_1_more_try() -> Outcome {
    let app = App::new().await?;
    for tool in ["jobs.explode", "resume.save"] {
        let plan = [("Do it", tool)];
        let chat = app
            .asked(
                "Do it",
                &[plans("I do it.", &plan, json!({})), says("I can't.")],
            )
            .await?;
        assert_eq!(super::shown(&chat)[1].1, "I can't.");
        let last = told(&app.fake.requests().pop().ok_or("no request")?)?;
        let why = &last.last().ok_or("no message")?.1;
        assert!(why.contains(tool), "{why}");
    }
    Ok(())
}

#[tokio::test]
async fn r13_6_a_call_that_the_switch_refuses_starts_no_step_and_writes_no_card() -> Outcome {
    let app = App::new().await?;
    app.call("settings.update", json!({ "autopilot_apply": false }))
        .await?;
    let press = json!({ "id": "an-application" });
    let apply = calls("I apply.", "apply.start", press.clone());
    let chat = app.asked("Apply", &[apply]).await?;
    assert_eq!(cards(&chat), Vec::<Vec<_>>::new());
    let plan = [("Send it", "apply.start")];
    let chat = app
        .asked("Apply", &[plans("I apply.", &plan, press)])
        .await?;
    assert_eq!(cards(&chat), [[step("Send it", "apply.start", "todo")]]);
    assert_eq!(chat["card"]["last_error"], "autopilot_off");
    Ok(())
}

#[tokio::test]
async fn a_stop_leaves_the_running_step_of_the_plan_stopped() -> Outcome {
    let app = App::new().await?;
    let chat = app.chat().await?;
    let plan = [
        ("Test the model", "llm.providers.test"),
        ("Count", "jobs.list"),
    ];
    app.fake
        .script(streamed(&plans("I test it.", &plan, model())));
    let (held, reached, _release) = Reply::stream().hold();
    app.fake.script(held);
    app.send(&chat, "Does it work?").await?;
    reached.await?;
    let going = app.call("chats.get", json!({ "id": chat })).await?;
    let turn = going["card"]["turn"]["operation_id"].clone();
    app.call("operations.cancel", json!({ "id": turn })).await?;
    let chat = app.rested(&chat).await?;
    let stopped = step(plan[0].0, plan[0].1, "stopped");
    assert_eq!(
        cards(&chat),
        [[stopped, step("Count", "jobs.list", "todo")]]
    );
    Ok(())
}

const SCORE: &str = "===SCORE===\n78\n===REASONS===\n- fit | Your resume names both. | \"We run payments on Kafka and Postgres.\"\n===BREAKDOWN===\n| Requirement | Importance | Basis | Evidence in the resume | Match |\n|---|---|---|---|---|\n| Kafka | high | stated | Kafka | strong |";

#[tokio::test]
async fn a_chat_says_what_its_queued_work_waits_for_and_then_how_that_work_ended() -> Outcome {
    let refused = Reply::new(400, &[]).chunk("{\"error\":{\"message\":\"no\",\"code\":400}}");
    for (reply, ended) in [(streamed(SCORE), "done"), (refused, "failed")] {
        let app = App::new().await?;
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
        let plan = [("Score the job", "scoring.run")];
        let replies = [
            plans("I score it.", &plan, of_1),
            says("It waits for your limit."),
        ];
        let chat = app.asked("Score the job", &replies).await?;
        assert_eq!(chat["waits_for"]["reason"], "spend_limit_day", "{chat}");
        assert_eq!(cards(&chat), [[step(plan[0].0, plan[0].1, "waiting")]]);

        app.fake.script(reply);
        app.call("settings.update", json!({ "spend_limit_day_usd": 5.0 }))
            .await?;
        app.until_idle().await?;
        let id = json!({ "id": chat["card"]["id"] });
        let chat = app.call("chats.get", id).await?;
        assert_eq!(chat["waits_for"], Value::Null);
        assert_eq!(cards(&chat), [[step(plan[0].0, plan[0].1, ended)]]);
        let log = &chat["messages"][2]["step"];
        assert_eq!(log["state"], ended, "{log}");
        assert_eq!(log["error_code"].is_string(), ended == "failed", "{log}");
    }
    Ok(())
}
