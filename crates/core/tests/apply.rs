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

    /// The model says whom a heading of a form names with `names`, and answers the rest with `says`.
    fn model_says(
        &self,
        names: fn(&str) -> &'static str,
        says: impl Fn(&Received) -> Reply + Send + Sync + 'static,
    ) {
        self.llm
            .otherwise(move |asked| of_the_headings(asked, names).unwrap_or_else(|| says(asked)));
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
        app.model_says(nobody, |_| streamed(r#"{"answers":[]}"#));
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
    async fn application(&self, posting: String, title: &str, place: &str) -> Outcome<Value> {
        let job = ScannedJob {
            canonical_url: Some(posting),
            fingerprint: None,
            title: title.to_owned(),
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

    /// The page of the form once the count of its answers is as `is_time` says.
    async fn page_with(&self, is_time: fn(&Value) -> bool) -> Outcome<Value> {
        let is_read = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let live = self.call("browser.pages", json!({})).await?;
                if is_time(&live["pages"][0]["answers"]) {
                    return Ok(live["pages"][0]["id"].clone());
                }
                while !matches!(events.recv().await?, Event::PagesChanged) {}
            }
        };
        self.soon(true, is_read).await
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

    /// Gives the page to the candidate once the count of its answers is as `is_time` says, and waits until
    /// the run says that the form may be out.
    async fn given_away(&self, id: &Value, is_time: fn(&Value) -> bool) -> Outcome<Value> {
        let page = self.page_with(is_time).await?;
        let drive = json!({ "page": page });
        self.call("browser.take_control", drive).await?;
        let is_out = async {
            while self.call("apply.get", json!({ "id": id })).await?["runs"][0]["status"]
                != "submitting"
            {}
            Ok(page)
        };
        self.soon(false, is_out).await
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
    told_under("QUESTIONS", request)
}

fn told_under(title: &str, request: &Received) -> Option<Vec<Value>> {
    serde_json::from_str(block(title, request)?.lines().next()?).ok()
}

/// The reply to a call that asks whom the headings of a form name.
fn of_the_headings(request: &Received, names: fn(&str) -> &'static str) -> Option<Reply> {
    let asked = told_under("HEADINGS", request)?.into_iter();
    let answers = asked.map(|one| {
        let heading = one["heading"].as_str().unwrap_or_default();
        json!({ "id": one["id"], "answer": names(heading) })
    });
    let answers = json!({ "answers": answers.collect::<Vec<_>>() });
    Some(streamed(&answers.to_string()))
}

fn nobody(_: &str) -> &'static str {
    "no person"
}

/// What stands under a title of the prompt, up to the next title.
fn block(title: &str, request: &Received) -> Option<String> {
    let body = request.json().ok()?;
    let prompt = body["messages"].as_array()?.last()?["content"].as_str()?;
    let (_, rest) = prompt.split_once(&format!("=== {title} ===\n"))?;
    Some(rest.split("\n\n=== ").next()?.to_owned())
}

/// The app with an application for the posting whose form is `form`, and the server that plays it.
async fn posted(form: &'static str) -> Outcome<(App, FakeLlm, Value)> {
    let app = App::ready().await?;
    let (employer, id) = application_on(&app, form, "").await?;
    Ok((app, employer, id))
}

/// The form of NICE, for the job whose title stands over it.
async fn posted_at_nice() -> Outcome<(App, FakeLlm, Value)> {
    let app = App::ready().await?;
    let (employer, id) = application_as(NICE_TITLE, &app, NICE, "").await?;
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

const NICE_TITLE: &str = "Specialist Software Engineer, CX";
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
    let (app, _employer, id) = posted_at_nice().await?;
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
    app.model_says(nobody, move |asked| {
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
async fn r11_4_a_model_that_writes_the_candidates_own_name_for_an_employer_is_told_so() -> Outcome {
    let form = include_str!("../../../fixtures/apply/forminator-yes-no-boxes.html");
    let (app, _employer, id) = posted(form).await?;
    let is_name_of_an_employer = |one: &Value| {
        let label = one["question"].as_str().unwrap_or_default();
        label.starts_with("Employer #") && label.ends_with(" Name")
    };
    app.model_says(nobody, move |asked| {
        let asked = questions(asked).unwrap_or_default().into_iter();
        let names = asked.filter(is_name_of_an_employer);
        let answers = names.map(|one| json!({ "id": one["id"], "answer": "Asha Verma" }));
        streamed(&json!({ "answers": answers.collect::<Vec<_>>() }).to_string())
    });
    let form = app.applied(&id).await?;
    let requests = app.llm.requests();
    let refusals = requests.iter().map(|one| {
        let body = String::from_utf8_lossy(&one.body);
        body.matches("the candidate's own name").count()
    });
    let refusals: Vec<_> = refusals.filter(|count| *count > 0).collect();
    assert_eq!(refusals, [3], "{:#}", form["runs"][0]);
    let asked = open_questions(&app).await?;
    assert!(that_asks(&asked, "Employer #1 Name").is_ok(), "{asked:#?}");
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

/// Jobvite's form asks for the address 2 times, and no words on it tell whose the second one is.
#[tokio::test]
async fn r11_4_a_second_address_gets_the_candidates_street_when_the_model_is_unsure() -> Outcome {
    let form = include_str!("../../../fixtures/apply/jobvite-2-addresses.html");
    let (app, _employer, id) = posted(form).await?;
    let mut own = facts();
    own["street"] = json!("7 Palm Road");
    app.call("applicant.save", own).await?;
    a_model_says_whose(&app, nobody, |_| "unsure");
    app.applied(&id).await?;
    let said = [("State (", "Alabama"), ("Zip", "411001")];
    app.candidate_says(&said, "12/10/2026").await?;
    let form = app.ended(&id).await?;
    let answers = form["answers"].as_array().into_iter().flatten();
    let addresses = answers.filter(|one| one["label"] == "Address");
    let addresses: Vec<_> = addresses.map(|one| one["answer"].clone()).collect();
    assert_eq!(addresses, ["7 Palm Road"; 2], "{:#}", form["runs"][0]);
    app.closed().await
}

fn a_model_says_whose(
    app: &App,
    names: fn(&str) -> &'static str,
    whose: fn(&Value) -> &'static str,
) {
    app.model_says(names, move |asked| {
        let asked = questions(asked).unwrap_or_default().into_iter();
        let asked = asked.filter(|one| one["whose"] == true);
        let answers = asked.map(|one| json!({ "id": one["id"], "answer": whose(&one) }));
        streamed(&json!({ "answers": answers.collect::<Vec<_>>() }).to_string())
    });
}

fn that_names_references(heading: &str) -> &'static str {
    match heading {
        "References" => "another person",
        _ => "no person",
    }
}

const REFERENCES: &str = include_str!("../../../fixtures/apply/lever-references.html");

/// D.A. Davidson's form asks for the candidate's name, email and phone, then for the same once more, and then for
/// 2 references.
#[tokio::test]
async fn r11_4_a_model_says_whose_contact_it_is_and_the_app_writes_the_candidates_own() -> Outcome {
    let app = App::ready().await?;
    app.stops_before_submit(true).await?;
    let mut own = facts();
    own["street"] = json!("7 Palm Road");
    own["postal_code"] = json!("411001");
    app.call("applicant.save", own).await?;
    a_model_says_whose(&app, that_names_references, |_| "candidate");
    let (_employer, id) = application_on(&app, REFERENCES, "Pune, India").await?;
    app.applied(&id).await?;

    let requests = app.llm.requests();
    let told: Vec<_> = requests
        .iter()
        .filter_map(|one| told_under("FIELDS", one))
        .collect();
    let [fields] = &told[..] else {
        return Err(format!("{} calls gave the model the fields", told.len()).into());
    };
    let holds_it = |text: &str| text.contains("98765") || text.contains("asha@example.com");
    for request in &requests {
        let asked = ["FACTS", "FIELDS", "QUESTIONS"].map(|title| block(title, request));
        let asked = asked.into_iter().flatten();
        assert_eq!(asked.filter(|text| holds_it(text)).count(), 0);
    }
    let own = fields.iter().filter(|one| one["whose"] == "candidate");
    let own: Vec<_> = own.map(|one| one["label"].clone()).collect();
    assert_eq!(own, ["Full name", "Email", "Phone", "Street", "Zip Code"]);
    let asked = open_questions(&app).await?;
    let asked = asked.iter().map(|one| one["label"].as_str());
    let asked: Option<Vec<_>> = asked.collect();
    let of_each = [
        "References: 1. Name (InMobi)",
        "References: Relationship (InMobi)",
        "References: Email Address (InMobi)",
        "References: Phone Number (InMobi)",
        "References: How long have you know this reference? (InMobi)",
        "References: 2. Name (InMobi)",
        "References: Relationship (InMobi) (2)",
        "References: Email Address (InMobi) (2)",
        "References: Phone Number (InMobi) (2)",
        "References: How long have you know this reference? (InMobi) (2)",
    ];
    assert_eq!(asked, Some(of_each.to_vec()));

    let theirs = [
        (of_each[7], "ravi@example.com"),
        (of_each[8], "+91 22 4000 5678"),
        (of_each[0], "Meera Nair"),
        (of_each[2], "meera@example.com"),
        (of_each[3], "+91 22 4000 1234"),
        (of_each[5], "Ravi Menon"),
    ];
    app.candidate_says(&theirs, "").await?;
    let form = app.ended(&id).await?;
    let answers = form["answers"].as_array().into_iter().flatten();
    let texts = answers.filter(|one| {
        let label = one["label"].as_str().unwrap_or_default();
        ["Name", "name", "Email", "Phone"]
            .iter()
            .any(|word| label.contains(word))
    });
    let (theirs, own): (Vec<_>, Vec<_>) = texts.partition(|one| one["section"] == "References");
    let [own, theirs] = [own, theirs].map(|texts| {
        let texts = texts.into_iter().map(|one| [&one["label"], &one["answer"]]);
        texts.collect::<Vec<_>>()
    });
    let expected = [
        ["Full name", "Asha Verma"],
        ["Email", "asha@example.com"],
        ["Phone", "+91 98765 43210"],
        ["First name", "Asha"],
        ["Last name", "Verma"],
        ["Email Address", "asha@example.com"],
        ["Phone Number", "+91 98765 43210"],
    ];
    assert_eq!(own, expected, "{:#}", form["runs"][0]);
    let expected = [
        ["1. Name", "Meera Nair"],
        ["Email Address", "meera@example.com"],
        ["Phone Number", "+91 22 4000 1234"],
        ["2. Name", "Ravi Menon"],
        ["Email Address", "ravi@example.com"],
        ["Phone Number", "+91 22 4000 5678"],
    ];
    assert_eq!(theirs, expected, "{:#}", form["runs"][0]);
    app.closed().await
}

/// The labels of what the app asks the candidate after a run on the form of D.A. Davidson.
async fn asked_on(app: &App, form: &'static str) -> Outcome<(Value, Vec<String>)> {
    let (_employer, id) = application_as(COUPA_TITLE, app, form, "Pune, India").await?;
    let form = app.applied(&id).await?;
    let asked = open_questions(app).await?.into_iter();
    let asked = asked.filter_map(|one| Some(one["label"].as_str()?.to_owned()));
    Ok((form, asked.collect()))
}

/// The model takes the heading over the references for no person's, and it is unsure about the contacts there.
#[tokio::test]
async fn r11_4_a_contact_beside_a_second_persons_name_goes_to_the_candidate_when_a_model_is_unsure()
-> Outcome {
    let app = App::ready().await?;
    app.stops_before_submit(true).await?;
    a_model_says_whose(&app, nobody, |asked| {
        match asked["section"] == "References" {
            true => "unsure",
            false => "candidate",
        }
    });
    let (_form, asked) = asked_on(&app, REFERENCES).await?;
    for label in ["Email Address", "Phone Number"] {
        let label = format!("References: {label} (InMobi)");
        assert!(asked.contains(&label), "{label} {asked:#?}");
    }
    app.closed().await
}

/// A script of ours lets the second phone of the form take a number only with no code of a country.
const REFERENCES_REFUSE: &str = concat!(
    include_str!("../../../fixtures/apply/lever-references.html"),
    r#"<script>
const [phone] = document.getElementsByName("cards[2ff575bd-e7c8-4226-b10c-3ee208d63806][field8]");
phone.addEventListener("input", () =>
  phone.setCustomValidity(phone.value.startsWith("+") ? "Enter 10 digits." : ""));
</script>"#
);

#[tokio::test]
async fn r11_4_a_contact_that_a_model_called_the_candidates_stays_theirs_when_the_form_refuses_it()
-> Outcome {
    let app = App::ready().await?;
    app.stops_before_submit(true).await?;
    app.call("applicant.save", ready_to_leave()).await?;
    a_model_says_whose(&app, that_names_references, |_| "candidate");
    let (_employer, id) = application_on(&app, REFERENCES_REFUSE, "Pune, India").await?;
    app.applied(&id).await?;
    app.candidate_says(&[], "Meera Nair").await?;
    let form = app.ended(&id).await?;
    let phones = form["answers"].as_array().into_iter().flatten();
    let phones = phones.filter(|one| one["section"] == "Personal Information");
    let phones = phones.filter(|one| one["label"] == "Phone Number");
    let phones: Vec<_> = phones.map(|one| [&one["answer"], &one["state"]]).collect();
    assert_eq!(phones, [["9876543210", "filled"]], "{:#}", form["runs"][0]);
    let requests = app.llm.requests();
    let asks_whose = |one: &&Received| told_under("FIELDS", one).is_some();
    assert_eq!(
        requests.iter().filter(asks_whose).count(),
        2,
        "1 call a run"
    );
    app.closed().await
}

/// No recording has a form of 2 pages, so a script of ours shows the first part of this one alone until "Next".
const REFERENCES_ON_PAGE_2: &str = concat!(
    include_str!("../../../fixtures/apply/lever-references.html"),
    r#"<script>
const first = document.querySelector(".application-form.section");
const rest = document.querySelectorAll("[data-qa=additional-cards]");
const button = document.getElementById("btn-submit");
const shows = (part, is_shown) => (part.style.display = is_shown ? "" : "none");
rest.forEach((part) => shows(part, false));
button.textContent = "Next";
button.addEventListener("click", () => {
  shows(first, false);
  rest.forEach((part) => shows(part, true));
  button.textContent = "Submit application";
}, { once: true });
</script>"#
);

#[tokio::test]
async fn r11_4_a_contact_that_an_earlier_page_asked_for_may_be_of_somebody_else() -> Outcome {
    let app = App::ready().await?;
    app.stops_before_submit(true).await?;
    a_model_says_whose(&app, that_names_references, |_| "somebody else");
    let (form, asked) = asked_on(&app, REFERENCES_ON_PAGE_2).await?;
    for label in ["First name", "Email Address", "Phone Number"] {
        let label = format!("Personal Information: {label} (InMobi)");
        assert!(
            asked.contains(&label),
            "{label} {asked:#?} {:#}",
            form["runs"][0]
        );
    }
    app.closed().await
}

const COUPA_TITLE: &str = "AI Engineer - 11968";
const NOTICE_AT_COUPA: &str = "For India-based roles: What is your notice period (in days)?";

/// Coupa's form asks for the pay and the notice under "1. India/LATAM".
#[tokio::test]
async fn r11_47_nothing_of_the_candidate_goes_in_under_a_heading_that_names_another_person()
-> Outcome {
    const PAY: &str = "What are your salary expectations (in local currency)?";
    let form = include_str!("../../../fixtures/apply/lever-pronouns.html");
    let for_a_partner: &'static str = form.replace("1. India/LATAM", "Partner").leak();
    let app = App::ready().await?;
    app.stops_before_submit(true).await?;
    app.call("applicant.save", ready_to_leave()).await?;
    let pay = json!({ "pay_floor": { "amount": 6_000_000, "currency": "INR" } });
    app.call("prefs.save", pay).await?;
    app.model_says(that_names_a_partner, says_the_notice);
    let under = |form: &Value, label: &str| {
        let answers = form["answers"].as_array().into_iter().flatten();
        let mut of_it = answers.filter(|one| one["label"] == label);
        of_it.next().map(|one| one["answer"].clone())
    };
    let (_employer, id) = application_on(&app, form, "Pune, India").await?;
    app.applied(&id).await?;
    app.candidate_says(&[], "").await?;
    let filled = app.ended(&id).await?;
    assert_eq!(
        under(&filled, PAY),
        Some(json!("INR 6,000,000")),
        "{filled:#}"
    );
    assert_eq!(
        under(&filled, NOTICE_AT_COUPA),
        Some(json!("30")),
        "{filled:#}"
    );
    let requests = app.llm.requests();
    let of_headings = requests.iter().filter_map(|one| block("HEADINGS", one));
    let runs = filled["runs"].as_array().map(Vec::len);
    assert_eq!(Some(of_headings.count()), runs, "{requests:#?}");

    let (_employer, id) = application_on(&app, for_a_partner, "Pune, India").await?;
    app.applied(&id).await?;
    let asked = open_questions(&app).await?;
    let of_a_pay = asked.iter().filter_map(|one| one["label"].as_str());
    let of_a_pay: Vec<_> = of_a_pay.filter(|label| label.contains("salary")).collect();
    assert_eq!(of_a_pay, [format!("Partner: {PAY} (InMobi)")]);
    app.candidate_says(&[(of_a_pay[0], "USD 90,000")], "")
        .await?;
    let filled = app.ended(&id).await?;
    let of_a_partner = [under(&filled, PAY), under(&filled, NOTICE_AT_COUPA)];
    assert_eq!(
        of_a_partner,
        [Some(json!("USD 90,000")), Some(json!(""))],
        "{filled:#}"
    );
    app.closed().await
}

/// 2 headings of this form can name somebody. In the first case the first reply calls them no person, and it holds
/// an answer for a third one. The second reply takes both back. In the second case the first reply leaves both out.
/// In the third case each reply answers for each of them 2 times, and in the last case only the first reply does.
#[tokio::test]
async fn r11_47_the_second_reply_of_a_model_stands_for_the_whole_first_one() -> Outcome {
    let form = include_str!("../../../fixtures/apply/lever-pronouns.html");
    let for_a_partner: &'static str = form.replace("1. India/LATAM", "Partner").leak();
    for (first, second, is_asked) in [
        (&[1, 2, 3][..], &[][..], true),
        (&[], &[1, 2], false),
        (&[1, 1, 2, 2], &[1, 2, 1, 2], true),
        (&[1, 1, 2, 2], &[1, 2], false),
    ] {
        let app = App::ready().await?;
        app.stops_before_submit(true).await?;
        app.call("applicant.save", ready_to_leave()).await?;
        let pay = json!({ "pay_floor": { "amount": 6_000_000, "currency": "INR" } });
        app.call("prefs.save", pay).await?;
        app.llm.otherwise(move |asked| {
            let is_again = String::from_utf8_lossy(&asked.body).contains("The app refused this");
            let ids = if is_again { second } else { first }.iter();
            let answers = ids.map(|id| json!({ "id": id, "answer": "no person" }));
            streamed(&json!({ "answers": answers.collect::<Vec<_>>() }).to_string())
        });
        let (_form, asked) = asked_on(&app, for_a_partner).await?;
        let is_of_the_partner = |label: &String| label.starts_with("Partner: What are your salary");
        assert_eq!(asked.iter().any(is_of_the_partner), is_asked, "{asked:#?}");
        app.closed().await?;
    }
    Ok(())
}

/// A model that calls each heading no person, and then says nothing that the app can read.
#[tokio::test]
async fn r11_47_nothing_goes_in_when_no_model_can_read_the_headings() -> Outcome {
    for reply in ["No person, as far as I can tell.", ""] {
        let app = App::ready().await?;
        app.stops_before_submit(false).await?;
        app.llm.otherwise(move |_| streamed(reply));
        let (employer, id) = application_on(&app, COUPA_TELLS, "Pune, India").await?;
        let form = app.applied(&id).await?;
        let run = &form["runs"][0];
        assert_eq!(run["status"], "failed", "{run:#}");
        assert_eq!(typed(&employer), [""; 0], "{run:#}");
        app.closed().await?;
    }
    Ok(())
}

/// Coupa's form, and a script of ours that tells the site what goes in the pay and the notice.
const COUPA_TELLS: &str = concat!(
    include_str!("../../../fixtures/apply/lever-pronouns.html"),
    r#"<script>
const named = (words) => [...document.querySelectorAll(".custom-question")]
  .find((one) => one.innerText.includes(words)).querySelector("input, textarea");
const [name, pay, notice] = [document.getElementsByName("name")[0], named("salary"), named("notice")];
addEventListener("input", ({ target }) => {
  if (target !== pay && target !== notice) return;
  const told = new XMLHttpRequest();
  told.open("GET", `/typed?${target === pay ? "pay" : "notice"}=${target.value}`, false);
  told.send();
});
</script>"#
);

/// What went in the pay and the notice, in order.
fn typed(employer: &FakeLlm) -> Vec<String> {
    let requests = employer.requests().into_iter();
    let typed = requests.filter_map(|one| Some(one.path.strip_prefix("/typed?")?.to_owned()));
    typed.collect()
}

fn that_names_a_partner(heading: &str) -> &'static str {
    match heading {
        "Partner" => "another person",
        _ => "no person",
    }
}

const HEADING_AT_COUPA: &str = r#"<h4 data-qa="card-name">1. India/LATAM</h4>"#;

/// What goes in the pay and the notice of Coupa's form, in order, when a script of ours puts "Partner" in place of
/// the heading over them once the field `when` is in.
async fn typed_while_the_heading_changes(headings: &str, when: &str) -> Outcome<Vec<String>> {
    let form = COUPA_TELLS.replace(HEADING_AT_COUPA, headings);
    let script = format!(
        "<script>{when}.addEventListener('change', () => {{
            document.querySelector('[data-qa=card-name]').textContent = 'Partner'; }})</script>"
    );
    let form: &'static str = [form, script].concat().leak();
    let app = App::ready().await?;
    app.call("applicant.save", ready_to_leave()).await?;
    let pay = json!({ "pay_floor": { "amount": 6_000_000, "currency": "INR" } });
    app.call("prefs.save", pay).await?;
    app.model_says(that_names_a_partner, says_the_notice);
    let (employer, id) = application_as(COUPA_TITLE, &app, form, "Pune, India").await?;
    app.applied(&id).await?;
    let of_the_partner = [
        ("Partner: What are your salary", "USD 90,000"),
        ("Partner: Pay: What are your salary", "USD 90,000"),
    ];
    for _ in ["the candidate's own questions", "the partner's"] {
        app.candidate_says(&of_the_partner, "").await?;
        app.ended(&id).await?;
    }
    app.closed().await?;
    Ok(typed(&employer))
}

fn last_typed<'a>(typed: &'a [String], name: &str) -> Option<&'a str> {
    let mut typed = typed.iter().rev().filter_map(|one| one.split_once('='));
    typed.find_map(|(field, text)| (field == name).then_some(text))
}

