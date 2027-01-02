//! How many calls a plan runs at the same time.

use std::collections::VecDeque;
use std::error::Error;
use std::time::Duration;

use findsyoujobs_core::scoring;
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use findsyoujobs_store::ops::{self, End, New, RequestedBy, State, Subject};
use findsyoujobs_store::{Connection, new_id};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;

use crate::app::{App, work};
use crate::rig::{CLAUDE, Outcome, START, answer, call, extra_usage, has, lines, plays, soon};

const MOST: usize = 4;
const MANY: usize = 12;

/// The calls that are with the tool. Each goes on once the test lets go of its connection.
struct Calls {
    door: TcpListener,
    with_it: VecDeque<TcpStream>,
}

impl Calls {
    async fn of(app: &App) -> Result<Self, Box<dyn Error>> {
        Self::that_say(app, &lines(&answer("OK"))).await
    }

    async fn that_say(app: &App, out: &str) -> Result<Self, Box<dyn Error>> {
        let door = TcpListener::bind("127.0.0.1:0").await?;
        let mut waits = call(out);
        waits["alive"] = json!(door.local_addr()?.to_string());
        waits["waits"] = json!(true);
        app.folder.install(CLAUDE, &plays(waits))?;
        app.connect(CLAUDE).await?;
        Ok(Self {
            door,
            with_it: VecDeque::new(),
        })
    }

    async fn next(&mut self) -> Outcome {
        let (call, _) = soon(self.door.accept()).await??;
        self.with_it.push_back(call);
        Ok(())
    }
}

fn started(app: &App) -> Result<usize, Box<dyn Error>> {
    let starts = app.folder.log(CLAUDE)?;
    Ok(starts.iter().filter(|start| has(start, "-p")).count())
}

