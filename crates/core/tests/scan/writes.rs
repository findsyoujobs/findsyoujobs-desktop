//! How long a scan holds the store's 1 writer. Every write of the app waits for those before it, so a scan that
//! holds the writer makes Casey and each change of a setting wait too.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc;

use findsyoujobs_store::StoreError;
use tokio::runtime::Handle;
use tokio::sync::watch;

use super::left_out::{BAMBOO, at, berlin};
use super::pages::bamboo;
use super::*;

/// How long 1 job took to write in a scan of the boards that ship, on the lab's Mac on 2026-12-31.
const A_JOB: Duration = Duration::from_millis(5);

/// A write that added to a count of jobs: the milliseconds that it held the writer on the app's clock, and how many
/// it added.
type Held = (i64, i64);
type Writes = Arc<Mutex<Vec<Held>>>;

const STORED: &str = "SELECT count(*) FROM jobs";
const LEFT_OUT: &str = "SELECT count(*) FROM jobs WHERE misses IS NOT NULL";

/// Moves the app's clock by `takes` for each job that the store gets, as if the computer were that slow.
pub async fn each_job_takes(ctx: &Ctx, seam: Arc<Seam>, takes: Duration) -> Outcome {
    each_takes(ctx, seam, "INSERT", takes).await
}

/// The same for each `change` of a job.
async fn each_takes(ctx: &Ctx, seam: Arc<Seam>, change: &str, takes: Duration) -> Outcome {
    let sql =
        format!("CREATE TEMP TRIGGER takes_time AFTER {change} ON jobs BEGIN SELECT pass(); END");
    let slow = move |db: &Connection| {
        db.create_scalar_function("pass", 0, Default::default(), move |_| {
            seam.run(takes);
            Ok(true)
        })?;
        Ok(db.execute_batch(&sql)?)
    };
    Ok(ctx.store.write(slow).await?)
}

/// Runs inside a write, where a panic fails the scan and so its test.
fn count(db: &Connection, counted: &str) -> i64 {
    let jobs = db.query_row(counted, [], |row| row.get(0));
    assert!(jobs.is_ok(), "{jobs:?}");
    jobs.unwrap_or_default()
}

/// Keeps each later write that adds to what `counted` counts.
fn watched(ctx: &Ctx, counted: &'static str) -> Result<Writes, StoreError> {
    let writes = Writes::default();
    let (clock, seen) = (Arc::clone(&ctx.clock), Arc::clone(&writes));
    let last = Mutex::new((clock.running(), 0));
    ctx.store.before_commit(move |db| {
        let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
        let now = (clock.running(), count(db, counted));
        if now.1 > last.1 {
            let mut seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
            seen.push((now.0 - last.0, now.1 - last.1));
        }
        *last = now;
    })?;
    Ok(writes)
}

