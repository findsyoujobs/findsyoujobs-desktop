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
const PAGE: [(&str, &str); 1] = [("Content-Type", "text/html; charset=utf-8")];
const RESUME: &str = "\
# Asha Verma

asha@example.com | +91 98765 43210 | Pune, India

## Experience

**Senior engineer, Brightwater, Mar 2021 - Present**

- Moved 40 services to Kafka with no lost message
";
const PUNE_BY_THE_RESUME: [&str; 3] = [""; 3];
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

    async fn closed(self) -> Outcome {
        self.ctx.browser.close().await;
        chrome_is_gone(self.folder.path()).await
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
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

    /// Queues the form of an application and waits until the run ends.
    async fn applied(&self, id: &Value) -> Outcome<Value> {
        self.filled(id, |form| form["going"].is_null()).await
    }

    /// Queues the form of an application and waits until its record is as `is_it` says.
    async fn filled(&self, id: &Value, is_it: impl Fn(&Value) -> bool) -> Outcome<Value> {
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
        self.soon(None, is_filling).await?;
        let mut waits = self.seam.waits();
        let is_there = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let form = self.call("apply.get", json!({ "id": id })).await?;
                if is_it(&form) {
                    return Ok(form);
                }
                select! {
                    changed = events.recv() => drop(changed?),
                    begun = waits.changed() => begun?,
                }
            }
        };
        self.soon(Some(Duration::from_mins(1)), is_there).await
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

/// InMobi's form drew no resume after the app put it in, and its file input still held it.
async fn never_goes_out_without_its_resume(form: &'static str) -> Outcome {
    let app = App::ready().await?;
    let (employer, id) = application_on(&app, form, "").await?;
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

/// An application on the recording of a real form, for a posting in `place`, and the server that plays it.
async fn application_on(app: &App, form: &'static str, place: &str) -> Outcome<(FakeLlm, Value)> {
    let employer = FakeLlm::start().await?;
    employer.otherwise(move |_| Reply::new(200, &PAGE).chunk(form));
    let posting = format!("{}{POSTING}", employer.url());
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
    let form = app.filled(&id, is_answered).await?;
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
            false => question["options"].get(0).cloned().unwrap_or(json!("No")),
        };
        let answer = json!({ "key": question["key"], "answer": answer });
        app.call("applicant.answer", answer).await?;
    }
    let form = app.applied(&id).await?;
    let state = city(&form).ok_or("the record has no city")?["state"].clone();
    assert_eq!(state, "failed");
    let open = open_questions(&app).await?.into_iter();
    let asked = open.map(|one| one["label"].clone()).collect();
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
    assert_eq!(asked, [asks]);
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
    assert_eq!(asked, [asks]);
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
