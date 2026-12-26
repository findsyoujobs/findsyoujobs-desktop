//! The jobs of the list, scored by the real runner: a real store on the disk, and a server that
//! answers as the model would.

#[path = "common/model.rs"]
mod model;

use std::error::Error;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Deadline, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::llm::Tools;
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::{FakeLlm, Received, Reply};
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use findsyoujobs_store::{Store, StoreError};
use model::{connect_to, streamed, streamed_after};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

type Outcome = Result<(), Box<dyn Error>>;

const NOW: i64 = 1_798_102_800_000;
const DAY: i64 = 86_400_000;
const RESUME: &str =
    "# Asha Verma\n\nBackend engineer, Pune.\n\n- 6 years of Python and PostgreSQL";
/// The only folder where the app looks for command-line tools.
const TOOLS: &str = "tools";
const DUTIES: &str = "You own the billing service from its database to its screens. You talk to the \
    customers who use it every week, you write down what breaks for them, and you ship the fix \
    yourself. You review the work of 3 other engineers and you are on call 1 week in 6.";

fn text_of(score: u8) -> String {
    format!(
        "===SCORE===\n{score}\n===REASONS===\n- fit | You ran billing | \"own the billing service\"\n- gap | No on call work | \"on call 1 week in 6\"\n===BREAKDOWN===\nBackend, senior\n===FACTORS===\ncore_stack: 0.9 | Python\n"
    )
}

fn scored(score: u8) -> Reply {
    streamed(&text_of(score))
}

/// The first 4 calls of a run, which the model answers when the test says so.
struct Held {
    reached: Vec<oneshot::Receiver<()>>,
    go: Vec<oneshot::Sender<()>>,
}

impl Held {
    async fn reached(&mut self) -> Outcome {
        for reached in &mut self.reached {
            reached.await?;
        }
        Ok(())
    }

    fn release(self) -> Outcome {
        for go in self.go {
            go.send(()).map_err(|()| "the server let go of the reply")?;
        }
        Ok(())
    }
}

fn code<T>(outcome: Result<T, CoreError>) -> Option<ErrorCode> {
    outcome.err().map(|error| error.code())
}

/// The posting's title in a request to the model.
fn title(request: &Received) -> String {
    let body = request.json().unwrap_or_default();
    let text = body["messages"][1]["content"].as_str().unwrap_or_default();
    let line = text.lines().find_map(|line| line.strip_prefix("Title: "));
    line.unwrap_or_default().to_owned()
}

/// The score that the end of a title names, such as "Engineer 82".
fn by_title(request: &Received) -> Reply {
    let title = title(request);
    match title
        .rsplit(' ')
        .next()
        .and_then(|number| number.parse().ok())
    {
        Some(score) => scored(score),
        None => streamed("I can't score this job."),
    }
}

fn refused(status: u16) -> Reply {
    Reply::new(status, &[])
        .chunk(json!({ "error": { "code": status, "message": "no" } }).to_string())
}

/// 1 run of the app on a data folder, with its queue going.
struct App {
    fake: FakeLlm,
    ctx: Ctx,
    seam: Seam,
    dispatcher: Dispatcher,
    queue: JoinHandle<()>,
    folder: TempDir,
}

fn core(folder: &Path, secrets: Secrets) -> Result<(Ctx, Seam), Box<dyn Error>> {
    let (clock, seam) = Clock::seam(NOW, 0);
    let ctx = Ctx::new(
        folder.to_owned(),
        Arc::new(Store::open(folder)?),
        Arc::new(clock),
    )?;
    let tools = Arc::new(Tools::in_folders(folder.join(TOOLS).into(), folder));
    Ok((
        Ctx {
            secrets,
            tools,
            ..ctx
        },
        seam,
    ))
}

impl App {
    async fn on(folder: TempDir, fake: FakeLlm, secrets: Secrets) -> Result<Self, Box<dyn Error>> {
        let (ctx, seam) = core(folder.path(), secrets)?;
        ctx.runner.recover().await?;
        Ok(Self {
            queue: tokio::spawn(dispatch_loop(ctx.clone())),
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            fake,
            ctx,
            seam,
            folder,
        })
    }

    async fn empty() -> Result<Self, Box<dyn Error>> {
        let fake = FakeLlm::start().await?;
        fake.otherwise(by_title);
        Self::on(TempDir::new()?, fake, Secrets::in_memory()?).await
    }

