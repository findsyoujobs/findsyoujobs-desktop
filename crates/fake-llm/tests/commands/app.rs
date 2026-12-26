//! A subscription in the whole app: what the user connects, tests and gives work to.

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use findsyoujobs_core::llm::{Kind, Message, Request, Role, complete};
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_store::Store;
use findsyoujobs_store::holds;
use findsyoujobs_store::llm::{self as rows, Route};
use findsyoujobs_store::ops::State;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::task::JoinHandle;

use crate::rig::{
    CLAUDE, Folder, Outcome, PROMPT, START, SYSTEM, UNSUPPORTED, answer, call, extra_usage, has,
    lines, pays_by_key, plays, signed_in, signed_out, soon,
};

/// The app on 1 data folder and 1 folder of tools, with its queue running.
pub struct App {
    pub folder: Folder,
    pub ctx: Ctx,
    dispatcher: Dispatcher,
    pub seam: Seam,
    queue: JoinHandle<()>,
    _data: TempDir,
}

impl Drop for App {
    fn drop(&mut self) {
        self.queue.abort();
    }
}

impl App {
    pub async fn new() -> Result<Self, Box<dyn Error>> {
        let (data, folder) = (TempDir::new()?, Folder::new()?);
        let (clock, seam) = Clock::seam(START, 0);
        let store = Arc::new(Store::open(data.path())?);
        let ctx = Ctx {
            secrets: Secrets::in_memory()?,
            tools: Arc::new(folder.tools()),
            ..Ctx::new(PathBuf::new(), store, Arc::new(clock))?
        };
        ctx.runner.recover().await?;
        Ok(Self {
            folder,
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            queue: tokio::spawn(dispatch_loop(ctx.clone())),
            ctx,
            seam,
            _data: data,
        })
    }

    pub async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
    }

    pub async fn check(&self, provider: &str) -> Result<Value, CoreError> {
        let input = json!({ "provider": provider });
        self.call("llm.subscriptions.check", input).await
    }

    pub async fn connect(&self, provider: &str) -> Result<Value, CoreError> {
        let input = json!({ "provider": provider });
        self.call("llm.providers.connect", input).await
    }

    /// Gives Claude the scoring in the store, as an earlier connect did.
    pub async fn connect_unchecked(&self) -> Outcome {
        let connect = |db: &_| {
            rows::connect(db, CLAUDE, None, false, None, START)?;
            let route = Route {
                kind: "score".to_owned(),
                provider: Some(CLAUDE.to_owned()),
                model: Some("m".to_owned()),
            };
            rows::set_route(db, &route)
        };
        Ok(self.ctx.store.write(connect).await?)
    }

    async fn known(&self, provider: &str) -> Result<Value, Box<dyn Error>> {
        let list = self.call("llm.providers.list", json!({})).await?;
        let rows = list["providers"].as_array().ok_or("no providers")?;
        let row = rows.iter().find(|row| row["provider"] == provider);
        Ok(row.ok_or("no such provider")?.clone())
    }

    /// Presses Test, and waits for its end.
    async fn test(&self, provider: &str) -> Result<Value, Box<dyn Error>> {
        let mut events = self.ctx.events.subscribe();
        self.call("llm.providers.test", json!({ "provider": provider }))
            .await?;
        let ended = async {
            loop {
                if let Event::OperationChanged { state, .. } = events.recv().await?
                    && !matches!(state, State::Queued | State::Running)
                {
                    return Ok::<_, Box<dyn Error>>(());
                }
            }
        };
        soon(ended).await??;
        Ok(self.known(provider).await?["connection"]["last_test"].clone())
    }

    pub async fn work(&self) -> Result<String, CoreError> {
        work(self.ctx.clone()).await
    }

    /// How many times the app asked the tool who is signed in.
    fn checks(&self) -> Result<usize, Box<dyn Error>> {
        let starts = self.folder.log(CLAUDE)?;
        Ok(starts.iter().filter(|start| has(start, "auth")).count())
    }

    async fn ledger(&self) -> Result<Vec<Value>, Box<dyn Error>> {
        let sql = "SELECT json_object('provider', provider, 'model', model, 'state', state,
            'provider_ref', provider_ref, 'cost_usd', cost_usd, 'cost_source', cost_source,
            'error_code', error_code) FROM llm_calls ORDER BY id";
        let read = self.ctx.store.read(move |db| {
            let mut calls = db.prepare(sql)?;
            let rows = calls.query_map([], |row| row.get::<_, String>(0))?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        });
        let rows = read.await?;
        let rows = rows.iter().map(|row| serde_json::from_str(row));
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Moves the clock again and again, because no event says when the app starts to wait.
    pub async fn pass<T>(&self) -> T {
        loop {
            self.seam.run(Duration::from_mins(1));
            tokio::task::yield_now().await;
        }
    }
}