#[tokio::test]
async fn r11_47_nothing_goes_in_under_a_heading_that_changed_since_the_app_read_it() -> Outcome {
    let nested = [HEADING_AT_COUPA, "<h5>Pay</h5>"].concat();
    let typed = typed_while_the_heading_changes(&nested, "name").await?;
    let is_own = |one: &String| one.contains("INR") || one.starts_with("notice");
    assert!(!typed.iter().any(is_own), "{typed:#?}");
    assert_eq!(last_typed(&typed, "pay"), Some("USD%2090,000"));
    Ok(())
}

#[tokio::test]
async fn r11_47_what_the_app_typed_goes_out_again_when_the_heading_changes() -> Outcome {
    let nested = [HEADING_AT_COUPA, "<h5>Pay</h5>"].concat();
    for headings in [&nested, HEADING_AT_COUPA] {
        let typed = typed_while_the_heading_changes(headings, "notice").await?;
        assert!(typed.iter().any(|one| one == "notice=30"), "{typed:#?}");
        assert_eq!(last_typed(&typed, "notice"), Some(""), "{headings}");
        assert_eq!(
            last_typed(&typed, "pay"),
            Some("USD%2090,000"),
            "{headings}"
        );
    }
    Ok(())
}

/// The model knows the notice of the candidate, and nothing else.
fn says_the_notice(asked: &Received) -> Reply {
    let asked = questions(asked).unwrap_or_default().into_iter();
    let notice = asked.filter(|one| one["question"] == NOTICE_AT_COUPA);
    let why = "30 days, and has not given notice yet";
    let answers = notice.map(|one| json!({ "id": one["id"], "answer": "30", "evidence": why }));
    streamed(&json!({ "answers": answers.collect::<Vec<_>>() }).to_string())
}