    /// With a resume, a model that only scores, and 1 job for each title, the first one posted last.
    async fn with(titles: &[&str]) -> Result<Self, Box<dyn Error>> {
        let app = Self::empty().await?;
        connect_to(&app.fake, &app.ctx).await?;
        app.call("llm.routes.set", json!({ "kind": "extract" }))
            .await?;
        app.save(RESUME).await?;
        app.keep(titles).await?;
        Ok(app)
    }

    /// Stops the app with its work half done, then starts it again on the same data folder.
    async fn restarted(self) -> Result<Self, Box<dyn Error>> {
        self.queue.abort();
        self.ctx.store.close()?;
        Self::on(self.folder, self.fake, self.ctx.secrets.clone()).await
    }

    async fn keep(&self, titles: &[&str]) -> Result<(), StoreError> {
        let jobs: Vec<_> = (1..)
            .zip(titles)
            .map(|(age, title)| posting(title, NOW - age * 1_000, DUTIES))
            .collect();
        let keep = move |db: &_| {
            jobs.iter()
                .try_for_each(|job| jobs::insert(db, job, NOW).map(drop))
        };
        self.ctx.store.write(keep).await
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
    }

    async fn save(&self, resume: &str) -> Result<Value, CoreError> {
        let input =
            json!({ "markdown": resume, "source_format": "typed", "source_filename": null });
        self.call("resume.save", input).await
    }

    async fn run(&self, jobs: Value, most: u32) -> Result<Value, CoreError> {
        let input = json!({ "jobs": jobs, "most": most });
        self.call("scoring.run", input).await
    }

    /// Waits for the end of the run, and returns where the scoring stands then.
    async fn settled(&self) -> Result<Value, Box<dyn Error>> {
        self.until(|status| status["run"] == Value::Null).await
    }

    /// Asks where the scoring stands after each event, until `is_there` says so.
    async fn until(&self, is_there: impl Fn(&Value) -> bool) -> Result<Value, Box<dyn Error>> {
        let wait = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let status = self.call("scoring.status", json!({})).await?;
                if is_there(&status) {
                    return Ok(status);
                }
                events.recv().await?;
            }
        };
        let limit = Deadline::lasting(Duration::from_secs(30));
        Clock::start(0).within(limit, wait).await?
    }

    async fn list(&self, query: Value) -> Result<Value, CoreError> {
        self.call("jobs.list", query).await
    }

    async fn titles(&self, query: Value) -> Result<Vec<String>, CoreError> {
        let list = self.list(query).await?;
        let jobs = list["jobs"].as_array().cloned().unwrap_or_default();
        let titles = jobs.iter().filter_map(|job| job["title"].as_str());
        Ok(titles.map(str::to_owned).collect())
    }

    async fn job(&self, title: &str) -> Result<Value, Box<dyn Error>> {
        for tab in ["all", "trashed"] {
            let list = self.list(json!({ "tab": tab })).await?;
            let rows = list["jobs"].as_array().ok_or("no jobs")?;
            if let Some(row) = rows.iter().find(|row| row["title"] == title) {
                return Ok(self.call("jobs.get", json!({ "id": row["id"] })).await?);
            }
        }
        Err(format!("no job is called {title}").into())
    }

    /// The next 4 calls wait for the test, and then each gets the score 50.
    fn hold_4(&self) -> Held {
        let (mut reached, mut go) = (Vec::new(), Vec::new());
        for _ in 0..4 {
            let (reply, was_reached, let_go) = Reply::stream().hold();
            self.fake.script(streamed_after(reply, &text_of(50)));
            reached.push(was_reached);
            go.push(let_go);
        }
        Held { reached, go }
    }

    /// The titles the model was asked about, in order.
    fn asked(&self) -> Vec<String> {
        self.fake.requests().iter().map(title).collect()
    }

    async fn count(&self, sql: &'static str) -> Result<i64, StoreError> {
        let read =
            move |db: &findsyoujobs_store::Connection| Ok(db.query_row(sql, [], |row| row.get(0))?);
        self.ctx.store.read(read).await
    }
}

