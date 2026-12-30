//! The Applier on forms that Chrome recorded on an employer's own site in a state where a run once went
//! wrong (`fixtures/apply/PROVENANCE.md`): a real store on the disk, the real runner and the real
//! Chrome. An employer's own live form proves the rest.
//! The app has no pipe to Chrome on Windows yet, so these run on macOS and Linux.
#![cfg(unix)]

#[path = "common/model.rs"]
mod model;
#[path = "common/processes.rs"]
mod processes;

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
use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_store::Store;
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use model::{connect_to, streamed};
use processes::chrome_is_gone;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::select;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const NOW: i64 = 1_798_102_800_000;
const POSTING: &str = "/inmobi/jobs/8410783";
const RESUME: &str = "\
# Asha Verma

asha@example.com

## Experience

**Senior engineer, Brightwater, Mar 2021 - Present**

- Moved 40 services to Kafka with no lost message
";
const TAILORED: &str = r#"{"lines":[{"id":1}],"notes":[]}"#;

fn facts() -> Value {
    json!({
        "first_name": "Asha",
        "last_name": "Verma",
        "preferred_name": "",
        "email": "asha@example.com",
        "phone": "",
        "street": "",
        "city": "",
        "region": "",
        "postal_code": "",
        "country": "",
        "linkedin": "",
        "github": "",
        "website": "",
        "work_rights": [],
        "notice": null,
        "current_pay": null,
    })
}

/// 1 run of the app on a data folder, with its queue going.
struct App {
    ctx: Ctx,
    seam: Seam,
    dispatcher: Dispatcher,
    folder: TempDir,
    llm: FakeLlm,
}

impl App {
    /// With a resume, a model that knows no answer, and the facts that forms ask.
    async fn ready() -> Outcome<Self> {
        let folder = TempDir::new()?;
        let (clock, seam) = Clock::seam(NOW, 0);
        let store = Arc::new(Store::open(folder.path())?);
        let ctx = Ctx {
            secrets: Secrets::in_memory()?,
            ..Ctx::new(folder.path().to_owned(), store, Arc::new(clock))?
        };
        tokio::spawn(dispatch_loop(ctx.clone()));
        let app = Self {
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            ctx,
            seam,
            folder,
            llm: FakeLlm::start().await?,
        };
        connect_to(&app.llm, &app.ctx).await?;
        app.call("llm.routes.set", json!({ "kind": "extract" }))
            .await?;
        let resume =
            json!({ "markdown": RESUME, "source_format": "typed", "source_filename": null });
        app.call("resume.save", resume).await?;
        app.call("applicant.save", facts()).await?;
        app.llm.otherwise(|_| streamed(r#"{"answers":[]}"#));
        Ok(app)
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
    }

    /// An application for the job at `posting`, with its resume written.
    async fn application(&self, posting: String) -> Outcome<Value> {
        let job = ScannedJob {
            canonical_url: Some(posting),
            fingerprint: None,
            title: "Group Product Manager".to_owned(),
            company: "InMobi".to_owned(),
            location_text: String::new(),
            workplace: "remote",
            description: "Set strategy and roadmap for features.".to_owned(),
            posted_at: Some(NOW),
            posted_text: String::new(),
            pay: Pay::default(),
            source: "greenhouse",
            board_url: None,
            job_types: "[]".to_owned(),
            trust_flags: "[]".to_owned(),
            search_text: "group product manager".to_owned(),
            role_key: None,
        };
        let insert = move |db: &_| jobs::insert(db, &job, NOW);
        let job = self.ctx.store.write(insert).await?;
        self.llm.script(streamed(TAILORED));
        let application = self.call("jobs.apply", json!({ "id": job })).await?;
        Ok(application["card"]["id"].clone())
    }

    /// Queues the form of an application and waits until the app fills it.
    async fn start(&self, id: &Value) -> Outcome {
        let mut events = self.ctx.events.subscribe();
        self.call("apply.start", json!({ "id": id })).await?;
        let is_filling = async {
            loop {
                if let Event::OperationChanged { progress_note, .. } = events.recv().await?
                    && progress_note.as_deref() == Some("filling")
                {
                    return Ok(());
                }
            }
        };
        self.soon(None, is_filling).await
    }

    /// The form of an application once its run ended.
    async fn ended(&self, id: &Value) -> Outcome<Value> {
        let has_ended = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let form = self.call("apply.get", json!({ "id": id })).await?;
                if form["going"].is_null() {
                    return Ok(form);
                }
                events.recv().await?;
            }
        };
        self.soon(Some(Duration::from_mins(1)), has_ended).await
    }

