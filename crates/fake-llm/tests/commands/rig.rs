use std::error::Error;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use std::{fs, io};

use findsyoujobs_core::clock::{Clock, Seam};
use findsyoujobs_core::llm::{
    Call, Client, Engine, Failure, Kind, Message, Provider, Reply, Request, Role, Tools,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

pub type Outcome = Result<(), Box<dyn Error>>;

/// 2026-12-23 00:00:00 UTC.
pub const START: i64 = 1_797_984_000_000;
pub const SYSTEM: &str = "THE SYSTEM'S OWN WORDS";
pub const PROMPT: &str = "THE PROMPT'S OWN WORDS";
pub const REPLY: &str = "THE REPLY'S OWN WORDS";
pub const MODEL: &str = "the-model";

pub const CLAUDE: &str = "claude";
/// The tools that have no documented way to run with their own tools off, so the app runs none of them.
pub const UNSUPPORTED: [&str; 3] = ["codex", "agy", "grok"];

/// A folder of fake tools, the only one that the app looks in.
pub struct Folder {
    path: PathBuf,
    _temporary: Option<TempDir>,
}

impl Folder {
    pub fn new() -> io::Result<Self> {
        let folder = TempDir::new()?;
        Ok(Self {
            path: folder.path().to_owned(),
            _temporary: Some(folder),
        })
    }

    /// The folder of another process.
    pub fn at(path: PathBuf) -> Self {
        Self {
            path,
            _temporary: None,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn tools(&self) -> Tools {
        Tools::in_folders(OsString::from(self.path()), &self.data())
    }

    /// The data folder of an app that has no other files.
    pub fn data(&self) -> PathBuf {
        self.path().join("data")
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
    pub tools: Tools,
    pub may_pay_extra: bool,
    client: Client,
}

impl Rig {
    pub fn new() -> Result<Self, Box<dyn Error>> {
        let (clock, seam) = Clock::seam(START, 0);
        let clock = Arc::new(clock);
        let folder = Folder::new()?;
        Ok(Self {
            tools: folder.tools(),
            folder,
            seam,
            cancel: CancellationToken::new(),
            may_pay_extra: false,
            client: Client::new(Arc::clone(&clock))?,
            clock,
        })
    }

    pub async fn ask(&self) -> Result<Result<Reply, Box<Failure>>, Box<dyn Error>> {
        self.ask_all(vec![(Role::User, PROMPT)]).await
    }

    pub async fn ask_all(
        &self,
        messages: Vec<(Role, &str)>,
    ) -> Result<Result<Reply, Box<Failure>>, Box<dyn Error>> {
        let found = self.tools.find(&self.clock).await?;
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
            provider: Provider::Claude,
            engine: &engine,
            model: MODEL,
            key: None,
            may_pay_extra: self.may_pay_extra,
            request: &request,
        };
        Ok(self.client.run(call, &self.cancel, |_| {}).await)
    }

    /// The answer comes before the tool ended, so a test that looks at what is left waits by a quit.
    pub async fn quit(&self) -> Outcome {
        soon(self.tools.quit(&self.clock)).await
    }

    pub async fn failure(&self) -> Result<Box<Failure>, Box<dyn Error>> {
        match soon(self.ask()).await?? {
            Ok(reply) => Err(format!("a reply of {} characters", reply.text.len()).into()),
            Err(failure) => Ok(failure),
        }
    }
}

/// Hears from a fake tool or its child, which holds a connection open for as long as it lives.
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

/// What `claude` prints for a call that says `text`, in the shape it had in the lab's runs. The 2 fields
/// that the lab did not keep, `apiKeySource` and `isUsingOverage`, are as `@anthropic-ai/claude-agent-sdk`
/// types them.
pub fn answer(text: &str) -> Vec<Value> {
    vec![
        json!({ "type": "system", "subtype": "init", "session_id": "a-session", "model": MODEL, "tools": [], "apiKeySource": "none" }),
        json!({ "type": "rate_limit_event", "rate_limit_info": { "status": "allowed", "resetsAt": 1_798_030_800, "rateLimitType": "five_hour", "overageStatus": "rejected", "isUsingOverage": false } }),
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
    ]
}

/// The same answer once the plan is used up and the account pays for more. `limits` is what `claude`
/// says about it, by the types of `@anthropic-ai/claude-agent-sdk`.
pub fn extra_usage(text: &str, limits: Value, usd: Value) -> String {
    let mut events = answer(text);
    events[1]["rate_limit_info"] = limits;
    events[3]["total_cost_usd"] = usd;
    lines(&events)
}

/// The run of a call that prints `out`.
pub fn call(out: &str) -> Value {
    json!({ "on": ["-p"], "out": out })
}

/// The run of the free command that says who is signed in.
pub fn status(says: Value) -> Value {
    json!({ "on": ["auth", "status"], "out": says.to_string() })
}

pub fn signed_in() -> Value {
    status(json!({
        "loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty",
        "email": "someone@example.com", "subscriptionType": "pro",
    }))
}

pub fn signed_out() -> Value {
    let mut out = status(json!({ "loggedIn": false, "authMethod": "none" }));
    out["exit"] = json!(1);
    out
}

pub fn pays_by_key() -> Value {
    status(json!({ "loggedIn": true, "authMethod": "api_key" }))
}

/// A tool that is signed in, and plays `call` for a call.
pub fn plays(call: Value) -> Value {
    json!([call, signed_in()])
}
