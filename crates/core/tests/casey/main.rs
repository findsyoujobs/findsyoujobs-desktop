//! Casey, the chat agent (`coding-agent/specs/13-chat-agent.md` section 6): a real store on the disk,
//! the real runner, and a server that answers as the model would.

#[path = "../common/chrome_clock.rs"]
mod chrome_clock;
#[path = "../common/model.rs"]
mod model;
#[cfg(unix)]
#[path = "../common/processes.rs"]
mod processes;
#[allow(dead_code, reason = "each test program uses its own part of it")]
#[path = "../../../cdp/tests/site/mod.rs"]
mod site;

mod autonomy;
#[cfg(unix)]
mod browsing;
mod change;
mod chats;
mod nudges;
mod plan;
mod refused;
mod reply;
mod sending;
mod tools;
mod turn;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chrome_clock::chrome_clock;
use findsyoujobs_core::browser::Host;
use findsyoujobs_core::clock::{Clock, Deadline, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher, call};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::FakeLlm;
use findsyoujobs_store::applications;
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{Connection, Store, StoreError};
use model::{connect_to, streamed};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::task::JoinHandle;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const NOW: i64 = 1_798_102_800_000;

fn on(folder: &TempDir) -> Outcome<Ctx> {
    let store = Arc::new(Store::open(folder.path())?);
    Ok(Ctx::new(PathBuf::new(), store, Arc::new(Clock::start(0)))?)
}

fn context() -> Outcome<(Ctx, TempDir)> {
    let folder = TempDir::new()?;
    Ok((on(&folder)?, folder))
}

/// The candidate turns "Submit on autopilot" on.
async fn says_yes(ctx: &Ctx) -> Outcome {
    let yes = json!({ "autopilot_apply": true });
    call(ACTIONS, ctx.clone(), "settings.update", yes).await?;
    Ok(())
}

fn code<T>(outcome: Result<T, CoreError>) -> Option<ErrorCode> {
    outcome.err().map(|error| error.code())
}

/// Casey's reply that calls 1 tool.
fn calls(say: &str, tool: &str, args: Value) -> String {
    json!({ "say": say, "call": { "tool": tool, "args": args } }).to_string()
}

fn says(text: &str) -> String {
    json!({ "say": text }).to_string()
}

fn job(title: &str) -> ScannedJob {
    ScannedJob {
        canonical_url: Some(format!("https://boards.greenhouse.io/kelpie/{title}")),
        fingerprint: None,
        title: title.to_owned(),
        company: "Kelpie Pay".to_owned(),
        location_text: "Pune".to_owned(),
        workplace: "onsite",
        description: "We run payments on Kafka and Postgres.".to_owned(),
        posted_at: Some(0),
        posted_text: String::new(),
        pay: Pay::default(),
        source: "greenhouse",
        board_url: Some("https://boards.greenhouse.io/kelpie".to_owned()),
        job_types: "[]".to_owned(),
        trust_flags: "[]".to_owned(),
        search_text: title.to_lowercase(),
        role_key: None,
    }
}

/// 1 run of the app on a data folder, with its queue going and a model that answers.
struct App {
    fake: FakeLlm,
    ctx: Ctx,
    hands: Seam,
    #[cfg_attr(
        windows,
        expect(dead_code, reason = "only the tests in Chrome move it")
    )]
    chrome: Arc<Seam>,
    dispatcher: Dispatcher,
    queue: JoinHandle<()>,
    folder: TempDir,
}

impl App {
    async fn on(
        folder: TempDir,
        fake: FakeLlm,
        secrets: Secrets,
        chromes: Vec<PathBuf>,
    ) -> Outcome<Self> {
        let (clock, hands) = Clock::seam(NOW, 0);
        let (of_chrome, chrome) = chrome_clock(NOW);
        let store = Arc::new(Store::open(folder.path())?);
        let ctx = Ctx {
            secrets,
            browser: Arc::new(Host::new(chromes, folder.path(), Arc::new(of_chrome))),
            ..Ctx::new(folder.path().to_owned(), store, Arc::new(clock))?
        };
        ctx.runner.recover().await?;
        Ok(Self {
            queue: tokio::spawn(dispatch_loop(ctx.clone())),
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            fake,
            ctx,
            hands,
            chrome,
            folder,
        })
    }

    async fn new() -> Outcome<Self> {
        Self::with(Vec::new()).await
    }

    async fn with(chromes: Vec<PathBuf>) -> Outcome<Self> {
        let app = Self::on(
            TempDir::new()?,
            FakeLlm::start().await?,
            Secrets::in_memory()?,
            chromes,
        )
        .await?;
        connect_to(&app.fake, &app.ctx).await?;
        says_yes(&app.ctx).await?;
        Ok(app)
    }

