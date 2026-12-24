//! Each test here starts the test binary again as a child that runs the app, waits until the child
//! stops itself at a named moment, and kills it there with SIGKILL. The next app starts on what the
//! child left on the disk. `acts` in the data folder gets 1 line each time a run does its work, as
//! an effect outside the database would.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::{env, fs, io, process};

use super::*;

const MOMENT: &str = "FINDSYOUJOBS_KILL_TEST_MOMENT";
const FOLDER: &str = "FINDSYOUJOBS_KILL_TEST_FOLDER";
const STOPPED: &str = "the app stopped";
const ACTS: &str = "acts";

/// Stops the child here, when the test kills it at `moment`.
fn at(moment: &str) {
    if env::var(MOMENT).as_deref() == Ok(moment) {
        println!("\n{STOPPED}");
        let killed_first = io::stdin().read_line(&mut String::new());
        eprintln!("the test left its child alone: {killed_first:?}");
        process::exit(1);
    }
}

pub async fn acts(ctx: OpCtx) -> Result<Value, CoreError> {
    let failed = |error: io::Error| CoreError::new(ErrorCode::ActionPanicked, error.to_string());
    at("before the act");
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(ctx.core.data_dir.join(ACTS))
        .and_then(|mut acts| writeln!(acts, "{}", ctx.id))
        .map_err(failed)?;
    at("after the act");
    Ok(Value::Null)
}

/// The app of a child: it recovers, runs its queue, and submits `operations` of `test.acts`.
#[tokio::main(flavor = "current_thread")]
async fn app(folder: &Path, operations: usize) -> Outcome {
    let (ctx, _seam) = core(folder, START, HELD)?;
    ctx.store.before_commit(|db| {
        for (moment, state) in [
            ("before the submit commits", "queued"),
            ("before the claim commits", "running"),
            ("before the end commits", "succeeded"),
            ("before the recovery commits", "interrupted"),
        ] {
            let sql = "SELECT EXISTS (SELECT 1 FROM operations WHERE state = ?1)";
            if db.query_row(sql, [state], |row| row.get(0)) == Ok(true) {
                at(moment);
            }
        }
    })?;
    ctx.runner.recover().await?;
    at("after the recovery");
    let mut events = ctx.events.subscribe();
    tokio::spawn(dispatch_loop(ctx.clone()));
    let items = vec![(Subject::default(), json!({})); operations];
    let runner = &ctx.runner;
    runner
        .submit_many("test.acts", RequestedBy::User, items)
        .await?;
    loop {
        if let Event::OperationChanged {
            state: ops::State::Succeeded,
            ..
        } = bounded(events.recv()).await??
        {
            at("after the end");
        }
    }
}

/// The folder of the child that this process is, if it is one.
fn child() -> Option<PathBuf> {
    env::var_os(FOLDER).map(PathBuf::from)
}

impl Lab {
    /// Ends this app, runs the next one in a child that `test` starts, kills the child at `moment`,
    /// and opens the store on what it left.
    fn killed(self, test: &str, moment: &str) -> Result<Self, Box<dyn Error>> {
        self.ctx.store.close()?;
        let mut app = Command::new(env::current_exe()?)
            .args(["--exact", test, "--nocapture"])
            .env(FOLDER, self.folder.path())
            .env(MOMENT, moment)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let open_until_it_is_dead = app.stdin.take();
        let mut said = BufReader::new(app.stdout.take().ok_or("the child has no stdout")?).lines();
        let stopped = said.find(|line| !matches!(line, Ok(line) if line != STOPPED));
        app.kill()?;
        let status = app.wait()?;
        drop(open_until_it_is_dead);
        stopped.ok_or_else(|| format!("the child ended before {moment:?}: {status}"))??;
        #[cfg(unix)]
        assert_eq!(
            std::os::unix::process::ExitStatusExt::signal(&status),
            Some(9),
            "{moment}: {status}"
        );
        Self::on(self.folder, START + 60_000, HELD)
    }

    async fn states(&self) -> Result<Vec<Value>, Box<dyn Error>> {
        let rows = self.rows().await?.into_iter();
        Ok(rows.map(|row| row["state"].clone()).collect())
    }

    /// The operations that did their work, once for each time.
    async fn acts(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let acts = self.folder.path().join(ACTS);
        if !acts.exists() {
            return Ok(Vec::new());
        }
        let acts = fs::read_to_string(acts)?;
        Ok(acts.lines().map(str::to_owned).collect())
    }
}