/// What the user pressed and waits for.
pub async fn work(ctx: Ctx) -> Result<String, CoreError> {
    let request = Request {
        kind: Kind::Score,
        system: SYSTEM.to_owned(),
        messages: vec![Message {
            role: Role::User,
            text: PROMPT.to_owned(),
        }],
        max_tokens: 8,
    };
    complete(&ctx, &request).await.map(|reply| reply.text)
}

fn code<T>(outcome: Result<T, CoreError>) -> Option<ErrorCode> {
    outcome.err().map(|error| error.code())
}

#[tokio::test]
async fn r3_3_a_signed_in_tool_is_connected_with_no_key_and_does_all_the_work_at_no_cost() -> Outcome
{
    let app = App::new().await?;
    app.folder
        .install(CLAUDE, &plays(call(&lines(&answer("OK")))))?;
    app.connect(CLAUDE).await?;
    let connected = json!({ "base_url": null, "has_key": false, "key_hint": null, "fault": null, "last_test": null });
    let known = app.known(CLAUDE).await?;
    assert_eq!(known["connection"], connected);
    assert_eq!(known["billing"], "plan");
    let routes = app.call("llm.routes.get", json!({})).await?;
    let routes = routes["routes"].as_array().ok_or("no routes")?;
    let given: Vec<_> = routes
        .iter()
        .map(|route| (&route["provider"], &route["model"]))
        .collect();
    let (claude, quick, careful) = (
        json!(CLAUDE),
        json!("claude-haiku-5-5"),
        json!("claude-sonnet-5-6"),
    );
    let (quick, careful) = ((&claude, &quick), (&claude, &careful));
    let expected = [
        quick, careful, careful, quick, quick, quick, careful, careful, quick,
    ];
    assert_eq!(given, expected, "{routes:?}");

    let test = app.test(CLAUDE).await?;
    assert_eq!(test["state"], "succeeded", "{test}");
    assert_eq!(test["answer"]["cost_source"], "plan");
    assert_eq!(test["answer"]["cost_usd"], 0.0);
    assert_eq!(app.work().await?, "OK");

    let ledger = app.ledger().await?;
    assert_eq!(ledger.len(), 2);
    for row in &ledger {
        assert_eq!(row["provider"], CLAUDE);
        assert_eq!(row["state"], "ok");
        assert_eq!(row["cost_source"], "plan");
        assert_eq!(row["cost_usd"], 0.0);
    }
    Ok(())
}

#[tokio::test]
async fn r3_3_a_tool_that_can_not_work_is_refused_and_changes_nothing() -> Outcome {
    let app = App::new().await?;
    assert_eq!(code(app.connect(CLAUDE).await), Some(ErrorCode::CliMissing));
    app.folder.install(CLAUDE, &json!([signed_out()]))?;
    assert_eq!(
        code(app.connect(CLAUDE).await),
        Some(ErrorCode::CliSignedOut)
    );
    app.folder.install(CLAUDE, &json!([signed_in()]))?;
    for extra in ["key", "base_url"] {
        let input = json!({ "provider": CLAUDE, extra: "http://a.b" });
        let refused = code(app.call("llm.providers.connect", input).await);
        assert_eq!(refused, Some(ErrorCode::InvalidInput), "{extra}");
    }
    assert_eq!(app.known(CLAUDE).await?["connection"], Value::Null);
    Ok(())
}

