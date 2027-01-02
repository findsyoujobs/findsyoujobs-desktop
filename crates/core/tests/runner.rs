#[path = "runner/cancel.rs"]
mod cancel;
#[path = "runner/kill.rs"]
mod kill;
#[path = "runner/recover.rs"]
mod recover;
#[path = "runner/retry.rs"]
mod retry;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::error::Error;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError, mpsc};
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Deadline, Seam, TimedOut};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher, json_call};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use findsyoujobs_core::runner::kinds::{KINDS, KindSpec, OpCtx, Retry};
use findsyoujobs_core::runner::lanes::{LANES, Lane};
use findsyoujobs_core::runner::{Runner, dispatch_loop};
use findsyoujobs_store::ops::{self, RequestedBy, Subject};
use findsyoujobs_store::{Connection, FILE_NAME, Store, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::{Semaphore, broadcast, oneshot, watch};
use tokio::task::{JoinHandle, JoinSet};

type Outcome = Result<(), Box<dyn Error>>;

const START: i64 = 1_766_448_000_000;
const HELD: i64 = 5_000;
const REQUESTERS: [RequestedBy; 4] = [
    RequestedBy::User,
    RequestedBy::Agent,
    RequestedBy::Schedule,
    RequestedBy::App,
];

const STATES: [&str; 8] = [
    "queued",
    "running",
    "waiting",
    "unconfirmed",
    "succeeded",
    "failed",
    "cancelled",
    "interrupted",
];

/// A broken runner fails its test after 30 s instead of hanging it. Each wait after that failure
/// gets 1 s, so a mutant that breaks most tests ends before cargo-mutants stops it. No assertion
/// reads these times.
async fn bounded<T>(event: impl Future<Output = T>) -> Result<T, TimedOut> {
    static BROKEN: AtomicBool = AtomicBool::new(false);
    let seconds = if BROKEN.load(Ordering::Relaxed) {
        1
    } else {
        30
    };
    let limit = Deadline::lasting(Duration::from_secs(seconds));
    let ended = Clock::start(0).within(limit, event).await;
    BROKEN.fetch_or(ended.is_err(), Ordering::Relaxed);
    ended
}

/// What the test kinds of 1 store did, and the permits that let a gated run go on.
struct Probe {
    runs: watch::Sender<Runs>,
    gate: Semaphore,
}

#[derive(Default)]
struct Runs {
    started: Vec<String>,
    now: usize,
    most: usize,
}

impl Probe {
    fn of(folder: &Path) -> Arc<Self> {
        static PROBES: LazyLock<Mutex<HashMap<PathBuf, Arc<Probe>>>> =
            LazyLock::new(Mutex::default);
        let mut probes = PROBES.lock().unwrap_or_else(PoisonError::into_inner);
        let probe = probes.entry(folder.to_owned()).or_insert_with(|| {
            Arc::new(Self {
                runs: watch::Sender::default(),
                gate: Semaphore::new(0),
            })
        });
        Arc::clone(probe)
    }

    fn started(&self) -> Vec<String> {
        self.runs.borrow().started.clone()
    }

    fn enter(&self, id: &str) -> Inside<'_> {
        self.runs.send_modify(|runs| {
            runs.started.push(id.to_owned());
            runs.now += 1;
            runs.most = runs.most.max(runs.now);
        });
        Inside(self)
    }

    async fn pass(&self) -> Result<(), CoreError> {
        let permit = self.gate.acquire().await;
        permit
            .map_err(|error| CoreError::new(ErrorCode::ActionPanicked, error.to_string()))?
            .forget();
        Ok(())
    }
}

/// A run that goes on. It drops when the run returns, and when the runner drops the run.
struct Inside<'a>(&'a Probe);

impl Drop for Inside<'_> {
    fn drop(&mut self) {
        self.0.runs.send_modify(|runs| runs.now -= 1);
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    url: String,
}

#[derive(Serialize)]
struct Length {
    characters: usize,
}

async fn measure(_ctx: OpCtx, page: Page) -> Result<Length, CoreError> {
    Ok(Length {
        characters: page.url.chars().count(),
    })
}

async fn gate(ctx: OpCtx) -> Result<Value, CoreError> {
    let probe = Probe::of(&ctx.core.data_dir);
    let _inside = probe.enter(&ctx.id);
    probe.pass().await?;
    Ok(json!({ "passed": true }))
}

/// Reports a third of its work each time the gate opens.
async fn steps(ctx: OpCtx) -> Result<Value, CoreError> {
    let probe = Probe::of(&ctx.core.data_dir);
    let _inside = probe.enter(&ctx.id);
    probe.pass().await?;
    ctx.progress(0.25, "1 of 4 pages");
    probe.pass().await?;
    ctx.progress(0.5, "2 of 4 pages");
    probe.pass().await?;
    Ok(json!({ "pages": 4 }))
}

/// Leaves a task behind that reports progress after the run's end.
async fn late(ctx: OpCtx) -> Result<Value, CoreError> {
    tokio::spawn(async move {
        let probe = Probe::of(&ctx.core.data_dir);
        let passed = probe.pass().await;
        ctx.progress(0.75, "too late");
        probe.enter(&ctx.id);
        passed
    });
    Ok(Value::Null)
}

#[expect(clippy::panic, reason = "the test needs a run that panics")]
fn panics(input: &Value) -> Value {
    panic!("the run broke on {input}")
}

const fn kind(
    name: &'static str,
    priority: u8,
    run: findsyoujobs_core::runner::kinds::Run,
) -> KindSpec {
    KindSpec {
        name,
        priority,
        network: false,
        retry: Retry::Generic,
        run,
    }
}

static TEST_KINDS: &[KindSpec] = &[
    kind("test.gate", 5, |ctx, _| Box::pin(gate(ctx))),
    kind("test.gate_first", 1, |ctx, _| Box::pin(gate(ctx))),
    kind("test.gate_last", 9, |ctx, _| Box::pin(gate(ctx))),
    kind("test.steps", 5, |ctx, _| Box::pin(steps(ctx))),
    kind("test.late", 5, |ctx, _| Box::pin(late(ctx))),
    kind("test.echo", 5, |_, input| Box::pin(async { Ok(input) })),
    kind("test.panics", 5, |_, input| {
        Box::pin(async move { Ok(panics(&input)) })
    }),
    kind("test.measure", 5, |ctx, input| {
        json_call(ctx, input, measure)
    }),
    kind("test.refuses", 5, |_, _| {
        Box::pin(async {
            Err(CoreError::new(
                ErrorCode::BackupFailed,
                "the disk is full of résumés",
            ))
        })
    }),
    kind("test.stops", 5, |ctx, _| Box::pin(cancel::stops(ctx))),
    kind("test.stops_in_1_poll", 5, |ctx, _| {
        Box::pin(cancel::stops_in_1_poll(ctx))
    }),
    kind("test.panics_when_cancelled", 5, |ctx, _| {
        Box::pin(cancel::panics_when_cancelled(ctx))
    }),
    kind("test.acts", 5, |ctx, _| Box::pin(kill::acts(ctx))),
    KindSpec {
        retry: Retry::FromSurface(retry::SURFACE),
        ..kind("test.from_surface", 5, |ctx, _| Box::pin(gate(ctx)))
    },
];

static TEST_LANES: &[Lane] = &[
    Lane {
        name: "one",
        cap: 1,
    },
    Lane {
        name: "other",
        cap: 1,
    },
    Lane {
        name: "two",
        cap: 2,
    },
    Lane {
        name: "apply",
        cap: 10,
    },
];

/// A store, a clock that stands still, the runner with the test kinds, and every event since.
struct Lab {
    ctx: Ctx,
    seam: Seam,
    events: broadcast::Receiver<Event>,
    probe: Arc<Probe>,
    actions: Dispatcher,
    folder: TempDir,
}