#[test]
fn r2_10_a_kill_between_any_2_steps_leaves_a_row_that_acts_at_most_once() -> Outcome {
    if let Some(folder) = child() {
        return app(&folder, 1);
    }
    a_kill_between_any_2_steps()
}

#[tokio::main(flavor = "current_thread")]
async fn a_kill_between_any_2_steps() -> Outcome {
    let test = "kill::r2_10_a_kill_between_any_2_steps_leaves_a_row_that_acts_at_most_once";
    let nothing: &[&str] = &[];
    for (moment, left, ended, acts) in [
        ("before the submit commits", nothing, nothing, 0),
        ("before the claim commits", &["queued"], &["succeeded"], 1),
        ("before the act", &["running"], &["interrupted"], 0),
        ("after the act", &["running"], &["interrupted"], 1),
        ("before the end commits", &["running"], &["interrupted"], 1),
        ("after the end", &["succeeded"], &["succeeded"], 1),
    ] {
        let lab = Lab::open(&[("test.acts", "one"), ("test.echo", "one")]).await?;
        let lab = lab.killed(test, moment)?;
        assert_eq!(json!(lab.states().await?), json!(left), "{moment}");
        lab.ctx.runner.recover().await?;
        let _loop = lab.run_loop();
        lab.submit("test.echo", RequestedBy::App).await?;
        lab.until(&["queued", "running"], 0).await?;
        let mut states = lab.states().await?;
        assert_eq!(states.pop(), Some(json!("succeeded")), "{moment}");
        assert_eq!(json!(states), json!(ended), "{moment}");
        assert_eq!(lab.acts().await?.len(), acts, "{moment}");
    }
    Ok(())
}

#[test]
fn r2_10_a_kill_with_1_running_and_2_queued_interrupts_1_and_runs_2() -> Outcome {
    if let Some(folder) = child() {
        return app(&folder, 3);
    }
    a_kill_with_1_running_and_2_queued()
}

#[tokio::main(flavor = "current_thread")]
async fn a_kill_with_1_running_and_2_queued() -> Outcome {
    let test = "kill::r2_10_a_kill_with_1_running_and_2_queued_interrupts_1_and_runs_2";
    let lab = Lab::open(&[("test.acts", "one")]).await?;
    let lab = lab.killed(test, "after the act")?;
    assert_eq!(
        json!(lab.states().await?),
        json!(["running", "queued", "queued"])
    );
    lab.ctx.runner.recover().await?;
    let _loop = lab.run_loop();
    lab.until(&["succeeded"], 2).await?;
    let rows = lab.rows().await?;
    assert_eq!(
        json!(lab.states().await?),
        json!(["interrupted", "succeeded", "succeeded"])
    );
    let ids: Vec<_> = rows.iter().map(|row| row["id"].clone()).collect();
    assert_eq!(json!(lab.acts().await?), json!(ids));
    Ok(())
}

#[test]
fn r2_10_a_kill_during_the_recovery_and_after_it_leaves_1_interrupted_row() -> Outcome {
    if let Some(folder) = child() {
        return app(&folder, 0);
    }
    a_kill_during_the_recovery()
}

#[tokio::main(flavor = "current_thread")]
async fn a_kill_during_the_recovery() -> Outcome {
    let test = "kill::r2_10_a_kill_during_the_recovery_and_after_it_leaves_1_interrupted_row";
    for (moment, left, finished_at) in [
        ("before the recovery commits", "running", START + 60_000),
        ("after the recovery", "interrupted", START),
    ] {
        let lab = Lab::open(&[("test.acts", "one")]).await?;
        lab.sql(
            "INSERT INTO operations (id, kind, state, requested_by, created_at, started_at)
            VALUES ('cut', 'test.acts', 'running', 'user', 0, 1)",
            [],
        )
        .await?;
        let lab = lab.killed(test, moment)?;
        assert_eq!(lab.get("cut").await?["state"], json!(left), "{moment}");
        lab.ctx.runner.recover().await?;
        let _loop = lab.run_loop();
        lab.submit("test.acts", RequestedBy::App).await?;
        lab.until(&["succeeded"], 1).await?;
        let cut = lab.get("cut").await?;
        let interrupted = json!({ "state": "interrupted", "finished_at": finished_at });
        assert_eq!(cut, with(cut.clone(), interrupted), "{moment}");
        assert_eq!(lab.acts().await?.len(), 1, "{moment}");
    }
    Ok(())
}
