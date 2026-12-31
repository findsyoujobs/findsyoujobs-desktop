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
use std::process::Command;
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
/// The end of the line that Cassia's form asks the candidate to sign.
const TO_SIGN: &str = "(enter your full name and today's date to confirm this)";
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

    /// What the app told the model of a question.
    fn told_the_model(&self, question: &str) -> Option<Value> {
        let requests = self.llm.requests().into_iter();
        let tables = requests.filter_map(|one| {
            let body = one.json().ok()?;
            let prompt = body["messages"].as_array()?.last()?["content"].as_str()?;
            let (_, rest) = prompt.split_once("=== QUESTIONS ===\n")?;
            serde_json::from_str::<Vec<Value>>(rest.lines().next()?).ok()
        });
        tables.flatten().find(|one| one["question"] == question)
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

/// Digital Green's form asks 2 questions that each have a "Yes" box and a "No" box. A rule knows the
/// answer to one of them.
#[tokio::test]
async fn r11_15_a_yes_box_and_a_no_box_are_1_question_with_1_answer() -> Outcome {
    const SKILL: &str = "Do you have at least a basic understanding of embeddings, similarity search, or how LLMs retrieve relevant information?";
    const VISIT: &str = "Are you willing to come for an in person interview ?";
    let form = include_str!("../../../fixtures/apply/jazzhr-yes-no-boxes.html");
    let (app, _employer, id) = posted(form).await?;
    app.start(&id).await?;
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
        let answer = if question["label"] == SKILL {
            "No"
        } else {
            "30"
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
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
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
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}

/// Clarisights' form has 2 consent boxes next to each other, and only the first is required. It writes
/// "Required" for screen readers beside "First name", so the app once asked the candidate their name.
#[tokio::test]
async fn r11_44_2_consent_boxes_next_to_each_other_stay_2_questions() -> Outcome {
    let form = include_str!("../../../fixtures/apply/teamtailor-consent-boxes.html");
    let (app, _employer, id) = posted(form).await?;
    app.start(&id).await?;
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
    let is_open = (&json!(false), &json!(""), &json!("empty"));
    assert_eq!(consents, [agrees, is_open], "{form:#}");
    let asked = "Years of Experience; Which BI tools have you used hands-on to build reports or dashboards?; Why do you think this role is great for you ?";
    assert_eq!(form["runs"][0]["detail"], asked);
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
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
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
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
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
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

/// Neither the resume nor Applicant details hold a name in the first run. The second has one.
#[tokio::test]
async fn r11_30_a_form_to_sign_waits_until_applicant_details_hold_a_name() -> Outcome {
    let form = include_str!("../../../fixtures/apply/jazzhr-several-options.html");
    let (app, _employer, id) = posted(form).await?;
    let nameless = RESUME.replace("# Asha Verma", "");
    let resume = json!({ "markdown": nameless, "source_format": "typed", "source_filename": null });
    app.call("resume.save", resume).await?;
    let mut unnamed = facts();
    unnamed["first_name"] = json!("");
    unnamed["last_name"] = json!("");
    app.call("applicant.save", unnamed).await?;
    app.start(&id).await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"]];
    assert_eq!(ended, ["waiting_for_user", "name_needed"], "{run:#}");
    let line = run["detail"].as_str().unwrap_or_default();
    assert!(line.ends_with(TO_SIGN), "{run:#}");
    let applicant = app.call("applicant.get", json!({})).await?;
    assert_eq!(applicant["questions"], json!([]));

    app.call("applicant.save", facts()).await?;
    app.start(&id).await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"]];
    assert_eq!(ended, ["waiting_for_user", "needs_answer"], "{run:#}");
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}

/// The day on this computer, such as "5 January 2027".
fn today() -> Outcome<String> {
    let mut date = Command::new("date");
    let date = date.env("LC_ALL", "C").arg("+%-d %B %Y").output()?;
    Ok(String::from_utf8(date.stdout)?.trim().to_owned())
}

/// Cassia's form ends with a line of 28 words that asks for the full name and the date of the day.
#[tokio::test]
async fn r11_30_a_form_that_asks_for_a_signature_is_signed_with_the_name_and_the_date() -> Outcome {
    let form = include_str!("../../../fixtures/apply/jazzhr-several-options.html");
    let (app, _employer, id) = posted(form).await?;
    app.start(&id).await?;
    app.ended(&id).await?;
    let applicant = app.call("applicant.get", json!({})).await?;
    let asked = applicant["questions"].as_array().cloned();
    let asked = asked.unwrap_or_default();
    let is_asked = that_asks(&asked, TO_SIGN).is_ok();
    assert!(!is_asked, "Casey asks the candidate to sign");
    for question in &asked {
        let answer = question["options"].as_array().and_then(|all| all.last());
        let answer = answer.cloned().unwrap_or(json!("30"));
        let input = json!({ "key": question["key"], "answer": answer });
        app.call("applicant.answer", input).await?;
    }

    let before = today()?;
    app.start(&id).await?;
    let form = app.ended(&id).await?;
    let filled = form["answers"].as_array().cloned().unwrap_or_default();
    let line = that_asks(&filled, TO_SIGN)?;
    let signed = line["answer"].as_str().unwrap_or_default();
    let day = signed.strip_prefix("Asha Verma, ").unwrap_or_default();
    assert!(day == before || day == today()?, "{line:#}");
    let held = [&line["source"], &line["state"]];
    assert_eq!(held, ["applicant", "filled"], "{line:#}");
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}