fn core(folder: &Path, now_ms: i64, held_ms: i64) -> Result<(Ctx, Seam), Box<dyn Error>> {
    let store = Arc::new(Store::open(folder)?);
    let (clock, seam) = Clock::seam(now_ms, held_ms);
    let ctx = Ctx::new(folder.to_owned(), store, Arc::new(clock))?;
    let runner = Runner::new(
        TEST_KINDS,
        TEST_LANES,
        Arc::clone(&ctx.store),
        Arc::clone(&ctx.clock),
        ctx.events.clone(),
    );
    let runner = Arc::new(runner);
    Ok((Ctx { runner, ..ctx }, seam))
}

impl Lab {
    /// `routes` sends each kind to its lane, whoever asks.
    async fn open(routes: &[(&'static str, &'static str)]) -> Result<Self, Box<dyn Error>> {
        let lab = Self::on(TempDir::new()?, START, HELD)?;
        lab.never_sync_the_disk().await?;
        for (kind, lane) in routes.iter().copied() {
            for requested_by in ["user", "agent", "schedule", "app"] {
                lab.route(kind, requested_by, lane).await?;
            }
        }
        Ok(lab)
    }

    fn on(folder: TempDir, now_ms: i64, held_ms: i64) -> Result<Self, Box<dyn Error>> {
        let (ctx, seam) = core(folder.path(), now_ms, held_ms)?;
        Ok(Self {
            seam,
            events: ctx.events.subscribe(),
            probe: Probe::of(folder.path()),
            actions: Dispatcher::start(ACTIONS, || ctx.clone())?,
            ctx,
            folder,
        })
    }

    /// Ends this app and starts the next one on the same folder, up to its loop.
    async fn restarted(self, now_ms: i64) -> Result<Self, Box<dyn Error>> {
        let held_ms = self.ctx.store.read(ops::running_ms).await?;
        self.ctx.store.close()?;
        let next = Self::on(self.folder, now_ms, held_ms)?;
        next.ctx.runner.recover().await?;
        Ok(next)
    }

    /// No test here cuts the power, so none waits for the disk. SQLite takes this setting only
    /// outside a transaction.
    async fn never_sync_the_disk(&self) -> Result<(), StoreError> {
        let sql = "COMMIT; PRAGMA synchronous = OFF; BEGIN IMMEDIATE;";
        let store = &self.ctx.store;
        store.write(|db| Ok(db.execute_batch(sql)?)).await
    }

    async fn route(
        &self,
        kind: &'static str,
        requested_by: &'static str,
        lane: &'static str,
    ) -> Result<(), StoreError> {
        let row = [kind, requested_by, lane];
        self.sql(
            "INSERT INTO kind_lanes (kind, requested_by, lane) VALUES (?1, ?2, ?3)",
            row,
        )
        .await
    }

    /// Runs 1 statement.
    async fn sql<const N: usize>(
        &self,
        sql: &'static str,
        values: [&'static str; N],
    ) -> Result<(), StoreError> {
        self.ctx
            .store
            .write(move |db| {
                let mut statement = db.prepare(sql)?;
                for (at, value) in values.iter().enumerate() {
                    statement.raw_bind_parameter(at + 1, value)?;
                }
                statement.raw_execute()?;
                Ok(())
            })
            .await
    }

    fn run_loop(&self) -> JoinHandle<()> {
        tokio::spawn(dispatch_loop(self.ctx.clone()))
    }

    /// Starts a loop on an empty queue and waits for its look at the last lane, so it finds the
    /// next row only if something wakes it.
    async fn run_idle_loop(&self) -> Result<JoinHandle<()>, Box<dyn Error>> {
        let (looks, mut looked) = watch::channel(0);
        let count = move |_: &_| looks.send_modify(|looks| *looks += 1);
        self.ctx.store.before_commit(count)?;
        let idle = self.run_loop();
        bounded(looked.wait_for(|looks| *looks >= TEST_LANES.len())).await??;
        Ok(idle)
    }

    async fn submit(&self, kind: &str, requested_by: RequestedBy) -> Result<String, CoreError> {
        let nothing = Subject::default();
        let runner = &self.ctx.runner;
        runner.submit(kind, requested_by, nothing, json!({})).await
    }

    async fn queue(
        &self,
        kind: &str,
        by: RequestedBy,
        count: usize,
    ) -> Result<Vec<String>, CoreError> {
        let items = (0..count)
            .map(|_| (Subject::default(), json!({})))
            .collect();
        self.ctx.runner.submit_many(kind, by, items).await
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.actions.dispatch(action, input).await
    }

    async fn get(&self, id: &str) -> Result<Value, CoreError> {
        self.call("operations.get", json!({ "id": id })).await
    }

    async fn total(&self, states: &[&str]) -> Result<u64, Box<dyn Error>> {
        let page = self
            .call("operations.list", json!({ "states": states, "limit": 1 }))
            .await?;
        Ok(page["total"].as_u64().ok_or("the list has no total")?)
    }

    /// Waits until `total` operations are in 1 of `states`. It looks again after each event.
    async fn until(&self, states: &[&str], total: u64) -> Outcome {
        bounded(async {
            loop {
                let mut events = self.ctx.events.subscribe();
                if self.total(states).await? == total {
                    return Ok(());
                }
                match events.recv().await {
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(closed) => return Err(closed.into()),
                }
            }
        })
        .await?
    }

    /// Waits until `count` runs of the test kinds started, and returns their ids in that order.
    async fn started(&self, count: usize) -> Result<Vec<String>, Box<dyn Error>> {
        let mut runs = self.probe.runs.subscribe();
        let started = bounded(runs.wait_for(|runs| runs.started.len() >= count)).await??;
        Ok(started.started.clone())
    }

    /// Every event sent since the last call, as the window gets it.
    fn heard(&mut self) -> Result<Vec<Value>, Box<dyn Error>> {
        let mut heard = Vec::new();
        loop {
            match self.events.try_recv() {
                Ok(event) => heard.push(serde_json::to_value(event)?),
                Err(broadcast::error::TryRecvError::Empty) => return Ok(heard),
                Err(error) => return Err(error.into()),
            }
        }
    }

    /// SQLite's count of the commits the reader saw another connection make.
    async fn data_version(&self) -> Result<i64, StoreError> {
        self.ctx
            .store
            .read(|db| Ok(db.query_row("PRAGMA data_version", [], |row| row.get(0))?))
            .await
    }

    /// Holds the writer inside 1 open transaction until the returned sender sends or drops.
    async fn hold_the_writer(&self) -> Result<mpsc::Sender<()>, Box<dyn Error>> {
        let (entered, inside) = oneshot::channel();
        let (release, released) = mpsc::channel();
        let store = Arc::clone(&self.ctx.store);
        tokio::spawn(async move {
            let held = store.write(move |_| {
                assert_eq!(entered.send(()), Ok(()));
                assert_eq!(released.recv(), Ok(()));
                Ok(())
            });
            held.await
        });
        inside.await?;
        Ok(release)
    }

    /// Every column of every operation, the oldest first.
    async fn rows(&self) -> Result<Vec<Value>, Box<dyn Error>> {
        let sql = "SELECT json_object('id', id, 'kind', kind, 'state', state,
            'requested_by', requested_by, 'job_id', job_id, 'application_id', application_id,
            'contact_id', contact_id, 'batch_id', batch_id, 'parent_id', parent_id,
            'retry_of', retry_of, 'input', input, 'result', result, 'error_code', error_code,
            'error_detail', error_detail, 'created_at', created_at, 'started_at', started_at,
            'finished_at', finished_at, 'finished_running_ms', finished_running_ms)
            FROM operations ORDER BY rowid";
        let rows = self
            .ctx
            .store
            .read(move |db| {
                let mut rows = db.prepare(sql)?;
                let rows = rows.query_map([], |row| row.get(0))?;
                Ok(rows.collect::<Result<Vec<String>, _>>()?)
            })
            .await?;
        Ok(rows
            .iter()
            .map(|row| serde_json::from_str(row))
            .collect::<Result<_, _>>()?)
    }

