//! The waits, the retries and the spend limits of every model call, through the actions: a real
//! store, the real runner, a server that answers as a provider would, and a clock the test moves.

#[path = "common/model.rs"]
mod model;
#[path = "common/price.rs"]
mod price;

use std::error::Error;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use std::{env, iter};

use findsyoujobs_core::clock::{Clock, Deadline, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use findsyoujobs_store::llm::{self as calls, Sent, Settled};
use findsyoujobs_store::{Connection, Store, StoreError, new_id};
use model::{connect_to, streamed, streamed_after};
use price::price;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::task::JoinHandle;

type Outcome = Result<(), Box<dyn Error>>;

/// 2026-12-24 14:20 UTC.
const NOW: i64 = 1_798_122_000_000;
const SECOND: i64 = 1_000;
const MINUTE: i64 = 60 * SECOND;
const HOUR: i64 = 60 * MINUTE;
const ANSWER: &str = "===SCORE===\n70\n===REASONS===\n- fit | You ran billing | \"own the billing service\"\n===BREAKDOWN===\nBackend\n===FACTORS===\ncore_stack: 0.9 | Python\n";
const DUTIES: &str = "You own the billing service from its database to its screens. You talk to the \
    customers who use it every week, you write down what breaks for them, and you ship the fix \
    yourself. You review the work of 3 other engineers and you are on call 1 week in 6.";

struct App {
    fake: FakeLlm,
    ctx: Ctx,
    seam: Seam,
    dispatcher: Dispatcher,
    queue: JoinHandle<()>,
    folder: TempDir,
}

impl App {
    async fn on(
        folder: TempDir,
        fake: FakeLlm,
        secrets: Secrets,
        now: i64,
    ) -> Result<Self, Box<dyn Error>> {
        let (clock, seam) = Clock::seam(now, 0);
        let ctx = Ctx::new(
            folder.path().to_owned(),
            Arc::new(Store::open(folder.path())?),
            Arc::new(clock),
        )?;
        let ctx = Ctx { secrets, ..ctx };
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

    /// With a resume, a model that only scores, every job 70 for $0.0004, and `jobs` jobs, which the app
    /// scores 1 at a time.
    async fn with(jobs: u32) -> Result<Self, Box<dyn Error>> {
        Self::at(NOW, jobs).await
    }

    async fn at(now: i64, jobs: u32) -> Result<Self, Box<dyn Error>> {
        let fake = FakeLlm::start().await?;
        fake.otherwise(|_| streamed(ANSWER));
        let app = Self::on(TempDir::new()?, fake, Secrets::in_memory()?, now).await?;
        connect_to(&app.fake, &app.ctx).await?;
        app.call("llm.routes.set", json!({ "kind": "extract" }))
            .await?;
        let resume = json!({
            "markdown": "# Asha Verma\n\nBackend engineer, Pune.", "source_format": "typed",
            "source_filename": null,
        });
        app.call("resume.save", resume).await?;
        app.set(json!({ "scoring_cap": 1 })).await?;
        let keep = move |db: &Connection| {
            (0..jobs).try_for_each(|number| jobs::insert(db, &posting(number), now).map(drop))
        };
        app.ctx.store.write(keep).await?;
        Ok(app)
    }

    /// Kills the app, and starts it `later` milliseconds after on the same data folder.
    async fn restarted(self, later: i64) -> Result<Self, Box<dyn Error>> {
        self.queue.abort();
        let now = self.ctx.clock.now() + later;
        self.ctx.store.close()?;
        Self::on(self.folder, self.fake, self.ctx.secrets.clone(), now).await
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
    }

    async fn set(&self, change: Value) -> Result<Value, CoreError> {
        self.call("settings.update", change).await
    }

    async fn scores_with_the_dearest_model(&self) -> Result<Value, CoreError> {
        let model = "anthropic/claude-fable-5.2";
        let route = json!({ "kind": "score", "provider": "openrouter", "model": model });
        self.call("llm.routes.set", route).await
    }

    async fn score(&self) -> Result<Value, CoreError> {
        let list = self.call("jobs.list", json!({})).await?;
        let press = json!({ "jobs": list["to_score"], "price": price(&list) });
        self.call("scoring.run", press).await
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

    /// The hold that the whole run waits for.
    async fn held(&self) -> Result<Value, Box<dyn Error>> {
        let status = self.until(|status| status["run"]["waits_for"].is_object());
        Ok(status.await?["run"]["waits_for"].clone())
    }

    async fn settled(&self) -> Result<Value, Box<dyn Error>> {
        self.until(|status| status["run"].is_null()).await
    }

    async fn holds(&self) -> Result<Vec<Value>, Box<dyn Error>> {
        let holds = self.call("llm.holds.list", json!({})).await?;
        Ok(holds["holds"].as_array().ok_or("no holds")?.clone())
    }

    /// Lets the clock run in steps of 1 s until the server has heard `calls`, and returns the
    /// seconds.
    async fn seconds_until(&self, calls: usize, most: u32) -> Result<u32, Box<dyn Error>> {
        for second in 0..=most {
            if self.hears(calls).await? {
                return Ok(second);
            }
            self.seam.run(Duration::from_secs(1));
        }
        Err(format!("{} calls after {most} s", self.fake.requests().len()).into())
    }

    /// Whether the server hears `calls` calls before the app comes to rest.
    async fn hears(&self, calls: usize) -> Result<bool, Box<dyn Error>> {
        self.rests().await?;
        Ok(self.fake.requests().len() >= calls)
    }

    /// Waits until the app has nothing left to do before the clock moves: no call is on its way, each
    /// run waits for its next attempt, and no run is left that could start.
    async fn rests(&self) -> Outcome {
        let wait = async {
            while self.is_busy().await? {
                tokio::task::yield_now().await;
            }
            Ok::<_, Box<dyn Error>>(())
        };
        let limit = Deadline::lasting(Duration::from_secs(30));
        Clock::start(0).within(limit, wait).await?
    }

    async fn is_busy(&self) -> Result<bool, StoreError> {
        let now = self.ctx.clock.now();
        let busy = "SELECT EXISTS (SELECT 1 FROM llm_calls WHERE state = 'sent')
            OR EXISTS (SELECT 1 FROM operations AS run WHERE state = 'running'
                AND ifnull((SELECT retry_at FROM llm_calls WHERE operation_id = run.id
                    ORDER BY rowid DESC LIMIT 1), 0) <= ?1)
            OR (EXISTS (SELECT 1 FROM operations WHERE state = 'queued')
                AND NOT EXISTS (SELECT 1 FROM operations WHERE state = 'running'))
            OR EXISTS (SELECT 1 FROM llm_holds JOIN operations ON hold_id = llm_holds.id
                WHERE cleared_at IS NULL AND until_at <= ?1)";
        let read = move |db: &Connection| Ok(db.query_row(busy, [now], |row| row.get(0))?);
        self.ctx.store.read(read).await
    }

    async fn count(&self, sql: &'static str) -> Result<i64, StoreError> {
        let read = move |db: &Connection| Ok(db.query_row(sql, [], |row| row.get(0))?);
        self.ctx.store.read(read).await
    }

    async fn scored(&self) -> Result<i64, StoreError> {
        self.count("SELECT count(*) FROM jobs WHERE score IS NOT NULL")
            .await
    }

    /// Keeps 1 call in the ledger that cost `dollars` at `at`, or an amount nobody knows.
    async fn spend(&self, dollars: Option<f64>, at: i64) -> Result<(), StoreError> {
        let add = move |db: &Connection| {
            let id = new_id();
            let sent = Sent {
                id: id.clone(),
                operation_id: None,
                kind: "tailor".to_owned(),
                provider: "anthropic".to_owned(),
                model: "claude-opus-5-6".to_owned(),
                attempt: 1,
                created_at: at,
            };
            calls::sent(db, &sent)?;
            let source = match dollars {
                Some(_) => "price_list",
                None => "unknown",
            };
            let end = Settled {
                state: "ok".to_owned(),
                error_code: None,
                tokens_in: Some(1_000),
                tokens_out: Some(100),
                tokens_cache_read: None,
                tokens_cache_write: None,
                cost_usd: dollars,
                cost_source: source.to_owned(),
                latency_ms: Some(1),
            };
            calls::settle(db, &id, &end)
        };
        self.ctx.store.write(add).await
    }
}

fn posting(number: u32) -> ScannedJob {
    ScannedJob {
        canonical_url: Some(format!("https://acme.example/{number}")),
        fingerprint: None,
        title: format!("Engineer {number}"),
        company: "Acme".to_owned(),
        location_text: "Pune".to_owned(),
        workplace: "onsite",
        description: DUTIES.to_owned(),
        posted_at: Some(NOW - i64::from(number)),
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
        search_text: format!("engineer {number}"),
        role_key: None,
    }
}

fn refused(status: u16, headers: &[(&str, &str)]) -> Reply {
    Reply::new(status, headers)
        .chunk(json!({ "error": { "code": status, "message": "no" } }).to_string())
}

fn costing(dollars: f64) -> Reply {
    let text = json!({ "model": "a-model-2026", "choices": [{ "delta": { "content": ANSWER } }] });
    let end = json!({
        "model": "a-model-2026",
        "choices": [{ "delta": {}, "finish_reason": "stop" }],
        "usage": { "prompt_tokens": 10, "completion_tokens": 10, "cost": dollars },
    });
    Reply::stream().chunk(format!("data: {text}\n\ndata: {end}\n\ndata: [DONE]\n\n"))
}

#[tokio::test]
async fn r3_8_a_retry_after_of_60_s_holds_60_s_and_then_1_call_goes_out() -> Outcome {
    let app = App::with(20).await?;
    app.set(json!({ "scoring_cap": 4 })).await?;
    app.fake.script(streamed(ANSWER));
    let mut asked = Vec::new();
    for _ in 0..4 {
        let (reply, reached, go) = Reply::nothing().hold();
        app.fake
            .script(reply.head(429, &[("Retry-After", "60")]).chunk("{}"));
        asked.push((reached, go));
    }
    app.score().await?;
    let mut lets_go = Vec::new();
    for (reached, go) in asked {
        reached.await?;
        lets_go.push(go);
    }
    for go in lets_go {
        go.send(()).map_err(|()| "the server let go of the reply")?;
    }

    let hold = app.held().await?;
    assert_eq!(hold["reason"], "rate_limited");
    assert_eq!(hold["provider"], "openrouter");
    assert_eq!(hold["until"], NOW + MINUTE);
    assert_eq!(hold["waiting"], 19, "no job failed");
    app.seam.run(Duration::from_secs(59));
    assert!(
        !app.hears(6).await?,
        "a call left before the 60 s were over"
    );

    let (probe, reached, go) = Reply::stream().hold();
    app.fake.script(streamed_after(probe, ANSWER));
    app.seam.run(Duration::from_secs(1));
    reached.await?;
    assert_eq!(app.fake.requests().len(), 6, "more than 1 call went out");
    go.send(()).map_err(|()| "the server let go of the reply")?;
    app.settled().await?;
    assert_eq!(app.scored().await?, 20);
    assert_eq!(app.fake.requests().len(), 24);
    assert_eq!(app.holds().await?, [] as [Value; 0]);
    Ok(())
}

#[tokio::test]
async fn r3_8_a_500_gets_3_calls_with_growing_gaps_and_then_the_job_names_the_error() -> Outcome {
    let app = App::with(1).await?;
    app.fake.otherwise(|_| refused(500, &[]));
    app.score().await?;
    assert!(app.hears(1).await?);
    let first = app.seconds_until(2, 4).await?;
    let second = app.seconds_until(3, 8).await?;
    app.settled().await?;
    assert!(!app.hears(4).await?);
    let list = app.call("jobs.list", json!({})).await?;
    let job = app
        .call("jobs.get", json!({ "id": list["jobs"][0]["id"] }))
        .await?;
    assert_eq!(job["score_error"], "provider_error");
    let rows = "SELECT count(*) FROM llm_calls WHERE state = 'failed'
        AND error_code = 'provider_error' AND (attempt = 3) = (retry_at IS NULL)";
    assert_eq!(app.count(rows).await?, 3);
    let gaps = "SELECT max(retry_at - created_at) FROM llm_calls WHERE attempt = 1";
    assert!(
        app.count(gaps).await? <= 4 * SECOND,
        "{first} s, {second} s"
    );
    Ok(())
}

#[tokio::test]
async fn r3_8_a_call_that_works_the_second_time_scores_its_job() -> Outcome {
    let app = App::with(1).await?;
    app.fake.script(refused(500, &[]));
    app.score().await?;
    app.seconds_until(2, 4).await?;
    app.settled().await?;
    assert_eq!(app.scored().await?, 1);
    Ok(())
}

#[tokio::test]
async fn r3_8_a_refused_key_and_an_empty_account_get_no_second_try() -> Outcome {
    let app = App::with(1).await?;
    app.fake.otherwise(|_| refused(401, &[]));
    app.score().await?;
    app.settled().await?;
    app.seam.run(Duration::from_mins(5));
    assert!(!app.hears(2).await?);

    app.fake.otherwise(|_| refused(402, &[]));
    app.score().await?;
    let hold = app.held().await?;
    assert_eq!(hold["reason"], "credits_out");
    assert_eq!(hold["until"], Value::Null);
    app.seam.run(Duration::from_hours(9));
    assert!(!app.hears(3).await?);
    Ok(())
}

#[tokio::test]
async fn r3_9_5_refused_keys_in_a_row_stop_the_calls_and_a_new_key_starts_them_again() -> Outcome {
    let app = App::with(40).await?;
    app.fake.otherwise(|_| refused(401, &[]));
    app.score().await?;
    let hold = app.held().await?;
    assert_eq!(hold["reason"], "auth_failed");
    assert_eq!(hold["until"], NOW + MINUTE);
    assert_eq!(hold["waiting"], 36);
    assert_eq!(app.fake.requests().len(), 5);

    for (calls, wait) in [(6, 60), (7, 120), (8, 240)] {
        app.seam.run(Duration::from_secs(wait - 1));
        assert!(!app.hears(calls).await?);
        app.seam.run(Duration::from_secs(1));
        assert!(app.hears(calls).await?, "no probe after {wait} s");
        assert!(!app.hears(calls + 1).await?);
    }

    app.fake.otherwise(|_| streamed(ANSWER));
    connect_to(&app.fake, &app.ctx).await?;
    app.settled().await?;
    assert_eq!(
        app.scored().await?,
        36,
        "the 4 that failed first need a new run"
    );
    app.score().await?;
    app.settled().await?;
    assert_eq!(app.scored().await?, 40);
    Ok(())
}

#[tokio::test]
async fn r3_9_a_failing_provider_is_paused_and_try_again_sends_1_call_at_once() -> Outcome {
    let app = App::with(3).await?;
    app.fake.otherwise(|_| refused(503, &[]));
    app.score().await?;
    app.seconds_until(5, 60).await?;
    let hold = app.held().await?;
    assert_eq!(hold["reason"], "paused");
    assert_eq!(hold["waiting"], 2, "the first job used its 3 calls");
    assert!(!app.hears(6).await?);

    let retry = json!({ "provider": "openrouter" });
    app.call("llm.holds.retry", retry.clone()).await?;
    assert!(app.hears(6).await?);
    assert!(!app.hears(7).await?);
    assert_eq!(app.held().await?["reason"], "paused");

    app.fake.otherwise(|_| streamed(ANSWER));
    app.call("llm.holds.retry", retry).await?;
    app.settled().await?;
    assert_eq!(app.scored().await?, 2);
    Ok(())
}

#[tokio::test]
async fn r2_33_a_lost_network_holds_the_run_and_is_tried_at_its_times_and_after_a_sleep() -> Outcome
{
    let app = App::with(10).await?;
    app.fake.otherwise(|_| Reply::nothing());
    app.score().await?;
    app.seconds_until(3, 12).await?;
    let hold = app.held().await?;
    assert_eq!(hold["reason"], "network");
    assert_eq!(hold["waiting"], 10, "no job failed for a lost network");
    app.seam.run(Duration::from_secs(15));
    assert!(app.hears(4).await?);
    assert!(!app.hears(5).await?);

    app.fake.otherwise(|_| streamed(ANSWER));
    app.held().await?;
    app.seam.sleep(Duration::from_secs(1));
    app.settled().await?;
    assert_eq!(app.scored().await?, 10);
    Ok(())
}

#[tokio::test]
async fn r3_17_a_hold_stops_its_provider_alone_and_moving_the_work_ends_its_scoring_run() -> Outcome
{
    let app = App::with(4).await?;
    let other = FakeLlm::start().await?;
    other.otherwise(|_| streamed(ANSWER));
    let local = json!({ "provider": "local", "key": null, "base_url": other.url() });
    app.call("llm.providers.connect", local).await?;
    app.fake.script(refused(429, &[("Retry-After", "7200")]));
    app.score().await?;
    assert_eq!(app.held().await?["until"], NOW + 2 * HOUR);

    let route = json!({ "kind": "score", "provider": "local", "model": "a-model" });
    app.call("llm.routes.set", route).await?;
    let ended = app.settled().await?["ended"].clone();
    assert_eq!(ended["error"], "provider_changed", "{ended}");
    assert_eq!((app.fake.requests().len(), other.requests().len()), (1, 0));
    app.score().await?;
    app.settled().await?;
    assert_eq!(app.scored().await?, 4);
    assert_eq!((app.fake.requests().len(), other.requests().len()), (1, 4));
    assert_eq!(
        app.holds().await?.len(),
        1,
        "the first provider still waits"
    );
    Ok(())
}

#[tokio::test]
async fn r3_17_a_model_that_is_gone_holds_that_model_alone() -> Outcome {
    let app = App::with(2).await?;
    let gone = json!({ "error": { "code": 400, "message": "x is not a valid model ID" } });
    app.fake
        .script(Reply::new(400, &[]).chunk(gone.to_string()));
    app.score().await?;
    let hold = app.held().await?;
    assert_eq!(hold["reason"], "model_unavailable");
    assert!(hold["model"].is_string());
    let route = json!({ "kind": "score", "provider": "openrouter", "model": "another" });
    app.call("llm.routes.set", route).await?;
    let ended = app.settled().await?["ended"].clone();
    assert_eq!(ended["error"], "provider_changed", "{ended}");
    app.score().await?;
    app.settled().await?;
    assert_eq!(app.scored().await?, 2);
    Ok(())
}

#[tokio::test]
async fn r3_17_a_hold_outlives_a_crash_and_then_1_call_goes_out() -> Outcome {
    let app = App::with(3).await?;
    app.fake.script(refused(429, &[("Retry-After", "60")]));
    app.score().await?;
    app.held().await?;

    let app = app.restarted(20 * SECOND).await?;
    let hold = app.held().await?;
    assert_eq!(hold["until"], NOW + MINUTE);
    assert_eq!(hold["waiting"], 3);
    app.seam.run(Duration::from_secs(39));
    assert!(!app.hears(2).await?);
    let (probe, reached, _go) = Reply::stream().hold();
    app.fake.script(streamed_after(probe, ANSWER));
    app.seam.run(Duration::from_secs(1));
    reached.await?;
    assert_eq!(app.fake.requests().len(), 2);

    let app = app.restarted(0).await?;
    app.settled().await?;
    assert_eq!(app.scored().await?, 2, "the crash cut the job of the probe");
    Ok(())
}

#[tokio::test]
async fn r2_24_a_clock_set_back_during_a_hold_makes_it_no_longer() -> Outcome {
    let app = App::with(1).await?;
    app.fake.script(refused(429, &[("Retry-After", "60")]));
    app.score().await?;
    app.held().await?;
    app.seam.move_wall(-24 * HOUR);
    let waited = app.seconds_until(2, 24 * 3_600).await?;
    assert!(waited >= 60, "a call after {waited} s");
    app.settled().await?;
    assert_eq!(app.scored().await?, 1);
    Ok(())
}

#[tokio::test]
async fn r3_17_stop_ends_the_runs_that_wait_for_a_hold() -> Outcome {
    let app = App::with(3).await?;
    app.fake.script(refused(429, &[("Retry-After", "60")]));
    app.score().await?;
    app.held().await?;
    let stopped = app.call("scoring.stop", json!({})).await?;
    assert_eq!(stopped["run"], Value::Null);
    assert_eq!(app.holds().await?.len(), 1);
    app.seam.run(Duration::from_mins(2));
    assert_eq!(app.holds().await?, Vec::<Value>::new());
    assert!(!app.hears(2).await?);
    let list = app.call("jobs.list", json!({})).await?;
    assert_eq!(list["to_score"].as_array().map(Vec::len), Some(3));
    Ok(())
}

#[tokio::test]
async fn r3_8_what_the_user_presses_waits_a_short_hold_out_and_names_a_long_one() -> Outcome {
    let app = App::with(0).await?;
    let score = json!({
        "resume": "Backend engineer", "posting": { "title": "Engineer", "description": DUTIES },
    });
    app.fake.script(refused(429, &[("Retry-After", "3600")]));
    let first = app.call("scoring.score", score.clone()).await;
    let code = |outcome: Result<Value, CoreError>| outcome.err().map(|error| error.code());
    assert_eq!(code(first), Some(ErrorCode::RateLimited));
    let second = app.call("scoring.score", score.clone()).await;
    assert_eq!(code(second), Some(ErrorCode::RateLimited));
    assert_eq!(app.fake.requests().len(), 1);

    app.seam.run(Duration::from_secs(3_600 - 30));
    let pressed = app.call("scoring.score", score);
    let time = async {
        app.rests().await?;
        assert_eq!(app.fake.requests().len(), 1);
        app.seam.run(Duration::from_secs(30));
        Ok::<_, Box<dyn Error>>(())
    };
    let (pressed, time) = tokio::join!(pressed, time);
    time?;
    assert_eq!(pressed?["score"], 70);
    assert_eq!(app.holds().await?.len(), 0);
    Ok(())
}

#[tokio::test]
async fn r3_10_a_test_goes_through_a_hold_and_an_answer_ends_it() -> Outcome {
    let app = App::with(2).await?;
    app.fake.script(refused(402, &[]));
    app.score().await?;
    app.held().await?;
    app.call("llm.providers.test", json!({ "provider": "openrouter" }))
        .await?;
    app.settled().await?;
    assert_eq!(app.scored().await?, 2);
    Ok(())
}

#[tokio::test]
async fn r3_20_a_run_of_100_jobs_stops_at_the_job_that_reaches_the_limit() -> Outcome {
    let app = App::with(100).await?;
    app.scores_with_the_dearest_model().await?;
    app.fake.otherwise(|_| costing(0.1));
    app.set(json!({ "spend_limit_day_usd": 3.7 })).await?;
    app.score().await?;
    let hold = app.held().await?;
    assert_eq!(hold["reason"], "spend_limit_day");
    assert_eq!(hold["provider"], Value::Null);
    assert_eq!(hold["waiting"], 63);
    assert_eq!(app.fake.requests().len(), 37);
    assert_eq!(app.scored().await?, 37);

    let usage = app.call("usage.summary", json!({ "by": "day" })).await?;
    assert_eq!(usage["day"]["spend_usd"], 3.7);
    assert_eq!(usage["day"]["limit_usd"], 3.7);
    assert_eq!(hold["until"], usage["day"]["resets_at"]);

    app.set(json!({ "spend_limit_day_usd": 5 })).await?;
    app.until(|status| status["run"]["scored"] == 50 && status["run"]["waits_for"].is_object())
        .await?;
    app.set(json!({ "spend_limit_day_usd": null })).await?;
    app.settled().await?;
    assert_eq!(app.scored().await?, 100);
    Ok(())
}

#[tokio::test]
async fn r3_20_4_calls_at_once_pass_the_limit_by_no_more_than_the_calls_in_flight() -> Outcome {
    let app = App::with(30).await?;
    app.scores_with_the_dearest_model().await?;
    app.fake.otherwise(|_| costing(0.2));
    app.set(json!({ "scoring_cap": 4, "spend_limit_day_usd": 2 }))
        .await?;
    app.score().await?;
    app.held().await?;
    app.rests().await?;
    let calls = app.fake.requests().len();
    assert!((10..=13).contains(&calls), "{calls} calls");
    Ok(())
}

#[tokio::test]
async fn r3_20_a_call_the_user_asks_for_goes_on_at_the_limit_and_so_does_a_free_model() -> Outcome {
    let app = App::with(2).await?;
    app.set(json!({ "spend_limit_month_usd": 0 })).await?;
    app.score().await?;
    assert_eq!(app.held().await?["reason"], "spend_limit_month");
    assert_eq!(app.fake.requests().len(), 0);

    let list = app.call("jobs.list", json!({})).await?;
    let rescore = json!({ "id": list["jobs"][0]["id"], "price": price(&list) });
    app.call("scoring.rescore", rescore).await?;
    app.until(|status| status["run"]["scored"] == 1).await?;
    assert_eq!(app.scored().await?, 1);

    let local = json!({ "provider": "local", "key": null, "base_url": app.fake.url() });
    app.call("llm.providers.connect", local).await?;
    let route = json!({ "kind": "score", "provider": "local", "model": "a-model" });
    app.call("llm.routes.set", route).await?;
    app.settled().await?;
    app.score().await?;
    app.settled().await?;
    assert_eq!(app.scored().await?, 2);
    Ok(())
}

#[tokio::test]
async fn r3_6_a_call_with_no_known_price_is_counted_apart_and_never_as_0() -> Outcome {
    let app = App::with(0).await?;
    app.spend(Some(1.25), NOW).await?;
    app.spend(None, NOW).await?;
    let usage = app.call("usage.summary", json!({ "by": "day" })).await?;
    assert_eq!(usage["total"]["calls"], 2);
    assert_eq!(usage["total"]["paid"], 1);
    assert_eq!(usage["total"]["unpriced"], 1);
    assert_eq!(usage["total"]["spend_usd"], 1.25);
    assert_eq!(usage["month"]["unpriced"], 1);
    assert_eq!(usage["day"]["unpriced"], 1);
    assert_eq!(usage["models"][0]["used"]["unpriced"], 1);
    Ok(())
}

#[tokio::test]
async fn r3_18_usage_adds_up_by_kind_by_model_and_by_column() -> Outcome {
    let app = App::with(3).await?;
    app.score().await?;
    app.settled().await?;
    app.spend(Some(2.0), NOW - 40 * 24 * HOUR).await?;
    let usage = app.call("usage.summary", json!({ "by": "day" })).await?;
    assert_eq!(usage["runs"], 3);
    assert_eq!(usage["kinds"].as_array().map(Vec::len), Some(1));
    let score = &usage["kinds"][0];
    assert_eq!(
        (&score["kind"], &score["runs"]),
        (&json!("score"), &json!(3))
    );
    assert_eq!(score["used"]["tokens_in"], 7_200);
    assert_eq!(score["used"]["tokens_out"], 930);
    let row = &usage["models"][0];
    assert_eq!(row["provider"], "openrouter");
    assert_eq!(row["cost_sources"], json!(["provider"]));
    let spend = usage["total"]["spend_usd"].as_f64().ok_or("no spend")?;
    assert!((spend - 0.0012).abs() < 1e-9, "{spend}");

    for (by, columns, first) in [("day", 24, 0.0), ("week", 4, 0.0), ("month", 2, 2.0)] {
        let usage = app.call("usage.summary", json!({ "by": by })).await?;
        let found = usage["columns"].as_array().ok_or("no columns")?;
        assert!(
            (columns..=columns + 1).contains(&found.len()),
            "{by}: {found:?}"
        );
        assert_eq!(found[0]["spend_usd"], first, "{by}");
        let last = found[found.len() - 1]["spend_usd"].as_f64();
        assert_eq!(last, usage["day"]["spend_usd"].as_f64(), "{by}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_20_a_limit_that_is_no_amount_is_refused_and_a_new_app_has_25_and_3() -> Outcome {
    let app = App::with(0).await?;
    let settings = app.call("settings.get", json!({})).await?;
    assert_eq!(settings["spend_limit_month_usd"], 25.0);
    assert_eq!(settings["spend_limit_day_usd"], 3.0);
    for change in [
        json!({ "spend_limit_day_usd": -1 }),
        json!({ "spend_limit_month_usd": 1e9 }),
        json!({ "scoring_cap": 3 }),
    ] {
        let refused = app.set(change.clone()).await;
        let code = refused.err().map(|error| error.code());
        assert_eq!(code, Some(ErrorCode::InvalidInput), "{change}");
    }
    assert_eq!(app.call("settings.get", json!({})).await?, settings);
    Ok(())
}

const IN_ZONE: &str = "FINDSYOUJOBS_ZONE_TEST";

/// A process reads its time zone once, so each zone gets a process of its own. Each name spells out
/// its offset from UTC, because Windows reads no other form:
/// <https://learn.microsoft.com/en-us/cpp/c-runtime-library/reference/tzset>.
#[test]
fn r3_20_the_limits_turn_at_midnight_where_the_user_is() -> Outcome {
    let this = "r3_20_the_limits_turn_at_midnight_where_the_user_is";
    if let Ok(case) = env::var(IN_ZONE) {
        let ends: Vec<i64> = case.split(' ').map(str::parse).collect::<Result<_, _>>()?;
        let [start, day_end, month_end] = ends[..] else {
            return Err("the case names 3 times".into());
        };
        return a_zone(start, day_end, month_end);
    }
    const HOUR: i64 = 3_600_000;
    const DECEMBER_24_UTC: i64 = 1_798_070_400_000;
    const JANUARY_1_UTC: i64 = 1_798_761_600_000;
    const INDIA_AHEAD: i64 = 5 * HOUR + HOUR / 2;
    const CALIFORNIA_BEHIND: i64 = 8 * HOUR;
    const MARCH_8_UTC: i64 = 1_772_928_000_000;
    const APRIL_1_UTC: i64 = 1_775_001_600_000;
    const NEW_YORK_BEHIND: i64 = 5 * HOUR;
    const NEW_YORK_BEHIND_IN_SUMMER: i64 = 4 * HOUR;
    let one_hour_into_march_8 = MARCH_8_UTC + NEW_YORK_BEHIND + HOUR;
    let zones: [(&str, i64, i64, i64); 3] = [
        (
            "IST-5:30",
            NOW,
            DECEMBER_24_UTC + 24 * HOUR - INDIA_AHEAD,
            JANUARY_1_UTC - INDIA_AHEAD,
        ),
        (
            "PST8PDT",
            NOW,
            DECEMBER_24_UTC + 24 * HOUR + CALIFORNIA_BEHIND,
            JANUARY_1_UTC + CALIFORNIA_BEHIND,
        ),
        (
            "EST5EDT",
            one_hour_into_march_8,
            MARCH_8_UTC + 24 * HOUR + NEW_YORK_BEHIND_IN_SUMMER,
            APRIL_1_UTC + NEW_YORK_BEHIND_IN_SUMMER,
        ),
    ];
    for (zone, start, day_end, month_end) in zones {
        let output = Command::new(env::current_exe()?)
            .args([this, "--exact", "--nocapture"])
            .env("TZ", zone)
            .env(IN_ZONE, format!("{start} {day_end} {month_end}"))
            .output()?;
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{zone}: {said}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn a_zone(start: i64, day_end: i64, month_end: i64) -> Outcome {
    let app = App::at(start, 2).await?;
    app.set(json!({ "spend_limit_day_usd": 1 })).await?;
    app.spend(Some(1.0), start).await?;
    app.score().await?;
    assert_eq!(app.held().await?["until"], day_end);
    let left = u64::try_from(day_end - start)?;
    app.seam.run(Duration::from_millis(left - 1));
    assert!(!app.hears(1).await?, "a call left before midnight");
    app.seam.run(Duration::from_millis(1));
    app.settled().await?;
    assert_eq!(app.scored().await?, 2);

    app.set(json!({ "spend_limit_month_usd": 1 })).await?;
    let list = app.call("jobs.list", json!({})).await?;
    assert_eq!(list["to_score"], json!([]));
    let usage = app.call("usage.summary", json!({ "by": "day" })).await?;
    assert_eq!(usage["month"]["resets_at"], month_end);
    let day = usage["day"]["spend_usd"].as_f64().ok_or("no spend")?;
    assert!(
        (day - 0.0008).abs() < 1e-9,
        "the new day starts at 0, not {day}"
    );
    Ok(())
}

#[tokio::test]
async fn r3_13_calls_at_once_is_how_many_jobs_the_app_scores_together() -> Outcome {
    for (cap, at_once) in [(json!(2), 2), (json!(8), 8), (Value::Null, 12)] {
        let app = App::with(13).await?;
        app.fake.script(streamed(ANSWER));
        let mut waits = Vec::new();
        for _ in 0..12 {
            let (reply, reached, go) = Reply::stream().hold();
            app.fake.script(streamed_after(reply, ANSWER));
            waits.push((reached, go));
        }
        app.set(json!({ "scoring_cap": cap })).await?;
        app.score().await?;
        for (reached, _) in &mut waits[..at_once] {
            reached.await?;
        }
        let open = "SELECT count(*) FROM llm_calls WHERE state = 'sent'";
        assert_eq!(app.count(open).await?, i64::try_from(at_once)?);
        assert_eq!(app.fake.requests().len(), 1 + at_once);
    }
    Ok(())
}

#[tokio::test]
async fn r3_17_a_run_that_waits_says_so_and_its_job_can_not_be_queued_twice() -> Outcome {
    let app = App::with(1).await?;
    let mut events = app.ctx.events.subscribe();
    app.fake.script(refused(429, &[("Retry-After", "60")]));
    app.score().await?;
    app.held().await?;
    let mut states = Vec::new();
    for event in iter::from_fn(|| events.try_recv().ok()) {
        let Event::OperationChanged { state, .. } = event else {
            continue;
        };
        states.push(state.to_string());
    }
    assert_eq!(states, ["queued", "running", "waiting"]);
    let list = app.call("jobs.list", json!({})).await?;
    assert_eq!(list["to_score"], json!([]));
    assert_eq!(list["jobs"][0]["is_scoring"], true);
    app.score().await?;
    let operations = "SELECT count(*) FROM operations WHERE kind = 'score'";
    assert_eq!(app.count(operations).await?, 1);
    Ok(())
}

#[tokio::test]
async fn r3_17_a_call_for_titles_that_waits_names_its_hold_and_a_second_press_adds_no_call()
-> Outcome {
    let app = App::with(0).await?;
    app.fake.script(refused(429, &[("Retry-After", "60")]));
    app.fake.script(streamed("{\"titles\": [\"Pilot\"]}"));
    let extract = json!({ "kind": "extract", "provider": "openrouter", "model": "a-model" });
    app.call("llm.routes.set", extract).await?;
    app.rests().await?;
    let prefs = app.call("titles.from_resume", json!({})).await?;
    let call = &prefs["titles_call"];
    assert_eq!(call["state"], "waiting");
    assert_eq!(call["waits_for"]["reason"], "rate_limited");
    assert_eq!(call["waits_for"]["until"], json!(NOW + MINUTE));
    assert_eq!(app.seconds_until(2, 90).await?, 60);
    app.rests().await?;
    let prefs = app.call("prefs.get", json!({})).await?;
    assert_eq!(prefs["titles"], json!(["Pilot"]));
    assert_eq!(prefs["titles_call"]["waits_for"], Value::Null);
    let usage = app.call("usage.summary", json!({ "by": "day" })).await?;
    let read = &usage["kinds"][0];
    assert_eq!(usage["kinds"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        (&read["kind"], &read["runs"], &read["used"]["calls"]),
        (&json!("extract"), &json!(1), &json!(2))
    );
    assert_eq!(app.fake.requests().len(), 2);
    Ok(())
}

/// The app's own call for the titles of the resume, stopped by a month limit of $0.
async fn titles_at_a_limit() -> Result<App, Box<dyn Error>> {
    let app = App::with(0).await?;
    app.set(json!({ "spend_limit_month_usd": 0 })).await?;
    let model = json!({ "kind": "extract", "provider": "openrouter", "model": "a-model" });
    app.call("llm.routes.set", model).await?;
    app.rests().await?;
    let call = app.call("prefs.get", json!({})).await?["titles_call"].clone();
    assert_eq!(call["state"], "waiting");
    assert_eq!(call["waits_for"]["reason"], "spend_limit_month");
    assert_eq!(app.fake.requests().len(), 0);
    Ok(app)
}

#[tokio::test]
async fn r3_20_titles_the_user_asks_for_go_out_while_the_apps_own_call_waits_on_a_limit() -> Outcome
{
    let app = titles_at_a_limit().await?;
    app.fake.script(streamed("{\"titles\": [\"Pilot\"]}"));
    app.call("titles.from_resume", json!({})).await?;
    app.rests().await?;
    assert_eq!(app.fake.requests().len(), 1);
    let prefs = app.call("prefs.get", json!({})).await?;
    assert_eq!(prefs["titles"], json!(["Pilot"]));
    assert_eq!(prefs["titles_call"]["state"], "succeeded");
    app.set(json!({ "spend_limit_month_usd": 25 })).await?;
    app.rests().await?;
    let open = "SELECT count(*) FROM operations WHERE kind = 'titles' AND finished_at IS NULL";
    assert_eq!(
        app.count(open).await?,
        0,
        "no call of the app is left to pay"
    );
    assert_eq!(app.fake.requests().len(), 1);
    Ok(())
}

/// The user joins a call that is under way, and only its next attempt meets the limit.
#[tokio::test]
async fn r3_20_titles_the_user_asks_for_are_retried_past_a_limit_the_first_attempt_did_not_meet()
-> Outcome {
    let app = titles_at_a_limit().await?;
    let (first, reached, go) = Reply::new(500, &[]).hold();
    app.fake.script(first.chunk("{}"));
    app.fake.script(streamed("{\"titles\": [\"Pilot\"]}"));
    app.set(json!({ "spend_limit_month_usd": 25 })).await?;
    reached.await?;
    assert_eq!(app.fake.requests().len(), 1);
    app.set(json!({ "spend_limit_month_usd": 0 })).await?;
    app.call("titles.from_resume", json!({})).await?;
    go.send(()).map_err(|()| "the server let go of the reply")?;
    app.rests().await?;
    app.seam.run(Duration::from_secs(4));
    app.rests().await?;
    assert_eq!(app.fake.requests().len(), 2);
    let prefs = app.call("prefs.get", json!({})).await?;
    assert_eq!(prefs["titles"], json!(["Pilot"]));
    Ok(())
}
