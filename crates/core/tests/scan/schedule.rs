//! The scan on a schedule (`coding-agent/specs/05-discovery.md`, R5.20): the app starts it by itself, on a
//! clock that the test moves.

use findsyoujobs_core::schedule::watch;
use findsyoujobs_store::onboarding;

use super::*;

const HOUR: i64 = 3_600_000;
const MINUTE: i64 = 60_000;

fn span(ms: i64) -> Duration {
    Duration::from_millis(ms.unsigned_abs())
}

fn one_job() -> Boards {
    let boards = Boards::default();
    let job = greenhouse_job(1, "Engineer", "Pune", "2026-12-20T00:00:00Z");
    boards.list(GREENHOUSE_API, &[job]);
    boards
}

impl App {
    /// The app of a user who finished onboarding and follows 1 board, with this choice of how often it scans.
    async fn scans_every(boards: Boards, every: &str) -> Result<Self, Box<dyn Error>> {
        let app = Self::open(boards).await?;
        app.follow(&[GREENHOUSE]).await?;
        let done = |db: &_| onboarding::set_step(db, "done");
        app.ctx.store.write(done).await?;
        app.every(every).await?;
        Ok(app)
    }

    async fn every(&self, every: &str) -> Outcome {
        let saved = self.call("prefs.save", json!({ "scan_every": every }));
        assert_eq!(saved.await?["scan_every"], every);
        Ok(())
    }

    fn watched(self) -> Self {
        tokio::spawn(watch(self.ctx.clone()));
        self
    }

    /// Starts the schedule and tells the core that the window drew.
    async fn shown(self) -> Result<Self, Box<dyn Error>> {
        let app = self.watched();
        app.call("app.ready", json!({})).await?;
        app.quiet().await?;
        Ok(app)
    }

    /// Gives the schedule time to do all it does at this moment of the test's clock.
    pub(super) async fn quiet(&self) -> Outcome {
        for _ in 0..50 {
            tokio::task::yield_now().await;
            self.ctx.store.write(|_| Ok(())).await?;
            self.ctx.store.read(|_| Ok(())).await?;
        }
        Ok(())
    }

    /// Passes `ms` with the app awake, then waits for the scan that it may start.
    async fn runs(&self, ms: i64) -> Outcome {
        self.seam.run(span(ms));
        self.quiet().await?;
        self.settled().await?;
        self.quiet().await
    }

    /// When each scan was asked for after `NOW`, and by whom, the newest first.
    async fn starts(&self) -> Result<Vec<(i64, String)>, Box<dyn Error>> {
        self.settled().await?;
        let list = self
            .call("operations.list", json!({ "kind": "scan" }))
            .await?;
        let scans = list["operations"].as_array().ok_or("no scans")?;
        let asked = scans.iter().filter_map(|scan| {
            let by = scan["requested_by"].as_str()?.to_owned();
            Some((scan["created_at"].as_i64()? - NOW, by))
        });
        Ok(asked.collect())
    }

    /// When the next scan is due after `NOW`, as the screen says it.
    async fn next(&self) -> Result<Option<i64>, Box<dyn Error>> {
        let sources = self.call("sources.list", json!({})).await?;
        Ok(sources["next_scan_at"].as_i64().map(|at| at - NOW))
    }
}

fn by(who: &str, at: i64) -> (i64, String) {
    (at, who.to_owned())
}

#[tokio::test]
async fn r5_20_a_new_app_scans_every_day() -> Outcome {
    let app = App::open(one_job()).await?;
    let prefs = app.call("prefs.get", json!({})).await?;
    assert_eq!(prefs["scan_every"], "day");
    let sources = app.call("sources.list", json!({})).await?;
    assert_eq!(sources["scan_every"], "day");
    Ok(())
}

