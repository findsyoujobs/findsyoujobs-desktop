//! The autopilot tick (`coding-agent/specs/11-applier.md`, section 5.8): a real store on the disk, the real queue, and a
//! server that answers as the model would. A program stands in for Chrome and opens no page, so each form ends before
//! its first page. `tests/apply.rs` takes autopilot through a recorded form.
//! The app has no pipe to Chrome on Windows yet, so these run on macOS and Linux.
#![cfg(unix)]

#[path = "common/model.rs"]
mod model;
#[path = "../../cdp/tests/program/mod.rs"]
mod program;

use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use findsyoujobs_core::apply;
use findsyoujobs_core::autopilot;
use findsyoujobs_core::browser::Host;
use findsyoujobs_core::clock::{Clock, Deadline, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Caller, Ctx, Dispatcher, call};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use findsyoujobs_store::{Connection, Store, onboarding};
use model::{connect_to, streamed};
use program::write_program;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::task::JoinHandle;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const NOW: i64 = 1_798_102_800_000;
const HALF_AN_HOUR: Duration = Duration::from_mins(30);
const MINUTE: Duration = Duration::from_mins(1);
const TOO_LONG: Deadline = Deadline::lasting(Duration::from_secs(30));
const TAILORED: &str = r#"{"lines":[{"id":1}],"notes":[]}"#;
const RESUME: &str = "\
# Asha Verma

asha@example.com | +91 98765 43210 | Pune, India

## Experience

**Senior engineer, Brightwater, Mar 2021 - Present**

- Moved 40 services to Kafka with no lost message
";
/// Ends at once, or stands still while a file says so.
const NO_CHROME: &str =
    "#!/bin/sh\n[ -e \"$0.hangs\" ] && exec sleep 60\necho 'no line' >&2\nexit 3\n";