/// The first page of D.A. Davidson's form asks for an emergency contact here, and the next one for the candidate.
#[tokio::test]
async fn r11_47_a_person_on_the_first_page_leaves_the_next_page_to_the_candidate() -> Outcome {
    let form = REFERENCES_ON_PAGE_2
        .replace("<form ", "<h2>Bewerbung</h2><form ")
        .replace("Submit your application</h4>", "Emergency contact</h4>");
    let app = App::ready().await?;
    app.stops_before_submit(true).await?;
    a_model_says_whose(
        &app,
        |heading| match heading {
            "Emergency contact" | "References" => "another person",
            _ => "no person",
        },
        |_| "somebody else",
    );
    let (_employer, id) = application_on(&app, form.leak(), "Pune, India").await?;
    app.applied(&id).await?;
    let asked = open_questions(&app).await?;
    let asked: Vec<_> = asked
        .iter()
        .filter_map(|one| one["label"].as_str())
        .collect();
    let of_each = ["Full name", "Email", "Phone"];
    assert_eq!(
        asked,
        of_each.map(|label| format!("Emergency contact: {label} (InMobi)"))
    );
    let before = app.llm.requests().len();
    app.candidate_says(&[], "Meera Nair").await?;
    let form = app.ended(&id).await?;
    let answers = form["answers"].as_array().into_iter().flatten();
    let own = answers.filter(|one| one["section"] == "Personal Information" && one["answer"] != "");
    let own: Vec<_> = own
        .map(|one| [&one["label"], &one["answer"]])
        .take(2)
        .collect();
    assert_eq!(
        own,
        [["First name", "Asha"], ["Last name", "Verma"]],
        "{form:#}"
    );
    let requests = app.llm.requests().split_off(before);
    assert!(
        requests
            .iter()
            .all(|one| told_under("FIELDS", one).is_none())
    );
    let read = requests
        .iter()
        .filter_map(|one| told_under("HEADINGS", one));
    let read: Vec<_> = read.flatten().map(|one| one["heading"].clone()).collect();
    assert_eq!(read, ["Bewerbung", "Emergency contact", "References"]);
    app.closed().await
}

