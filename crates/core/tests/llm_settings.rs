#[path = "common/model.rs"]
mod model;

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::{FakeLlm, Received, Reply};
use findsyoujobs_store::Store;
use findsyoujobs_store::ops::State;
use model::{connect_to, streamed};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::broadcast::Receiver;
use tokio::task::JoinHandle;

type Outcome = Result<(), Box<dyn Error>>;

const START: i64 = 1_798_156_800_000;
const KEY: &str = "sk-or-v1-0123456789abcdef0123456789abcdefWXYZ";
const FIRST_BYTE: Duration = Duration::from_secs(300);
const IDLE: Duration = Duration::from_secs(60);
const KINDS: [&str; 9] = [
    "score", "tailor", "cover", "research", "extract", "draft", "apply", "chat", "mail",
];

/// The app on 1 data folder and 1 keychain, with its queue running.
struct App {
    ctx: Ctx,
    dispatcher: Dispatcher,
    seam: Seam,
    queue: JoinHandle<()>,
    folder: TempDir,
}

impl App {
    async fn new() -> Result<Self, Box<dyn Error>> {
        Self::on(TempDir::new()?, Secrets::in_memory()?).await
    }

    async fn on(folder: TempDir, secrets: Secrets) -> Result<Self, Box<dyn Error>> {
        let (clock, seam) = Clock::seam(START, 0);
        let ctx = Ctx::new(
            PathBuf::new(),
            Arc::new(Store::open(folder.path())?),
            Arc::new(clock),
        )?;
        let ctx = Ctx { secrets, ..ctx };
        ctx.runner.recover().await?;
        Ok(Self {
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            queue: tokio::spawn(dispatch_loop(ctx.clone())),
            ctx,
            seam,
            folder,
        })
    }

    async fn restarted(self) -> Result<Self, Box<dyn Error>> {
        let secrets = self.ctx.secrets.clone();
        self.restarted_with(secrets).await
    }

    async fn restarted_with(self, secrets: Secrets) -> Result<Self, Box<dyn Error>> {
        self.queue.abort();
        self.ctx.store.close()?;
        Self::on(self.folder, secrets).await
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
    }

    async fn refused(&self, action: &str, input: Value) -> Option<ErrorCode> {
        let outcome = self.call(action, input).await;
        outcome.err().map(|error| error.code())
    }

    async fn connect(&self, provider: &str, base_url: &str) -> Result<Value, CoreError> {
        let input = json!({ "provider": provider, "key": KEY, "base_url": base_url });
        self.call("llm.providers.connect", input).await
    }

    async fn connection(&self, provider: &str) -> Result<Value, Box<dyn Error>> {
        let list = self.call("llm.providers.list", json!({})).await?;
        let rows = list["providers"].as_array().ok_or("no providers")?;
        let row = rows.iter().find(|row| row["provider"] == provider);
        Ok(row.ok_or("no such provider")?["connection"].clone())
    }

    /// Presses Test, and waits for its end.
    async fn test(&self, provider: &str) -> Result<Value, Box<dyn Error>> {
        let mut events = self.ctx.events.subscribe();
        self.press_test(provider).await?;
        ended(&mut events).await?;
        Ok(self.connection(provider).await?["last_test"].clone())
    }

    async fn press_test(&self, provider: &str) -> Result<Value, CoreError> {
        self.call("llm.providers.test", json!({ "provider": provider }))
            .await
    }

    /// Every row of the ledger, without its id and its operation's id.
    async fn ledger(&self) -> Result<Vec<Value>, Box<dyn Error>> {
        let sql = "SELECT json_object('kind', kind, 'provider', provider, 'model', model,
            'provider_ref', provider_ref, 'tokens_in', tokens_in, 'tokens_out', tokens_out,
            'cost_usd', cost_usd, 'cost_source', cost_source, 'latency_ms', latency_ms,
            'state', state, 'error_code', error_code, 'of_a_run', operation_id IS NOT NULL)
            FROM llm_calls ORDER BY id";
        let rows = self
            .ctx
            .store
            .read(move |db| {
                let mut calls = db.prepare(sql)?;
                let rows = calls.query_map([], |row| row.get::<_, String>(0))?;
                Ok(rows.collect::<Result<Vec<_>, _>>()?)
            })
            .await?;
        let rows = rows.iter().map(|row| serde_json::from_str(row));
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

async fn ended(events: &mut Receiver<Event>) -> Outcome {
    let end = async {
        loop {
            let Event::OperationChanged { state, .. } = events.recv().await? else {
                continue;
            };
            if !matches!(state, State::Queued | State::Running) {
                return Ok(());
            }
        }
    };
    soon(end).await?
}

#[expect(
    clippy::disallowed_methods,
    reason = "a run that never ends must fail its test and not hang it. A test that passes ends on the event"
)]
async fn soon<T>(event: impl Future<Output = T>) -> Result<T, Box<dyn Error>> {
    Ok(tokio::time::timeout(Duration::from_secs(10), event).await?)
}

