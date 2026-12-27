//! The Applier on copies of the real forms: a real store on the disk, the real runner, the real
//! Chrome, a server that plays the employer's system and one that answers as the model would.
//! The app has no pipe to Chrome on Windows yet, so these run on macOS and Linux.
#![cfg(unix)]

#[path = "../common/model.rs"]
mod model;
#[path = "../common/processes.rs"]
mod processes;

mod answers;
mod any_form;
mod ashby;
mod greenhouse;
mod lever;
mod needs;
mod own_asks;
mod unclear;
mod workday;

use std::error::Error;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::apply;
use findsyoujobs_core::clock::{Clock, Deadline, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::CoreError;
use findsyoujobs_core::event::Event;
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_ats::{FakeAts, Sent};
use findsyoujobs_fake_llm::{FakeLlm, Received};
use findsyoujobs_store::applicant::{Asking, ask};
use findsyoujobs_store::apply::Kind;
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use findsyoujobs_store::{Connection, Store};
use model::{connect_to, streamed};
use processes::chrome_is_gone;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::select;
use tokio::task::JoinHandle;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const NOW: i64 = 1_798_102_800_000;
const RESUME: &str = "\
# Asha Verma

asha@example.com | +91 98765 43210 | Pune, India | linkedin.com/in/asha-verma

## Summary

Backend engineer with 6 years in payments.

## Experience

**Senior engineer, Brightwater, Mar 2021 - Present**

- Moved 40 services to Kafka with no lost message

**Engineer, Harbour Bank, Jun 2018 - Feb 2021**

- Wrote the refunds service in Go

## Education

B.Tech Computer Science, COEP, 2018

## Skills

- **Data:** Redis, PostgreSQL, Kafka
";
const TAILORED: &str =
    r#"{"lines":[{"id":1},{"id":4,"keep":[3,2,1]},{"id":2},{"id":3}],"notes":[]}"#;
/// What the candidate told the app about questions that nobody else may answer.
const TOLD: [(&str, &str); 2] = [
    ("Do you have 8+ years of experience with Kafka?", "No"),
    ("Did you use AI tools to write this application?", "Yes"),
];
const WHY: &str = "You run payments on Kafka, and I moved 40 services to Kafka at Brightwater.";

/// What the model says to a question, with its proof.
fn answer(question: &Value) -> Value {
    let label = question["question"].as_str().unwrap_or_default();
    let is_first = question["part_of"] == "Work Experience 1";
    let has_error = !question["error"].is_null();
    let (answer, evidence) = match label {
        "School" => (json!("COEP Pune"), "B.Tech Computer Science, COEP, 2018"),
        "School or University" => (json!("COEP"), "B.Tech Computer Science, COEP, 2018"),
        "Field of Study" => (
            json!("Computer Science"),
            "B.Tech Computer Science, COEP, 2018",
        ),
        "Job Title" if is_first => (json!("Senior engineer"), ""),
        "Job Title" => (json!("Engineer"), ""),
        "Company" if is_first => (json!("Brightwater"), ""),
        "Company" => (json!("Harbour Bank"), ""),
        "Role Description" if is_first => {
            (json!("Moved 40 services to Kafka with no lost message"), "")
        }
        "Do you have 5+ years of experience in payments?" => (json!("Yes"), "6 years in payments"),
        "Which of these have you used at work?" => (json!(["Kafka", "PostgreSQL"]), ""),
        "Why do you want to work at Kelpie Pay?" => (json!(WHY), ""),
        "Current company" => (json!("Brightwater"), ""),
        "Which team do you want to join?" if has_error => (json!("Kafka"), ""),
        "Which team do you want to join?" => (json!("The team that runs Kafka."), ""),
        _ => (Value::Null, ""),
    };
    json!({ "answer": answer, "evidence": evidence })
}

/// The questions in a prompt of the Applier.
fn questions(received: &Received) -> Vec<Value> {
    let Ok(body) = received.json() else {
        return Vec::new();
    };
    let messages = body["messages"].as_array().cloned().unwrap_or_default();
    let texts = messages
        .iter()
        .filter_map(|message| message["content"].as_str());
    let table = texts.filter_map(|text| {
        let (_, rest) = text.split_once("=== QUESTIONS ===\n")?;
        serde_json::from_str(rest.lines().next()?).ok()
    });
    table.flat_map(|list: Vec<Value>| list).collect()
}

fn answers(received: &Received) -> String {
    let all = questions(received).into_iter().map(|question| {
        let mut said = answer(&question);
        said["id"] = question["id"].clone();
        said
    });
    json!({ "answers": all.collect::<Vec<_>>() }).to_string()
}

/// 1 run of the app on a data folder, with its queue going.
struct App {
    ats: FakeAts,
    llm: FakeLlm,
    ctx: Ctx,
    seam: Seam,
    dispatcher: Dispatcher,
    queue: JoinHandle<()>,
    folder: TempDir,
}

impl App {
    async fn on(folder: TempDir, ats: FakeAts, llm: FakeLlm, secrets: Secrets) -> Outcome<Self> {
        let (clock, seam) = Clock::seam(NOW, 0);
        let store = Arc::new(Store::open(folder.path())?);
        let ctx = Ctx {
            secrets,
            ..Ctx::new(folder.path().to_owned(), store, Arc::new(clock))?
        };
        ctx.runner.recover().await?;
        apply::recover(&ctx).await?;
        Ok(Self {
            queue: tokio::spawn(dispatch_loop(ctx.clone())),
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            ats,
            llm,
            ctx,
            seam,
            folder,
        })
    }

    /// With a resume, a model, the facts that forms ask and the candidate's own answers.
    async fn ready() -> Outcome<Self> {
        let app = Self::untold().await?;
        app.call("applicant.save", facts()).await?;
        let floor = json!({ "pay_floor": { "amount": 1_800_000, "currency": "INR" } });
        app.call("prefs.save", floor).await?;
        for (label, answer) in TOLD {
            app.tell(label, answer).await?;
        }
        Ok(app)
    }

    /// With a resume and a model, and no fact that a form asks.
    async fn untold() -> Outcome<Self> {
        let (ats, llm) = (FakeAts::start().await?, FakeLlm::start().await?);
        let app = Self::on(TempDir::new()?, ats, llm, Secrets::in_memory()?).await?;
        connect_to(&app.llm, &app.ctx).await?;
        app.call("llm.routes.set", json!({ "kind": "extract" }))
            .await?;
        let resume =
            json!({ "markdown": RESUME, "source_format": "typed", "source_filename": null });
        app.call("resume.save", resume).await?;
        app.llm.otherwise(|received| streamed(&answers(received)));
        Ok(app)
    }

    /// Keeps the candidate's answer to a question that an earlier form asked.
    async fn tell(&self, label: &str, answer: &str) -> Outcome {
        let words = label
            .to_lowercase()
            .replace(['?', '+'], "")
            .trim()
            .to_owned();
        let asking = Asking {
            words,
            label: label.to_owned(),
            kind: Kind::Choice,
            options: vec!["Yes".to_owned(), "No".to_owned()],
            nth: 0,
        };
        let keep = move |db: &Connection| ask(db, &asking, NOW);
        let key = self.ctx.store.write(keep).await?;
        self.call("applicant.answer", json!({ "key": key, "answer": answer }))
            .await?;
        Ok(())
    }

    /// Stops the app as a crash does, with its work half done, then starts it again.
    async fn restarted(self) -> Outcome<Self> {
        self.queue.abort();
        self.ctx.browser.close().await;
        self.ctx.store.close()?;
        Self::on(self.folder, self.ats, self.llm, self.ctx.secrets.clone()).await
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
    }

    /// An application for the posting of `system` that plays `scenario`, with its resume written.
    async fn application(&self, system: &str, scenario: &str) -> Outcome<String> {
        self.application_at("Kelpie Pay", system, scenario).await
    }

    async fn application_at(&self, company: &str, system: &str, scenario: &str) -> Outcome<String> {
        let job = ScannedJob {
            canonical_url: Some(self.ats.posting(system, scenario)),
            fingerprint: None,
            title: "Data engineer".to_owned(),
            company: company.to_owned(),
            location_text: "Pune, Maharashtra, India".to_owned(),
            workplace: "onsite",
            description: "We run payments on Kafka and Postgres.".to_owned(),
            posted_at: Some(NOW),
            posted_text: String::new(),
            pay: Pay::default(),
            source: "greenhouse",
            board_url: None,
            job_types: "[]".to_owned(),
            trust_flags: "[]".to_owned(),
            search_text: "data engineer".to_owned(),
            role_key: None,
        };
        let job = self
            .ctx
            .store
            .write(move |db| jobs::insert(db, &job, NOW))
            .await?;
        self.llm.script(streamed(TAILORED));
        let application = self.call("jobs.apply", json!({ "id": job })).await?;
        let id = application["card"]["id"].as_str().ok_or("no id")?;
        Ok(id.to_owned())
    }

    async fn form(&self, id: &str) -> Result<Value, CoreError> {
        self.call("apply.get", json!({ "id": id })).await
    }

    /// Queues the form of an application and waits until the run ends.
    async fn applied(&self, id: &str) -> Outcome<Value> {
        self.call("apply.start", json!({ "id": id })).await?;
        self.ended(id).await
    }

    async fn ended(&self, id: &str) -> Outcome<Value> {
        self.until(id, |form| form["going"] == Value::Null).await
    }

    async fn until(&self, id: &str, is_there: fn(&Value) -> bool) -> Outcome<Value> {
        let wait = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let form = self.form(id).await?;
                if is_there(&form) {
                    return Ok(form);
                }
                events.recv().await?;
            }
        };
        let there = soon(&self.seam, wait).await;
        if there.is_err() {
            eprintln!("it stands still at {:#}", self.form(id).await?);
        }
        there?
    }

    /// Queues the form of an application and waits until the app has clicked submit.
    async fn sending(&self, id: &str) -> Outcome {
        let mut events = self.ctx.events.subscribe();
        self.call("apply.start", json!({ "id": id })).await?;
        let wait = async {
            loop {
                let Event::OperationChanged { progress_note, .. } = events.recv().await?;
                if progress_note.as_deref() == Some("sending") {
                    return Ok(());
                }
            }
        };
        soon(&self.seam, wait).await?
    }

    fn sent(&self) -> Outcome<Sent> {
        let mut sent = self.ats.sent();
        assert_eq!(sent.len(), 1, "forms that came: {}", sent.len());
        sent.pop().ok_or_else(|| "nothing came".into())
    }

    /// The calls to a model for a form, and what each asked.
    fn asked(&self) -> Vec<Vec<String>> {
        let calls = self.llm.requests().into_iter().map(|received| {
            let labels = questions(&received).into_iter();
            let labels = labels.filter_map(|one| Some(one["question"].as_str()?.to_owned()));
            labels.collect::<Vec<_>>()
        });
        calls.filter(|labels| !labels.is_empty()).collect()
    }

    /// Ends the app's Chrome, and proves that none is left on its folder.
    async fn close_chrome(&self) -> Outcome {
        self.ctx.browser.close().await;
        chrome_is_gone(self.folder.path()).await
    }
}