    /// Gives the page to the candidate once the app has read its form, and waits until the run says that
    /// the form may be out.
    async fn given_away(&self, id: &Value) -> Outcome {
        let is_read = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let live = self.call("browser.pages", json!({})).await?;
                if live["pages"][0]["answers"].is_object() {
                    return Ok(live["pages"][0]["id"].clone());
                }
                while !matches!(events.recv().await?, Event::PagesChanged) {}
            }
        };
        let page = self.soon(None, is_read).await?;
        self.call("browser.take_control", json!({ "page": page }))
            .await?;
        let is_out = async {
            while self.call("apply.get", json!({ "id": id })).await?["runs"][0]["status"]
                != "submitting"
            {}
            Ok(())
        };
        self.soon(None, is_out).await
    }

    /// The end of `wait`. Each time the app neither ends it nor begins a wait on its own clock for a
    /// while, that clock passes `pause`, so that the app gives up what the page never does. With no
    /// `pause` the test fails then.
    async fn soon<T>(
        &self,
        pause: Option<Duration>,
        wait: impl Future<Output = Outcome<T>>,
    ) -> Outcome<T> {
        let limit = pause.map_or(Duration::from_mins(1), |_| Duration::from_secs(5));
        let (clock, limit) = (Clock::start(0), Deadline::lasting(limit));
        let (mut wait, mut waits) = (pin!(wait), self.seam.waits());
        loop {
            let step = async {
                select! {
                    biased;
                    done = &mut wait => Ok(Some(done)),
                    begun = waits.changed() => begun.map(|()| None),
                }
            };
            match (clock.within(limit, step).await, pause) {
                (Ok(step), _) => {
                    if let Some(done) = step? {
                        return done;
                    }
                }
                (Err(_), Some(pause)) => self.seam.run(pause),
                (Err(still), None) => return Err(still.into()),
            }
        }
    }
}

/// The app with an application for the posting whose form is `form`, and the server that plays it.
async fn posted(form: &'static str) -> Outcome<(App, FakeLlm, Value)> {
    let (app, employer) = (App::ready().await?, FakeLlm::start().await?);
    let page = [("Content-Type", "text/html; charset=utf-8")];
    employer.otherwise(move |_| Reply::new(200, &page).chunk(form));
    let posting = format!("{}{POSTING}", employer.url());
    let id = app.application(posting).await?;
    Ok((app, employer, id))
}

/// InMobi's form drew no resume after the app put it in, and its file input still held it.
async fn never_goes_out_without_its_resume(form: &'static str) -> Outcome {
    let (app, employer, id) = posted(form).await?;
    app.start(&id).await?;
    let form = app.ended(&id).await?;

    let asked = employer.requests().into_iter();
    let asked = asked.filter(|one| one.path.starts_with(POSTING)).count();
    assert_eq!(asked, 1, "the app pressed Submit: {:#}", form["runs"][0]);
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"], &run["detail"]];
    assert_eq!(ended, ["failed", "field_not_filled", "Resume/CV"]);
    let answers = form["answers"].as_array().cloned().unwrap_or_default();
    let resume = answers.iter().find(|one| one["label"] == "Resume/CV");
    let resume = resume.ok_or("the record has no resume")?;
    assert_eq!(resume["state"], "failed");
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}

#[tokio::test]
async fn r11_32_a_form_that_refused_the_resume_is_never_sent() -> Outcome {
    let form = include_str!("../../../fixtures/apply/greenhouse-resume-refused.html");
    never_goes_out_without_its_resume(form).await
}

#[tokio::test]
async fn r11_32_a_form_that_ignored_the_resume_is_never_sent() -> Outcome {
    let form = include_str!("../../../fixtures/apply/greenhouse-resume-ignored.html");
    never_goes_out_without_its_resume(form).await
}

const FORM: &str = include_str!("../../../fixtures/apply/greenhouse-resume-ignored.html");

#[tokio::test]
async fn r9_5_what_the_candidate_types_in_the_form_stays_after_the_hand_back() -> Outcome {
    let (app, _employer, id) = posted(FORM).await?;
    app.start(&id).await?;
    app.given_away(&id).await?;
    let press = |down: bool, key: &str, code: &str, key_code: u8| json!({ "type": "key", "down": down, "key": key, "code": code, "key_code": key_code });
    let to_the_first_name = [("Tab", "Tab", 9), ("Tab", "Tab", 9), ("k", "KeyK", 75)];
    let keys = to_the_first_name.into_iter();
    let keys =
        keys.flat_map(|(key, code, by)| [true, false].map(|down| press(down, key, code, by)));
    let input = json!({ "page": 1, "events": keys.collect::<Vec<_>>() });
    app.call("browser.input", input).await?;
    app.call("browser.hand_back", json!({ "page": 1 })).await?;

    let form = app.ended(&id).await?;
    let answers = form["answers"].as_array().cloned().unwrap_or_default();
    let of = |label: &str| {
        let mut own = answers.iter().filter(|one| one["label"] == label);
        let own = own.next().cloned().unwrap_or_default();
        [
            own["source"].clone(),
            own["answer"].clone(),
            own["state"].clone(),
        ]
    };
    assert_eq!(of("First Name"), ["candidate", "k", "filled"]);
    assert_eq!(of("Last Name"), ["applicant", "Verma", "filled"]);
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}

#[tokio::test]
async fn r9_5_a_form_may_be_out_for_as_long_as_the_candidate_has_the_page() -> Outcome {
    let (app, _employer, id) = posted(FORM).await?;
    app.start(&id).await?;
    app.given_away(&id).await?;
    apply::recover(&app.ctx).await?;
    let form = app.call("apply.get", json!({ "id": id })).await?;
    let runs = form["runs"].as_array().cloned().unwrap_or_default();
    let ends: Vec<_> = runs
        .iter()
        .map(|run| (&run["status"], &run["code"]))
        .collect();
    assert_eq!(
        ends,
        [(&json!("unconfirmed"), &json!("submit_unconfirmed"))]
    );
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}