/// `codex`, `agy` and `grok` have no documented way to run with their own tools off, so a job posting
/// could make them run a command. The app starts none of them, whatever the store holds.
#[tokio::test]
async fn r3_3_a_tool_that_can_not_run_with_its_tools_off_is_refused_and_never_started() -> Outcome {
    for name in UNSUPPORTED {
        let app = App::new().await?;
        app.folder.install(name, &json!([{}]))?;
        let known = app.known(name).await?;
        assert_eq!(known["is_supported"], false, "{name}");
        assert_eq!(known["command"], Value::Null, "{name}");
        let refused = Some(ErrorCode::CliUnsupported);
        assert_eq!(code(app.check(name).await), refused, "{name}");
        assert_eq!(code(app.connect(name).await), refused, "{name}");
        assert_eq!(app.known(name).await?["connection"], Value::Null, "{name}");

        let connect = move |db: &_| {
            rows::connect(db, name, None, false, None, START)?;
            rows::set_route(
                db,
                &Route {
                    kind: "score".to_owned(),
                    provider: Some(name.to_owned()),
                    model: Some("m".to_owned()),
                },
            )
        };
        app.ctx.store.write(connect).await?;
        let provider = json!({ "provider": name });
        for (action, input) in [
            ("llm.providers.connect", provider.clone()),
            ("llm.providers.test", provider.clone()),
            ("llm.subscriptions.check", provider.clone()),
            ("llm.models.list", provider),
            (
                "llm.routes.set",
                json!({ "kind": "score", "provider": name, "model": "m" }),
            ),
            (
                "llm.routes.set_all",
                json!({ "provider": name, "model": "m" }),
            ),
        ] {
            let outcome = app.call(action, input).await;
            assert_eq!(code(outcome), refused, "{name} {action}");
        }
        assert_eq!(code(app.work().await), refused, "{name}");
        assert!(app.ledger().await?.is_empty(), "{name}");
        assert!(app.folder.log(name)?.is_empty(), "{name} was started");
    }
    let app = App::new().await?;
    for name in [CLAUDE, "anthropic", "openai", "zai-coding", "local"] {
        assert_eq!(app.known(name).await?["is_supported"], true, "{name}");
    }
    Ok(())
}

/// The app never turns to another provider by itself, not even to one that would work.
#[tokio::test]
async fn r3_3_a_tool_that_is_gone_fails_the_work_and_nothing_takes_its_place() -> Outcome {
    let app = App::new().await?;
    app.folder
        .install(CLAUDE, &plays(call(&lines(&answer("OK")))))?;
    app.connect(CLAUDE).await?;
    let local = json!({ "provider": "local", "base_url": "http://127.0.0.1:9/v1" });
    app.call("llm.providers.connect", local).await?;
    app.folder.remove(CLAUDE)?;
    assert_eq!(code(app.work().await), Some(ErrorCode::CliMissing));
    assert!(app.ledger().await?.is_empty());
    Ok(())
}

/// The user can sign in with an API key, or out, after Connect. Each would change who pays.
#[tokio::test]
async fn r3_4_the_sign_in_is_checked_before_every_call_and_not_only_at_connect() -> Outcome {
    let app = App::new().await?;
    let good = call(&lines(&answer("OK")));
    app.folder.install(CLAUDE, &plays(good.clone()))?;
    app.connect(CLAUDE).await?;
    assert_eq!(app.work().await?, "OK");
    for (sign_in, refusal) in [
        (pays_by_key(), ErrorCode::CliPaysPerCall),
        (signed_out(), ErrorCode::CliSignedOut),
    ] {
        app.folder.install(CLAUDE, &json!([good, sign_in]))?;
        assert_eq!(code(app.work().await), Some(refusal));
        let test = app.test(CLAUDE).await?;
        assert_eq!(test["state"], "failed", "{test}");
        assert_eq!(test["error_code"], refusal.to_string(), "{test}");
    }
    let asked = app.folder.log(CLAUDE)?;
    let prompts = asked.iter().filter(|start| has(start, "-p")).count();
    assert_eq!(prompts, 1, "a refused call sent its prompt");
    assert_eq!(app.ledger().await?.len(), 1, "a refused call was billed");
    app.folder.install(CLAUDE, &plays(good))?;
    assert_eq!(app.work().await?, "OK");
    Ok(())
}