#[tokio::test]
async fn r5_20_an_overdue_scan_starts_by_itself_once_and_only_after_the_window_drew() -> Outcome {
    let app = App::scans_every(one_job(), "day").await?;
    app.scan().await?;
    let app = app.restarted(NOW + 25 * HOUR).await?.watched();
    app.quiet().await?;
    assert_eq!(
        app.starts().await?,
        [by("user", 0)],
        "the window has not drawn"
    );

    app.call("app.ready", json!({})).await?;
    app.quiet().await?;
    let both = [by("schedule", 25 * HOUR), by("user", 0)];
    assert_eq!(app.starts().await?, both);
    assert_eq!(app.settled().await?, ["succeeded", "succeeded"]);

    app.call("app.ready", json!({})).await?;
    app.quiet().await?;
    assert_eq!(app.starts().await?, both);
    assert_eq!(app.next().await?, Some(49 * HOUR));
    Ok(())
}

#[tokio::test]
async fn r5_20_a_scan_that_is_not_due_at_the_start_waits_for_its_time() -> Outcome {
    let app = App::scans_every(one_job(), "day").await?;
    app.scan().await?;
    let app = app.restarted(NOW + HOUR).await?.shown().await?;
    assert_eq!(app.starts().await?, [by("user", 0)]);
    assert_eq!(app.next().await?, Some(DAY));

    app.runs(23 * HOUR - MINUTE).await?;
    assert_eq!(app.starts().await?, [by("user", 0)]);
    app.runs(MINUTE).await?;
    assert_eq!(app.starts().await?, [by("schedule", DAY), by("user", 0)]);
    app.runs(DAY).await?;
    let third = [by("schedule", 2 * DAY), by("schedule", DAY), by("user", 0)];
    assert_eq!(app.starts().await?, third);
    Ok(())
}

#[tokio::test]
async fn r5_20_a_user_who_never_scanned_gets_a_scan_at_the_start() -> Outcome {
    let app = App::scans_every(one_job(), "day").await?.shown().await?;
    assert_eq!(app.starts().await?, [by("schedule", 0)]);
    Ok(())
}

#[tokio::test]
async fn r5_20_another_interval_counts_from_the_last_scan_and_holds_at_once() -> Outcome {
    let app = App::scans_every(one_job(), "day").await?;
    app.scan().await?;
    let app = app.shown().await?;
    app.runs(2 * HOUR).await?;

    app.every("four_hours").await?;
    app.quiet().await?;
    assert_eq!(app.next().await?, Some(4 * HOUR));
    assert_eq!(app.starts().await?, [by("user", 0)]);
    app.runs(2 * HOUR).await?;
    assert_eq!(
        app.starts().await?,
        [by("schedule", 4 * HOUR), by("user", 0)]
    );

    app.runs(2 * HOUR).await?;
    app.every("hour").await?;
    app.quiet().await?;
    let asked = app.starts().await?;
    assert_eq!(asked[0], by("schedule", 6 * HOUR), "an hour passed already");
    assert_eq!(asked.len(), 3);
    assert_eq!(app.next().await?, Some(7 * HOUR));
    Ok(())
}

#[tokio::test]
async fn r5_20_a_scan_the_user_starts_moves_the_next_one() -> Outcome {
    let app = App::scans_every(one_job(), "day").await?;
    app.scan().await?;
    let app = app.shown().await?;
    app.runs(5 * HOUR).await?;
    app.scan().await?;
    app.runs(19 * HOUR).await?;
    assert_eq!(app.starts().await?, [by("user", 5 * HOUR), by("user", 0)]);
    app.runs(5 * HOUR).await?;
    assert_eq!(app.starts().await?[0], by("schedule", 29 * HOUR));
    Ok(())
}

#[tokio::test]
async fn r5_20_the_schedule_that_is_off_starts_nothing_until_it_is_on_again() -> Outcome {
    let app = App::scans_every(one_job(), "off").await?;
    app.scan().await?;
    let app = app.restarted(NOW + 2 * DAY).await?.shown().await?;
    app.runs(3 * DAY).await?;
    assert_eq!(app.starts().await?, [by("user", 0)]);
    assert_eq!(app.next().await?, None);

    app.every("day").await?;
    app.quiet().await?;
    assert_eq!(
        app.starts().await?,
        [by("schedule", 5 * DAY), by("user", 0)]
    );

    app.every("off").await?;
    app.quiet().await?;
    app.runs(3 * DAY).await?;
    assert_eq!(app.starts().await?.len(), 2);
    Ok(())
}