    /// Stops the app with its work half done, then starts it again on the same data folder.
    async fn restarted(self) -> Outcome<Self> {
        self.queue.abort();
        self.ctx.store.close()?;
        let secrets = self.ctx.secrets.clone();
        Self::on(self.folder, self.fake, secrets, Vec::new()).await
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
    }

    async fn job(&self, title: &str) -> Result<String, StoreError> {
        let job = job(title);
        let keep = move |db: &Connection| jobs::insert(db, &job, NOW);
        self.ctx.store.write(keep).await
    }

    /// An application that waits to be sent, with its resume written.
    async fn application(&self, title: &str) -> Outcome<String> {
        let job = self.job(title).await?;
        let start = move |db: &Connection| {
            let id = applications::start(db, &job, RequestedBy::User, NOW)?;
            db.execute_batch(
                "INSERT INTO resume (id, markdown, version, source_format, updated_at)
                VALUES (1, '# Asha', 1, 'typed', 0);
                INSERT INTO documents (id, application_id, operation_id, markdown, model,
                    resume_markdown, resume_version, created_at)
                SELECT 'paper', id, 'tailored', '# Asha', 'a-model', '# Asha', 1, 1 FROM applications;",
            )?;
            Ok(id)
        };
        Ok(self.ctx.store.write(start).await?.ok_or("no application")?)
    }

    /// Waits until the runner has nothing to do.
    async fn until_idle(&self) -> Outcome {
        within(async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let going = json!({ "states": ["queued", "running"] });
                if self.call("operations.list", going).await?["total"] == 0 {
                    return Ok(());
                }
                events.recv().await?;
            }
        })
        .await
    }

    async fn chat(&self) -> Outcome<String> {
        let chat = self.call("chats.new", json!({ "job_id": null })).await?;
        Ok(chat["id"].as_str().ok_or("no id")?.to_owned())
    }

    /// Sends 1 message to a new chat whose model answers with `replies`, and returns the chat at the
    /// end of the turn.
    async fn asked(&self, text: &str, replies: &[String]) -> Outcome<Value> {
        let chat = self.chat().await?;
        for reply in replies {
            self.fake.script(streamed(reply));
        }
        self.send(&chat, text).await?;
        self.rested(&chat).await
    }

    async fn send(&self, chat: &str, text: &str) -> Result<Value, CoreError> {
        self.call("chats.send", json!({ "id": chat, "text": text }))
            .await
    }

    /// Waits until no turn of the chat goes on, and returns the chat.
    async fn rested(&self, chat: &str) -> Outcome<Value> {
        self.until(chat, |chat| chat["card"]["turn"].is_null())
            .await
    }

    async fn until(&self, chat: &str, is_there: fn(&Value) -> bool) -> Outcome<Value> {
        within(async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let chat = self.call("chats.get", json!({ "id": chat })).await?;
                if is_there(&chat) {
                    return Ok(chat);
                }
                events.recv().await?;
            }
        })
        .await
    }
}

/// Asks in a new chat at this level. Casey's first reply calls the tool, and the rest are `then`.
async fn asked_at(
    app: &App,
    level: &str,
    tool: &str,
    args: Value,
    then: &[String],
) -> Outcome<Value> {
    let chat = app.chat().await?;
    app.call("chats.set_level", json!({ "id": chat, "level": level }))
        .await?;
    app.fake.script(streamed(&calls("I start.", tool, args)));
    for reply in then {
        app.fake.script(streamed(reply));
    }
    app.send(&chat, "Do it").await?;
    app.rested(&chat).await
}

/// Fails when what the test waits for has not come in 30 seconds.
async fn within<T>(wait: impl Future<Output = Outcome<T>>) -> Outcome<T> {
    let deadline = Deadline::lasting(Duration::from_secs(30));
    Clock::start(0).within(deadline, wait).await?
}

/// What the chat shows of its messages: who says it, the text, and the step's state or the error's code.
/// It leaves the plan out.
fn shown(chat: &Value) -> Vec<(String, String, String)> {
    let word = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let messages = chat["messages"].as_array().into_iter().flatten();
    messages
        .filter(|message| message["plan"].is_null())
        .map(|message| {
            let step = &message["step"];
            let how = [&step["error_code"], &step["state"], &message["error_code"]];
            let how = how
                .into_iter()
                .find(|how| how.is_string())
                .unwrap_or(&Value::Null);
            (word(&message["role"]), word(&message["text"]), word(how))
        })
        .collect()
}
