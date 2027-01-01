//! The app dies between the read of a board and the save of its jobs, or right after the user turned a board off.
//! Each test starts itself again as a child that does that and aborts.

use std::process::{Command, Output};
use std::{env, process};

use findsyoujobs_store::StoreError;

use super::*;
use crate::left_out::{at, berlin};
use crate::newest::{REMOTIVE, remotive};
use crate::writes::each_job_takes;

const FOLDER: &str = "FINDSYOUJOBS_SCAN_CRASH_FOLDER";

/// The exit code of a process that aborts. On macOS and Linux a signal ends it, and it has none.
/// Windows gives it `STATUS_STACK_BUFFER_OVERRUN`:
/// <https://learn.microsoft.com/en-us/cpp/intrinsics/fastfail>.
const ABORTED: Option<i32> = if cfg!(windows) {
    Some(0xC000_0409_u32.cast_signed())
} else {
    None
};

fn boards() -> Boards {
    let boards = Boards::default();
    boards.list(
        GREENHOUSE_API,
        &[
            greenhouse_job(1, "Engineer", "Pune", "2026-12-20T00:00:00Z"),
            greenhouse_job(2, "Designer", "Pune", "2026-12-19T00:00:00Z"),
        ],
    );
    boards
}

#[tokio::main(flavor = "current_thread")]
async fn scan_and_die(folder: &Path) -> Outcome {
    let server = boards().serve().await?;
    let (ctx, _seam) = core(folder, server.network(), NOW)?;
    keep_boards(&ctx, &[]).await?;
    let dispatcher = Dispatcher::start(ACTIONS, || ctx.clone())?;
    dispatcher
        .dispatch("sources.follow", json!({ "company": GREENHOUSE }))
        .await?;
    ctx.store.before_commit(|db| {
        if db.query_row("SELECT EXISTS (SELECT 1 FROM jobs)", [], |row| row.get(0)) == Ok(true) {
            process::abort();
        }
    })?;
    tokio::spawn(dispatch_loop(ctx.clone()));
    let mut events = ctx.events.subscribe();
    let asked = dispatcher.dispatch("scan.run", json!({})).await?;
    ended(&mut events, &asked["id"]).await?;
    Ok(())
}

#[test]
fn a_crash_between_the_read_and_the_save_keeps_no_half_scan_and_the_next_start_gets_every_job()
-> Outcome {
    if let Some(folder) = env::var_os(FOLDER) {
        return scan_and_die(Path::new(&folder));
    }
    let folder = TempDir::new()?;
    let test = "crash::a_crash_between_the_read_and_the_save_keeps_no_half_scan_and_the_next_start_gets_every_job";
    let child = child(test, folder.path())?;
    assert!(!child.status.success());
    assert_eq!(child.status.code(), ABORTED, "the child aborted");
    after_the_crash(folder)
}

fn child(test: &str, folder: &Path) -> Result<Output, Box<dyn Error>> {
    Ok(Command::new(env::current_exe()?)
        .args(["--exact", test])
        .env(FOLDER, folder)
        .output()?)
}

#[tokio::main(flavor = "current_thread")]
async fn after_the_crash(folder: TempDir) -> Outcome {
    let boards = boards();
    let server = boards.serve().await?;
    let app = App::on(folder, boards, server, NOW + DAY).await?;
    assert_eq!(app.followed().await?.len(), 1);
    assert_eq!(app.settled().await?, ["succeeded", "interrupted"]);
    let found_at = app.ctx.store.read(|db| {
        let mut kept = db.prepare("SELECT ingested_at FROM jobs")?;
        let kept = kept.query_map([], |row| row.get(0))?;
        Ok(kept.collect::<Result<Vec<i64>, _>>()?)
    });
    assert_eq!(
        found_at.await?,
        [NOW + DAY, NOW + DAY],
        "none is from the scan that died"
    );
    assert_eq!(app.titles(json!({})).await?, ["Engineer", "Designer"]);
    Ok(())
}

fn ten_pilots() -> Boards {
    let boards = Boards::default();
    let jobs: Vec<Value> = (1..=10)
        .map(|number| at(number, &format!("Pilot {number}"), "Pune, India"))
        .collect();
    boards.list(GREENHOUSE_API, &jobs);
    boards
}

