use std::error::Error;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use std::{fs, io};

use findsyoujobs_core::clock::{Clock, Seam};
use findsyoujobs_core::llm::{
    Call, Client, Engine, Failure, Kind, Message, Progress, Provider, Reply, Request, Role, Tool,
    Tools,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

pub type Outcome = Result<(), Box<dyn Error>>;

/// 2026-12-23 00:00:00 UTC.
pub const START: i64 = 1_797_984_000_000;
pub const SYSTEM: &str = "THE SYSTEM'S OWN WORDS";
pub const PROMPT: &str = "THE PROMPT'S OWN WORDS";
pub const REPLY: &str = "THE REPLY'S OWN WORDS";
pub const MODEL: &str = "the-model";

pub const ALL: [(&str, Provider, Tool); 4] = [
    ("claude", Provider::Claude, Tool::Claude),
    ("codex", Provider::Codex, Tool::Codex),
    ("agy", Provider::Agy, Tool::Agy),
    ("grok", Provider::Grok, Tool::Grok),
];

/// A folder of fake tools, the only one that the app looks in.
pub struct Folder(TempDir);

impl Folder {
    pub fn new() -> io::Result<Self> {
        TempDir::new().map(Self)
    }

    pub fn path(&self) -> &Path {
        self.0.path()
    }

    pub fn tools(&self) -> Tools {
        Tools::in_folders(OsString::from(self.path()))
    }

    /// Puts the tool `name` in the folder, or changes what it plays.
    pub fn install(&self, name: &str, plays: &Value) -> io::Result<()> {
        fs::write(self.path().join(format!("{name}.json")), plays.to_string())?;
        let program = self.program(name);
        if program.exists() {
            return Ok(());
        }
        let fake = env!("CARGO_BIN_EXE_fake_cli");
        #[cfg(unix)]
        std::os::unix::fs::symlink(fake, program)?;
        #[cfg(windows)]
        fs::copy(fake, program)?;
        Ok(())
    }

    pub fn remove(&self, name: &str) -> io::Result<()> {
        fs::remove_file(self.program(name))
    }

    fn program(&self, name: &str) -> PathBuf {
        self.path()
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    }

    /// What each start of the tool was given, the oldest first.
    pub fn log(&self, name: &str) -> Result<Vec<Value>, Box<dyn Error>> {
        let log = self.path().join(format!("{name}.log"));
        if !log.exists() {
            return Ok(Vec::new());
        }
        let text = fs::read_to_string(log)?;
        let whole = text
            .split_inclusive('\n')
            .filter(|line| line.ends_with('\n'));
        Ok(whole.map(serde_json::from_str).collect::<Result<_, _>>()?)
    }

    /// The first start of the tool whose arguments hold `word`, once it came.
    pub async fn started(&self, name: &str, word: &str) -> Result<Value, Box<dyn Error>> {
        let found = async {
            loop {
                let mut starts = self.log(name)?.into_iter();
                if let Some(start) = starts.find(|start| has(start, word)) {
                    return Ok(start);
                }
                tokio::task::yield_now().await;
            }
        };
        soon(found).await?
    }
}

pub fn has(start: &Value, word: &str) -> bool {
    let args = start["args"].as_array();
    args.is_some_and(|args| args.iter().any(|arg| arg == word))
}

/// The 1 way to a model, on a clock that a test moves.
pub struct Rig {
    pub folder: Folder,
    pub seam: Seam,
    pub cancel: CancellationToken,
    pub clock: Arc<Clock>,
    /// The id of the last call's talk, once the app knows it.
    pub session: Mutex<Option<String>>,
    pub has_named_its_talk: Notify,
    client: Client,
}

impl Rig {
    pub fn new() -> Result<Self, Box<dyn Error>> {
        let (clock, seam) = Clock::seam(START, 0);
        let clock = Arc::new(clock);
        Ok(Self {
            folder: Folder::new()?,
            seam,
            cancel: CancellationToken::new(),
            session: Mutex::default(),
            has_named_its_talk: Notify::new(),
            client: Client::new(Arc::clone(&clock))?,
            clock,
        })
    }

    pub async fn ask(&self, name: &str) -> Result<Result<Reply, Box<Failure>>, Box<dyn Error>> {
        self.ask_all(name, vec![(Role::User, PROMPT)]).await
    }

    pub async fn ask_all(
        &self,
        name: &str,
        messages: Vec<(Role, &str)>,
    ) -> Result<Result<Reply, Box<Failure>>, Box<dyn Error>> {
        let named = ALL.into_iter().find(|(tool, ..)| *tool == name);
        let (_, provider, tool) = named.ok_or("no such tool")?;
        let found = self.folder.tools().find(&self.clock, tool).await?;
        let engine = Engine::Command(found.ok_or("the tool is not in the folder")?);
        let messages = messages.into_iter().map(|(role, text)| Message {
            role,
            text: text.to_owned(),
        });
        let request = Request {
            kind: Kind::Score,
            system: SYSTEM.to_owned(),
            messages: messages.collect(),
            max_tokens: 8,
        };
        let call = Call {
            provider,
            engine: &engine,
            model: MODEL,
            key: None,
            request: &request,
        };
        let hear = |progress: Progress<'_>| {
            if let Progress::Reference(id) = progress
                && let Ok(mut session) = self.session.lock()
            {
                *session = Some(id.to_owned());
                self.has_named_its_talk.notify_one();
            }
        };
        Ok(self.client.run(call, &self.cancel, hear).await)
    }

    pub async fn failure(&self, name: &str) -> Result<Box<Failure>, Box<dyn Error>> {
        match soon(self.ask(name)).await?? {
            Ok(reply) => Err(format!("a reply of {} characters", reply.text.len()).into()),
            Err(failure) => Ok(failure),
        }
    }
}