fn posting(number: usize) -> ScannedJob {
    ScannedJob {
        canonical_url: Some(format!("https://acme.example/{number}")),
        fingerprint: None,
        title: format!("Engineer {number}"),
        company: "Acme".to_owned(),
        location_text: "Pune".to_owned(),
        workplace: "onsite",
        description: "You own the billing service. ".repeat(20),
        posted_at: Some(START),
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

async fn count(app: &App, sql: &'static str) -> Result<i64, Box<dyn Error>> {
    let read = move |db: &Connection| Ok(db.query_row(sql, [], |row| row.get(0))?);
    Ok(app.ctx.store.read(read).await?)
}

/// Keeps [`MANY`] jobs that have no score, and a resume. The plan does no other work than their scores.
async fn keep_many(app: &App) -> Outcome {
    let extract = json!({ "kind": "extract" });
    app.call("llm.routes.set", extract).await?;
    let resume = json!({ "markdown": "# Asha Verma", "source_format": "typed" });
    app.call("resume.save", resume).await?;
    let keep =
        |db: &_| (0..MANY).try_for_each(|job| jobs::insert(db, &posting(job), START).map(drop));
    app.ctx.store.write(keep).await?;
    Ok(())
}

/// Queues the score of [`MANY`] jobs, and no other work.
async fn score_many(app: &App) -> Outcome {
    keep_many(app).await?;
    let list = app.call("jobs.list", json!({})).await?;
    let press = json!({ "jobs": list["to_score"], "price": list["price"] });
    app.call("scoring.run", press).await?;
    Ok(())
}

/// Each call is a process of `claude`, with its own memory and its own share of the plan.
#[tokio::test]
async fn r3_13_a_plan_runs_4_calls_at_once_and_the_next_one_waits_for_the_end_of_1() -> Outcome {
    let app = App::new().await?;
    let mut calls = Calls::of(&app).await?;
    let mut pressed = JoinSet::new();
    for _ in 0..MANY {
        pressed.spawn(work(app.ctx.clone()));
    }
    for _ in 0..MOST {
        calls.next().await?;
    }
    for ended in 1..=MANY - MOST {
        drop(calls.with_it.pop_front());
        calls.next().await?;
        assert_eq!(started(&app)?, MOST + ended);
    }
    calls.with_it.clear();
    while let Some(done) = soon(pressed.join_next()).await? {
        assert_eq!(done??, "OK");
    }
    Ok(())
}

/// Each job that waits would cost money. Only the calls that were with the tool when the plan ran out find
/// that out, and all the jobs go on once the user allows it.
#[tokio::test]
async fn r3_6_no_job_that_waits_starts_a_call_once_the_plan_is_used_up() -> Outcome {
    let app = App::new().await?;
    let limits = json!({ "status": "rejected", "overageStatus": "allowed", "resetsAt": START / 1000 + 7_200 });
    let paid = extra_usage("OK", limits, json!(0.01));
    app.folder.install(CLAUDE, &plays(call(&paid)))?;
    app.connect(CLAUDE).await?;
    let mut events = app.ctx.events.subscribe();
    score_many(&app).await?;
    let waits = async {
        loop {
            let holds = app.call("llm.holds.list", json!({})).await?;
            if holds["holds"][0]["waiting"] == MANY {
                return Ok::<_, Box<dyn Error>>(holds);
            }
            events.recv().await?;
        }
    };
    let holds = soon(waits).await??;
    assert_eq!(holds["holds"][0]["reason"], "extra_usage_off", "{holds}");
    assert!(started(&app)? <= MOST, "{} calls", started(&app)?);

    let before = started(&app)?;
    let allow = json!({ "extra_usage_allowed": true });
    app.call("settings.update", allow).await?;
    let left = "SELECT count(*) FROM operations WHERE state IN ('waiting', 'queued', 'running')";
    let done = async {
        while count(&app, left).await? > 0 {
            events.recv().await?;
        }
        Ok::<_, Box<dyn Error>>(())
    };
    soon(done).await??;
    assert_eq!(started(&app)? - before, MANY);
    Ok(())
}

/// The press named no dollars, so the run holds each job to 1 paid call. Without that, a tool that fails would be paid
/// again and again.
#[tokio::test]
async fn r6_26_a_run_on_paid_extra_usage_makes_1_paid_call_at_most_for_each_job() -> Outcome {
    let app = App::new().await?;
    let allow = json!({ "extra_usage_allowed": true });
    app.call("settings.update", allow).await?;
    let mut fails = answer("no");
    fails[1]["rate_limit_info"] = json!({ "status": "allowed", "isUsingOverage": true });
    fails[2]["error"] = json!("server_error");
    fails[3]["is_error"] = json!(true);
    app.folder.install(CLAUDE, &plays(call(&lines(&fails))))?;
    app.connect(CLAUDE).await?;
    score_many(&app).await?;
    let works = "SELECT count(*) FROM operations WHERE state = 'running' AND id NOT IN
        (SELECT operation_id FROM llm_calls WHERE operation_id IS NOT NULL AND retry_at > ?1)";
    let end = async {
        loop {
            let status = app.call("scoring.status", json!({})).await?;
            if status["run"].is_null() {
                return Ok::<_, Box<dyn Error>>(status);
            }
            let now = app.ctx.clock.now();
            let read = move |db: &Connection| Ok(db.query_row(works, [now], |row| row.get(0))?);
            let working: i64 = app.ctx.store.read(read).await?;
            if working == 0 {
                app.seam.run(Duration::from_mins(1));
            }
            tokio::task::yield_now().await;
        }
    };
    let status = soon(end).await??;
    let calls = started(&app)?;
    assert!(calls <= MANY, "{calls} calls, {status}");
    let ended = json!({ "scored": 0, "left": MANY, "error": "price_reached" });
    assert_eq!(status["ended"], ended, "{calls} calls");
    Ok(())
}

/// The call left while the app did not pay for more, and it finds the plan used up after the user said yes.
#[tokio::test]
async fn r3_6_a_call_that_runs_while_the_user_allows_extra_usage_goes_again_and_holds_nothing()
-> Outcome {
    let app = App::new().await?;
    let limits = json!({ "status": "rejected", "overageStatus": "allowed", "resetsAt": START / 1000 + 7_200 });
    let mut calls = Calls::that_say(&app, &extra_usage("OK", limits, json!(0.01))).await?;
    let work = tokio::spawn(work(app.ctx.clone()));
    calls.next().await?;
    let allow = json!({ "extra_usage_allowed": true });
    app.call("settings.update", allow).await?;
    calls.with_it.clear();
    let goes_again = async {
        let kept = "SELECT count(*) FROM llm_calls WHERE retry_at IS NOT NULL";
        while count(&app, kept).await? == 0 {
            tokio::task::yield_now().await;
        }
        Ok::<_, Box<dyn Error>>(())
    };
    soon(goes_again).await??;
    app.seam.run(Duration::from_secs(4));
    calls.next().await?;
    calls.with_it.clear();
    assert_eq!(soon(work).await???, "OK");
    let holds = app.call("llm.holds.list", json!({})).await?;
    assert_eq!(holds, json!({ "holds": [], "paid_extra": [CLAUDE] }));
    Ok(())
}

/// A call can take minutes, and the money is spent by the time it ends.
#[tokio::test]
async fn r3_6_the_app_says_that_calls_cost_extra_while_the_first_one_still_runs() -> Outcome {
    let app = App::new().await?;
    let allow = json!({ "extra_usage_allowed": true });
    app.call("settings.update", allow).await?;
    let limits = json!({ "status": "allowed", "isUsingOverage": true });
    let paid = extra_usage("OK", limits, json!(0.01));
    let begins: String = paid.split_inclusive('\n').take(2).collect();
    let mut hangs = call(&begins);
    hangs["hangs"] = json!(true);
    app.folder.install(CLAUDE, &plays(hangs))?;
    app.connect(CLAUDE).await?;
    let mut events = app.ctx.events.subscribe();
    score_many(&app).await?;
    let says = async {
        while app.call("llm.holds.list", json!({})).await?["paid_extra"] != json!([CLAUDE]) {
            events.recv().await?;
        }
        Ok::<_, Box<dyn Error>>(())
    };
    soon(says).await??;
    let ended = "SELECT count(*) FROM llm_calls WHERE state <> 'sent'";
    assert_eq!(count(&app, ended).await?, 0);
    app.call("scoring.stop", json!({})).await?;
    Ok(())
}

/// The setting can hold more from a time when a key did the scoring.
#[tokio::test]
async fn r3_13_no_limit_is_4_jobs_at_once_while_a_plan_scores_them() -> Outcome {
    let app = App::new().await?;
    let mut calls = Calls::of(&app).await?;
    app.call("settings.update", json!({ "scoring_cap": Value::Null }))
        .await?;
    score_many(&app).await?;
    for _ in 0..MOST {
        calls.next().await?;
    }
    let running = count(
        &app,
        "SELECT count(*) FROM operations WHERE state = 'running'",
    )
    .await?;
    assert_eq!((usize::try_from(running)?, started(&app)?), (MOST, MOST));
    Ok(())
}

/// The scoring of [`MANY`] jobs that starts by itself, after a scan that reached no board.
async fn score_by_itself(app: &App) -> Outcome {
    keep_many(app).await?;
    let scanned = |db: &_| {
        let scan = New {
            id: new_id(),
            kind: "scan".to_owned(),
            requested_by: RequestedBy::Schedule,
            parent_id: None,
            subject: Subject::default(),
            input: json!({}),
            retry_of: None,
            batch_id: None,
            created_at: START,
        };
        ops::enqueue(db, &scan)?;
        ops::claim(db, &scan.id, START)?;
        let end = End::Failed {
            code: "network".to_owned(),
            detail: String::new(),
        };
        ops::end(db, &scan.id, State::Running, &end, START, 0).map(drop)
    };
    app.ctx.store.write(scanned).await?;
    tokio::spawn(scoring::watch(app.ctx.clone()));
    Ok(())
}

async fn status_once(
    app: &App,
    is_there: impl Fn(&Value) -> bool,
) -> Result<Value, Box<dyn Error>> {
    let found = async {
        loop {
            let mut events = app.ctx.events.subscribe();
            let status = app.call("scoring.status", json!({})).await?;
            if is_there(&status) {
                return Ok(status);
            }
            events.recv().await?;
        }
    };
    soon(found).await?
}

/// 4 calls of a plan run at once. 1 of them stays free of the jobs that the app scores by itself, so Casey answers at
/// once.
#[tokio::test]
async fn r6_27_a_call_that_the_candidate_waits_for_starts_beside_3_scores_and_holds_back_the_next()
-> Outcome {
    let app = App::new().await?;
    let mut calls = Calls::of(&app).await?;
    score_by_itself(&app).await?;
    for _ in 1..MOST {
        calls.next().await?;
    }
    let running = "SELECT count(*) FROM operations WHERE state = 'running'";
    assert_eq!(count(&app, running).await?, 3);
    let mine = tokio::spawn(work(app.ctx.clone()));
    calls.next().await?;
    assert_eq!(started(&app)?, MOST);
    drop(calls.with_it.pop_front());
    let ended = "SELECT count(*) FROM operations WHERE kind = 'score' AND finished_at IS NOT NULL";
    let ends = async {
        while count(&app, ended).await? == 0 {
            tokio::task::yield_now().await;
        }
        Ok::<_, Box<dyn Error>>(())
    };
    soon(ends).await??;
    for _ in 0..50 {
        tokio::task::yield_now().await;
        assert_eq!(count(&app, running).await?, 2, "a score took the free turn");
    }
    drop(calls.with_it.pop_back());
    assert_eq!(soon(mine).await???, "OK");
    calls.next().await?;
    assert_eq!(started(&app)?, MOST + 1);
    Ok(())
}

#[tokio::test]
async fn r6_27_a_used_up_plan_holds_the_scoring_until_it_resets() -> Outcome {
    let app = App::new().await?;
    let limit = json!({ "type": "rate_limit_event", "rate_limit_info": { "status": "rejected", "resetsAt": START / 1000 + 7_200 } });
    let used_up = json!({ "on": ["-p"], "out": lines(&[limit]), "hangs": true });
    app.folder.install(CLAUDE, &plays(used_up))?;
    app.connect(CLAUDE).await?;
    score_by_itself(&app).await?;
    let waits = status_once(&app, |status| status["run"]["waits_for"].is_object()).await?;
    let hold = &waits["run"]["waits_for"];
    assert_eq!(hold["reason"], "quota_exceeded", "{waits}");
    assert_eq!(hold["until"], START + 7_200_000);
    assert_eq!(waits["run"]["left"], MANY);
    let before = started(&app)?;
    assert!(before < MOST, "{before} calls");

    let score = "===SCORE===\n80\n===REASONS===\n- fit | You ran one | \"billing service\"\n===BREAKDOWN===\nBackend\n";
    let works = plays(call(&lines(&answer(score))));
    app.folder.install(CLAUDE, &works)?;
    app.seam.run(Duration::from_hours(2));
    status_once(&app, |status| status["run"].is_null()).await?;
    let scored = "SELECT count(*) FROM jobs WHERE score = 80";
    assert_eq!(usize::try_from(count(&app, scored).await?)?, MANY);
    assert_eq!(started(&app)? - before, MANY, "a job got 2 calls");
    Ok(())
}