fn posting(title: &str, posted_at: i64, description: &str) -> ScannedJob {
    ScannedJob {
        canonical_url: Some(format!("https://acme.example/{}", title.replace(' ', "-"))),
        fingerprint: None,
        title: title.to_owned(),
        company: "Acme".to_owned(),
        location_text: "Pune".to_owned(),
        workplace: "onsite",
        description: description.to_owned(),
        posted_at: Some(posted_at),
        posted_text: String::new(),
        pay: Pay {
            min: None,
            max: None,
            currency: None,
            text: String::new(),
        },
        source: "greenhouse",
        board_url: Some("https://boards.greenhouse.io/acme".to_owned()),
        job_types: "[]".to_owned(),
        trust_flags: "[]".to_owned(),
        search_text: title.to_lowercase(),
        role_key: None,
    }
}

#[tokio::test]
async fn a_run_scores_each_job_once_and_the_scores_are_there_after_a_restart() -> Outcome {
    let app = App::with(&["Low 41", "High 92", "Middle 74"]).await?;
    let list = app.list(json!({})).await?;
    assert_eq!(list["to_score"], 3);
    assert_eq!(list["jobs"][0]["score"], Value::Null);
    let started = app.run(json!({}), 3).await?;
    assert_eq!(
        started["run"],
        json!({ "done": 0, "total": 3, "waits_for": null })
    );
    let nothing_left = json!({ "missing": null, "run": null, "stopped_by": null });
    assert_eq!(app.settled().await?, nothing_left);

    assert_eq!(
        app.titles(json!({})).await?,
        ["High 92", "Middle 74", "Low 41"]
    );
    let list = app.list(json!({})).await?;
    assert_eq!(list["to_score"], 0);
    assert_eq!(list["jobs"][0]["score"], 92);
    assert_eq!(list["jobs"][0]["is_score_old"], false);
    assert_eq!(list["jobs"][0]["is_scoring"], false);
    let high = app.job("High 92").await?;
    assert_eq!(
        high["fit"],
        json!({
            "score": 92,
            "reasons": [
                { "kind": "fit", "text": "You ran billing", "quote": "own the billing service" },
                { "kind": "gap", "text": "No on call work", "quote": "on call 1 week in 6" },
            ],
            "factors": [{ "axis": "core_stack", "value": 0.9, "evidence": "Python" }],
            "breakdown_md": "Backend, senior",
            "model": "a-model-2026",
            "scored_at": NOW,
            "out_of_date": null,
        })
    );
    let paid = "SELECT count(*) FROM llm_calls JOIN operations ON operations.id = operation_id
        WHERE llm_calls.kind = 'score' AND cost_usd = 0.0042 AND job_id IS NOT NULL";
    assert_eq!(app.count(paid).await?, 3);

    let app = app.restarted().await?;
    assert_eq!(app.list(json!({})).await?, list);
    assert_eq!(app.job("High 92").await?, high);
    assert_eq!(app.run(json!({}), 100).await?, nothing_left);
    app.call("scoring.rescore", json!({ "id": high["id"] }))
        .await?;
    app.settled().await?;
    assert_eq!(app.asked().len(), 3);
    Ok(())
}

#[tokio::test]
async fn a_run_takes_the_jobs_of_the_filters_and_no_more_than_the_user_agreed_to() -> Outcome {
    let app = App::with(&["Rust 60", "Rust 61", "Rust 62", "Sales 63"]).await?;
    let rust = json!({ "search": "rust", "limit": 1 });
    assert_eq!(app.list(rust.clone()).await?["to_score"], 3);
    app.run(rust.clone(), 2).await?;
    app.settled().await?;
    let mut asked = app.asked();
    asked.sort_unstable();
    assert_eq!(asked, ["Rust 60", "Rust 61"]);
    assert_eq!(app.list(rust).await?["to_score"], 1);
    assert_eq!(app.list(json!({})).await?["to_score"], 2);
    app.run(json!({}), 0).await?;
    app.settled().await?;
    assert_eq!(app.asked().len(), 2);
    Ok(())
}

#[tokio::test]
async fn the_list_sorts_by_score_or_date_both_ways_and_a_job_with_no_score_stays() -> Outcome {
    let app = App::with(&["C 50", "A 90", "B 70"]).await?;
    app.run(json!({}), 3).await?;
    app.settled().await?;
    app.keep(&["New one"]).await?;
    for (query, titles) in [
        (json!({}), ["A 90", "B 70", "C 50", "New one"]),
        (
            json!({ "sort": "best_match", "reversed": true }),
            ["C 50", "B 70", "A 90", "New one"],
        ),
        (
            json!({ "sort": "newest" }),
            ["C 50", "New one", "A 90", "B 70"],
        ),
    ] {
        let mut listed = app.titles(query.clone()).await?;
        if query["sort"] == "newest" {
            listed[..2].sort_unstable();
        }
        assert_eq!(listed, titles, "{query}");
    }
    assert_eq!(
        app.titles(json!({ "min_score": 70 })).await?,
        ["A 90", "B 70", "New one"]
    );
    assert_eq!(
        app.list(json!({ "min_score": 71 })).await?["counts"]["all"],
        2
    );
    Ok(())
}