fn only(requests: Vec<Received>) -> Result<Received, Box<dyn Error>> {
    let count = requests.len();
    let mut requests = requests.into_iter();
    match (requests.next(), requests.next()) {
        (Some(request), None) => Ok(request),
        _ => Err(format!("{count} requests, not 1").into()),
    }
}

fn refusal(status: u16, body: &str) -> Reply {
    Reply::new(status, &[("content-type", "application/json")]).chunk(body)
}

#[tokio::test]
async fn r3_3_a_new_app_knows_13_providers_and_none_is_connected() -> Outcome {
    let app = App::new().await?;
    let list = app.call("llm.providers.list", json!({})).await?;
    let rows = list["providers"].as_array().ok_or("no providers")?;
    let names: Vec<_> = rows.iter().map(|row| &row["provider"]).collect();
    assert_eq!(
        json!(names),
        json!([
            "claude",
            "anthropic",
            "codex",
            "openai",
            "agy",
            "google",
            "grok",
            "xai",
            "zai-coding",
            "zai",
            "openrouter",
            "opencode",
            "local"
        ])
    );
    assert!(rows.iter().all(|row| row["connection"].is_null()), "{list}");
    let routes = app.call("llm.routes.get", json!({})).await?;
    let off = KINDS.map(|kind| json!({ "kind": kind, "provider": null, "model": null }));
    assert_eq!(routes, json!({ "routes": off, "resume_waits": false }));
    Ok(())
}

#[tokio::test]
async fn r3_3_each_provider_says_who_pays_for_a_call() -> Outcome {
    let app = App::new().await?;
    let list = app.call("llm.providers.list", json!({})).await?;
    let rows = list["providers"].as_array().ok_or("no providers")?;
    let paid = |billing: &str| -> Vec<_> {
        let rows = rows.iter().filter(|row| row["billing"] == billing);
        rows.map(|row| &row["provider"]).collect()
    };
    assert_eq!(
        json!(paid("plan")),
        json!(["claude", "codex", "agy", "grok", "zai-coding"])
    );
    assert_eq!(
        json!(paid("per_call")),
        json!([
            "anthropic",
            "openai",
            "google",
            "xai",
            "zai",
            "openrouter",
            "opencode"
        ])
    );
    assert_eq!(json!(paid("free")), json!(["local"]));
    Ok(())
}

#[tokio::test]
async fn r3_10_a_good_key_is_tested_with_1_call_and_is_still_there_after_a_restart() -> Outcome {
    let fake = FakeLlm::start().await?;
    let app = App::new().await?;
    app.connect("openrouter", fake.url()).await?;
    let connected = json!({
        "base_url": fake.url(),
        "has_key": true,
        "key_hint": "sk-or-v1-…WXYZ",
        "fault": null,
        "last_test": null,
    });
    assert_eq!(app.connection("openrouter").await?, connected);

    fake.script(streamed("OK"));
    let test = app.test("openrouter").await?;
    assert_eq!(test["state"], "succeeded", "{test}");
    assert_eq!(test["error_code"], Value::Null);
    assert_eq!(test["answer"]["model"], "a-model-2026");
    assert_eq!(test["answer"]["cost_usd"], 0.0004);
    assert_eq!(test["answer"]["cost_source"], "provider");

    let request = only(fake.requests())?;
    assert_eq!(request.path, "/chat/completions");
    let sent = format!("Bearer {KEY}");
    assert_eq!(request.header("authorization"), Some(sent.as_str()));
    let body = request.json()?;
    assert_eq!(body["model"], "anthropic/claude-haiku-5.5");
    assert_eq!(
        body["messages"][0]["content"],
        "Reply with the single word OK."
    );

    let app = app.restarted().await?;
    let after = app.connection("openrouter").await?;
    assert_eq!(after["last_test"], test);
    assert_eq!(after["key_hint"], connected["key_hint"]);
    assert_eq!(after["base_url"], connected["base_url"]);
    Ok(())
}