/// The check before the call said that a plan pays, and Claude then started on a key. The key may pay for a
/// part of each such call, so no more work starts until the user connects the plan again or a test works.
#[tokio::test]
async fn r3_4_a_plan_whose_tool_starts_on_a_key_says_so_and_gets_no_more_work() -> Outcome {
    let app = App::new().await?;
    let on_key =
        json!({ "type": "system", "subtype": "init", "apiKeySource": "/login managed key" });
    let on_key = plays(json!({ "on": ["-p"], "out": lines(&[on_key]), "hangs": true }));
    let good = plays(call(&lines(&answer("OK"))));
    let refused = Some(ErrorCode::CliStartedOnKey);
    for connects_again in [true, false] {
        app.folder.install(CLAUDE, &on_key)?;
        app.connect(CLAUDE).await?;
        assert_eq!(app.known(CLAUDE).await?["connection"]["fault"], Value::Null);
        assert_eq!(code(soon(app.work()).await?), refused);
        let claude = app.known(CLAUDE).await?;
        assert_eq!(claude["connection"]["fault"], "cli_started_on_key");
        assert_eq!(claude["billing"], "plan", "no paid extra usage");

        app.folder.install(CLAUDE, &good)?;
        let starts = app.folder.log(CLAUDE)?.len();
        assert_eq!(code(app.work().await), refused);
        assert_eq!(app.folder.log(CLAUDE)?.len(), starts, "it was started");
        app.seam.run(Duration::from_secs(1));
        match connects_again {
            true => drop(app.connect(CLAUDE).await?),
            false => drop(app.test(CLAUDE).await?),
        }
        assert_eq!(app.known(CLAUDE).await?["connection"]["fault"], Value::Null);
        assert_eq!(app.work().await?, "OK");
        app.seam.run(Duration::from_secs(1));
    }
    let costs: Vec<_> = app
        .ledger()
        .await?
        .iter()
        .map(|row| row["cost_source"].clone())
        .collect();
    assert_eq!(costs, ["unknown", "plan", "unknown", "plan", "plan"]);
    Ok(())
}

/// The plan is used up and the account sells more. The first call finds that out, and the app pays for no
/// other one until the user allows it.
#[tokio::test]
async fn r3_6_the_app_pays_for_no_extra_usage_until_the_user_allows_it() -> Outcome {
    let app = App::new().await?;
    let stands = async || {
        let holds = app.call("llm.holds.list", json!({})).await?;
        let billing = app.known(CLAUDE).await?["billing"].clone();
        let reason = holds["holds"][0]["reason"].clone();
        Ok::<_, Box<dyn Error>>((reason, holds["paid_extra"].clone(), billing))
    };
    let settings = app.call("settings.get", json!({})).await?;
    assert_eq!(settings["extra_usage_allowed"], false);
    let limits = json!({ "status": "rejected", "overageStatus": "allowed", "resetsAt": START / 1000 + 7_200 });
    let paid = extra_usage("OK", limits, json!(0.42));
    app.folder.install(CLAUDE, &plays(call(&paid)))?;
    app.connect(CLAUDE).await?;

    let off = Some(ErrorCode::ExtraUsageOff);
    assert_eq!(code(app.work().await), off);
    let held = (json!("extra_usage_off"), json!([]), json!("plan"));
    assert_eq!(stands().await?, held);
    let holds = app.call("llm.holds.list", json!({})).await?;
    assert_eq!(holds["holds"][0]["until"], START + 7_200_000, "{holds}");
    let starts = app.folder.log(CLAUDE)?.len();
    assert_eq!(code(app.work().await), off);
    assert_eq!(app.folder.log(CLAUDE)?.len(), starts, "it was started");

    let allow = json!({ "extra_usage_allowed": true });
    app.call("settings.update", allow.clone()).await?;
    assert_eq!(app.work().await?, "OK");
    let pays = (Value::Null, json!([CLAUDE]), json!("per_call"));
    assert_eq!(stands().await?, pays);
    let ledger = app.ledger().await?;
    let costs: Vec<_> = ledger.iter().map(|row| &row["cost_usd"]).collect();
    assert_eq!(costs, [&Value::Null, &json!(0.42)]);
    assert_eq!(ledger[0]["cost_source"], "extra_usage", "{ledger:?}");

    let forbid = json!({ "extra_usage_allowed": false });
    app.call("settings.update", forbid.clone()).await?;
    assert_eq!(stands().await?, held);
    let starts = app.folder.log(CLAUDE)?.len();
    assert_eq!(code(app.work().await), off);
    assert_eq!(app.folder.log(CLAUDE)?.len(), starts, "it was started");

    app.call("settings.update", allow).await?;
    app.seam.run(Duration::from_hours(3));
    app.call("settings.update", forbid).await?;
    let covers = (Value::Null, json!([]), json!("plan"));
    assert_eq!(stands().await?, covers, "the plan has reset");
    assert_eq!(app.ctx.store.read(holds::open).await?.len(), 0);
    Ok(())
}