fn taken(writes: &Writes) -> Vec<Held> {
    mem::take(&mut *writes.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Scans the only board that `followed` names, and returns the writes that added its jobs.
async fn writes_of(
    boards: Boards,
    followed: &str,
    search: Value,
    a_job: Duration,
) -> Result<Vec<Held>, Box<dyn Error>> {
    let app = App::open(boards).await?;
    app.follow(&[followed]).await?;
    app.call("prefs.save", search).await?;
    each_job_takes(&app.ctx, app.seam.clone(), a_job).await?;
    let writes = watched(&app.ctx, STORED)?;
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    Ok(taken(&writes))
}

fn pilots(jobs: u32) -> Boards {
    let boards = Boards::default();
    let jobs: Vec<Value> = (1..=jobs)
        .map(|number| at(number, &format!("Pilot {number}"), "Pune, India"))
        .collect();
    boards.list(GREENHOUSE_API, &jobs);
    boards
}

/// 250 postings, 50 more than 1 write takes at most. They are the 3 that `greenhouse.json` recorded, each with a link
/// and a title of its own.
fn recorded() -> Result<Boards, Box<dyn Error>> {
    let answer: Value = serde_json::from_str(&fixture("greenhouse.json")?)?;
    let postings = answer["jobs"].as_array().ok_or("no recorded postings")?;
    let jobs: Vec<Value> = (0..250)
        .zip(postings.iter().cycle())
        .map(|(number, posting)| {
            let mut posting = posting.clone();
            posting["absolute_url"] =
                json!(format!("https://boards.greenhouse.io/acme/jobs/{number}"));
            posting["title"] = json!(format!("{} {number}", posting["title"]));
            posting
        })
        .collect();
    let boards = Boards::default();
    boards.list(GREENHOUSE_API, &jobs);
    Ok(boards)
}

#[tokio::test]
async fn r5_22_a_scan_of_250_recorded_postings_never_holds_the_writer_for_over_50_ms() -> Outcome {
    let writes = writes_of(recorded()?, GREENHOUSE, json!({}), A_JOB).await?;
    assert_eq!(writes, vec![(50, 10); 25]);
    Ok(())
}

#[tokio::test]
async fn r5_22_a_write_of_a_scan_ends_on_a_whole_job_once_it_took_50_ms_or_has_200_jobs() -> Outcome
{
    let takes = Duration::from_millis;
    for (jobs, a_job, writes) in [
        (10, 20, vec![(60, 3), (60, 3), (60, 3), (20, 1)]),
        (3, 700, vec![(700, 1); 3]),
        (450, 0, vec![(0, 200), (0, 200), (0, 50)]),
    ] {
        let mut in_berlin = berlin();
        in_berlin["titles"] = json!(["Pilot"]);
        for search in [json!({}), in_berlin] {
            let held = writes_of(pilots(jobs), GREENHOUSE, search.clone(), takes(a_job)).await?;
            assert_eq!(held, writes, "{jobs} jobs of {a_job} ms each, {search}");
        }
    }
    let boards = Boards::default();
    bamboo(&boards, 1..=110);
    let held = writes_of(boards, BAMBOO, json!({}), takes(20)).await?;
    let (read, unread) = held.split_at(100);
    assert_eq!(read, [(20, 1); 100], "each job whose page it read");
    assert_eq!(unread, [(60, 3), (60, 3), (60, 3), (20, 1)]);
    Ok(())
}

/// The user changes the search while a scan reads its board. So the check at the end of the scan moves each of its 23
/// jobs to "Left out", and the scan's report counts none of them.
#[tokio::test]
async fn r5_22_the_check_at_the_end_of_a_scan_holds_the_writer_for_50_ms_at_most() -> Outcome {
    let (boards, answers) = (pilots(23), Arc::new(Notify::new()));
    let Some(Page::Text(list)) = boards.next(GREENHOUSE_API) else {
        return Err("no list of pilots".into());
    };
    boards.set(GREENHOUSE_API, Page::After(answers.clone(), list));
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.call("prefs.save", json!({ "titles": ["Pilot"] }))
        .await?;
    let changed = async {
        let mut seen = app.server.seen.subscribe();
        while app.server.seen().is_empty() {
            seen.changed().await?;
        }
        let mut search = berlin();
        search["titles"] = json!(["Welder"]);
        app.call("prefs.save", search).await?;
        each_takes(&app.ctx, app.seam.clone(), "UPDATE OF misses", A_JOB).await?;
        let left_out = watched(&app.ctx, LEFT_OUT)?;
        answers.notify_one();
        Ok::<_, Box<dyn Error>>(left_out)
    };
    let (events, left_out) = tokio::join!(app.scan(), changed);
    let report = app.result_of(&events?).await?;
    assert_eq!(taken(&left_out?), [(50, 10), (50, 10), (15, 3)]);
    assert_eq!(app.titles(json!({})).await?, [""; 0]);
    let of_title = ["postings", "jobs"].map(|count| &report["titles"][0][count]);
    assert_eq!(of_title, [23, 0]);
    Ok(())
}

/// The user changes the search while a scan reads its board, and stops the scan once it stored 5 jobs of the old
/// search. The check has work for 40 older jobs too. A stopped scan has 2 s left, and each write takes 1 s.
#[tokio::test]
async fn r5_22_a_stopped_scan_checks_the_jobs_that_it_stored_first() -> Outcome {
    let app = App::open(pilots(40)).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.call("prefs.save", json!({ "titles": ["Pilot"] }))
        .await?;
    app.scan().await?;
    let (bell, of_45) = (Arc::new(Notify::new()), pilots(45));
    let Some(Page::Text(list)) = of_45.next(GREENHOUSE_API) else {
        return Err("no list of pilots".into());
    };
    let held = Page::After(bell.clone(), list);
    app.boards.set(GREENHOUSE_API, held);

    let (mut events, mut asked) = (app.ctx.events.subscribe(), app.server.seen.subscribe());
    let scan = app.call("scan.run", json!({})).await?["id"].clone();
    asked.changed().await?;
    app.call("prefs.save", json!({ "titles": ["Welder"] }))
        .await?;
    let forget = "UPDATE jobs SET misses = NULL";
    let forgotten = app.ctx.store.write(move |db| Ok(db.execute(forget, [])?));
    assert_eq!(forgotten.await?, 40);
    each_takes(&app.ctx, app.seam.clone(), "UPDATE OF misses", A_JOB).await?;
    let (stored, stop) = (Arc::new(Notify::new()), mpsc::channel::<()>());
    let (stops, stopped) = stop;
    let (rings, seam, had) = (stored.clone(), app.seam.clone(), AtomicI64::new(40));
    app.ctx.store.before_commit(move |db| {
        if had.swap(count(db, STORED), Ordering::Relaxed) == 45 {
            seam.run(Duration::from_secs(1));
        } else if had.load(Ordering::Relaxed) == 45 {
            rings.notify_one();
            assert!(stopped.recv().is_ok(), "the test stops the scan");
        }
    })?;
    bell.notify_one();
    stored.notified().await;
    app.call("operations.cancel", json!({ "id": scan })).await?;
    stops.send(())?;

    let events = ended(&mut events, &scan).await?;
    assert_eq!(last(&events, "state"), "cancelled");
    let listed = app.titles(json!({})).await?;
    assert!(!listed.is_empty(), "the check had time for every job");
    for number in 41..=45 {
        let new = format!("Pilot {number}");
        assert!(!listed.contains(&new), "{new} stays in {listed:?}");
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Write {
    Scan,
    Other,
}

#[tokio::test]
async fn r5_22_a_write_of_the_app_waits_for_1_write_of_a_scan_and_not_for_1_of_each_board()
-> Outcome {
    let (boards, mut companies) = (Boards::default(), Vec::new());
    for company in 1..=8 {
        let jobs: Vec<Value> = (1..=5)
            .map(|number| {
                let mut job = at(number, &format!("Pilot {number}"), "Pune, India");
                let link = format!("https://boards.greenhouse.io/acme{company}/jobs/{number}");
                job["absolute_url"] = json!(link);
                job
            })
            .collect();
        let api = format!("boards-api.greenhouse.io/v1/boards/acme{company}/jobs?content=true");
        boards.set(&api, Page::Text(json!({ "jobs": jobs }).to_string()));
        companies.push(format!("https://boards.greenhouse.io/acme{company}"));
    }
    let app = App::open(boards).await?;
    let companies: Vec<&str> = companies.iter().map(String::as_str).collect();
    app.follow(&companies).await?;
    each_job_takes(&app.ctx, app.seam.clone(), Duration::from_millis(60)).await?;

    let order = Arc::<Mutex<Vec<Write>>>::default();
    let (other_waits, asked) = watch::channel(false);
    let (other_waits, runtime) = (Arc::new(other_waits), Handle::current());
    let (seen, had) = (Arc::clone(&order), Mutex::new(0));
    app.ctx.store.before_commit(move |db| {
        let mut had = had.lock().unwrap_or_else(PoisonError::into_inner);
        let has = count(db, STORED);
        if has > *had {
            seen.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(Write::Scan);
            let mut asked = asked.clone();
            let is_asked = runtime.block_on(asked.wait_for(|waits| *waits)).is_ok();
            assert!(is_asked, "the test asks for no more writes");
        }
        *had = has;
    })?;
    let others = async {
        loop {
            other_waits.send_replace(true);
            let (waits, order) = (Arc::clone(&other_waits), Arc::clone(&order));
            let write = app.ctx.store.write(move |_| {
                let mut order = order.lock().unwrap_or_else(PoisonError::into_inner);
                order.push(Write::Other);
                waits.send_replace(false);
                Ok(())
            });
            if let Err(error) = write.await {
                return error;
            }
        }
    };
    let events = tokio::select! {
        events = app.scan() => events?,
        error = others => return Err(error.into()),
    };
    assert_eq!(last(&events, "state"), "succeeded");
    let order = order.lock().unwrap_or_else(PoisonError::into_inner);
    let scans = order.iter().filter(|write| **write == Write::Scan);
    assert_eq!(scans.count(), 40, "1 write for each job of the 8 boards");
    let in_a_row = |pair: &&[Write]| **pair == [Write::Scan; 2];
    let ahead = order.windows(2).filter(in_a_row).count();
    assert_eq!(
        ahead, 0,
        "writes of the scan that went before 1 that waited"
    );
    Ok(())
}