    /// Adds 1 operation of `kind` in each of [`STATES`], with the state as its id.
    async fn add_each_state(&self, kind: &'static str) -> Result<(), StoreError> {
        for state in STATES {
            self.sql(
                "INSERT INTO operations (id, kind, state, requested_by, job_id, input, result,
                    error_code, error_detail, created_at, started_at, finished_at)
                VALUES (?1, ?2, ?1, 'agent', 'job-1', '{\"depth\":3}',
                    iif(?1 = 'succeeded', '{\"pages\":4}', NULL),
                    iif(?1 = 'failed', 'backup_failed', NULL),
                    iif(?1 = 'failed', 'the disk is full', NULL),
                    1, iif(?1 = 'queued', NULL, 2),
                    iif(?1 IN ('succeeded', 'failed', 'cancelled', 'interrupted'), 3, NULL))",
                [state, kind],
            )
            .await?;
        }
        Ok(())
    }

    async fn column(&self, id: &str, column: &'static str) -> Result<Option<String>, StoreError> {
        let id = id.to_owned();
        let sql = format!("SELECT CAST({column} AS TEXT) FROM operations WHERE id = ?1");
        self.ctx
            .store
            .read(move |db| Ok(db.query_row(&sql, [id], |row| row.get(0))?))
            .await
    }
}

fn changed(id: &str, kind: &str, state: &str) -> Value {
    json!({
        "type": "operation.changed",
        "id": id,
        "kind": kind,
        "state": state,
        "progress": null,
        "progress_note": null,
        "error_code": null,
    })
}

fn with(mut value: Value, fields: Value) -> Value {
    if let (Some(value), Value::Object(fields)) = (value.as_object_mut(), fields) {
        value.extend(fields);
    }
    value
}

fn code<T>(answer: Result<T, CoreError>) -> Option<ErrorCode> {
    answer.err().map(|error| error.code())
}

fn ids(page: &Value) -> Vec<&str> {
    page["operations"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|operation| operation["id"].as_str())
        .collect()
}

#[tokio::test]
async fn r2_7_a_submit_writes_1_queued_row_whole_and_says_so_once() -> Outcome {
    let mut lab = Lab::open(&[("test.echo", "one")]).await?;
    let subject = Subject {
        job_id: Some("job-1".into()),
        application_id: Some("application-1".into()),
        contact_id: Some("contact-1".into()),
    };
    let input = json!({ "guidance": "Résumé, not \"CV\"", "depth": 3 });
    let id = lab
        .ctx
        .runner
        .submit("test.echo", RequestedBy::Agent, subject, input.clone())
        .await?;
    assert_eq!(
        lab.get(&id).await?,
        json!({
            "id": id,
            "kind": "test.echo",
            "state": "queued",
            "requested_by": "agent",
            "job_id": "job-1",
            "application_id": "application-1",
            "contact_id": "contact-1",
            "progress": null,
            "progress_note": null,
            "error_code": null,
            "created_at": START,
            "started_at": null,
            "finished_at": null,
            "retried_as": null,
        })
    );
    let stored = lab.column(&id, "input").await?.ok_or("no input")?;
    assert_eq!(serde_json::from_str::<Value>(&stored)?, input);
    assert_eq!(lab.heard()?, [changed(&id, "test.echo", "queued")]);
    Ok(())
}

#[tokio::test]
async fn r2_7_each_of_the_4_requesters_is_kept_and_runs() -> Outcome {
    let lab = Lab::open(&[("test.echo", "one")]).await?;
    let _loop = lab.run_loop();
    for (requested_by, name) in REQUESTERS
        .into_iter()
        .zip(["user", "agent", "schedule", "app"])
    {
        let id = lab.submit("test.echo", requested_by).await?;
        assert_eq!(lab.get(&id).await?["requested_by"], json!(name));
    }
    lab.until(&["succeeded"], 4).await
}

#[tokio::test]
async fn r2_7_queued_work_survives_a_restart_and_runs_whole() -> Outcome {
    let lab = Lab::open(&[("test.echo", "one")]).await?;
    let input = json!({ "text": "a résumé ".repeat(12_500) });
    let id = lab
        .ctx
        .runner
        .submit(
            "test.echo",
            RequestedBy::User,
            Subject::default(),
            input.clone(),
        )
        .await?;
    let lab = lab.restarted(START).await?;
    assert_eq!(lab.get(&id).await?["state"], json!("queued"));
    let _loop = lab.run_loop();
    lab.until(&["succeeded"], 1).await?;
    let result = lab.column(&id, "result").await?.ok_or("no result")?;
    assert_eq!(serde_json::from_str::<Value>(&result)?, input);
    Ok(())
}

#[tokio::test]
async fn r2_7_a_submit_that_can_not_run_is_refused_by_name_and_writes_no_row() -> Outcome {
    let mut lab = Lab::open(&[]).await?;
    lab.route("test.echo", "user", "one").await?;
    let long = "x".repeat(100_000);
    for (kind, requested_by, refusal) in [
        ("test.unknown", RequestedBy::User, ErrorCode::UnknownKind),
        ("", RequestedBy::User, ErrorCode::UnknownKind),
        (long.as_str(), RequestedBy::User, ErrorCode::UnknownKind),
        ("data_export", RequestedBy::User, ErrorCode::UnknownKind),
        ("test.gate", RequestedBy::User, ErrorCode::NoLane),
        ("test.echo", RequestedBy::Schedule, ErrorCode::NoLane),
    ] {
        assert_eq!(code(lab.submit(kind, requested_by).await), Some(refusal));
        assert_eq!(code(lab.queue(kind, requested_by, 3).await), Some(refusal));
    }
    let refused = lab.submit("test.echo", RequestedBy::Schedule).await;
    assert_eq!(
        refused.map_err(|error| error.detail().to_owned()),
        Err("the kind test.echo has no lane when schedule asks".to_owned())
    );
    assert_eq!(lab.total(&["queued"]).await?, 0);
    assert_eq!(lab.heard()?, [] as [Value; 0]);
    Ok(())
}

#[tokio::test]
async fn r2_7_a_batch_goes_in_whole_in_its_order_or_not_at_all() -> Outcome {
    let mut lab = Lab::open(&[("test.echo", "one")]).await?;
    let batch = lab.queue("test.echo", RequestedBy::App, 3).await?;
    let queued: Vec<_> = batch
        .iter()
        .map(|id| changed(id, "test.echo", "queued"))
        .collect();
    assert_eq!(lab.heard()?, queued);

    lab.sql(
        "CREATE TRIGGER third BEFORE INSERT ON operations
        WHEN (SELECT count(*) FROM operations) = 5
        BEGIN SELECT RAISE(ABORT, 'the disk is full'); END",
        [],
    )
    .await?;
    let refused = lab.queue("test.echo", RequestedBy::App, 3).await;
    assert_eq!(code(refused), Some(ErrorCode::StoreFailed));
    assert_eq!(lab.total(&["queued"]).await?, 3);
    assert_eq!(lab.heard()?, [] as [Value; 0]);
    assert_eq!(lab.queue("test.echo", RequestedBy::App, 0).await?, [""; 0]);
    Ok(())
}