/// Each call that finds the plan used up can cost a part, so 1 finds it out and no other one leaves until
/// the plan resets. The row says so for that long, and no longer.
#[tokio::test]
async fn r3_10_no_press_starts_the_tool_while_the_plan_is_known_to_be_used_up() -> Outcome {
    let app = App::new().await?;
    let limits = json!({ "status": "rejected", "overageStatus": "allowed", "resetsAt": START / 1000 + 7_200 });
    let paid = extra_usage("OK", limits, json!(0.42));
    app.folder.install(CLAUDE, &plays(call(&paid)))?;
    app.connect(CLAUDE).await?;
    let provider = json!({ "provider": CLAUDE });
    let stands = |holds: Value| {
        assert_eq!(holds["holds"][0]["reason"], "extra_usage_off", "{holds}");
        assert_eq!(holds["holds"][0]["until"], START + 7_200_000, "{holds}");
    };

    let test = app.test(CLAUDE).await?;
    assert_eq!(test["error_code"], "extra_usage_off", "{test}");
    stands(app.call("llm.holds.list", json!({})).await?);
    let starts = app.folder.log(CLAUDE)?.len();
    let test = app.test(CLAUDE).await?;
    assert_eq!(test["error_code"], "extra_usage_off", "{test}");
    stands(app.call("llm.holds.retry", provider).await?);
    let pressed = code(app.work().await);
    assert_eq!(pressed, Some(ErrorCode::ExtraUsageOff));
    assert_eq!(app.folder.log(CLAUDE)?.len(), starts, "it was started");
    let row = app.known(CLAUDE).await?;
    assert_eq!(row["connection"]["fault"], Value::Null, "the hold says it");

    app.folder
        .install(CLAUDE, &plays(call(&lines(&answer("OK")))))?;
    app.seam.run(Duration::from_hours(2));
    let test = app.test(CLAUDE).await?;
    assert_eq!(test["answer"]["cost_source"], "plan", "{test}");
    let holds = app.call("llm.holds.list", json!({})).await?;
    assert_eq!(holds["holds"], json!([]));
    Ok(())
}

/// A time that makes no sense must not stop the work for good.
#[tokio::test]
async fn r3_6_a_plan_that_resets_years_from_now_is_tried_after_a_month() -> Outcome {
    let app = App::new().await?;
    let allows = |is_allowed: bool| json!({ "extra_usage_allowed": is_allowed });
    app.call("settings.update", allows(true)).await?;
    let limits = json!({ "status": "allowed", "isUsingOverage": true, "resetsAt": START });
    let paid = extra_usage("OK", limits, json!(0.42));
    app.folder.install(CLAUDE, &plays(call(&paid)))?;
    app.connect(CLAUDE).await?;
    assert_eq!(app.work().await?, "OK");
    app.call("settings.update", allows(false)).await?;
    let holds = app.call("llm.holds.list", json!({})).await?;
    assert_eq!(holds["holds"][0]["reason"], "extra_usage_off", "{holds}");
    let month: i64 = 31 * 24 * 3_600_000;
    assert_eq!(holds["holds"][0]["until"], START + month, "{holds}");
    Ok(())
}