fn engineer(title: &str) -> ScannedJob {
    ScannedJob {
        canonical_url: Some(format!(
            "https://boards.greenhouse.io/kelpie/{}",
            title.replace(' ', "-")
        )),
        fingerprint: None,
        title: title.to_owned(),
        company: "Kelpie Pay".to_owned(),
        location_text: "Pune".to_owned(),
        workplace: "onsite",
        description: "We run payments on Kafka and Postgres.".to_owned(),
        posted_at: Some(NOW),
        posted_text: String::new(),
        pay: Pay::default(),
        source: "greenhouse",
        board_url: None,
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
    dispatcher: Dispatcher,
    tasks: Vec<JoinHandle<()>>,
    chromes: Vec<PathBuf>,
    folder: TempDir,
}

impl App {
    /// Starts the app as its own launch does, without the loop of autopilot.
    async fn on(
        folder: TempDir,
        fake: FakeLlm,
        secrets: Secrets,
        chromes: Vec<PathBuf>,
        now: i64,
    ) -> Outcome<Self> {
        let (clock, seam) = Clock::seam(now, 0);
        let (of_chrome, _) = Clock::seam(now, 0);
        let store = Arc::new(Store::open(folder.path())?);
        let ctx = Ctx {
            secrets,
            browser: Arc::new(Host::new(
                chromes.clone(),
                folder.path(),
                Arc::new(of_chrome),
            )),
            ..Ctx::new(folder.path().to_owned(), store, Arc::new(clock))?
        };
        ctx.runner.recover().await?;
        apply::recover(&ctx).await?;
        Ok(Self {
            tasks: vec![tokio::spawn(dispatch_loop(ctx.clone()))],
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            fake,
            ctx,
            seam,
            chromes,
            folder,
        })
    }

    async fn in_folder(folder: TempDir, chromes: Vec<PathBuf>) -> Outcome<Self> {
        let fake = FakeLlm::start().await?;
        let app = Self::on(folder, fake, Secrets::in_memory()?, chromes, NOW).await?;
        connect_to(&app.fake, &app.ctx).await?;
        for kind in ["extract", "score", "mail"] {
            app.call("llm.routes.set", json!({ "kind": kind })).await?;
        }
        let resume =
            json!({ "markdown": RESUME, "source_format": "typed", "source_filename": null });
        app.call("resume.save", resume).await?;
        let done = |db: &_| onboarding::set_step(db, "done");
        app.ctx.store.write(done).await?;
        app.submits_on_autopilot(true).await?;
        app.fake.otherwise(|_| streamed(TAILORED));
        Ok(app)
    }

    /// The app of a candidate who finished onboarding and said yes to autopilot, on a computer with no Chrome. Each form ends with that.
    async fn ready() -> Outcome<Self> {
        Self::in_folder(TempDir::new()?, Vec::new()).await
    }

    /// The same, with a Chrome that gives no answer. `hangs` says whether it stands still or ends at once.
    async fn with_a_broken_chrome(hangs: bool) -> Outcome<Self> {
        let folder = TempDir::new()?;
        let chrome = folder.path().join("no-chrome");
        write_program(&chrome, NO_CHROME)?;
        if hangs {
            fs::write(chrome.with_extension("hangs"), "")?;
        }
        Self::in_folder(folder, vec![chrome]).await
    }

    fn watched(mut self) -> Self {
        self.tasks
            .push(tokio::spawn(autopilot::watch(self.ctx.clone())));
        self
    }

    /// Ends the app in the middle of its work, as a crash does, and starts it again at `now`.
    async fn restarted(self, now: i64) -> Outcome<Self> {
        for task in &self.tasks {
            task.abort();
        }
        self.ctx.store.close()?;
        let secrets = self.ctx.secrets.clone();
        Self::on(self.folder, self.fake, secrets, self.chromes, now).await
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
    }

    async fn does(&self, action: &str, id: &str) -> Outcome {
        self.call(action, json!({ "id": id })).await?;
        Ok(())
    }

    async fn submits_on_autopilot(&self, is_on: bool) -> Outcome {
        self.call("settings.update", json!({ "autopilot_apply": is_on }))
            .await?;
        Ok(())
    }

    async fn sql(&self, sql: &'static str, id: &str) -> Outcome {
        let id = id.to_owned();
        let write = move |db: &Connection| Ok(db.execute(sql, [id])?);
        assert_eq!(self.ctx.store.write(write).await?, 1, "{sql}");
        Ok(())
    }

    /// Keeps a job as a scan does, with a score, and returns its id.
    async fn keeps(&self, job: ScannedJob, score: Option<u8>) -> Outcome<String> {
        let keep = move |db: &Connection| {
            let id = jobs::insert(db, &job, NOW)?;
            db.execute("UPDATE jobs SET score = ?2 WHERE id = ?1", (&id, score))?;
            Ok(id)
        };
        Ok(self.ctx.store.write(keep).await?)
    }

    async fn job(&self, title: &str, score: u8) -> Outcome<String> {
        self.keeps(engineer(title), Some(score)).await
    }

    async fn texts(&self, sql: &'static str) -> Outcome<Vec<String>> {
        let read = move |db: &Connection| {
            let mut query = db.prepare(sql)?;
            let rows = query.query_map([], |row| row.get(0))?;
            Ok(rows.collect::<Result<Vec<String>, _>>()?)
        };
        Ok(self.ctx.store.read(read).await?)
    }

    /// The title of each job that has an application, and who started it, in the order they started.
    async fn started(&self) -> Outcome<Vec<String>> {
        self.texts(
            "SELECT job.title || ' by ' || e.made_by FROM application_events AS e
                JOIN applications AS a ON a.id = e.application_id JOIN jobs AS job ON job.id = a.job_id
                WHERE e.kind = 'started' ORDER BY e.rowid",
        )
        .await
    }

    /// The title of the job of each form that the app began, in their order.
    async fn forms(&self) -> Outcome<Vec<String>> {
        self.texts(
            "SELECT job.title FROM apply_runs AS run JOIN applications AS a ON a.id = run.application_id
                JOIN jobs AS job ON job.id = a.job_id ORDER BY run.rowid",
        )
        .await
    }

    async fn application_of(&self, job: &str) -> Outcome<String> {
        let list = self.call("applications.list", json!({})).await?;
        let cards = list["applications"].as_array().ok_or("no list")?;
        let card = cards.iter().find(|card| card["job_id"] == job);
        let id = card.and_then(|card| card["id"].as_str());
        Ok(id.ok_or("the job has no application")?.to_owned())
    }

    async fn card(&self, job: &str) -> Outcome<Value> {
        let id = self.application_of(job).await?;
        let found = self.call("applications.get", json!({ "id": id })).await?;
        Ok(found["card"].clone())
    }

    /// Gives the loops time to do all they do at this moment of the test's clock.
    async fn quiet(&self) -> Outcome {
        for _ in 0..50 {
            tokio::task::yield_now().await;
            self.ctx.store.write(|_| Ok(())).await?;
            self.ctx.store.read(|_| Ok(())).await?;
        }
        Ok(())
    }

    async fn until(&self, what: &str, is_it: impl AsyncFn(&Self) -> Outcome<bool>) -> Outcome {
        let wait = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                if is_it(self).await? {
                    return Ok::<_, Box<dyn Error>>(());
                }
                events.recv().await?;
            }
        };
        let ended = Clock::start(0).within(TOO_LONG, wait).await;
        ended.map_err(|late| format!("{late}: {what}"))??;
        self.quiet().await
    }

    /// Waits until the app began this many forms and none goes on.
    async fn has_filled(&self, number: usize) -> Outcome<Vec<String>> {
        let what = format!("{number} forms");
        self.until(&what, async |app| {
            let open = app.open("apply").await?;
            Ok(open == 0 && app.forms().await?.len() >= number)
        })
        .await?;
        self.forms().await
    }

    /// How many operations of `kind` have not ended.
    async fn open(&self, kind: &str) -> Outcome<u64> {
        let input = json!({ "kind": kind, "states": ["queued", "running", "waiting"] });
        let list = self.call("operations.list", input).await?;
        Ok(list["total"].as_u64().ok_or("no number")?)
    }

    /// From now on the model provider gives this answer, until the returned word is false.
    fn answers(&self, reply: impl Fn() -> Reply + Send + Sync + 'static) -> Arc<AtomicBool> {
        let does = Arc::new(AtomicBool::new(true));
        let asked = Arc::clone(&does);
        self.fake
            .otherwise(move |_| match asked.load(Ordering::Relaxed) {
                true => reply(),
                false => streamed(TAILORED),
            });
        does
    }

    /// From now on the model provider asks to wait for `span`, until the returned word is false.
    fn uses_up_the_plan(&self, span: Duration) -> Arc<AtomicBool> {
        let seconds = span.as_secs().to_string();
        self.answers(move || Reply::new(429, &[("retry-after", &seconds)]).chunk("{}"))
    }

    /// Waits until this many resumes wait for the model provider.
    async fn has_waiting_resumes(&self, number: u64) -> Outcome {
        self.until("resumes that wait", async |app| {
            let waiting = json!({ "kind": "tailor", "states": ["waiting"] });
            Ok(app.call("operations.list", waiting).await?["total"] == number)
        })
        .await
    }

    async fn passes(&self, span: Duration) -> Outcome {
        self.seam.run(span);
        self.quiet().await
    }

    /// Lets the test's clock run, 10 s at a time, until it is so.
    async fn runs_until(&self, what: &str, is_it: impl AsyncFn(&Self) -> Outcome<bool>) -> Outcome {
        let wait = async {
            while !is_it(self).await? {
                self.passes(Duration::from_secs(10)).await?;
            }
            Ok::<_, Box<dyn Error>>(())
        };
        let ended = Clock::start(0).within(TOO_LONG, wait).await;
        ended.map_err(|late| format!("{late}: {what}"))?
    }

    /// The state of each operation that writes a resume, in their order.
    async fn writings(&self) -> Outcome<Vec<String>> {
        self.texts("SELECT state FROM operations WHERE kind = 'tailor' ORDER BY rowid")
            .await
    }

    async fn has_written_2_resumes_and_opened_1_form(&self) -> Outcome {
        self.until("2 resumes and 1 open form", async |app| {
            let written = app.texts("SELECT id FROM documents").await?.len();
            Ok(written == 2 && app.forms().await?.len() == 1)
        })
        .await
    }

    async fn changes_their_resume(&self) -> Outcome {
        let changed = RESUME.replace("40 services", "41 services");
        let resume =
            json!({ "markdown": changed, "source_format": "typed", "source_filename": null });
        self.call("resume.save", resume).await?;
        Ok(())
    }

    /// Waits until the 1 form that the app has open stands still in Chrome.
    async fn has_a_form_open(&self) -> Outcome {
        self.until("1 open form", async |app| {
            let open = "SELECT 'open' FROM apply_runs WHERE ended_at IS NULL";
            Ok(app.texts(open).await?.len() == 1)
        })
        .await
    }
}

