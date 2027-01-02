//! The Applier on forms that Chrome recorded on an employer's own site in a state where a run once went
//! wrong (`fixtures/apply/PROVENANCE.md`): a real store on the disk, the real runner and the real
//! Chrome. An employer's own live form proves the rest.
//! The app has no pipe to Chrome on Windows yet, so these run on macOS and Linux.
#![cfg(unix)]

#[path = "common/chrome_clock.rs"]
mod chrome_clock;
#[path = "common/model.rs"]
mod model;
#[path = "common/processes.rs"]
mod processes;
#[path = "../../cdp/tests/program/mod.rs"]
mod program;
#[allow(dead_code, reason = "each test program uses its own part of it")]
#[path = "../../cdp/tests/waits/mod.rs"]
mod waits;

use std::error::Error;
use std::fs;
use std::path::Path;
use std::pin::pin;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use chrome_clock::chrome_clock;
use findsyoujobs_core::apply::{self, page::OpenPage};
use findsyoujobs_core::browser::{Host, installed_at};
use findsyoujobs_core::clock::{Clock, Deadline, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Caller, Ctx, Dispatcher, Turn, call};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::{FakeLlm, Received, Reply};
use findsyoujobs_store::chats::Level;
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use findsyoujobs_store::{Connection, Store};
use model::{connect_to, streamed};
use processes::chrome_is_gone;
use program::write_program;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::select;
use tokio::sync::{mpsc::unbounded_channel, oneshot, watch};
use tokio::task::JoinHandle;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const NOW: i64 = 1_798_102_800_000;
const POSTING: &str = "/inmobi/jobs/8410783";
/// How many postings a test made. Each address has its number, because a new server can get the port of one that ended.
static POSTINGS: AtomicUsize = AtomicUsize::new(1);
/// Where the server of a recording gives no answer.
const NEVER: &str = "/never";
/// How long the app looks if a page sends more after an answer, and after a request that failed.
const RESTS: Duration = Duration::from_secs(3);
const RETRIES: Duration = Duration::from_secs(5);
/// How long the server of a recording takes for a slow answer. An idle app has 1 pause to press too early.
const A_WHILE: Deadline = Deadline::lasting(Duration::from_secs(7));
/// The longest time between the starts of 2 requests in the 10 uploads that the old app recorded on Ashby.
const LONGEST_GAP: Deadline = Deadline::lasting(Duration::from_millis(2_040));
/// How long the app waits for the candidate to type a mailed code.
const CODE_TYPED: Duration = Duration::from_mins(20);
/// A limit that no wait of the app has.
const ENDLESS: Duration = Duration::MAX;
const PAGE: [(&str, &str); 1] = [("Content-Type", "text/html; charset=utf-8")];
const SCRIPT: [(&str, &str); 1] = [("Content-Type", "text/javascript")];
const RESUME: &str = "\
# Asha Verma

asha@example.com | +91 98765 43210 | Pune, India

## Experience

**Senior engineer, Brightwater, Mar 2021 - Present**

- Moved 40 services to Kafka with no lost message

## Education

**B.Tech in Computer Science, Pune Institute of Computer Technology, 2013 - 2017**
";
/// The end of the line that Cassia's form asks the candidate to sign.
const TO_SIGN: &str = "(enter your full name and today's date to confirm this)";
/// The app does nothing for this long before a test takes it to wait for what the page never does.
const IDLE: Duration = Duration::from_secs(2);
/// The longest wait for a page: an upload, and the answer to a submit.
const LONGEST: Duration = Duration::from_mins(1);
/// The limits of the app's own work, which the page has no part in: the count of a second's pictures, the end
/// of a cancelled run, and an act of the candidate.
const OF_THE_APP: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(10),
];
/// A wait of a test that lasts this long fails. CI ends a test after 5 minutes and says less.
const TOO_LONG: Deadline = Deadline::lasting(Duration::from_mins(4));
/// A program in the data folder that does something before each start of Chrome, for the tests of such a start.
const BEFORE_CHROME: &str = "before-chrome";
const PUNE_BY_THE_RESUME: [&str; 3] = [""; 3];
const TAILORED: &str = r#"{"lines":[{"id":1}],"notes":[]}"#;

fn facts() -> Value {
    json!({
        "first_name": "Asha",
        "last_name": "Verma",
        "preferred_name": "",
        "email": "asha@example.com",
        "phone": "+91 98765 43210",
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

/// The waits of the app that go on now, for a page and for Chrome itself.
struct Waits {
    for_a_page: watch::Receiver<Vec<Duration>>,
    for_chrome: watch::Receiver<Vec<Duration>>,
}

impl Waits {
    /// Ends once the app begins another one.
    async fn begin(&mut self) -> Outcome {
        select! {
            begun = self.for_a_page.changed() => Ok(begun?),
            begun = self.for_chrome.changed() => Ok(begun?),
        }
    }
}

/// 1 run of the app on a data folder, with its queue going.
struct App {
    ctx: Ctx,
    seam: Seam,
    chrome: Arc<Seam>,
    dispatcher: Dispatcher,
    queue: JoinHandle<()>,
    folder: TempDir,
    llm: FakeLlm,
}

impl App {
    /// Starts the app as its own launch does: it takes up the work that the last run left, and then its
    /// queue goes on.
    async fn on(folder: TempDir, llm: FakeLlm, secrets: Secrets) -> Outcome<Self> {
        let (clock, seam) = Clock::seam(NOW, 0);
        let store = Arc::new(Store::open(folder.path())?);
        let clock = Arc::new(clock);
        let (of_chrome, chrome) = chrome_clock(NOW);
        let before_chrome = folder.path().join(BEFORE_CHROME);
        let chromes = match before_chrome.exists() {
            true => vec![before_chrome],
            false => installed_at(),
        };
        let ctx = Ctx {
            secrets,
            browser: Arc::new(Host::new(chromes, folder.path(), Arc::new(of_chrome))),
            ..Ctx::new(folder.path().to_owned(), store, clock)?
        };
        ctx.runner.recover().await?;
        apply::recover(&ctx).await?;
        Ok(Self {
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            queue: tokio::spawn(dispatch_loop(ctx.clone())),
            ctx,
            seam,
            chrome,
            folder,
            llm,
        })
    }

    /// Stops the app with its work half done, then starts it again on the same data folder.
    async fn restarted(self) -> Outcome<Self> {
        self.queue.abort();
        self.ctx.store.close()?;
        self.leaves_chrome().await?;
        let secrets = self.ctx.secrets.clone();
        Self::on(self.folder, self.llm, secrets).await
    }

    /// With a resume, a model that knows no answer, and the facts that forms ask.
    async fn ready() -> Outcome<Self> {
        Self::ready_in(TempDir::new()?).await
    }

    async fn ready_in(folder: TempDir) -> Outcome<Self> {
        let llm = FakeLlm::start().await?;
        let app = Self::on(folder, llm, Secrets::in_memory()?).await?;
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

    /// The same, and a shell runs `command` before each start of Chrome.
    async fn that_runs_before_chrome(command: &str) -> Outcome<Self> {
        let folder = TempDir::new()?;
        let chrome = installed_at().into_iter().find(|chrome| chrome.is_file());
        let chrome = chrome.ok_or("this computer has no Google Chrome")?;
        let program = format!("#!/bin/sh\n{command}\nexec '{}' \"$@\"\n", chrome.display());
        write_program(&folder.path().join(BEFORE_CHROME), &program)?;
        Self::ready_in(folder).await
    }

    /// The same, and it writes down each Chrome that it starts.
    async fn that_notes_each_start() -> Outcome<Self> {
        Self::that_runs_before_chrome(r#"echo "$*" >>"$0.txt""#).await
    }

    /// Each Chrome that the app started to visit sites, the oldest first.
    fn started(&self) -> Outcome<Vec<&'static str>> {
        let visits_sites = format!("--user-data-dir={}/chrome ", self.folder.path().display());
        let notes = self.folder.path().join(format!("{BEFORE_CHROME}.txt"));
        let notes = fs::read_to_string(notes)?;
        let starts = notes.lines().filter(|flags| flags.contains(&visits_sites));
        let kind = |flags: &str| match flags.contains("BackgroundFetch") {
            true => "for a test",
            false => "for a send",
        };
        Ok(starts.map(kind).collect())
    }

    async fn closed(self) -> Outcome {
        self.leaves_chrome().await
    }

    /// Closes Chrome as a quit does.
    async fn leaves_chrome(&self) -> Outcome {
        let close = async {
            self.ctx.browser.close().await;
            Ok(())
        };
        self.soon(false, close).await?;
        chrome_is_gone(self.folder.path()).await
    }

    async fn stops_before_submit(&self, stops: bool) -> Outcome {
        let set = json!({ "stops_before_submit": stops });
        self.call("settings.update", set).await?;
        let told = self.call("settings.get", json!({})).await?;
        assert_eq!(told["stops_before_submit"], stops);
        Ok(())
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
    }

    /// What the app told the model of a question.
    fn told_the_model(&self, question: &str) -> Option<Value> {
        let requests = self.llm.requests();
        let mut asked = requests.iter().filter_map(questions).flatten();
        asked.find(|one| one["question"] == question)
    }

    /// An application for the job at `posting` in `place`, with its resume written.
    async fn application(&self, posting: String, place: &str) -> Outcome<Value> {
        let job = ScannedJob {
            canonical_url: Some(posting),
            fingerprint: None,
            title: "Group Product Manager".to_owned(),
            company: "InMobi".to_owned(),
            location_text: place.to_owned(),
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

    /// The form of an application, queued now, once its run ended.
    async fn applied(&self, id: &Value) -> Outcome<Value> {
        self.start(id).await?;
        self.ended(id).await
    }

    /// Queues the form of an application, waits until the app fills it, and returns the steps up to there.
    async fn start(&self, id: &Value) -> Outcome<Vec<String>> {
        let mut events = self.ctx.events.subscribe();
        self.call("apply.start", json!({ "id": id })).await?;
        let is_filling = async {
            let mut steps = Vec::new();
            while steps.last().is_none_or(|step| step != "filling") {
                if let Event::OperationChanged {
                    kind,
                    progress_note: Some(step),
                    ..
                } = events.recv().await?
                    && kind == "apply"
                {
                    steps.push(step);
                }
            }
            steps.dedup();
            Ok(steps)
        };
        self.soon(false, is_filling).await
    }

    async fn candidate_says(&self, said: &[(&str, &str)], other: &str) -> Outcome {
        let applicant = self.call("applicant.get", json!({})).await?;
        for question in applicant["questions"].as_array().into_iter().flatten() {
            let label = question["label"].as_str().unwrap_or_default();
            let mut said = said.iter().filter(|(words, _)| label.starts_with(words));
            let first = question["options"][0].as_str();
            let first = first.filter(|words| !words.is_empty()).unwrap_or(other);
            let answer = said.next().map_or(first, |(_, answer)| answer);
            let answer = json!({ "key": question["key"], "answer": answer });
            self.call("applicant.answer", answer).await?;
        }
        Ok(())
    }

    /// The form of an application once its run ended.
    async fn ended(&self, id: &Value) -> Outcome<Value> {
        self.recorded(id, |form| form["going"].is_null()).await
    }

    /// The form of an application once its record is as `is_it` says.
    async fn recorded(&self, id: &Value, is_it: impl Fn(&Value) -> bool) -> Outcome<Value> {
        let mut waits = self.waits();
        let is_there = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let form = self.call("apply.get", json!({ "id": id })).await?;
                if is_it(&form) {
                    return Ok(form);
                }
                select! {
                    changed = events.recv() => drop(changed?),
                    begun = waits.begin() => begun?,
                }
            }
        };
        self.soon(true, is_there).await
    }

    /// The run of the form once its page shows a CAPTCHA that the app leaves to the candidate.
    async fn at_the_captcha(&self) -> Outcome<Value> {
        let is_shown = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let running = json!({ "kind": "apply", "states": ["running"] });
                let list = self.call("operations.list", running).await?;
                let run = &list["operations"][0];
                if run["progress_note"] == "captcha" {
                    return Ok(run["id"].clone());
                }
                events.recv().await?;
            }
        };
        self.soon(true, is_shown).await
    }

    /// Calls `action`, and the run goes on until it is at `step`.
    async fn goes_to(&self, step: &str, action: &str, input: Value) -> Outcome {
        let mut events = self.ctx.events.subscribe();
        self.call(action, input).await?;
        let is_there = async {
            loop {
                if let Event::OperationChanged {
                    progress_note: Some(note),
                    ..
                } = events.recv().await?
                    && note == step
                {
                    return Ok(());
                }
            }
        };
        self.soon(true, is_there).await
    }

    /// The form once the candidate stopped its run.
    async fn stopped(&self, id: &Value) -> Outcome<Value> {
        let form = self.call("apply.get", json!({ "id": id })).await?;
        let operation = json!({ "id": form["going"]["operation_id"] });
        self.ends_by(id, "operations.cancel", operation).await
    }

    /// The form once `action` stopped its run and the app read what became of it. As the window does, it asks again
    /// only after news of an operation.
    async fn ends_by(&self, id: &Value, action: &str, input: Value) -> Outcome<Value> {
        let mut events = self.ctx.events.subscribe();
        self.call(action, input).await?;
        let is_read = async {
            loop {
                let form = self.call("apply.get", json!({ "id": id })).await?;
                if form["going"].is_null() && form["runs"][0]["status"] != "submitting" {
                    return Ok(form);
                }
                while !matches!(events.recv().await?, Event::OperationChanged { .. }) {}
            }
        };
        self.soon(true, is_read).await
    }

    /// The page of the form once the count of its answers is as `is_time` says.
    async fn page_with(&self, is_time: fn(&Value) -> bool) -> Outcome<Value> {
        self.page_where(|page| is_time(&page["answers"])).await
    }

    /// The page of 1 of the open forms once the count of its answers is as `is_time` says.
    async fn page_of(&self, id: &Value, is_time: fn(&Value) -> bool) -> Outcome<Value> {
        let is_it = |page: &Value| page["application_id"] == *id && is_time(&page["answers"]);
        self.page_where(is_it).await
    }

    async fn page_where(&self, is_it: impl Fn(&Value) -> bool) -> Outcome<Value> {
        let is_read = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let live = self.call("browser.pages", json!({})).await?;
                let mut pages = live["pages"].as_array().into_iter().flatten();
                if let Some(page) = pages.rfind(|page| is_it(page)) {
                    return Ok(page["id"].clone());
                }
                while !matches!(events.recv().await?, Event::PagesChanged) {}
            }
        };
        self.soon(true, is_read).await
    }

    /// The candidate asks the app to stop before it presses Submit on the form.
    async fn pauses(&self, id: &Value) -> Outcome<Value> {
        let asked = json!({ "id": id, "is_on": true });
        Ok(self.call("apply.pause", asked).await?)
    }

    /// What a live page says of a pause before the press on Submit.
    async fn pause_of(&self, page: &Value) -> Outcome<Value> {
        let live = self.call("browser.pages", json!({})).await?;
        let pages = live["pages"].as_array().into_iter().flatten();
        let own = pages.into_iter().find(|one| one["id"] == *page);
        Ok(own.ok_or("the page is gone")?["pause"].clone())
    }

    /// Waits until the app came to the pause before the press on Submit.
    async fn reaches_the_pause(&self, page: &Value) -> Outcome {
        let is_there = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                if self.pause_of(page).await? == "reached" {
                    return Ok(());
                }
                while !matches!(events.recv().await?, Event::PagesChanged) {}
            }
        };
        self.soon(false, is_there).await
    }

    /// Goes to "First Name" of NICE's form as the candidate does, and presses 1 key there.
    async fn press_in_the_first_name(
        &self,
        page: &Value,
        key: &str,
        by: u8,
    ) -> Result<Value, CoreError> {
        let click = |action: &str, held: bool| json!({ "type": "mouse", "action": action, "x": 0.002, "y": 0.5, "held": held, "wheel": 0.0 });
        let press = |down: bool, key: &str, by: u8| json!({ "type": "key", "down": down, "key": key, "code": key, "key_code": by });
        let mut events = vec![click("mousePressed", true), click("mouseReleased", false)];
        let to_the_first_name = [("Tab", 9); 5];
        for (key, by) in to_the_first_name.into_iter().chain([(key, by)]) {
            events.extend([press(true, key, by), press(false, key, by)]);
        }
        self.call("browser.input", json!({ "page": page, "events": events }))
            .await
    }

    /// The candidate clicks beside the form and presses `key`, which goes to the field that has the focus then.
    async fn types_beside(
        &self,
        page: &Value,
        (key, code, by): (&str, &str, u8),
    ) -> Result<Value, CoreError> {
        let click = |action: &str, held: bool| json!({ "type": "mouse", "action": action, "x": 0.002, "y": 0.5, "held": held, "wheel": 0.0 });
        let press = |down: bool| json!({ "type": "key", "down": down, "key": key, "code": code, "key_code": by });
        let events = [
            click("mousePressed", true),
            click("mouseReleased", false),
            press(true),
            press(false),
        ];
        self.call("browser.input", json!({ "page": page, "events": events }))
            .await
    }

    /// The candidate clicks at a place, in parts of the page's width and height.
    async fn clicks_at(&self, page: &Value, x: f64, y: f64) -> Result<Value, CoreError> {
        let click = |action: &str, held: bool| json!({ "type": "mouse", "action": action, "x": x, "y": y, "held": held, "wheel": 0.0 });
        let events = [click("mousePressed", true), click("mouseReleased", false)];
        self.call("browser.input", json!({ "page": page, "events": events }))
            .await
    }

    /// The candidate clicks once in a page that they have. Gives the steps once they say that the form may be out.
    async fn presses_once(&self, page: &Value, id: &Value) -> Outcome<Value> {
        let mut events = self.ctx.events.subscribe();
        self.clicks_at(page, 0.002, 0.5).await?;
        let is_told = async {
            loop {
                while !matches!(events.recv().await?, Event::PagesChanged) {}
                let steps = self.call("apply.steps", json!({ "id": id })).await?;
                if steps["may_be_out"] == true {
                    return Ok(steps);
                }
            }
        };
        self.soon(false, is_told).await
    }

    /// Gives the page to the candidate once the count of its answers is as `is_time` says, and waits until
    /// the run has let it go.
    async fn given_away(&self, id: &Value, is_time: fn(&Value) -> bool) -> Outcome<Value> {
        let page = self.page_of(id, is_time).await?;
        let drive = json!({ "page": page });
        self.call("browser.take_control", drive).await?;
        let is_theirs = async {
            let steps = json!({ "id": id });
            while !said_of(&self.call("apply.steps", steps.clone()).await?)
                .contains(&("taken", "waiting"))
            {}
            Ok(page)
        };
        self.soon(false, is_theirs).await
    }

    /// Waits until the server of the form has it.
    async fn sends_to(&self, employer: &FakeLlm, id: &Value) -> Outcome {
        let is_there = async {
            while forms_at(employer) == 0 {
                self.call("apply.get", json!({ "id": id })).await?;
            }
            Ok(())
        };
        self.soon(true, is_there).await
    }

    fn waits(&self) -> Waits {
        Waits {
            for_a_page: self.seam.waits(),
            for_chrome: self.chrome.waits(),
        }
    }

    /// The end of `wait`. Each time the app neither ends it nor begins another wait for a while, the app's clock
    /// passes the shortest of its waits for the page if `passes`, so that the app gives up what the page never
    /// does.
    async fn soon<T>(&self, passes: bool, wait: impl Future<Output = Outcome<T>>) -> Outcome<T> {
        let clock = Clock::start(0);
        let (mut wait, mut waits) = (pin!(wait), self.waits());
        let ends = async {
            loop {
                let step = async {
                    select! {
                        biased;
                        done = &mut wait => done.map(Some),
                        begun = waits.begin() => begun.map(|()| None),
                    }
                };
                if let Ok(step) = clock.within(Deadline::lasting(IDLE), step).await {
                    if let Some(done) = step? {
                        return Ok(done);
                    }
                } else if passes {
                    let waits = waits.for_a_page.borrow().clone().into_iter();
                    let for_the_page =
                        waits.filter(|wait| *wait <= LONGEST && !OF_THE_APP.contains(wait));
                    if let Some(shortest) = for_the_page.min() {
                        self.seam.run(shortest);
                    }
                }
            }
        };
        match clock.within(TOO_LONG, ends).await {
            Ok(done) => done,
            Err(_) => {
                let waits = self.waits();
                let (page, chrome) = (waits.for_a_page.borrow(), waits.for_chrome.borrow());
                Err(
                    format!("the app still waits for a page {page:?}, for Chrome {chrome:?}")
                        .into(),
                )
            }
        }
    }
}

fn questions(request: &Received) -> Option<Vec<Value>> {
    let body = request.json().ok()?;
    let prompt = body["messages"].as_array()?.last()?["content"].as_str()?;
    let (_, rest) = prompt.split_once("=== QUESTIONS ===\n")?;
    serde_json::from_str(rest.lines().next()?).ok()
}

/// The app with an application for the posting whose form is `form`, and the server that plays it.
async fn posted(form: &'static str) -> Outcome<(App, FakeLlm, Value)> {
    let app = App::ready().await?;
    let (employer, id) = application_on(&app, form, "").await?;
    Ok((app, employer, id))
}

/// InMobi's form drew no resume after the app put it in, and its file input still held it.
async fn never_goes_out_without_its_resume(form: &'static str) -> Outcome {
    let (app, employer, id) = posted(form).await?;
    let form = app.applied(&id).await?;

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
    app.closed().await
}

/// Digital Green's form asks 2 questions that each have a "Yes" box and a "No" box. A rule knows the
/// answer to one of them.
#[tokio::test]
async fn r11_15_a_yes_box_and_a_no_box_are_1_question_with_1_answer() -> Outcome {
    const SKILL: &str = "Do you have at least a basic understanding of embeddings, similarity search, or how LLMs retrieve relevant information?";
    const VISIT: &str = "Are you willing to come for an in person interview ?";
    let form = include_str!("../../../fixtures/apply/jazzhr-yes-no-boxes.html");
    let (app, _employer, id) = posted(form).await?;
    let steps = app.start(&id).await?;
    assert_eq!(steps, ["chrome", "resume", "opening", "filling"]);
    let form = app.ended(&id).await?;
    let told = app.told_the_model(SKILL);
    let told = told.ok_or_else(|| format!("no model saw it: {:#}", form["runs"][0]))?;
    assert_eq!(told["options"], json!(["Yes", "No"]));
    assert_eq!(told["several"], Value::Null);
    let applicant = app.call("applicant.get", json!({})).await?;
    let asked = applicant["questions"].as_array().cloned();
    let asked = asked.unwrap_or_default();
    let skill = asked.iter().find(|one| one["label"] == SKILL);
    let skill = skill.ok_or("Casey never asked about embeddings")?;
    assert_eq!(skill["options"], json!(["Yes", "No"]));
    for question in &asked {
        let label = question["label"].as_str().unwrap_or_default();
        let answer = match label {
            SKILL => "No",
            _ if label.contains(" pay ") => "90000",
            _ => "30",
        };
        let input = json!({ "key": question["key"], "answer": answer });
        app.call("applicant.answer", input).await?;
    }

    app.start(&id).await?;
    let form = app.ended(&id).await?;
    let filled = form["answers"].as_array().cloned().unwrap_or_default();
    for (label, source, answer) in [(SKILL, "candidate", "No"), (VISIT, "rule", "Yes")] {
        let field = filled.iter().find(|one| one["label"] == label);
        let field = field.ok_or_else(|| format!("the record has no {label}"))?;
        let held = [&field["source"], &field["answer"], &field["state"]];
        assert_eq!(held, [source, answer, "filled"], "{:#}", form["runs"][0]);
    }
    app.closed().await
}

/// The question or the field whose label ends in `words`.
fn that_asks<'a>(all: &'a [Value], words: &str) -> Outcome<&'a Value> {
    let found = all.iter().find(|one| {
        let label = one["label"].as_str();
        label.is_some_and(|label| label.ends_with(words))
    });
    Ok(found.ok_or_else(|| format!("nothing asks {words}"))?)
}

/// Executive Aviation's form asks "PT" or "FT" with 2 boxes, and whether the candidate would pass a
/// background check. The search first takes all 8 job types, and then full-time jobs alone.
#[tokio::test]
async fn r11_5_a_kind_of_work_and_a_record_come_from_the_candidate_alone() -> Outcome {
    const HOURS: &str = "Are you looking for a part-time or full-time position?";
    const CHECK: &str = "would you pass this background check?";
    let form = include_str!("../../../fixtures/apply/jazzhr-box-sets.html");
    let (app, _employer, id) = posted(form).await?;
    app.start(&id).await?;
    app.ended(&id).await?;
    let applicant = app.call("applicant.get", json!({})).await?;
    let asked = applicant["questions"].as_array().cloned();
    let asked = asked.unwrap_or_default();
    for (words, options) in [(HOURS, ["PT", "FT"]), (CHECK, ["Yes", "No"])] {
        let question = that_asks(&asked, words)?;
        assert_eq!(question["options"], json!(options));
        let label = question["label"].as_str().unwrap_or_default();
        assert_eq!(app.told_the_model(label), None, "a model saw {label}");
    }
    app.call("prefs.save", json!({ "job_types": ["full_time"] }))
        .await?;
    for question in asked.iter().filter(|one| one["label"] != HOURS) {
        let answer = question["options"].as_array().and_then(|all| all.last());
        let answer = answer.cloned().unwrap_or(json!("30"));
        let input = json!({ "key": question["key"], "answer": answer });
        app.call("applicant.answer", input).await?;
    }

    app.start(&id).await?;
    let form = app.ended(&id).await?;
    let filled = form["answers"].as_array().cloned().unwrap_or_default();
    for (words, source, answer) in [(HOURS, "search", "FT"), (CHECK, "candidate", "No")] {
        let field = that_asks(&filled, words)?;
        let held = [&field["source"], &field["answer"], &field["state"]];
        assert_eq!(held, [source, answer, "filled"], "{:#}", form["runs"][0]);
    }
    app.closed().await
}