/// A script of ours shows the form of a posting only in the tab that "Apply now" opens.
const IN_A_NEW_TAB: &str = r##"<script>
if (!location.hash) document.body.innerHTML = '<a href="#form" target="_blank">Apply now</a>';
</script>"##;

/// BambooHR draws the title of the job over the fields. Liberty's was "Videographer". The model takes each heading
/// that it reads here for another person.
#[tokio::test]
async fn r11_4_the_title_of_the_job_over_a_form_does_not_make_the_contact_somebody_elses() -> Outcome
{
    let form = include_str!("../../../fixtures/apply/bamboohr-under-the-title.html");
    let app = App::ready().await?;
    app.model_says(|_| "another person", |_| streamed(r#"{"answers":[]}"#));
    let mut own = facts();
    own["street"] = json!("7 Palm Road");
    own["postal_code"] = json!("411001");
    app.call("applicant.save", own).await?;
    let expected = [
        ["First Name", "Asha"],
        ["Last Name", "Verma"],
        ["Email", "asha@example.com"],
        ["Phone", "+91 98765 43210"],
        ["Address", "7 Palm Road"],
        ["City", "Pune"],
        ["ZIP", "411001"],
    ];
    for (title, heading, script, filled) in [
        ("Recruiter", "Recruiter", "", 7),
        ("Referral Coordinator", "Referral Coordinator", "", 7),
        ("Recruiter", "Recruiter", IN_A_NEW_TAB, 7),
        ("Partner", "Partner details", "", 0),
    ] {
        let form = [&form.replace("Videographer", heading), script]
            .concat()
            .leak();
        let (_employer, id) = application_as(title, &app, form, "Pune, India").await?;
        let form = app.applied(&id).await?;
        let answers = form["answers"].as_array().into_iter().flatten();
        let answers: Vec<_> = answers
            .filter(|one| one["answer"] != "")
            .map(|one| [&one["label"], &one["answer"]])
            .collect();
        assert_eq!(
            answers,
            expected[..filled],
            "{heading}: {:#}",
            form["runs"][0]
        );
    }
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
async fn r9_5_a_form_may_be_out_for_as_long_as_the_candidate_has_the_page() -> Outcome {
    let (app, _employer, id) = posted(FORM).await?;
    app.start(&id).await?;
    app.given_away(&id, Value::is_object).await?;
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
    let (app, _employer, id) = posted_at_nice().await?;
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
    let (app, _employer, id) = posted_at_nice().await?;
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
const askTheCode = () => {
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
    let (app, employer, id) = posted_at_nice().await?;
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
    let page = app.given_away(&id, |answers| answers["left"] == 1).await?;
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

/// "Submit on autopilot" lets Casey send a form with nobody at the computer.
#[tokio::test]
async fn r11_46_a_form_that_casey_starts_on_autopilot_stops_too() -> Outcome {
    let (app, employer, id) = a_test_run_at_nice(NICE_SAVES, "Kafka").await?;
    stopped_before_submit(&app, &employer, &id).await?;
    app.call("settings.update", json!({ "autopilot_apply": true }))
        .await?;
    let casey = Turn {
        operation_id: "a-turn".to_owned(),
        level: Level::Autopilot,
        page: OpenPage::default(),
    };
    let casey = Ctx {
        caller: Caller::Agent(casey),
        ..app.ctx.clone()
    };
    call(ACTIONS, casey, "apply.start", json!({ "id": id })).await?;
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
/// It answers at `/slow` and `/failed` once the app gave the page a while, at `/pause` once the app looks if
/// the page sends more, and at `/long-pause` once it does so after a failed request. At `/longest-gap` it
/// answers the longest gap later than at `/pause`, and at `/overlap` each request when the next one comes. It
/// refuses a request at `/refused` as Greenhouse does before its code page, and `/thanks` is a page of its own. The
/// answer to `/application/failed` has the status 500, the one to `/application/refused` is the form with 422, and the one to `/application/lost` breaks off.
async fn application_on(app: &App, form: &'static str, place: &str) -> Outcome<(FakeLlm, Value)> {
    application_as("Group Product Manager", app, form, place).await
}

async fn application_as(
    title: &str,
    app: &App,
    form: &'static str,
    place: &str,
) -> Outcome<(FakeLlm, Value)> {
    let employer = FakeLlm::site().await?;
    let (clock, waits, last) = (app.ctx.clock.clone(), app.seam.waits(), Mutex::new(None));
    employer.otherwise(move |request| {
        let (path, clock, mut waits) = (request.path.clone(), clock.clone(), waits.clone());
        match path.as_str() {
            "/refused" => return Reply::new(428, &PAGE),
            "/application/failed" => return Reply::new(500, &PAGE),
            "/application/refused" => return Reply::new(422, &PAGE).chunk(form),
            "/application/lost" => return Reply::nothing().cut(),
            _ => {}
        }
        if path == "/thanks" {
            return Reply::new(200, &PAGE).chunk(THANKFUL);
        }
        if ![
            "/slow",
            "/failed",
            "/pause",
            "/long-pause",
            "/longest-gap",
            "/overlap",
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
    let posting = format!("{}{POSTING}", employer.url());
    let id = app.application(posting, title, place).await?;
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
        app.model_says(nobody, move |_| streamed(&guesses));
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

/// The page has the answer to its own request and still marks the phone. Then it loses the resume, so the
/// app stops before a second press.
#[tokio::test]
async fn r11_16_a_run_that_stops_after_a_press_ends_unconfirmed() -> Outcome {
    let app = App::ready().await?;
    let loses = r#"await post("/answered", "the form"); drawn.textContent = "";"#;
    let (run, presses) = marked(&app, loses).await?;
    let ended = [&run["status"], &run["code"], &run["detail"]];
    let detail = "the run stopped after the click with field_not_filled: Resume";
    assert_eq!(ended, ["unconfirmed", "submit_unconfirmed", detail]);
    assert_eq!(presses, 1);
    let refused = format!(r#"{REFUSED} drawn.textContent = "";"#);
    for sends in [r#"drawn.textContent = "";"#, &refused] {
        let (run, _) = marked(&app, sends).await?;
        let ended = [&run["status"], &run["code"]];
        assert_eq!(ended, ["failed", "field_not_filled"], "{sends}");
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
        let form = rillet_that(&marks_on_load, sends);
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

/// Rillet's form. Each load of the page does what `loads` says, and a press of its submit does what `sends` says.
fn rillet_that(loads: &str, sends: &str) -> &'static str {
    let form = rillet(r#"await post("/storage", file());"#, "await sends();");
    let script = format!(
        r#"<script>
const sends = async () => {{ {sends} }};
{loads}
</script>"#
    );
    format!("{form}{script}").leak()
}

/// The page sends the form by a request with data, and the server takes it.
const BY_FETCH: &str = r#"await post("/application", "the form");"#;
const MARKS_THE_PHONE: &str = r#"const phone = document.querySelector("input[type=tel]");
  phone.ariaInvalid = "true";
  phone.insertAdjacentHTML("afterend", '<p role="alert">Please enter a valid phone number</p>');"#;

/// Chrome sends the form and loads the answer as a new page.
const BY_CHROME: &str = r#"const own = Object.assign(document.createElement("form"), { method: "post", action: "/application" });
  own.innerHTML = '<input name="name" value="the form">';
  document.body.append(own);
  own.submit();"#;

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

async fn on_a_code_page(app: &App, sends: &str, types: bool) -> Outcome<(FakeLlm, Value, Value)> {
    let sends = with_a_code(sends);
    let (employer, id) = application_on(app, rillet_that("", &sends), "").await?;
    let run = at_the_code(app, &id, types).await?;
    Ok((employer, id, run))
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

const UNHEARD: &str = r#"await fetch("/application");"#;
const REFUSED: &str = r#"await post("/refused", "the form");"#;

#[tokio::test]
async fn r11_16_a_form_that_asks_for_a_code_may_be_out_unless_the_server_refused_it() -> Outcome {
    let app = App::ready().await?;
    let first_marks = format!(
        "if (!globalThis.isMarked) {{ globalThis.isMarked = true; {BY_FETCH} {MARKS_THE_PHONE} return; }}"
    );
    let refused_later = format!("{first_marks} {REFUSED}");
    let failed = r#"await post("/application/failed", "the form");"#;
    let lost = r#"await post("/application/lost", "the form").catch(String);"#;
    for sends in [BY_FETCH, UNHEARD, &refused_later, failed, lost] {
        let (employer, id, run) = on_a_code_page(&app, sends, false).await?;
        let ended = [&run["status"], &run["code"]];
        assert_eq!(
            ended,
            ["unconfirmed", "submit_unconfirmed"],
            "{sends}: {run:#}"
        );
        assert!(run["submitted_at"].is_i64(), "{sends}: {run:#}");
        let again = app.call("apply.start", json!({ "id": id })).await;
        let again = again.map_err(|error| error.code()).err();
        assert_eq!(again, Some(ErrorCode::AlreadySent), "{sends}");
        assert_eq!(asked_for(&employer, "/application"), 1, "{sends}");
    }
    let (_employer, id, run) = on_a_code_page(&app, REFUSED, false).await?;
    let ended = [&run["status"], &run["code"], &run["submitted_at"]];
    assert_eq!(
        ended,
        [&json!("blocked"), &json!("email_code_needed"), &Value::Null]
    );
    let again = at_the_code(&app, &id, true).await?;
    assert_eq!(
        again["status"], "submitted",
        "the server refused the first one: {again:#}"
    );
    app.closed().await
}

#[tokio::test]
async fn r11_16_a_typed_code_finishes_a_form_that_may_be_out() -> Outcome {
    let app = App::ready().await?;
    for sends in [BY_FETCH, UNHEARD, REFUSED] {
        let (employer, _, run) = on_a_code_page(&app, sends, true).await?;
        assert_eq!(run["status"], "submitted", "{sends}: {run:#}");
        assert_eq!(asked_for(&employer, "/with-code"), 1, "{sends}");
    }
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
