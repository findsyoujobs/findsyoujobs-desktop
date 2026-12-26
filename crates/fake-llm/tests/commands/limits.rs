//! How many calls a plan runs at the same time.

use std::collections::VecDeque;
use std::error::Error;

use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;

use crate::app::{App, work};
use crate::rig::{CLAUDE, Outcome, START, answer, call, has, lines, plays, soon};

const MOST: usize = 4;
const MANY: usize = 12;

/// The calls that are with the tool. Each goes on once the test lets go of its connection.
struct Calls {
    door: TcpListener,
    with_it: VecDeque<TcpStream>,
}

impl Calls {
    async fn of(app: &App) -> Result<Self, Box<dyn Error>> {
        let door = TcpListener::bind("127.0.0.1:0").await?;
        let mut waits = call(&lines(&answer("OK")));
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
        trust_flags: "[]".to_owned(),
        search_text: format!("engineer {number}"),
        role_key: None,
    }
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

/// The setting can hold more from a time when a key did the scoring.
#[tokio::test]
async fn r3_13_no_limit_is_4_jobs_at_once_while_a_plan_scores_them() -> Outcome {
    let app = App::new().await?;
    let mut calls = Calls::of(&app).await?;
    let extract = json!({ "kind": "extract" });
    app.call("llm.routes.set", extract).await?;
    let resume = json!({ "markdown": "# Asha Verma", "source_format": "typed" });
    app.call("resume.save", resume).await?;
    app.call("settings.update", json!({ "scoring_cap": Value::Null }))
        .await?;
    let keep =
        |db: &_| (0..MANY).try_for_each(|job| jobs::insert(db, &posting(job), START).map(drop));
    app.ctx.store.write(keep).await?;
    app.call("scoring.run", json!({ "jobs": {}, "most": MANY }))
        .await?;
    for _ in 0..MOST {
        calls.next().await?;
    }
    let running = "SELECT count(*) FROM operations WHERE state = 'running'";
    let running = app
        .ctx
        .store
        .read(move |db| Ok(db.query_row(running, [], |row| row.get(0))?));
    let running: i64 = running.await?;
    assert_eq!((usize::try_from(running)?, started(&app)?), (MOST, MOST));
    Ok(())
}