#[tokio::test]
async fn r12_26_a_form_names_the_referrer_only_once_they_allowed_it() -> Outcome {
    let form = include_str!("../../../fixtures/apply/jazzhr-box-sets.html");
    for (may_name, answer) in [(false, "No"), (true, "Mira K.")] {
        let (app, _employer, id) = posted(form).await?;
        let application = app.call("applications.get", json!({ "id": id })).await?;
        let mira = json!({ "name": "Mira K.", "contact": "", "may_name": may_name });
        let input = json!({ "id": application["card"]["job_id"], "referrer": mira });
        app.call("jobs.set_referrer", input).await?;
        app.call("prefs.save", json!({ "job_types": ["full_time"] }))
            .await?;
        app.applied(&id).await?;
        let applicant = app.call("applicant.get", json!({})).await?;
        for question in applicant["questions"].as_array().into_iter().flatten() {
            let label = question["label"].as_str().unwrap_or_default();
            assert!(!label.contains("referred"), "the app asks: {label}");
            let last = question["options"].as_array().and_then(|all| all.last());
            let last = last.cloned().unwrap_or(json!("30"));
            let input = json!({ "key": question["key"], "answer": last });
            app.call("applicant.answer", input).await?;
        }
        let form = app.applied(&id).await?;
        let answers = form["answers"].as_array().cloned().unwrap_or_default();
        let field = that_asks(&answers, "who referred you?")?;
        let held = [&field["source"], &field["answer"], &field["state"]];
        assert_eq!(held, ["referral", answer, "filled"], "{form:#}");
        app.ctx.browser.close().await;
        chrome_is_gone(app.folder.path()).await?;
    }
    Ok(())
}

/// Cassia's form asks for shifts with 3 boxes, and a nurse may take several. The list of citizenships
/// on the same form starts with "No answer".
#[tokio::test]
async fn r11_36_a_field_that_takes_several_options_gets_each_one_the_candidate_ticked() -> Outcome {
    const SHIFTS: &str = "What shifts are you applying for?";
    const STATUS: &str = "What's your citizenship / employment eligibility?";
    let form = include_str!("../../../fixtures/apply/jazzhr-several-options.html");
    let (app, _employer, id) = posted(form).await?;
    let form = answered_at_cassia(&app, &id).await?;
    let applicant = app.call("applicant.get", json!({})).await?;
    let asked = applicant["questions"].as_array().cloned();
    let asked = asked.unwrap_or_default();
    let shifts = that_asks(&asked, SHIFTS)?;
    assert_eq!(shifts["options"], json!(["Evenings", "Nights", "Days"]));
    assert_eq!(shifts["kind"], "choices");
    let status = that_asks(&asked, STATUS)?;
    let first = &status["options"][0];
    assert_eq!(first, "I am a U.S. Citizen/Permanent Resident");
    assert_eq!(status["kind"], "choice");

    let filled = form["answers"].as_array().cloned().unwrap_or_default();
    let shifts = that_asks(&filled, SHIFTS)?;
    let held = [&shifts["source"], &shifts["answer"], &shifts["state"]];
    let ticked = ["candidate", "Evenings, Days", "filled"];
    assert_eq!(held, ticked, "{:#}", form["runs"][0]);
    app.closed().await
}

/// Clarisights' form has 2 consent boxes next to each other, and only the first is required. It writes
/// "Required" for screen readers beside "First name", so the app once asked the candidate their name.
#[tokio::test]
async fn r11_44_2_consent_boxes_next_to_each_other_stay_2_questions() -> Outcome {
    let form = include_str!("../../../fixtures/apply/teamtailor-consent-boxes.html");
    let (app, _employer, id) = posted(form).await?;
    let asks = &app.applied(&id).await?["questions"][0];
    let offer = "May employers keep your details and contact you about their future jobs?";
    assert_eq!(asks["label"], offer);
    let no = json!({ "key": asks["key"], "answer": "No" });
    app.call("applicant.answer", no).await?;
    let form = app.ended(&id).await?;
    let answers = form["answers"].as_array().cloned().unwrap_or_default();
    let consents: Vec<_> = answers
        .iter()
        .filter(|one| {
            one["label"]
                .as_str()
                .is_some_and(|label| label.contains("Clarisights"))
        })
        .map(|one| (&one["required"], &one["answer"], &one["state"]))
        .collect();
    let agrees = (&json!(true), &json!("Yes"), &json!("filled"));
    let declines = (&json!(false), &json!("No"), &json!("filled"));
    assert_eq!(consents, [agrees, declines], "{form:#}");
    let asked = "Years of Experience; Which BI tools have you used hands-on to build reports or dashboards?; Why do you think this role is great for you ?";
    assert_eq!(form["runs"][0]["detail"], asked);
    app.closed().await
}

/// The date field on IPinfo's JazzHR form drops each letter that a person types.
#[tokio::test]
async fn r11_9_a_date_goes_in_the_way_jazzhr_writes_one() -> Outcome {
    let form = include_str!("../../../fixtures/apply/jazzhr-date-field.html");
    let (app, _employer, id) = posted(form).await?;
    let mut facts = facts();
    facts["notice"] = json!({ "type": "working", "days": 30 });
    app.call("applicant.save", facts).await?;
    let pay = json!({ "pay_floor": { "amount": 90_000, "currency": "USD" } });
    app.call("prefs.save", pay).await?;
    app.start(&id).await?;
    let form = app.ended(&id).await?;
    let filled = form["answers"].as_array().cloned().unwrap_or_default();
    let start = that_asks(&filled, "Earliest start date?")?;
    assert_eq!(start["state"], "filled", "{:#}", form["runs"][0]);
    let date = start["answer"].as_str().unwrap_or_default();
    assert!(
        date.chars().all(|c| c.is_ascii_digit() || c == '-'),
        "{date}"
    );
    app.closed().await
}

#[tokio::test]
async fn r11_32_a_form_that_refused_the_resume_is_never_sent() -> Outcome {
    let form = include_str!("../../../fixtures/apply/greenhouse-resume-refused.html");
    never_goes_out_without_its_resume(form).await
}

/// Qube Cinema's form hides its file input until a press on "Attach resume".
#[tokio::test]
async fn r11_32_a_resume_goes_in_behind_the_button_that_hides_its_field() -> Outcome {
    let form = include_str!("../../../fixtures/apply/jazzhr-attach-resume.html");
    let (app, _employer, id) = posted(form).await?;
    app.start(&id).await?;
    let form = app.ended(&id).await?;
    let answers = form["answers"].as_array().cloned().unwrap_or_default();
    let resume = answers.iter().find(|one| one["label"] == "Resume");
    let resume = resume.ok_or("the record has no resume")?;
    assert_eq!(resume["state"], "filled", "{:#}", form["runs"][0]);
    app.closed().await
}

#[tokio::test]
async fn r11_32_a_form_that_ignored_the_resume_is_never_sent() -> Outcome {
    let form = include_str!("../../../fixtures/apply/greenhouse-resume-ignored.html");
    never_goes_out_without_its_resume(form).await
}

/// Where Submit sends NICE's form.
const NICE_SENDS: &str = "/nice/jobs/5089523101";
/// What NICE's form holds, but for the notice period, which the page did not get.
const SAID_TO_NICE: [(&str, &str); 9] = [
    ("Country", "+91"),
    ("Current Employer Name", "Brightwater"),
    ("Current Location", "India"),
    ("Current Compensation", "INR 2,500,000"),
    ("Notice Period (days)", "0"),
    ("Expected Compensation", "INR 50 LPA"),
    ("Total relevant experience (in Months)", "96"),
    ("Do you hold any other offers?", "No"),
    (
        "Open to hybrid mode of work? (2 days office, 3 days WFH)",
        "Yes",
    ),
];
/// The form shows "No" in this menu.
const RELATIVES: &str = "Do you have any first degree/blood relatives working at NICE?";

const NICE: &str = include_str!("../../../fixtures/apply/greenhouse-zero-answer.html");

/// The app as it fills a recorded form once the candidate answered all that the form asks them: what `said`
/// has for a question, by its first words, or else its first option, or else `other`. The resume names no
/// home, so the candidate says where they live as the form shows it. The last answer starts the form.
async fn answering(
    form: &'static str,
    said: &[(&str, &str)],
    other: &str,
) -> Outcome<(App, FakeLlm, Value)> {
    answering_as(ready_to_leave(), form, said, other).await
}

fn ready_to_leave() -> Value {
    let mut own = facts();
    own["phone"] = json!("+91 9876543210");
    own["notice"] = json!({ "type": "working", "days": 30 });
    own
}

/// The same for a candidate with the facts `own`.
async fn answering_as(
    own: Value,
    form: &'static str,
    said: &[(&str, &str)],
    other: &str,
) -> Outcome<(App, FakeLlm, Value)> {
    let app = App::ready().await?;
    let (employer, id) = answered_on(&app, own, form, said, other).await?;
    Ok((app, employer, id))
}

/// The same on `app`, whose settings a test may have changed.
async fn answered_on(
    app: &App,
    own: Value,
    form: &'static str,
    said: &[(&str, &str)],
    other: &str,
) -> Outcome<(FakeLlm, Value)> {
    let resume = RESUME.replace(" | Pune, India", "");
    let resume = json!({ "markdown": resume, "source_format": "typed", "source_filename": null });
    app.call("resume.save", resume).await?;
    let (employer, id) = application_on(app, form, "").await?;
    app.call("applicant.save", own).await?;
    app.applied(&id).await?;
    app.candidate_says(said, other).await?;
    Ok((employer, id))
}

async fn at_nice(skill: &str, has_relatives: &str) -> Outcome<(App, FakeLlm, Value)> {
    let relatives = [(RELATIVES, has_relatives)];
    answering(NICE, &[&relatives[..], &SAID_TO_NICE].concat(), skill).await
}

/// Many times over, it leaves time to take the page while the app types it.
const TAKES_LONG_TO_TYPE: &str = "Kafka, ";

fn presses(employer: &FakeLlm) -> usize {
    asked_for(employer, NICE_SENDS)
}

#[tokio::test]
async fn r11_4_a_model_that_puts_dates_in_the_name_of_an_employer_is_asked_again() -> Outcome {
    let (app, _employer, id) = posted(NICE).await?;
    let named =
        |name: &str| streamed(&json!({ "answers": [{ "id": 1, "answer": name }] }).to_string());
    let (dated, bare) = (
        named("Brightwater (Mar 2021 - Present)"),
        named("Brightwater"),
    );
    app.llm.script(dated);
    app.llm.script(bare);
    app.start(&id).await?;
    app.ended(&id).await?;
    let asked = app.llm.requests();
    let [.., first, again] = &asked[..] else {
        return Err("the app asked the model once".into());
    };
    let says = |body: &[u8]| String::from_utf8_lossy(body).contains("has no dates");
    assert_eq!([says(&first.body), says(&again.body)], [false, true]);
    app.closed().await
}

#[tokio::test]
async fn r11_4_a_model_that_writes_the_candidates_own_phone_is_told_so_for_each_question() -> Outcome
{
    let form = include_str!("../../../fixtures/apply/forminator-yes-no-boxes.html");
    let (app, _employer, id) = posted(form).await?;
    let mut own = facts();
    own["notice"] = json!({ "type": "working", "days": 30 });
    app.call("applicant.save", own).await?;
    let takes_text = |one: &Value| one["options"].is_null();
    app.llm.otherwise(move |asked| {
        let asked = questions(asked).unwrap_or_default().into_iter();
        let texts = asked.filter(takes_text);
        let answers = texts.map(|one| json!({ "id": one["id"], "answer": "+91 98765 43210" }));
        streamed(&json!({ "answers": answers.collect::<Vec<_>>() }).to_string())
    });
    let asked = app.applied(&id).await?;
    let requests = app.llm.requests();
    let texts = requests.iter().find_map(questions).unwrap_or_default();
    let texts = texts.iter().filter(|one| takes_text(one));
    let phones = texts
        .clone()
        .filter(|one| is_phone_of_an_employer(&one["question"]));
    assert_eq!(phones.count(), 3);
    let refusals = requests.iter().map(|one| {
        let body = String::from_utf8_lossy(&one.body);
        body.matches("the candidate's own contact").count()
    });
    let refusals: Vec<_> = refusals.filter(|count| *count > 0).collect();
    assert_eq!(refusals, [texts.count()], "{:#}", asked["runs"][0]);
    let said = [("Employer #1 Phone Number", "+91 22 4000 1234")];
    app.candidate_says(&said, "12/10/2026").await?;
    let form = app.ended(&id).await?;
    let answers = form["answers"].as_array().into_iter().flatten();
    let phones = answers.filter(|one| is_phone_of_an_employer(&one["label"]));
    let phones: Vec<_> = phones.map(|one| one["answer"].clone()).collect();
    assert_eq!(phones, [said[0].1, "", ""], "{:#}", form["runs"][0]);
    app.closed().await
}

#[tokio::test]
async fn r11_4_the_second_address_on_a_form_does_not_get_the_candidates_street() -> Outcome {
    let form = include_str!("../../../fixtures/apply/jobvite-2-addresses.html");
    let (app, _employer, id) = posted(form).await?;
    let mut own = facts();
    own["street"] = json!("7 Palm Road");
    own["notice"] = json!({ "type": "working", "days": 30 });
    app.call("applicant.save", own).await?;
    app.applied(&id).await?;
    let said = [("State (", "Alabama"), ("Zip", "411001")];
    app.candidate_says(&said, "12/10/2026").await?;
    let form = app.ended(&id).await?;
    let answers = form["answers"].as_array().into_iter().flatten();
    let addresses = answers.filter(|one| one["label"] == "Address");
    let addresses: Vec<_> = addresses
        .map(|one| (&one["answer"], &one["source"]))
        .collect();
    let [street, applicant, blank, left] =
        ["7 Palm Road", "applicant", "", "left_empty"].map(|text| json!(text));
    let expected = [(&street, &applicant), (&blank, &left)];
    assert_eq!(addresses, expected, "{:#}", form["runs"][0]);
    app.closed().await
}

fn is_phone_of_an_employer(label: &Value) -> bool {
    let label = label.as_str().unwrap_or_default();
    label.starts_with("Employer #") && label.contains("Phone Number")
}

#[tokio::test]
async fn r11_9_an_answer_of_0_is_typed_before_the_app_presses_submit() -> Outcome {
    let (app, employer, id) = at_nice("Kafka", "No").await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(presses(&employer), 1, "the app pressed nothing: {run:#}");
    app.closed().await
}

#[tokio::test]
async fn r11_32_a_menu_that_shows_another_answer_than_the_plan_stops_the_press() -> Outcome {
    let (app, employer, id) = at_nice("Kafka", "Yes").await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(presses(&employer), 0, "the app pressed Submit: {run:#}");
    let ended = [&run["status"], &run["code"], &run["detail"]];
    assert_eq!(ended, ["waiting_for_user", "needs_answer", RELATIVES]);
    app.closed().await
}

#[tokio::test]
async fn r11_32_a_required_field_that_the_candidate_emptied_stops_the_press() -> Outcome {
    let (app, employer, id) = at_nice(&TAKES_LONG_TO_TYPE.repeat(30), "No").await?;
    let page = app.given_away(&id, |answers| answers["left"] == 1).await?;
    app.press_in_the_first_name(&page, "Backspace", 8).await?;
    app.call("browser.hand_back", json!({ "page": page }))
        .await?;

    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(presses(&employer), 0, "the app pressed Submit: {run:#}");
    let ended = [&run["status"], &run["code"], &run["detail"]];
    assert_eq!(ended, ["waiting_for_user", "needs_answer", "First Name"]);
    app.closed().await
}

const FORM: &str = include_str!("../../../fixtures/apply/greenhouse-resume-ignored.html");

#[tokio::test]
async fn r9_5_what_the_candidate_types_in_the_form_stays_after_the_hand_back() -> Outcome {
    let (app, _employer, id) = posted(FORM).await?;
    app.start(&id).await?;
    app.given_away(&id, Value::is_object).await?;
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
    let steps = app.call("apply.steps", json!({ "id": id })).await?;
    let fields = steps["steps"][1]["fields"].as_array().into_iter().flatten();
    let has_time = |label: &str| {
        let mut own = fields.clone().filter(|field| field["label"] == label);
        own.next().map(|field| field["filled_at"].is_i64())
    };
    assert_eq!(has_time("First Name"), Some(false), "nobody saw them type");
    assert_eq!(has_time("Last Name"), Some(true));
    app.closed().await
}

#[tokio::test]
async fn r9_5_a_form_may_be_out_from_the_first_press_of_the_candidate_on() -> Outcome {
    let (app, _employer, id) = posted(FORM).await?;
    app.start(&id).await?;
    let page = app.given_away(&id, Value::is_object).await?;
    let steps = app.presses_once(&page, &id).await?;
    assert_eq!(said_of(&steps).last(), Some(&("taken", "waiting")));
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
    app.closed().await
}

/// The field that takes `TAKES_LONG_TO_TYPE`.
const TYPED_LAST: &str = "Relevant Skill related to the Job?";

/// The kind and the state of each step of a run.
fn said_of(steps: &Value) -> Vec<(&str, &str)> {
    let steps = steps["steps"].as_array().into_iter().flatten();
    let words = steps.map(|step| (step["kind"].as_str(), step["state"].as_str()));
    words
        .map(|(kind, state)| (kind.unwrap_or_default(), state.unwrap_or_default()))
        .collect()
}

/// The label and the state of each field on the last page of a run.
fn fields_of(steps: &Value) -> Vec<(String, String)> {
    last_page(steps)
        .map(|field| (said(field, "label"), said(field, "state")))
        .collect()
}

fn last_page(steps: &Value) -> impl Iterator<Item = &Value> {
    let steps = steps["steps"].as_array().into_iter().flatten();
    let mut pages = steps.filter(|step| step["kind"] == "page");
    let fields = pages.next_back().and_then(|page| page["fields"].as_array());
    fields.into_iter().flatten()
}

fn said(field: &Value, name: &str) -> String {
    field[name].as_str().unwrap_or_default().to_owned()
}