#[tokio::main(flavor = "current_thread")]
async fn die_in_the_second_write(folder: &Path) -> Outcome {
    let server = ten_pilots().serve().await?;
    let (ctx, seam) = core(folder, server.network(), NOW)?;
    keep_boards(&ctx, &[]).await?;
    let dispatcher = Dispatcher::start(ACTIONS, || ctx.clone())?;
    for (action, input) in [
        ("sources.follow", json!({ "company": GREENHOUSE })),
        ("prefs.save", json!({ "titles": ["Pilot"] })),
        ("prefs.save", berlin()),
    ] {
        dispatcher.dispatch(action, input).await?;
    }
    each_job_takes(&ctx, Arc::new(seam), Duration::from_millis(20)).await?;
    ctx.store.before_commit(|db| {
        if db.query_row("SELECT count(*) > 3 FROM jobs", [], |row| row.get(0)) == Ok(true) {
            process::abort();
        }
    })?;
    tokio::spawn(dispatch_loop(ctx.clone()));
    let mut events = ctx.events.subscribe();
    let asked = dispatcher.dispatch("scan.run", json!({})).await?;
    ended(&mut events, &asked["id"]).await?;
    Ok(())
}

#[test]
fn r5_22_a_crash_between_2_writes_of_a_board_keeps_whole_jobs_and_the_next_scan_adds_the_rest()
-> Outcome {
    if let Some(folder) = env::var_os(FOLDER) {
        return die_in_the_second_write(Path::new(&folder));
    }
    let folder = TempDir::new()?;
    let test = "crash::r5_22_a_crash_between_2_writes_of_a_board_keeps_whole_jobs_and_the_next_scan_adds_the_rest";
    let child = child(test, folder.path())?;
    assert_eq!(child.status.code(), ABORTED, "the child aborted");
    after_the_second_write(folder)
}

/// The number of jobs that the scan at `found_at` added and that miss the wanted place, and of those that miss nothing.
async fn found_at(store: &Store, found_at: i64) -> Result<(i64, i64), StoreError> {
    let sql =
        "SELECT count(*) FILTER (WHERE misses = 'place'), count(*) FILTER (WHERE misses IS NULL)
        FROM jobs WHERE ingested_at = ?1";
    let count = move |db: &Connection| {
        Ok(db.query_row(sql, [found_at], |row| Ok((row.get(0)?, row.get(1)?)))?)
    };
    store.read(count).await
}

#[tokio::main(flavor = "current_thread")]
async fn after_the_second_write(folder: TempDir) -> Outcome {
    let store = Store::open(folder.path())?;
    assert_eq!(
        found_at(&store, NOW).await?,
        (3, 0),
        "the first write stays, and each of its jobs says what it misses"
    );
    store.close()?;
    let boards = ten_pilots();
    let server = boards.serve().await?;
    let app = App::on(folder, boards, server, NOW + DAY).await?;
    assert_eq!(app.settled().await?, ["succeeded", "interrupted"]);
    assert_eq!(found_at(&app.ctx.store, NOW).await?, (3, 0));
    assert_eq!(found_at(&app.ctx.store, NOW + DAY).await?, (7, 0));
    let left_out = app.titles(json!({ "tab": "left_out" })).await?;
    let left_out: BTreeSet<String> = left_out.into_iter().collect();
    assert_eq!(left_out.len(), 10, "each job is there 1 time: {left_out:?}");
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn turn_off_and_die(folder: &Path) -> Outcome {
    let (ctx, _seam) = core(folder, Network::default(), NOW)?;
    keep_boards(&ctx, &[REMOTIVE]).await?;
    let dispatcher = Dispatcher::start(ACTIONS, || ctx.clone())?;
    let off = json!({ "source": "remotive", "is_enabled": false });
    dispatcher.dispatch("sources.set_enabled", off).await?;
    process::abort()
}

#[test]
fn r5_40_a_board_stays_off_when_the_app_dies_before_the_next_scan() -> Outcome {
    if let Some(folder) = env::var_os(FOLDER) {
        return turn_off_and_die(Path::new(&folder));
    }
    let folder = TempDir::new()?;
    let test = "crash::r5_40_a_board_stays_off_when_the_app_dies_before_the_next_scan";
    let child = child(test, folder.path())?;
    assert!(!child.status.success());
    assert_eq!(child.status.code(), ABORTED, "the child aborted");
    after_the_switch(folder)
}

#[tokio::main(flavor = "current_thread")]
async fn after_the_switch(folder: TempDir) -> Outcome {
    let boards = Boards::default();
    let server = boards.serve().await?;
    let app = App::on(folder, boards, server, NOW + DAY).await?;
    assert_eq!(app.job_boards().await?, [remotive(false, 0, &Value::Null)]);
    app.scan().await?;
    assert_eq!(app.server.paths(), Vec::<String>::new());
    Ok(())
}
