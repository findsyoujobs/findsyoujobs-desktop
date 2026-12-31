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

## Education

**B.Tech in Computer Science, Pune Institute of Computer Technology, 2013 - 2017**
";
/// How long the app waits for a menu to open. No menu of a recording opens.
const LIST_OPENS: Duration = Duration::from_secs(5);
/// The app does nothing for this long before a test takes it to wait for what the page never does.
const IDLE: Duration = Duration::from_secs(2);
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
        self.soon(Some(LIST_OPENS), has_ended).await
    }

    /// Gives the page to the candidate once the count of its answers is as `is_time` says, and waits until
    /// the run says that the form may be out.
    async fn given_away(&self, id: &Value, is_time: fn(&Value) -> bool) -> Outcome<Value> {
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
        let page = self.soon(Some(IDLE), is_read).await?;
        let drive = json!({ "page": page });
        self.call("browser.take_control", drive).await?;
        let is_out = async {
            while self.call("apply.get", json!({ "id": id })).await?["runs"][0]["status"]
                != "submitting"
            {}
            Ok(page)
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
        let limit = pause.map_or(Duration::from_mins(1), |_| IDLE);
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
/// has for a question, by its first words, or else its first option, or else `other`.
async fn answering(
    form: &'static str,
    said: &[(&str, &str)],
    other: &str,
) -> Outcome<(App, FakeLlm, Value)> {
    let mut own = facts();
    own["phone"] = json!("+91 9876543210");
    own["notice"] = json!({ "type": "working", "days": 30 });
    answering_as(own, form, said, other).await
}

/// The same for a candidate with the facts `own`.
async fn answering_as(
    own: Value,
    form: &'static str,
    said: &[(&str, &str)],
    other: &str,
) -> Outcome<(App, FakeLlm, Value)> {
    let (app, employer, id) = posted(form).await?;
    app.call("applicant.save", own).await?;
    app.start(&id).await?;
    app.ended(&id).await?;
    let applicant = app.call("applicant.get", json!({})).await?;
    for question in applicant["questions"].as_array().into_iter().flatten() {
        let label = question["label"].as_str().unwrap_or_default();
        let mut said = said.iter().filter(|(words, _)| label.starts_with(words));
        let first = question["options"][0].as_str().unwrap_or(other);
        let answer = said.next().map_or(first, |(_, answer)| answer);
        let answer = json!({ "key": question["key"], "answer": answer });
        app.call("applicant.answer", answer).await?;
    }
    app.start(&id).await?;
    Ok((app, employer, id))
}

async fn at_nice(skill: &str, has_relatives: &str) -> Outcome<(App, FakeLlm, Value)> {
    let relatives = [(RELATIVES, has_relatives)];
    answering(NICE, &[&relatives[..], &SAID_TO_NICE].concat(), skill).await
}

fn presses(employer: &FakeLlm) -> usize {
    let asked = employer.requests().into_iter();
    asked.filter(|one| one.path.starts_with(NICE_SENDS)).count()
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
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}

#[tokio::test]
async fn r11_9_an_answer_of_0_is_typed_before_the_app_presses_submit() -> Outcome {
    let (app, employer, id) = at_nice("Kafka", "No").await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(presses(&employer), 1, "the app pressed nothing: {run:#}");
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}

#[tokio::test]
async fn r11_32_a_menu_that_shows_another_answer_than_the_plan_stops_the_press() -> Outcome {
    let (app, employer, id) = at_nice("Kafka", "Yes").await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(presses(&employer), 0, "the app pressed Submit: {run:#}");
    let ended = [&run["status"], &run["code"], &run["detail"]];
    assert_eq!(ended, ["failed", "field_not_filled", RELATIVES]);
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}

#[tokio::test]
async fn r11_32_a_required_field_that_the_candidate_emptied_stops_the_press() -> Outcome {
    let takes_long_to_type = "Kafka, ".repeat(30);
    let (app, employer, id) = at_nice(&takes_long_to_type, "No").await?;
    let page = app.given_away(&id, |answers| answers["left"] == 1).await?;
    let click = |action: &str, held: bool| json!({ "type": "mouse", "action": action, "x": 0.002, "y": 0.5, "held": held, "wheel": 0.0 });
    let press = |down: bool, key: &str, by: u8| json!({ "type": "key", "down": down, "key": key, "code": key, "key_code": by });
    let mut events = vec![click("mousePressed", true), click("mouseReleased", false)];
    let to_the_first_name = [("Tab", 9); 5];
    for (key, by) in to_the_first_name.into_iter().chain([("Backspace", 8)]) {
        events.extend([press(true, key, by), press(false, key, by)]);
    }
    let input = json!({ "page": page, "events": events });
    app.call("browser.input", input).await?;
    app.call("browser.hand_back", json!({ "page": page }))
        .await?;

    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    assert_eq!(presses(&employer), 0, "the app pressed Submit: {run:#}");
    let ended = [&run["status"], &run["code"], &run["detail"]];
    assert_eq!(ended, ["failed", "field_not_filled", "First Name"]);
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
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
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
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
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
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
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}

/// What each menu of DoorDash's form shows, by the first words of its question.
const SHOWN_AT_DOORDASH: [(&str, &str); 15] = [
    ("Country", "+91"),
    ("Location (City)", "Brooklyn Park, Minnesota, United States"),
    ("Will you be able to perform", "Yes"),
    ("Are you legally authorized", "No"),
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
    let (app, _employer, id) = answering(form, &SHOWN_AT_DOORDASH, "").await?;
    let form = app.ended(&id).await?;
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await?;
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
    let mut sent = employer.requests().into_iter();
    let sent = sent.find(|one| one.path.starts_with("/templates/"));
    let run = &form["runs"][0];
    assert!(sent.is_none(), "the app pressed Submit: {run:#}");
    let ended = [&run["status"], &run["code"], &run["detail"]];
    assert_eq!(ended, ["failed", "field_not_filled", "Date"]);
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}

/// Extreme Networks' form on Lever, with its list of places open. Lever's own script takes the place when
/// the mouse goes down and takes the options out of the page before the mouse comes up. The recording has
/// no script, so this one does the same.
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

#[tokio::test]
async fn r11_33_the_places_that_a_field_offers_are_no_part_of_its_question() -> Outcome {
    let (app, _employer, id) = posted(LEVER).await?;
    app.start(&id).await?;
    app.ended(&id).await?;
    let applicant = app.call("applicant.get", json!({})).await?;
    let asked = applicant["questions"].as_array().into_iter().flatten();
    let asked: Vec<_> = asked.filter_map(|one| one["label"].as_str()).collect();
    let mut places = asked.iter().filter(|label| label.contains("location"));
    assert_eq!(places.next(), Some(&"Current location"), "{asked:#?}");
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}

#[tokio::test]
async fn r11_9_an_option_that_leaves_the_page_when_the_mouse_goes_down_is_picked() -> Outcome {
    let mut own = facts();
    own["phone"] = json!("+91 9876543210");
    own["city"] = json!("Puna");
    own["region"] = json!("Himachal Pradesh");
    own["country"] = json!("IN");
    let (app, _employer, id) = answering_as(own, LEVER, &[], "60000").await?;
    let form = app.ended(&id).await?;
    let run = &form["runs"][0];
    let ended = [&run["status"], &run["code"]];
    assert_eq!(ended, ["unconfirmed", "submit_unconfirmed"], "{run:#}");
    let place = answered(&form, "Current location");
    assert_eq!(
        place,
        ["posting", "Puna, Una, Himachal Pradesh, IND", "filled"]
    );
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}

/// Lever puts "Race" and all its choices in a `label`, and each choice in a `label` of its own.
#[tokio::test]
async fn r11_5_a_question_in_a_label_around_the_labels_of_its_choices_is_declined() -> Outcome {
    let mut own = facts();
    own["phone"] = json!("+91 9876543210");
    own["city"] = json!("Puna");
    own["region"] = json!("Himachal Pradesh");
    own["country"] = json!("IN");
    let (app, _employer, id) = answering_as(own, LEVER, &[], "60000").await?;
    let form = app.ended(&id).await?;
    let race = answered(&form, "Race");
    let declined = ["rule", "Decline to self-identify", "filled"];
    assert_eq!(race, declined, "{:#}", form["answers"]);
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
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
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
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}

/// The record names each choice once, with the answer that the form holds.
#[tokio::test]
async fn r11_9_a_choice_that_a_form_draws_over_a_hidden_radio_gets_its_answer() -> Outcome {
    let form = include_str!("../../../fixtures/apply/workable-drawn-radios.html");
    let (app, _employer, id) = answering(form, &[], "60000").await?;
    let form = app.ended(&id).await?;
    let adult = "Are you at least 18 years of age?";
    let pay = "Would you be comfortable with a compensation up to 1000 USD?";
    let heard = "How did you hear about SupportYourApp?";
    let shown = [adult, pay, heard].map(|label| {
        let answers = form["answers"].as_array().into_iter().flatten();
        let rows = answers.filter(|one| one["label"] == label);
        let rows = rows.map(|one| [&one["source"], &one["answer"], &one["state"]]);
        rows.collect::<Vec<_>>()
    });
    let wanted = [
        ["rule", "Yes", "filled"],
        ["candidate", "YES", "filled"],
        ["rule", "Other", "filled"],
    ];
    assert_eq!(shown, wanted.map(|one| vec![one]), "{:#}", form["answers"]);
    app.ctx.browser.close().await;
    chrome_is_gone(app.folder.path()).await
}