#[tokio::test]
async fn r11_25_the_steps_of_a_run_grow_in_place_up_to_the_press_on_submit() -> Outcome {
    let (app, employer, id) = at_nice(&TAKES_LONG_TO_TYPE.repeat(30), "No").await?;
    let (mut labels, mut typed) = (Vec::<String>::new(), Vec::new());
    let is_over = async {
        loop {
            let mut events = app.ctx.events.subscribe();
            let steps = app.call("apply.steps", json!({ "id": id })).await?;
            let fields = fields_of(&steps);
            let now: Vec<_> = fields.iter().map(|(label, _)| label.clone()).collect();
            assert!(now.starts_with(&labels), "{labels:?} became {now:?}");
            labels = now;
            let typing = fields.iter().filter(|(_, state)| state == "typing");
            let typing: Vec<_> = typing.map(|(label, _)| label.clone()).collect();
            assert!(typing.len() < 2, "the app types 1 answer at a time");
            if !typing.is_empty() {
                let wanted = [("opened", "done"), ("page", "now"), ("submit", "planned")];
                assert_eq!(said_of(&steps), wanted);
            }
            typed.extend(typing);
            if !steps["ended_at"].is_null() {
                return Ok(steps);
            }
            while !matches!(
                events.recv().await?,
                Event::PagesChanged | Event::OperationChanged { .. }
            ) {}
        }
    };
    let steps = app.soon(true, is_over).await?;

    assert_eq!(presses(&employer), 1);
    let ended = [("opened", "done"), ("page", "done"), ("pressed", "waiting")];
    assert_eq!(said_of(&steps), ended, "the page said nothing of the form");
    typed.dedup();
    let in_order: Vec<_> = labels
        .iter()
        .filter(|label| typed.contains(label))
        .collect();
    assert_eq!(
        typed.iter().collect::<Vec<_>>(),
        in_order,
        "it types from the top down"
    );
    assert!(typed.contains(&TYPED_LAST.to_owned()), "{typed:?}");
    let form = app.call("apply.get", json!({ "id": id })).await?;
    let kept = form["answers"].as_array().into_iter().flatten();
    let kept: Vec<_> = kept
        .map(|one| one["label"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(kept, labels, "the record has the same order");
    app.closed().await
}

#[tokio::test]
async fn r11_25_a_stop_in_the_middle_keeps_a_mark_on_what_the_page_held() -> Outcome {
    let (app, employer, id) = at_nice(&TAKES_LONG_TO_TYPE.repeat(30), "No").await?;
    app.page_with(|answers| answers["left"] == 1).await?;
    let before = app.call("apply.steps", json!({ "id": id })).await?;
    let form = app.call("apply.get", json!({ "id": id })).await?;
    let run = json!({ "id": form["going"]["operation_id"] });
    app.call("operations.cancel", run).await?;
    app.ended(&id).await?;

    let after = app.call("apply.steps", json!({ "id": id })).await?;
    assert!(!after["ended_at"].is_null());
    assert_eq!(said_of(&after), [("opened", "done"), ("page", "stopped")]);
    let held = |steps: &Value| {
        let fields = fields_of(steps).into_iter();
        let held = fields.filter(|(_, state)| state == "filled");
        held.map(|(label, _)| label).collect::<Vec<_>>()
    };
    assert!(held(&before).len() > 3);
    assert_eq!(held(&after), held(&before));
    let stopped_at = (TYPED_LAST.to_owned(), "planned".to_owned());
    assert!(fields_of(&after).contains(&stopped_at));
    assert_eq!(presses(&employer), 0);
    app.closed().await
}

#[tokio::test]
async fn r9_17_a_pause_before_submit_gives_the_full_form_to_the_candidate_once() -> Outcome {
    let (app, employer, id) = at_nice(&TAKES_LONG_TO_TYPE.repeat(30), "No").await?;
    let page = app.page_with(|answers| answers["left"] == 1).await?;
    let asked = |is_on: bool| json!({ "id": id, "is_on": is_on });
    for (is_on, said) in [(true, "asked"), (false, "no"), (true, "asked")] {
        app.call("apply.pause", asked(is_on)).await?;
        assert_eq!(app.pause_of(&page).await?, said);
    }
    app.reaches_the_pause(&page).await?;
    let live = app.call("browser.pages", json!({})).await?;
    let now = &live["pages"][0];
    assert_eq!(
        [&now["is_taken"], &now["answers"]["left"]],
        [&json!(true), &json!(0)]
    );
    assert_eq!(presses(&employer), 0);

    app.call("apply.pause", asked(false)).await?;
    assert_eq!(
        app.pause_of(&page).await?,
        "reached",
        "the candidate still has the page"
    );
    wants(&app, &id, json!("look")).await?;
    app.call("browser.hand_back", json!({ "page": page }))
        .await?;
    app.ended(&id).await?;
    let sent = app.call("applications.get", json!({ "id": id })).await?;
    assert_eq!(sent["card"]["run_wants"], Value::Null);
    assert_eq!(presses(&employer), 1);
    app.closed().await
}

#[tokio::test]
async fn r9_17_a_quit_at_the_pause_leaves_a_form_that_the_candidate_may_have_sent() -> Outcome {
    let (app, _employer, id) = at_nice(&TAKES_LONG_TO_TYPE.repeat(30), "No").await?;
    let page = app.page_with(|answers| answers["left"] == 1).await?;
    app.pauses(&id).await?;
    app.reaches_the_pause(&page).await?;
    app.presses_once(&page, &id).await?;
    apply::recover(&app.ctx).await?;
    let form = app.call("apply.get", json!({ "id": id })).await?;
    let run = &form["runs"][0];
    assert_eq!(
        [&run["status"], &run["code"]],
        ["unconfirmed", "submit_unconfirmed"],
        "the candidate pressed something in the page, and Submit is on it"
    );
    app.closed().await
}

/// The form asks the candidate first, so the run that the pause was asked in ends before it comes to Submit.
#[tokio::test]
async fn r9_17_a_pause_outlasts_the_run_that_ends_to_ask_the_candidate() -> Outcome {
    let (app, employer, id) = posted(NICE).await?;
    app.call("applicant.save", ready_to_leave()).await?;
    app.start(&id).await?;
    app.pauses(&id).await?;
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "waiting_for_user", "{form:#}");
    let pause = async || -> Outcome<Value> {
        let steps = app.call("apply.steps", json!({ "id": id })).await?;
        Ok(steps["pause"].clone())
    };
    assert_eq!(pause().await?, "asked");

    let said = [&[(RELATIVES, "No")][..], &SAID_TO_NICE].concat();
    app.candidate_says(&said, "Kafka").await?;
    let page = app.page_with(Value::is_object).await?;
    app.reaches_the_pause(&page).await?;
    assert_eq!(presses(&employer), 0);

    app.call("browser.hand_back", json!({ "page": page }))
        .await?;
    app.ended(&id).await?;
    assert_eq!((presses(&employer), pause().await?), (1, Value::Null));
    app.closed().await
}

/// They ask on the first page, and the second one has Submit.
#[tokio::test]
async fn r9_17_a_pause_outlasts_a_new_page_of_the_form() -> Outcome {
    let said = [&[(RELATIVES, "No")][..], &SAID_TO_NICE].concat();
    let (app, employer, id) = answering(NICE_IN_2_PAGES, &said, "Kafka").await?;
    app.pauses(&id).await?;
    app.ended(&id).await?;
    app.candidate_says(&said, "Kafka").await?;
    let page = app.page_with(Value::is_object).await?;
    app.reaches_the_pause(&page).await?;
    let steps = app.call("apply.steps", json!({ "id": id })).await?;
    assert_eq!((pages_of(&steps).len(), presses(&employer)), (2, 0));
    app.call("browser.hand_back", json!({ "page": page }))
        .await?;
    app.ended(&id).await?;
    assert_eq!(presses(&employer), 1);
    app.closed().await
}

/// Nobody pressed anything at the pause. Each end of the run there leaves the pause to the next run, which fills the
/// form again and waits. Only the candidate's own stop ends it.
#[tokio::test]
async fn r9_17_a_pause_outlasts_a_quit_a_dead_page_and_a_second_run_and_no_form_goes_out() -> Outcome
{
    let (mut app, employer, id) = at_nice("Kafka", "No").await?;
    app.pauses(&id).await?;
    for ends in ["interrupted", "failed", "cancelled"] {
        let page = app.page_with(Value::is_object).await?;
        app.reaches_the_pause(&page).await?;
        wants(&app, &id, json!("look")).await?;
        let form = match ends {
            "interrupted" => {
                app = app.restarted().await?;
                app.page_with(Value::is_object).await?;
                app.call("apply.get", json!({ "id": id })).await?
            }
            "failed" => {
                kill(app.folder.path(), Breaks::Page)?;
                app.ended(&id).await?
            }
            _ => app.stopped(&id).await?,
        };
        let run = match ends {
            "interrupted" => &form["runs"][1],
            _ => &form["runs"][0],
        };
        let ended = [&run["status"], &run["submitted_at"]];
        assert_eq!(ended, [&json!(ends), &Value::Null], "{run:#}");
        let steps = app.call("apply.steps", json!({ "id": id })).await?;
        let pause = (ends != "cancelled").then_some("asked");
        assert_eq!(steps["pause"], json!(pause), "{ends}");
        if ends == "failed" {
            app.start(&id).await?;
        }
    }
    let mut stops = app
        .call(
            "operations.list",
            json!({ "kind": "apply", "states": ["cancelled"] }),
        )
        .await?;
    let stop = stops["operations"][0].take();
    assert_eq!(
        stop["error_code"],
        Value::Null,
        "the runner had to cut it off"
    );
    assert_eq!(presses(&employer), 0);
    app.applied(&id).await?;
    assert_eq!(presses(&employer), 1);
    app.closed().await
}

/// They took the page while the app typed. Then they quit, or the page broke off, before they gave it back.
#[tokio::test]
async fn r9_17_a_form_that_the_candidate_had_at_its_end_waits_for_their_word() -> Outcome {
    for quits in [true, false] {
        let (mut app, employer, id) = at_nice(&TAKES_LONG_TO_TYPE.repeat(30), "No").await?;
        app.given_away(&id, |answers| answers["left"] == 1).await?;
        if quits {
            app = app.restarted().await?;
        } else {
            kill(app.folder.path(), Breaks::Page)?;
            app.ended(&id).await?;
            app.start(&id).await?;
        }
        let page = app.page_with(Value::is_object).await?;
        app.reaches_the_pause(&page).await?;
        let steps = app.call("apply.steps", json!({ "id": id })).await?;
        assert_eq!(steps["pause"], "had_page", "{quits}");
        assert_eq!(presses(&employer), 0, "{quits}");
        app.call("browser.hand_back", json!({ "page": page }))
            .await?;
        app.ended(&id).await?;
        assert_eq!(presses(&employer), 1, "{quits}");
        app.closed().await?;
    }
    Ok(())
}

/// The candidate sends the form in the page at the pause, and the page thanks them.
#[tokio::test]
async fn r9_17_a_form_that_the_candidate_sent_at_the_pause_ends_its_run_by_itself() -> Outcome {
    let app = App::ready().await?;
    let form = rillet_by_hand(NAME, &format!("{BY_FETCH} {THANKS}"), ON_RETURN);
    let (employer, id) = application_on(&app, form, "").await?;
    app.start(&id).await?;
    app.pauses(&id).await?;
    let page = app.page_with(Value::is_object).await?;
    app.reaches_the_pause(&page).await?;
    app.types_beside(&page, ENTER).await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    let ended = (&run["status"], asked_for(&employer, "/application"));
    assert_eq!(ended, (&json!("submitted"), 1), "{run:#}");
    app.closed().await
}

#[tokio::test]
async fn r9_17_a_pause_that_was_taken_back_stops_nothing() -> Outcome {
    let (app, employer, id) = at_nice(&TAKES_LONG_TO_TYPE.repeat(30), "No").await?;
    app.page_with(|answers| answers["left"] == 1).await?;
    for is_on in [true, false] {
        let asked = json!({ "id": id, "is_on": is_on });
        app.call("apply.pause", asked).await?;
    }
    app.ended(&id).await?;
    assert_eq!(presses(&employer), 1);
    app.closed().await
}

#[tokio::test]
async fn r9_5_the_steps_wait_while_the_candidate_has_the_page() -> Outcome {
    let (app, _employer, id) = at_nice(&TAKES_LONG_TO_TYPE.repeat(30), "No").await?;
    listed(&app, &id, |steps| {
        let mut fields = last_page(steps);
        fields.any(|field| {
            field["state"] == "typing" && said(field, "answer").starts_with(TAKES_LONG_TO_TYPE)
        })
    })
    .await?;
    let page = app.given_away(&id, Value::is_object).await?;
    let steps = listed(&app, &id, is_taken).await?;
    let waits = [
        ("opened", "done"),
        ("page", "waiting"),
        ("taken", "waiting"),
        ("submit", "planned"),
    ];
    assert_eq!(said_of(&steps), waits);
    assert!(!is_busy(&steps), "{steps:#}");
    app.press_in_the_first_name(&page, "k", 75).await?;
    app.call("browser.hand_back", json!({ "page": page }))
        .await?;
    app.ended(&id).await?;
    let steps = app.call("apply.steps", json!({ "id": id })).await?;
    let over = ["opened", "page", "taken", "handed_back"].map(|kind| (kind, "done"));
    let ended = [&over[..], &[("pressed", "waiting")]].concat();
    assert_eq!(said_of(&steps), ended);
    let by_the_app = |label: &str| {
        let mut own = last_page(&steps).filter(|field| field["label"] == label);
        own.next().map(|field| field["filled_at"].is_i64())
    };
    assert_eq!(by_the_app("First Name"), Some(false), "{steps:#}");
    assert_eq!(by_the_app("Last Name"), Some(true));
    app.closed().await
}

#[tokio::test]
async fn r9_5_no_answer_is_being_written_while_the_candidate_has_the_page() -> Outcome {
    let (app, _employer, id) = posted(NICE).await?;
    let (never, asked, _open) = Reply::nothing().hold();
    app.llm.script(never);
    app.start(&id).await?;
    app.soon(true, async { Ok(asked.await?) }).await?;
    listed(&app, &id, is_busy).await?;
    app.given_away(&id, Value::is_object).await?;
    let steps = listed(&app, &id, is_taken).await?;
    assert!(!is_busy(&steps), "{steps:#}");
    app.closed().await
}

#[tokio::test]
async fn r11_25_the_record_holds_what_the_app_decided_before_a_model_answers() -> Outcome {
    let (app, _employer, id) = posted(NICE).await?;
    let (never, asked, _open) = Reply::nothing().hold();
    app.llm.script(never);
    app.start(&id).await?;
    app.soon(true, async { Ok(asked.await?) }).await?;
    let form = app.call("apply.get", json!({ "id": id })).await?;
    let mut kept = form["answers"].as_array().into_iter().flatten();
    let email = kept.find(|one| one["label"] == "Email");
    let email = email.map(|one| [&one["source"], &one["answer"], &one["state"]]);
    let decided = ["applicant", "asha@example.com", "planned"].map(Value::from);
    assert_eq!(email, Some(decided.each_ref()), "{form:#}");
    app.closed().await
}

fn is_taken(steps: &Value) -> bool {
    said_of(steps).iter().any(|(kind, _)| *kind == "taken")
}

fn is_busy(steps: &Value) -> bool {
    let fields = fields_of(steps).into_iter();
    fields
        .map(|(_, state)| state)
        .any(|state| state == "typing" || state == "writing")
}

/// The steps of a run, once the list is as `is_it` says.
async fn listed(app: &App, id: &Value, is_it: impl Fn(&Value) -> bool) -> Outcome<Value> {
    let is_there = async {
        loop {
            let mut events = app.ctx.events.subscribe();
            let steps = app.call("apply.steps", json!({ "id": id })).await?;
            if is_it(&steps) {
                return Ok(steps);
            }
            while !matches!(
                events.recv().await?,
                Event::PagesChanged | Event::OperationChanged { .. }
            ) {}
        }
    };
    app.soon(true, is_there).await
}

/// Waits until the app tells the window that the run of `id` wants `wants` from the candidate. Its row needs
/// them for that long and no longer.
async fn wants(app: &App, id: &Value, wants: Value) -> Outcome {
    let is_there = async {
        loop {
            let mut events = app.ctx.events.subscribe();
            let application = app.call("applications.get", json!({ "id": id })).await?;
            let card = &application["card"];
            if card["run_wants"] == wants {
                let stands = [&card["form"], &card["needs_user"], &card["is_settled"]];
                assert_eq!(
                    stands,
                    [&json!("filling"), &json!(!wants.is_null()), &json!(false)]
                );
                return Ok(());
            }
            while !matches!(events.recv().await?, Event::ApplicationsChanged) {}
        }
    };
    app.soon(true, is_there).await
}

/// The number of each page of a run and the labels of its fields.
fn pages_of(steps: &Value) -> Vec<(u64, Vec<String>)> {
    let steps = steps["steps"].as_array().into_iter().flatten();
    let pages = steps.filter(|step| step["kind"] == "page");
    let pages = pages.map(|page| {
        let fields = page["fields"].as_array().into_iter().flatten();
        let labels = fields.map(|field| field["label"].as_str().unwrap_or_default().to_owned());
        (page["page"].as_u64().unwrap_or_default(), labels.collect())
    });
    pages.collect()
}

/// A click of the candidate at `x` and `y`, each a part of the page's width and height.
async fn clicks(app: &App, page: &Value, x: f64, y: f64) -> Outcome {
    let at = |action: &str, held: bool| json!({ "type": "mouse", "action": action, "x": x, "y": y, "held": held, "wheel": 0.0 });
    let events = [at("mousePressed", true), at("mouseReleased", false)];
    app.call("browser.input", json!({ "page": page, "events": events }))
        .await?;
    Ok(())
}

/// NICE's form, and a script of ours in the place of its server. The first press gets an error on the phone,
/// the second the code step that `code-step.json` recorded, the third a frame in the place of a CAPTCHA, and
/// a click of the candidate on that frame sends the form.
const NICE_WANTS_MORE: &str = concat!(
    include_str!("../../../fixtures/apply/greenhouse-zero-answer.html"),
    r##"<script>
const form = document.getElementById("application-form");
const send = form.querySelector("[type=submit]");
const phone = document.getElementById("phone");
const refuse = () => {
  const error = Object.assign(document.createElement("p"), { id: "phone-error", className: "helper-text--error", textContent: "Enter a valid phone number" });
  phone.after(error);
  phone.setAttribute("aria-invalid", "true");
  phone.addEventListener("input", () => { error.remove(); phone.setAttribute("aria-invalid", "false"); }, { once: true });
};
const askTheCode = async () => {
  await fetch("/refused", { method: "POST", body: "the form" });
  const boxes = document.createElement("fieldset");
  boxes.innerHTML = "<legend>A verification code was sent to asha@example.com.</legend>" + "<input maxlength='1' aria-label='Security code' aria-required='true'>".repeat(8);
  send.before(boxes);
  const isOff = () => { send.disabled = [...boxes.querySelectorAll("input")].some((one) => !one.value); };
  boxes.addEventListener("input", isOff);
  isOff();
};
const showAPuzzle = () => {
  const frame = Object.assign(document.createElement("iframe"), { title: "recaptcha", srcdoc: "<html onclick='parent.thanks()'>A puzzle" });
  frame.style.cssText = "position: fixed; inset: 0; width: 100%; height: 100%; background: white";
  document.body.append(frame);
};
window.thanks = () => { document.body.innerHTML = "<h1>Thank you for applying.</h1>"; };
const answers = [refuse, askTheCode, showAPuzzle];
form.addEventListener("submit", (event) => { event.preventDefault(); answers.shift()(); });
</script>"##
);

/// NICE's form, and a script of ours that asks for the code once the candidate typed a "k" in First Name, as the
/// site does after they pressed Submit by hand.
const NICE_ASKS_THE_CODE_OF_A_HAND: &str = concat!(
    include_str!("../../../fixtures/apply/greenhouse-zero-answer.html"),
    r##"<script>
const form = document.getElementById("application-form");
const askTheCode = (event) => {
  if (!event.target.value.endsWith("k")) return;
  event.target.removeEventListener("input", askTheCode);
  const boxes = document.createElement("fieldset");
  boxes.innerHTML = "<legend>A verification code was sent to asha@example.com.</legend>" + "<input maxlength='1' aria-label='Security code' aria-required='true'>".repeat(8);
  form.querySelector("[type=submit]").before(boxes);
};
document.getElementById("first_name").addEventListener("input", askTheCode);
</script>"##
);

#[tokio::test]
async fn r11_25_what_the_candidate_typed_shows_while_the_form_waits_for_a_code() -> Outcome {
    let said = [&[(RELATIVES, "No")][..], &SAID_TO_NICE].concat();
    let long = TAKES_LONG_TO_TYPE.repeat(30);
    let (app, _employer, id) = answering(NICE_ASKS_THE_CODE_OF_A_HAND, &said, &long).await?;
    let page = app.given_away(&id, |answers| answers["left"] == 1).await?;
    app.press_in_the_first_name(&page, "k", 75).await?;
    app.call("browser.hand_back", json!({ "page": page }))
        .await?;
    let waits = |form: &Value| !form["code"].is_null() || form["going"].is_null();
    let form = app.recorded(&id, waits).await?;
    assert!(!form["code"].is_null(), "{}", form["runs"][0]);
    let steps = app.call("apply.steps", json!({ "id": id })).await?;
    let first_name = last_page(&steps).find(|field| field["label"] == "First Name");
    let first_name = first_name.map(|one| [&one["source"], &one["answer"], &one["state"]]);
    let typed = ["candidate", "k", "filled"].map(Value::from);
    assert_eq!(first_name, Some(typed.each_ref()), "{steps:#}");
    app.closed().await
}

#[tokio::test]
async fn r11_25_the_list_has_each_thing_that_a_form_wants_after_the_press() -> Outcome {
    let said = [&[(RELATIVES, "No")][..], &SAID_TO_NICE].concat();
    let (app, _employer, id) = answering(NICE_WANTS_MORE, &said, "Kafka").await?;
    let form = app
        .recorded(&id, |form| {
            !form["code"].is_null() || form["going"].is_null()
        })
        .await?;
    assert!(!form["code"].is_null(), "{}", form["runs"][0]);
    let steps = app.call("apply.steps", json!({ "id": id })).await?;
    let mut wanted = vec![
        ("opened", "done"),
        ("page", "done"),
        ("pressed", "done"),
        ("refused", "done"),
        ("pressed", "done"),
    ];
    let waits = [("code_asked", "waiting"), ("submit", "planned")];
    assert_eq!(said_of(&steps), [&wanted[..], &waits].concat());
    wants(&app, &id, json!("email_code")).await?;

    let code = json!({ "id": id, "code": "hQ7rTz42" });
    app.call("apply.code", code).await?;
    let puzzle = ("puzzle", "waiting");
    let is_shown =
        |steps: &Value| said_of(steps).last() == Some(&puzzle) || steps["ended_at"].is_i64();
    let steps = listed(&app, &id, is_shown).await?;
    wanted.extend(["code_asked", "code_typed", "pressed"].map(|kind| (kind, "done")));
    assert_eq!(said_of(&steps), [&wanted[..], &[puzzle]].concat());
    wants(&app, &id, json!("captcha")).await?;

    let live = app.call("browser.pages", json!({})).await?;
    let page = live["pages"][0]["id"].clone();
    let drive = json!({ "page": page });
    app.call("browser.take_control", drive.clone()).await?;
    wants(&app, &id, Value::Null).await?;
    clicks(&app, &page, 0.5, 0.5).await?;
    app.call("browser.hand_back", drive).await?;
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted");
    let steps = app.call("apply.steps", json!({ "id": id })).await?;
    wanted.extend(["puzzle", "taken", "handed_back"].map(|kind| (kind, "done")));
    assert_eq!(said_of(&steps), wanted);
    app.closed().await
}

/// The press of the candidate sent the form, and the page marks the phone. So the next press is theirs too.
#[tokio::test]
async fn r8_23_a_press_that_is_the_candidates_needs_them_until_they_take_the_page() -> Outcome {
    let app = App::ready().await?;
    let sends = format!("{BY_FETCH} {MARKS_THE_PHONE}");
    let form = rillet_by_hand(NAME, &sends, ON_RETURN);
    let (_employer, id) = application_on(&app, form, "").await?;
    app.start(&id).await?;
    let page = app.given_away(&id, Value::is_object).await?;
    app.types_beside(&page, ENTER).await?;
    let drive = json!({ "page": page });
    app.call("browser.hand_back", drive.clone()).await?;
    wants(&app, &id, json!("submit")).await?;
    app.call("browser.take_control", drive).await?;
    wants(&app, &id, Value::Null).await?;
    app.stopped(&id).await?;
    app.closed().await
}

/// NICE's form, a frame of ours in the place of a CAPTCHA from the first answer on, which goes at a click of the
/// candidate, and a script of ours in the place of its server.
const NICE_SHOWS_A_PUZZLE: &str = concat!(
    include_str!("../../../fixtures/apply/greenhouse-zero-answer.html"),
    r##"<script>
const form = document.getElementById("application-form");
form.addEventListener("input", () => {
  const frame = Object.assign(document.createElement("iframe"), { title: "recaptcha", srcdoc: "<html onclick='parent.solved()'>A puzzle" });
  frame.style.cssText = "position: fixed; right: 0; bottom: 0; width: 300px; height: 150px; background: white";
  document.body.append(frame);
  window.solved = () => frame.remove();
}, { once: true });
form.addEventListener("submit", (event) => { event.preventDefault(); document.body.innerHTML = "<h1>Thank you for applying.</h1>"; });
</script>"##
);

#[tokio::test]
async fn r8_23_a_captcha_before_the_press_needs_the_candidate_until_they_take_the_page() -> Outcome
{
    let said = [&[(RELATIVES, "No")][..], &SAID_TO_NICE].concat();
    let (app, _employer, id) = answering(NICE_SHOWS_A_PUZZLE, &said, "Kafka").await?;
    wants(&app, &id, json!("captcha")).await?;
    let live = app.call("browser.pages", json!({})).await?;
    let drive = json!({ "page": live["pages"][0]["id"] });
    let mark = json!({ "id": id, "is_settled": true });
    let marked = app.call("applications.set_settled", mark).await?;
    assert_eq!(marked["card"]["is_settled"], true);
    app.seam.move_wall(1);
    app.call("browser.take_control", drive.clone()).await?;
    wants(&app, &id, Value::Null).await?;
    clicks(&app, &drive["page"], 0.95, 0.95).await?;
    app.call("browser.hand_back", drive).await?;
    let form = app.ended(&id).await?;
    assert_eq!(
        form["runs"][0]["status"], "submitted",
        "{:#}",
        form["runs"][0]
    );
    app.closed().await
}

/// NICE's form, and a cover of ours over its submit, as a banner that the app can't close.
const NICE_COVERED: &str = concat!(
    include_str!("../../../fixtures/apply/greenhouse-zero-answer.html"),
    r#"<script>
const place = document.querySelector(".application--submit");
const cover = document.createElement("div");
place.style.position = "relative";
cover.style.cssText = "position: absolute; inset: 0; background: white";
place.append(cover);
</script>"#
);

#[tokio::test]
async fn r11_25_a_submit_that_nobody_could_press_is_no_step() -> Outcome {
    let said = [&[(RELATIVES, "No")][..], &SAID_TO_NICE].concat();
    let (app, employer, id) = answering(NICE_COVERED, &said, "Kafka").await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(
        (&run["status"], &run["code"]),
        (&json!("failed"), &json!("form_stuck"))
    );
    let steps = app.call("apply.steps", json!({ "id": id })).await?;
    assert_eq!(said_of(&steps), [("opened", "done"), ("page", "failed")]);
    assert_eq!(presses(&employer), 0);
    app.closed().await
}

/// NICE's form in 2 pages. A script of ours hides its questions behind a "Next", because no recording in the
/// repo has a second page.
const NICE_IN_2_PAGES: &str = concat!(
    include_str!("../../../fixtures/apply/greenhouse-zero-answer.html"),
    r#"<script>
const [about, more] = document.querySelectorAll(".application--questions");
const last = document.querySelector(".application--submit");
const next = Object.assign(document.createElement("button"), { type: "button", textContent: "Next" });
next.style.cssText = "position: fixed; right: 0; bottom: 0; width: 8%; height: 8%";
more.style.display = last.style.display = "none";
next.addEventListener("click", () => {
  about.remove();
  more.style.display = last.style.display = "";
  next.remove();
});
document.body.append(next);
[...document.querySelectorAll("button")].find((button) => button.textContent === "Apply").remove();
</script>"#
);

#[tokio::test]
async fn r11_25_each_page_of_a_form_is_a_step_with_its_own_fields() -> Outcome {
    let said = [&[(RELATIVES, "No")][..], &SAID_TO_NICE].concat();
    let (app, employer, id) = answering(NICE_IN_2_PAGES, &said, "Kafka").await?;
    app.ended(&id).await?;
    app.candidate_says(&said, "Kafka").await?;
    app.ended(&id).await?;
    let steps = app.call("apply.steps", json!({ "id": id })).await?;
    let kinds: Vec<_> = said_of(&steps).into_iter().map(|(kind, _)| kind).collect();
    assert_eq!(kinds, ["opened", "page", "page", "pressed"], "{steps}");
    let pages = pages_of(&steps);
    assert_eq!((pages[0].0, pages[1].0), (1, 2));
    let has = |at: usize, label: &str| pages[at].1.iter().any(|one| one == label);
    assert!(has(0, "First Name") && !has(1, "First Name"));
    assert!(has(1, TYPED_LAST) && !has(0, TYPED_LAST));
    assert_eq!(presses(&employer), 1);
    app.closed().await
}

#[tokio::test]
async fn r9_5_a_page_that_the_candidate_turns_keeps_its_number_and_its_fields() -> Outcome {
    let said = [&[(RELATIVES, "No")][..], &SAID_TO_NICE].concat();
    let (app, _employer, id) = answering(NICE_IN_2_PAGES, &said, "Kafka").await?;
    let page = app.given_away(&id, Value::is_object).await?;
    let before = pages_of(&listed(&app, &id, is_taken).await?);
    assert_eq!(before.len(), 1);
    assert!(before[0].1.len() > 3, "{before:?}");
    clicks(&app, &page, 0.97, 0.97).await?;
    app.call("browser.hand_back", json!({ "page": page }))
        .await?;
    app.ended(&id).await?;
    let after = pages_of(&app.call("apply.steps", json!({ "id": id })).await?);
    let numbers: Vec<_> = after.iter().map(|(number, _)| *number).collect();
    assert_eq!(numbers, [1, 2], "{after:?}");
    assert_eq!(after[0], before[0]);
    app.closed().await
}

#[tokio::test]
async fn r9_5_a_form_that_the_candidate_takes_before_the_app_read_it_begins_at_page_1() -> Outcome {
    let (app, _employer, id) = posted(NICE).await?;
    app.call("apply.start", json!({ "id": id })).await?;
    let is_open = async {
        loop {
            let mut events = app.ctx.events.subscribe();
            let live = app.call("browser.pages", json!({})).await?;
            if !live["pages"][0]["id"].is_null() {
                return Ok(live["pages"][0]["id"].clone());
            }
            events.recv().await?;
        }
    };
    let drive = json!({ "page": app.soon(true, is_open).await? });
    app.call("browser.take_control", drive.clone()).await?;
    let is_taken = |steps: &Value| {
        said_of(steps)
            .last()
            .is_some_and(|last| last.1 == "planned")
            && said_of(steps).contains(&("taken", "waiting"))
    };
    let steps = listed(&app, &id, is_taken).await?;
    assert_eq!(pages_of(&steps), [], "the app has not read it");
    app.call("browser.hand_back", drive).await?;
    app.ended(&id).await?;
    let pages = pages_of(&app.call("apply.steps", json!({ "id": id })).await?);
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].0, 1);
    app.closed().await
}

#[tokio::test]
async fn r11_25_a_run_that_stops_to_ask_keeps_what_it_decided_and_what_it_asks() -> Outcome {
    let (app, employer, id) = posted(NICE).await?;
    let one = json!({ "answers": [{ "id": 1, "answer": "Brightwater" }] });
    app.llm.script(streamed(&one.to_string()));
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "waiting_for_user");
    let steps = app.call("apply.steps", json!({ "id": id })).await?;
    assert_eq!(said_of(&steps), [("opened", "done"), ("page", "waiting")]);
    let fields = steps["steps"][1]["fields"].as_array();
    let fields = fields.cloned().unwrap_or_default();
    let of = |label: &str| {
        let mut own = fields.iter().filter(|field| field["label"] == label);
        own.next()
            .map(|field| [&field["answer"], &field["source"], &field["state"]])
    };
    let decided = [
        &json!("asha@example.com"),
        &json!("applicant"),
        &json!("planned"),
    ];
    assert_eq!(of("Email"), Some(decided));
    let left_empty = [&json!(""), &json!("left_empty"), &json!("empty")];
    assert_eq!(of("LinkedIn Profile"), Some(left_empty));
    let by_the_model = [&json!("Brightwater"), &json!("model"), &json!("planned")];
    assert_eq!(of("Current Employer Name"), Some(by_the_model));
    let asked = form["questions"].as_array().into_iter().flatten();
    let asked: Vec<_> = asked.filter_map(|one| one["label"].as_str()).collect();
    assert!(asked.len() > 3, "{asked:?}");
    for label in asked {
        let on_the_form = match label {
            _ if label.contains("your current pay") => "Current Compensation",
            _ if label.contains("your expected pay") => "Expected Compensation",
            _ => label,
        };
        let open = [&json!(""), &Value::Null, &json!("planned")];
        assert_eq!(of(on_the_form), Some(open), "{label}");
    }
    let kept = form["answers"].as_array().into_iter().flatten();
    assert_eq!(
        kept.count(),
        fields
            .iter()
            .filter(|field| !field["source"].is_null())
            .count(),
        "the card lists only what the app decided"
    );
    assert_eq!(presses(&employer), 0);

    let nobody = app.call("apply.steps", json!({ "id": "nobody" })).await;
    assert_eq!(
        nobody.err().map(|error| error.code()),
        Some(ErrorCode::UnknownApplication)
    );
    app.closed().await
}

#[tokio::test]
async fn r9_5_a_store_that_keeps_no_step_ends_no_form_that_may_be_out() -> Outcome {
    let (app, employer, id) = at_nice(&TAKES_LONG_TO_TYPE.repeat(30), "No").await?;
    let refuse = "CREATE TRIGGER no_room BEFORE INSERT ON run_steps
        WHEN NEW.kind IN ('taken', 'handed_back') BEGIN SELECT RAISE(ABORT, 'no room'); END";
    app.ctx
        .store
        .write(move |db| Ok(db.execute_batch(refuse)?))
        .await?;
    let types = |steps: &Value| last_page(steps).any(|field| field["state"] == "typing");
    let page = app.page_with(|answers| answers["left"] == 1).await?;
    listed(&app, &id, types).await?;
    app.call("browser.take_control", json!({ "page": page }))
        .await?;
    listed(&app, &id, |steps| !types(steps)).await?;
    app.call("browser.hand_back", json!({ "page": page }))
        .await?;
    app.ended(&id).await?;
    let steps = app.call("apply.steps", json!({ "id": id })).await?;
    let kinds: Vec<_> = said_of(&steps).into_iter().map(|(kind, _)| kind).collect();
    assert_eq!(kinds, ["opened", "page", "pressed"]);
    assert_eq!(presses(&employer), 1);
    app.closed().await
}

/// NICE's form, and a script of ours that saves each text with a POST, as the form of a portal can, and counts
/// what goes in a menu with a beacon. The recording has no script, and holds the resume and all answers but the
/// notice period.
const NICE_SAVES: &str = concat!(
    include_str!("../../../fixtures/apply/greenhouse-zero-answer.html"),
    r#"<script>
addEventListener("input", ({ target }) =>
  target.role ? navigator.sendBeacon("/counts") : fetch("/saves", { method: "POST", body: target.value }));
</script>"#
);