#[tokio::test]
async fn r5_20_on_app_open_scans_1_time_at_each_start_and_never_later() -> Outcome {
    let app = App::scans_every(one_job(), "off").await?.shown().await?;
    app.every("app_open").await?;
    app.quiet().await?;
    app.runs(3 * DAY).await?;
    assert_eq!(app.starts().await?, [], "the app was open already");

    let app = app.restarted(NOW + 3 * DAY).await?.shown().await?;
    assert_eq!(app.starts().await?, [by("schedule", 3 * DAY)]);
    assert_eq!(app.next().await?, None);
    app.runs(3 * DAY).await?;
    assert_eq!(app.starts().await?.len(), 1);

    let app = app.restarted(NOW + 6 * DAY + 1).await?.shown().await?;
    let both = [by("schedule", 6 * DAY + 1), by("schedule", 3 * DAY)];
    assert_eq!(app.starts().await?, both);
    Ok(())
}

#[tokio::test]
async fn r5_20_no_scan_starts_beside_a_scan_that_runs() -> Outcome {
    let boards = one_job();
    let bell = Arc::new(Notify::new());
    let none = json!({ "jobs": [] }).to_string();
    boards.set(GREENHOUSE_API, Page::After(bell.clone(), none));
    let app = App::scans_every(boards, "hour").await?;
    let mut events = app.ctx.events.subscribe();
    app.call("scan.run", json!({})).await?;
    app.heard(&mut events, "0/1/0").await?;
    let app = app.shown().await?;
    assert_eq!(app.next().await?, None, "a scan runs, so no time is sure");
    for _ in 0..3 {
        app.seam.run(span(HOUR));
        app.quiet().await?;
    }
    let list = app.call("operations.list", json!({ "kind": "scan" }));
    assert_eq!(list.await?["total"], 1);

    bell.notify_one();
    assert_eq!(app.starts().await?, [by("user", 0)]);
    assert_eq!(app.next().await?, Some(4 * HOUR));
    bell.notify_one();
    app.runs(HOUR).await?;
    assert_eq!(
        app.starts().await?,
        [by("schedule", 4 * HOUR), by("user", 0)]
    );
    Ok(())
}

#[tokio::test]
async fn r2_32_a_computer_that_slept_for_5_intervals_gets_1_scan() -> Outcome {
    let app = App::scans_every(one_job(), "hour").await?;
    app.scan().await?;
    let app = app.shown().await?;
    app.seam.sleep(span(5 * HOUR));
    app.quiet().await?;
    assert_eq!(
        app.starts().await?,
        [by("schedule", 5 * HOUR), by("user", 0)]
    );
    app.runs(HOUR - 1).await?;
    assert_eq!(app.starts().await?.len(), 2);
    app.runs(1).await?;
    assert_eq!(app.starts().await?[0], by("schedule", 6 * HOUR));
    Ok(())
}

#[tokio::test]
async fn r5_20_a_quit_in_a_scheduled_scan_gets_1_more_scan_and_not_2() -> Outcome {
    let boards = one_job();
    boards.set(GREENHOUSE_API, Page::Never);
    let app = App::scans_every(boards, "hour").await?;
    let mut events = app.ctx.events.subscribe();
    let app = app.shown().await?;
    app.heard(&mut events, "0/1/0").await?;

    app.boards.list(GREENHOUSE_API, &[]);
    let app = app.restarted(NOW + 5 * HOUR).await?.shown().await?;
    assert_eq!(app.settled().await?, ["succeeded", "interrupted"]);
    assert_eq!(
        app.starts().await?,
        [by("app", 5 * HOUR), by("schedule", 0)]
    );
    assert_eq!(app.next().await?, Some(6 * HOUR));
    app.runs(HOUR).await?;
    assert_eq!(app.starts().await?[0], by("schedule", 6 * HOUR));
    assert_eq!(app.starts().await?.len(), 3);
    Ok(())
}