#[tokio::test]
async fn r3_10_a_test_that_fails_names_why_and_makes_no_second_call() -> Outcome {
    let fake = FakeLlm::start().await?;
    let app = App::new().await?;
    app.connect("openrouter", fake.url()).await?;
    let no_auth = r#"{"error":{"code":401,"message":"User not found."}}"#;
    let no_credits = r#"{"error":{"code":402,"message":"Insufficient credits"}}"#;
    for (reply, code) in [
        (refusal(401, no_auth), "auth_failed"),
        (refusal(402, no_credits), "credits_out"),
        (refusal(404, "<html>Not Found</html>"), "unknown_reply"),
        (
            refusal(500, r#"{"error":{"message":"oops"}}"#),
            "provider_error",
        ),
        (Reply::nothing(), "network"),
    ] {
        let before = fake.requests().len();
        fake.script(reply);
        let test = app.test("openrouter").await?;
        assert_eq!(test["state"], "failed", "{code}");
        assert_eq!(test["error_code"], code);
        assert_eq!(test["answer"], Value::Null, "{code}");
        assert_eq!(fake.requests().len(), before + 1, "{code}");
    }
    Ok(())
}

/// The last call that was refused or worked decides, whatever work it was for. So a key that is revoked
/// later is refused too, and a provider that breaks after that does not make the key good.
#[tokio::test]
async fn r3_10_a_refused_key_counts_as_refused_until_a_new_key_or_an_answer() -> Outcome {
    let fake = FakeLlm::start().await?;
    let app = App::new().await?;
    let fault =
        async || Ok::<_, Box<dyn Error>>(app.connection("openrouter").await?["fault"].clone());
    let no_auth = r#"{"error":{"code":401,"message":"User not found."}}"#;
    let posting = json!({
        "resume": "a resume",
        "posting": { "title": "a title", "description": "a".repeat(200) },
    });
    app.connect("openrouter", fake.url()).await?;

    fake.script(refusal(401, no_auth));
    app.test("openrouter").await?;
    assert_eq!(fault().await?, "auth_failed", "a test");
    app.seam.run(Duration::from_secs(1));
    app.connect("openrouter", fake.url()).await?;
    assert_eq!(fault().await?, Value::Null, "a new key");

    fake.script(streamed("OK"));
    app.test("openrouter").await?;
    fake.script(refusal(401, no_auth));
    let score = app.refused("scoring.score", posting).await;
    assert_eq!(score, Some(ErrorCode::AuthFailed));
    assert_eq!(fault().await?, "auth_failed", "real work");
    for (status, body) in [
        (500, r#"{"error":{"message":"oops"}}"#),
        (404, "<html>Not found</html>"),
    ] {
        fake.script(refusal(status, body));
        app.test("openrouter").await?;
        assert_eq!(fault().await?, "auth_failed", "after a {status}");
    }
    fake.script(streamed("OK"));
    app.test("openrouter").await?;
    assert_eq!(fault().await?, Value::Null, "an answer");
    Ok(())
}

/// The row said "Not working" after 1 failed test and 1,600 good calls. "OK" is an answer of the model, and
/// no score.
#[tokio::test]
async fn r3_10_a_test_that_failed_counts_until_a_call_works_after_it() -> Outcome {
    let fake = FakeLlm::start().await?;
    let app = App::new().await?;
    let fault =
        async || Ok::<_, Box<dyn Error>>(app.connection("openrouter").await?["fault"].clone());
    let score = async |reply: Reply| {
        fake.script(reply);
        app.seam.run(Duration::from_secs(1));
        let posting = json!({ "title": "a title", "description": "a".repeat(200) });
        let input = json!({ "resume": "a resume", "posting": posting });
        let code = app.refused("scoring.score", input).await;
        app.seam.run(Duration::from_secs(1));
        code
    };
    let answered = Some(ErrorCode::ScoreUnparseable);
    app.connect("openrouter", fake.url()).await?;
    assert_eq!(score(streamed("OK")).await, answered);
    fake.script(refusal(500, r#"{"error":{"message":"oops"}}"#));
    assert_eq!(app.test("openrouter").await?["state"], "failed");
    assert_eq!(fault().await?, "provider_error", "after a good call");

    let too_long = r#"{"error":{"code":400,"message":"too long"}}"#;
    let failed = score(refusal(400, too_long)).await;
    assert_eq!(failed, Some(ErrorCode::BadRequest));
    assert_eq!(fault().await?, "provider_error", "after no answer");
    assert_eq!(score(streamed("OK")).await, answered);
    assert_eq!(fault().await?, Value::Null, "after an answer");
    let test = app.connection("openrouter").await?["last_test"].clone();
    assert_eq!(test["state"], "failed");
    Ok(())
}

#[tokio::test]
async fn r3_10_an_address_where_nothing_listens_is_a_network_error_that_cost_nothing() -> Outcome {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let gone = format!("http://{}", listener.local_addr()?);
    drop(listener);
    let app = App::new().await?;
    app.connect("openrouter", &gone).await?;
    assert_eq!(app.test("openrouter").await?["error_code"], "network");
    let ledger = app.ledger().await?;
    assert_eq!(ledger[0]["cost_usd"], 0.0);
    assert_eq!(ledger[0]["state"], "failed");
    Ok(())
}

#[tokio::test]
async fn r3_10_a_provider_that_never_answers_or_goes_silent_ends_the_test_as_timeout() -> Outcome {
    let started = json!({ "choices": [{ "delta": { "content": "O" } }] });
    let started = Reply::stream().chunk(format!("data: {started}\n\n"));
    for ((reply, reached, _open), span) in [
        (Reply::nothing().hold(), FIRST_BYTE),
        (started.hold(), IDLE),
    ] {
        let fake = FakeLlm::start().await?;
        let app = App::new().await?;
        app.connect("openrouter", fake.url()).await?;
        fake.script(reply);
        let mut events = app.ctx.events.subscribe();
        app.press_test("openrouter").await?;
        soon(reached).await??;
        tokio::select! {
            biased;
            ended = ended(&mut events) => ended?,
            () = pass(&app.seam, span) => {}
        }
        let test = app.connection("openrouter").await?["last_test"].clone();
        assert_eq!(test["error_code"], "timeout", "{span:?}");
        let ledger = app.ledger().await?;
        assert_eq!(ledger[0]["cost_source"], "unknown", "{span:?}");
        assert_eq!(ledger[0]["cost_usd"], Value::Null, "{span:?}");
    }
    Ok(())
}

/// Moves the clock past `span` again and again, because no event says when the client starts to wait.
async fn pass(seam: &Seam, span: Duration) {
    loop {
        seam.run(span);
        tokio::task::yield_now().await;
    }
}

/// This file of SQLite holds page numbers and no text (<https://sqlite.org/walformat.html#the_wal_index_file_format>).
/// Windows refuses to read it while the store writes.
fn is_index_of_the_log(path: &Path) -> bool {
    path.to_string_lossy().ends_with("-shm")
}

#[tokio::test]
async fn r3_12_the_key_is_in_no_file_no_answer_and_no_error() -> Outcome {
    let fake = FakeLlm::start().await?;
    let app = App::new().await?;
    let connected = app.connect("openrouter", fake.url()).await?;
    let echo = json!({ "error": { "code": 401, "message": format!("the key {KEY} is wrong") } });
    fake.script(refusal(401, &echo.to_string()));
    app.test("openrouter").await?;
    let answers = [
        connected,
        app.call("llm.providers.list", json!({})).await?,
        app.call("operations.list", json!({})).await?,
    ];
    for answer in answers {
        assert!(!answer.to_string().contains(KEY), "{answer}");
    }
    let secret_part = &KEY.as_bytes()["sk-or-v1-".len()..];
    let mut files = 0;
    for file in fs::read_dir(app.folder.path())? {
        let path = file?.path();
        if is_index_of_the_log(&path) {
            continue;
        }
        let bytes = fs::read(&path)?;
        let holds_it = bytes
            .windows(secret_part.len())
            .any(|part| part == secret_part);
        assert!(!holds_it, "{}", path.display());
        files += 1;
    }
    assert!(files > 0);

    for mistake in [
        json!({ "provider": "openrouter", "key": format!("{KEY} {KEY}") }),
        json!({ "provider": "openrouter", "key": KEY, "base_url": KEY }),
        json!({ "provider": "openrouter", "key": KEY, "base_url": format!("https://{KEY}@a.b") }),
    ] {
        let refused = app.call("llm.providers.connect", mistake).await;
        let error = refused.err().ok_or("it connected")?;
        assert!(!error.detail().contains(KEY), "{error}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_12_a_key_or_an_address_that_can_not_work_is_refused_and_changes_nothing() -> Outcome {
    let app = App::new().await?;
    let key = |key: &str| json!({ "provider": "anthropic", "key": key });
    for (input, code) in [
        (json!({ "provider": "anthropic" }), ErrorCode::KeyMissing),
        (key(" "), ErrorCode::KeyMissing),
        (key("a key"), ErrorCode::KeyInvalid),
        (key("a\nkey"), ErrorCode::KeyInvalid),
        (key("ключ"), ErrorCode::KeyInvalid),
        (json!({ "provider": "local" }), ErrorCode::AddressInvalid),
        (
            json!({ "provider": "claude", "key": KEY }),
            ErrorCode::InvalidInput,
        ),
    ] {
        let refused = app.refused("llm.providers.connect", input.clone()).await;
        assert_eq!(refused, Some(code), "{input}");
    }
    for address in [
        "localhost:11434",
        "ftp://a.b",
        "a.b/v1",
        "http://u:p@a.b",
        "http://a.b?k=1",
    ] {
        let input = json!({ "provider": "openai", "key": KEY, "base_url": address });
        let refused = app.refused("llm.providers.connect", input).await;
        assert_eq!(refused, Some(ErrorCode::AddressInvalid), "{address}");
    }
    for provider in ["anthropic", "openai", "local"] {
        assert_eq!(app.connection(provider).await?, Value::Null, "{provider}");
        let kept = app.ctx.secrets.get(format!("llm/{provider}")).await?;
        assert!(kept.is_none(), "{provider}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_12_a_keychain_that_refuses_is_named_and_leaves_no_row() -> Outcome {
    let app = App::on(TempDir::new()?, Secrets::locked()).await?;
    let input = json!({ "provider": "anthropic", "key": KEY });
    let refused = app.refused("llm.providers.connect", input).await;
    assert_eq!(refused, Some(ErrorCode::KeychainUnavailable));
    assert_eq!(app.connection("anthropic").await?, Value::Null);
    Ok(())
}

/// `Secrets::locked` refuses every use, so an action that touches the keychain fails here.
#[tokio::test]
async fn r3_12_what_the_screen_opens_with_touches_no_key_and_a_test_reads_it() -> Outcome {
    let fake = FakeLlm::start().await?;
    let app = App::new().await?;
    app.connect("openrouter", fake.url()).await?;
    let local = json!({ "provider": "local", "base_url": fake.url() });
    app.call("llm.providers.connect", local).await?;
    let connected = app.call("llm.providers.list", json!({})).await?;

    let app = app.restarted_with(Secrets::locked()).await?;
    assert_eq!(app.call("llm.providers.list", json!({})).await?, connected);
    assert_eq!(
        app.connection("openrouter").await?["key_hint"],
        "sk-or-v1-…WXYZ"
    );
    app.call("llm.routes.get", json!({})).await?;
    fake.script(refusal(200, r#"{"data":[{"id":"a"}]}"#));
    let list = app
        .call("llm.models.list", json!({ "provider": "local" }))
        .await?;
    assert_eq!(list["models"], json!(["a"]));
    let test = app.test("openrouter").await?;
    assert_eq!(test["error_code"], "keychain_unavailable");
    Ok(())
}

#[tokio::test]
async fn r3_12_a_key_deleted_outside_the_app_is_named_and_makes_no_call() -> Outcome {
    let fake = FakeLlm::start().await?;
    let app = App::new().await?;
    app.connect("openrouter", fake.url()).await?;
    app.ctx.secrets.delete("llm/openrouter".to_owned()).await?;
    assert_eq!(app.test("openrouter").await?["error_code"], "key_missing");
    assert!(fake.requests().is_empty());
    assert_eq!(app.ledger().await?, Vec::<Value>::new());
    Ok(())
}

#[tokio::test]
async fn r3_3_a_new_key_or_address_replaces_the_old_one_and_forgets_its_test() -> Outcome {
    let fake = FakeLlm::start().await?;
    let app = App::new().await?;
    app.connect("anthropic", fake.url()).await?;
    fake.script(refusal(500, "{}"));
    app.test("anthropic").await?;
    let input = json!({ "provider": "anthropic", "key": "a-short-key", "base_url": " " });
    app.call("llm.providers.connect", input).await?;
    assert_eq!(
        app.connection("anthropic").await?,
        json!({
            "base_url": "https://api.anthropic.com",
            "has_key": true,
            "key_hint": null,
            "last_test": null,
            "fault": null,
        })
    );
    Ok(())
}

#[tokio::test]
async fn r3_7_the_first_provider_gets_every_kind_of_work_and_a_second_gets_none() -> Outcome {
    let app = App::new().await?;
    app.connect("anthropic", "").await?;
    app.connect("openai", "").await?;
    let mut expected = KINDS.map(|kind| {
        let model = match kind {
            "tailor" | "cover" | "apply" | "chat" => "claude-sonnet-5-6",
            _ => "claude-haiku-5-5",
        };
        json!({ "kind": kind, "provider": "anthropic", "model": model })
    });
    let routes = app.call("llm.routes.get", json!({})).await?;
    assert_eq!(routes, json!({ "routes": expected, "resume_waits": false }));

    let moved = json!({ "kind": "chat", "provider": "openai", "model": "gpt-6.2-sol" });
    let off = json!({ "kind": "tailor", "provider": null, "model": null });
    let default_model = json!({ "kind": "score", "provider": "openai" });
    for route in [&moved, &off, &default_model] {
        app.call("llm.routes.set", route.clone()).await?;
    }
    expected[0] = json!({ "kind": "score", "provider": "openai", "model": "gpt-6-luna" });
    expected[1] = off;
    expected[7] = moved;
    let app = app.restarted().await?;
    let routes = app.call("llm.routes.get", json!({})).await?;
    assert_eq!(routes, json!({ "routes": expected, "resume_waits": false }));

    app.call("llm.providers.disconnect", json!({ "provider": "openai" }))
        .await?;
    for place in [0, 7] {
        expected[place] = json!({ "kind": KINDS[place], "provider": null, "model": null });
    }
    let routes = app.call("llm.routes.get", json!({})).await?;
    assert_eq!(routes, json!({ "routes": expected, "resume_waits": false }));
    Ok(())
}

/// A provider that is left with no work, or whose work the candidate turned off, is no first one.
#[tokio::test]
async fn r3_7_a_provider_gets_every_kind_of_work_while_nothing_else_does_any() -> Outcome {
    let app = App::new().await?;
    app.connect("openai", "").await?;
    app.connect("zai", "").await?;
    app.call("llm.providers.disconnect", json!({ "provider": "openai" }))
        .await?;
    app.connect("google", "").await?;
    let every = |provider: &str, model: &str| {
        let routes =
            KINDS.map(|kind| json!({ "kind": kind, "provider": provider, "model": model }));
        json!({ "routes": routes, "resume_waits": false })
    };
    let routes = app.call("llm.routes.get", json!({})).await?;
    assert_eq!(routes, every("google", "gemini-helium"));

    let off = json!({ "kind": "chat", "provider": null });
    app.call("llm.routes.set", off).await?;
    app.connect("xai", "").await?;
    let routes = app.call("llm.routes.get", json!({})).await?;
    let last = json!({ "kind": "chat", "provider": null, "model": null });
    assert_eq!(routes["routes"][7], last, "a kind turned off stays off");
    assert_eq!(routes["routes"][0]["provider"], "google");
    Ok(())
}

#[tokio::test]
async fn r3_7_a_provider_can_get_every_kind_of_work_at_once() -> Outcome {
    let app = App::new().await?;
    app.connect("anthropic", "").await?;
    app.connect("openai", "").await?;
    let every = |provider: &str, model: &str| {
        let routes =
            KINDS.map(|kind| json!({ "kind": kind, "provider": provider, "model": model }));
        json!({ "routes": routes, "resume_waits": false })
    };
    let input = json!({ "provider": "openai" });
    let routes = app.call("llm.routes.set_all", input).await?;
    assert_eq!(routes, every("openai", "gpt-6-luna"));
    let input = json!({ "provider": "anthropic", "model": "a-model" });
    app.call("llm.routes.set_all", input).await?;
    let routes = app.call("llm.routes.get", json!({})).await?;
    assert_eq!(routes, every("anthropic", "a-model"));
    let input = json!({ "provider": "anthropic" });
    let routes = app.call("llm.routes.set_all", input).await?;
    assert_eq!(routes["routes"][0]["model"], "claude-haiku-5-5");
    assert_eq!(routes["routes"][1]["model"], "claude-sonnet-5-6");
    let input = json!({ "kind": "cover", "provider": "anthropic" });
    let routes = app.call("llm.routes.set", input).await?;
    assert_eq!(routes["routes"][2]["model"], "claude-sonnet-5-6");
    let input = json!({ "provider": "anthropic", "model": "a-model" });
    app.call("llm.routes.set_all", input).await?;

    for (input, code) in [
        (json!({ "provider": "zai" }), ErrorCode::NoModel),
        (
            json!({ "provider": "openai", "model": " " }),
            ErrorCode::InvalidInput,
        ),
    ] {
        let refused = app.refused("llm.routes.set_all", input.clone()).await;
        assert_eq!(refused, Some(code), "{input}");
    }
    let routes = app.call("llm.routes.get", json!({})).await?;
    assert_eq!(routes, every("anthropic", "a-model"));
    Ok(())
}

#[tokio::test]
async fn r3_7_a_route_to_nothing_is_refused() -> Outcome {
    let app = App::new().await?;
    app.connect("anthropic", "").await?;
    for (input, code) in [
        (
            json!({ "kind": "score", "provider": "openai" }),
            ErrorCode::NoModel,
        ),
        (
            json!({ "kind": "score", "model": "a" }),
            ErrorCode::InvalidInput,
        ),
        (
            json!({ "kind": "score", "provider": "anthropic", "model": " " }),
            ErrorCode::InvalidInput,
        ),
        (
            json!({ "kind": "score", "provider": "anthropic", "model": " --a-flag" }),
            ErrorCode::InvalidInput,
        ),
        (
            json!({ "kind": "llm_test", "provider": "anthropic" }),
            ErrorCode::InvalidInput,
        ),
    ] {
        let refused = app.refused("llm.routes.set", input.clone()).await;
        assert_eq!(refused, Some(code), "{input}");
    }
    let refused = app.refused("llm.providers.test", json!({ "provider": "openai" }));
    assert_eq!(refused.await, Some(ErrorCode::NoModel));
    Ok(())
}

#[tokio::test]
async fn r3_12_a_removed_provider_leaves_no_key_behind() -> Outcome {
    let app = App::new().await?;
    app.connect("zai", "").await?;
    let input = json!({ "provider": "zai" });
    app.call("llm.providers.disconnect", input.clone()).await?;
    assert_eq!(app.connection("zai").await?, Value::Null);
    assert!(app.ctx.secrets.get("llm/zai".to_owned()).await?.is_none());
    app.call("llm.providers.disconnect", input).await?;
    Ok(())
}

#[tokio::test]
async fn r3_11_a_model_menu_holds_the_apps_list_or_the_live_one() -> Outcome {
    let fake = FakeLlm::start().await?;
    let app = App::new().await?;
    let list = app
        .call("llm.models.list", json!({ "provider": "openai" }))
        .await?;
    assert_eq!(
        list["models"],
        json!([
            "gpt-6-luna",
            "gpt-6.1-terra",
            "gpt-6.2-sol",
            "gpt-6.3-astra"
        ])
    );
    assert!(list["checked"].is_string());
    let live = json!({ "provider": "openrouter" });
    let refused = app.refused("llm.models.list", live.clone()).await;
    assert_eq!(refused, Some(ErrorCode::NoModel));

    for (provider, path, key) in [
        ("openrouter", "/models", "authorization"),
        ("anthropic", "/v1/models?limit=1000", "x-api-key"),
    ] {
        app.connect(provider, fake.url()).await?;
        fake.script(refusal(
            200,
            r#"{"data":[{"id":"b"},{"id":"a"},{"id":"b"}]}"#,
        ));
        let list = app
            .call("llm.models.list", json!({ "provider": provider }))
            .await?;
        assert_eq!(list, json!({ "models": ["a", "b"], "checked": null }));
        let asked = fake.requests().pop().ok_or("no request")?;
        assert_eq!(asked.path, path);
        assert!(asked.header(key).is_some_and(|sent| sent.contains(KEY)));
    }
    fake.script(refusal(401, r#"{"error":{"code":401,"message":"no"}}"#));
    let refused = app.refused("llm.models.list", live.clone()).await;
    assert_eq!(refused, Some(ErrorCode::AuthFailed));
    fake.script(refusal(200, "<html>"));
    let refused = app.refused("llm.models.list", live).await;
    assert_eq!(refused, Some(ErrorCode::UnknownReply));
    Ok(())
}

#[tokio::test]
async fn r3_3_a_model_on_this_computer_needs_an_address_no_key_and_costs_0() -> Outcome {
    let fake = FakeLlm::start().await?;
    let app = App::new().await?;
    let input = json!({ "provider": "local", "base_url": format!("{}/v1/", fake.url()) });
    app.call("llm.providers.connect", input).await?;
    let connection = app.connection("local").await?;
    assert_eq!(connection["base_url"], format!("{}/v1", fake.url()));
    assert_eq!(connection["has_key"], false);
    let first_route = async || {
        let routes = app.call("llm.routes.get", json!({})).await?;
        Ok::<_, CoreError>(routes["routes"][0].clone())
    };
    let score = |model: Value| json!({ "kind": "score", "provider": "local", "model": model });
    assert_eq!(first_route().await?, score(Value::Null));

    fake.script(refusal(200, r#"{"data":[{"id":"qwen"}]}"#));
    fake.script(Reply::nothing());
    assert_eq!(app.test("local").await?["error_code"], "network");
    assert_eq!(
        first_route().await?,
        score(Value::Null),
        "a test that failed"
    );

    fake.script(refusal(200, r#"{"data":[{"id":"qwen"}]}"#));
    fake.script(streamed("OK"));
    let test = app.test("local").await?;
    assert_eq!(test["answer"]["cost_usd"], 0.0, "{test}");
    assert_eq!(test["answer"]["cost_source"], "local");
    assert_eq!(first_route().await?, score(json!("qwen")));
    let asked = fake.requests().split_off(2);
    let paths: Vec<_> = asked.iter().map(|request| &*request.path).collect();
    assert_eq!(paths, ["/v1/models", "/v1/chat/completions"]);
    assert_eq!(asked[1].json()?["model"], "qwen");
    assert_eq!(asked[1].header("authorization"), None);
    Ok(())
}

#[tokio::test]
async fn r3_5_each_call_leaves_1_row_with_its_tokens_its_cost_and_its_end() -> Outcome {
    let fake = FakeLlm::start().await?;
    let app = App::new().await?;
    app.connect("openrouter", fake.url()).await?;
    let headers = [
        ("content-type", "text/event-stream"),
        ("x-generation-id", "gen-1"),
    ];
    let (reply, reached, open) = Reply::new(200, &headers).hold();
    let end = json!({
        "model": "a-model",
        "choices": [{ "delta": { "content": "OK" }, "finish_reason": "stop" }],
        "usage": { "prompt_tokens": 24, "completion_tokens": 4, "cost": 0.5 },
    });
    fake.script(reply.chunk(format!("data: {end}\n\ndata: [DONE]\n\n")));
    let mut events = app.ctx.events.subscribe();
    app.press_test("openrouter").await?;
    soon(reached).await??;
    let sent = app.ledger().await?;
    assert_eq!(sent[0]["state"], "sent");
    assert_eq!(sent[0]["cost_source"], Value::Null);
    open.send(()).map_err(|()| "the client left")?;
    ended(&mut events).await?;

    fake.script(refusal(401, r#"{"error":{"code":401,"message":"no"}}"#));
    app.test("openrouter").await?;
    let model = "anthropic/claude-haiku-5.5";
    let answered = json!({
        "kind": "llm_test", "provider": "openrouter", "model": model, "of_a_run": 1,
        "latency_ms": 0, "cost_source": "provider",
        "provider_ref": "gen-1", "tokens_in": 24, "tokens_out": 4, "cost_usd": 0.5,
        "state": "ok", "error_code": null,
    });
    let refused = json!({
        "kind": "llm_test", "provider": "openrouter", "model": model, "of_a_run": 1,
        "latency_ms": 0, "cost_source": "provider",
        "provider_ref": null, "tokens_in": null, "tokens_out": null, "cost_usd": 0.0,
        "state": "failed", "error_code": "auth_failed",
    });
    assert_eq!(app.ledger().await?, [answered, refused]);
    Ok(())
}

#[tokio::test]
async fn r3_1_an_action_calls_the_model_of_its_route_and_leaves_a_row_with_no_run() -> Outcome {
    let fake = FakeLlm::start().await?;
    let app = App::new().await?;
    connect_to(&fake, &app.ctx).await?;
    let route = json!({ "kind": "score", "provider": "openrouter", "model": "a-picked-model" });
    app.call("llm.routes.set", route).await?;
    fake.script(streamed(
        "===SCORE===\n78\n===REASONS===\n- fit | a reason | \"a title\"\n===BREAKDOWN===\na table",
    ));
    let input = json!({
        "resume": "a resume",
        "posting": { "title": "a title", "description": "a".repeat(200) },
    });
    let score = app.call("scoring.score", input).await?;
    assert_eq!(score["cost_usd"], 0.0004);
    let body = only(fake.requests())?.json()?;
    assert_eq!(body["model"], "a-picked-model");
    let ledger = app.ledger().await?;
    assert_eq!(ledger[0]["kind"], "score");
    assert_eq!(ledger[0]["model"], "a-picked-model");
    assert_eq!(ledger[0]["of_a_run"], 0);
    assert_eq!(ledger[0]["tokens_in"], 2400);
    Ok(())
}

#[tokio::test]
async fn r3_5_a_call_that_a_crash_cut_is_interrupted_at_the_next_start() -> Outcome {
    let fake = FakeLlm::start().await?;
    let app = App::new().await?;
    app.connect("openrouter", fake.url()).await?;
    let (reply, reached, _open) = Reply::nothing().hold();
    fake.script(reply);
    app.press_test("openrouter").await?;
    soon(reached).await??;
    let app = app.restarted().await?;
    let ledger = app.ledger().await?;
    assert_eq!(ledger.len(), 1);
    assert_eq!(ledger[0]["state"], "interrupted");
    assert_eq!(ledger[0]["cost_source"], "unknown");
    let test = app.connection("openrouter").await?["last_test"].clone();
    assert_eq!(test["state"], "interrupted");
    Ok(())
}

#[tokio::test]
async fn r3_5_a_cancelled_test_is_cancelled_in_the_ledger_too() -> Outcome {
    let fake = FakeLlm::start().await?;
    let app = App::new().await?;
    app.connect("openrouter", fake.url()).await?;
    let (reply, reached, _open) = Reply::nothing().hold();
    fake.script(reply);
    let mut events = app.ctx.events.subscribe();
    let operation = app.press_test("openrouter").await?;
    soon(reached).await??;
    app.call("operations.cancel", json!({ "id": operation["id"] }))
        .await?;
    ended(&mut events).await?;
    let ledger = app.ledger().await?;
    assert_eq!(ledger[0]["state"], "cancelled");
    assert_eq!(ledger[0]["error_code"], "cancelled");
    assert_eq!(ledger[0]["cost_source"], "unknown");
    Ok(())
}