const NOTICE_PERIOD: &str = "Apply for this job: Notice Period (days)";

fn asked_for(employer: &FakeLlm, path: &str) -> usize {
    let asked = employer.requests().into_iter();
    asked.filter(|one| one.path.starts_with(path)).count()
}

/// A test run fills NICE's form once the candidate answered all that it asks.
async fn a_test_run_at_nice(form: &'static str, skill: &str) -> Outcome<(App, FakeLlm, Value)> {
    let app = App::ready().await?;
    app.stops_before_submit(true).await?;
    let said = [&[(RELATIVES, "No")][..], &SAID_TO_NICE].concat();
    let (employer, id) = answered_on(&app, ready_to_leave(), form, &said, skill).await?;
    Ok((app, employer, id))
}

/// The last run filled the form of an application, stopped where the app presses Submit, and sent nothing.
async fn stopped_before_submit(app: &App, employer: &FakeLlm, id: &Value) -> Outcome<Value> {
    let form = app.ended(id).await?;
    let run = &form["runs"][0];
    assert_eq!(presses(employer), 0, "the form went out: {run:#}");
    assert_eq!(asked_for(employer, "/saves"), 0, "an answer went out");
    let ended = [&run["status"], &run["code"], &run["submitted_at"]];
    let stopped = [json!("failed"), json!("stopped_before_submit"), Value::Null];
    assert_eq!(ended, stopped.each_ref(), "{run:#}");
    assert_eq!(run["screenshots"], 1, "no picture shows the filled form");
    let last = app.call("apply.picture", json!({ "id": id })).await?;
    let png = last["picture"]["png"].as_str().unwrap_or_default();
    assert!(png.starts_with("iVBORw0KGgo"), "not a PNG file: {last:#}");
    let application = app.call("applications.get", json!({ "id": id })).await?;
    let card = &application["card"];
    assert_eq!(
        [&card["is_sent"], &card["form"]],
        [&json!(false), &json!("tested")]
    );
    Ok(form)
}

/// The first Chrome that visits sites answers the app, and then it opens no tab.
const OPENS_NO_TAB_ONCE: &str = r#"case "$*" in *"/chrome "*)
  mkdir "$0.opens-no-tab" 2>/dev/null && exec /bin/bash -s <<'NO_TAB'
while IFS= read -r -d '' message <&3; do
  case $message in *'"Target.createTarget"'*) continue ;; esac
  id=${message#*\"id\":}; id=${id%%[,\}]*}
  printf '{"id":%s,"result":{"product":"HeadlessChrome/160.0.0.0","userAgent":"HeadlessChrome"}}\0' "$id" >&4
  case $message in *'"Browser.close"'*) exit 0 ;; esac
done
NO_TAB
esac"#;

/// A busy computer starts Chrome in more time than a test gives the app to begin its next wait.
#[tokio::test]
async fn a_chrome_that_starts_late_does_not_end_the_run() -> Outcome {
    goes_on_after("sleep 5").await
}

/// It happened on a Mac of GitHub: <https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/53102134364>.
#[tokio::test]
async fn a_chrome_that_opens_no_tab_does_not_end_the_run() -> Outcome {
    goes_on_after(OPENS_NO_TAB_ONCE).await
}

/// A shell runs `command` before each start of Chrome, and the app still fills the form.
async fn goes_on_after(command: &str) -> Outcome {
    let app = App::that_runs_before_chrome(command).await?;
    let (_employer, id) = application_on(&app, NICE, "").await?;
    let none = app.call("apply.picture", json!({ "id": id })).await?;
    assert_eq!(none, json!({ "picture": null }));
    app.call("apply.start", json!({ "id": id })).await?;
    let run = &app.ended(&id).await?["runs"][0];
    let ended = [&run["status"], &run["code"]];
    assert_eq!(ended, ["waiting_for_user", "needs_answer"], "{run:#}");
    app.closed().await
}

#[tokio::test]
async fn r11_25_no_form_is_open_while_chrome_starts() -> Outcome {
    let holds = r#"echo >"$0.begun"; while [ -e "$0.held" ]; do sleep 0.1; done"#;
    let app = App::that_runs_before_chrome(holds).await?;
    let (_employer, id) = application_on(&app, NICE, "").await?;
    let [begun, held] = ["begun", "held"].map(|name| {
        let program = app.folder.path().join(BEFORE_CHROME);
        program.with_extension(name)
    });
    assert!(!begun.exists());
    fs::write(&held, "")?;
    app.call("apply.start", json!({ "id": id })).await?;
    let has_begun = async {
        while !begun.exists() {
            tokio::task::yield_now().await;
        }
        Ok(())
    };
    app.soon(false, has_begun).await?;
    let steps = app.call("apply.steps", json!({ "id": id })).await?;
    fs::remove_file(held)?;
    let wanted = [
        ("opening", "now"),
        ("next_page", "planned"),
        ("submit", "planned"),
    ];
    assert_eq!(said_of(&steps), wanted);
    app.ended(&id).await?;
    app.closed().await
}

/// What a test run held back from the form, as the folder of its pictures says it. A new Chrome installs the
/// extension "Google Docs Offline" by itself, and that extension reports to its own host at any moment of a run.
fn held_back(run: &Value) -> Outcome<Vec<Value>> {
    let folder = run["folder"].as_str().ok_or("the run has no folder")?;
    let list = std::fs::read(Path::new(folder).join("held back.json"))?;
    let mut list: Vec<Value> = serde_json::from_slice(&list)?;
    list.retain(|one| one["host"] != "docs.google.com");
    Ok(list)
}

#[tokio::test]
async fn r11_46_each_run_stops_until_the_setting_is_off_and_then_the_form_goes_out() -> Outcome {
    let (app, employer, id) = a_test_run_at_nice(NICE_SAVES, "Kafka").await?;
    let form = stopped_before_submit(&app, &employer, &id).await?;
    let held_back = held_back(&form["runs"][0])?;
    let save = json!({ "during": NOTICE_PERIOD, "method": "POST", "host": "127.0.0.1", "path": "/saves", "kind": "XHR" });
    assert_eq!(held_back, [save]);
    let app = app.restarted().await?;
    let form = app.call("apply.get", json!({ "id": id })).await?;
    assert_eq!(
        form["going"],
        Value::Null,
        "the start of the app took the form up again"
    );
    app.start(&id).await?;
    app.page_with(Value::is_object).await?;
    let steps = app.call("apply.steps", json!({ "id": id })).await?;
    let last = said_of(&steps).pop();
    assert_eq!(last, Some(("stop_before_submit", "planned")));
    stopped_before_submit(&app, &employer, &id).await?;
    let steps = app.call("apply.steps", json!({ "id": id })).await?;
    assert_eq!(said_of(&steps), [("opened", "done"), ("page", "done")]);

    app.stops_before_submit(false).await?;
    let form = app.applied(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(presses(&employer), 1, "the app pressed nothing: {run:#}");
    assert!(asked_for(&employer, "/saves") > 0, "no answer went out");
    assert!(
        self::held_back(run).is_err(),
        "a real run has the record of a test"
    );
    app.closed().await
}

/// The candidate presses Remove while the store writes that the app is about to press Submit.
#[tokio::test]
async fn r8_10_an_application_whose_form_goes_out_during_its_removal_stays_on_the_board() -> Outcome
{
    let (app, employer, id) = a_test_run_at_nice(NICE_SAVES, "Kafka").await?;
    stopped_before_submit(&app, &employer, &id).await?;
    app.stops_before_submit(false).await?;
    let (release, released) = mpsc::channel::<()>();
    let (reached, mut submits) = unbounded_channel();
    app.ctx.store.before_commit(move |db| {
        let sends = "SELECT EXISTS (SELECT 1 FROM apply_runs WHERE status = 'submitting')";
        if db.query_row(sends, [], |row| row.get(0)).unwrap_or(false) {
            reached.send(()).unwrap_or_default();
            released.recv().unwrap_or_default();
        }
    })?;
    app.call("apply.start", json!({ "id": id })).await?;
    let submits = async { Ok(submits.recv().await.ok_or("the app pressed nothing")?) };
    app.soon(true, submits).await?;
    let application = json!({ "id": id });
    let (removed, read) = tokio::join!(
        app.call("applications.remove", application.clone()),
        async {
            for _ in 0..3 {
                app.call("applications.get", application.clone()).await?;
            }
            drop(release);
            Ok::<_, CoreError>(())
        }
    );
    read?;
    let refused = removed.err().ok_or("it left the board")?;
    assert_eq!(refused.code(), ErrorCode::AlreadySent);
    app.ended(&id).await?;
    let listed = app.call("applications.list", json!({})).await?;
    assert_eq!(listed["applications"][0]["id"], id);
    app.closed().await
}

/// The setting says of each run, from its start to its end, whether it is a test.
#[tokio::test]
async fn r11_46_the_setting_changes_only_while_no_form_is_on_its_way() -> Outcome {
    let is_refused = |told: Result<Value, CoreError>| {
        told.is_err_and(|error| error.code().to_string() == "form_on_its_way")
    };
    let turn = |stops: bool| json!({ "stops_before_submit": stops });
    let long = TAKES_LONG_TO_TYPE.repeat(30);
    let (app, employer, id) = a_test_run_at_nice(NICE_SAVES, &long).await?;
    app.page_with(|answers| answers["left"] == 1).await?;
    assert!(is_refused(app.call("settings.update", turn(false)).await));
    app.call("settings.update", turn(true)).await?;
    stopped_before_submit(&app, &employer, &id).await?;

    app.stops_before_submit(false).await?;
    app.start(&id).await?;
    let page = app.given_away(&id, |answers| answers["left"] == 1).await?;
    assert!(is_refused(app.call("settings.update", turn(true)).await));
    app.call("browser.hand_back", json!({ "page": page }))
        .await?;
    app.ended(&id).await?;
    assert_eq!(presses(&employer), 1);
    app.stops_before_submit(true).await?;
    app.closed().await
}

#[tokio::test]
async fn r11_46_a_run_that_a_restart_starts_again_is_a_test_from_its_start() -> Outcome {
    let long = TAKES_LONG_TO_TYPE.repeat(30);
    let (app, employer, id) = a_test_run_at_nice(NICE_SAVES, &long).await?;
    app.page_with(|answers| answers["left"] == 1).await?;
    let app = app.restarted().await?;
    let form = stopped_before_submit(&app, &employer, &id).await?;
    assert_eq!(form["runs"].as_array().map(Vec::len), Some(3));
    assert_eq!(form["runs"][1]["status"], "interrupted");
    let first = &held_back(&form["runs"][0])?[0];
    assert_eq!(
        [&first["during"], &first["path"]],
        [NOTICE_PERIOD, "/saves"]
    );
    app.closed().await
}

/// A run starts its Chrome before it opens a page. A Chrome for a send would hold nothing back.
#[tokio::test]
async fn r11_46_a_test_run_starts_the_chrome_for_a_test_alone() -> Outcome {
    let app = App::that_notes_each_start().await?;
    let (_employer, id) = application_on(&app, NICE, "").await?;
    app.stops_before_submit(true).await?;
    app.start(&id).await?;
    assert_eq!(app.started()?, ["for a test"]);
    let app = app.restarted().await?;
    app.ended(&id).await?;
    assert_eq!(app.started()?, ["for a test"; 2]);

    app.stops_before_submit(false).await?;
    app.applied(&id).await?;
    assert_eq!(app.started()?, ["for a test", "for a test", "for a send"]);
    app.closed().await
}

/// Casey in a chat on autopilot.
fn casey(app: &App) -> Ctx {
    let turn = Turn {
        operation_id: "a-turn".to_owned(),
        level: Level::Autopilot,
        page: OpenPage::default(),
    };
    Ctx {
        caller: Caller::Agent(turn),
        ..app.ctx.clone()
    }
}

/// "Submit on autopilot" lets Casey send a form with nobody at the computer.
#[tokio::test]
async fn r11_46_a_form_that_casey_starts_on_autopilot_stops_too() -> Outcome {
    let (app, employer, id) = a_test_run_at_nice(NICE_SAVES, "Kafka").await?;
    stopped_before_submit(&app, &employer, &id).await?;
    app.call("settings.update", json!({ "autopilot_apply": true }))
        .await?;
    call(ACTIONS, casey(&app), "apply.start", json!({ "id": id })).await?;
    let form = stopped_before_submit(&app, &employer, &id).await?;
    assert_eq!(form["runs"].as_array().map(Vec::len), Some(3));
    app.closed().await
}

/// JazzHR's last button is a link, and its form has no button of the type `submit`.
#[tokio::test]
async fn r11_46_a_form_that_a_link_sends_stops_before_that_link() -> Outcome {
    let form = include_str!("../../../fixtures/apply/jazzhr-attach-resume.html");
    let (app, employer, id) = posted(form).await?;
    app.stops_before_submit(true).await?;
    app.start(&id).await?;
    stopped_before_submit(&app, &employer, &id).await?;
    app.stops_before_submit(false).await?;
    let run = &app.applied(&id).await?["runs"][0];
    assert!(
        !run["submitted_at"].is_null(),
        "the app never presses this link: {run:#}"
    );
    app.closed().await
}

#[tokio::test]
async fn r11_46_the_candidate_gets_no_page_while_the_stop_is_on() -> Outcome {
    let long = TAKES_LONG_TO_TYPE.repeat(30);
    let (app, employer, id) = a_test_run_at_nice(NICE_SAVES, &long).await?;
    let page = app.page_with(|answers| answers["left"] == 1).await?;
    let told = app
        .call("browser.take_control", json!({ "page": page }))
        .await;
    let code = told.err().map(|error| error.code().to_string());
    assert_eq!(code.as_deref(), Some("stopped_before_submit"));
    stopped_before_submit(&app, &employer, &id).await?;
    app.closed().await
}

#[tokio::test]
async fn a_picture_of_a_form_that_is_gone_from_the_disk_fails_loud() -> Outcome {
    let (app, employer, id) = a_test_run_at_nice(NICE, "Kafka").await?;
    let form = stopped_before_submit(&app, &employer, &id).await?;
    let folder = form["runs"][0]["folder"].as_str().ok_or("no folder")?;
    std::fs::remove_file(Path::new(folder).join("1.png"))?;
    let told = app.call("apply.picture", json!({ "id": id })).await;
    let code = told.err().map(|error| error.code().to_string());
    assert_eq!(code.as_deref(), Some("store_failed"));
    app.closed().await
}

/// No recording has a form of 2 pages. So a script of ours calls the Submit of NICE's form "Next" and takes the
/// "Apply" above the form away. The app takes the first for "Next".
#[tokio::test]
async fn r11_46_a_button_that_the_app_takes_for_next_does_not_send_the_form() -> Outcome {
    const NICE_GOES_ON: &str = concat!(
        include_str!("../../../fixtures/apply/greenhouse-zero-answer.html"),
        r#"<script>
document.querySelector("[type=submit]").textContent = "Next";
[...document.querySelectorAll("button")].find((button) => button.textContent === "Apply").remove();
</script>"#
    );
    let (app, employer, id) = a_test_run_at_nice(NICE_GOES_ON, "Kafka").await?;
    let run = &app.ended(&id).await?["runs"][0];
    assert_eq!(presses(&employer), 0, "the form went out: {run:#}");
    let ended = [&run["status"], &run["code"], &run["detail"]];
    let why = "\"Next\" needs a request that a test run holds back";
    assert_eq!(ended, ["failed", "request_held_back", why]);
    let [press] = &held_back(run)?[..] else {
        return Err("Chrome held back more than the press".into());
    };
    let own = [&press["during"], &press["path"], &press["kind"]];
    assert_eq!(own, ["Next", NICE_SENDS, "Document"]);
    app.closed().await
}

/// InMobi's form, which took no resume, and a script of ours in place of the page's own. It uploads the resume
/// and asks what "Country" offers, each with a POST, and shows the file and the menu once the server answered.
const ASKS_BY_POST: &str = concat!(
    include_str!("../../../fixtures/apply/greenhouse-resume-ignored.html"),
    r#"<script>
const ask = (at, body) => fetch(at, { method: "POST", body });
const resume = document.getElementById("resume");
resume.addEventListener("change", async () => {
  const [file] = resume.files;
  await ask("/uploads", file);
  resume.closest(".file-upload").append(file.name);
});
const country = document.getElementById("country");
const control = country.closest(".select__control");
const menu = Object.assign(document.createElement("div"), { id: "countries", role: "listbox" });
const shown = Object.assign(document.createElement("div"), { className: "select__single-value" });
country.setAttribute("aria-controls", "countries");
country.addEventListener("keydown", ({ key }) => key === "Escape" && menu.remove());
control.addEventListener("mousedown", async () => {
  await ask("/countries", "all");
  menu.innerHTML = '<div role="option">India +91</div><div role="option">Nepal +977</div>';
  control.after(menu);
});
menu.addEventListener("click", ({ target }) => {
  shown.textContent = target.textContent;
  control.querySelector(".select__placeholder").replaceWith(shown);
  menu.remove();
});
</script>"#
);

#[tokio::test]
async fn r11_46_a_test_run_names_each_field_that_needs_a_request_it_holds_back() -> Outcome {
    let (app, employer, id) = posted(ASKS_BY_POST).await?;
    app.stops_before_submit(true).await?;
    let form = app.applied(&id).await?;
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"], &run["detail"]];
    let why =
        "filled 5 of 7. A test run held back a request of each other field: Resume/CV; Country";
    assert_eq!(ended, ["failed", "request_held_back", why], "{form:#}");
    assert_eq!(run["screenshots"], 1, "no picture shows the form");
    for label in ["Country", "Resume/CV"] {
        assert_eq!(answered(&form, label)[2], "failed");
    }
    let held_back = held_back(run)?;
    let held_back: Vec<_> = held_back
        .iter()
        .map(|one| [&one["during"], &one["path"]])
        .collect();
    let resume = ["Apply for this job: Resume/CV", "/uploads"];
    let country = ["Apply for this job: Phone: Country", "/countries"];
    assert_eq!(held_back, [resume, country]);
    let took = took(&app, &id).await?;
    assert!(took < 60_000, "the run took {took} ms");
    assert_eq!(
        [
            asked_for(&employer, "/uploads"),
            asked_for(&employer, "/countries")
        ],
        [0, 0]
    );

    app.stops_before_submit(false).await?;
    let form = app.applied(&id).await?;
    for label in ["Country", "Resume/CV"] {
        assert_eq!(answered(&form, label)[2], "filled", "{form:#}");
    }
    assert_eq!(asked_for(&employer, "/uploads"), 1);
    app.closed().await
}

/// The same form, whose script asks with a POST for the countries alone. The form lets "Country" stay empty.
const ASKS_FOR_COUNTRIES: &str = concat!(
    include_str!("../../../fixtures/apply/greenhouse-resume-ignored.html"),
    r#"<script>
document.getElementById("resume").addEventListener("change", ({ target }) =>
  target.closest(".file-upload").append(target.files[0].name));
document.getElementById("country").closest(".select__control").addEventListener("mousedown", () =>
  fetch("/countries", { method: "POST", body: "all" }));
</script>"#
);

/// Nothing says the country of the candidate's phone, so the app needs the menu to answer.
#[tokio::test]
async fn r11_46_a_test_run_names_a_field_that_may_stay_empty_too() -> Outcome {
    let (app, _employer, id) = posted(ASKS_FOR_COUNTRIES).await?;
    let mut own = facts();
    own["phone"] = json!("98765 43210");
    app.call("applicant.save", own).await?;
    let resume = RESUME.replace(" | +91 98765 43210 | Pune, India", "");
    let resume = json!({ "markdown": resume, "source_format": "typed", "source_filename": null });
    app.call("resume.save", resume).await?;
    app.stops_before_submit(true).await?;
    let form = app.applied(&id).await?;
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"], &run["detail"]];
    let why = "filled 6 of 7. A test run held back a request of each other field: Country";
    assert_eq!(ended, ["failed", "request_held_back", why], "{form:#}");
    assert_eq!(open_questions(&app).await?, Vec::<Value>::new());
    app.closed().await
}

/// The same form as [`LEVER`]. Lever's own script asks for the places, and this one asks with a POST. It shows
/// Lever's own "No location found" when nothing answers.
const LEVER_ASKS_BY_POST: &str = concat!(
    include_str!("../../../fixtures/apply/lever-open-list.html"),
    r#"<script>
const [box, list] = [document.getElementById("location-input"), document.querySelector(".dropdown-results")];
const nothing = document.querySelector(".dropdown-no-results");
const places = [...list.children];
box.addEventListener("input", async () => {
  list.replaceChildren();
  const isAnswered = await fetch("/places", { method: "POST", body: box.value }).then(() => true, () => false);
  nothing.style.display = isAnswered ? "none" : "block";
  if (isAnswered) list.replaceChildren(...places);
});
list.addEventListener("click", ({ target }) => {
  box.value = target.textContent;
  list.closest(".dropdown-container").style.display = "none";
});
</script>"#
);

/// The app asks the candidate for another place when a list does not offer theirs. The answer to this
/// list never came, so the form says that it found none.
#[tokio::test]
async fn r11_46_a_test_run_asks_nobody_about_a_list_that_it_held_back() -> Outcome {
    let app = App::ready().await?;
    let home = lives_in(["Puna", "Himachal Pradesh"]);
    app.stops_before_submit(true).await?;
    let (_employer, id) = answered_on(&app, home, LEVER_ASKS_BY_POST, &[], "60000").await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(run["code"], "request_held_back", "{run:#}");
    let detail = run["detail"].as_str().unwrap_or_default();
    assert!(
        detail.ends_with("each other field: Current location"),
        "{detail}"
    );
    assert_eq!(open_questions(&app).await?, Vec::<Value>::new());

    app.stops_before_submit(false).await?;
    let form = app.applied(&id).await?;
    let place = "Puna, Una, Himachal Pradesh, IND";
    assert_eq!(
        answered(&form, "Current location"),
        ["applicant", place, "filled"]
    );
    app.closed().await
}

/// The menu shows another answer than the candidate gave, and no request has a part in that.
#[tokio::test]
async fn r11_46_a_test_run_blames_no_request_for_a_field_that_fails_by_itself() -> Outcome {
    let app = App::ready().await?;
    app.stops_before_submit(true).await?;
    let said = [&[(RELATIVES, "Yes")][..], &SAID_TO_NICE].concat();
    let (_employer, id) = answered_on(&app, ready_to_leave(), NICE_SAVES, &said, "Kafka").await?;
    let run = &app.ended(&id).await?["runs"][0];
    let ended = [&run["status"], &run["code"], &run["detail"]];
    assert_eq!(ended, ["waiting_for_user", "needs_answer", RELATIVES]);
    app.closed().await
}

/// The day on this computer, such as "5 January 2027".
fn today() -> Outcome<String> {
    let mut date = Command::new("date");
    let date = date.env("LC_ALL", "C").arg("+%-d %B %Y").output()?;
    Ok(String::from_utf8(date.stdout)?.trim().to_owned())
}

/// Cassia's form once the candidate gave 2 shifts, and the last option or "30" to all else that the app
/// asks. The app never asks for the line to sign. The last answer starts the form again.
async fn answered_at_cassia(app: &App, id: &Value) -> Outcome<Value> {
    app.start(id).await?;
    for _ in 0..4 {
        let form = app.ended(id).await?;
        let open = open_questions(app).await?;
        if open.is_empty() {
            return Ok(form);
        }
        let is_asked = that_asks(&open, TO_SIGN).is_ok();
        assert!(!is_asked, "the app asks the candidate to sign");
        for question in &open {
            let last = question["options"].as_array().and_then(|all| all.last());
            let answer = match question["kind"] == "choices" {
                true => json!("Evenings\nDays"),
                false => last.cloned().unwrap_or(json!("30")),
            };
            let input = json!({ "key": question["key"], "answer": answer });
            app.call("applicant.answer", input).await?;
        }
    }
    Err("the app asks again and again".into())
}

/// Cassia's form ends with a line of 28 words that asks for the full name and the date of the day.
async fn is_signed_today(app: &App, id: &Value) -> Outcome {
    let before = today()?;
    let form = answered_at_cassia(app, id).await?;
    let filled = form["answers"].as_array().cloned().unwrap_or_default();
    let line =
        that_asks(&filled, TO_SIGN).map_err(|error| format!("{error}: {:#}", form["runs"]))?;
    let signed = line["answer"].as_str().unwrap_or_default();
    let day = signed.strip_prefix("Asha Verma, ").unwrap_or_default();
    assert!(day == before || day == today()?, "{line:#}");
    let held = [&line["source"], &line["state"]];
    assert_eq!(held, ["applicant", "filled"], "{line:#}");
    Ok(())
}

#[tokio::test]
async fn r11_30_a_form_that_asks_for_a_signature_is_signed_with_the_name_and_the_date() -> Outcome {
    let form = include_str!("../../../fixtures/apply/jazzhr-several-options.html");
    let (app, _employer, id) = posted(form).await?;
    is_signed_today(&app, &id).await?;
    app.closed().await
}

/// Neither the resume nor Applicant details hold a name at first.
#[tokio::test]
async fn r11_30_a_form_to_sign_waits_until_applicant_details_hold_a_name() -> Outcome {
    let form = include_str!("../../../fixtures/apply/jazzhr-several-options.html");
    let app = App::ready().await?;
    let nameless = RESUME.replace("# Asha Verma", "");
    let resume = json!({ "markdown": nameless, "source_format": "typed", "source_filename": null });
    app.call("resume.save", resume).await?;
    let mut unnamed = facts();
    unnamed["first_name"] = json!("");
    unnamed["last_name"] = json!("");
    app.call("applicant.save", unnamed).await?;
    let (_employer, id) = application_on(&app, form, "").await?;
    let form = answered_at_cassia(&app, &id).await?;
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"]];
    assert_eq!(ended, ["waiting_for_user", "name_needed"], "{run:#}");
    let line = run["detail"].as_str().unwrap_or_default();
    assert!(line.ends_with(TO_SIGN), "{run:#}");

    app.call("applicant.save", facts()).await?;
    is_signed_today(&app, &id).await?;
    app.closed().await
}

/// Where the answer to a question came from, the answer, and what became of it.
fn answered(form: &Value, label: &str) -> [Value; 3] {
    let answers = form["answers"].as_array().into_iter().flatten();
    let mut own = answers.filter(|one| one["label"] == label);
    let own = own.next().cloned().unwrap_or_default();
    ["source", "answer", "state"].map(|part| own[part].clone())
}

#[tokio::test]
async fn r11_4_the_years_of_a_school_come_from_the_resume_and_not_from_the_notice() -> Outcome {
    let form = include_str!("../../../fixtures/apply/greenhouse-school-dates.html");
    let shown = [
        ("Country", "+91"),
        (
            "Location (City)",
            "San Francisco, California, United States",
        ),
    ];
    let (app, _employer, id) = answering(form, &shown, "").await?;
    let form = app.ended(&id).await?;
    let years = ["Start date year", "End date year"].map(|label| answered(&form, label));
    let from_the_resume = ["2013", "2017"].map(|year| ["resume", year, "filled"]);
    assert_eq!(years, from_the_resume, "{:#}", form["answers"]);
    app.closed().await
}

/// What each menu of DoorDash's form shows, by the first words of its question.
const SHOWN_AT_DOORDASH: [(&str, &str); 14] = [
    ("Country", "+91"),
    ("Location (City)", "Brooklyn Park, Minnesota, United States"),
    ("Will you be able to perform", "Yes"),
    ("Have you worked at DoorDash?", "I am a previous employee"),
    ("Applicant Privacy Acknowledgement", "Yes"),
    ("May employers send you text messages", "No"),
    ("If you are local", "Yes"),
    ("Do you have an immediate family member", "No"),
    ("Will you now require", "No"),
    ("Will you in the future require", "No"),
    (
        "How would you describe your gender?",
        "I don't wish to answer",
    ),
    ("Race", "I don't wish to answer"),
    ("Protected Veteran Status", "I don't wish to answer"),
    (
        "Would you say you have a disability?",
        "I don't wish to answer",
    ),
];

/// The end of the app's run on a recording of DoorDash's form. The candidate gives the answers that its
/// menus show, and the first box of each group.
async fn at_doordash(form: &'static str) -> Outcome<Value> {
    let mut own = facts();
    own["phone"] = json!("+91 9876543210");
    own["work_rights"] = json!([{ "country": "US", "right": "sponsorship_now" }]);
    let (app, _employer, id) = answering_as(own, form, &SHOWN_AT_DOORDASH, "").await?;
    let form = app.ended(&id).await?;
    app.leaves_chrome().await?;
    Ok(form)
}

#[tokio::test]
async fn r11_32_a_menu_does_not_count_the_answers_of_its_neighbours_as_its_own() -> Outcome {
    let form = include_str!("../../../fixtures/apply/greenhouse-empty-menu.html");
    let form = at_doordash(form).await?;
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"], &run["detail"]];
    let last = "Would you say you have a disability?";
    assert_eq!(
        ended,
        ["failed", "field_not_filled", last],
        "{:#}",
        form["answers"]
    );
    Ok(())
}

/// Greenhouse's own script takes the form with 1 box of the group ticked. The recording has no script, so
/// Chrome holds the press there, and the page says nothing after it.
#[tokio::test]
async fn r11_32_a_group_of_boxes_with_1_ticked_does_not_stop_the_press() -> Outcome {
    let form = include_str!("../../../fixtures/apply/greenhouse-1-box-ticked.html");
    let form = at_doordash(form).await?;
    let days = answered(&form, "Select all days you are available to work");
    assert_eq!(days, ["candidate", "Weekdays (Monday-Friday)", "filled"]);
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"]];
    assert_eq!(ended, ["unconfirmed", "submit_unconfirmed"], "{run:#}");
    Ok(())
}

/// The page draws a calendar for "Date" and takes no typing there.
#[tokio::test]
async fn r11_32_each_required_consent_gets_its_own_tick_and_an_empty_date_stops_the_press()
-> Outcome {
    let form = include_str!("../../../fixtures/apply/wpforms-1-consent-ticked.html");
    let (app, employer, id) = answering(form, &[], "0").await?;
    let form = app.ended(&id).await?;
    let ticked = [
        "I authorize direct deposit of my payments",
        "I agree to the terms and conditions",
    ]
    .map(|label| answered(&form, label));
    let by_rule = ["rule", "Yes", "filled"];
    assert_eq!(ticked, [by_rule; 2], "{:#}", form["answers"]);
    let dated = ["candidate", "0", "failed"];
    assert_eq!(answered(&form, "Date"), dated, "{:#}", form["answers"]);
    let mut sent = employer.requests().into_iter();
    let sent = sent.find(|one| one.path.starts_with("/templates/"));
    let run = &form["runs"][0];
    assert!(sent.is_none(), "the app pressed Submit: {run:#}");
    let ended = [&run["status"], &run["code"], &run["detail"]];
    assert_eq!(ended, ["waiting_for_user", "needs_answer", "Date (InMobi)"]);
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}

/// Lever's question about pronouns has 10 boxes with 1 name, and "Custom" with none. The app fills a form
/// only once it has read the page.
#[tokio::test]
async fn r11_32_a_box_with_no_name_and_no_group_does_not_stop_the_read_of_the_page() -> Outcome {
    let form = include_str!("../../../fixtures/apply/lever-pronouns.html");
    let (app, _employer, id) = posted(form).await?;
    app.start(&id).await?;
    let form = app.call("apply.get", json!({ "id": id })).await?;
    assert_eq!(form["runs"][0]["status"], "filling");
    app.closed().await
}

/// An application on the recording of a real form, for a posting in `place`, and the server that plays it.
/// It answers at `/slow` and `/failed` once the app gave the page a while, at `/after-a-minute` only once the app no
/// longer waits for the name of a file, at `/pause` once the app looks if the page sends more, and at `/long-pause`
/// once it does so after a failed request. At `/longest-gap` it answers the longest gap later than at `/pause`, and at `/overlap` each request when the next one comes. It
/// refuses a request at `/refused` as Greenhouse does before its code page, and `/thanks` is a page of its own. The
/// answer to `/application/failed` has the status 500, the one to `/application/timed-out` has 504, and the one to
/// `/application/refused` is the form with 422. `/application/later` has 429, which asks the page to try again later.
/// `/application/moved` has 302 and leads to a page with 404. `/service-worker` is the script of one.
/// `/application/lost` gets no answer before its connection ends, the answer to `/application/cut` ends in its
/// middle, and `/application/never` waits.
async fn application_on(app: &App, form: &'static str, place: &str) -> Outcome<(FakeLlm, Value)> {
    let employer = FakeLlm::site().await?;
    let (clock, waits, last) = (app.ctx.clock.clone(), app.seam.waits(), Mutex::new(None));
    employer.otherwise(move |request| {
        let (path, clock, mut waits) = (request.path.clone(), clock.clone(), waits.clone());
        match path.as_str() {
            "/refused" => return Reply::new(428, &PAGE),
            "/application/failed" => return Reply::new(500, &PAGE),
            "/application/timed-out" => return Reply::new(504, &PAGE),
            "/application/refused" => return Reply::new(422, &PAGE).chunk(form),
            "/application/later" => return Reply::new(429, &PAGE),
            "/service-worker" => return Reply::new(200, &SCRIPT).chunk(SERVICE_WORKER),
            "/application/moved" => return Reply::new(302, &[("Location", "/gone")]),
            "/gone" => return Reply::new(404, &PAGE),
            "/application/lost" => return Reply::nothing().cut(),
            "/application/cut" => return Reply::new(200, &PAGE).chunk("<p>").cut(),
            _ => {}
        }
        if path == "/thanks" {
            return Reply::new(200, &PAGE).chunk(THANKFUL);
        }
        if ![
            "/slow",
            "/after-a-minute",
            "/failed",
            "/pause",
            "/long-pause",
            "/longest-gap",
            "/overlap",
            "/application/never",
            NEVER,
        ]
        .contains(&&*path)
        {
            return Reply::new(200, &PAGE).chunk(form);
        }
        let status = if path == "/failed" { 500 } else { 200 };
        let (next, came) = oneshot::channel::<()>();
        if path == "/overlap" {
            let earlier = last.lock().ok().and_then(|mut last| last.replace(next));
            let _ = earlier.map(|earlier| earlier.send(()));
        }
        let (reply, reached, let_go) = Reply::nothing().hold();
        drop(tokio::spawn(async move {
            let mut waits_for =
                async |limit| drop(waits.wait_for(|all| all.contains(&limit)).await);
            match path.as_str() {
                "/slow" | "/failed" => drop(clock.within(A_WHILE, waits_for(ENDLESS)).await),
                "/after-a-minute" => {
                    waits_for(LONGEST).await;
                    drop(waits.wait_for(|all| !all.contains(&LONGEST)).await);
                }
                "/pause" => waits_for(RESTS).await,
                "/long-pause" => waits_for(RETRIES).await,
                "/longest-gap" => {
                    waits_for(RESTS).await;
                    let gap = clock.within(LONGEST_GAP, waits_for(ENDLESS));
                    gap.await.unwrap_or_default();
                }
                "/overlap" => drop(came.await),
                _ => waits_for(ENDLESS).await,
            }
            drop(reached.await);
            let_go.send(())
        }));
        reply.head(status, &PAGE)
    });
    let nth = POSTINGS.fetch_add(1, Ordering::Relaxed);
    let posting = format!("{}{POSTING}#{nth}", employer.url());
    let id = app.application(posting, place).await?;
    Ok((employer, id))
}

/// The answer that the record of a form holds for "Location (City)".
fn city(form: &Value) -> Option<Value> {
    let answers = form["answers"].as_array().into_iter().flatten();
    let mut city = answers.filter(|one| one["label"] == "Location (City)");
    city.next().cloned()
}

/// The questions that wait for the candidate.
async fn open_questions(app: &App) -> Outcome<Vec<Value>> {
    let applicant = app.call("applicant.get", json!({})).await?;
    let questions = applicant["questions"].as_array().into_iter().flatten();
    let open = questions.filter(|one| one["answer"].is_null());
    Ok(open.cloned().collect())
}

/// Together AI's form asks a candidate who lives in `home` for a city, and its posting names `place`. What
/// the app has for that field, the run, and what the app asks the candidate.
async fn asked_for_a_city(home: [&str; 3], place: &str) -> Outcome<(Value, Value, Vec<Value>)> {
    city_on(App::ready().await?, home, place).await
}

async fn city_on(app: App, home: [&str; 3], place: &str) -> Outcome<(Value, Value, Vec<Value>)> {
    let form = include_str!("../../../fixtures/apply/greenhouse-asks-a-city.html");
    let mut facts = facts();
    for (fact, value) in ["city", "region", "country"].iter().zip(home) {
        facts[fact] = json!(value);
    }
    app.call("applicant.save", facts).await?;
    let (_employer, id) = application_on(&app, form, place).await?;
    let is_answered = |form: &Value| form["going"].is_null() || city(form).is_some();
    app.start(&id).await?;
    let form = app.recorded(&id, is_answered).await?;
    let questions = open_questions(&app).await?.into_iter();
    let questions = questions.map(|one| one["label"].clone()).collect();
    app.closed().await?;
    let city = city(&form).unwrap_or_default();
    Ok((city, form["runs"][0].clone(), questions))
}

#[tokio::test]
async fn r11_3_a_job_in_the_candidates_country_gets_the_candidates_city() -> Outcome {
    let (city, ..) = asked_for_a_city(PUNE_BY_THE_RESUME, "Remote - India").await?;
    assert_eq!([&city["answer"], &city["source"]], ["Pune", "applicant"]);
    Ok(())
}

#[tokio::test]
async fn r11_3_a_job_elsewhere_with_no_city_asks_the_candidate_for_one() -> Outcome {
    for (place, asked) in [
        ("United States", "Location (City) (United States)"),
        (
            "San Francisco Bay Area; New York Metropolitan Area",
            "Location (City) (California, United States)",
        ),
    ] {
        let (_, run, questions) = asked_for_a_city(PUNE_BY_THE_RESUME, place).await?;
        let ended = [&run["status"], &run["code"]];
        assert_eq!(ended, ["waiting_for_user", "needs_answer"], "{run:#}");
        assert!(questions.contains(&json!(asked)), "{questions:?}");
    }
    Ok(())
}

/// More than 1 city is called Cambridge. A model would take the posting's word for one.
#[tokio::test]
async fn r11_3_a_posting_whose_city_may_be_another_one_asks_the_candidate() -> Outcome {
    for resume in [RESUME.replace(" | Pune, India", ""), RESUME.to_owned()] {
        let app = App::ready().await?;
        let resume =
            json!({ "markdown": resume, "source_format": "typed", "source_filename": null });
        app.call("resume.save", resume).await?;
        let guess = |id| json!({ "id": id, "answer": "Cambridge", "evidence": "Cambridge" });
        let guesses = json!({ "answers": (1..=9).map(guess).collect::<Vec<_>>() }).to_string();
        app.llm.otherwise(move |_| streamed(&guesses));
        let (city, run, questions) = city_on(app, PUNE_BY_THE_RESUME, "Cambridge").await?;
        let ended = [&run["status"], &run["code"]];
        assert_eq!(
            ended,
            ["waiting_for_user", "needs_answer"],
            "{city:#} {run:#}"
        );
        let asked = json!("Location (City) (Cambridge)");
        assert!(questions.contains(&asked), "{questions:?} {city:#}");
    }
    Ok(())
}

#[tokio::test]
async fn r11_3_a_posting_with_a_city_beats_the_candidates_own_city() -> Outcome {
    let place =
        "Remote-Friendly, United States; San Francisco, CA | New York City, NY | Washington, DC";
    let (city, ..) = asked_for_a_city(["Austin", "Texas", "US"], place).await?;
    let filled = [&city["answer"], &city["source"]];
    assert_eq!(filled, ["San Francisco", "posting"]);
    Ok(())
}

/// Backblaze's list of cities offers nothing for what the app types, for a job in `place`. The candidate answers
/// "Autsin" when a form asks `asks`, and all else that it asks. How the next run ends, and what the app asks then.
async fn on_an_empty_list(place: &str, asks: &str) -> Outcome<(Value, Vec<Value>)> {
    let form = include_str!("../../../fixtures/apply/greenhouse-lists-nothing.html");
    let app = App::ready().await?;
    let (_employer, id) = application_on(&app, form, place).await?;
    app.applied(&id).await?;
    for question in open_questions(&app).await? {
        let answer = match question["label"] == asks {
            true => json!("Autsin"),
            false => question["options"]
                .get(0)
                .cloned()
                .unwrap_or(json!("90000")),
        };
        let answer = json!({ "key": question["key"], "answer": answer });
        app.call("applicant.answer", answer).await?;
    }
    let form = app.applied(&id).await?;
    let state = city(&form).ok_or("the record has no city")?["state"].clone();
    assert_eq!(state, "failed");
    let questions = form["questions"].as_array().into_iter().flatten();
    let open = questions.filter(|one| one["is_open"] == true);
    let asked = open.map(|one| json!([one["label"], one["refused"]["answer"]]));
    let asked = asked.collect();
    app.closed().await?;
    let run = &form["runs"][0];
    let ended = json!([run["status"], run["code"], run["detail"]]);
    Ok((ended, asked))
}

#[tokio::test]
async fn r11_3_a_list_without_the_postings_city_asks_the_candidate() -> Outcome {
    let asks = "Location (City) (Brooklyn, New York, United States)";
    let (ended, asked) = on_an_empty_list("Brooklyn, NY", asks).await?;
    let why = "Location (City): Brooklyn";
    assert_eq!(
        ended,
        json!(["waiting_for_user", "answer_not_offered", why])
    );
    assert_eq!(asked, [json!([asks, "Brooklyn"])]);
    Ok(())
}

#[tokio::test]
async fn r11_36_an_answer_that_the_list_does_not_offer_is_asked_again() -> Outcome {
    let asks = "Location (City) (United States)";
    let (ended, asked) = on_an_empty_list("Remote - US", asks).await?;
    let why = "Location (City): Autsin";
    assert_eq!(
        ended,
        json!(["waiting_for_user", "answer_not_offered", why])
    );
    assert_eq!(asked, [json!([asks, "Autsin"])]);
    Ok(())
}

/// Alpaca asks "Are you authorized to work in the country where you would perform this role", and its posting
/// names no country. The candidate may work in India, where they live.
#[tokio::test]
async fn r11_1_a_posting_with_no_country_says_nothing_of_the_right_to_work() -> Outcome {
    let form = include_str!("../../../fixtures/apply/greenhouse-asks-a-permit.html");
    let app = App::ready().await?;
    let mut facts = facts();
    facts["work_rights"] = json!([{ "country": "IN", "right": "unrestricted" }]);
    app.call("applicant.save", facts).await?;
    let place = "Remote - Europe, Americas";
    let (_employer, id) = application_on(&app, form, place).await?;
    let run = app.applied(&id).await?["runs"][0].clone();
    let ended = [&run["status"], &run["code"]];
    assert_eq!(ended, ["waiting_for_user", "needs_answer"], "{run:#}");
    let open = open_questions(&app).await?;
    let asked = open.iter().filter_map(|one| one["label"].as_str());
    let mut permits = asked.filter(|label| label.starts_with("Are you authorized"));
    let permit = permits.next().ok_or("the app did not ask")?;
    assert!(permit.ends_with("(InMobi)"), "{permit}");
    app.closed().await
}

/// Extreme Networks' form on Lever, with its list of places open. With no script, a press on a place
/// changes nothing.
const STILL_LEVER: &str = include_str!("../../../fixtures/apply/lever-open-list.html");

/// The same form. Lever's own script takes the place when the mouse goes down and takes the options out of
/// the page before the mouse comes up. The recording has no script, so this one does the same.
const LEVER: &str = concat!(
    include_str!("../../../fixtures/apply/lever-open-list.html"),
    r#"<script>
document.querySelector(".dropdown-results").addEventListener("mousedown", (press) => {
  document.getElementById("location-input").value = press.target.textContent;
  document.querySelector(".dropdown-container").style.display = "none";
  press.currentTarget.replaceChildren();
});
</script>"#
);

/// The same form with a fault that we put in, and that no site was seen to have: its list draws the options
/// again under the first press and takes the second.
const FAULTY_LEVER: &str = concat!(
    include_str!("../../../fixtures/apply/lever-open-list.html"),
    r#"<script>
let isDrawn = false;
document.querySelector(".dropdown-results").addEventListener("mousedown", (press) => {
  const places = isDrawn ? [] : [...press.currentTarget.children].map((place) => place.cloneNode(true));
  if (isDrawn) {
    document.getElementById("location-input").value = press.target.textContent;
    document.querySelector(".dropdown-container").style.display = "none";
  }
  isDrawn = true;
  press.currentTarget.replaceChildren(...places);
});
</script>"#
);

/// Lever's form for a candidate who lives in a city of India.
async fn in_india(home: [&str; 2], form: &'static str) -> Outcome<(App, FakeLlm, Value)> {
    answering_as(lives_in(home), form, &[], "60000").await
}

fn lives_in([city, region]: [&str; 2]) -> Value {
    let mut own = facts();
    own["phone"] = json!("+91 9876543210");
    own["city"] = json!(city);
    own["region"] = json!(region);
    own["country"] = json!("IN");
    own
}

/// Lever's form for a candidate who lives in the fourth place of its list.
async fn in_puna() -> Outcome<(App, FakeLlm, Value)> {
    in_india(["Puna", "Himachal Pradesh"], LEVER).await
}

/// The same form with `script` on its page.
async fn in_puna_with(script: &str) -> Outcome<(App, FakeLlm, Value)> {
    let form = format!("{LEVER}<script>{script}</script>").leak();
    in_india(["Puna", "Himachal Pradesh"], form).await
}

/// Rillet's real form on Ashby, recorded after an upload. Here the page starts without the resume. It draws
/// the file's name and then does what `upload` says. A press of its submit does what `press` says. The
/// recording has no styles, so the script hides the layers that Ashby marks as hidden.
fn rillet(upload: &str, press: &str) -> &'static str {
    let form = include_str!("../../../fixtures/apply/ashby-resume-uploaded.html");
    let script = r#"<script>
const resume = document.getElementById("_systemfield_resume");
const drawn = resume.parentElement.querySelector("p span");
drawn.textContent = "";
for (const layer of document.querySelectorAll("[data-state=hidden]")) layer.hidden = true;
const post = (path, body) => fetch(path, { method: "POST", body });
const file = () => {
  const data = new FormData();
  data.append("file", resume.files[0]);
  return data;
};
resume.addEventListener("change", async () => {
  drawn.textContent = resume.files[0].name;
  UPLOAD
});
document.querySelector(".ashby-application-form-submit-button").addEventListener("click", async () => {
  PRESS
});
</script>"#;
    let script = script.replace("UPLOAD", upload).replace("PRESS", press);
    format!("{form}{script}").leak()
}

