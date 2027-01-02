//! The jobs of the list, scored by the real runner: a real store on the disk, and a server that
//! answers as the model would.

#[path = "common/model.rs"]
mod model;
#[path = "common/price.rs"]
mod price;

use std::error::Error;
use std::iter;
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Deadline, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use findsyoujobs_core::llm::Tools;
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::{FakeLlm, Received, Reply};
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use findsyoujobs_store::ops::State;
use findsyoujobs_store::{Store, StoreError};
use model::{connect_to, streamed, streamed_after};
use price::price;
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

/// 4 calls of a run at once, which the model answers when the test says so.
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

/// The ids of the jobs that the bar names.
fn names(list: &Value) -> Vec<String> {
    let ids = list["to_score"].as_array().into_iter().flatten();
    ids.filter_map(Value::as_str).map(str::to_owned).collect()
}

/// How many jobs got no score in 3 tries, and why.
fn gave_up(list: &Value) -> Value {
    json!([list["gave_up"], list["gave_up_by"]])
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

fn core(folder: &Path, secrets: Secrets, now: i64) -> Result<(Ctx, Seam), Box<dyn Error>> {
    let (clock, seam) = Clock::seam(now, 0);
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
    async fn on(
        folder: TempDir,
        fake: FakeLlm,
        secrets: Secrets,
        now: i64,
    ) -> Result<Self, Box<dyn Error>> {
        let (ctx, seam) = core(folder.path(), secrets, now)?;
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
        Self::on(TempDir::new()?, fake, Secrets::in_memory()?, NOW).await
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

    /// Stops the app with its work half done, then starts it again a day later on the same data folder.
    async fn restarted(self) -> Result<Self, Box<dyn Error>> {
        self.queue.abort();
        self.ctx.store.close()?;
        let secrets = self.ctx.secrets.clone();
        Self::on(self.folder, self.fake, secrets, NOW + DAY).await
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

    /// Presses "Score now" for the first `most` jobs that the bar names in this view.
    async fn run(&self, view: Value, most: usize) -> Result<Value, CoreError> {
        let list = self.list(view).await?;
        let mut named = names(&list);
        named.truncate(most);
        self.press(&named, &list).await
    }

    /// Presses "Score now" on these jobs, at the price that the bar shows with this list.
    async fn press(&self, jobs: &[String], list: &Value) -> Result<Value, CoreError> {
        let input = json!({ "jobs": jobs, "price": price(list) });
        self.call("scoring.run", input).await
    }

    /// Presses "Score this job" at the price that its card shows.
    async fn rescore(&self, id: &Value) -> Result<Value, CoreError> {
        let job = self.call("jobs.get", json!({ "id": id })).await?;
        let input = json!({ "id": id, "price": price(&job) });
        self.call("scoring.rescore", input).await
    }

    /// How many jobs the bar names in this view.
    async fn named(&self, view: Value) -> Result<usize, CoreError> {
        Ok(names(&self.list(view).await?).len())
    }

    /// Waits for the end of the run, and returns where the scoring stands then.
    async fn settled(&self) -> Result<Value, Box<dyn Error>> {
        self.until(|status| status["run"] == Value::Null).await
    }

    /// Asks where the scoring stands after each event, until `is_there` says so. Only 30 s with no
    /// event is a failure, because each step of a run waits for the disk, and a slow disk makes a
    /// long run longer.
    async fn until(&self, is_there: impl Fn(&Value) -> bool) -> Result<Value, Box<dyn Error>> {
        let clock = Clock::start(0);
        let silence = Deadline::lasting(Duration::from_secs(30));
        loop {
            let mut events = self.ctx.events.subscribe();
            let status = self.call("scoring.status", json!({})).await?;
            if is_there(&status) {
                return Ok(status);
            }
            let heard = clock.within(silence, events.recv()).await;
            heard.map_err(|late| format!("{late}, and the scoring stands at {status}"))??;
        }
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

    /// The first call of a run goes alone and gets the score 50. The next 4 wait for the test, and then each gets it too.
    fn hold_4(&self) -> Held {
        self.fake.script(scored(50));
        let (mut reached, mut go) = (Vec::new(), Vec::new());
        for _ in 0..4 {
            let (reply, was_reached, let_go) = Reply::stream().hold();
            self.fake.script(streamed_after(reply, &text_of(50)));
            reached.push(was_reached);
            go.push(let_go);
        }
        Held { reached, go }
    }

    /// The title of the job that an operation scores.
    async fn scored_by(&self, operation: String) -> Result<String, StoreError> {
        let title =
            "SELECT title FROM operations JOIN jobs ON jobs.id = job_id WHERE operations.id = ?1";
        let read = move |db: &findsyoujobs_store::Connection| {
            Ok(db.query_row(title, [operation], |row| row.get(0))?)
        };
        self.ctx.store.read(read).await
    }

    /// The titles the model was asked about, in the order in which the calls came in.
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
    assert_eq!(names(&list).len(), 3);
    assert_eq!(list["jobs"][0]["score"], Value::Null);
    let started = app.run(json!({}), 3).await?;
    assert_eq!(
        started["run"],
        json!({
            "scored": 0, "total": 3, "left": null, "most_usd": cap(&list), "waits_for": null,
            "is_resumed": false,
        })
    );
    let nothing_left = json!({ "missing": null, "run": null, "ended": null });
    assert_eq!(app.settled().await?, nothing_left);

    assert_eq!(
        app.titles(json!({})).await?,
        ["High 92", "Middle 74", "Low 41"]
    );
    let list = app.list(json!({})).await?;
    assert_eq!(names(&list).len(), 0);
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
        WHERE llm_calls.kind = 'score' AND cost_usd = 0.0004 AND job_id IS NOT NULL";
    assert_eq!(app.count(paid).await?, 3);

    let app = app.restarted().await?;
    assert_eq!(app.list(json!({})).await?, list);
    assert_eq!(app.job("High 92").await?, high);
    assert_eq!(app.run(json!({}), 100).await?, nothing_left);
    app.rescore(&high["id"]).await?;
    app.settled().await?;
    assert_eq!(app.asked().len(), 3);
    Ok(())
}

#[tokio::test]
async fn a_run_takes_the_jobs_of_the_filters_and_no_more_than_the_user_agreed_to() -> Outcome {
    let app = App::with(&["Rust 60", "Rust 61", "Rust 62", "Sales 63"]).await?;
    let rust = json!({ "search": "rust", "limit": 1 });
    assert_eq!(app.named(rust.clone()).await?, 3);
    app.run(rust.clone(), 2).await?;
    app.settled().await?;
    let mut asked = app.asked();
    asked.sort_unstable();
    assert_eq!(asked, ["Rust 60", "Rust 61"]);
    assert_eq!(app.named(rust).await?, 1);
    assert_eq!(app.named(json!({})).await?, 2);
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
    assert_eq!(app.named(json!({})).await?, 0);
    assert_eq!(
        app.job("Engineer 80").await?["fit"]["out_of_date"],
        Value::Null
    );

    app.save(&format!("{half}\n- {}", "b".repeat(200))).await?;
    let list = app.list(json!({})).await?;
    assert_eq!(names(&list).len(), 1);
    assert_eq!(list["jobs"][0]["score"], 80);
    assert_eq!(list["jobs"][0]["is_score_old"], true);
    let old = app.job("Engineer 80").await?;
    assert_eq!(old["fit"]["out_of_date"], "resume");

    app.seam.move_wall(DAY);
    app.rescore(&old["id"]).await?;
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
    let ended = app.settled().await?;
    assert_eq!(
        ended["ended"],
        json!({ "scored": 2, "left": 1, "error": "score_unparseable" })
    );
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
        assert_eq!(app.named(json!({})).await?, left);
        app.run(json!({}), 1).await?;
        app.settled().await?;
    }
    assert_eq!(app.asked().len(), 5, "3 tries for the broken job");
    let given_up = app.call("scoring.status", json!({})).await?;
    assert_eq!(given_up["ended"], Value::Null, "no press scores it again");
    let unscored = json!([1, "score_unparseable"]);
    let gave_up = async |view: Value| app.list(view).await.map(|list| gave_up(&list));
    assert_eq!(gave_up(json!({})).await?, unscored);
    assert_eq!(
        gave_up(json!({ "search": "engineer" })).await?,
        json!([0, null])
    );

    app.fake.script(scored(55));
    app.rescore(&broken["id"]).await?;
    app.settled().await?;
    let fixed = app.job("Broken").await?;
    assert_eq!(fixed["fit"]["score"], 55);
    assert_eq!(fixed["score_error"], Value::Null);
    assert_eq!(gave_up(json!({})).await?, json!([0, null]));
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
        let stopped = app.settled().await?;
        assert_eq!(
            stopped["ended"],
            json!({ "scored": 0, "left": 40, "error": "key_missing" })
        );
        assert_eq!(app.named(json!({})).await?, 40);
    }
    assert_eq!(app.asked().len(), 0);

    connect_to(&app.fake, &app.ctx).await?;
    app.run(json!({}), 40).await?;
    assert_eq!(app.settled().await?["ended"], Value::Null);
    let list = app.list(json!({})).await?;
    assert_eq!(names(&list).len(), 0);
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
    for (provider, says, error) in [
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
        assert_eq!(app.settled().await?["ended"]["error"], error);
        assert_eq!(app.named(json!({})).await?, 2, "{error}");
    }
    assert_eq!(app.asked().len(), 0);
    Ok(())
}

#[tokio::test]
async fn a_rate_limit_is_the_jobs_own_failure_and_uses_up_none_of_its_tries() -> Outcome {
    let app = App::with(&["Engineer 80"]).await?;
    app.fake.otherwise(|_| refused(429));
    for run in 1..5 {
        assert_eq!(app.named(json!({})).await?, 1);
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
    let missing = |status: Value| status["missing"].clone();
    assert_eq!(
        missing(app.call("scoring.status", json!({})).await?),
        "resume"
    );
    assert_eq!(code(app.run(json!({}), 1).await), Some(ErrorCode::NoResume));
    assert_eq!(code(app.rescore(&id).await), Some(ErrorCode::NoResume));

    app.save(RESUME).await?;
    assert_eq!(
        missing(app.call("scoring.status", json!({})).await?),
        "model"
    );
    assert_eq!(code(app.run(json!({}), 1).await), Some(ErrorCode::NoModel));
    assert_eq!(code(app.rescore(&id).await), Some(ErrorCode::NoModel));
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
    let titles = ["First 50", "A 1", "B 2", "C 3", "D 4", "E 5", "F 6"];
    let app = App::with(&titles).await?;
    let mut held = app.hold_4();
    app.run(json!({}), 7).await?;
    held.reached().await?;
    app.call("scoring.stop", json!({})).await?;
    let stopped = app.settled().await?;
    assert_eq!(
        stopped["ended"],
        json!({ "scored": 1, "left": 6, "error": "cancelled" })
    );
    let ended = json!({ "kind": "score", "states": ["cancelled"] });
    assert_eq!(app.call("operations.list", ended).await?["total"], 6);
    let list = app.list(json!({})).await?;
    assert_eq!(names(&list).len(), 6);
    assert_eq!(list["jobs"][1]["score"], Value::Null, "{list}");
    assert_eq!(list["jobs"][1]["has_score_failed"], false);
    assert_eq!(app.asked().len(), 5);
    Ok(())
}

#[tokio::test]
async fn stop_ends_the_calls_that_run_before_the_store_has_written_it() -> Outcome {
    let titles = ["First 50", "A 1", "B 2", "C 3", "D 4", "E 5", "F 6"];
    let app = App::with(&titles).await?;
    let mut held = app.hold_4();
    app.run(json!({}), 7).await?;
    held.reached().await?;
    let (release, released) = mpsc::channel::<()>();
    app.ctx
        .store
        .before_commit(move |_| while released.recv().is_ok() {})?;
    let (stopped, left) = tokio::join!(app.call("scoring.stop", json!({})), async {
        let limit = Deadline::lasting(Duration::from_secs(30));
        let left = Clock::start(0)
            .within(limit, app.fake.until_a_client_left())
            .await;
        drop(release);
        left
    });
    left??;
    stopped?;
    assert_eq!(
        app.settled().await?["ended"],
        json!({ "scored": 1, "left": 6, "error": "cancelled" })
    );
    assert_eq!(app.asked().len(), 5);
    Ok(())
}

#[tokio::test]
async fn an_app_that_dies_in_a_run_goes_on_with_the_queue_and_asks_for_the_lost_call_again()
-> Outcome {
    let app = App::with(&["First 50", "A 91", "B 82", "C 73", "D 64", "E 55", "F 46"]).await?;
    let mut held = app.hold_4();
    app.run(json!({}), 7).await?;
    held.reached().await?;
    let app = app.restarted().await?;
    let goes_on = app.call("scoring.status", json!({})).await?;
    assert_eq!(goes_on["run"]["is_resumed"], true, "{goes_on}");
    assert_eq!(
        app.settled().await?["ended"],
        json!({ "scored": 3, "left": 4, "error": null })
    );
    let list = app.list(json!({})).await?;
    let scores: Vec<_> = (0..7)
        .map(|row| list["jobs"][row]["score"].as_u64())
        .collect();
    assert_eq!(
        scores,
        [Some(55), Some(50), Some(46), None, None, None, None]
    );
    assert_eq!(names(&list).len(), 4);
    let lost = "SELECT count(*) FROM llm_calls WHERE state = 'interrupted'";
    assert_eq!(app.count(lost).await?, 4);
    let again = app.run(json!({}), 4).await?;
    assert_eq!(again["run"]["is_resumed"], false);
    assert_eq!(app.settled().await?["ended"], Value::Null);
    assert_eq!(app.named(json!({})).await?, 0);
    Ok(())
}

#[tokio::test]
async fn a_job_the_user_asks_for_goes_ahead_of_the_run_it_waits_in() -> Outcome {
    let app = App::with(&["First 50", "A 1", "B 2", "C 3", "D 4", "E 5", "F 6"]).await?;
    let mut held = app.hold_4();
    app.run(json!({}), 7).await?;
    held.reached().await?;
    let id = app.job("F 6").await?["id"].clone();
    let asked = app.rescore(&id).await?;
    assert!(asked["scoring"].is_string() || asked["fit"]["score"] == 6);
    let two = app.until(|status| status["run"]["scored"] == 2).await?;
    assert_eq!(two["run"]["total"], 7);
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
    let app = App::with(&[
        "First 50",
        "A 1",
        "B 2",
        "C 3",
        "D 4",
        "Trashed 5",
        "Tracked 6",
    ])
    .await?;
    let short = posting("Short 7", NOW, "Apply now.");
    app.ctx
        .store
        .write(move |db| jobs::insert(db, &short, NOW))
        .await?;
    let id = app.job("Short 7").await?["id"].clone();
    let rescore = async |id: Value| app.rescore(&id).await;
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
    assert_eq!(app.asked().len(), 5, "{:?}", app.asked());
    assert_eq!(code(rescore(trashed).await), Some(ErrorCode::InvalidInput));
    let tracked = app.call("jobs.get", json!({ "id": tracked["id"] })).await?;
    assert_eq!(tracked["is_tracked"], true);
    assert_eq!(tracked["can_score"], false);
    Ok(())
}

impl App {
    /// Keeps a job of this title that was posted `days` ago, and returns its id.
    async fn keep_1(&self, title: &str, days: i64) -> Result<String, StoreError> {
        let job = posting(title, NOW - days * DAY, DUTIES);
        let keep = move |db: &_| jobs::insert(db, &job, NOW);
        self.ctx.store.write(keep).await
    }

    async fn mark(
        &self,
        id: &str,
        misses: Option<&'static str>,
        is_place_unclear: bool,
    ) -> Result<(), StoreError> {
        let id = id.to_owned();
        let mark = move |db: &_| jobs::set_fit(db, &id, misses, is_place_unclear);
        self.ctx.store.write(mark).await
    }

    /// 1 job of each kind that the list treats in its own way. The app scores 1 at a time, so the model
    /// hears of them in order.
    async fn with_each_kind() -> Result<Self, Box<dyn Error>> {
        let app = Self::with(&[]).await?;
        app.call("settings.update", json!({ "scoring_cap": 1 }))
            .await?;
        app.keep_1("Older 30", 30).await?;
        let unclear = app.keep_1("Unclear 1", 1).await?;
        app.mark(&unclear, None, true).await?;
        let left_out = app.keep_1("Left out 1", 1).await?;
        app.mark(&left_out, Some("place"), false).await?;
        app.keep_1("Sure 9", 9).await?;
        app.keep_1("Sure 2", 2).await?;
        Ok(app)
    }
}

#[tokio::test]
async fn a_press_scores_the_jobs_in_sight_in_the_order_of_the_list() -> Outcome {
    let newest = json!({ "sort": "newest" });
    for (view, scored) in [
        (json!({}), &["Sure 2", "Sure 9", "Unclear 1"][..]),
        (newest, &["Sure 2", "Sure 9", "Unclear 1"]),
        (
            json!({ "sort": "newest", "reversed": true }),
            &["Sure 9", "Sure 2", "Unclear 1"],
        ),
        (
            json!({ "hide_unclear_places": true }),
            &["Sure 2", "Sure 9"],
        ),
        (json!({ "posted_within_days": 7 }), &["Sure 2", "Unclear 1"]),
        (
            json!({ "shows_older": true }),
            &["Sure 2", "Sure 9", "Older 30", "Unclear 1"],
        ),
        (json!({ "search": "older" }), &["Older 30"]),
        (json!({ "search": "nobody" }), &[]),
        (json!({ "tab": "left_out" }), &[]),
    ] {
        let app = App::with_each_kind().await?;
        assert_eq!(app.named(view.clone()).await?, scored.len(), "{view}");
        app.run(view.clone(), 1_000).await?;
        app.settled().await?;
        assert_eq!(app.asked(), scored, "{view}");
    }
    Ok(())
}

#[tokio::test]
async fn a_job_that_goes_under_left_out_while_it_waits_costs_nothing_unless_the_user_asks_for_it()
-> Outcome {
    let app = App::with(&[
        "First 50", "A 1", "B 2", "C 3", "D 4", "Leaves 5", "Leaves 6",
    ])
    .await?;
    let mut held = app.hold_4();
    app.run(json!({}), 7).await?;
    held.reached().await?;
    let mut ids = Vec::new();
    for title in ["Leaves 5", "Leaves 6"] {
        let id = app.job(title).await?["id"].clone();
        ids.push(id.as_str().ok_or("no id")?.to_owned());
    }
    for id in &ids {
        app.mark(id, Some("place"), false).await?;
    }
    app.rescore(&json!(ids[1])).await?;
    held.release()?;
    assert_eq!(app.settled().await?["ended"], Value::Null);
    let mut asked = app.asked();
    asked.sort_unstable();
    assert_eq!(asked, ["A 1", "B 2", "C 3", "D 4", "First 50", "Leaves 6"]);
    Ok(())
}

#[tokio::test]
async fn a_press_on_2_000_jobs_queues_each_once_in_the_order_of_the_list() -> Outcome {
    let titles: Vec<_> = (0..2_000)
        .map(|number| format!("Engineer {number}"))
        .collect();
    let named: Vec<_> = titles.iter().map(String::as_str).collect();
    let app = App::with(&named).await?;
    app.queue.abort();
    assert_eq!(app.named(json!({})).await?, 2_000);
    app.run(json!({}), 2_000).await?;
    let queued = app
        .ctx
        .store
        .read(|db| {
            let mut queued = db.prepare(
                "SELECT title FROM operations JOIN jobs ON jobs.id = job_id
                WHERE operations.kind = 'score' ORDER BY operations.rowid",
            )?;
            let queued = queued.query_map([], |row| row.get(0))?;
            Ok(queued.collect::<Result<Vec<String>, _>>()?)
        })
        .await?;
    assert_eq!(queued, titles);
    Ok(())
}

#[tokio::test]
async fn the_jobs_that_the_user_sees_keep_their_places_while_their_scores_arrive() -> Outcome {
    let app = App::with(&["Low 41", "High 92", "Middle 74", "Next page 95"]).await?;
    let list = app.list(json!({ "limit": 3 })).await?;
    let shown: Vec<_> = (0..3).map(|row| list["jobs"][row]["id"].clone()).collect();
    app.run(json!({}), 4).await?;
    app.settled().await?;
    let sorted = ["Next page 95", "High 92", "Middle 74", "Low 41"];
    assert_eq!(app.titles(json!({})).await?, sorted);
    let seen = ["Low 41", "High 92", "Middle 74", "Next page 95"];
    assert_eq!(app.titles(json!({ "shown": shown })).await?, seen);
    let filtered = json!({ "shown": shown[..2], "min_score": 80 });
    let list = app.list(filtered.clone()).await?;
    assert_eq!(
        app.titles(filtered).await?,
        ["Low 41", "High 92", "Next page 95"],
        "a low score takes away no job that the user sees"
    );
    assert_eq!(list["counts"]["all"], 3);
    let gone = app.titles(json!({ "shown": ["nobody"] })).await?;
    assert_eq!(gone, sorted);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_press_scores_the_jobs_it_names_and_no_job_that_came_since() -> Outcome {
    let app = App::with(&["Engineer 80", "Trashed 70", "Designer 60"]).await?;
    app.call("settings.update", json!({ "scoring_cap": 1 }))
        .await?;
    let bar = app.list(json!({})).await?;
    let mut named = names(&bar);
    assert_eq!(named.len(), 3);
    named.extend(named.clone());
    named.push("nobody".to_owned());
    app.keep(&["Newer 95"]).await?;
    app.call("jobs.trash", json!({ "id": named[1] })).await?;
    let started = app.press(&named, &bar).await?;
    assert_eq!(started["run"]["total"], 2, "each job once");
    assert_eq!(app.settled().await?["ended"], Value::Null);
    assert_eq!(app.asked(), ["Engineer 80", "Designer 60"]);
    assert_eq!(app.named(json!({})).await?, 1);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_press_while_a_run_goes_on_adds_its_jobs_after_those_of_the_first() -> Outcome {
    let app = App::with(&["First 50", "A 1", "B 2", "C 3", "D 4", "E 5"]).await?;
    app.keep_1("Older 30", 30).await?;
    app.keep_1("Older 40", 40).await?;
    let mut held = app.hold_4();
    let mut events = app.ctx.events.subscribe();
    app.run(json!({}), 6).await?;
    held.reached().await?;
    let open = json!({ "shows_older": true });
    assert_eq!(app.named(json!({})).await?, 0);
    assert_eq!(app.named(open.clone()).await?, 2);
    let both = app.run(open.clone(), 2).await?;
    assert_eq!(both["run"]["total"], 8);
    assert_eq!(app.named(open).await?, 0);
    held.release()?;
    assert_eq!(app.settled().await?["ended"], Value::Null);
    let mut started = Vec::new();
    for event in iter::from_fn(|| events.try_recv().ok()) {
        if let Event::OperationChanged {
            id,
            state: State::Running,
            progress: None,
            ..
        } = event
        {
            started.push(app.scored_by(id).await?);
        }
    }
    let in_order = [
        "First 50", "A 1", "B 2", "C 3", "D 4", "E 5", "Older 30", "Older 40",
    ];
    assert_eq!(started, in_order, "the first set goes on before the second");
    let mut asked = app.asked();
    asked.sort_unstable();
    assert_eq!(asked.len(), 8);
    assert_eq!(asked[6..], ["Older 30", "Older 40"]);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_job_that_a_run_tries_twice_counts_once() -> Outcome {
    let app = App::with(&["Broken", "B 2"]).await?;
    app.call("settings.update", json!({ "scoring_cap": 1 }))
        .await?;
    app.fake.script(streamed("I can't score this job."));
    let (reply, reached, go) = Reply::stream().hold();
    app.fake.script(streamed_after(reply, &text_of(50)));
    app.run(json!({}), 2).await?;
    reached.await?;
    app.fake.script(scored(55));
    let broken = app.job("Broken").await?;
    app.rescore(&broken["id"]).await?;
    let again = app.call("scoring.status", json!({})).await?;
    assert_eq!(again["run"]["total"], 2);
    go.send(()).map_err(|()| "the server let go of the reply")?;
    assert_eq!(app.settled().await?["ended"], Value::Null);
    assert_eq!(app.asked(), ["Broken", "B 2", "Broken"]);
    Ok(())
}

impl App {
    /// Connects a second provider, whose calls go to the returned server, and gives it the scoring. With
    /// all work it would also read the resume for job titles, which is a call of no run.
    async fn scores_at_another_provider(&self) -> Result<FakeLlm, Box<dyn Error>> {
        let other = FakeLlm::start().await?;
        other.otherwise(by_title);
        let input =
            json!({ "provider": "openai", "key": "sk-another-key", "base_url": other.url() });
        self.call("llm.providers.connect", input).await?;
        let scoring = json!({ "kind": "score", "provider": "openai" });
        self.call("llm.routes.set", scoring).await?;
        Ok(other)
    }
}

#[tokio::test]
async fn r6_26_a_run_stops_when_its_work_moves_to_another_provider() -> Outcome {
    let app = App::with(&["First 50", "A 1", "B 2", "C 3", "D 4", "E 5", "F 6"]).await?;
    let mut held = app.hold_4();
    app.run(json!({}), 7).await?;
    held.reached().await?;
    let other = app.scores_at_another_provider().await?;
    held.release()?;
    let moved = app.settled().await?;
    assert_eq!(
        moved["ended"],
        json!({ "scored": 5, "left": 2, "error": "provider_changed" })
    );
    assert_eq!(other.requests().len(), 0, "no press named its price");
    assert_eq!(app.asked().len(), 5);
    assert_eq!(app.job("E 5").await?["score_error"], Value::Null);
    assert_eq!(app.named(json!({})).await?, 2);
    app.run(json!({}), 2).await?;
    assert_eq!(app.settled().await?["ended"], Value::Null);
    assert_eq!(other.requests().len(), 2);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_run_that_waits_for_a_used_up_plan_does_not_go_on_with_another_provider() -> Outcome
{
    let app = App::with(&["A 1", "B 2", "C 3"]).await?;
    app.fake.otherwise(|_| refused(402));
    app.run(json!({}), 3).await?;
    app.until(|status| status["run"]["waits_for"].is_object())
        .await?;
    let asked = app.asked().len();
    let other = app.scores_at_another_provider().await?;
    let moved = app.settled().await?;
    assert_eq!(
        moved["ended"],
        json!({ "scored": 0, "left": 3, "error": "provider_changed" })
    );
    assert_eq!((other.requests().len(), app.asked().len()), (0, asked));
    Ok(())
}

#[tokio::test]
async fn r6_26_a_run_stops_when_its_work_moves_to_another_model_of_its_provider() -> Outcome {
    let app = App::with(&["First 50", "A 1", "B 2", "C 3", "D 4", "E 5"]).await?;
    let mut held = app.hold_4();
    app.run(json!({}), 6).await?;
    held.reached().await?;
    app.scores_with(DEAREST).await?;
    held.release()?;
    assert_eq!(
        app.settled().await?["ended"],
        json!({ "scored": 5, "left": 1, "error": "provider_changed" })
    );
    assert_eq!(app.asked().len(), 5);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_run_whose_key_was_refused_says_so() -> Outcome {
    let app = App::with(&["A 1", "B 2", "C 3"]).await?;
    app.fake.otherwise(|_| refused(401));
    app.run(json!({}), 3).await?;
    assert_eq!(
        app.settled().await?["ended"],
        json!({ "scored": 0, "left": 3, "error": "auth_failed" })
    );
    Ok(())
}

#[tokio::test]
async fn r6_26_a_run_with_2_errors_names_the_one_of_the_most_jobs() -> Outcome {
    for (titles, most) in [
        (["Broken", "A 1", "Broken too"], "score_unparseable"),
        (["Broken", "A 1", "A 2"], "auth_failed"),
    ] {
        let app = App::with(&titles).await?;
        app.fake.otherwise(|request| match by_title(request) {
            _ if title(request).starts_with("A ") => refused(401),
            broken => broken,
        });
        app.run(json!({}), 3).await?;
        assert_eq!(
            app.settled().await?["ended"],
            json!({ "scored": 0, "left": 3, "error": most })
        );
    }
    Ok(())
}

#[tokio::test]
async fn r6_26_the_error_that_ended_a_run_comes_before_one_that_more_jobs_got() -> Outcome {
    let app = App::with(&["Broken", "Broken too", "A 1", "B 2"]).await?;
    app.call("settings.update", json!({ "scoring_cap": 1 }))
        .await?;
    app.fake.script(streamed("I can't score this job."));
    app.fake.script(streamed("I can't score this job."));
    let (reply, reached, go) = Reply::stream().hold();
    app.fake
        .script(streamed_after(reply, "I can't score this job."));
    app.run(json!({}), 4).await?;
    reached.await?;
    app.scores_at_another_provider().await?;
    go.send(()).map_err(|()| "the server let go of the reply")?;
    assert_eq!(
        app.settled().await?["ended"],
        json!({ "scored": 0, "left": 4, "error": "provider_changed" })
    );
    Ok(())
}

#[tokio::test]
async fn r6_26_what_is_left_of_a_run_is_what_a_press_would_score() -> Outcome {
    let app = App::with(&["A 1", "B 2", "C 3", "D 4", "Left 5", "Tracked 6"]).await?;
    app.call("settings.update", json!({ "scoring_cap": 1 }))
        .await?;
    app.fake.script(scored(50));
    let (reply, reached, _go) = Reply::stream().hold();
    app.fake.script(reply);
    app.run(json!({}), 6).await?;
    reached.await?;
    app.save(&format!("{RESUME}\n\n## Skills\n\n{}", "a".repeat(400)))
        .await?;
    let tracked = app.job("Tracked 6").await?["id"].clone();
    app.call("jobs.apply", json!({ "id": tracked })).await?;
    app.call("scoring.stop", json!({})).await?;
    assert_eq!(
        app.settled().await?["ended"],
        json!({ "scored": 1, "left": 5, "error": "cancelled" }),
        "A 1 has its score, and the other 5 that the press named have none"
    );
    Ok(())
}

#[tokio::test]
async fn r6_26_the_jobs_with_no_score_after_3_tries_are_counted_only_in_sight() -> Outcome {
    let app = App::with(&["Broken"]).await?;
    app.keep_1("Broken older", 30).await?;
    app.call("settings.update", json!({ "scoring_cap": 1 }))
        .await?;
    let open = json!({ "shows_older": true });
    let gave_up = async |view: &Value| app.list(view.clone()).await.map(|list| gave_up(&list));
    for tries in 1..=3 {
        assert_eq!(
            gave_up(&open).await?,
            json!([0, null]),
            "before try {tries}"
        );
        app.run(open.clone(), 2).await?;
        app.settled().await?;
    }
    let of = |jobs: u32| json!([jobs, "score_unparseable"]);
    assert_eq!(gave_up(&json!({})).await?, of(1));
    assert_eq!(gave_up(&open).await?, of(2));
    let id = app.job("Broken older").await?["id"].clone();
    app.call("jobs.trash", json!({ "id": id })).await?;
    assert_eq!(gave_up(&open).await?, of(1));
    Ok(())
}

const DEAREST: &str = "anthropic/claude-fable-5.2";

/// The dollars that the bar names for a press on all jobs of the list.
fn cap(list: &Value) -> f64 {
    let each = list["price"]["each_usd"].as_f64().unwrap_or_default();
    each * f64::from(u32::try_from(names(list).len()).unwrap_or_default())
}

/// A reply that stops with `stop` and costs `usd`.
fn ending(text: &str, stop: &str, usd: f64) -> Reply {
    ending_after(Reply::stream(), text, stop, usd)
}

fn ending_after(reply: Reply, text: &str, stop: &str, usd: f64) -> Reply {
    let word = json!({ "model": "a-model-2026", "choices": [{ "delta": { "content": text } }] });
    let end = json!({
        "model": "a-model-2026",
        "choices": [{ "delta": {}, "finish_reason": stop }],
        "usage": { "prompt_tokens": 5000, "completion_tokens": 800, "cost": usd },
    });
    reply.chunk(format!("data: {word}\n\ndata: {end}\n\ndata: [DONE]\n\n"))
}

impl App {
    /// With the dearest model of the price list, both spend limits off, and jobs scored 1 at a time.
    async fn dear(titles: &[&str]) -> Result<Self, Box<dyn Error>> {
        let app = Self::with(titles).await?;
        let no_limit = json!({
            "scoring_cap": 1, "spend_limit_day_usd": null, "spend_limit_month_usd": null,
        });
        app.call("settings.update", no_limit).await?;
        app.scores_with(DEAREST).await?;
        Ok(app)
    }

    async fn scores_with(&self, model: &str) -> Result<Value, CoreError> {
        let route = json!({ "kind": "score", "provider": "openrouter", "model": model });
        self.call("llm.routes.set", route).await
    }

    /// Tests the connection to the provider, and waits for the end of that test.
    async fn tests_the_connection(&self) -> Outcome {
        let mut events = self.ctx.events.subscribe();
        self.call("llm.providers.test", json!({ "provider": "openrouter" }))
            .await?;
        let ended = "SELECT count(*) FROM operations WHERE kind = 'llm_test' AND finished_at > 0";
        while self.count(ended).await? == 0 {
            events.recv().await?;
        }
        Ok(())
    }

    /// Lets the clock run until the run ends by itself, for 31 hours at most. The clock stands still while the app
    /// works, so a slow computer takes no time from the run.
    async fn ends_by_itself(&self) -> Result<Value, Box<dyn Error>> {
        for _ in 0..31 * 60 {
            self.idles().await?;
            let status = self.call("scoring.status", json!({})).await?;
            if status["run"].is_null() {
                return Ok(status["ended"].clone());
            }
            self.seam.run(Duration::from_mins(1));
        }
        Err(format!("the run goes on after {} calls", self.asked().len()).into())
    }

    /// Waits until each operation that goes on can only wait for the clock: for its next try, or for the end of a hold.
    async fn idles(&self) -> Outcome {
        let works = "WITH running AS (SELECT id FROM operations WHERE state = 'running')
            SELECT EXISTS (SELECT 1 FROM running WHERE id NOT IN (SELECT operation_id FROM llm_calls
                    WHERE operation_id IS NOT NULL AND retry_at > ?1))
                OR (NOT EXISTS (SELECT 1 FROM running) AND EXISTS (
                    SELECT 1 FROM operations LEFT JOIN llm_holds ON llm_holds.id = hold_id
                    WHERE state = 'queued' OR (state = 'waiting' AND until_at <= ?1)))";
        let now = self.ctx.clock.now();
        let read = move |db: &findsyoujobs_store::Connection| {
            Ok(db.query_row(works, [now], |row| row.get(0))?)
        };
        let wait = async {
            while self.ctx.store.read(read).await? {
                tokio::task::yield_now().await;
            }
            Ok(())
        };
        let limit = Deadline::lasting(Duration::from_mins(2));
        Clock::start(0).within(limit, wait).await?
    }

    async fn spent(&self) -> Result<f64, StoreError> {
        let sql = "SELECT total(cost_usd) FROM llm_calls WHERE kind = 'score'";
        let read =
            move |db: &findsyoujobs_store::Connection| Ok(db.query_row(sql, [], |row| row.get(0))?);
        self.ctx.store.read(read).await
    }
}

#[tokio::test]
async fn r6_26_answers_that_use_every_token_the_app_allows_cost_no_more_than_the_bar_named()
-> Outcome {
    let app = App::dear(&["A 1", "B 2", "C 3"]).await?;
    app.fake.otherwise(|request| {
        let body = request.json().unwrap_or_default();
        let allowed = body["max_tokens"].as_f64().unwrap_or(f64::MAX);
        ending("I think", "length", (5_000.0 * 8.0 + allowed * 40.0) / 1e6)
    });
    let named = cap(&app.list(json!({})).await?);
    app.run(json!({}), 3).await?;
    let ended = app.ends_by_itself().await?;
    let spent = app.spent().await?;
    println!(
        "a long answer: named ${named:.4}, spent ${spent:.4}, {} calls",
        app.asked().len()
    );
    assert!(spent <= named, "${spent} of ${named}");
    assert_eq!((&ended["scored"], &ended["left"]), (&json!(0), &json!(3)));
    Ok(())
}

#[tokio::test]
async fn r6_26_empty_answers_cost_no_more_than_the_bar_named_and_the_run_ends_by_itself() -> Outcome
{
    for jobs in [1, 3, 10] {
        let titles: Vec<_> = (0..jobs)
            .map(|number| format!("Engineer {number}"))
            .collect();
        let titles: Vec<_> = titles.iter().map(String::as_str).collect();
        let app = App::dear(&titles).await?;
        app.fake.otherwise(|_| ending("", "stop", 0.07));
        let named = cap(&app.list(json!({})).await?);
        app.run(json!({}), jobs).await?;
        let ended = app.ends_by_itself().await;
        let spent = app.spent().await?;
        println!(
            "empty answers, {jobs} jobs: named ${named:.4}, spent ${spent:.4}, {} calls, {ended:?}",
            app.asked().len()
        );
        assert!(spent <= named, "{jobs} jobs: ${spent} of ${named}");
        let ended = ended?;
        assert_eq!(
            (&ended["scored"], &ended["left"]),
            (&json!(0), &json!(jobs))
        );
        assert_eq!(
            app.named(json!({})).await?,
            jobs,
            "the next press can take them"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r6_26_a_call_that_cost_more_than_its_list_price_makes_the_run_expect_that_cost() -> Outcome
{
    let app = App::dear(&["A 1", "B 2", "C 3"]).await?;
    let list = app.list(json!({})).await?;
    let each = list["price"]["each_usd"].as_f64().ok_or("no price")?;
    app.fake
        .otherwise(move |_| ending(&text_of(50), "stop", 2.0 * each));
    app.run(json!({}), 3).await?;
    let ended = app.ends_by_itself().await?;
    let (spent, named) = (app.spent().await?, cap(&list));
    assert!(spent <= named, "${spent} of ${named}");
    assert_eq!(
        ended,
        json!({ "scored": 1, "left": 2, "error": "price_reached" })
    );
    Ok(())
}

#[tokio::test]
async fn r6_26_a_call_that_still_runs_counts_as_much_as_the_dearest_call_of_the_run() -> Outcome {
    let app = App::dear(&["A 1", "B 2", "C 3", "D 4", "E 5"]).await?;
    app.call("settings.update", json!({ "scoring_cap": 2 }))
        .await?;
    let list = app.list(json!({})).await?;
    let each = list["price"]["each_usd"].as_f64().ok_or("no price")?;
    let dear = move |reply| ending_after(reply, &text_of(50), "stop", 2.0 * each);
    let (waits, reached, go) = Reply::stream().hold();
    app.fake.script(dear(Reply::stream()));
    app.fake.script(dear(waits));
    app.fake.otherwise(move |_| dear(Reply::stream()));
    let mut events = app.ctx.events.subscribe();
    app.run(json!({}), 5).await?;
    reached.await?;
    let open = "SELECT count(*) FROM operations WHERE state IN ('queued', 'running', 'waiting')";
    while app.count(open).await? > 1 {
        events.recv().await?;
    }
    go.send(()).map_err(|()| "the app let go of the call")?;
    let ended = app.ends_by_itself().await?;
    let (spent, named) = (app.spent().await?, cap(&list));
    assert!(spent <= named, "${spent} of ${named}");
    assert_eq!(
        ended,
        json!({ "scored": 2, "left": 3, "error": "price_reached" })
    );
    Ok(())
}

#[tokio::test]
async fn r6_26_the_first_call_of_a_run_goes_alone_until_the_provider_says_what_a_call_costs()
-> Outcome {
    let app = App::with(&["A 1", "B 2", "C 3"]).await?;
    let (first, reached, go) = Reply::stream().hold();
    app.fake
        .script(ending_after(first, &text_of(50), "stop", 0.05));
    app.fake.otherwise(|_| ending(&text_of(50), "stop", 0.05));
    let list = app.list(json!({})).await?;
    assert!(cap(&list) < 0.05, "the list price is far lower: {list}");
    app.run(json!({}), 2).await?;
    reached.await?;
    app.rescore(&app.job("C 3").await?["id"]).await?;
    app.tests_the_connection().await?;
    let started = "SELECT count(*) FROM operations WHERE kind = 'score' AND started_at > 0";
    assert_eq!(app.count(started).await?, 1, "no lane starts a 2nd score");
    go.send(()).map_err(|()| "the app let go of the call")?;
    assert_eq!(
        app.settled().await?["ended"],
        json!({ "scored": 1, "left": 2, "error": "price_reached" })
    );
    assert_eq!(app.asked().len(), 2, "1 score and 1 test of the connection");
    Ok(())
}

#[tokio::test]
async fn r6_26_a_run_ends_after_the_1_call_that_passed_the_price() -> Outcome {
    for (seen, takes) in [(None, 0.05), (Some(0.05), 0.2)] {
        let app = App::with(&[]).await?;
        if let Some(usd) = seen {
            app.keep(&["Seen 1"]).await?;
            app.fake.script(ending(&text_of(50), "stop", usd));
            app.run(json!({}), 1).await?;
            app.settled().await?;
        }
        app.keep(&["A 2", "B 3", "C 4"]).await?;
        app.fake
            .otherwise(move |_| ending(&text_of(50), "stop", takes));
        let named = cap(&app.list(json!({})).await?);
        assert!(named < takes, "1 call at ${takes} passes ${named}");
        let (calls, spent) = (app.asked().len(), app.spent().await?);
        app.run(json!({}), 3).await?;
        assert_eq!(
            app.settled().await?["ended"],
            json!({ "scored": 1, "left": 2, "error": "price_reached" }),
            "${takes} after {seen:?}"
        );
        assert_eq!(app.asked().len() - calls, 1);
        let over = app.spent().await? - spent - named;
        assert!(
            over < takes,
            "${over} over the price, by 1 call of ${takes}"
        );
        assert_eq!(app.list(json!({})).await?["price"]["each_usd"], takes);
    }
    Ok(())
}

#[tokio::test]
async fn r6_26_the_calls_that_run_when_the_price_rises_end_and_no_other_starts() -> Outcome {
    let titles = ["First 50", "A 1", "B 2", "C 3", "D 4", "E 5", "F 6"];
    let app = App::with(&titles).await?;
    let named = cap(&app.list(json!({})).await?);
    app.fake.script(ending(&text_of(50), "stop", 0.001));
    let mut held = Held {
        reached: Vec::new(),
        go: Vec::new(),
    };
    for _ in 0..4 {
        let (reply, reached, go) = Reply::stream().hold();
        app.fake
            .script(ending_after(reply, &text_of(50), "stop", 0.05));
        held.reached.push(reached);
        held.go.push(go);
    }
    app.run(json!({}), 7).await?;
    held.reached().await?;
    held.release()?;
    assert_eq!(
        app.settled().await?["ended"],
        json!({ "scored": 5, "left": 2, "error": "price_reached" })
    );
    assert_eq!(app.asked().len(), 5);
    let over = app.spent().await? - named;
    assert!(over < 4.0 * 0.05, "${over} over the price, by 4 calls");
    assert!(over > 0.05, "${over}: more than 1 call passed the price");
    Ok(())
}

#[tokio::test]
async fn r6_26_a_first_call_that_the_provider_takes_nothing_for_lets_the_others_start() -> Outcome {
    let app = App::with(&["First 50", "A 1", "B 2"]).await?;
    app.fake.script(ending(&text_of(50), "stop", 0.0));
    let (second, is_second_there, _second) = Reply::stream().hold();
    let (third, is_third_there, _third) = Reply::stream().hold();
    app.fake.script(second);
    app.fake.script(third);
    app.run(json!({}), 3).await?;
    is_second_there.await?;
    is_third_there.await?;
    Ok(())
}

#[tokio::test]
async fn r6_26_the_bar_names_what_the_provider_took_for_a_score_of_this_model() -> Outcome {
    let app = App::with(&["A 1"]).await?;
    app.fake.otherwise(|_| ending(&text_of(50), "stop", 0.05));
    let old = app.list(json!({})).await?;
    app.press(&names(&old), &old).await?;
    app.settled().await?;
    app.keep(&["B 2", "C 3"]).await?;
    let list = app.list(json!({})).await?;
    assert_eq!(list["price"]["each_usd"], 0.05);
    let before = app.spent().await?;
    app.press(&names(&list), &old).await?;
    assert_eq!(
        app.settled().await?["ended"],
        json!({ "scored": 0, "left": 2, "error": "price_reached" }),
        "a press at the old price is a press for less than 1 call"
    );
    app.run(json!({}), 2).await?;
    assert_eq!(app.settled().await?["ended"], Value::Null);
    let (spent, named) = (app.spent().await? - before, cap(&list));
    assert!(spent <= named + 1e-9, "${spent} of ${named}");
    app.scores_with(DEAREST).await?;
    app.keep(&["D 4"]).await?;
    let other = app.list(json!({})).await?["price"]["each_usd"].clone();
    assert!(
        other.as_f64() > Some(0.2),
        "another model has its own price: {other}"
    );
    Ok(())
}

#[tokio::test]
async fn r6_26_the_bar_names_what_the_provider_took_for_a_test_of_this_model() -> Outcome {
    let app = App::with(&["A 1"]).await?;
    app.fake.otherwise(|_| ending(&text_of(50), "stop", 0.05));
    app.tests_the_connection().await?;
    let list = app.list(json!({})).await?;
    app.run(json!({}), 1).await?;
    app.settled().await?;
    let (spent, named) = (app.spent().await?, cap(&list));
    assert!(spent <= named, "${spent} of ${named}");
    Ok(())
}

#[tokio::test]
async fn r6_26_a_second_try_starts_only_if_the_longest_answer_still_fits() -> Outcome {
    let app = App::dear(&["A 1"]).await?;
    let list = app.list(json!({})).await?;
    let named = cap(&list);
    app.fake.script(ending("", "stop", 0.5 * named));
    app.fake.otherwise(move |_| ending("", "stop", named));
    app.run(json!({}), 1).await?;
    app.ends_by_itself().await?;
    let spent = app.spent().await?;
    assert!(spent <= named, "${spent} of ${named}");
    assert_eq!(app.job("A 1").await?["score_error"], "empty_reply");
    Ok(())
}

#[tokio::test]
async fn r6_26_what_a_run_did_not_spend_is_not_for_the_next_run() -> Outcome {
    let app = App::dear(&["A 1", "B 2", "C 3"]).await?;
    app.fake.otherwise(|_| ending(&text_of(50), "stop", 0.001));
    app.run(json!({}), 3).await?;
    app.ends_by_itself().await?;
    let before = app.spent().await?;
    app.keep(&["D 4"]).await?;
    let list = app.list(json!({})).await?;
    let named = cap(&list);
    app.fake.otherwise(move |_| ending("", "stop", 0.9 * named));
    app.run(json!({}), 1).await?;
    app.ends_by_itself().await?;
    let spent = app.spent().await? - before;
    assert!(spent <= named, "${spent} of ${named}");
    Ok(())
}

#[tokio::test]
async fn r6_26_the_reached_price_is_why_the_run_ended_and_no_job_without_a_call_gets_an_error()
-> Outcome {
    let app = App::dear(&["A 1", "B 2", "C 3"]).await?;
    let list = app.list(json!({})).await?;
    let each = list["price"]["each_usd"].as_f64().ok_or("no price")?;
    app.fake
        .otherwise(move |_| ending("I can't score this job.", "stop", 1.4 * each));
    app.run(json!({}), 3).await?;
    assert_eq!(
        app.ends_by_itself().await?,
        json!({ "scored": 0, "left": 3, "error": "price_reached" })
    );
    assert_eq!(app.asked().len(), 2);
    assert_eq!(app.job("B 2").await?["score_error"], "score_unparseable");
    assert_eq!(app.job("C 3").await?["score_error"], Value::Null);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_job_that_keeps_an_old_score_counts_as_left() -> Outcome {
    let app = App::with(&["A 80"]).await?;
    app.run(json!({}), 1).await?;
    app.settled().await?;
    app.seam.move_wall(DAY);
    app.save(&format!("# Asha Verma\n\n- {}", "a".repeat(400)))
        .await?;
    app.fake.otherwise(|_| streamed("I can't score this job."));
    app.run(json!({}), 1).await?;
    assert_eq!(
        app.settled().await?["ended"],
        json!({ "scored": 0, "left": 1, "error": "score_unparseable" })
    );
    Ok(())
}

#[tokio::test]
async fn r6_26_a_press_makes_no_call_with_another_provider_or_model_than_the_bar_showed() -> Outcome
{
    for (what, other_provider, same_model) in [
        ("another provider", true, false),
        ("the same model at another provider", true, true),
        ("another model", false, false),
    ] {
        let app = App::with(&["A 1", "B 2"]).await?;
        let bar = app.list(json!({})).await?;
        let other = match other_provider {
            true => Some(app.scores_at_another_provider().await?),
            false => app.scores_with(DEAREST).await.map(|_| None)?,
        };
        if same_model {
            let model = &bar["price"]["model"];
            let route = json!({ "kind": "score", "provider": "openai", "model": model });
            app.call("llm.routes.set", route).await?;
        }
        app.press(&names(&bar), &bar).await?;
        let ended = app.settled().await?["ended"].clone();
        let elsewhere = other.map_or(0, |other| other.requests().len());
        println!(
            "{what}: {} and {elsewhere} calls, {ended}",
            app.asked().len()
        );
        assert_eq!((app.asked().len(), elsewhere), (0, 0), "{what}");
        assert_eq!(
            ended,
            json!({ "scored": 0, "left": 2, "error": "provider_changed" }),
            "{what}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r6_26_a_crash_after_a_score_and_before_its_operation_ends_loses_no_job_from_the_count()
-> Outcome {
    let app = App::with(&["First 50", "A 1", "B 2", "C 3", "D 4"]).await?;
    let mut held = app.hold_4();
    app.run(json!({}), 5).await?;
    held.reached().await?;
    let first = held.go.remove(0);
    first
        .send(())
        .map_err(|()| "the server let go of the reply")?;
    app.until(|status| status["run"]["scored"] == 2).await?;
    app.ctx
        .store
        .write(|db| {
            Ok(db.execute(
                "UPDATE operations SET state = 'running', result = NULL, finished_at = NULL,
                    finished_running_ms = NULL WHERE kind = 'score' AND state = 'succeeded'",
                [],
            )?)
        })
        .await?;
    let app = app.restarted().await?;
    assert_eq!(
        app.settled().await?["ended"],
        json!({ "scored": 2, "left": 3, "error": null })
    );
    assert_eq!(app.named(json!({})).await?, 3);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_job_that_failed_is_offered_again_only_after_its_run() -> Outcome {
    let app = App::with(&["Broken", "B 2"]).await?;
    app.call("settings.update", json!({ "scoring_cap": 1 }))
        .await?;
    app.fake.script(streamed("I can't score this job."));
    let (reply, reached, go) = Reply::stream().hold();
    app.fake.script(streamed_after(reply, &text_of(50)));
    let bar = app.list(json!({})).await?;
    app.press(&names(&bar), &bar).await?;
    reached.await?;
    assert_eq!(app.named(json!({})).await?, 0, "its own run goes on");
    app.press(&names(&bar), &bar).await?;
    go.send(()).map_err(|()| "the server let go of the reply")?;
    app.settled().await?;
    assert_eq!(app.asked(), ["Broken", "B 2"]);
    assert_eq!(app.named(json!({})).await?, 1);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_job_that_became_an_application_after_the_bar_named_it_costs_nothing() -> Outcome {
    let app = App::with(&["Tracked 1", "B 2"]).await?;
    let bar = app.list(json!({})).await?;
    let tracked = app.job("Tracked 1").await?;
    let application = json!({
        "title": "Tracked 1", "company": "Acme", "stage": "applied", "applied_at": NOW,
        "url": tracked["url"], "notes": null,
    });
    app.call("applications.add_manual", application).await?;
    let pressed = app.press(&names(&bar), &bar).await?;
    assert_eq!(pressed["run"]["total"], 1);
    app.settled().await?;
    assert_eq!(app.asked(), ["B 2"]);
    Ok(())
}

#[tokio::test]
async fn r6_26_the_price_covers_each_byte_of_the_longest_prompt_and_every_token_of_the_answer()
-> Outcome {
    let short = "Build it. ".repeat(30);
    let dear = (10.0, 40.0);
    for (what, model, description, (input, output)) in [
        ("words", DEAREST, short, dear),
        (
            "3 bytes a letter",
            DEAREST,
            "हम एक इंजीनियर खोज रहे हैं। ".repeat(30),
            dear,
        ),
        (
            "a long prompt",
            "anthropic/claude-haiku-5.5",
            "Build it. ".repeat(12_000),
            (0.625, 2.5),
        ),
    ] {
        let app = App::with(&["A 1"]).await?;
        app.scores_with(model).await?;
        let long = posting("Long 2", NOW, &description);
        let keep = move |db: &_| jobs::insert(db, &long, NOW).map(drop);
        app.ctx.store.write(keep).await?;
        let list = app.list(json!({})).await?;
        app.run(json!({}), 2).await?;
        app.settled().await?;
        let requests = app.fake.requests();
        let request = requests.iter().find(|request| title(request) == "Long 2");
        let body = request.ok_or("no call for the long job")?.json()?;
        let texts = [0, 1].map(|at| body["messages"][at]["content"].as_str().map_or(0, str::len));
        let bytes = f64::from(u32::try_from(texts[0] + texts[1])?);
        let answer = body["max_tokens"].as_f64().ok_or("no limit")? * output;
        let around_the_messages = 64.0;
        let worst = ((bytes + around_the_messages) * input + answer) / 1e6;
        let each = list["price"]["each_usd"].as_f64().ok_or("no price")?;
        assert!(each >= worst, "{what}: ${each} for ${worst}");
        assert!(
            each < worst + 200.0 * input / 1e6,
            "{what}: ${each} for ${worst}"
        );
        assert_eq!(list["price"]["model"], model);
    }
    Ok(())
}

#[tokio::test]
async fn r6_26_a_model_that_no_price_list_has_gets_1_paid_call_for_each_job() -> Outcome {
    let app = App::dear(&["A 1", "B 2", "C 3"]).await?;
    app.scores_with("a-maker/a-model").await?;
    app.fake.otherwise(|_| ending("", "stop", 0.07));
    let bar = app.list(json!({})).await?;
    assert_eq!(bar["price"]["each_usd"], Value::Null);
    let started = app.press(&names(&bar), &bar).await?;
    assert_eq!(started["run"]["most_usd"], Value::Null);
    let ended = app.ends_by_itself().await?;
    assert_eq!((&ended["scored"], &ended["left"]), (&json!(0), &json!(3)));
    assert_eq!(app.asked().len(), 3);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_free_call_is_not_the_paid_call_of_its_job() -> Outcome {
    let app = App::dear(&["A 1"]).await?;
    app.scores_with("a-maker/a-model").await?;
    app.fake.script(refused(500));
    app.fake.otherwise(|_| ending(&text_of(50), "stop", 0.07));
    app.run(json!({}), 1).await?;
    assert_eq!(app.ends_by_itself().await?, Value::Null);
    assert_eq!(app.job("A 1").await?["fit"]["score"], 50);
    assert_eq!(app.asked().len(), 2);
    Ok(())
}

#[tokio::test]
async fn r6_26_a_job_scored_by_itself_costs_no_more_than_its_card_named() -> Outcome {
    let app = App::dear(&["A 1"]).await?;
    app.fake.otherwise(|_| ending("", "stop", 0.07));
    let job = app.job("A 1").await?;
    let named = job["price"]["each_usd"].as_f64().ok_or("no price")?;
    app.rescore(&job["id"]).await?;
    app.ends_by_itself().await?;
    let spent = app.spent().await?;
    assert!(spent <= named, "${spent} of ${named}");
    assert_eq!(app.job("A 1").await?["score_error"], "empty_reply");
    Ok(())
}

#[tokio::test]
async fn r6_26_a_run_with_a_failed_job_that_a_quit_cuts_says_so_and_stays_resumed() -> Outcome {
    let app = App::with(&["Broken", "B 2", "C 3"]).await?;
    app.keep_1("Older 40", 40).await?;
    app.call("settings.update", json!({ "scoring_cap": 1 }))
        .await?;
    app.fake.script(streamed("I can't score this job."));
    let (reply, reached, _go) = Reply::stream().hold();
    app.fake.script(reply);
    let (reply, reached_after, go) = Reply::stream().hold();
    app.fake.script(streamed_after(reply, &text_of(50)));
    app.run(json!({}), 3).await?;
    reached.await?;
    let app = app.restarted().await?;
    reached_after.await?;
    let joined = app.run(json!({ "shows_older": true }), 10).await?;
    assert_eq!(joined["run"]["total"], 4);
    assert_eq!(joined["run"]["is_resumed"], true, "{joined}");
    go.send(()).map_err(|()| "the server let go of the reply")?;
    assert_eq!(
        app.settled().await?["ended"],
        json!({ "scored": 2, "left": 2, "error": null })
    );
    Ok(())
}

#[tokio::test]
async fn r6_26_a_run_with_a_failed_job_that_the_user_stops_was_cancelled() -> Outcome {
    let app = App::with(&["Broken", "Broken too", "B 2"]).await?;
    app.call("settings.update", json!({ "scoring_cap": 1 }))
        .await?;
    app.fake.script(streamed("I can't score this job."));
    app.fake.script(streamed("I can't score this job."));
    let (reply, reached, _go) = Reply::stream().hold();
    app.fake.script(reply);
    app.run(json!({}), 3).await?;
    reached.await?;
    app.call("scoring.stop", json!({})).await?;
    assert_eq!(
        app.settled().await?["ended"],
        json!({ "scored": 0, "left": 3, "error": "cancelled" })
    );
    Ok(())
}