#[tokio::test]
async fn a_large_edit_of_the_resume_makes_scores_old_and_small_ones_do_only_once_they_add_up()
-> Outcome {
    let app = App::with(&["Engineer 80"]).await?;
    app.run(json!({}), 1).await?;
    app.settled().await?;

    let moved = "- 6 years of Python and PostgreSQL\n\n# Asha Verma\n\nBackend engineer, Pune.";
    app.save(moved).await?;
    let half = format!("{moved}\n- {}", "a".repeat(200));
    app.save(&half).await?;
    assert_eq!(app.list(json!({})).await?["to_score"], 0);
    assert_eq!(
        app.job("Engineer 80").await?["fit"]["out_of_date"],
        Value::Null
    );

    app.save(&format!("{half}\n- {}", "b".repeat(200))).await?;
    let list = app.list(json!({})).await?;
    assert_eq!(list["to_score"], 1);
    assert_eq!(list["jobs"][0]["score"], 80);
    assert_eq!(list["jobs"][0]["is_score_old"], true);
    let old = app.job("Engineer 80").await?;
    assert_eq!(old["fit"]["out_of_date"], "resume");

    app.seam.move_wall(DAY);
    app.call("scoring.rescore", json!({ "id": old["id"] }))
        .await?;
    app.settled().await?;
    let new = app.job("Engineer 80").await?;
    assert_eq!(new["fit"]["out_of_date"], Value::Null);
    assert_eq!(new["fit"]["scored_at"], NOW + DAY);
    assert_eq!(app.asked().len(), 2);
    Ok(())
}

#[tokio::test]
async fn a_failed_job_names_its_error_and_the_others_get_their_scores() -> Outcome {
    let app = App::with(&["Engineer 80", "Broken", "Designer 60"]).await?;
    app.run(json!({}), 3).await?;
    assert_eq!(app.settled().await?["stopped_by"], Value::Null);
    let list = app.list(json!({})).await?;
    let rows: Vec<_> = (0..3)
        .map(|row| &list["jobs"][row])
        .map(|row| (row["score"].as_u64(), row["has_score_failed"] == true))
        .collect();
    assert_eq!(rows, [(Some(80), false), (Some(60), false), (None, true)]);
    let broken = app.job("Broken").await?;
    assert_eq!(broken["score_error"], "score_unparseable");
    assert_eq!(broken["fit"], Value::Null);
    let failed = json!({ "kind": "score", "states": ["failed"] });
    let failed = app.call("operations.list", failed).await?;
    let failed = &failed["operations"][0];
    assert_eq!(failed["error_code"], "score_unparseable");
    assert_eq!(failed["job_id"], broken["id"]);
    assert_eq!(
        code(
            app.call("operations.retry", json!({ "id": failed["id"] }))
                .await
        ),
        Some(ErrorCode::RetryFromSurface)
    );

    for left in [1, 1, 0] {
        assert_eq!(app.list(json!({})).await?["to_score"], left);
        app.run(json!({}), 1).await?;
        app.settled().await?;
    }
    assert_eq!(app.asked().len(), 5, "3 tries for the broken job");

    app.fake.script(scored(55));
    app.call("scoring.rescore", json!({ "id": broken["id"] }))
        .await?;
    app.settled().await?;
    let fixed = app.job("Broken").await?;
    assert_eq!(fixed["fit"]["score"], 55);
    assert_eq!(fixed["score_error"], Value::Null);
    Ok(())
}