/// The child of a fake tool, which holds a connection open for as long as it lives.
pub struct Grandchild(TcpListener);

impl Grandchild {
    pub async fn expected() -> io::Result<Self> {
        TcpListener::bind("127.0.0.1:0").await.map(Self)
    }

    pub fn address(&self) -> io::Result<String> {
        Ok(self.0.local_addr()?.to_string())
    }

    /// Ends once the grandchild runs, with what ends when it dies.
    pub async fn lives(&self) -> Result<impl Future<Output = Outcome> + use<>, Box<dyn Error>> {
        let (mut open, _) = soon(self.0.accept()).await??;
        Ok(async move {
            let mut nothing = [0];
            match soon(open.read(&mut nothing)).await? {
                Ok(0) => Ok(()),
                Err(error) if error.kind() == io::ErrorKind::ConnectionReset => Ok(()),
                other => Err(format!("the grandchild lives on: {other:?}").into()),
            }
        })
    }
}

/// Ends with `event`, or fails once 20 s pass, so an app that never brings it fails its test.
#[expect(
    clippy::disallowed_methods,
    reason = "a tool that never ends must fail its test and not hang it. A test that passes ends on the event"
)]
pub async fn soon<T>(event: impl Future<Output = T>) -> Result<T, Box<dyn Error>> {
    Ok(tokio::time::timeout(Duration::from_secs(20), event).await?)
}

/// 1 event per line.
pub fn lines(events: &[Value]) -> String {
    events.iter().map(|event| format!("{event}\n")).collect()
}

/// What each tool prints for a call that says `text`, in the shape it had in the lab's runs. Grok's
/// is the one of its own user guide, `14-headless-mode.md`, since no run of it was made.
pub fn answer(name: &str, text: &str) -> Vec<Value> {
    match name {
        "claude" => vec![
            json!({ "type": "system", "subtype": "init", "session_id": "a-session", "model": MODEL, "tools": [] }),
            json!({ "type": "rate_limit_event", "rate_limit_info": { "status": "allowed", "resetsAt": 1_798_030_800, "rateLimitType": "five_hour" } }),
            json!({ "type": "assistant", "message": { "model": "the-model-20261001", "content": [{ "type": "text", "text": text }] } }),
            json!({
                "type": "result", "subtype": "success", "is_error": false, "result": text, "stop_reason": "end_turn",
                "usage": { "input_tokens": 2, "cache_creation_input_tokens": 939, "cache_read_input_tokens": 0, "output_tokens": 4 },
                "modelUsage": {
                    "the-model-20261001": { "inputTokens": 2, "outputTokens": 4, "cacheReadInputTokens": 7, "cacheCreationInputTokens": 939 },
                    "a-side-model": { "inputTokens": 1169, "outputTokens": 16, "cacheReadInputTokens": 0, "cacheCreationInputTokens": 0 },
                },
                "total_cost_usd": 0.0003149,
            }),
        ],
        "codex" => vec![
            json!({ "type": "thread.started", "thread_id": "a-thread" }),
            json!({ "type": "turn.started" }),
            json!({ "type": "item.completed", "item": { "id": "item_0", "type": "reasoning", "text": "thinking" } }),
            json!({ "type": "item.completed", "item": { "id": "item_1", "type": "agent_message", "text": text } }),
            json!({ "type": "turn.completed", "usage": { "input_tokens": 15_692, "cached_input_tokens": 7_296, "cache_write_input_tokens": 0, "output_tokens": 5, "reasoning_output_tokens": 0 } }),
        ],
        "agy" => vec![
            json!({ "event": "init", "conversation_id": "a-conversation" }),
            json!({ "event": "step_update", "step_update": { "step_type": "user_input", "state": "DONE" } }),
            json!({ "event": "step_update", "step_update": { "step_type": "agent_response", "state": "DONE" } }),
            json!({ "event": "result", "result": {
                "conversation_id": "a-conversation", "status": "SUCCESS", "response": text,
                "usage": { "input_tokens": 22_902, "output_tokens": 24, "thinking_tokens": 22, "cache_read_tokens": 0, "total_tokens": 22_926 },
            } }),
        ],
        _ => vec![
            json!({ "type": "thought", "data": "thinking" }),
            json!({ "type": "text", "data": &text[..1] }),
            json!({ "type": "text", "data": &text[1..] }),
            json!({ "type": "end", "stopReason": "end_turn", "sessionId": "a-session", "usage": { "input_tokens": 812, "output_tokens": 45, "cache_read_input_tokens": 3, "cache_creation_input_tokens": 0 } }),
        ],
    }
}