/// The user got a bigger plan, or the plan reset. The app can't know that, so the user can try.
#[tokio::test]
async fn r3_10_a_press_tries_a_plan_that_did_not_say_when_it_resets() -> Outcome {
    let app = App::new().await?;
    let limits = json!({ "status": "rejected", "overageStatus": "allowed" });
    let paid = extra_usage("OK", limits, json!(0.42));
    app.folder.install(CLAUDE, &plays(call(&paid)))?;
    app.connect(CLAUDE).await?;
    app.test(CLAUDE).await?;
    let holds = app.call("llm.holds.list", json!({})).await?;
    assert_eq!(holds["holds"][0]["reason"], "extra_usage_off", "{holds}");
    assert_eq!(holds["holds"][0]["until"], Value::Null, "{holds}");
    let starts = app.folder.log(CLAUDE)?.len();
    app.test(CLAUDE).await?;
    assert!(app.folder.log(CLAUDE)?.len() > starts, "Test did not try");

    app.folder
        .install(CLAUDE, &plays(call(&lines(&answer("OK")))))?;
    let provider = json!({ "provider": CLAUDE });
    app.call("llm.holds.retry", provider).await?;
    assert_eq!(app.work().await?, "OK");
    Ok(())
}

/// The plan is used up and the account pays for more, so the call costs money.
#[tokio::test]
async fn r3_6_paid_extra_usage_is_counted_as_spend_and_never_as_the_plan() -> Outcome {
    let app = App::new().await?;
    let allow = json!({ "extra_usage_allowed": true });
    app.call("settings.update", allow).await?;
    let extra = |usd: Value| {
        let limits =
            json!({ "status": "rejected", "isUsingOverage": true, "overageStatus": "allowed" });
        plays(call(&extra_usage("OK", limits, usd)))
    };
    app.folder.install(CLAUDE, &extra(json!(0.42)))?;
    app.connect(CLAUDE).await?;
    assert_eq!(app.known(CLAUDE).await?["billing"], "plan");
    let test = app.test(CLAUDE).await?;
    assert_eq!(test["answer"]["cost_source"], "extra_usage", "{test}");
    assert_eq!(test["answer"]["cost_usd"], 0.42, "{test}");
    assert_eq!(app.known(CLAUDE).await?["billing"], "per_call");
    assert_eq!(app.work().await?, "OK");

    app.folder.install(CLAUDE, &extra(Value::Null))?;
    assert_eq!(app.work().await?, "OK");
    let ledger = app.ledger().await?;
    let costs: Vec<_> = ledger
        .iter()
        .map(|row| (&row["cost_source"], &row["cost_usd"]))
        .collect();
    let source = json!("extra_usage");
    let expected = [json!(0.42), json!(0.42), Value::Null];
    assert_eq!(costs, expected.each_ref().map(|usd| (&source, usd)));
    let usage = app.call("usage.summary", json!({ "by": "day" })).await?;
    assert_eq!(usage["total"]["paid"], 2, "{usage}");
    assert_eq!(usage["total"]["plan"], 0, "{usage}");
    assert_eq!(usage["total"]["unpriced"], 1, "{usage}");
    assert_eq!(usage["total"]["spend_usd"], 0.84, "{usage}");

    app.folder
        .install(CLAUDE, &plays(call(&lines(&answer("OK")))))?;
    assert_eq!(app.work().await?, "OK");
    assert_eq!(app.known(CLAUDE).await?["billing"], "plan");
    Ok(())
}

/// Claude can go on for money, and it says so only during the call. So the app does not know what a call
/// cost if Claude did not end it.
#[tokio::test]
async fn r3_6_a_call_that_broke_off_is_never_counted_as_covered_by_the_plan() -> Outcome {
    let app = App::new().await?;
    app.folder
        .install(CLAUDE, &plays(call(&lines(&answer("OK")[..1]))))?;
    app.connect(CLAUDE).await?;
    assert_eq!(code(app.work().await), Some(ErrorCode::UnknownReply));

    let refused = json!({ "type": "result", "subtype": "success", "is_error": true, "api_error_status": 400, "result": "no" });
    app.folder
        .install(CLAUDE, &plays(call(&lines(&[refused]))))?;
    assert_eq!(code(app.work().await), Some(ErrorCode::BadRequest));

    let ledger = app.ledger().await?;
    let costs: Vec<_> = ledger
        .iter()
        .map(|row| (&row["cost_source"], &row["cost_usd"]))
        .collect();
    let (unknown, plan) = (json!("unknown"), json!("plan"));
    assert_eq!(costs, [(&unknown, &Value::Null), (&plan, &json!(0.0))]);
    Ok(())
}