#[tokio::test]
async fn r2_7_a_typed_kind_refuses_a_broken_input_and_measures_a_long_one_whole() -> Outcome {
    let lab = Lab::open(&[("test.measure", "one")]).await?;
    let _loop = lab.run_loop();
    let runner = &lab.ctx.runner;
    let mut runs = Vec::new();
    for (input, detail) in [
        (json!({}), "missing field `url`"),
        (json!({ "url": 7 }), "invalid type: integer `7`"),
        (json!({ "url": null }), "invalid type: null"),
        (json!({ "url": "a", "page": 2 }), "unknown field `page`"),
        (
            json!(["a"]),
            "the input must be a JSON object, not an array",
        ),
        (Value::Null, "the input must be a JSON object, not null"),
    ] {
        let id = runner
            .submit("test.measure", RequestedBy::User, Subject::default(), input)
            .await?;
        runs.push((id, detail));
    }
    let long = json!({ "url": "é".repeat(100_000) });
    let whole = runner
        .submit("test.measure", RequestedBy::User, Subject::default(), long)
        .await?;
    lab.until(&["succeeded", "failed"], 7).await?;
    for (id, detail) in runs {
        let run = lab.get(&id).await?;
        assert_eq!(run["state"], json!("failed"), "{detail}");
        assert_eq!(run["error_code"], json!("invalid_input"), "{detail}");
        let stored = lab.column(&id, "error_detail").await?;
        assert!(
            stored.as_ref().is_some_and(|text| text.contains(detail)),
            "{stored:?}"
        );
    }
    let result = lab.column(&whole, "result").await?;
    assert_eq!(result.as_deref(), Some(r#"{"characters":100000}"#));
    Ok(())
}

#[tokio::test]
async fn r2_14_10_operations_in_a_lane_of_cap_2_never_run_more_than_2_at_once() -> Outcome {
    let lab = Lab::open(&[("test.gate", "two")]).await?;
    let queued = lab.queue("test.gate", RequestedBy::User, 10).await?;
    let _loop = lab.run_loop();
    for done in 0..10 {
        let up_to = (done + 2).min(10);
        assert_eq!(lab.started(up_to).await?, queued[..up_to]);
        assert_eq!(lab.total(&["running"]).await?, (up_to - done) as u64);
        lab.probe.gate.add_permits(1);
        lab.until(&["succeeded"], done as u64 + 1).await?;
    }
    let runs = lab.probe.runs.borrow();
    assert_eq!((runs.most, runs.now), (2, 0));
    Ok(())
}

/// The second run begins while a task that the first one left behind still has its context.
#[tokio::test]
async fn r11_27_1_run_of_the_lane_of_forms_has_the_turn_until_it_ends() -> Outcome {
    let lab = Lab::open(&[("test.late", "apply"), ("test.gate", "apply")]).await?;
    lab.submit("test.late", RequestedBy::User).await?;
    let queued = lab.queue("test.gate", RequestedBy::User, 2).await?;
    let _loop = lab.run_loop();
    assert_eq!(lab.started(1).await?, queued[..1]);
    assert_eq!(lab.total(&["queued"]).await?, 1);
    lab.probe.gate.add_permits(3);
    lab.until(&["succeeded"], 3).await?;
    assert_eq!(lab.total(&["queued", "running"]).await?, 0);
    Ok(())
}

#[tokio::test]
async fn r2_14_2_operations_submitted_at_once_to_a_lane_of_cap_1_run_1_after_the_other() -> Outcome
{
    let lab = Lab::open(&[("test.gate", "one")]).await?;
    let _loop = lab.run_loop();
    let (first, second) = tokio::join!(
        lab.submit("test.gate", RequestedBy::User),
        lab.submit("test.gate", RequestedBy::User)
    );
    let both = BTreeSet::from([first?, second?]);
    lab.started(1).await?;
    assert_eq!(lab.total(&["queued"]).await?, 1);
    lab.probe.gate.add_permits(2);
    lab.until(&["succeeded"], 2).await?;
    let runs = lab.probe.runs.borrow();
    assert_eq!(runs.most, 1);
    assert_eq!(runs.started.iter().cloned().collect::<BTreeSet<_>>(), both);
    Ok(())
}

#[tokio::test]
async fn r2_14_1_kind_runs_in_the_lane_of_whoever_asked() -> Outcome {
    let lab = Lab::open(&[]).await?;
    lab.route("test.gate", "user", "one").await?;
    lab.route("test.gate", "schedule", "other").await?;
    let candidate = lab.queue("test.gate", RequestedBy::User, 2).await?;
    let schedule = lab.queue("test.gate", RequestedBy::Schedule, 2).await?;
    let _loop = lab.run_loop();
    lab.until(&["running"], 2).await?;
    for (id, state) in [
        (&candidate[0], "running"),
        (&candidate[1], "queued"),
        (&schedule[0], "running"),
        (&schedule[1], "queued"),
    ] {
        assert_eq!(lab.get(id).await?["state"], json!(state));
    }
    Ok(())
}

#[tokio::test]
async fn r2_14_a_full_lane_with_1_000_waiting_never_holds_back_an_idle_lane() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one"), ("test.echo", "other")]).await?;
    lab.queue("test.gate", RequestedBy::User, 1_000).await?;
    let _loop = lab.run_loop();
    lab.until(&["running"], 1).await?;
    let idle = lab.submit("test.echo", RequestedBy::Schedule).await?;
    lab.until(&["succeeded"], 1).await?;
    assert_eq!(lab.get(&idle).await?["state"], json!("succeeded"));
    assert_eq!(lab.total(&["queued"]).await?, 999);
    Ok(())
}

#[tokio::test]
async fn r2_14_every_kind_has_its_4_rows_and_every_lane_has_a_cap() -> Outcome {
    let lab = Lab::open(&[]).await?;
    let caps: Vec<_> = LANES.iter().map(|lane| (lane.name, lane.cap)).collect();
    assert_eq!(
        caps,
        [
            ("ai_requests", 4),
            ("chat", 4),
            ("maintenance", 1),
            ("data", 1),
            ("scan", 1),
            ("mail", 1),
            ("scoring", usize::MAX),
            ("apply", 10),
            ("ai_writing", 4),
            ("people", 1)
        ]
    );
    let rows = lab
        .ctx
        .store
        .read(|db| {
            let mut rows = db.prepare("SELECT kind, requested_by, lane FROM kind_lanes")?;
            let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
            Ok(rows.collect::<Result<Vec<(String, String, String)>, _>>()?)
        })
        .await?;
    let mut requesters = BTreeMap::new();
    for (kind, _, lane) in &rows {
        assert!(LANES.iter().any(|known| known.name == lane), "{lane}");
        *requesters.entry(kind.as_str()).or_insert(0) += 1;
    }
    let kinds = [
        "llm_test",
        "mail",
        "mail_check",
        "maintenance",
        "data_export",
        "data_import",
        "data_move",
        "scan",
        "score",
        "tailor",
        "titles",
        "apply",
        "chat",
        "people_sign_in",
        "people_check",
        "people_send",
        "people_read",
        "people_find",
        "referral_pitch",
        "referral_reply",
    ];
    assert_eq!(
        requesters,
        kinds.map(|kind| (kind, REQUESTERS.len())).into()
    );
    let mut unrouted = KINDS.iter().map(|spec| spec.name);
    assert_eq!(unrouted.find(|kind| !requesters.contains_key(kind)), None);
    Ok(())
}

#[tokio::test]
async fn r2_13_the_candidate_and_casey_go_before_a_backlog_that_waited_longer() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one"), ("test.gate_first", "one")]).await?;
    let backlog = lab
        .queue("test.gate_first", RequestedBy::Schedule, 5)
        .await?;
    let own = lab.submit("test.gate_first", RequestedBy::App).await?;
    let casey = lab.submit("test.gate", RequestedBy::Agent).await?;
    let candidate = lab.submit("test.gate", RequestedBy::User).await?;
    let _loop = lab.run_loop();
    lab.probe.gate.add_permits(8);
    lab.until(&["succeeded"], 8).await?;
    let mut expected = vec![casey, candidate];
    expected.extend(backlog);
    expected.push(own);
    assert_eq!(lab.probe.started(), expected);
    Ok(())
}