/// How many milliseconds the last run of a form took.
async fn took(app: &App, id: &Value) -> Outcome<i64> {
    let form = app.call("apply.get", json!({ "id": id })).await?;
    let steps = app.call("apply.steps", json!({ "id": id })).await?;
    let (began, ended) = (&form["runs"][0]["started_at"], &steps["ended_at"]);
    Ok(ended.as_i64().ok_or("it goes on")? - began.as_i64().ok_or("no run")?)
}

/// The paths that the page sent data to, in their order, and the press. A browser names the origin of each
/// request with data, and not of one that reads its own site.
fn sent(employer: &FakeLlm) -> Vec<String> {
    let asked = employer.requests().into_iter();
    let sent = asked.filter(|one| one.header("origin").is_some() || one.path == "/pressed");
    sent.map(|one| one.path).collect()
}

/// The page sends the file in 3 requests, each after the answer to the one before, as it did in each of the
/// 10 uploads that the old app recorded. The first time, the last request gets no answer.
#[tokio::test]
async fn r11_32_an_upload_that_does_not_end_stops_the_press_and_the_form_can_go_again() -> Outcome {
    let upload = r#"await post("/handle", "name");
  await post("/storage", file());
  const last = localStorage.last ?? "/never";
  localStorage.last = "/value";
  await post(last, "handle");"#;
    let form = rillet(upload, r#"fetch("/pressed");"#);
    let (app, employer, id) = posted(form).await?;
    let stops = app.applied(&id).await?;
    assert_eq!(sent(&employer), ["/handle", "/storage", NEVER]);
    let run = &stops["runs"][0];
    let ended = [&run["status"], &run["code"], &run["detail"]];
    assert_eq!(ended, ["failed", "upload_unfinished", "Resume"]);
    let sends = app.applied(&id).await?;
    let steps = ["/handle", "/storage", "/value", "/pressed"];
    assert_eq!(sent(&employer)[3..], steps, "{:#}", sends["runs"][0]);
    assert_eq!(sends["runs"][0]["status"], "unconfirmed");
    app.closed().await
}

/// A page that thanks for a form, in its script and in its text.
const THANKFUL: &str =
    r#"<script>const words = "Thank you for applying.";</script><p>Thank you for applying.</p>"#;

/// What the page says once the form went out.
const THANKS: &str =
    r#"document.getElementById("form").innerHTML = "<h2>Thank you for applying.</h2>";"#;

/// What the page sent before and at the press, with the upload that `upload` says.
async fn sends(app: &App, upload: &str) -> Outcome<Vec<String>> {
    let form = rillet(upload, &format!("fetch('/pressed'); {THANKS}"));
    let (employer, id) = application_on(app, form, "").await?;
    let form = app.applied(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(run["status"], "submitted", "{run:#}");
    Ok(sent(&employer))
}

#[tokio::test]
async fn r11_32_a_pause_in_an_upload_is_not_its_end() -> Outcome {
    let app = App::ready().await?;
    let between = r#"await post("/slow", "name");
  await fetch("/pause");
  await post("/storage", file());"#;
    assert_eq!(
        sends(&app, between).await?,
        ["/slow", "/storage", "/pressed"]
    );
    let as_long_as_ashby = r#"await post("/answered", "name");
  await fetch("/longest-gap");
  await post("/storage", file());"#;
    let steps = ["/answered", "/storage", "/pressed"];
    assert_eq!(sends(&app, as_long_as_ashby).await?, steps);
    let after_a_failure = r#"await post("/failed", file());
  await fetch("/long-pause");
  await post("/storage", file());"#;
    let steps = ["/failed", "/storage", "/pressed"];
    assert_eq!(sends(&app, after_a_failure).await?, steps);
    app.closed().await
}

#[tokio::test]
async fn r11_32_the_press_waits_for_a_file_however_the_page_sends_it() -> Outcome {
    let app = App::ready().await?;
    let answered = r#"await post("/answered");"#;
    let steps = ["/slow", "/answered", "/pressed"];
    let by_fetch = r#"await post("/slow", file());"#;
    let by_xhr = r#"await new Promise((done) => {
    const request = new XMLHttpRequest();
    request.open("POST", "/slow");
    request.onload = done;
    request.send(file());
  });"#;
    let by_hidden_frame = r#"const frame = document.createElement("iframe");
  frame.name = "upload";
  frame.hidden = true;
  const form = document.createElement("form");
  Object.assign(form, { method: "post", action: "/slow", target: "upload", enctype: "multipart/form-data" });
  const input = Object.assign(document.createElement("input"), { type: "file", name: "file" });
  const files = new DataTransfer();
  files.items.add(resume.files[0]);
  input.files = files.files;
  form.hidden = true;
  form.append(input);
  document.body.append(frame, form);
  await new Promise((done) => {
    frame.onload = () => frame.contentWindow.location.href !== "about:blank" && done();
    form.submit();
  });"#;
    for upload in [by_fetch, by_xhr, by_hidden_frame] {
        let sent = sends(&app, &format!("{upload}\n{answered}")).await?;
        assert_eq!(sent, steps, "{upload}");
    }
    app.closed().await
}

#[tokio::test]
async fn r11_32_requests_that_are_no_part_of_an_upload_do_not_stop_the_press() -> Outcome {
    let app = App::ready().await?;
    let long_poll = r#"post("/storage", file());
  for (;;) await post("/slow");"#;
    let some_always_run = r#"post("/storage", file());
  post(`http://localhost:${location.port}/never`, "seen");
  setInterval(() => post("/overlap"), 300);"#;
    for upload in [long_poll, some_always_run] {
        let sent = sends(&app, upload).await?;
        assert!(sent.contains(&"/pressed".to_owned()), "{upload}: {sent:?}");
    }
    app.closed().await
}

