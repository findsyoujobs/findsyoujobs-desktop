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
use findsyoujobs_store::ops::State;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::task::JoinHandle;

use crate::rig::{
    ALL, Folder, Outcome, PROMPT, START, SYSTEM, answer, call, lines, plays, signed_in, signed_out,
    soon,
};

/// The app on 1 data folder and 1 folder of tools, with its queue running.
pub struct App {
    pub folder: Folder,
    ctx: Ctx,
    dispatcher: Dispatcher,
    seam: Seam,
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

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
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

    async fn work(&self) -> Result<String, CoreError> {
        let request = Request {
            kind: Kind::Score,
            system: SYSTEM.to_owned(),
            messages: vec![Message {
                role: Role::User,
                text: PROMPT.to_owned(),
            }],
            max_tokens: 8,
        };
        complete(&self.ctx, &request).await.map(|reply| reply.text)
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

#[tokio::test]
async fn r3_3_a_signed_in_tool_is_connected_with_no_key_and_does_all_the_work_at_no_cost() -> Outcome
{
    for (name, ..) in ALL {
        let app = App::new().await?;
        let good = call(name, &lines(&answer(name, "OK")));
        app.folder.install(name, &plays(name, good))?;
        app.connect(name).await?;
        let connected = json!({ "base_url": null, "has_key": false, "key_hint": null, "refused": false, "last_test": null });
        assert_eq!(app.known(name).await?["connection"], connected);
        let routes = app.call("llm.routes.get", json!({})).await?;
        let routes = routes["routes"].as_array().ok_or("no routes")?;
        assert!(
            routes.iter().all(|route| route["provider"] == name),
            "{name}"
        );

        let test = app.test(name).await?;
        assert_eq!(test["state"], "succeeded", "{name}: {test}");
        assert_eq!(test["answer"]["cost_source"], "plan", "{name}");
        assert_eq!(test["answer"]["cost_usd"], 0.0, "{name}");
        assert_eq!(app.work().await?, "OK", "{name}");

        let ledger = app.ledger().await?;
        assert_eq!(ledger.len(), 2, "{name}");
        for row in &ledger {
            assert_eq!(row["provider"], name);
            assert_eq!(row["state"], "ok", "{name}");
            assert_eq!(row["cost_source"], "plan", "{name}");
        }
        if name == "agy" {
            assert_eq!(ledger[1]["provider_ref"], "a-conversation");
        }
    }
    Ok(())
}

#[tokio::test]
async fn r3_3_a_tool_that_can_not_work_is_refused_and_changes_nothing() -> Outcome {
    for (name, ..) in ALL {
        let app = App::new().await?;
        let code = |outcome: Result<Value, CoreError>| outcome.err().map(|error| error.code());
        assert_eq!(code(app.connect(name).await), Some(ErrorCode::CliMissing));
        app.folder.install(name, &json!(signed_out(name)))?;
        assert_eq!(code(app.connect(name).await), Some(ErrorCode::CliSignedOut));
        app.folder.install(name, &json!(signed_in(name)))?;
        for extra in ["key", "base_url"] {
            let input = json!({ "provider": name, extra: "http://a.b" });
            let refused = code(app.call("llm.providers.connect", input).await);
            assert_eq!(refused, Some(ErrorCode::InvalidInput), "{name} {extra}");
        }
        assert_eq!(app.known(name).await?["connection"], Value::Null, "{name}");
    }
    Ok(())
}

/// The app never turns to another provider by itself, not even to one that would work.
#[tokio::test]
async fn r3_3_a_tool_that_is_gone_fails_the_work_and_nothing_takes_its_place() -> Outcome {
    let app = App::new().await?;
    for name in ["claude", "codex"] {
        let good = call(name, &lines(&answer(name, "OK")));
        app.folder.install(name, &plays(name, good))?;
        app.connect(name).await?;
    }
    app.folder.remove("claude")?;
    let failed = app.work().await.err().map(|error| error.code());
    assert_eq!(failed, Some(ErrorCode::CliMissing));
    assert!(app.ledger().await?.is_empty());
    assert!(
        app.folder
            .log("codex")?
            .iter()
            .all(|start| !crate::rig::has(start, "exec"))
    );
    Ok(())
}

#[tokio::test]
async fn r3_9_a_plan_that_is_used_up_holds_its_work_until_it_resets() -> Outcome {
    let app = App::new().await?;
    let limit = json!({ "type": "rate_limit_event", "rate_limit_info": { "status": "rejected", "resetsAt": START / 1000 + 7_200 } });
    let used_up = json!({ "on": ["-p"], "out": lines(&[limit]), "hangs": true });
    app.folder.install("claude", &plays("claude", used_up))?;
    app.connect("claude").await?;
    let failed = soon(app.work()).await?.err().map(|error| error.code());
    assert_eq!(failed, Some(ErrorCode::QuotaExceeded));
    let holds = app.call("llm.holds.list", json!({})).await?;
    assert_eq!(holds["holds"][0]["reason"], "quota_exceeded", "{holds}");
    assert_eq!(holds["holds"][0]["until"], START + 7_200_000, "{holds}");
    Ok(())
}

#[tokio::test]
async fn r3_11_each_tool_lists_the_models_of_its_account() -> Outcome {
    let app = App::new().await?;
    for (name, models) in [
        ("codex", json!(["a-model"])),
        ("agy", json!(["a-model-low", "a-model-high"])),
        ("grok", json!(["grok-4.6", "grok-4.5"])),
    ] {
        app.folder.install(name, &json!(signed_in(name)))?;
        app.connect(name).await?;
        let list = app
            .call("llm.models.list", json!({ "provider": name }))
            .await?;
        assert_eq!(list, json!({ "models": models, "checked": null }), "{name}");
    }
    let list = app
        .call("llm.models.list", json!({ "provider": "claude" }))
        .await?;
    assert_eq!(list["models"][0], "claude-haiku-5-5");
    Ok(())
}

/// The UI draws 1 row per company, and learns from the core how to install a tool and sign in.
#[tokio::test]
async fn r4_31_each_provider_names_its_company_and_each_tool_its_help() -> Outcome {
    let app = App::new().await?;
    for (provider, company) in [
        ("claude", "anthropic"),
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
        let is_tool = ALL.iter().any(|(name, ..)| *name == provider);
        assert_eq!(known["command"].is_object(), is_tool, "{provider}");
    }
    let claude = app.known("claude").await?;
    assert_eq!(claude["command"]["sign_in"], "claude auth login");
    Ok(())
}