#[tokio::test]
async fn r2_13_a_request_of_the_candidate_starts_next_when_the_lane_is_busy() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one")]).await?;
    let _loop = lab.run_loop();
    let backlog = lab.queue("test.gate", RequestedBy::Schedule, 5).await?;
    lab.until(&["running"], 1).await?;
    let candidate = lab.submit("test.gate", RequestedBy::User).await?;
    lab.probe.gate.add_permits(6);
    lab.until(&["succeeded"], 6).await?;
    let started = lab.probe.started();
    assert_eq!(
        started[..3],
        [backlog[0].clone(), candidate, backlog[1].clone()]
    );
    Ok(())
}

#[tokio::test]
async fn r2_13_then_the_kind_s_priority_decides_and_then_the_oldest() -> Outcome {
    let lab = Lab::open(&[
        ("test.gate_last", "one"),
        ("test.gate", "one"),
        ("test.gate_first", "one"),
    ])
    .await?;
    let mut submitted = Vec::new();
    for _ in 0..2 {
        for kind in ["test.gate_last", "test.gate", "test.gate_first"] {
            submitted.push(lab.submit(kind, RequestedBy::App).await?);
        }
    }
    let _loop = lab.run_loop();
    lab.probe.gate.add_permits(6);
    lab.until(&["succeeded"], 6).await?;
    let expected = [2, 5, 1, 4, 0, 3].map(|at| submitted[at].clone());
    assert_eq!(lab.probe.started(), expected);
    Ok(())
}

#[tokio::test]
async fn r2_13_the_oldest_is_the_first_submitted_when_the_clock_is_set_back() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one")]).await?;
    let first = lab.submit("test.gate", RequestedBy::App).await?;
    lab.seam.move_wall(-3_600_000);
    let second = lab.submit("test.gate", RequestedBy::App).await?;
    assert_eq!(
        lab.get(&second).await?["created_at"],
        json!(START - 3_600_000)
    );
    let _loop = lab.run_loop();
    lab.probe.gate.add_permits(2);
    lab.until(&["succeeded"], 2).await?;
    assert_eq!(lab.probe.started(), [first, second]);
    Ok(())
}

#[tokio::test]
async fn r2_7_an_idle_loop_runs_work_the_moment_it_arrives() -> Outcome {
    let lab = Lab::open(&[("test.echo", "one")]).await?;
    let _loop = lab.run_idle_loop().await?;
    for arrived in 1..=3 {
        lab.submit("test.echo", RequestedBy::User).await?;
        lab.until(&["succeeded"], arrived).await?;
    }
    Ok(())
}

#[tokio::test]
async fn r2_7_the_clock_s_wake_makes_an_idle_loop_look_at_the_queue() -> Outcome {
    let lab = Lab::open(&[("test.echo", "one")]).await?;
    let _loop = lab.run_idle_loop().await?;
    lab.sql(
        "INSERT INTO operations (id, kind, state, requested_by, created_at)
        VALUES ('unheard', 'test.echo', 'queued', 'app', 0)",
        [],
    )
    .await?;
    lab.seam.sleep(Duration::from_hours(8));
    lab.until(&["succeeded"], 1).await
}

#[tokio::test]
async fn r2_10_a_run_cut_by_a_crash_after_its_claim_never_runs_again_and_holds_no_lane() -> Outcome
{
    let lab = Lab::open(&[("test.gate", "one")]).await?;
    let queued = lab.queue("test.gate", RequestedBy::User, 2).await?;
    let first = queued[0].clone();
    let claimed = lab
        .ctx
        .store
        .write(move |db| ops::claim(db, &first, START))
        .await?;
    assert_eq!(claimed.kind, "test.gate");

    let lab = lab.restarted(START + 60_000).await?;
    let _loop = lab.run_loop();
    lab.probe.gate.add_permits(2);
    lab.until(&["succeeded"], 1).await?;
    assert_eq!(lab.probe.started(), queued[1..]);
    let cut = lab.get(&queued[0]).await?;
    let interrupted = json!({
        "state": "interrupted",
        "started_at": START,
        "finished_at": START + 60_000,
        "error_code": null,
    });
    assert_eq!(cut, with(cut.clone(), interrupted));
    Ok(())
}

#[tokio::test]
async fn r2_8_the_row_keeps_the_wall_time_of_its_start_and_its_end() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one")]).await?;
    let id = lab.submit("test.gate", RequestedBy::User).await?;
    lab.seam.run(Duration::from_secs(2));
    let _loop = lab.run_loop();
    lab.until(&["running"], 1).await?;
    lab.seam.run(Duration::from_secs(3));
    lab.probe.gate.add_permits(1);
    lab.until(&["succeeded"], 1).await?;
    let run = lab.get(&id).await?;
    for (field, at) in [
        ("created_at", START),
        ("started_at", START + 2_000),
        ("finished_at", START + 5_000),
    ] {
        assert_eq!(run[field], json!(at), "{field}");
    }
    Ok(())
}

#[tokio::test]
async fn r2_44_each_end_keeps_the_running_time_across_a_clock_set_back_and_a_restart() -> Outcome {
    async fn ran(lab: &Lab, nth: u64) -> Result<(String, i64), Box<dyn Error>> {
        let id = lab.submit("test.echo", RequestedBy::App).await?;
        lab.until(&["succeeded"], nth).await?;
        let ended = lab.column(&id, "finished_running_ms").await?;
        let held = lab.ctx.store.read(ops::running_ms).await?;
        let ended: i64 = ended.ok_or("no running time")?.parse()?;
        assert_eq!(held, ended);
        Ok((id, ended))
    }
    let lab = Lab::open(&[("test.echo", "one")]).await?;
    assert_eq!(lab.ctx.store.read(ops::running_ms).await?, 0);
    let looped = lab.run_loop();
    lab.seam.run(Duration::from_secs(10));
    let (first, at_first) = ran(&lab, 1).await?;
    assert_eq!(at_first, HELD + 10_000);
    lab.seam.move_wall(-31_536_000_000);
    lab.seam.run(Duration::from_secs(1));
    let (second, at_second) = ran(&lab, 2).await?;
    assert_eq!(at_second, HELD + 11_000);
    looped.abort();

    let lab = lab.restarted(START - 63_072_000_000).await?;
    let _loop = lab.run_loop();
    lab.seam.run(Duration::from_secs(4));
    let (third, at_third) = ran(&lab, 3).await?;
    assert_eq!(at_third, HELD + 15_000);
    let page = lab.call("operations.list", json!({})).await?;
    assert_eq!(ids(&page), [&third, &second, &first]);
    Ok(())
}