#[tokio::test]
async fn r5_20_a_scheduled_scan_that_fails_says_why_and_the_next_one_is_still_due() -> Outcome {
    let boards = one_job();
    let app = App::scans_every(boards.clone(), "hour").await?;
    let store = "CREATE TRIGGER full BEFORE INSERT ON jobs BEGIN SELECT RAISE(FAIL, 'the disk is full'); END";
    let fill = app.ctx.store.write(move |db| Ok(db.execute_batch(store)?));
    fill.await?;
    let app = app.shown().await?;
    assert_eq!(app.settled().await?, ["failed"]);
    let list = app.call("operations.list", json!({ "kind": "scan" }));
    let failed = list.await?["operations"][0].clone();
    assert_eq!(failed["requested_by"], "schedule");
    assert_eq!(failed["error_code"], "store_failed");
    assert_eq!(app.next().await?, Some(HOUR));

    app.runs(HOUR - 1).await?;
    assert_eq!(app.starts().await?.len(), 1, "a failure starts no loop");
    let empty = |db: &Connection| Ok(db.execute_batch("DROP TRIGGER full")?);
    app.ctx.store.write(empty).await?;
    app.runs(1).await?;
    assert_eq!(app.settled().await?, ["succeeded", "failed"]);
    assert_eq!(app.starts().await?[0], by("schedule", HOUR));
    Ok(())
}

#[tokio::test]
async fn r5_20_a_scan_the_user_stops_counts_as_the_last_one() -> Outcome {
    let boards = one_job();
    boards.set(GREENHOUSE_API, Page::Never);
    let app = App::scans_every(boards, "hour").await?;
    let mut events = app.ctx.events.subscribe();
    let app = app.shown().await?;
    app.heard(&mut events, "0/1/0").await?;
    let list = app.call("operations.list", json!({ "kind": "scan" }));
    let id = list.await?["operations"][0]["id"].clone();
    app.call("operations.cancel", json!({ "id": id })).await?;
    app.settled().await?;
    app.quiet().await?;
    assert_eq!(app.settled().await?, ["cancelled"]);
    assert_eq!(app.next().await?, Some(HOUR));
    Ok(())
}

#[tokio::test]
async fn r2_45_a_clock_set_back_while_the_app_runs_holds_the_scan_1_interval_at_most() -> Outcome {
    let app = App::scans_every(one_job(), "hour").await?;
    app.scan().await?;
    let app = app.shown().await?;
    app.seam.move_wall(-30 * MINUTE);
    app.runs(HOUR - 1).await?;
    assert_eq!(app.starts().await?, [by("user", 0)]);
    app.runs(1).await?;
    assert_eq!(
        app.starts().await?,
        [by("schedule", 30 * MINUTE), by("user", 0)]
    );
    app.runs(HOUR).await?;
    assert_eq!(app.starts().await?[0], by("schedule", 90 * MINUTE));
    Ok(())
}

#[tokio::test]
async fn r2_45_a_start_after_the_clock_was_set_back_a_year_scans_1_time() -> Outcome {
    let app = App::scans_every(one_job(), "day").await?;
    app.scan().await?;
    let app = app.restarted(NOW - 365 * DAY).await?.shown().await?;
    let both = [by("schedule", -365 * DAY), by("user", 0)];
    assert_eq!(app.starts().await?, both);
    assert_eq!(app.next().await?, Some(-364 * DAY));
    let app = app.restarted(NOW - 365 * DAY + HOUR).await?.shown().await?;
    assert_eq!(app.starts().await?, both);
    Ok(())
}

#[tokio::test]
async fn r2_45_a_clock_that_steps_back_a_second_after_a_scan_starts_no_second_one() -> Outcome {
    let app = App::scans_every(one_job(), "day").await?;
    app.scan().await?;
    let app = app.restarted(NOW - 1_000).await?.shown().await?;
    assert_eq!(app.starts().await?, [by("user", 0)]);
    assert_eq!(app.next().await?, Some(DAY));
    Ok(())
}