/// The word that only a call's arguments hold.
pub fn call_word(name: &str) -> &'static str {
    match name {
        "codex" => "exec",
        "agy" => "-p=",
        _ => "-p",
    }
}

/// The run of a call that prints `out`.
pub fn call(name: &str, out: &str) -> Value {
    json!({ "on": [call_word(name)], "out": out })
}

/// The runs of the free commands of a tool that is signed in.
pub fn signed_in(name: &str) -> Vec<Value> {
    match name {
        "claude" => vec![json!({ "on": ["auth", "status"], "out": json!({
            "loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty",
            "email": "someone@example.com", "subscriptionType": "pro",
        }).to_string() })],
        "codex" => vec![
            json!({ "on": ["app-server"], "reads": 3, "hangs": true, "out": lines(&[
                json!({ "id": 0, "result": { "userAgent": "codex" } }),
                json!({ "method": "account/updated", "params": {} }),
                json!({ "id": 1, "result": { "account": { "type": "chatgpt", "email": "someone@example.com", "planType": "plus" }, "requiresOpenaiAuth": true } }),
            ]) }),
            json!({ "on": ["debug", "models"], "out": json!({ "models": [
                { "slug": "a-model", "visibility": "list" },
                { "slug": "a-hidden-model", "visibility": "hide" },
            ] }).to_string() }),
        ],
        "agy" => vec![
            json!({ "on": ["models"], "out": "a-model-low\tA Model (Low)\na-model-high\tA Model (High)\n" }),
            json!({ "on": ["usage"], "out": agy_usage(0.99, "2026-12-23T04:00:00Z") }),
            json!({ "on": ["conversations", "clean"] }),
        ],
        _ => vec![
            json!({ "on": ["models"], "out": "You are logged in with grok.com.\n\nDefault model: grok-4.6\n\nAvailable models:\n  * grok-4.6 (default)\n  - grok-4.5\n" }),
            json!({ "on": ["sessions", "delete"] }),
        ],
    }
}

/// The runs of the free commands of a tool that nobody signed in to.
pub fn signed_out(name: &str) -> Vec<Value> {
    match name {
        "claude" => vec![
            json!({ "on": ["auth", "status"], "exit": 1, "out": json!({ "loggedIn": false, "authMethod": "none" }).to_string() }),
        ],
        "codex" => vec![
            json!({ "on": ["app-server"], "reads": 3, "hangs": true, "out": lines(&[
            json!({ "id": 0, "result": {} }),
            json!({ "id": 1, "result": { "account": null, "requiresOpenaiAuth": true } }),
        ]) }),
        ],
        "agy" => vec![
            json!({ "on": ["models"], "exit": 1, "err": "Error: Please sign in to view available models. Run agy to sign in.\n" }),
            json!({ "on": ["conversations", "clean"] }),
        ],
        _ => vec![
            json!({ "on": ["models"], "out": "You are not authenticated.\n\nDefault model: grok-4.6\n" }),
            json!({ "on": ["sessions", "delete"] }),
        ],
    }
}

pub fn agy_usage(left: f64, reset_time: &str) -> String {
    let bucket = |id: &str, left: f64, reset: &str| json!({ "id": id, "remaining_fraction": left, "reset_time": reset });
    json!({ "status": "SUCCESS", "command": { "name": "usage", "data": { "groups": [
        { "name": "Gemini Models", "buckets": [
            bucket("gemini-weekly", 0.9, "2026-12-30T09:42:17Z"),
            bucket("gemini-5h", left, reset_time),
        ] },
    ] } } })
    .to_string()
}

/// A tool that is signed in, and prints `out` for a call.
pub fn plays(name: &str, call: Value) -> Value {
    let mut plays = vec![call];
    plays.extend(signed_in(name));
    json!(plays)
}