/// How the 1 run of a scenario ended: its status, its code, what it says of that, and how many forms
/// the server got.
async fn ends(system: &str, scenario: &str) -> Outcome<(Value, Value, String, usize)> {
    let app = App::ready().await?;
    let id = app.application(system, scenario).await?;
    let form = app.applied(&id).await?;
    let run = &form["runs"][0];
    let says = [&run["detail"], &run["evidence"]].map(|text| text.as_str().unwrap_or_default());
    let ended = (
        run["status"].clone(),
        run["code"].clone(),
        says.join("|"),
        app.ats.sent().len(),
    );
    app.close_chrome().await?;
    Ok(ended)
}

/// Ends a test that hangs: for a minute of the computer's clock, `wait` did not end and the app began
/// no wait. The app's own clock stands still in these tests. A form takes hundreds of waits, and a
/// computer with much else to do takes over a minute for all of them.
async fn soon<T>(seam: &Seam, wait: impl Future<Output = Outcome<T>>) -> Outcome<Outcome<T>> {
    let (clock, limit) = (Clock::start(0), Deadline::lasting(Duration::from_mins(1)));
    let (mut wait, mut waits) = (pin!(wait), seam.waits());
    loop {
        let step = async {
            select! {
                biased;
                done = &mut wait => Ok(Some(done)),
                begun = waits.changed() => begun.map(|()| None),
            }
        };
        if let Some(done) = clock.within(limit, step).await?? {
            return Ok(done);
        }
    }
}

fn facts() -> Value {
    json!({
        "first_name": "Asha",
        "last_name": "Verma",
        "preferred_name": "",
        "email": "asha@example.com",
        "phone": "+91 98765 43210",
        "street": "",
        "city": "Pune",
        "region": "Maharashtra",
        "postal_code": "",
        "country": "IN",
        "linkedin": "",
        "github": "",
        "website": "",
        "work_rights": [{ "country": "IN", "right": "unrestricted" }],
        "notice": { "type": "working", "days": 30 },
        "current_pay": null,
    })
}