#[tokio::test]
async fn an_error_that_no_wait_can_mend_stops_the_run_and_uses_up_no_try() -> Outcome {
    let titles: Vec<_> = (10..50)
        .map(|number| format!("Engineer {number}"))
        .collect();
    let titles: Vec<_> = titles.iter().map(String::as_str).collect();
    let app = App::with(&titles).await?;
    app.ctx.secrets.delete("llm/openrouter".to_owned()).await?;
    for _ in 0..4 {
        app.run(json!({}), 40).await?;
        assert_eq!(app.settled().await?["stopped_by"], "key_missing");
        assert_eq!(app.list(json!({})).await?["to_score"], 40);
    }
    assert_eq!(app.asked().len(), 0);

    connect_to(&app.fake, &app.ctx).await?;
    app.run(json!({}), 40).await?;
    assert_eq!(app.settled().await?["stopped_by"], Value::Null);
    let list = app.list(json!({})).await?;
    assert_eq!(list["to_score"], 0);
    assert_eq!(list["jobs"][0]["has_score_failed"], false);
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn a_plan_that_takes_no_call_stops_the_run_and_uses_up_no_try() -> Outcome {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;

    let app = App::with(&["Engineer 82", "Engineer 83"]).await?;
    let folder = app.folder.path().join(TOOLS);
    fs::create_dir(&folder)?;
    let nobody = json!({ "loggedIn": false, "authMethod": "none" });
    let a_key = json!({ "loggedIn": true, "authMethod": "api_key" });
    for (provider, says, stopped_by) in [
        ("claude", None, "cli_missing"),
        ("claude", Some(nobody), "cli_signed_out"),
        ("claude", Some(a_key), "cli_pays_per_call"),
        ("codex", None, "cli_unsupported"),
    ] {
        if let Some(says) = says {
            let tool = folder.join(provider);
            fs::write(&tool, format!("#!/bin/sh\necho '{says}'\n"))?;
            fs::set_permissions(&tool, Permissions::from_mode(0o700))?;
        }
        let work = format!(
            "INSERT OR IGNORE INTO llm_providers (provider, has_key, added_at)
            VALUES ('{provider}', 0, 0);
            UPDATE llm_routes SET provider = '{provider}', model = 'a-model'"
        );
        app.ctx
            .store
            .write(move |db| Ok(db.execute_batch(&work)?))
            .await?;
        app.run(json!({}), 2).await?;
        assert_eq!(app.settled().await?["stopped_by"], stopped_by);
        assert_eq!(app.list(json!({})).await?["to_score"], 2, "{stopped_by}");
    }
    assert_eq!(app.asked().len(), 0);
    Ok(())
}

#[tokio::test]
async fn a_rate_limit_is_the_jobs_own_failure_and_uses_up_none_of_its_tries() -> Outcome {
    let app = App::with(&["Engineer 80"]).await?;
    app.fake.otherwise(|_| refused(429));
    for run in 1..5 {
        assert_eq!(app.list(json!({})).await?["to_score"], 1);
        app.run(json!({}), 1).await?;
        while app.call("scoring.status", json!({})).await?["run"] != Value::Null {
            app.seam.run(Duration::from_secs(1));
        }
        assert_eq!(app.asked().len(), 3 * run);
    }
    assert_eq!(app.job("Engineer 80").await?["score_error"], "rate_limited");
    Ok(())
}

#[tokio::test]
async fn with_no_resume_or_no_model_nothing_is_queued_and_the_status_says_what_is_missing()
-> Outcome {
    let app = App::empty().await?;
    app.keep(&["Engineer 80"]).await?;
    let id = app.job("Engineer 80").await?["id"].clone();
    let one = json!({ "id": id });
    let missing = |status: Value| status["missing"].clone();
    assert_eq!(
        missing(app.call("scoring.status", json!({})).await?),
        "resume"
    );
    assert_eq!(code(app.run(json!({}), 1).await), Some(ErrorCode::NoResume));
    assert_eq!(
        code(app.call("scoring.rescore", one.clone()).await),
        Some(ErrorCode::NoResume)
    );

    app.save(RESUME).await?;
    assert_eq!(
        missing(app.call("scoring.status", json!({})).await?),
        "model"
    );
    assert_eq!(code(app.run(json!({}), 1).await), Some(ErrorCode::NoModel));
    assert_eq!(
        code(app.call("scoring.rescore", one).await),
        Some(ErrorCode::NoModel)
    );
    let queued = app
        .call("operations.list", json!({ "kind": "score" }))
        .await?;
    assert_eq!(queued["total"], 0);

    connect_to(&app.fake, &app.ctx).await?;
    assert_eq!(
        missing(app.call("scoring.status", json!({})).await?),
        Value::Null
    );
    Ok(())
}

#[tokio::test]
async fn stop_ends_the_calls_that_run_and_the_queue_and_leaves_no_error_on_a_job() -> Outcome {
    let titles = ["A 1", "B 2", "C 3", "D 4", "E 5", "F 6"];
    let app = App::with(&titles).await?;
    let mut held = app.hold_4();
    app.run(json!({}), 6).await?;
    held.reached().await?;
    app.call("scoring.stop", json!({})).await?;
    let stopped = app.settled().await?;
    assert_eq!(stopped["stopped_by"], Value::Null);
    let ended = json!({ "kind": "score", "states": ["cancelled"] });
    assert_eq!(app.call("operations.list", ended).await?["total"], 6);
    let list = app.list(json!({})).await?;
    assert_eq!(list["to_score"], 6);
    assert_eq!(list["jobs"][0]["has_score_failed"], false);
    assert_eq!(app.asked().len(), 4);
    Ok(())
}

#[tokio::test]
async fn an_app_that_dies_in_a_run_goes_on_with_the_queue_and_asks_for_the_lost_call_again()
-> Outcome {
    let app = App::with(&["A 91", "B 82", "C 73", "D 64", "E 55", "F 46"]).await?;
    let mut held = app.hold_4();
    app.run(json!({}), 6).await?;
    held.reached().await?;
    let app = app.restarted().await?;
    app.settled().await?;
    let list = app.list(json!({})).await?;
    let scores: Vec<_> = (0..6)
        .map(|row| list["jobs"][row]["score"].as_u64())
        .collect();
    assert_eq!(scores, [Some(55), Some(46), None, None, None, None]);
    assert_eq!(list["to_score"], 4);
    let lost = "SELECT count(*) FROM llm_calls WHERE state = 'interrupted'";
    assert_eq!(app.count(lost).await?, 4);
    app.run(json!({}), 4).await?;
    app.settled().await?;
    assert_eq!(app.list(json!({})).await?["to_score"], 0);
    Ok(())
}

#[tokio::test]
async fn a_job_the_user_asks_for_goes_ahead_of_the_run_it_waits_in() -> Outcome {
    let app = App::with(&["A 1", "B 2", "C 3", "D 4", "E 5", "F 6"]).await?;
    let mut held = app.hold_4();
    app.run(json!({}), 6).await?;
    held.reached().await?;
    let id = app.job("F 6").await?["id"].clone();
    let asked = app.call("scoring.rescore", json!({ "id": id })).await?;
    assert!(asked["scoring"].is_string() || asked["fit"]["score"] == 6);
    let one = app.until(|status| status["run"]["done"] == 1).await?;
    assert_eq!(one["run"]["total"], 6);
    assert_eq!(app.job("F 6").await?["fit"]["score"], 6);
    assert_eq!(app.job("E 5").await?["scoring"], "queued");
    held.release()?;
    app.settled().await?;
    let asked = app.asked();
    assert_eq!(asked.iter().filter(|title| *title == "F 6").count(), 1);
    Ok(())
}

#[tokio::test]
async fn a_job_that_can_not_be_judged_or_is_no_longer_wanted_costs_nothing() -> Outcome {
    let app = App::with(&["A 1", "B 2", "C 3", "D 4", "Trashed 5", "Tracked 6"]).await?;
    let short = posting("Short 7", NOW, "Apply now.");
    app.ctx
        .store
        .write(move |db| jobs::insert(db, &short, NOW))
        .await?;
    let id = app.job("Short 7").await?["id"].clone();
    let rescore = |id: Value| app.call("scoring.rescore", json!({ "id": id }));
    assert_eq!(code(rescore(id).await), Some(ErrorCode::InvalidInput));
    assert_eq!(
        code(rescore(json!("nobody")).await),
        Some(ErrorCode::UnknownJob)
    );

    let mut held = app.hold_4();
    app.run(json!({}), 100).await?;
    held.reached().await?;
    let trashed = app.job("Trashed 5").await?["id"].clone();
    app.call("jobs.trash", json!({ "id": trashed })).await?;
    let tracked = app.job("Tracked 6").await?;
    let application = json!({
        "title": "Tracked 6", "company": "Acme", "stage": "applied", "applied_at": NOW,
        "url": tracked["url"], "notes": null,
    });
    app.call("applications.add_manual", application).await?;
    held.release()?;
    app.settled().await?;
    assert_eq!(app.asked().len(), 4, "{:?}", app.asked());
    assert_eq!(code(rescore(trashed).await), Some(ErrorCode::InvalidInput));
    let tracked = app.call("jobs.get", json!({ "id": tracked["id"] })).await?;
    assert_eq!(tracked["is_tracked"], true);
    assert_eq!(tracked["can_score"], false);
    Ok(())
}