#[tokio::test]
async fn r5_20_nothing_starts_by_itself_before_the_user_finished_onboarding() -> Outcome {
    for every in ["day", "app_open"] {
        let app = App::scans_every(one_job(), every).await?;
        let back = |db: &_| onboarding::set_step(db, "people");
        app.ctx.store.write(back).await?;
        let app = app.shown().await?;
        app.runs(3 * DAY).await?;
        assert_eq!(app.starts().await?, [], "{every}");
        assert_eq!(app.next().await?, None, "{every}");

        app.call("prefs.save", json!({ "titles": ["Engineer"] }))
            .await?;
        app.call("onboarding.complete", json!({ "step": "people" }))
            .await?;
        app.quiet().await?;
        assert_eq!(app.starts().await?, [by("user", 3 * DAY)], "{every}");
        app.runs(DAY).await?;
        let scans = if every == "day" { 2 } else { 1 };
        assert_eq!(app.starts().await?.len(), scans, "{every}");
    }
    Ok(())
}

#[tokio::test]
async fn r5_20_a_scheduled_scan_calls_no_model_and_scores_nothing() -> Outcome {
    let app = App::scans_every(one_job(), "day").await?.shown().await?;
    assert_eq!(app.settled().await?, ["succeeded"]);
    app.quiet().await?;
    assert_eq!(app.titles(json!({})).await?, ["Engineer"]);
    let all = app.call("operations.list", json!({})).await?;
    assert_eq!(all["total"], 1, "{all}");
    let calls = "SELECT count(*) FROM llm_calls";
    let count = move |db: &Connection| Ok(db.query_row(calls, [], |row| row.get::<_, i64>(0))?);
    assert_eq!(app.ctx.store.read(count).await?, 0);
    Ok(())
}

#[tokio::test]
async fn r5_20_the_list_says_what_the_last_scan_read_and_found() -> Outcome {
    let boards = one_job();
    boards.set(LEVER_API, Page::Status(500));
    let app = App::scans_every(boards, "off").await?;
    app.follow(&[LEVER]).await?;
    app.scan().await?;
    let last = app.call("sources.list", json!({})).await?["last_scan"].clone();
    assert_eq!((&last["read"], &last["new_jobs"]), (&json!(1), &json!(1)));
    app.scan().await?;
    let last = app.call("sources.list", json!({})).await?["last_scan"].clone();
    assert_eq!((&last["read"], &last["new_jobs"]), (&json!(1), &json!(0)));
    Ok(())
}

#[tokio::test]
async fn r5_20_an_interval_the_app_does_not_offer_is_refused() -> Outcome {
    let app = App::scans_every(one_job(), "hour").await?;
    for wrong in [json!("minute"), json!(6), json!(null)] {
        let saved = app.call("prefs.save", json!({ "scan_every": wrong }));
        let refused = saved.await.map_err(|error| error.code());
        assert_eq!(refused, Err(ErrorCode::InvalidInput), "{wrong}");
    }
    let prefs = app.call("prefs.get", json!({})).await?;
    assert_eq!(prefs["scan_every"], "hour");
    Ok(())
}

#[tokio::test]
async fn r5_20_a_store_that_does_not_answer_is_asked_again_an_hour_later() -> Outcome {
    let app = App::scans_every(one_job(), "day").await?;
    let away = "ALTER TABLE onboarding RENAME TO away";
    let away = app.ctx.store.write(move |db| Ok(db.execute_batch(away)?));
    away.await?;
    let app = app.shown().await?;
    let list = json!({ "kind": "scan" });
    assert_eq!(app.call("operations.list", list).await?["total"], 0);
    let back = "ALTER TABLE away RENAME TO onboarding";
    let back = app.ctx.store.write(move |db| Ok(db.execute_batch(back)?));
    back.await?;
    app.runs(HOUR - 1).await?;
    assert_eq!(app.starts().await?, []);
    app.runs(1).await?;
    assert_eq!(app.starts().await?, [by("schedule", HOUR)]);
    Ok(())
}