fn by_schedule(titles: &[&str]) -> Vec<String> {
    let by = |title: &&str| format!("{title} by schedule");
    titles.iter().map(by).collect()
}

#[tokio::test]
async fn r11_22_each_open_job_at_or_above_the_minimum_score_gets_1_application_and_1_form()
-> Outcome {
    let app = App::ready().await?;
    for at in 0..30 {
        app.job(&format!("Engineer {at}"), 75 + at % 20).await?;
    }
    app.job("Accountant", 74).await?;
    app.keeps(engineer("Unscored"), None).await?;
    let app = app.watched();

    let forms = app.has_filled(30).await?;
    let started = app.started().await?;
    assert_eq!(started.len(), 30, "{started:?}");
    assert!(
        started.iter().all(|one| one.ends_with("by schedule")),
        "{started:?}"
    );
    let different: BTreeSet<_> = forms.iter().collect();
    assert_eq!((forms.len(), different.len()), (30, 30), "{forms:?}");
    assert!(
        !forms
            .iter()
            .any(|one| ["Accountant", "Unscored"].contains(&&**one))
    );

    app.passes(HALF_AN_HOUR).await?;
    app.passes(HALF_AN_HOUR).await?;
    assert_eq!(app.started().await?.len(), 30, "a second look started more");
    assert_eq!(app.forms().await?.len(), 30, "a form went on 2 times");
    Ok(())
}

#[tokio::test]
async fn r11_48_the_best_score_goes_first() -> Outcome {
    let app = App::ready().await?;
    for (title, score) in [("Good", 80), ("Best", 97), ("Fair", 75), ("Better", 90)] {
        app.job(title, score).await?;
    }
    let (reply, reached, go) = Reply::stream().hold();
    app.fake.script(model::streamed_after(reply, TAILORED));
    let app = app.watched();
    reached.await?;
    assert_eq!(
        app.started().await?,
        by_schedule(&["Best", "Better", "Good", "Fair"])
    );
    go.send(()).map_err(|()| "the model call is gone")?;
    app.has_filled(4).await?;
    Ok(())
}