#[tokio::test]
async fn r11_32_a_file_on_its_way_to_another_site_stops_the_press() -> Outcome {
    let upload = r#"post(`http://localhost:${location.port}/never`, file());"#;
    let (app, employer, id) = posted(rillet(upload, r#"fetch("/pressed");"#)).await?;
    let form = app.applied(&id).await?;
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"], &run["detail"]];
    assert_eq!(ended, ["failed", "upload_unfinished", "Resume"]);
    assert_eq!(sent(&employer), [NEVER]);
    app.closed().await
}

/// The page draws the name of the file, and the server does not have it. The page says nothing of that.
#[tokio::test]
async fn r11_32_a_file_that_the_server_refused_stops_the_press() -> Outcome {
    let app = App::ready().await?;
    let again = r#"await post("/refused", file());
  await post("/application/lost", file()).catch(String);"#;
    for (upload, asked) in [
        (r#"await post("/refused", file());"#, 1),
        (r#"await post("/application/failed", file());"#, 1),
        (again, 2),
    ] {
        let form = rillet(upload, r#"fetch("/pressed");"#);
        let (employer, id) = application_on(&app, form, "").await?;
        let form = app.applied(&id).await?;
        let run = &form["runs"][0];
        let ended = [&run["status"], &run["code"], &run["detail"]];
        let unfinished = ["failed", "upload_unfinished", "Resume"];
        assert_eq!(ended, unfinished, "{upload}: {run:#}");
        assert_eq!(asked_for(&employer, "/pressed"), 0, "{upload}");
        assert_eq!(sent(&employer).len(), asked, "{upload}");
    }
    app.closed().await
}

/// The page has the file and shows its name, and it says that it reads the resume until somebody types.
#[tokio::test]
async fn r11_32_a_note_that_stays_does_not_hold_the_run_for_a_minute() -> Outcome {
    let stays = r#"const note = document.querySelector(".ashby-application-form-autofill-input-pending-layer");
  note.hidden = false;
  document.addEventListener("input", () => { note.hidden = true; }, { once: true });
  await post("/storage", file());"#;
    let form = rillet(stays, &format!("fetch('/pressed'); {THANKS}"));
    let (app, _employer, id) = posted(form).await?;
    let form = app.applied(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(run["status"], "submitted", "{run:#}");
    let took = took(&app, &id).await?;
    assert!(took < 60_000, "the run took {took} ms");
    app.closed().await
}

/// The page takes the field away and draws the name of the file only once the server has it. That takes longer than
/// the app waits for the name.
#[tokio::test]
async fn r11_32_a_file_that_took_long_to_arrive_is_kept_as_filled() -> Outcome {
    let late = r#"const { name } = resume.files[0];
  drawn.textContent = "";
  resume.remove();
  await post("/after-a-minute", file());
  drawn.textContent = name;"#;
    let form = rillet(late, &format!("fetch('/pressed'); {THANKS}"));
    let (app, employer, id) = posted(form).await?;
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    assert_eq!(sent(&employer), ["/after-a-minute", "/pressed"]);
    assert_eq!(answered(&form, "Resume")[2], "filled");
    app.closed().await
}

/// A test run holds the file back itself. The page shows it, so the run comes up to Submit.
#[tokio::test]
async fn r11_46_a_test_run_comes_up_to_submit_with_a_file_that_it_held_back() -> Outcome {
    let (app, employer, id) = posted(rillet(r#"await post("/uploads", file());"#, "")).await?;
    app.stops_before_submit(true).await?;
    let form = app.applied(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(run["code"], "stopped_before_submit", "{run:#}");
    assert_eq!(answered(&form, "Resume")[2], "filled");
    let paths: Vec<_> = held_back(run)?
        .iter()
        .map(|one| one["path"].clone())
        .collect();
    assert_eq!(paths, ["/uploads"]);
    assert_eq!(asked_for(&employer, "/uploads"), 0);
    app.closed().await
}

/// The page sends the file once its field loses the focus, and its submit does not wait for that.
#[tokio::test]
async fn r11_32_a_file_that_goes_when_its_field_loses_the_focus_goes_before_the_press() -> Outcome {
    let app = App::ready().await?;
    let on_blur = r#"resume.onblur = () => { resume.onblur = null; post("/slow", file()); };"#;
    assert_eq!(sends(&app, on_blur).await?, ["/slow", "/pressed"]);
    app.closed().await
}

/// The page draws the name of the file only once it sent it, and it sends it once its field loses the focus.
#[tokio::test]
async fn r11_32_a_page_that_waits_for_the_app_to_leave_the_field_costs_no_minute() -> Outcome {
    let on_blur = r#"drawn.textContent = "";
  resume.style.opacity = 0;
  resume.onblur = async () => {
    resume.onblur = null;
    await post("/slow", file());
    drawn.textContent = resume.files[0].name;
  };"#;
    let form = rillet(on_blur, &format!("fetch('/pressed'); {THANKS}"));
    let (app, employer, id) = posted(form).await?;
    app.applied(&id).await?;
    assert_eq!(sent(&employer), ["/slow", "/pressed"]);
    let took = took(&app, &id).await?;
    assert!(took < 60_000, "the run took {took} ms");
    app.closed().await
}

/// Rillet's form, which marks the phone as wrong at the first press and then does what `sends` says. It
/// takes the second press.
fn marking_the_phone(sends: &str) -> &'static str {
    let press = r#"await fetch("/pressed");
  const phone = document.querySelector("input[type=tel]");
  const thank = () => { THANKS };
  if (phone.ariaInvalid) return thank();
  phone.ariaInvalid = "true";
  phone.insertAdjacentHTML("afterend", '<p role="alert">Please enter a valid phone number</p>');
  SENDS"#;
    let press = press.replace("THANKS", THANKS).replace("SENDS", sends);
    rillet(r#"await post("/storage", file());"#, &press)
}

/// How the run on that form ended, and how often it pressed Submit.
async fn marked(app: &App, sends: &str) -> Outcome<(Value, usize)> {
    let (employer, id) = application_on(app, marking_the_phone(sends), "").await?;
    let form = app.applied(&id).await?;
    let presses = sent(&employer)
        .into_iter()
        .filter(|path| path == "/pressed");
    Ok((form["runs"][0].clone(), presses.count()))
}

#[tokio::test]
async fn r11_16_a_form_that_may_be_on_its_way_gets_no_second_press() -> Outcome {
    let app = App::ready().await?;
    let (run, presses) = marked(&app, r#"await post("/slow", "the form"); thank();"#).await?;
    assert_eq!(
        (&run["status"], presses),
        (&json!("submitted"), 1),
        "{run:#}"
    );
    let (run, presses) = marked(&app, r#"await post("/never", "the form");"#).await?;
    let ended = [&run["status"], &run["code"]];
    assert_eq!(ended, ["unconfirmed", "submit_unconfirmed"], "{run:#}");
    assert_eq!(presses, 1);
    app.closed().await
}

#[tokio::test]
async fn r11_16_a_form_that_sent_nothing_is_put_right_and_gets_a_second_press() -> Outcome {
    let app = App::ready().await?;
    let (run, presses) = marked(&app, "").await?;
    assert_eq!(
        (&run["status"], presses),
        (&json!("submitted"), 2),
        "{run:#}"
    );
    app.closed().await
}

/// Rillet's form, whose press shows a CAPTCHA. The page also sends the form, by a request that carries no
/// data, so the app does not hear it.
const SHOWS_A_CAPTCHA: &str = r#"await fetch("/pressed");
  const puzzle = document.createElement("iframe");
  puzzle.src = "/recaptcha/api2/bframe";
  puzzle.title = "recaptcha challenge";
  puzzle.style = "position: fixed; inset: 20px; width: 400px; height: 500px";
  document.body.append(puzzle);"#;

#[derive(Clone, Copy, Debug)]
enum Breaks {
    Cancel,
    Page,
    Chrome,
}

/// Kills Chrome, or the processes that draw its pages. One of them can end by itself before its turn.
fn kill(folder: &Path, breaks: Breaks) -> Outcome {
    let listed = Command::new("ps")
        .args(["-axww", "-o", "pid=,command="])
        .output()?;
    let listed = String::from_utf8(listed.stdout)?;
    let flag = format!("--user-data-dir={}", folder.display());
    let is_it = |line: &&str| match breaks {
        Breaks::Page => line.contains("--type=renderer"),
        Breaks::Cancel | Breaks::Chrome => !line.contains("--type="),
    };
    let ours = listed.lines().filter(|line| line.contains(&flag));
    let ours: Vec<_> = ours
        .filter(is_it)
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    assert!(!ours.is_empty(), "no process of {breaks:?} runs");
    for process in ours {
        let mut kill = Command::new("kill");
        let killed = kill.env("LC_ALL", "C").args(["-9", process]).output()?;
        let said = String::from_utf8(killed.stderr)?;
        let is_gone = killed.status.success() || said.contains("No such process");
        assert!(is_gone, "kill {process}: {said}");
    }
    Ok(())
}

/// What ends a run at a CAPTCHA that came after the press.
#[tokio::test]
async fn r11_16_a_form_that_shows_a_captcha_after_the_press_never_goes_out_again() -> Outcome {
    let app = App::ready().await?;
    for breaks in [Breaks::Cancel, Breaks::Page, Breaks::Chrome] {
        let form = rillet(r#"await post("/storage", file());"#, SHOWS_A_CAPTCHA);
        let (employer, id) = application_on(&app, form, "").await?;
        app.start(&id).await?;
        let operation = app.at_the_captcha().await?;
        match breaks {
            Breaks::Cancel => {
                let cancel = json!({ "id": operation });
                app.call("operations.cancel", cancel).await?;
            }
            Breaks::Page | Breaks::Chrome => kill(app.folder.path(), breaks)?,
        }
        let form = app.ended(&id).await?;
        let run = &form["runs"][0];
        let ended = [&run["status"], &run["code"]];
        assert_eq!(
            ended,
            ["unconfirmed", "submit_unconfirmed"],
            "{breaks:?}: {run:#}"
        );
        assert!(run["submitted_at"].is_i64(), "{breaks:?}: {run:#}");
        let again = app.call("apply.start", json!({ "id": id })).await;
        let again = again.map(|form| form["going"].clone());
        assert_eq!(
            again.map_err(|error| error.code()),
            Err(ErrorCode::AlreadySent),
            "{breaks:?}"
        );
        let presses = sent(&employer)
            .into_iter()
            .filter(|path| path == "/pressed");
        assert_eq!(presses.count(), 1, "{breaks:?}");
    }
    app.closed().await
}

/// The page shows a CAPTCHA as it loads, and in a second run after the app's press. Nobody solves it.
#[tokio::test]
async fn r11_20_with_no_human_in_the_loop_a_captcha_ends_its_run_and_the_next_one_goes_on()
-> Outcome {
    let app = App::ready().await?;
    let set = json!({ "human_in_the_loop": false });
    app.call("settings.update", set).await?;
    for (at_load, status, code) in [
        ("if (self === top) sends();", "blocked", "captcha_shown"),
        ("", "unconfirmed", "submit_unconfirmed"),
    ] {
        let form = rillet_by_hand(NAME, SHOWS_A_CAPTCHA, at_load);
        let (employer, id) = application_on(&app, form, "").await?;
        let plain = rillet_by_hand(NAME, &format!("{BY_FETCH} {THANKS}"), "");
        let (next_employer, next) = application_on(&app, plain, "").await?;
        for id in [&id, &next] {
            app.call("apply.start", json!({ "id": id })).await?;
        }
        let run = app.ended(&id).await?["runs"][0].clone();
        assert_eq!([&run["status"], &run["code"]], [status, code], "{run:#}");
        assert_eq!(asked_for(&employer, "/pressed"), 1, "{status}");
        let run = app.ended(&next).await?["runs"][0].clone();
        let ended = (&run["status"], forms_at(&next_employer));
        assert_eq!(ended, (&json!("submitted"), 1), "{status}: {run:#}");
    }
    app.closed().await
}

/// The CAPTCHA goes away at the next key, and the page sends the form.
fn goes_out_once_solved() -> String {
    format!(
        r#"addEventListener("keydown", async () => {{
  const puzzle = document.querySelector("{PUZZLE}");
  if (!puzzle) return;
  puzzle.remove();
  {BY_FETCH}
  {THANKS}
}});"#
    )
}

/// The form of a job goes out while other runs wait.
async fn another_goes_out(app: &App, what: &str) -> Outcome {
    let form = rillet_by_hand(NAME, &format!("{BY_FETCH} {THANKS}"), "");
    let (employer, id) = application_on(app, form, "").await?;
    let run = app.applied(&id).await?["runs"][0].clone();
    let ended = (&run["status"], forms_at(&employer));
    assert_eq!(ended, (&json!("submitted"), 1), "{what}: {run:#}");
    Ok(())
}

/// What the first form wants from the candidate, who may have sent the second of them.
#[tokio::test]
async fn r11_27_the_next_form_goes_out_while_a_run_waits_for_the_candidate() -> Outcome {
    let app = App::ready().await?;
    let marks_once = format!(
        "{BY_FETCH} if (globalThis.isMarked) {{ {THANKS} return; }} globalThis.isMarked = true; {MARKS_THE_PHONE}"
    );
    let solves = goes_out_once_solved();
    for (field, sends, hears, wanted) in [
        (NAME, SHOWS_A_CAPTCHA, &*solves, "captcha"),
        (SUBMIT, &marks_once, "", "submit"),
        (NAME, &with_a_code(BY_FETCH), "", "email_code"),
    ] {
        let form = rillet_by_hand(field, sends, hears);
        let (_employer, id) = application_on(&app, form, "").await?;
        app.start(&id).await?;
        if wanted == "submit" {
            let page = app.given_away(&id, Value::is_object).await?;
            app.types_beside(&page, ENTER).await?;
            app.call("browser.hand_back", json!({ "page": page }))
                .await?;
        }
        wants(&app, &id, json!(wanted)).await?;
        another_goes_out(&app, wanted).await?;
        wants(&app, &id, json!(wanted)).await?;
        if wanted == "email_code" {
            let code = json!({ "id": id, "code": "hQ7rTz2M" });
            app.call("apply.code", code).await?;
        } else {
            let page = app.page_of(&id, Value::is_object).await?;
            let drive = json!({ "page": page });
            app.call("browser.take_control", drive.clone()).await?;
            app.types_beside(&page, ENTER).await?;
            app.call("browser.hand_back", drive).await?;
        }
        let run = app.ended(&id).await?["runs"][0].clone();
        assert_eq!(run["status"], "submitted", "{wanted}: {run:#}");
    }
    app.closed().await
}

/// 2 jobs of 1 employer. The first form shows a CAPTCHA, and the candidate takes its page while the app fills the
/// second one. Then they hand it back, or they stop the second run first.
#[tokio::test]
async fn r11_27_a_form_on_the_site_of_the_candidates_page_waits_and_one_elsewhere_goes_out()
-> Outcome {
    let app = App::ready().await?;
    let sends = format!("if (location.search) {{ {BY_FETCH} {THANKS} return; }} {SHOWS_A_CAPTCHA}");
    let form = rillet_by_hand(NAME, &sends, &goes_out_once_solved());
    for is_stopped in [false, true] {
        let (employer, first) = application_on(&app, form, "").await?;
        let posting = format!("{}{POSTING}?job=2", employer.url());
        let second = app.application(posting, "").await?;
        app.start(&first).await?;
        wants(&app, &first, json!("captcha")).await?;
        app.start(&second).await?;
        let page = app.page_of(&first, Value::is_object).await?;
        let drive = json!({ "page": page });
        app.goes_to("aside", "browser.take_control", drive.clone())
            .await?;
        another_goes_out(&app, "elsewhere").await?;
        assert_eq!(forms_at(&employer), 0, "{is_stopped}");
        if is_stopped {
            let run = app.stopped(&second).await?["runs"][0].clone();
            assert_eq!(run["status"], "cancelled", "{run:#}");
        }
        app.types_beside(&page, ("k", "KeyK", 75)).await?;
        app.call("browser.hand_back", drive).await?;
        for (id, status) in [
            (&first, "submitted"),
            (&second, if is_stopped { "cancelled" } else { "submitted" }),
        ] {
            let run = app.ended(id).await?["runs"][0].clone();
            assert_eq!(run["status"], status, "{run:#}");
        }
        assert_eq!(forms_at(&employer), if is_stopped { 1 } else { 2 });
    }
    app.closed().await
}

/// 2 jobs of 1 employer. The candidate has the first page while the app fills it, and the second run begins then.
#[tokio::test]
async fn r11_27_of_2_forms_on_1_site_the_older_one_goes_out_first() -> Outcome {
    let app = App::ready().await?;
    let tells =
        r#"addEventListener("keydown", () => fetch(`/typed${location.search}`), { once: true });"#;
    let form = rillet_by_hand(NAME, &format!("{BY_FETCH} {THANKS}"), tells);
    let (employer, first) = application_on(&app, form, "").await?;
    let posting = format!("{}{POSTING}?job=2", employer.url());
    let second = app.application(posting, "").await?;
    app.start(&first).await?;
    let page = app.given_away(&first, Value::is_object).await?;
    app.goes_to("aside", "apply.start", json!({ "id": second }))
        .await?;
    app.call("browser.hand_back", json!({ "page": page }))
        .await?;
    for id in [&first, &second] {
        let run = app.ended(id).await?["runs"][0].clone();
        assert_eq!(run["status"], "submitted", "{run:#}");
    }
    let heard: Vec<_> = employer
        .requests()
        .into_iter()
        .map(|one| one.path)
        .collect();
    let first_of = |path: &str| heard.iter().position(|one| one == path);
    let (out, typed) = (first_of("/application"), first_of("/typed?job=2"));
    assert!(out.is_some() && out < typed, "{heard:?}");
    app.closed().await
}

/// When the app typed in each field of a page, from its first key to its last, in milliseconds.
const KEEPS_ITS_KEYS: &str = r#"const spans = [];
let last;
addEventListener("keydown", ({ target }) => {
  const [field, now] = [target.closest("fieldset") ?? target, performance.timeOrigin + performance.now()];
  if (field !== last) spans.push([now, now]);
  spans.at(-1)[1] = now;
  last = field;
}, true);"#;

/// The candidate types the mailed code of the first form while the app fills the second one.
#[tokio::test]
async fn r11_27_the_app_never_types_in_2_forms_at_the_same_moment() -> Outcome {
    let app = App::ready().await?;
    let tells = |sends: &str| sends.replace(r#""the form""#, "JSON.stringify(spans)");
    let form = rillet_by_hand(NAME, &tells(&with_a_code(BY_FETCH)), KEEPS_ITS_KEYS);
    let (first_employer, first) = application_on(&app, form, "").await?;
    let form = tells(&format!("{BY_FETCH} {THANKS}"));
    let form = rillet_by_hand(NAME, &form, KEEPS_ITS_KEYS);
    let (second_employer, second) = application_on(&app, form, "").await?;
    app.start(&first).await?;
    wants(&app, &first, json!("email_code")).await?;
    app.start(&second).await?;
    app.page_of(&second, |answers| answers["filled"].as_u64() > Some(0))
        .await?;
    let code = json!({ "id": first, "code": "hQ7rTz2M" });
    app.call("apply.code", code).await?;
    for id in [&first, &second] {
        let run = app.ended(id).await?["runs"][0].clone();
        assert_eq!(run["status"], "submitted", "{run:#}");
    }
    let spans = |employer: &FakeLlm, path: &str| -> Outcome<Vec<[f64; 2]>> {
        let mut sent = employer.requests().into_iter();
        let sent = sent.rfind(|one| one.path == path);
        Ok(serde_json::from_slice(&sent.ok_or("no form")?.body)?)
    };
    let first = spans(&first_employer, "/with-code")?;
    let second = spans(&second_employer, "/application")?;
    assert!(!first.is_empty() && !second.is_empty());
    for [begins, ends] in first {
        let beside = second.iter().find(|one| one[0] <= ends && begins <= one[1]);
        assert_eq!(beside, None, "the app typed from {begins} to {ends} too");
    }
    app.closed().await
}

#[tokio::test]
async fn r11_27_at_most_10_forms_are_open_at_once() -> Outcome {
    let app = App::ready().await?;
    let form = rillet_by_hand(NAME, SHOWS_A_CAPTCHA, "");
    let mut waiting = Vec::new();
    for _ in 0..10 {
        let (employer, id) = application_on(&app, form, "").await?;
        app.start(&id).await?;
        wants(&app, &id, json!("captcha")).await?;
        waiting.push((employer, id));
    }
    let form = rillet_by_hand(NAME, &format!("{BY_FETCH} {THANKS}"), "");
    let (_employer, next) = application_on(&app, form, "").await?;
    let mut events = app.ctx.events.subscribe();
    let queued = app.call("apply.start", json!({ "id": next })).await?;
    let first = &waiting[0].1;
    let stops = app.call("apply.get", json!({ "id": first })).await?;
    app.stopped(first).await?;
    let run = app.ended(&next).await?["runs"][0].clone();
    assert_eq!(run["status"], "submitted", "{run:#}");
    let mut heard = Vec::new();
    while !events.is_empty() {
        if let Event::OperationChanged { id, state, .. } = events.try_recv()? {
            heard.push((json!(id), json!(state)));
        }
    }
    let first_of = |form: &Value, state: &str| {
        let told = (form["going"]["operation_id"].clone(), json!(state));
        heard.iter().position(|one| *one == told)
    };
    let (ended, began) = (first_of(&stops, "cancelled"), first_of(&queued, "running"));
    assert!(ended.is_some() && ended < began, "{heard:?}");
    app.closed().await
}

/// The page marks the phone, which proves that the press did not send the form. Then it loses the resume, so the app
/// stops before a second press.
#[tokio::test]
async fn r11_16_a_run_that_stops_after_a_press_that_sent_nothing_can_start_again() -> Outcome {
    let app = App::ready().await?;
    for sends in ["", REFUSED, BY_FETCH] {
        let loses = format!(r#"{sends} drawn.textContent = "";"#);
        let (run, presses) = marked(&app, &loses).await?;
        let ended = [&run["status"], &run["code"], &run["submitted_at"]];
        let failed = [json!("failed"), json!("field_not_filled"), Value::Null];
        assert_eq!((ended, presses), (failed.each_ref(), 1), "{sends}");
    }
    app.closed().await
}

/// Chrome sends the form of the app's own press and shows it again with an error. The new page has no resume, so the
/// app can't press again.
#[tokio::test]
async fn r11_16_a_form_that_loads_again_is_out_unless_the_server_refused_it() -> Outcome {
    let app = App::ready().await?;
    let marks_on_load = format!(
        "if (location.pathname.startsWith('/application')) setTimeout(() => {{ {MARKS_THE_PHONE} }});"
    );
    let refused = BY_CHROME.replace("/application", "/application/refused");
    for (sends, status) in [(BY_CHROME, "unconfirmed"), (&refused, "failed")] {
        let form = rillet_by_hand(NAME, sends, &marks_on_load);
        let (employer, id) = application_on(&app, form, "").await?;
        let form = app.applied(&id).await?;
        let run = &form["runs"][0];
        let ended = (&run["status"], asked_for(&employer, "/application"));
        assert_eq!(ended, (&json!(status), 1), "{run:#}");
    }
    app.closed().await
}

/// A frame that the candidate can't see thanks for the form, and the page of Rillet's form sent nothing.
#[tokio::test]
async fn r11_16_words_that_the_candidate_cannot_see_are_not_the_pages_words() -> Outcome {
    let app = App::ready().await?;
    let frame = |given: &str| {
        format!("document.body.insertAdjacentHTML('beforeend', `<iframe {given}></iframe>`);")
    };
    let of_the_page = "src=/thanks";
    let of_another_site = "src=http://localhost:${location.port}/thanks";
    for (given, presses) in [
        (format!("{of_the_page} hidden"), 2),
        (format!("{of_the_page} style=visibility:hidden"), 2),
        (format!("{of_the_page} style=opacity:0"), 2),
        (
            format!("{of_the_page} style=position:absolute;left:-9999px"),
            2,
        ),
        (format!("{of_the_page} width=1 height=1 frameborder=0"), 2),
        (format!("{of_another_site} style=visibility:hidden"), 2),
        (
            r#"srcdoc='<body hidden><script>const words = "Thank you for applying.";<\/script>'"#
                .to_owned(),
            2,
        ),
        (
            r#"srcdoc='<iframe src="/thanks" hidden></iframe>'"#.to_owned(),
            2,
        ),
        (of_the_page.to_owned(), 1),
        (of_another_site.to_owned(), 1),
    ] {
        let (run, pressed) = marked(&app, &frame(&given)).await?;
        let ended = (&run["status"], pressed);
        assert_eq!(ended, (&json!("submitted"), presses), "{given}: {run:#}");
    }
    app.closed().await
}

/// Rillet's form. A press of its submit does what `sends` says. A click of the candidate beside the form gives the
/// focus to `field`, because the test does not know where the field is, and the page does what `hears` says.
fn rillet_by_hand(field: &str, sends: &str, hears: &str) -> &'static str {
    let form = rillet(r#"await post("/storage", file());"#, "await sends();");
    let script = format!(
        r#"<script>
const sends = async () => {{ {sends} }};
addEventListener("mouseup", () => document.querySelector("{field}").focus());
{hears}
</script>"#
    );
    format!("{form}{script}").leak()
}

const NAME: &str = "#_systemfield_name";
const SUBMIT: &str = ".ashby-application-form-submit-button";
const ENTER: (&str, &str, u8) = ("Enter", "Enter", 13);
/// The page sends the form by a request with data, and the server takes it.
const BY_FETCH: &str = r#"await post("/application", "the form");"#;
const MARKS_THE_PHONE: &str = r#"const phone = document.querySelector("input[type=tel]");
  phone.ariaInvalid = "true";
  phone.insertAdjacentHTML("afterend", '<p role="alert">Please enter a valid phone number</p>');"#;

const ON_RETURN: &str =
    r#"addEventListener("keydown", (event) => event.key === "Enter" && sends());"#;
/// The page sends the form once it has the answer to a request that holds no data, so the app hears nothing at first.
const AFTER_A_TOKEN: &str = r#"await fetch("/slow"); await post("/application", "the form");"#;

/// Chrome sends the form and loads the answer as a new page.
const BY_CHROME: &str = r#"const own = Object.assign(document.createElement("form"), { method: "post", action: "/application" });
  own.innerHTML = '<input name="name" value="the form">';
  document.body.append(own);
  own.submit();"#;

const PUZZLE: &str = "iframe[title='recaptcha challenge']";

/// The app never starts the form again, and the run knows when it may have gone out.
async fn may_be_out(app: &App, id: &Value, run: &Value, what: &str) {
    assert!(run["submitted_at"].is_i64(), "{what}: {run:#}");
    let again = app.call("apply.start", json!({ "id": id })).await;
    let again = again.map_err(|error| error.code()).err();
    assert_eq!(again, Some(ErrorCode::AlreadySent), "{what}");
}

/// The page listens for Return and sends the form. No page here has an HTML form.
#[tokio::test]
async fn r9_5_a_form_that_the_candidate_may_have_sent_gets_no_press_of_the_app() -> Outcome {
    let app = App::ready().await?;
    let by_beacon = r#"navigator.sendBeacon("/application", "the form");"#;
    let unknown = r#"document.getElementById("form").insertAdjacentHTML("afterbegin", "<p>We have it. We will be in touch.</p>");"#;
    for (sends, says, status) in [
        (BY_FETCH, unknown, "unconfirmed"),
        (by_beacon, unknown, "unconfirmed"),
        (AFTER_A_TOKEN, unknown, "unconfirmed"),
        (AFTER_A_TOKEN, THANKS, "submitted"),
        (BY_FETCH, THANKS, "submitted"),
    ] {
        let what = format!("{sends} {says}");
        let form = rillet_by_hand(NAME, &what, ON_RETURN);
        let (employer, id) = application_on(&app, form, "").await?;
        app.start(&id).await?;
        let page = app.given_away(&id, Value::is_object).await?;
        app.types_beside(&page, ENTER).await?;
        app.goes_to("sending", "browser.hand_back", json!({ "page": page }))
            .await?;
        let form = app.ended(&id).await?;
        let run = &form["runs"][0];
        let ended = (&run["status"], asked_for(&employer, "/application"));
        assert_eq!(ended, (&json!(status), 1), "{what}: {run:#}");
        may_be_out(&app, &id, run, &what).await;
    }
    let clicks = |db: &Connection| {
        Ok(db.query_row("SELECT sum(clicks) FROM apply_runs", [], |row| row.get(0))?)
    };
    let clicks: u32 = app.ctx.store.read(clicks).await?;
    assert_eq!(clicks, 0, "the app pressed Submit");
    app.closed().await
}

/// The form comes back with the phone marked as wrong, and the server took it or refused it. Chrome loads a new page
/// for 1 of them. Then the candidate takes the page again, types 1 key and hands it back.
#[tokio::test]
async fn r9_5_a_form_that_comes_back_with_an_error_waits_for_the_press_of_the_candidate() -> Outcome
{
    let app = App::ready().await?;
    let marks_on_load = format!(
        "{ON_RETURN} if (location.pathname === '/application') setTimeout(() => {{ {MARKS_THE_PHONE} }});"
    );
    for (field, hears, sends, says, forms) in [
        (SUBMIT, "", BY_FETCH, MARKS_THE_PHONE, 1),
        (NAME, ON_RETURN, BY_FETCH, MARKS_THE_PHONE, 1),
        (NAME, ON_RETURN, REFUSED, MARKS_THE_PHONE, 0),
        (NAME, &marks_on_load, BY_CHROME, "", 1),
    ] {
        let what = format!("{field} {sends} {says}");
        let form = rillet_by_hand(field, &format!("{sends} {says}"), hears);
        let (employer, id) = application_on(&app, form, "").await?;
        app.start(&id).await?;
        let page = app.given_away(&id, Value::is_object).await?;
        app.types_beside(&page, ENTER).await?;
        let back = json!({ "page": page });
        app.goes_to("yours", "browser.hand_back", back.clone())
            .await?;
        assert_eq!(asked_for(&employer, "/application"), forms, "{what}");
        app.call("browser.take_control", back.clone()).await?;
        let is_taken_twice = |steps: &Value| {
            let steps = said_of(steps).into_iter();
            steps.filter(|(kind, _)| *kind == "taken").count() == 2
        };
        let steps = listed(&app, &id, is_taken_twice).await?;
        let last = said_of(&steps).last().copied();
        assert_eq!(last, Some(("taken", "waiting")), "{what}");
        app.types_beside(&page, ("k", "KeyK", 75)).await?;
        app.goes_to("yours", "browser.hand_back", back).await?;
        let form = app.stopped(&id).await?;
        let run = &form["runs"][0];
        let ended = (&run["status"], asked_for(&employer, "/application"));
        assert_eq!(ended, (&json!("unconfirmed"), forms), "{what}: {run:#}");
        may_be_out(&app, &id, run, &what).await;
    }
    app.closed().await
}

/// The page marks the phone at the first press, and thanks at the second. Once its server says by itself that it has
/// the form, while the app waits.
#[tokio::test]
async fn r9_5_the_candidates_next_press_or_the_page_itself_ends_the_wait() -> Outcome {
    let app = App::ready().await?;
    let sends = format!(
        "if (globalThis.isMarked) {{ {BY_FETCH} {THANKS} return; }} globalThis.isMarked = true; {BY_FETCH} {MARKS_THE_PHONE}
  setInterval(async () => {{ if (await (await fetch('/news')).text() === 'thanks') {{ {THANKS} }} }}, 200);"
    );
    for (presses, forms) in [(true, 2), (false, 1)] {
        let form = rillet_by_hand(SUBMIT, &sends, "");
        let (employer, id) = application_on(&app, form, "").await?;
        app.start(&id).await?;
        let page = app.given_away(&id, Value::is_object).await?;
        app.types_beside(&page, ENTER).await?;
        let back = json!({ "page": page });
        app.goes_to("yours", "browser.hand_back", back.clone())
            .await?;
        if presses {
            app.call("browser.take_control", back.clone()).await?;
            app.types_beside(&page, ENTER).await?;
            app.call("browser.hand_back", back).await?;
        } else {
            employer.script(Reply::new(200, &PAGE).chunk("thanks"));
        }
        let form = app.ended(&id).await?;
        let run = &form["runs"][0];
        let ended = (&run["status"], asked_for(&employer, "/application"));
        assert_eq!(ended, (&json!("submitted"), forms), "{presses}: {run:#}");
    }
    app.closed().await
}

/// The app pressed Submit, and the page shows a CAPTCHA that it hides or takes away at the first key. Then it marks the
/// phone. The key goes to a field of the form or to the CAPTCHA, whose frame holds fields too.
#[tokio::test]
async fn r9_5_a_solved_captcha_is_no_press_and_return_after_it_is_one() -> Outcome {
    let app = App::ready().await?;
    let sends = format!(
        "if (globalThis.isSolved) {{ await fetch('/pressed'); {THANKS} return; }} {SHOWS_A_CAPTCHA}
  puzzle.hidden = true;
  puzzle.onload = () => {{ puzzle.contentWindow.addEventListener('keydown', solves); puzzle.hidden = false; }};"
    );
    for (field, key, ends, pressed) in [
        (NAME, ("k", "KeyK", 75), "puzzle.remove()", 2),
        (PUZZLE, ENTER, "puzzle.hidden = true", 2),
        (NAME, ENTER, "puzzle.hidden = true", 1),
    ] {
        let solves = format!(
            r#"const solves = () => {{
  const puzzle = document.querySelector("{PUZZLE}");
  if (!puzzle || globalThis.isSolved) return;
  globalThis.isSolved = true;
  {ends};
  {MARKS_THE_PHONE}
}};
addEventListener("keydown", solves);"#
        );
        let form = rillet_by_hand(field, &sends, &solves);
        let (employer, id) = application_on(&app, form, "").await?;
        app.start(&id).await?;
        app.at_the_captcha().await?;
        let live = app.call("browser.pages", json!({})).await?;
        let page = json!({ "page": live["pages"][0]["id"] });
        app.call("browser.take_control", page.clone()).await?;
        app.types_beside(&page["page"], key).await?;
        let form = if pressed == 1 {
            app.goes_to("yours", "browser.hand_back", page).await?;
            app.stopped(&id).await?
        } else {
            app.call("browser.hand_back", page).await?;
            app.ended(&id).await?
        };
        let status = if pressed == 1 {
            "unconfirmed"
        } else {
            "submitted"
        };
        let run = &form["runs"][0];
        let presses = asked_for(&employer, "/pressed");
        assert_eq!(
            (&run["status"], presses),
            (&json!(status), pressed),
            "{run:#}"
        );
    }
    app.closed().await
}

/// Ashby's page saves each field as the candidate changes it: the lab's logs of 2026-11-04 hold 120 such requests.
/// Return in a field does nothing on this page, and the app can't tell that.
#[tokio::test]
async fn r9_5_a_form_that_the_candidate_corrected_goes_out_unless_they_pressed_return() -> Outcome {
    let app = App::ready().await?;
    let saves = r#"addEventListener("input", (event) => post("/value", event.target.value));"#;
    for (presses_return, status, forms) in [(false, "submitted", 1), (true, "unconfirmed", 0)] {
        let form = rillet_by_hand(NAME, &format!("{BY_FETCH} {THANKS}"), saves);
        let (employer, id) = application_on(&app, form, "").await?;
        app.start(&id).await?;
        let has_typed = |answers: &Value| answers["filled"].as_u64() > Some(0);
        let page = app.given_away(&id, has_typed).await?;
        let before = asked_for(&employer, "/value");
        assert!(before > 0, "the page saved nothing that the app typed");
        app.types_beside(&page, ("k", "KeyK", 75)).await?;
        let is_saved = async {
            while asked_for(&employer, "/value") == before {
                app.call("apply.get", json!({ "id": id })).await?;
            }
            Ok(())
        };
        app.soon(false, is_saved).await?;
        if presses_return {
            app.types_beside(&page, ENTER).await?;
        }
        app.call("browser.hand_back", json!({ "page": page }))
            .await?;
        let form = app.ended(&id).await?;
        let run = &form["runs"][0];
        let ended = (&run["status"], asked_for(&employer, "/application"));
        assert_eq!(
            ended,
            (&json!(status), forms),
            "Return: {presses_return}, {run:#}"
        );
    }
    app.closed().await
}

/// The page asks for the code that its site mailed, in 8 boxes as Greenhouse's page does. The next press sends the
/// form with the code.
const ASKS_FOR_A_CODE: &str = r#"globalThis.hasCode = true;
  const box = '<input aria-label="Security code" maxlength="1" type="text" required>';
  document.querySelector(".ashby-application-form-submit-button").insertAdjacentHTML("beforebegin", `<fieldset><legend>Security code</legend>${box.repeat(8)}</fieldset>`);"#;

/// A press that does what `sends` says and then asks for a code. The next one sends the form with the code.
fn with_a_code(sends: &str) -> String {
    format!(
        r#"if (globalThis.hasCode) {{ await post("/with-code", "the form"); {THANKS} return; }} {sends} {ASKS_FOR_A_CODE}"#
    )
}

/// Starts the run and waits for its question. The candidate types the code, or nobody does.
async fn at_the_code(app: &App, id: &Value, types: bool) -> Outcome<Value> {
    app.start(id).await?;
    let is_over = |form: &Value| !form["code"].is_null() || form["going"].is_null();
    let form = app.recorded(id, is_over).await?;
    assert!(
        !form["code"].is_null(),
        "the run asks for no code: {form:#}"
    );
    if types {
        let code = json!({ "id": id, "code": "hQ7rTz2M" });
        app.call("apply.code", code).await?;
    } else {
        app.seam.run(CODE_TYPED);
    }
    Ok(app.ended(id).await?["runs"][0].clone())
}

/// Each page takes the last character of the code as the press. The button of the second is off until then.
#[tokio::test]
async fn r9_17_a_pause_holds_a_mailed_code_until_the_candidate_hands_back() -> Outcome {
    let app = App::ready().await?;
    let turns_off = format!(r#"{REFUSED} document.querySelector("{SUBMIT}").disabled = true;"#);
    for asks in [REFUSED, &turns_off] {
        let form = rillet_by_hand(NAME, &with_a_code(asks), AT_THE_LAST);
        let (employer, id) = application_on(&app, form, "").await?;
        app.start(&id).await?;
        let is_over = |form: &Value| !form["code"].is_null() || form["going"].is_null();
        let form = app.recorded(&id, is_over).await?;
        assert!(!form["code"].is_null(), "{asks}: {form:#}");
        let live = app.call("browser.pages", json!({})).await?;
        let page = live["pages"][0]["id"].clone();
        app.pauses(&id).await?;
        app.call("apply.code", json!({ "id": id, "code": "hQ7rTz2M" }))
            .await?;
        app.reaches_the_pause(&page).await?;
        wants(&app, &id, json!("look")).await?;
        assert_eq!(asked_for(&employer, "/with-code"), 0, "{asks}");

        app.call("browser.hand_back", json!({ "page": page }))
            .await?;
        let run = app.ended(&id).await?["runs"][0].clone();
        assert_eq!(run["status"], "submitted", "{asks}: {run:#}");
        assert_eq!(asked_for(&employer, "/with-code"), 1, "{asks}");
    }
    app.closed().await
}

const UNHEARD: &str = r#"await fetch("/application");"#;
const REFUSED: &str = r#"await post("/refused", "the form");"#;

#[tokio::test]
async fn r11_16_a_form_whose_code_nobody_types_can_start_again() -> Outcome {
    let app = App::ready().await?;
    for sends in [BY_FETCH, REFUSED] {
        let form = rillet_by_hand(NAME, &with_a_code(sends), "");
        let (employer, id) = application_on(&app, form, "").await?;
        let run = at_the_code(&app, &id, false).await?;
        let ended = [&run["status"], &run["code"], &run["submitted_at"]];
        let blocked = [json!("blocked"), json!("email_code_needed"), Value::Null];
        assert_eq!(ended, blocked.each_ref(), "{sends}: {run:#}");
        let again = at_the_code(&app, &id, true).await?;
        assert_eq!(again["status"], "submitted", "{sends}: {again:#}");
        assert_eq!(asked_for(&employer, "/with-code"), 1, "{sends}");
    }
    app.closed().await
}

const MARKS_THE_NAME: &str = r#"const name = document.getElementById("_systemfield_name");
  name.ariaInvalid = "true";
  name.insertAdjacentHTML("afterend", '<p role="alert">Please enter your name</p>');"#;
const FAILED: &str = r#"await post("/application/failed", "the form");"#;
const TIMED_OUT: &str = r#"await post("/application/timed-out", "the form");"#;
const LOST: &str = r#"await post("/application/lost", "the form").catch(String);"#;

/// The server may have the form, and the page blames the phone. The app knows another way to write a phone, so it could
/// put the form right and press again.
#[tokio::test]
async fn r11_16_a_form_that_a_broken_server_may_have_gets_no_second_press_in_its_run() -> Outcome {
    let app = App::ready().await?;
    for sends in [FAILED, TIMED_OUT, LOST] {
        let form = rillet_by_hand(NAME, &format!("{sends} {MARKS_THE_PHONE}"), "");
        let (employer, id) = application_on(&app, form, "").await?;
        let form = app.applied(&id).await?;
        let run = &form["runs"][0];
        let ended = (&run["status"], forms_at(&employer));
        assert_eq!(ended, (&json!("unconfirmed"), 1), "{sends}: {run:#}");
    }
    app.closed().await
}

/// The page blames the name, which the app can write in no other way. An answer of the candidate starts the next run
/// of a form that waits for it.
#[tokio::test]
async fn r11_16_an_answer_of_the_candidate_does_not_send_a_form_that_may_be_out() -> Outcome {
    let app = App::ready().await?;
    for sends in [FAILED, TIMED_OUT, LOST] {
        let form = rillet_by_hand(NAME, &format!("{sends} {MARKS_THE_NAME}"), "");
        let (employer, id) = application_on(&app, form, "").await?;
        app.applied(&id).await?;
        app.candidate_says(&[], "Asha Verma").await?;
        let form = app.ended(&id).await?;
        assert_eq!(forms_at(&employer), 1, "{sends}: {:#}", form["runs"]);
        assert_eq!(stands(&app, &id).await?, "unconfirmed", "{sends}");
    }
    app.closed().await
}

/// How many forms the server got, with a mailed code or without one.
fn forms_at(employer: &FakeLlm) -> usize {
    asked_for(employer, "/application") + asked_for(employer, "/with-code")
}

/// What the card says of the form.
async fn stands(app: &App, id: &Value) -> Outcome<Value> {
    let application = app.call("applications.get", json!({ "id": id })).await?;
    Ok(application["card"]["form"].clone())
}

/// The end of a run. The candidate types the mailed code if the run asks for one.
async fn finished(app: &App, id: &Value) -> Outcome<Value> {
    app.start(id).await?;
    let is_over = |form: &Value| !form["code"].is_null() || form["going"].is_null();
    if !app.recorded(id, is_over).await?["code"].is_null() {
        let code = json!({ "id": id, "code": "hQ7rTz2M" });
        app.call("apply.code", code).await?;
    }
    Ok(app.ended(id).await?["runs"][0].clone())
}

/// A worker of the page sends the form and gets 500.
const BY_WORKER: &str = r#"const sends = 'onmessage = async ({ data }) => { await fetch(data, { method: "POST", body: "the form" }); postMessage(1); }';
  const worker = new Worker(URL.createObjectURL(new Blob([sends])));
  await new Promise((done) => {
    worker.onmessage = done;
    worker.postMessage(`${location.origin}/application/failed`);
  });"#;

/// A service worker sends the form for the page. It gets 500 and tells the page 422.
const SERVICE_WORKER: &str = r#"onactivate = (event) => event.waitUntil(clients.claim());
const sends = async () => {
  await fetch("/application/failed", { method: "POST", body: "the form" });
  return new Response("", { status: 422 });
};
onfetch = (event) => { if (event.request.url.endsWith("/application/refused")) event.respondWith(sends()); };"#;
const HAS_A_SERVICE_WORKER: &str = r#"navigator.serviceWorker.register("/service-worker");"#;
const BY_SERVICE_WORKER: &str = r#"await navigator.serviceWorker.ready;
  await post("/application/refused", "the form");"#;

/// What the page does at the first press, and how many forms the server has at the end. The second press always sends
/// the form and gets thanks.
#[tokio::test]
async fn r11_16_only_a_proof_that_the_form_did_not_go_out_gives_the_app_a_second_press() -> Outcome
{
    let app = App::ready().await?;
    let marks = MARKS_THE_PHONE;
    let refused = r#"await post("/application/refused", "the form");"#;
    let cut = r#"await (await post("/application/cut", "the form")).text().catch(String);"#;
    let never = r#"post("/application/never", "the form");"#;
    let moved = r#"await post("/application/moved", "the form");"#;
    let later = r#"await post("/application/later", "the form");"#;
    let in_a_tab = BY_CHROME.replace(
        "/application\"",
        "/application/failed\", target: \"_blank\"",
    );
    let one_failed = format!(r#"await post("/value", "Asha Verma"); {FAILED}"#);
    let stood = format!("{marks} const old = () => document.querySelector('p[role=alert]');");
    let again = "old().replaceWith(old().cloneNode(true));";
    let under_a_new_heading = format!("{NEW_HEADING} {again}");
    for (sends, says, starts, status, forms, what) in [
        (FAILED, marks, "", "unconfirmed", 1, "500"),
        (TIMED_OUT, marks, "", "unconfirmed", 1, "504"),
        (
            LOST,
            marks,
            "",
            "unconfirmed",
            1,
            "the connection broke off",
        ),
        (cut, marks, "", "unconfirmed", 1, "200 that broke off"),
        (never, marks, "", "unconfirmed", 1, "no answer"),
        (&one_failed, marks, "", "unconfirmed", 1, "200 and 500"),
        (moved, marks, "", "unconfirmed", 1, "302 to a page with 404"),
        (later, marks, "", "unconfirmed", 1, "429"),
        (BY_WORKER, marks, "", "unconfirmed", 1, "500 to a worker"),
        (
            BY_SERVICE_WORKER,
            marks,
            HAS_A_SERVICE_WORKER,
            "unconfirmed",
            1,
            "500 to a service worker",
        ),
        (&in_a_tab, marks, "", "unconfirmed", 1, "500 in a new tab"),
        (
            BY_FETCH,
            "",
            "",
            "unconfirmed",
            1,
            "200 and a page that says nothing",
        ),
        (
            BY_FETCH,
            "",
            &stood,
            "unconfirmed",
            1,
            "200 and an old error",
        ),
        (
            BY_FETCH,
            again,
            &stood,
            "unconfirmed",
            1,
            "200 and an old error in a new place",
        ),
        (
            BY_FETCH,
            &under_a_new_heading,
            &stood,
            "unconfirmed",
            1,
            "200 and an old error under a new heading",
        ),
        (
            "",
            again,
            &stood,
            "unconfirmed",
            0,
            "no request and an old error in a new place",
        ),
        (
            FAILED,
            ASKS_FOR_A_CODE,
            "",
            "unconfirmed",
            1,
            "500 and a code page",
        ),
        (
            UNHEARD,
            ASKS_FOR_A_CODE,
            "",
            "unconfirmed",
            1,
            "a code page after no request that the app heard",
        ),
        (BY_FETCH, marks, "", "submitted", 2, "200 and a new error"),
        (refused, marks, "", "submitted", 2, "422"),
        ("", marks, "", "submitted", 1, "no request and a new error"),
        (
            BY_FETCH,
            ASKS_FOR_A_CODE,
            "",
            "submitted",
            2,
            "200 and a code page",
        ),
        (
            REFUSED,
            ASKS_FOR_A_CODE,
            "",
            "submitted",
            1,
            "428 and a code page",
        ),
    ] {
        let press = format!(
            r#"if (globalThis.isPressed) {{ await post("/with-code", "the form"); {THANKS} return; }}
  globalThis.isPressed = true; {sends} {says}"#
        );
        let (employer, id) = application_on(&app, rillet_by_hand(NAME, &press, starts), "").await?;
        let run = finished(&app, &id).await?;
        let ended = (&run["status"], forms_at(&employer));
        assert_eq!(ended, (&json!(status), forms), "{what}: {run:#}");
    }
    app.closed().await
}

/// No recording has a form whose last button says "Continue". So a script of ours names the button of Rillet's form so,
/// and takes the phone away when it shows the next page.
const CONTINUES: &str = r#"document.querySelector(".ashby-application-form-submit-button span").textContent = "Continue";"#;
const NEW_HEADING: &str = r#"document.getElementById("form").insertAdjacentHTML("afterbegin", "<h2>We have your details</h2>");"#;
const MORE: &str = r#"document.querySelector("input[type=tel]").parentElement.insertAdjacentHTML("afterend",
  '<div><label for="more">How was this form?</label><input id="more"></div>');"#;
const NEXT_PAGE: &str = r#"document.querySelector("input[type=tel]").parentElement.remove();
  document.querySelector(".ashby-application-form-submit-button span").textContent = "Submit Application";"#;

/// What the page does at the first press of "Continue", and how many forms the server has at the end. A second press
/// shows the next page, and the press there sends the form and gets thanks.
#[tokio::test]
async fn r11_16_a_last_continue_that_may_have_sent_the_form_is_pressed_once() -> Outcome {
    let app = App::ready().await?;
    let leaves = r#"document.getElementById("form").innerHTML = "<p>We have your details.</p>";"#;
    let adds = r#"document.body.insertAdjacentHTML("beforeend", "<p>We have your details.</p>");"#;
    let refused = r#"await post("/application/refused", "the form");"#;
    let slow = r#"const sent = post("/slow", "the form");
  document.body.insertAdjacentHTML("beforeend", "<p>Saving your answers.</p>"); await sent;"#;
    let (marks, next) = (MARKS_THE_PHONE, NEXT_PAGE);
    for (sends, says, status, forms, what) in [
        (BY_FETCH, "", "unconfirmed", 1, "200 and the same page"),
        (BY_FETCH, adds, "unconfirmed", 1, "200 and other words"),
        (BY_FETCH, leaves, "unconfirmed", 1, "200 and no form"),
        (
            BY_FETCH,
            NEW_HEADING,
            "unconfirmed",
            1,
            "200 and a new heading over the same fields",
        ),
        (BY_FETCH, MORE, "unconfirmed", 1, "200 and 1 more field"),
        (FAILED, MORE, "unconfirmed", 1, "500 and 1 more field"),
        (FAILED, marks, "unconfirmed", 1, "500 and a new error"),
        (LOST, "", "unconfirmed", 1, "the connection broke off"),
        (BY_FETCH, next, "submitted", 2, "200 and the next page"),
        (FAILED, next, "submitted", 2, "500 and the next page"),
        (
            slow,
            next,
            "submitted",
            1,
            "a slow answer and the next page",
        ),
        (refused, marks, "submitted", 2, "422 and a new error"),
        ("", marks, "submitted", 1, "no request and a new error"),
        ("", "", "submitted", 1, "no request and the same page"),
    ] {
        let press = format!(
            r#"const button = document.querySelector(".ashby-application-form-submit-button");
  if (button.textContent !== "Continue") {{ await post("/with-code", "the form"); {THANKS} return; }}
  if (globalThis.isPressed) {{ {NEXT_PAGE} return; }}
  globalThis.isPressed = true; {sends} {says}"#
        );
        let form = rillet_by_hand(NAME, &press, CONTINUES);
        let (employer, id) = application_on(&app, form, "").await?;
        let run = app.applied(&id).await?["runs"][0].clone();
        let ended = (&run["status"], forms_at(&employer));
        assert_eq!(ended, (&json!(status), forms), "{what}: {run:#}");
        let again = app.call("apply.start", json!({ "id": id })).await;
        let again = again.map_err(|error| error.code()).err();
        assert_eq!(again, Some(ErrorCode::AlreadySent), "{what}");
    }
    app.closed().await
}

/// Chrome holds back what "Continue" sends, so the form of a test run is never out.
#[tokio::test]
async fn r11_46_a_test_run_goes_on_after_a_continue_that_sent_nothing() -> Outcome {
    let app = App::ready().await?;
    app.stops_before_submit(true).await?;
    let press = format!(
        r#"if (globalThis.isPressed) {{ {NEXT_PAGE} return; }}
  globalThis.isPressed = true; await post("/application", "the form").catch(String); {MARKS_THE_PHONE}"#
    );
    let form = rillet_by_hand(NAME, &press, CONTINUES);
    let (employer, id) = application_on(&app, form, "").await?;
    let run = app.applied(&id).await?["runs"][0].clone();
    let ended = [&run["status"], &run["code"], &run["submitted_at"]];
    let wanted = [json!("failed"), json!("stopped_before_submit"), Value::Null];
    assert_eq!(ended, wanted.each_ref(), "{run:#}");
    assert_eq!(forms_at(&employer), 0);
    app.closed().await
}

/// What ends a run while the server has the form and has not answered yet.
#[derive(Clone, Copy, Debug)]
enum Cut {
    Stop,
    Move,
    Quit,
}

/// The app's press on a last "Continue", or the last character of the code that it types, sends the form.
#[tokio::test]
async fn r11_16_a_run_that_is_cut_off_after_another_press_of_the_app_sends_no_second_form()
-> Outcome {
    let mut app = App::ready().await?;
    let never = r#"await post("/application/never", "the form");"#;
    let asks = format!("if (globalThis.hasCode) {{ {never} return; }} {REFUSED} {ASKS_FOR_A_CODE}");
    for (press, hears, has_code) in [(never, CONTINUES, false), (&*asks, AT_THE_LAST, true)] {
        for cut in [Cut::Stop, Cut::Move, Cut::Quit] {
            let what = format!("{cut:?}, {has_code}");
            let (employer, id) =
                application_on(&app, rillet_by_hand(NAME, press, hears), "").await?;
            app.start(&id).await?;
            if has_code {
                app.recorded(&id, |form| !form["code"].is_null()).await?;
                let code = json!({ "id": id, "code": "hQ7rTz2M" });
                app.call("apply.code", code).await?;
            }
            app.sends_to(&employer, &id).await?;
            let to = |stage: &str| json!({ "id": id, "stage": stage });
            let form = match cut {
                Cut::Stop => app.stopped(&id).await?,
                Cut::Move => {
                    let moved = to("interviewing");
                    let form = app.ends_by(&id, "applications.move", moved).await?;
                    app.call("applications.move", to("queued")).await?;
                    form
                }
                Cut::Quit => {
                    app = app.restarted().await?;
                    app.ended(&id).await?
                }
            };
            let run = &form["runs"][0];
            assert_eq!(run["status"], "unconfirmed", "{what}: {run:#}");
            may_be_out(&app, &id, run, &what).await;
            assert_eq!(forms_at(&employer), 1, "{what}");
        }
    }
    app.closed().await
}

/// The candidate takes the page while the app waits for what its "Continue" did. Nobody pressed Submit since.
#[tokio::test]
async fn r11_16_a_last_continue_stays_the_last_when_the_candidate_takes_the_page() -> Outcome {
    let app = App::ready().await?;
    let form = rillet_by_hand(NAME, BY_FETCH, CONTINUES);
    let (employer, id) = application_on(&app, form, "").await?;
    app.start(&id).await?;
    app.sends_to(&employer, &id).await?;
    let page = app.given_away(&id, Value::is_object).await?;
    app.goes_to("yours", "browser.hand_back", json!({ "page": page }))
        .await?;
    let run = app.stopped(&id).await?["runs"][0].clone();
    let ended = (&run["status"], forms_at(&employer));
    assert_eq!(ended, (&json!("unconfirmed"), 1), "{run:#}");
    app.closed().await
}

/// The candidate's Return sent the form, and the page marks the phone. The app puts the phone right and leaves
/// "Continue" to them.
#[tokio::test]
async fn r11_16_a_last_continue_after_the_press_of_the_candidate_is_theirs() -> Outcome {
    let app = App::ready().await?;
    let sends = format!("{BY_FETCH} {MARKS_THE_PHONE}");
    let hears = format!("{CONTINUES} {ON_RETURN}");
    let form = rillet_by_hand(NAME, &sends, &hears);
    let (employer, id) = application_on(&app, form, "").await?;
    app.start(&id).await?;
    let page = app.given_away(&id, Value::is_object).await?;
    app.types_beside(&page, ENTER).await?;
    app.sends_to(&employer, &id).await?;
    app.goes_to("yours", "browser.hand_back", json!({ "page": page }))
        .await?;
    assert_eq!(forms_at(&employer), 1);
    app.stopped(&id).await?;
    app.closed().await
}

/// The candidate takes the page and looks at it, and once clicks beside the form, which sends nothing.
#[tokio::test]
async fn r9_5_a_candidate_who_only_looked_can_still_send_the_form() -> Outcome {
    let app = App::ready().await?;
    let sends = format!("{BY_FETCH} {THANKS}");
    let form = || rillet_by_hand(NAME, &sends, "");
    for (breaks, clicks) in [
        (Breaks::Cancel, false),
        (Breaks::Cancel, true),
        (Breaks::Page, false),
        (Breaks::Chrome, false),
    ] {
        let (employer, id) = application_on(&app, form(), "").await?;
        app.start(&id).await?;
        let page = app.given_away(&id, Value::is_object).await?;
        if clicks {
            app.clicks_at(&page, 0.002, 0.5).await?;
        }
        let ended = match breaks {
            Breaks::Cancel => app.stopped(&id).await?,
            Breaks::Page | Breaks::Chrome => {
                kill(app.folder.path(), breaks)?;
                app.ended(&id).await?
            }
        };
        let run = &ended["runs"][0];
        let status = match breaks {
            Breaks::Cancel => "cancelled",
            Breaks::Page | Breaks::Chrome => "failed",
        };
        assert_eq!(run["status"], status, "{breaks:?}: {run:#}");
        assert_eq!(run["submitted_at"], Value::Null, "{breaks:?}");
        let sent = app.applied(&id).await?;
        assert_eq!(sent["runs"][0]["status"], "submitted", "{breaks:?}");
        assert_eq!(forms_at(&employer), 1, "{breaks:?}");
    }

    let (employer, id) = application_on(&app, form(), "").await?;
    app.start(&id).await?;
    app.given_away(&id, Value::is_object).await?;
    let app = app.restarted().await?;
    let sent = app.ended(&id).await?;
    let runs = [0, 1].map(|at| sent["runs"][at]["status"].clone());
    assert_eq!(runs, ["submitted", "interrupted"], "{sent:#}");
    assert_eq!(forms_at(&employer), 1);
    app.closed().await
}

/// A form may be out after the app's own press, after a press of the candidate, or because the app ended before the
/// server answered. Then each way in which a form starts again leads to nothing, until the candidate says that the
/// employer does not have it.
#[tokio::test]
async fn r11_16_no_way_sends_a_form_again_that_may_be_out() -> Outcome {
    let app = App::ready().await?;
    let failed = format!("{FAILED} {MARKS_THE_NAME}");
    let (by_the_app, first) = application_on(&app, rillet_by_hand(NAME, &failed, ""), "").await?;
    app.applied(&first).await?;

    let by_hand = rillet_by_hand(SUBMIT, &failed, "");
    let (by_the_candidate, second) = application_on(&app, by_hand, "").await?;
    app.start(&second).await?;
    let page = app.given_away(&second, Value::is_object).await?;
    app.types_beside(&page, ENTER).await?;
    app.goes_to("yours", "browser.hand_back", json!({ "page": page }))
        .await?;
    app.stopped(&second).await?;

    let never = r#"await post("/application/never", "the form");"#;
    let (cut_off, third) = application_on(&app, rillet_by_hand(NAME, never, ""), "").await?;
    app.start(&third).await?;
    app.sends_to(&cut_off, &third).await?;
    let all = [
        (&by_the_app, &first),
        (&by_the_candidate, &second),
        (&cut_off, &third),
    ];

    let app = app.restarted().await?;
    app.candidate_says(&[], "Asha Verma").await?;
    for (employer, id) in all {
        app.ended(id).await?;
        let start = json!({ "id": id });
        let by_the_user = app.call("apply.start", start.clone()).await;
        let by_casey = call(ACTIONS, casey(&app), "apply.start", start).await;
        for started in [by_the_user, by_casey] {
            let refused = started.map_err(|error| error.code()).err();
            assert_eq!(refused, Some(ErrorCode::AlreadySent));
        }
        let list = app
            .call("operations.list", json!({ "kind": "apply" }))
            .await?;
        let runs = list["operations"].as_array().into_iter().flatten();
        let run = runs.into_iter().find(|run| run["application_id"] == *id);
        let run = json!({ "id": run.ok_or("no operation")?["id"] });
        assert!(app.call("operations.retry", run).await.is_err());
        let form = app.ended(id).await?;
        assert_eq!(forms_at(employer), 1, "{:#}", form["runs"]);
        assert_eq!(stands(&app, id).await?, "unconfirmed");
    }

    let form = app.call("apply.get", json!({ "id": first })).await?;
    let word = json!({ "run_id": form["runs"][0]["id"], "sent": false });
    app.call("apply.settle", word).await?;
    assert_eq!(stands(&app, &first).await?, "not_sent");
    app.applied(&first).await?;
    assert_eq!(forms_at(&by_the_app), 2, "their word gives the form back");
    app.closed().await
}

/// What the candidate does on a page that sends the form by its own script, where no rule for a press knows it.
enum Act {
    Keys(&'static str, (&'static str, &'static str, u8)),
    /// A click on a part that stands over the top of the page.
    Click,
}

/// The button, the list or the hint that the page has beside Rillet's own fields.
const OVER_THE_TOP: &str = "position:fixed;left:50%;top:40px;width:300px;height:60px;z-index:9";

/// The page sends the form and shows nothing. The app hears that it sent data to a new address, so it leaves the press
/// to the candidate.
#[tokio::test]
async fn r11_16_a_form_that_went_out_by_no_press_that_the_app_knows_gets_no_press_of_the_app()
-> Outcome {
    let app = App::ready().await?;
    let adds = |html: &str| {
        format!(r#"document.getElementById("form").insertAdjacentHTML("afterbegin", `{html}`);"#)
    };
    let list = r#"<ul id="offices" role="listbox"><li role="option">Pune</li></ul>"#;
    let select = r#"<select id="shift" aria-label="Shift"><option>Day</option></select>"#;
    let city = format!(
        r#"<input id="office" aria-label="Office" role="combobox" aria-expanded="true" aria-controls="offices">{list}"#
    );
    let hinted = r#"<div class="dropdown-field"><input id="team" aria-label="Team"><div class="menu-hint"><span>Any team</span></div></div>"#;
    let button = format!(
        r#"<button type="button" style="{OVER_THE_TOP}" onclick="sends()">Yes, send it now please</button>"#
    );
    let span =
        format!(r#"<span style="{OVER_THE_TOP}" onclick="sends()">Submit application</span>"#);
    for (html, hears, act) in [
        (select, ON_RETURN, Act::Keys("#shift", ENTER)),
        (list, ON_RETURN, Act::Keys(NAME, ENTER)),
        (&city, ON_RETURN, Act::Keys("#office", ENTER)),
        (hinted, ON_RETURN, Act::Keys("#team", ENTER)),
        (&button, "", Act::Click),
        (&span, "", Act::Click),
    ] {
        let field = match act {
            Act::Keys(field, _) => field,
            Act::Click => NAME,
        };
        let form = rillet_by_hand(field, BY_FETCH, &format!("{} {hears}", adds(html)));
        let (employer, id) = application_on(&app, form, "").await?;
        app.start(&id).await?;
        let page = app.given_away(&id, Value::is_object).await?;
        match act {
            Act::Keys(_, key) => app.types_beside(&page, key).await?,
            Act::Click => app.clicks_at(&page, 0.55, 0.1).await?,
        };
        app.goes_to("yours", "browser.hand_back", json!({ "page": page }))
            .await?;
        let run = app.stopped(&id).await?["runs"][0].clone();
        let ended = (&run["status"], forms_at(&employer));
        assert_eq!(ended, (&json!("unconfirmed"), 1), "{html}: {run:#}");
        may_be_out(&app, &id, &run, html).await;
    }
    app.closed().await
}

/// The page takes the last character of the mailed code as the press.
const AT_THE_LAST: &str = r#"addEventListener("input", () => {
  const all = [...document.querySelectorAll("[aria-label='Security code']")];
  if (all.length && all.every((one) => one.value)) sends();
});"#;

#[tokio::test]
async fn r11_16_a_code_page_that_sends_the_form_itself_gets_no_press_of_the_app() -> Outcome {
    let app = App::ready().await?;
    for (says, status) in [(THANKS, "submitted"), ("", "unconfirmed")] {
        let press = format!(
            r#"if (globalThis.hasCode) {{ await post("/with-code", "the form"); {says} return; }} {REFUSED} {ASKS_FOR_A_CODE}"#
        );
        let form = rillet_by_hand(NAME, &press, AT_THE_LAST);
        let (employer, id) = application_on(&app, form, "").await?;
        app.start(&id).await?;
        app.recorded(&id, |form| !form["code"].is_null()).await?;
        let code = json!({ "id": id, "code": "hQ7rTz2M" });
        let form = if says.is_empty() {
            app.goes_to("yours", "apply.code", code).await?;
            app.stopped(&id).await?
        } else {
            app.call("apply.code", code).await?;
            app.ended(&id).await?
        };
        let run = &form["runs"][0];
        let ended = (&run["status"], asked_for(&employer, "/with-code"));
        assert_eq!(ended, (&json!(status), 1), "{says}: {run:#}");
    }
    app.closed().await
}

/// What Ashby's page sends before the form itself, in the lab's logs of 2026-11-04: each field as it changes, the
/// places for what stands in a place field, a file in 3 steps, and the consent to messages.
const OF_ASHBY: [&str; 5] = [
    "ApiSetFormValue",
    "ApiAutocompleteGeoLocation",
    "ApiCreateFileUploadHandle",
    "ApiSetFormValueToFile",
    "ApiSubmitCandidateWhatsAppConsent",
];

/// Once the page used an address while the app filled the form, a request to it tells nothing. One that the
/// candidate is the first to cause leaves the press to them, until they say that the form did not go out.
#[tokio::test]
async fn r11_16_only_a_request_to_a_new_address_says_that_the_form_may_be_out() -> Outcome {
    let app = App::ready().await?;
    let asks = |ops: &[&str]| {
        let ask = |op: &&str| format!(r#"post("/api/non-user-graphql?op={op}", "{{}}");"#);
        ops.iter().map(ask).collect::<String>()
    };
    let has_typed = |answers: &Value| answers["filled"].as_u64() > Some(0);
    let each = OF_ASHBY.iter().map(|op| (Vec::new(), vec![*op]));
    for (first, then) in each.chain([(OF_ASHBY.to_vec(), OF_ASHBY.to_vec())]) {
        let hears = format!(
            r#"addEventListener("input", (event) => {{ if (event.data === "k") {{ {} }} else {{ {} }} }});"#,
            asks(&then),
            asks(&first)
        );
        let form = rillet_by_hand(NAME, &format!("{BY_FETCH} {THANKS}"), &hears);
        let (employer, id) = application_on(&app, form, "").await?;
        app.start(&id).await?;
        let page = app.given_away(&id, has_typed).await?;
        app.types_beside(&page, ("k", "KeyK", 75)).await?;
        let back = json!({ "page": page });
        if first.is_empty() {
            app.goes_to("yours", "browser.hand_back", back).await?;
            assert_eq!(forms_at(&employer), 0, "{then:?}");
            let form = app.call("apply.get", json!({ "id": id })).await?;
            let word = json!({ "run_id": form["runs"][0]["id"], "sent": false });
            app.call("apply.settle", word).await?;
        } else {
            app.call("browser.hand_back", back).await?;
        }
        let run = app.ended(&id).await?["runs"][0].clone();
        let ended = (&run["status"], forms_at(&employer));
        assert_eq!(ended, (&json!("submitted"), 1), "{then:?}: {run:#}");
    }
    app.closed().await
}

/// The page saves what it holds to an address that it used before, and shows its next page at the second press.
#[tokio::test]
async fn r11_16_a_continue_that_saves_a_draft_again_gets_another_press() -> Outcome {
    let app = App::ready().await?;
    let saves = r#"addEventListener("input", (event) => post("/value", event.target.value));"#;
    let press = format!(
        r#"const button = document.querySelector(".ashby-application-form-submit-button");
  if (button.textContent !== "Continue") {{ {BY_FETCH} {THANKS} return; }}
  if (globalThis.isPressed) {{ {NEXT_PAGE} return; }}
  globalThis.isPressed = true; await post("/value", "all");"#
    );
    let form = rillet_by_hand(NAME, &press, &format!("{CONTINUES} {saves}"));
    let (employer, id) = application_on(&app, form, "").await?;
    let run = app.applied(&id).await?["runs"][0].clone();
    let ended = (&run["status"], forms_at(&employer));
    assert_eq!(ended, (&json!("submitted"), 1), "{run:#}");
    app.closed().await
}

/// The page writes the same words in the same place at each press, and takes them away when the phone changes.
#[tokio::test]
async fn r11_16_an_error_that_went_away_and_came_back_is_a_new_one() -> Outcome {
    let app = App::ready().await?;
    let box_ = r#"const phone = document.querySelector("input[type=tel]");
  phone.insertAdjacentHTML("afterend", '<p role="alert"></p>');
  const says = phone.nextElementSibling;
  phone.addEventListener("input", () => { says.textContent = ""; });"#;
    let press =
        r#"await fetch("/pressed"); says.textContent = "Please enter a valid phone number";"#;
    let (employer, id) = application_on(&app, rillet_by_hand(NAME, press, box_), "").await?;
    let form = app.applied(&id).await?;
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"]];
    assert_eq!(ended, ["waiting_for_user", "needs_answer"], "{run:#}");
    assert_eq!(asked_for(&employer, "/pressed"), 2, "{run:#}");
    app.closed().await
}

/// The candidate pressed Submit, so the app types the code and leaves the press of it to them too.
#[tokio::test]
async fn r9_5_a_code_after_the_press_of_the_candidate_gets_no_press_of_the_app() -> Outcome {
    let app = App::ready().await?;
    let form = rillet_by_hand(SUBMIT, &with_a_code(REFUSED), "");
    let (employer, id) = application_on(&app, form, "").await?;
    app.start(&id).await?;
    let page = app.given_away(&id, Value::is_object).await?;
    app.types_beside(&page, ENTER).await?;
    let back = json!({ "page": page });
    app.call("browser.hand_back", back.clone()).await?;
    app.recorded(&id, |form| !form["code"].is_null()).await?;
    let code = json!({ "id": id, "code": "hQ7rTz2M" });
    app.goes_to("yours", "apply.code", code).await?;
    assert_eq!(asked_for(&employer, "/with-code"), 0);
    app.call("browser.take_control", back.clone()).await?;
    app.types_beside(&page, ENTER).await?;
    app.call("browser.hand_back", back).await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    let codes = asked_for(&employer, "/with-code");
    assert_eq!((&run["status"], codes), (&json!("submitted"), 1), "{run:#}");
    app.closed().await
}

/// After the press, Lever's page shows a line of its own that the recording hides.
#[tokio::test]
async fn r11_16_an_unconfirmed_run_keeps_what_the_page_showed_after_the_press() -> Outcome {
    let script = r#"document.getElementById("btn-submit").addEventListener("click", () => {
  document.querySelector(".resume-upload-working").style.display = "block";
});"#;
    let (app, _employer, id) = in_puna_with(script).await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"], &run["detail"]];
    let shows = "the page did not say whether it sent the form: Analyzing resume...";
    assert_eq!(ended, ["unconfirmed", "submit_unconfirmed", shows]);
    assert_eq!(run["screenshots"], 2);
    let folder = Path::new(run["folder"].as_str().ok_or("the run has no folder")?);
    let [before, after] = ["1.png", "2.png"].map(|name| fs::read(folder.join(name)));
    assert_ne!(before?, after?);
    let fills = "SELECT error_detail FROM operations WHERE error_code = 'submit_unconfirmed'";
    let tells = move |db: &Connection| Ok(db.query_row(fills, [], |row| row.get(0))?);
    let told: String = app.ctx.store.read(tells).await?;
    assert_eq!(
        run["id"], told,
        "Casey reads it, so it has none of the page's words"
    );
    app.closed().await
}

#[tokio::test]
async fn r11_33_the_places_that_a_field_offers_are_no_part_of_its_question() -> Outcome {
    let (app, _employer, id) = answering(LEVER, &[], "60000").await?;
    let form = app.ended(&id).await?;
    let asks = &form["runs"][1];
    let ended = [&asks["status"], &asks["code"]];
    assert_eq!(ended, ["waiting_for_user", "needs_answer"], "{asks:#}");
    let mut labels = asks["detail"].as_str().unwrap_or_default().split("; ");
    assert_eq!(labels.next(), Some("Current location"), "{asks:#}");
    let applicant = app.call("applicant.get", json!({})).await?;
    let asked = applicant["questions"].as_array().into_iter().flatten();
    let asked: Vec<_> = asked.filter_map(|one| one["label"].as_str()).collect();
    let mut places = asked.iter().filter(|label| label.contains("location"));
    assert_eq!(places.next(), Some(&"Current location"), "{asked:#?}");
    app.closed().await
}

#[tokio::test]
async fn r11_9_an_option_that_leaves_the_page_when_the_mouse_goes_down_is_picked() -> Outcome {
    let (app, _employer, id) = in_puna().await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"]];
    assert_eq!(ended, ["unconfirmed", "submit_unconfirmed"], "{run:#}");
    let place = answered(&form, "Current location");
    assert_eq!(
        place,
        ["applicant", "Puna, Una, Himachal Pradesh, IND", "filled"]
    );
    app.closed().await
}

/// 3 of the 4 places in the list hold the "Pune" that the app typed, and 1 of them is in Manipur.
#[tokio::test]
async fn r11_9_the_word_that_the_app_typed_is_no_pick_of_its_list() -> Outcome {
    let (app, _employer, id) = in_india(["Pune", "Maharashtra"], STILL_LEVER).await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"], &run["detail"]];
    let unfilled = ["failed", "field_not_filled", "Current location"];
    assert_eq!(ended, unfilled, "{run:#}");
    app.closed().await
}

#[tokio::test]
async fn r11_9_a_place_that_the_list_did_not_take_is_picked_again() -> Outcome {
    let (app, _employer, id) = in_india(["Pune", "Maharashtra"], FAULTY_LEVER).await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"]];
    assert_eq!(ended, ["unconfirmed", "submit_unconfirmed"], "{run:#}");
    let place = answered(&form, "Current location");
    assert_eq!(place, ["applicant", "Pune, Maharashtra, IND", "filled"]);
    app.closed().await
}

/// Lever puts "Race" and all its choices in a `label`, and each choice in a `label` of its own.
#[tokio::test]
async fn r11_5_a_question_in_a_label_around_the_labels_of_its_choices_is_declined() -> Outcome {
    let (app, _employer, id) = in_puna().await?;
    let form = app.ended(&id).await?;
    let race = answered(&form, "Race");
    let declined = ["rule", "Decline to self-identify", "filled"];
    assert_eq!(race, declined, "{:#}", form["answers"]);
    app.closed().await
}

/// Workable draws each choice as a box of its own, and hides the radio of the browser inside that box.
#[tokio::test]
async fn r11_32_a_choice_that_a_form_draws_over_a_hidden_radio_is_1_question() -> Outcome {
    let form = include_str!("../../../fixtures/apply/workable-drawn-radios.html");
    let (app, _employer, id) = posted(form).await?;
    app.start(&id).await?;
    app.ended(&id).await?;
    let applicant = app.call("applicant.get", json!({})).await?;
    let asked = applicant["questions"].as_array().cloned();
    let asked = asked.ok_or("the app asked nothing")?;
    let wordless = |question: &&Value| {
        let options = question["options"].as_array().into_iter().flatten();
        options.into_iter().any(|option| option == "")
    };
    let wordless: Vec<_> = asked.iter().filter(wordless).collect();
    assert!(wordless.is_empty(), "{wordless:#?}");
    let of = |words: &str| {
        let about = asked.iter().filter(|one| {
            one["label"]
                .as_str()
                .is_some_and(|label| label.starts_with(words))
        });
        about.map(|one| one["options"].clone()).collect::<Vec<_>>()
    };
    let pay = "Would you be comfortable with a compensation up to 1000 USD?";
    assert_eq!(of(pay), [json!(["YES", "NO"])], "{asked:#?}");
    assert!(of("How did you hear").is_empty(), "{asked:#?}");
    app.closed().await
}

/// ALL.SPACE's form on Workable. The box of a menu does not say that the form requires it. The input that
/// the form sends says so, and the page hides that one.
const MENUS: &str = include_str!("../../../fixtures/apply/workable-hidden-required.html");
const REQUIRED_MENU: &str = "Do you hold a dual citizenship?";

#[tokio::test]
async fn r11_5_the_candidate_gets_the_menu_that_a_form_requires_on_a_hidden_input() -> Outcome {
    let (app, _employer, id) = posted(MENUS).await?;
    app.start(&id).await?;
    app.ended(&id).await?;
    let applicant = app.call("applicant.get", json!({})).await?;
    let asked = applicant["questions"].as_array().into_iter().flatten();
    let asked: Vec<_> = asked.filter_map(|one| one["label"].as_str()).collect();
    let citizenships = asked.iter().filter(|label| label.contains("citizenship"));
    assert_eq!(
        citizenships.collect::<Vec<_>>(),
        [&REQUIRED_MENU],
        "{asked:#?}"
    );
    app.closed().await
}

/// No script of the page runs here, so the menu opens no list and stays empty.
#[tokio::test]
async fn r11_32_an_empty_menu_that_a_form_requires_on_a_hidden_input_stops_the_press() -> Outcome {
    let (app, _employer, id) = answering(MENUS, &[], "60000").await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"], &run["detail"]];
    assert_eq!(
        ended,
        ["waiting_for_user", "needs_answer", REQUIRED_MENU],
        "{run:#}"
    );
    app.closed().await
}

/// The same form with a script of ours. It tells the server each radio that turned on, and whether a real
/// press of the mouse on its label came before.
const WORKABLE: &str = concat!(
    include_str!("../../../fixtures/apply/workable-drawn-radios.html"),
    r#"<script>
let pressed = null;
addEventListener("mousedown", (press) => {
  pressed = press.isTrusted ? press.target.closest("label") : null;
}, true);
addEventListener("change", ({ target }) => {
  if (target.type !== "radio") return;
  const choice = target.closest("label");
  const question = document.getElementById(target.closest("fieldset").getAttribute("aria-labelledby"));
  const said = { question: question.innerText, choice: choice.innerText, trusted: choice === pressed };
  fetch("/turned-on", { method: "POST", body: JSON.stringify(said) });
}, true);
</script>"#
);

#[tokio::test]
async fn r11_9_a_choice_that_a_form_draws_over_a_hidden_radio_gets_its_answer() -> Outcome {
    let (app, employer, id) = answering(WORKABLE, &[], "60000").await?;
    let form = app.ended(&id).await?;
    let sent = employer.requests().into_iter();
    let turned_on = sent.filter(|one| one.path == "/turned-on");
    let turned_on: Vec<_> = turned_on.map(|one| one.json()).collect::<Result<_, _>>()?;
    for question in [
        "Are you at least 18 years of age?",
        "Would you be comfortable with a compensation up to 1000 USD?",
        "How did you hear about SupportYourApp?",
    ] {
        let on: Vec<_> = turned_on
            .iter()
            .filter(|one| one["question"] == question)
            .collect();
        let [on] = on[..] else {
            return Err(format!("{question} turned on {on:#?}").into());
        };
        assert_eq!(on["trusted"], true, "{on:#}");
        let answers = form["answers"].as_array().into_iter().flatten();
        let read_back = answers.filter(|one| one["label"] == question);
        let read_back: Vec<_> = read_back
            .map(|one| [&one["answer"], &one["state"]])
            .collect();
        assert_eq!(read_back, [[&on["choice"], &json!("filled")]], "{question}");
    }
    app.closed().await
}