#[tokio::test]
async fn r2_16_each_change_sends_1_event_in_the_order_it_was_committed() -> Outcome {
    let mut lab = Lab::open(&[("test.steps", "one"), ("test.refuses", "one")]).await?;
    let id = lab.submit("test.steps", RequestedBy::User).await?;
    let _loop = lab.run_loop();
    lab.started(1).await?;
    assert_eq!(
        lab.heard()?,
        [
            changed(&id, "test.steps", "queued"),
            changed(&id, "test.steps", "running"),
        ]
    );
    let before = lab.data_version().await?;
    for (progress, note) in [(0.25, "1 of 4 pages"), (0.5, "2 of 4 pages")] {
        lab.probe.gate.add_permits(1);
        let event = bounded(lab.events.recv()).await??;
        let reported = json!({ "progress": progress, "progress_note": note });
        let running = with(changed(&id, "test.steps", "running"), reported.clone());
        assert_eq!(serde_json::to_value(event)?, running);
        let run = lab.get(&id).await?;
        assert_eq!(run, with(run.clone(), reported));
    }
    assert_eq!(lab.data_version().await?, before);
    lab.probe.gate.add_permits(1);
    lab.until(&["succeeded"], 1).await?;
    assert_eq!(lab.heard()?, [changed(&id, "test.steps", "succeeded")]);
    assert_eq!(lab.get(&id).await?["progress"], Value::Null);

    let id = lab.submit("test.refuses", RequestedBy::User).await?;
    lab.until(&["failed"], 1).await?;
    let failed = with(
        changed(&id, "test.refuses", "failed"),
        json!({ "error_code": "backup_failed" }),
    );
    assert_eq!(
        lab.heard()?,
        [
            changed(&id, "test.refuses", "queued"),
            changed(&id, "test.refuses", "running"),
            failed,
        ]
    );
    Ok(())
}

#[tokio::test]
async fn r2_16_progress_is_heard_while_a_long_write_holds_the_writer() -> Outcome {
    let mut lab = Lab::open(&[("test.steps", "one")]).await?;
    let id = lab.submit("test.steps", RequestedBy::User).await?;
    let _loop = lab.run_loop();
    lab.started(1).await?;
    lab.heard()?;
    let release = lab.hold_the_writer().await?;
    lab.seam.sleep(Duration::from_secs(1));
    tokio::task::yield_now().await;
    lab.probe.gate.add_permits(1);
    let event = serde_json::to_value(bounded(lab.events.recv()).await??)?;
    assert_eq!(
        (&event["id"], &event["progress"]),
        (&json!(id), &json!(0.25))
    );
    release.send(())?;
    lab.probe.gate.add_permits(2);
    lab.until(&["succeeded"], 1).await
}

#[tokio::test]
async fn r2_33_a_wake_while_the_store_keeps_an_end_still_tries_the_lost_network() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one"), ("test.echo", "other")]).await?;
    lab.sql(
        "INSERT INTO llm_holds (id, provider, reason, detail, until_at, wait_ms, created_at)
        VALUES ('lost', 'local', 'network', 'no route', ?1 + 3600000, 3600000, ?1)",
        ["1766448000000"],
    )
    .await?;
    lab.sql(
        "INSERT INTO operations (id, kind, state, requested_by, input, created_at, started_at, hold_id)
        VALUES ('waits', 'test.echo', 'waiting', 'app', '{}', 1, 2, 'lost')",
        [],
    )
    .await?;
    lab.submit("test.gate", RequestedBy::User).await?;
    let (keeps, mut kept) = watch::channel(false);
    let (release, released) = mpsc::channel::<()>();
    lab.ctx.store.before_commit(move |db| {
        let sql = "SELECT EXISTS (SELECT 1 FROM operations WHERE kind = 'test.gate'
            AND state = 'succeeded')";
        if db.query_row(sql, [], |row| row.get(0)) == Ok(true) {
            keeps.send_replace(true);
            while released.recv().is_ok() {}
        }
    })?;
    let _loop = lab.run_loop();
    lab.probe.gate.add_permits(1);
    bounded(kept.wait_for(|keeps| *keeps)).await??;
    lab.seam.sleep(Duration::from_secs(1));
    drop(release);
    lab.until(&["succeeded"], 2).await
}

#[tokio::test]
async fn r2_16_nothing_is_heard_of_a_run_after_its_end() -> Outcome {
    let mut lab = Lab::open(&[("test.late", "one")]).await?;
    let id = lab.submit("test.late", RequestedBy::User).await?;
    let _loop = lab.run_loop();
    let mut state = Value::Null;
    while state != "succeeded" {
        state = serde_json::to_value(bounded(lab.events.recv()).await??)?["state"].take();
    }
    let ended = lab.get(&id).await?;
    lab.probe.gate.add_permits(1);
    lab.started(1).await?;
    assert_eq!(lab.heard()?, [] as [Value; 0]);
    assert_eq!(lab.get(&id).await?, ended);
    Ok(())
}

#[tokio::test]
async fn r2_7_a_submit_whose_caller_left_still_runs() -> Outcome {
    let lab = Lab::open(&[("test.echo", "one")]).await?;
    let _loop = lab.run_loop();
    lab.submit("test.echo", RequestedBy::User).await?;
    lab.until(&["succeeded"], 1).await?;
    let (caller, left) = mpsc::channel::<()>();
    let until_the_caller_left = move |_: &_| while left.recv().is_ok() {};
    lab.ctx.store.before_commit(until_the_caller_left)?;
    tokio::select! {
        biased;
        answer = lab.submit("test.echo", RequestedBy::User) => {
            return Err(format!("the submit ended first: {answer:?}").into());
        }
        () = std::future::ready(()) => {}
    }
    drop(caller);
    lab.until(&["succeeded"], 2).await
}

#[tokio::test]
async fn r2_7_a_submit_works_when_no_window_listens() -> Outcome {
    let Lab {
        ctx,
        events,
        folder: _folder,
        ..
    } = Lab::open(&[("test.echo", "one")]).await?;
    drop(events);
    let runner = &ctx.runner;
    let id = runner
        .submit(
            "test.echo",
            RequestedBy::User,
            Subject::default(),
            json!({}),
        )
        .await?;
    assert!(ctx.store.read(move |db| ops::get(db, &id)).await?.is_some());
    Ok(())
}

#[tokio::test]
async fn r2_40_a_submit_to_a_closed_store_fails_by_name() -> Outcome {
    let mut lab = Lab::open(&[("test.echo", "one")]).await?;
    lab.ctx.store.close()?;
    let refused = lab.submit("test.echo", RequestedBy::User).await;
    assert_eq!(code(refused), Some(ErrorCode::StorePanicked));
    assert_eq!(lab.heard()?, [] as [Value; 0]);
    Ok(())
}

/// The first operation's claim fails. It ends `failed` once with `error_code`, and the next one runs.
async fn a_claim_that_fails(mut lab: Lab, error_code: &str) -> Outcome {
    lab.heard()?;
    let next = lab.submit("test.echo", RequestedBy::App).await?;
    let _loop = lab.run_loop();
    lab.until(&["succeeded"], 1).await?;
    let bad = lab.get("bad").await?;
    let failed = json!({
        "state": "failed",
        "error_code": error_code,
        "started_at": null,
        "finished_at": START,
    });
    assert_eq!(bad, with(bad.clone(), failed));
    assert_eq!(
        lab.heard()?,
        [
            changed(&next, "test.echo", "queued"),
            with(
                changed("bad", "test.echo", "failed"),
                json!({ "error_code": error_code })
            ),
            changed(&next, "test.echo", "running"),
            changed(&next, "test.echo", "succeeded"),
        ]
    );
    Ok(())
}

async fn with_a_row(input: &'static str) -> Result<Lab, Box<dyn Error>> {
    let lab = Lab::open(&[("test.echo", "one"), ("test.gate", "other")]).await?;
    lab.sql(
        "INSERT INTO operations (id, kind, state, requested_by, input, created_at)
        VALUES ('bad', 'test.echo', 'queued', 'user', ?1, 0)",
        [input],
    )
    .await?;
    Ok(lab)
}

#[tokio::test]
async fn r2_40_a_claim_that_panics_marks_its_row_failed_and_the_next_one_runs() -> Outcome {
    let lab = with_a_row("{}").await?;
    lab.ctx.store.before_commit(|db| {
        let sql = "SELECT count(*) FROM operations WHERE id = 'bad' AND state = 'running'";
        assert_eq!(db.query_row(sql, [], |row| row.get(0)), Ok(0));
    })?;
    a_claim_that_fails(lab, "store_panicked").await
}