#[tokio::test]
async fn r11_48_the_tick_leaves_out_each_job_that_is_not_to_get_an_application() -> Outcome {
    let app = App::ready().await?;
    app.job("Fits", 80).await?;
    let no_date = ScannedJob {
        posted_at: None,
        trust_flags: r#"["no-posted-date"]"#.to_owned(),
        ..engineer("No date")
    };
    app.keeps(no_date, Some(79)).await?;

    let closed = app.job("Closed", 90).await?;
    app.sql("UPDATE jobs SET closed_at = 1 WHERE id = ?1", &closed)
        .await?;
    let trashed = app.job("Trashed", 90).await?;
    app.does("jobs.trash", &trashed).await?;
    let left_out = app.job("Left out", 90).await?;
    let miss = move |db: &_| jobs::set_fit(db, &left_out, Some(r#"["place"]"#), false);
    app.ctx.store.write(miss).await?;
    for (title, flag) in [
        ("Unpaid", r#"["red-flag-term:unpaid"]"#),
        ("Open link", r#"["insecure-url"]"#),
    ] {
        let flagged = ScannedJob {
            trust_flags: flag.to_owned(),
            ..engineer(title)
        };
        app.keeps(flagged, Some(90)).await?;
    }
    app.keeps(
        ScannedJob {
            canonical_url: None,
            ..engineer("No link")
        },
        Some(90),
    )
    .await?;
    app.keeps(
        ScannedJob {
            source: "reed",
            ..engineer("Board off")
        },
        Some(90),
    )
    .await?;
    app.call(
        "sources.set_enabled",
        json!({ "source": "reed", "is_enabled": false }),
    )
    .await?;
    for title in ["Applied", "Removed"] {
        let job = app.job(title, 90).await?;
        app.does("jobs.apply", &job).await?;
    }
    let removed = app.texts("SELECT a.id FROM applications AS a JOIN jobs ON jobs.id = job_id WHERE title = 'Removed'").await?;
    app.does("applications.remove", &removed[0]).await?;
    let twins = [
        app.job("Twin of applied", 90).await?,
        app.job("Twin of removed", 90).await?,
    ];
    let pair = move |db: &Connection| {
        for (twin, title) in twins.iter().zip(["Applied", "Removed"]) {
            db.execute(
                "INSERT INTO job_duplicates (id, job_id, other_job_id, detected_at)
                    SELECT ?2, ?1, id, 1 FROM jobs WHERE title = ?2",
                [twin.as_str(), title],
            )?;
        }
        Ok(())
    };
    app.ctx.store.write(pair).await?;
    let app = app.watched();

    assert_eq!(app.has_filled(2).await?, ["Fits", "No date"]);
    let started = app.started().await?;
    let by_itself: Vec<_> = started
        .iter()
        .filter(|one| one.ends_with("by schedule"))
        .collect();
    assert_eq!(by_itself, ["Fits by schedule", "No date by schedule"]);
    Ok(())
}

#[tokio::test]
async fn r11_22_the_minimum_score_is_a_setting() -> Outcome {
    let app = App::ready().await?;
    assert_eq!(
        app.call("settings.get", json!({})).await?["autopilot_min_score"],
        75
    );
    for refused in [49, 96, 77] {
        let set = app
            .call("settings.update", json!({ "autopilot_min_score": refused }))
            .await;
        assert_eq!(
            set.err().map(|error| error.code()),
            Some(ErrorCode::InvalidInput),
            "{refused}"
        );
    }
    app.call("settings.update", json!({ "autopilot_min_score": 90 }))
        .await?;
    app.job("Good", 89).await?;
    app.job("Great", 90).await?;
    let app = app.watched();
    assert_eq!(app.has_filled(1).await?, ["Great"]);
    assert_eq!(app.started().await?, by_schedule(&["Great"]));
    Ok(())
}

#[tokio::test]
async fn r11_15_with_the_switch_off_the_tick_takes_none_and_looks_once_it_is_on() -> Outcome {
    let app = App::ready().await?;
    app.submits_on_autopilot(false).await?;
    let job = app.job("Engineer", 90).await?;
    let app = app.watched();
    app.quiet().await?;
    app.passes(HALF_AN_HOUR).await?;
    assert_eq!(app.started().await?, [""; 0]);

    app.does("jobs.apply", &job).await?;
    let as_schedule = Ctx {
        caller: Caller::Schedule,
        ..app.ctx.clone()
    };
    let input = json!({ "id": app.application_of(&job).await? });
    let refused = call(ACTIONS, as_schedule, "apply.start", input).await;
    assert_eq!(
        refused.err().map(|error| error.code()),
        Some(ErrorCode::AutopilotOff)
    );

    app.job("Another", 90).await?;
    app.submits_on_autopilot(true).await?;
    assert_eq!(app.has_filled(1).await?, ["Another"]);
    Ok(())
}

#[tokio::test]
async fn r4_24_the_tick_takes_none_before_the_end_of_onboarding() -> Outcome {
    let app = App::ready().await?;
    let not_done = |db: &_| onboarding::set_step(db, "wanted");
    app.ctx.store.write(not_done).await?;
    app.job("Engineer", 90).await?;
    let app = app.watched();
    app.quiet().await?;
    assert_eq!(app.started().await?, [""; 0]);
    let done = |db: &_| onboarding::set_step(db, "done");
    app.ctx.store.write(done).await?;
    app.passes(HALF_AN_HOUR).await?;
    assert_eq!(app.has_filled(1).await?, ["Engineer"]);
    Ok(())
}

#[tokio::test]
async fn r11_22_the_tick_looks_again_after_30_minutes_and_after_a_sleep() -> Outcome {
    let app = App::ready().await?.watched();
    app.quiet().await?;
    app.job("First", 90).await?;
    app.passes(HALF_AN_HOUR.saturating_sub(MINUTE)).await?;
    assert_eq!(app.started().await?, [""; 0], "it looked too early");
    app.passes(MINUTE).await?;
    assert_eq!(app.has_filled(1).await?, ["First"]);

    app.job("Second", 90).await?;
    app.seam.sleep(Duration::from_hours(2));
    app.ctx.clock.wake();
    assert_eq!(app.has_filled(2).await?, ["First", "Second"]);
    Ok(())
}

#[tokio::test]
async fn r11_49_no_form_starts_while_the_plan_is_used_up() -> Outcome {
    let app = App::ready().await?;
    let is_used_up = app.uses_up_the_plan(Duration::from_hours(2));
    let jobs = [app.job("One", 91).await?, app.job("Two", 90).await?];
    let app = app.watched();
    app.has_waiting_resumes(2).await?;
    is_used_up.store(false, Ordering::Relaxed);
    for _ in 0..3 {
        app.passes(HALF_AN_HOUR).await?;
    }
    assert_eq!(app.forms().await?, [""; 0]);
    for job in &jobs {
        let card = app.card(job).await?;
        let stands = [&card["form"], &card["needs_user"], &card["is_settled"]];
        assert_eq!(json!(stands), json!(["filling", false, false]), "{card:#}");
    }
    app.passes(HALF_AN_HOUR).await?;
    assert_eq!(app.has_filled(2).await?.len(), 2);
    assert_eq!(app.started().await?.len(), 2);
    Ok(())
}

#[tokio::test]
async fn r11_49_a_crash_between_the_resume_and_the_form_starts_1_form() -> Outcome {
    let app = App::ready().await?;
    let (reply, reached, go) = Reply::stream().hold();
    app.fake.script(model::streamed_after(reply, TAILORED));
    app.job("Engineer", 90).await?;
    let mut app = app.watched();
    reached.await?;
    if let Some(autopilot) = app.tasks.pop() {
        autopilot.abort();
    }
    go.send(()).map_err(|()| "the model call is gone")?;
    app.until("the resume", async |app| Ok(app.open("tailor").await? == 0))
        .await?;
    assert_eq!(app.forms().await?, [""; 0]);

    let app = app.restarted(NOW + 60_000).await?;
    app.quiet().await?;
    assert_eq!(app.forms().await?, [""; 0], "only the tick starts it");
    let app = app.watched();
    assert_eq!(app.has_filled(1).await?, ["Engineer"]);
    let app = app.restarted(NOW + 120_000).await?.watched();
    app.quiet().await?;
    app.passes(HALF_AN_HOUR).await?;
    assert_eq!(app.forms().await?, ["Engineer"]);
    assert_eq!(app.started().await?, by_schedule(&["Engineer"]));
    Ok(())
}

#[tokio::test]
async fn r11_49_a_form_that_a_crash_cut_off_goes_on_only_with_the_switch_on() -> Outcome {
    for (is_on, forms) in [(true, 2), (false, 1)] {
        let app = App::with_a_broken_chrome(true).await?;
        app.job("Engineer", 90).await?;
        let app = app.watched();
        app.has_a_form_open().await?;
        for task in &app.tasks {
            task.abort();
        }
        let set = move |db: &Connection| {
            Ok(db.execute("UPDATE settings SET autopilot_apply = ?1", [is_on])?)
        };
        app.ctx.store.write(set).await?;
        let app = app.restarted(NOW + 60_000).await?.watched();
        app.quiet().await?;
        if is_on {
            app.has_a_form_open().await?;
        }
        assert_eq!(app.forms().await?.len(), forms, "the switch is on: {is_on}");
        assert_eq!(app.open("apply").await?, u64::from(is_on));
    }
    Ok(())
}

/// Autopilot begins to start the applications of 30 jobs, and the test goes on in the middle of that.
async fn in_the_middle_of_a_look() -> Outcome<App> {
    let app = App::ready().await?;
    for at in 0..30 {
        app.job(&format!("Engineer {at}"), 75 + at % 20).await?;
    }
    let app = app.watched();
    let mut events = app.ctx.events.subscribe();
    while app.started().await?.is_empty() {
        events.recv().await?;
    }
    Ok(app)
}

#[tokio::test]
async fn r11_22_a_restart_in_the_middle_of_a_look_starts_no_job_twice() -> Outcome {
    let app = in_the_middle_of_a_look().await?;
    let app = app.restarted(NOW + 60_000).await?;
    let begun = app.started().await?.len();
    assert!((1..30).contains(&begun), "the look had {begun} jobs");
    let app = app.watched();
    let forms = app.has_filled(30).await?;
    let different: BTreeSet<_> = forms.iter().collect();
    assert_eq!((forms.len(), different.len()), (30, 30), "{forms:?}");
    assert_eq!(app.started().await?.len(), 30);
    Ok(())
}

#[tokio::test]
async fn r11_15_the_switch_off_in_the_middle_of_a_look_starts_no_further_job() -> Outcome {
    let app = in_the_middle_of_a_look().await?;
    app.submits_on_autopilot(false).await?;
    let begun = app.started().await?;
    assert!(begun.len() < 30, "the look was over");
    app.quiet().await?;
    app.passes(HALF_AN_HOUR).await?;
    assert_eq!(app.started().await?, begun);
    assert_eq!(app.open("apply").await?, 0);
    Ok(())
}

#[tokio::test]
async fn r11_22_a_form_that_may_be_out_or_has_a_receipt_gets_no_second_one() -> Outcome {
    const IS_PRESSED: &str = "UPDATE apply_runs SET status = 'submitting', submitted_at = 1
        WHERE application_id = ?1";
    const MAY_BE_OUT: &str = "UPDATE apply_runs SET status = 'unconfirmed', submitted_at = 1
        WHERE application_id = ?1";
    const HAS_A_RECEIPT: &str =
        "UPDATE applications SET stage = 'applied', applied_at = 1 WHERE id = ?1";
    for (hangs, happens, form) in [
        (true, IS_PRESSED, json!("unconfirmed")),
        (false, MAY_BE_OUT, json!("unconfirmed")),
        (false, HAS_A_RECEIPT, Value::Null),
    ] {
        let app = App::with_a_broken_chrome(hangs).await?;
        let job = app.job("Engineer", 90).await?;
        let app = app.watched();
        app.until("the first form", async |app| {
            Ok(app.forms().await?.len() == 1 && (hangs || app.open("apply").await? == 0))
        })
        .await?;
        app.sql(happens, &app.application_of(&job).await?).await?;
        let app = app.restarted(NOW + 60_000).await?.watched();
        app.quiet().await?;
        assert_eq!(app.card(&job).await?["form"], form, "{happens}");
        for is_on in [false, true] {
            app.passes(HALF_AN_HOUR).await?;
            app.submits_on_autopilot(is_on).await?;
        }
        app.quiet().await?;
        assert_eq!(app.forms().await?, ["Engineer"], "{happens}");
        assert_eq!(app.started().await?, by_schedule(&["Engineer"]));
    }
    Ok(())
}

#[tokio::test]
async fn r11_48_the_history_keeps_why_autopilot_took_a_job() -> Outcome {
    let app = App::ready().await?;
    let by_hand = app.job("By hand", 90).await?;
    app.does("jobs.apply", &by_hand).await?;
    let by_itself = app.job("By itself", 86).await?;
    let app = app.watched();
    app.has_filled(1).await?;
    app.sql("UPDATE jobs SET score = 60 WHERE id = ?1", &by_itself)
        .await?;
    app.call("settings.update", json!({ "autopilot_min_score": 95 }))
        .await?;
    for (job, by, why) in [
        (by_hand, "user", Value::Null),
        (
            by_itself,
            "schedule",
            json!({ "score": 86, "min_score": 75 }),
        ),
    ] {
        let input = json!({ "id": app.application_of(&job).await? });
        let found = app.call("applications.get", input).await?;
        let history = found["history"].as_array().ok_or("no history")?;
        let started = history.iter().find(|event| event["kind"] == "started");
        let started = started.ok_or("no start")?;
        assert_eq!(
            [&started["made_by"], &started["picked"]],
            [&json!(by), &why]
        );
    }
    Ok(())
}

#[tokio::test]
async fn r11_49_the_switch_stops_the_open_form_and_lets_all_go_on_later() -> Outcome {
    let app = App::with_a_broken_chrome(true).await?;
    for (title, score) in [("One", 93), ("Two", 92), ("Three", 91)] {
        app.job(title, score).await?;
    }
    let app = app.watched();
    app.until("3 resumes", async |app| {
        let written = app.texts("SELECT id FROM documents").await?.len();
        Ok(written == 3 && app.forms().await?.len() == 1)
    })
    .await?;
    assert_eq!(
        app.open("apply").await?,
        1,
        "autopilot fills 1 form at a time"
    );

    app.submits_on_autopilot(false).await?;
    app.until(
        "no open form",
        async |app| Ok(app.open("apply").await? == 0),
    )
    .await?;
    app.passes(HALF_AN_HOUR).await?;
    assert_eq!(
        app.forms().await?.len(),
        1,
        "a form started with the switch off"
    );
    let ended = app.texts("SELECT status FROM apply_runs").await?;
    assert_eq!(ended, ["cancelled"]);
    let list = app.call("applications.list", json!({})).await?;
    let cards = list["applications"].as_array().ok_or("no list")?;
    assert!(
        cards
            .iter()
            .all(|card| card["needs_user"] == false && card["form"] != "filling"),
        "{cards:#?}"
    );

    fs::remove_file(app.chromes[0].with_extension("hangs"))?;
    app.submits_on_autopilot(true).await?;
    let forms = app.has_filled(4).await?;
    let different: BTreeSet<_> = forms.iter().collect();
    assert_eq!((forms.len(), different.len()), (4, 3), "{forms:?}");
    assert_eq!(app.started().await?.len(), 3);
    Ok(())
}

#[tokio::test]
async fn r11_49_a_form_whose_page_does_not_load_gets_3_tries_30_minutes_apart() -> Outcome {
    let app = App::with_a_broken_chrome(false).await?;
    let job = app.job("Engineer", 90).await?;
    let app = app.watched();
    for tries in 1..=2 {
        assert_eq!(app.has_filled(tries).await?.len(), tries);
        let code = app
            .texts("SELECT code FROM apply_runs ORDER BY rowid DESC LIMIT 1")
            .await?;
        assert_eq!(code, ["browser_failed"]);
        let card = app.card(&job).await?;
        assert_eq!(
            [&card["form"], &card["needs_user"]],
            [&json!("filling"), &json!(false)],
            "{card:#}"
        );
        app.passes(HALF_AN_HOUR.saturating_sub(MINUTE)).await?;
        assert_eq!(
            app.forms().await?.len(),
            tries,
            "the next try came too early"
        );
        app.passes(MINUTE).await?;
    }
    assert_eq!(app.has_filled(3).await?.len(), 3);
    for _ in 0..2 {
        app.passes(HALF_AN_HOUR).await?;
    }
    assert_eq!(app.forms().await?.len(), 3, "a fourth try");
    let card = app.card(&job).await?;
    assert_eq!(
        [&card["form"], &card["needs_user"]],
        [&json!("not_sent"), &json!(true)],
        "{card:#}"
    );
    Ok(())
}

#[tokio::test]
async fn r11_49_an_application_that_the_candidate_takes_or_removes_gets_no_form() -> Outcome {
    let app = App::ready().await?;
    let is_used_up = app.uses_up_the_plan(Duration::from_mins(10));
    let (taken, removed) = (app.job("Taken", 91).await?, app.job("Removed", 90).await?);
    let rejected = app.job("Rejected", 89).await?;
    let app = app.watched();
    app.has_waiting_resumes(3).await?;
    is_used_up.store(false, Ordering::Relaxed);
    app.does("apply.take_over", &app.application_of(&taken).await?)
        .await?;
    app.does("applications.remove", &app.application_of(&removed).await?)
        .await?;
    let moved = json!({ "id": app.application_of(&rejected).await?, "stage": "rejected" });
    app.call("applications.move", moved).await?;
    app.passes(Duration::from_mins(10)).await?;
    app.until(
        "the resumes",
        async |app| Ok(app.open("tailor").await? == 0),
    )
    .await?;
    app.passes(HALF_AN_HOUR).await?;
    assert_eq!(app.forms().await?, [""; 0]);
    assert_eq!(
        app.started().await?.len(),
        3,
        "a look took the removed job again"
    );
    Ok(())
}

#[tokio::test]
async fn r11_49_a_form_that_the_candidate_stopped_does_not_start_again() -> Outcome {
    let app = App::with_a_broken_chrome(true).await?;
    let job = app.job("Engineer", 90).await?;
    let app = app.watched();
    app.has_a_form_open().await?;
    let form = app
        .call(
            "apply.get",
            json!({ "id": app.application_of(&job).await? }),
        )
        .await?;
    let operation = form["going"]["operation_id"]
        .as_str()
        .ok_or("no operation")?;
    app.does("operations.cancel", operation).await?;
    app.until(
        "no open form",
        async |app| Ok(app.open("apply").await? == 0),
    )
    .await?;
    app.passes(HALF_AN_HOUR).await?;
    app.passes(HALF_AN_HOUR).await?;
    assert_eq!(app.forms().await?, ["Engineer"]);
    assert_eq!(app.card(&job).await?["form"], "stopped");
    Ok(())
}

#[tokio::test]
async fn r11_49_a_form_that_the_candidate_starts_is_not_started_again_by_the_tick() -> Outcome {
    let app = App::ready().await?;
    let is_used_up = app.uses_up_the_plan(Duration::from_mins(5));
    let job = app.job("Engineer", 90).await?;
    let app = app.watched();
    app.has_waiting_resumes(1).await?;
    is_used_up.store(false, Ordering::Relaxed);
    app.does("apply.start", &app.application_of(&job).await?)
        .await?;
    app.passes(Duration::from_mins(5)).await?;
    app.until("the resume", async |app| Ok(app.open("tailor").await? == 0))
        .await?;
    app.until("the form", async |app| Ok(app.open("apply").await? == 0))
        .await?;
    app.passes(HALF_AN_HOUR).await?;
    let asked = app
        .texts("SELECT requested_by FROM operations WHERE kind = 'apply'")
        .await?;
    assert_eq!(asked, ["user"]);
    Ok(())
}

#[tokio::test]
async fn r11_49_a_form_gets_a_new_resume_when_the_candidate_changed_their_own() -> Outcome {
    let app = App::with_a_broken_chrome(true).await?;
    for (title, score) in [("One", 92), ("Two", 91)] {
        app.job(title, score).await?;
    }
    let app = app.watched();
    app.has_written_2_resumes_and_opened_1_form().await?;
    app.changes_their_resume().await?;
    let open = app
        .texts("SELECT id FROM operations WHERE kind = 'apply'")
        .await?;
    app.does("operations.cancel", &open[0]).await?;
    app.until("the second form", async |app| {
        Ok(app.forms().await?.len() == 2)
    })
    .await?;
    let is_new = "SELECT job.title || iif(d.resume_version = own.version, ' new', ' old')
        FROM apply_runs AS run JOIN documents AS d ON d.id = run.document_id
        JOIN applications AS a ON a.id = run.application_id JOIN jobs AS job ON job.id = a.job_id
        JOIN resume AS own ORDER BY run.rowid";
    let used = app.texts(is_new).await?;
    assert!(used[1].ends_with(" new"), "{used:?}");
    Ok(())
}

#[tokio::test]
async fn r11_49_a_resume_that_a_lost_line_stopped_gets_3_tries() -> Outcome {
    for comes_back in [true, false] {
        let app = App::ready().await?;
        let is_lost = app.answers(Reply::nothing);
        let job = app.job("Engineer", 90).await?;
        let app = app.watched();
        app.runs_until("a failed resume", async |app| {
            Ok(app.writings().await?.contains(&"failed".to_owned()))
        })
        .await?;
        let card = app.card(&job).await?;
        assert_eq!(
            [&card["form"], &card["needs_user"]],
            [&json!("filling"), &json!(false)],
            "{card:#}"
        );
        if comes_back {
            is_lost.store(false, Ordering::Relaxed);
            app.runs_until("a form", async |app| Ok(app.forms().await?.len() == 1))
                .await?;
            assert_eq!(app.writings().await?, ["failed", "succeeded"]);
            continue;
        }
        app.runs_until("3 failed resumes", async |app| {
            Ok(app.writings().await? == ["failed"; 3])
        })
        .await?;
        for _ in 0..3 {
            app.passes(HALF_AN_HOUR).await?;
        }
        assert_eq!(app.writings().await?, ["failed"; 3], "a fourth try");
        let card = app.card(&job).await?;
        let stands = [&card["resume"], &card["form"], &card["needs_user"]];
        assert_eq!(
            json!(stands),
            json!(["not_written", null, true]),
            "{card:#}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r11_49_a_resume_that_a_crash_cut_off_is_written_again() -> Outcome {
    let app = App::ready().await?;
    let (reply, reached, _go) = Reply::stream().hold();
    app.fake.script(reply);
    app.job("Engineer", 90).await?;
    let app = app.watched();
    reached.await?;
    let app = app.restarted(NOW + 60_000).await?;
    app.quiet().await?;
    assert_eq!(app.writings().await?, ["interrupted"]);
    let app = app.watched();
    assert_eq!(app.has_filled(1).await?, ["Engineer"]);
    assert_eq!(app.writings().await?, ["interrupted", "succeeded"]);
    assert_eq!(app.started().await?, by_schedule(&["Engineer"]));
    Ok(())
}

#[tokio::test]
async fn r11_49_a_new_resume_that_fails_is_not_asked_for_again() -> Outcome {
    let app = App::with_a_broken_chrome(true).await?;
    app.job("One", 92).await?;
    let second = app.job("Two", 91).await?;
    let app = app.watched();
    app.has_written_2_resumes_and_opened_1_form().await?;
    app.answers(|| Reply::new(400, &[]).chunk("{}"));
    app.changes_their_resume().await?;
    let open = app
        .texts("SELECT id FROM operations WHERE kind = 'apply'")
        .await?;
    app.does("operations.cancel", &open[0]).await?;
    app.until("a failed resume", async |app| {
        Ok(app.writings().await?.contains(&"failed".to_owned()))
    })
    .await?;
    for _ in 0..2 {
        app.passes(HALF_AN_HOUR).await?;
    }
    assert_eq!(
        app.writings().await?,
        ["succeeded", "succeeded", "failed"],
        "it asked again"
    );
    assert_eq!(
        app.forms().await?,
        ["One"],
        "the older resume went on a form"
    );
    let card = app.card(&second).await?;
    let stands = [&card["resume"], &card["form"], &card["needs_user"]];
    assert_eq!(
        json!(stands),
        json!(["out_of_date", null, true]),
        "{card:#}"
    );
    Ok(())
}

#[tokio::test]
async fn r11_50_the_list_says_when_autopilot_looks_and_how_many_it_started() -> Outcome {
    let app = App::ready().await?;
    let says = async |app: &App| {
        let list = app.call("applications.list", json!({})).await?;
        Ok::<_, Box<dyn Error>>(list["autopilot"].clone())
    };
    let looks = |last: i64, started: u32| json!({ "last_at": last, "next_at": last + 1_800_000, "started": started, "missing": null });
    assert_eq!(says(&app).await?, Value::Null, "it did not look yet");
    let by_hand = app.job("By hand", 90).await?;
    app.does("jobs.apply", &by_hand).await?;
    for title in ["One", "Two"] {
        app.job(title, 90).await?;
    }
    let app = app.watched();
    app.has_filled(2).await?;
    assert_eq!(says(&app).await?, looks(NOW, 2));

    let mut events = app.ctx.events.subscribe();
    app.passes(HALF_AN_HOUR).await?;
    let told = std::iter::from_fn(|| events.try_recv().ok());
    assert!(
        told.into_iter()
            .any(|event| matches!(event, Event::ApplicationsChanged)),
        "the window did not hear of the look"
    );
    assert_eq!(says(&app).await?, looks(NOW + 1_800_000, 2));

    app.call("llm.routes.set", json!({ "kind": "tailor" }))
        .await?;
    assert_eq!(says(&app).await?["missing"], "model");
    app.submits_on_autopilot(false).await?;
    assert_eq!(says(&app).await?, Value::Null);
    app.submits_on_autopilot(true).await?;
    app.passes(Duration::from_hours(24)).await?;
    assert_eq!(says(&app).await?["started"], 0);
    Ok(())
}
