//! A subscription in the whole app: what the user sees of it.

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::llm::{Kind, Message, Request, Role, complete};
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_store::Store;
use findsyoujobs_store::llm::{self as rows, Route};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::task::JoinHandle;

use crate::rig::{CLAUDE, Folder, Outcome, PROMPT, START, SYSTEM};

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

fn code<T>(outcome: Result<T, CoreError>) -> Option<ErrorCode> {
    outcome.err().map(|error| error.code())
}

/// A job posting could make a command-line tool run a command. The app starts none of them for work,
/// whatever the store holds.
#[tokio::test]
async fn r3_3_a_plan_behind_a_tool_gets_no_work_and_its_tool_never_starts() -> Outcome {
    for name in [CLAUDE, "codex", "agy", "grok"] {
        let app = App::new().await?;
        app.folder.install(name, &json!([{}]))?;
        let known = app.known(name).await?;
        assert_eq!(known["is_supported"], false, "{name}");
        let refused = Some(ErrorCode::CliUnsupported);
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
    for name in ["anthropic", "openai", "zai-coding", "local"] {
        assert_eq!(app.known(name).await?["is_supported"], true, "{name}");
    }
    Ok(())
}

/// The app never turns to another provider by itself, not even to one that would work.
/// The user can sign in with an API key, or out, after Connect. Each would change who pays.
/// The plan is used up and the account pays for more, so the call costs money.
/// Claude can go on for money, and it says so only during the call. So the app does not know what a call
/// cost if Claude did not end it.
/// The app reads a new resume by itself, so a spend limit stops that call once the plan costs money.
/// The UI draws 1 row per company.
#[tokio::test]
async fn r4_31_each_provider_names_its_company() -> Outcome {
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
    }
    Ok(())
}