#[tokio::test]
async fn r2_40_a_claim_whose_row_holds_broken_json_marks_it_failed_and_the_next_one_runs() -> Outcome
{
    let lab = with_a_row("{\"text\": ").await?;
    a_claim_that_fails(lab, "store_failed").await
}

#[tokio::test]
async fn r2_40_a_row_that_can_not_even_be_marked_holds_back_only_its_lane_until_it_can() -> Outcome
{
    let lab = with_a_row("{}").await?;
    lab.sql(
        "CREATE TRIGGER broken BEFORE UPDATE ON operations WHEN OLD.id = 'bad'
        BEGIN SELECT RAISE(ABORT, 'the disk is full'); END",
        [],
    )
    .await?;
    let _loop = lab.run_loop();
    lab.submit("test.gate", RequestedBy::App).await?;
    lab.probe.gate.add_permits(1);
    lab.until(&["succeeded"], 1).await?;
    assert_eq!(lab.get("bad").await?["state"], json!("queued"));
    lab.sql("DROP TRIGGER broken", []).await?;
    lab.seam.sleep(Duration::from_secs(1));
    lab.until(&["queued"], 0).await
}

#[tokio::test]
async fn r2_40_a_run_that_panics_ends_failed_by_name_and_the_next_one_in_its_lane_runs() -> Outcome
{
    let mut lab = Lab::open(&[("test.panics", "one"), ("test.echo", "one")]).await?;
    let broken = lab.submit("test.panics", RequestedBy::User).await?;
    let next = lab.submit("test.echo", RequestedBy::User).await?;
    let _loop = lab.run_loop();
    lab.until(&["succeeded"], 1).await?;
    let run = &lab.rows().await?[0];
    let failed = json!({
        "id": broken,
        "state": "failed",
        "error_code": "run_panicked",
        "result": null,
        "finished_at": START,
        "finished_running_ms": HELD,
    });
    assert_eq!(*run, with(run.clone(), failed));
    let detail = run["error_detail"].as_str().ok_or("no detail")?;
    assert!(detail.contains("the run broke on {}"), "{detail}");
    let heard = lab.heard()?;
    let failed = with(
        changed(&broken, "test.panics", "failed"),
        json!({ "error_code": "run_panicked" }),
    );
    assert_eq!(
        heard[3..5],
        [failed, changed(&next, "test.echo", "running")]
    );
    Ok(())
}

/// The store refuses the first run's result. The run ends `failed` once with `error_code`, and the
/// next one in its lane runs.
async fn an_end_that_is_refused(mut lab: Lab, error_code: &str) -> Outcome {
    let lost = json!({ "lost": true });
    let runner = &lab.ctx.runner;
    let lost = runner
        .submit("test.echo", RequestedBy::User, Subject::default(), lost)
        .await?;
    let next = lab.submit("test.echo", RequestedBy::User).await?;
    let _loop = lab.run_loop();
    lab.until(&["succeeded"], 1).await?;
    let run = &lab.rows().await?[0];
    let failed = json!({ "state": "failed", "error_code": error_code, "result": null });
    assert_eq!(*run, with(run.clone(), failed));
    let failed = with(
        changed(&lost, "test.echo", "failed"),
        json!({ "error_code": error_code }),
    );
    let running = changed(&next, "test.echo", "running");
    assert_eq!(lab.heard()?[3..5], [failed, running]);
    Ok(())
}

#[tokio::test]
async fn r2_40_an_end_the_store_refuses_ends_failed_by_name_and_frees_its_lane() -> Outcome {
    let lab = Lab::open(&[("test.echo", "one")]).await?;
    lab.sql(
        "CREATE TRIGGER broken BEFORE UPDATE ON operations WHEN NEW.result = '{\"lost\":true}'
        BEGIN SELECT RAISE(ABORT, 'the disk is full'); END",
        [],
    )
    .await?;
    an_end_that_is_refused(lab, "store_failed").await
}

#[tokio::test]
async fn r2_40_an_end_that_panics_ends_failed_by_name_and_frees_its_lane() -> Outcome {
    let lab = Lab::open(&[("test.echo", "one")]).await?;
    lab.ctx.store.before_commit(|db| {
        let sql = "SELECT count(*) FROM operations WHERE result = '{\"lost\":true}'";
        assert_eq!(db.query_row(sql, [], |row| row.get(0)), Ok(0));
    })?;
    an_end_that_is_refused(lab, "store_panicked").await
}

#[tokio::test]
async fn r2_40_an_end_refused_twice_frees_its_lane_and_its_row_waits_for_the_next_start() -> Outcome
{
    let lab = Lab::open(&[("test.panics", "one"), ("test.echo", "one")]).await?;
    lab.sql(
        "CREATE TRIGGER broken BEFORE UPDATE ON operations
        WHEN OLD.kind = 'test.panics' AND NEW.state = 'failed'
        BEGIN SELECT RAISE(ABORT, 'the disk is full'); END",
        [],
    )
    .await?;
    let stuck = lab.submit("test.panics", RequestedBy::User).await?;
    lab.submit("test.echo", RequestedBy::User).await?;
    let looped = lab.run_loop();
    lab.until(&["succeeded"], 1).await?;
    assert_eq!(lab.get(&stuck).await?["state"], json!("running"));
    looped.abort();

    let lab = lab.restarted(START + 1).await?;
    assert_eq!(lab.get(&stuck).await?["state"], json!("interrupted"));
    Ok(())
}

#[tokio::test]
async fn r2_14_a_queued_row_of_a_kind_this_app_lacks_ends_failed_by_name() -> Outcome {
    let lab = Lab::open(&[]).await?;
    lab.sql(
        "INSERT INTO kind_lanes (kind, requested_by, lane) VALUES ('test.gone', 'app', 'one')",
        [],
    )
    .await?;
    lab.sql(
        "INSERT INTO operations (id, kind, state, requested_by, created_at)
        VALUES ('gone', 'test.gone', 'queued', 'app', 0)",
        [],
    )
    .await?;
    let _loop = lab.run_loop();
    lab.until(&["failed"], 1).await?;
    assert_eq!(lab.get("gone").await?["error_code"], json!("unknown_kind"));
    let detail = lab.column("gone", "error_detail").await?;
    assert_eq!(detail.as_deref(), Some("test.gone"));
    Ok(())
}

