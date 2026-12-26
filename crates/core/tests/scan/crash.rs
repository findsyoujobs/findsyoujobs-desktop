//! The app dies between the read of a board and the save of its jobs. The test starts itself again
//! as a child that scans, and the child aborts inside the transaction that keeps the first jobs.

use std::process::Command;
use std::{env, process};

use super::*;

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
    let child = Command::new(env::current_exe()?)
        .args(["--exact", test])
        .env(FOLDER, folder.path())
        .output()?;
    assert!(!child.status.success());
    assert_eq!(child.status.code(), ABORTED, "the child aborted");
    after_the_crash(folder)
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