/// The app reads a new resume by itself, so a spend limit stops that call once the plan costs money. A call
/// that waits for the limit starts no tool, not even to ask who is signed in.
#[tokio::test]
async fn r3_20_paid_extra_usage_stops_at_a_spend_limit_and_a_plan_that_covers_the_call_does_not()
-> Outcome {
    for is_extra in [false, true] {
        let app = App::new().await?;
        let titles = r#"{"titles":["Cook"]}"#;
        let limits = json!({ "status": "allowed", "isUsingOverage": is_extra });
        let answer = extra_usage(titles, limits, json!(0.42));
        app.folder.install(CLAUDE, &plays(call(&answer)))?;
        let limit = json!({ "spend_limit_day_usd": 0.4, "extra_usage_allowed": true });
        app.call("settings.update", limit).await?;
        app.connect(CLAUDE).await?;
        app.test(CLAUDE).await?;
        let checks = app.checks()?;
        let mut events = app.ctx.events.subscribe();
        let resume = json!({ "markdown": "# Asha Raman", "source_format": "typed" });
        app.call("resume.save", resume).await?;
        let stands = async {
            loop {
                let prefs = app.call("prefs.get", json!({})).await?;
                let state = prefs["titles_call"]["state"].clone();
                if state != "queued" && state != "running" {
                    return Ok::<_, Box<dyn Error>>(state);
                }
                events.recv().await?;
            }
        };
        let stands = soon(stands).await??;
        let holds = app.call("llm.holds.list", json!({})).await?;
        let expected = match is_extra {
            true => (json!("waiting"), json!("spend_limit_day")),
            false => (json!("succeeded"), Value::Null),
        };
        assert_eq!((stands, holds["holds"][0]["reason"].clone()), expected);
        assert_eq!(app.checks()? - checks, usize::from(!is_extra));
    }
    Ok(())
}

#[tokio::test]
async fn r3_9_a_plan_that_is_used_up_holds_its_work_until_it_resets() -> Outcome {
    let app = App::new().await?;
    let limit = json!({ "type": "rate_limit_event", "rate_limit_info": { "status": "rejected", "resetsAt": START / 1000 + 7_200 } });
    let used_up = json!({ "on": ["-p"], "out": lines(&[limit]), "hangs": true });
    app.folder.install(CLAUDE, &plays(used_up))?;
    app.connect(CLAUDE).await?;
    let failed = code(soon(app.work()).await?);
    assert_eq!(failed, Some(ErrorCode::QuotaExceeded));
    let holds = app.call("llm.holds.list", json!({})).await?;
    assert_eq!(holds["holds"][0]["reason"], "quota_exceeded", "{holds}");
    assert_eq!(holds["holds"][0]["until"], START + 7_200_000, "{holds}");

    let starts = app.folder.log(CLAUDE)?.len();
    let held = code(soon(app.work()).await?);
    assert_eq!(held, Some(ErrorCode::QuotaExceeded));
    assert_eq!(
        app.folder.log(CLAUDE)?.len(),
        starts,
        "a held call started it"
    );
    Ok(())
}

#[tokio::test]
async fn r3_11_a_plan_lists_the_models_the_app_knows() -> Outcome {
    let app = App::new().await?;
    let list = app
        .call("llm.models.list", json!({ "provider": CLAUDE }))
        .await?;
    assert_eq!(list["models"][0], "claude-haiku-5-5");
    Ok(())
}

/// The UI draws 1 row per company, and learns from the core how to install a tool and sign in.
#[tokio::test]
async fn r4_31_each_provider_names_its_company_and_the_tool_its_help() -> Outcome {
    let app = App::new().await?;
    for (provider, company) in [
        (CLAUDE, "anthropic"),
        ("anthropic", "anthropic"),
        ("codex", "openai"),
        ("openai", "openai"),
        ("agy", "google"),
        ("google", "google"),
        ("grok", "xai"),
        ("xai", "xai"),
        ("zai", "zai"),
        ("zai-coding", "zai"),
        ("local", "local"),
    ] {
        let known = app.known(provider).await?;
        assert_eq!(known["company"], company, "{provider}");
        assert_eq!(known["command"].is_object(), provider == CLAUDE);
    }
    let claude = app.known(CLAUDE).await?;
    assert_eq!(claude["command"]["sign_in"], "claude auth login");
    Ok(())
}