#[tokio::test]
async fn r2_7_a_run_that_fails_keeps_its_code_and_its_detail() -> Outcome {
    let lab = Lab::open(&[("test.refuses", "one")]).await?;
    let _loop = lab.run_loop();
    let id = lab.submit("test.refuses", RequestedBy::User).await?;
    lab.until(&["failed"], 1).await?;
    let run = lab.get(&id).await?;
    assert_eq!(run["error_code"], json!("backup_failed"));
    let detail = lab.column(&id, "error_detail").await?;
    assert_eq!(detail.as_deref(), Some("the disk is full of résumés"));
    assert_eq!(lab.column(&id, "result").await?, None);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn r2_7_1_000_operations_submitted_at_once_each_run_once() -> Outcome {
    let lab = Lab::open(&[("test.gate", "two")]).await?;
    let _loop = lab.run_loop();
    lab.probe.gate.add_permits(1_000);
    let mut submits = JoinSet::new();
    for _ in 0..1_000 {
        let runner = Arc::clone(&lab.ctx.runner);
        submits.spawn(async move {
            runner
                .submit("test.gate", RequestedBy::App, Subject::default(), json!({}))
                .await
        });
    }
    let submitted: BTreeSet<String> = submits
        .join_all()
        .await
        .into_iter()
        .collect::<Result<_, _>>()?;
    assert_eq!(submitted.len(), 1_000);
    for count in (100..=1_000).step_by(100) {
        lab.started(count).await?;
    }
    lab.until(&["succeeded"], 1_000).await?;
    let started = lab.probe.started();
    assert_eq!(started.len(), 1_000);
    assert_eq!(started.into_iter().collect::<BTreeSet<_>>(), submitted);
    assert!(lab.probe.runs.borrow().most <= 2);
    Ok(())
}

#[test]
fn r2_16_the_contract_bounds_each_time_to_the_numbers_json_holds_whole() -> Outcome {
    const MOST: i64 = 9_007_199_254_740_991;
    let mut actions = ACTIONS.iter();
    let get = actions
        .find(|action| action.name == "operations.get")
        .ok_or("no operations.get")?;
    let schema = serde_json::to_value((get.output_schema)())?;
    for time in ["created_at", "started_at", "finished_at"] {
        let bounds = &schema["properties"][time];
        let (least, most) = (&bounds["minimum"], &bounds["maximum"]);
        assert_eq!((least, most), (&json!(-MOST), &json!(MOST)), "{time}");
    }
    Ok(())
}

#[tokio::test]
async fn r2_16_the_list_answers_while_a_write_is_open_and_shows_none_of_it() -> Outcome {
    let lab = Lab::open(&[("test.echo", "one")]).await?;
    let id = lab.submit("test.echo", RequestedBy::User).await?;
    let release = lab.hold_the_writer().await?;
    let unseen = tokio::spawn({
        let runner = Arc::clone(&lab.ctx.runner);
        async move {
            let nothing = Subject::default();
            runner
                .submit("test.echo", RequestedBy::User, nothing, json!({}))
                .await
        }
    });
    let page = bounded(lab.call("operations.list", json!({}))).await??;
    assert_eq!((&page["total"], ids(&page)), (&json!(1), vec![id.as_str()]));
    release.send(())?;
    unseen.await??;
    assert_eq!(lab.total(&["queued"]).await?, 2);
    Ok(())
}

#[tokio::test]
async fn r2_16_the_list_shows_running_then_queued_then_the_newest_finished_in_pages() -> Outcome {
    let lab = Lab::open(&[
        ("test.echo", "other"),
        ("test.gate", "one"),
        ("test.refuses", "other"),
    ])
    .await?;
    let _loop = lab.run_loop();
    let mut finished = Vec::new();
    for kind in ["test.echo", "test.refuses", "test.echo"] {
        finished.push(lab.submit(kind, RequestedBy::App).await?);
        lab.until(&["succeeded", "failed"], finished.len() as u64)
            .await?;
        lab.seam.run(Duration::from_secs(1));
    }
    let gated = lab.queue("test.gate", RequestedBy::User, 3).await?;
    lab.until(&["running"], 1).await?;
    let all = [
        &gated[0],
        &gated[2],
        &gated[1],
        &finished[2],
        &finished[1],
        &finished[0],
    ];
    for (input, total, shown) in [
        (json!({}), 6, &all[..]),
        (json!({ "limit": 2 }), 6, &all[..2]),
        (json!({ "offset": 2, "limit": 3 }), 6, &all[2..5]),
        (json!({ "offset": 5, "limit": 3 }), 6, &all[5..]),
        (json!({ "offset": 6 }), 6, &[]),
        (json!({ "limit": 0 }), 6, &[]),
        (json!({ "kind": "test.gate" }), 3, &all[..3]),
        (
            json!({ "kind": "test.gate", "states": ["queued"], "limit": 1 }),
            2,
            &all[1..2],
        ),
        (
            json!({ "states": ["succeeded", "running"] }),
            3,
            &[all[0], all[3], all[5]],
        ),
        (json!({ "states": [] }), 0, &[]),
        (json!({ "kind": "test.unknown" }), 0, &[]),
        (json!({ "kind": null, "states": null }), 6, &all[..]),
    ] {
        let page = lab.call("operations.list", input.clone()).await?;
        assert_eq!(
            (&page["total"], ids(&page)),
            (&json!(total), shown.iter().map(|id| id.as_str()).collect()),
            "{input}"
        );
    }
    assert_eq!(
        lab.call("operations.list", json!({})).await?["operations"][3],
        lab.get(&finished[2]).await?
    );
    Ok(())
}

#[tokio::test]
async fn r2_16_a_page_holds_50_operations_when_no_limit_is_asked() -> Outcome {
    let lab = Lab::open(&[("test.echo", "one")]).await?;
    lab.queue("test.echo", RequestedBy::App, 51).await?;
    let page = lab.call("operations.list", json!({})).await?;
    assert_eq!((&page["total"], ids(&page).len()), (&json!(51), 50));
    Ok(())
}

#[tokio::test]
async fn r2_16_each_of_the_8_states_reads_back_and_filters() -> Outcome {
    let lab = Lab::open(&[]).await?;
    for state in STATES {
        lab.sql(
            "INSERT INTO operations (id, kind, state, requested_by, created_at)
            VALUES (?1, 'test.echo', ?1, 'app', 0)",
            [state],
        )
        .await?;
        assert_eq!(lab.get(state).await?["state"], json!(state));
        let page = lab
            .call("operations.list", json!({ "states": [state] }))
            .await?;
        assert_eq!(ids(&page), [state]);
    }
    Ok(())
}

#[tokio::test]
async fn r2_16_each_action_on_operations_refuses_a_broken_input_by_name() -> Outcome {
    let mut lab = Lab::open(&[]).await?;
    for (action, input) in [
        ("operations.list", json!({ "states": ["done"] })),
        ("operations.list", json!({ "states": "failed" })),
        ("operations.list", json!({ "kind": 7 })),
        ("operations.list", json!({ "limit": 256 })),
        ("operations.list", json!({ "limit": -1 })),
        ("operations.list", json!({ "offset": -1 })),
        ("operations.list", json!({ "page": 2 })),
        ("operations.list", json!([])),
    ] {
        let refused = lab.call(action, input.clone()).await;
        assert_eq!(
            code(refused),
            Some(ErrorCode::InvalidInput),
            "{action} {input}"
        );
    }
    for action in ["operations.get", "operations.cancel", "operations.retry"] {
        for input in [
            json!({}),
            json!({ "id": 7 }),
            json!({ "id": null }),
            json!({ "id": "a", "kind": "b" }),
            json!("a"),
        ] {
            let refused = lab.call(action, input.clone()).await;
            assert_eq!(
                code(refused),
                Some(ErrorCode::InvalidInput),
                "{action} {input}"
            );
        }
        for id in [
            "",
            "no such id",
            "'; DROP TABLE operations; --",
            &"x".repeat(100_000),
        ] {
            let refused = lab.call(action, json!({ "id": id })).await;
            assert_eq!(code(refused), Some(ErrorCode::UnknownOperation), "{action}");
        }
    }
    assert_eq!(lab.rows().await?, [] as [Value; 0]);
    assert_eq!(lab.heard()?, [] as [Value; 0]);
    Ok(())
}

#[tokio::test]
async fn r2_16_a_stored_error_code_this_app_lacks_is_an_error_and_never_dropped() -> Outcome {
    let lab = Lab::open(&[]).await?;
    lab.sql(
        "INSERT INTO operations (id, kind, state, requested_by, error_code, created_at)
        VALUES ('old', 'test.echo', 'failed', 'app', 'no_such_code', 0)",
        [],
    )
    .await?;
    for (action, input) in [
        ("operations.get", json!({ "id": "old" })),
        ("operations.list", json!({})),
    ] {
        let refused = lab.call(action, input).await;
        assert!(
            matches!(&refused, Err(error) if error.code() == ErrorCode::InvalidOutput
                && error.detail().contains("no_such_code")),
            "{refused:?}"
        );
    }
    Ok(())
}
