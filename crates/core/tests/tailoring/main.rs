//! A resume for 1 application, written by the real runner: a real store on the disk, a server that
//! answers as the model would, and the real Chrome that prints it.

#[path = "../common/chrome_clock.rs"]
mod chrome_clock;
#[path = "../common/model.rs"]
mod model;

mod back;
mod export;
mod hostile;
mod leaves;
mod one;
mod write;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use chrome_clock::chrome_clock;
use findsyoujobs_core::browser::{Host, installed_at};
use findsyoujobs_core::clock::{Clock, Deadline, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::{FakeLlm, Received};
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use findsyoujobs_store::{Connection, Store, StoreError};
use model::{connect_to, streamed};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::task::JoinHandle;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const NOW: i64 = 1_798_102_800_000;
const BOARD: &str = "https://boards.greenhouse.io/kelpie";
const POSTING: &str = "We run payments on Kafka and Postgres. You keep both fast.";
const RESUME: &str = "\
# Asha Verma

asha@example.com | +91 98765 43210 | Pune, India

## Summary

Backend engineer with 6 years in payments. Built ledgers that settle 4M transfers a day.

## Experience

**Senior engineer, Brightwater, 2021 - Present**

- Cut the nightly run from 6 h to 40 min
- Moved 40 services to Kafka with no lost message
- Reported to the CTO

**Engineer, Harbour Bank, 2018 - 2021**

- Wrote the refunds service in Go

## Education

B.Tech Computer Science, COEP, 2018

## Skills

- **Data:** Redis, PostgreSQL, Kafka
";
/// The lines a good answer picks: the summary, the skills in a new order, 2 lines of the newest job
/// and the 1 of the other.
const GOOD: &str = r#"{"lines":[{"id":1},{"id":6,"keep":[3,2,1]},{"id":3},{"id":2},{"id":5}],"notes":["Kafka leads."]}"#;

fn code<T>(outcome: Result<T, CoreError>) -> Option<ErrorCode> {
    outcome.err().map(|error| error.code())
}

fn posting(title: &str, description: &str) -> ScannedJob {
    ScannedJob {
        canonical_url: Some(format!("{BOARD}/{}", title.replace(' ', "-"))),
        fingerprint: None,
        title: title.to_owned(),
        company: "Kelpie Pay".to_owned(),
        location_text: "Pune".to_owned(),
        workplace: "onsite",
        description: description.to_owned(),
        posted_at: Some(NOW),
        posted_text: String::new(),
        pay: Pay::default(),
        source: "greenhouse",
        board_url: Some(BOARD.to_owned()),
        job_types: "[]".to_owned(),
        trust_flags: "[]".to_owned(),
        search_text: title.to_lowercase(),
        role_key: None,
    }
}

/// 1 run of the app on a data folder, with its queue going.
struct App {
    fake: FakeLlm,
    ctx: Ctx,
    seam: Seam,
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
        let (clock, seam) = Clock::seam(NOW, 0);
        let (of_chrome, chrome) = chrome_clock(NOW);
        let store = Arc::new(Store::open(folder.path())?);
        let ctx = Ctx {
            secrets,
            browser: Arc::new(Host::new(chromes, folder.path(), Arc::new(of_chrome))),
            downloads: Some(folder.path().join("Downloads")),
            ..Ctx::new(folder.path().to_owned(), store, Arc::new(clock))?
        };
        ctx.runner.recover().await?;
        Ok(Self {
            queue: tokio::spawn(dispatch_loop(ctx.clone())),
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            fake,
            ctx,
            seam,
            chrome,
            folder,
        })
    }

    async fn empty() -> Outcome<Self> {
        let fake = FakeLlm::start().await?;
        Self::on(TempDir::new()?, fake, Secrets::in_memory()?, installed_at()).await
    }

    async fn with(resume: &str) -> Outcome<Self> {
        Self::empty().await?.ready_with(resume).await
    }

    /// With this resume and a model that names no job titles, so each call is about a tailored resume.
    async fn ready_with(self, resume: &str) -> Outcome<Self> {
        connect_to(&self.fake, &self.ctx).await?;
        self.call("llm.routes.set", json!({ "kind": "extract" }))
            .await?;
        self.save(resume).await?;
        Ok(self)
    }

    /// Stops the app with its work half done, then starts it again on the same data folder.
    async fn restarted(self) -> Outcome<Self> {
        self.queue.abort();
        self.ctx.store.close()?;
        let secrets = self.ctx.secrets.clone();
        Self::on(self.folder, self.fake, secrets, installed_at()).await
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
    }

    async fn save(&self, resume: &str) -> Result<Value, CoreError> {
        let input =
            json!({ "markdown": resume, "source_format": "typed", "source_filename": null });
        self.call("resume.save", input).await
    }

    /// Keeps a job the way a scan does, and returns its id.
    async fn job(&self, title: &str, description: &str) -> Result<String, StoreError> {
        let job = posting(title, description);
        let keep = move |db: &Connection| jobs::insert(db, &job, NOW);
        self.ctx.store.write(keep).await
    }

    /// Presses Apply now on a new job, and returns the application's id.
    async fn applied(&self) -> Outcome<String> {
        let job = self.job("Data engineer", POSTING).await?;
        let application = self.call("jobs.apply", json!({ "id": job })).await?;
        let id = application["card"]["id"].as_str().ok_or("no id")?;
        Ok(id.to_owned())
    }

    /// Presses Apply now with 1 good answer on the way, and waits for the resume.
    async fn written(&self) -> Outcome<(String, Value)> {
        self.fake.script(streamed(GOOD));
        let id = self.applied().await?;
        let resume = self.settled(&id).await?;
        assert_eq!(resume["failed"], Value::Null, "{resume}");
        Ok((id, resume))
    }

    async fn resume(&self, application: &str) -> Result<Value, CoreError> {
        self.call("documents.get", json!({ "id": application }))
            .await
    }

    async fn again(&self, application: &str, guidance: &str) -> Result<Value, CoreError> {
        let input = json!({ "application_id": application, "guidance": guidance });
        self.call("documents.generate", input).await
    }

    /// Waits until nothing writes the resume, and returns where it stands then.
    async fn settled(&self, application: &str) -> Outcome<Value> {
        self.until(application, |resume| resume["writing"] == Value::Null)
            .await
    }

    async fn until_it_waits(&self, application: &str) -> Outcome<Value> {
        self.until(application, |resume| {
            resume["writing"]["state"] == "waiting"
        })
        .await
    }

    async fn until(&self, application: &str, is_there: fn(&Value) -> bool) -> Outcome<Value> {
        let wait = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let resume = self.resume(application).await?;
                if is_there(&resume) {
                    return Ok(resume);
                }
                events.recv().await?;
            }
        };
        let limit = Deadline::lasting(Duration::from_secs(30));
        Clock::start(0).within(limit, wait).await?
    }

    /// Waits until an operation is in this state.
    async fn until_it_is(&self, operation: &Value, state: &str) -> Outcome {
        let wait = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let input = json!({ "id": operation });
                if self.call("operations.get", input).await?["state"] == state {
                    return Ok(());
                }
                events.recv().await?;
            }
        };
        let limit = Deadline::lasting(Duration::from_secs(30));
        Clock::start(0).within(limit, wait).await?
    }

    /// Waits until the call number `failed` failed and waits for its next attempt, then lets that go out.
    async fn next_attempt(&self, failed: i64) -> Outcome {
        let gaps = "SELECT count(*) FROM llm_calls WHERE retry_at IS NOT NULL";
        let wait = async {
            while self.count(gaps).await? < failed {
                tokio::task::yield_now().await;
            }
            Ok::<_, StoreError>(())
        };
        let limit = Deadline::lasting(Duration::from_secs(30));
        Clock::start(0).within(limit, wait).await??;
        self.seam.run(Duration::from_secs(8));
        Ok(())
    }

    async fn count(&self, sql: &'static str) -> Result<i64, StoreError> {
        let read = move |db: &Connection| Ok(db.query_row(sql, [], |row| row.get(0))?);
        self.ctx.store.read(read).await
    }

    /// The text of every document the app keeps, the old ones too.
    async fn kept(&self) -> Result<String, StoreError> {
        let sql = "SELECT ifnull(group_concat(markdown), '') FROM documents";
        let read = move |db: &Connection| Ok(db.query_row(sql, [], |row| row.get(0))?);
        self.ctx.store.read(read).await
    }

    fn folder(&self) -> &Path {
        self.folder.path()
    }
}

/// The messages of a request to the model, each with who wrote it.
fn messages(request: &Received) -> Vec<(String, String)> {
    let body = request.json().unwrap_or_default();
    let messages = body["messages"].as_array().cloned().unwrap_or_default();
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    messages
        .iter()
        .map(|message| (text(&message["role"]), text(&message["content"])))
        .collect()
}
