use std::future::ready;

use super::*;

/// Stops when it is told to, and returns a result that a cancelled run must not keep.
pub async fn stops(ctx: OpCtx) -> Result<Value, CoreError> {
    let probe = Probe::of(&ctx.core.data_dir);
    let _inside = probe.enter(&ctx.id);
    tokio::select! {
        () = ctx.cancel.cancelled() => {}
        passed = probe.pass() => passed?,
    }
    Ok(json!({ "pages": 2 }))
}

/// Is told to stop while it is polled, as a cancel from another thread can do, and stops in that poll.
pub async fn stops_in_1_poll(ctx: OpCtx) -> Result<Value, CoreError> {
    ctx.core.runner.cancel(&ctx.id).await?;
    Ok(json!({ "pages": 2 }))
}

pub async fn panics_when_cancelled(ctx: OpCtx) -> Result<Value, CoreError> {
    let probe = Probe::of(&ctx.core.data_dir);
    let _inside = probe.enter(&ctx.id);
    ctx.cancel.cancelled().await;
    Ok(panics(&json!("its cancel")))
}

impl Lab {
    pub async fn cancel(&self, id: &str) -> Result<Value, CoreError> {
        self.call("operations.cancel", json!({ "id": id })).await
    }

    pub fn inside(&self) -> usize {
        self.probe.runs.borrow().now
    }
}

#[tokio::test]
async fn r2_9_a_queued_operation_is_cancelled_at_once_and_never_runs() -> Outcome {
    let mut lab = Lab::open(&[("test.gate", "one")]).await?;
    let queued = lab.queue("test.gate", RequestedBy::User, 2).await?;
    lab.seam.run(Duration::from_secs(1));
    let answer = lab.cancel(&queued[0]).await?;
    assert_eq!(answer, lab.get(&queued[0]).await?);
    let rows = lab.rows().await?;
    let cancelled = json!({
        "state": "cancelled",
        "started_at": null,
        "finished_at": START + 1_000,
        "finished_running_ms": HELD + 1_000,
        "error_code": null,
    });
    assert_eq!(rows[0], with(rows[0].clone(), cancelled));
    assert_eq!(rows[1]["state"], json!("queued"));
    assert_eq!(
        lab.heard()?[2..],
        [changed(&queued[0], "test.gate", "cancelled")]
    );

    let _loop = lab.run_loop();
    lab.probe.gate.add_permits(2);
    lab.until(&["succeeded"], 1).await?;
    assert_eq!(lab.probe.started(), queued[1..]);
    Ok(())
}

#[tokio::test]
async fn r2_9_a_run_that_listens_is_cancelled_once_it_returns_and_frees_its_lane() -> Outcome {
    let mut lab = Lab::open(&[("test.stops", "one"), ("test.echo", "one")]).await?;
    let id = lab.submit("test.stops", RequestedBy::User).await?;
    lab.submit("test.echo", RequestedBy::User).await?;
    let _loop = lab.run_loop();
    lab.started(1).await?;
    lab.heard()?;
    let answer = lab.cancel(&id).await?;
    assert_eq!(answer["id"], json!(id));
    lab.until(&["succeeded"], 1).await?;
    let run = &lab.rows().await?[0];
    let cancelled = json!({
        "state": "cancelled",
        "started_at": START,
        "finished_at": START,
        "finished_running_ms": HELD,
        "result": null,
        "error_code": null,
        "error_detail": null,
    });
    assert_eq!(*run, with(run.clone(), cancelled));
    assert_eq!(lab.heard()?[0], changed(&id, "test.stops", "cancelled"));
    Ok(())
}

#[tokio::test]
async fn r2_9_a_run_that_ignores_its_cancel_is_dropped_after_2_s_and_not_before() -> Outcome {
    let mut lab = Lab::open(&[("test.gate", "one"), ("test.echo", "one")]).await?;
    let id = lab.submit("test.gate", RequestedBy::User).await?;
    lab.submit("test.echo", RequestedBy::User).await?;
    let _loop = lab.run_loop();
    lab.started(1).await?;
    lab.heard()?;
    lab.cancel(&id).await?;
    tokio::task::yield_now().await;
    lab.seam.run(Duration::from_millis(1_999));
    tokio::task::yield_now().await;
    assert_eq!(lab.inside(), 1);
    assert_eq!(lab.get(&id).await?["state"], json!("running"));

    lab.seam.run(Duration::from_millis(1));
    lab.until(&["succeeded"], 1).await?;
    assert_eq!(lab.inside(), 0);
    let run = &lab.rows().await?[0];
    let forced = json!({
        "state": "cancelled",
        "finished_at": START + 2_000,
        "result": null,
        "error_code": "cancel_forced",
    });
    assert_eq!(*run, with(run.clone(), forced));
    let forced = with(
        changed(&id, "test.gate", "cancelled"),
        json!({ "error_code": "cancel_forced" }),
    );
    assert_eq!(lab.heard()?[0], forced);
    Ok(())
}

#[tokio::test]
async fn r2_9_a_run_stops_at_its_cancel_while_a_long_write_holds_the_writer() -> Outcome {
    let lab = Lab::open(&[("test.stops", "one")]).await?;
    let id = lab.submit("test.stops", RequestedBy::User).await?;
    let _loop = lab.run_loop();
    lab.started(1).await?;
    let release = lab.hold_the_writer().await?;
    bounded(lab.cancel(&id)).await??;
    let mut runs = lab.probe.runs.subscribe();
    bounded(runs.wait_for(|runs| runs.now == 0)).await??;
    release.send(())?;
    lab.until(&["cancelled"], 1).await
}

#[tokio::test]
async fn r2_9_a_cancel_changes_only_what_has_not_ended_and_a_second_one_changes_nothing() -> Outcome
{
    let mut lab = Lab::open(&[]).await?;
    lab.add_each_state("test.echo").await?;
    let mut expected = lab.rows().await?;
    for (state, row) in STATES.into_iter().zip(&mut expected) {
        if ["queued", "waiting"].contains(&state) {
            let cancelled = json!({
                "state": "cancelled",
                "finished_at": START,
                "finished_running_ms": HELD,
            });
            *row = with(row.clone(), cancelled);
        }
        for _ in 0..2 {
            assert_eq!(lab.cancel(state).await?["state"], row["state"], "{state}");
        }
    }
    assert_eq!(lab.rows().await?, expected);
    assert_eq!(
        lab.heard()?,
        ["queued", "waiting"].map(|id| changed(id, "test.echo", "cancelled"))
    );
    Ok(())
}

#[tokio::test]
async fn r2_9_a_run_that_has_returned_keeps_its_own_end() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one")]).await?;
    let id = lab.submit("test.gate", RequestedBy::User).await?;
    let _loop = lab.run_loop();
    lab.started(1).await?;
    let release = lab.hold_the_writer().await?;
    lab.probe.gate.add_permits(1);
    let mut runs = lab.probe.runs.subscribe();
    bounded(runs.wait_for(|runs| runs.now == 0)).await??;
    bounded(lab.cancel(&id)).await??;
    release.send(())?;
    lab.until(&["succeeded"], 1).await?;
    let result = lab.column(&id, "result").await?;
    assert_eq!(result.as_deref(), Some("{\"passed\":true}"));
    Ok(())
}

#[tokio::test]
async fn r2_9_a_run_that_stops_in_the_poll_of_its_cancel_ends_cancelled() -> Outcome {
    let lab = Lab::open(&[("test.stops_in_1_poll", "one")]).await?;
    let id = lab
        .submit("test.stops_in_1_poll", RequestedBy::User)
        .await?;
    let _loop = lab.run_loop();
    lab.until(&["succeeded", "cancelled"], 1).await?;
    assert_eq!(lab.get(&id).await?["state"], json!("cancelled"));
    assert_eq!(lab.column(&id, "result").await?, None);
    Ok(())
}

#[tokio::test]
async fn r2_9_a_cancel_that_meets_the_claim_stops_the_run() -> Outcome {
    let lab = Lab::open(&[("test.stops", "one")]).await?;
    let id = lab.submit("test.stops", RequestedBy::User).await?;
    let release = lab.hold_the_writer().await?;
    let _loop = lab.run_loop();
    tokio::task::yield_now().await;
    let (answer, ()) = tokio::join!(lab.cancel(&id), async {
        tokio::task::yield_now().await;
        assert_eq!(release.send(()), Ok(()));
    });
    assert_eq!(answer?["started_at"], json!(START));
    lab.until(&["cancelled"], 1).await
}

impl Lab {
    async fn turn_with_work(&self, kind: &str) -> Result<[String; 2], Box<dyn Error>> {
        let turn = self.submit(kind, RequestedBy::User).await?;
        let work = self.submit(kind, RequestedBy::Agent).await?;
        let of_turn = (work.clone(), turn.clone());
        let sql = "UPDATE operations SET parent_id = ?2 WHERE id = ?1";
        let store = &self.ctx.store;
        store.write(move |db| Ok(db.execute(sql, of_turn)?)).await?;
        Ok([turn, work])
    }

    async fn goes_on(&self, count: usize) -> Outcome {
        let mut runs = self.probe.runs.subscribe();
        bounded(runs.wait_for(|runs| runs.now == count)).await??;
        Ok(())
    }

    /// Runs the loop up to the claim of `row`, and holds that claim before its commit until the returned
    /// sender drops.
    async fn hold_the_claim_of(&self, row: &str) -> Result<mpsc::Sender<()>, Box<dyn Error>> {
        let (claims, mut claiming) = watch::channel(false);
        let (release, released) = mpsc::channel::<()>();
        let row = row.to_owned();
        self.ctx.store.before_commit(move |db| {
            let state = ops::get(db, &row).map(|row| row.map(|row| row.state));
            assert!(state.is_ok(), "{state:?}");
            if matches!(state, Ok(Some(ops::State::Running))) {
                claims.send_replace(true);
                while released.recv().is_ok() {}
            }
        })?;
        self.run_loop();
        bounded(claiming.wait_for(|claiming| *claiming)).await??;
        Ok(release)
    }
}

#[tokio::test]
async fn r2_9_a_stop_of_a_turn_reaches_its_running_work_before_the_store_writes() -> Outcome {
    let lab = Lab::open(&[("test.stops", "two")]).await?;
    let [turn, _] = lab.turn_with_work("test.stops").await?;
    let _loop = lab.run_loop();
    lab.started(2).await?;
    let release = lab.hold_the_writer().await?;
    lab.ctx.runner.cancel(&turn).await?;
    lab.goes_on(0).await?;
    release.send(())?;
    lab.until(&["cancelled"], 2).await
}

#[tokio::test]
async fn r2_9_a_stop_ends_a_turn_and_the_work_that_it_queued_in_1_write() -> Outcome {
    let lab = Lab::open(&[("test.stops", "one")]).await?;
    let [turn, _] = lab.turn_with_work("test.stops").await?;
    let _loop = lab.run_loop();
    lab.started(1).await?;
    let (writes, stopped) = mpsc::channel();
    lab.ctx.store.before_commit(move |db| {
        let sql = "SELECT count(*) FROM operations WHERE state = 'cancelled'";
        let count: Result<u8, _> = db.query_row(sql, [], |row| row.get(0));
        assert!(writes.send(count).is_ok());
    })?;
    lab.cancel(&turn).await?;
    lab.until(&["cancelled"], 2).await?;
    assert_eq!(
        stopped.try_iter().find(|count| *count != Ok(0)),
        Some(Ok(2))
    );
    assert_eq!(lab.probe.started(), [turn]);
    Ok(())
}

#[tokio::test]
async fn r2_9_a_turn_that_the_runner_dropped_ends_with_the_work_that_it_queued() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one")]).await?;
    let [turn, work] = lab.turn_with_work("test.gate").await?;
    let _loop = lab.run_loop();
    lab.started(1).await?;
    lab.cancel(&turn).await?;
    tokio::task::yield_now().await;
    lab.seam.run(Duration::from_secs(2));
    lab.until(&["cancelled"], 2).await?;
    assert_eq!(lab.get(&turn).await?["error_code"], json!("cancel_forced"));
    assert_eq!(lab.get(&work).await?["error_code"], Value::Null);
    assert_eq!(lab.probe.started(), [turn]);
    Ok(())
}

#[tokio::test]
async fn r2_9_a_stop_of_a_turn_that_waits_reaches_its_running_work_before_the_store_writes()
-> Outcome {
    let lab = Lab::open(&[("test.stops", "two")]).await?;
    let [turn, _] = lab.turn_with_work("test.stops").await?;
    lab.sql(
        "INSERT INTO llm_holds (id, provider, reason, detail, until_at, wait_ms, created_at)
        VALUES ('lost', 'local', 'network', 'no route', ?1 + 3600000, 3600000, ?1)",
        ["1766448000000"],
    )
    .await?;
    let waits = turn.clone();
    let sql = "UPDATE operations SET state = 'waiting', hold_id = 'lost' WHERE id = ?1";
    let park = move |db: &Connection| Ok(db.execute(sql, [waits])?);
    lab.ctx.store.write(park).await?;
    let _loop = lab.run_loop();
    lab.started(1).await?;
    let release = lab.hold_the_writer().await?;
    let (told, stopped) = tokio::join!(lab.ctx.runner.cancel(&turn), async {
        let stopped = lab.goes_on(0).await;
        release.send(())?;
        stopped
    });
    told?;
    stopped?;
    lab.until(&["cancelled"], 2).await
}

async fn stopped_in_a_claim(stopped: usize, claimed: usize, runs: usize) -> Outcome {
    let lab = Lab::open(&[("test.stops", "two")]).await?;
    let both = lab.turn_with_work("test.stops").await?;
    let release = lab.hold_the_claim_of(&both[claimed]).await?;
    let (told, ()) = tokio::join!(lab.ctx.runner.cancel(&both[stopped]), async {
        tokio::task::yield_now().await;
        drop(release);
    });
    told?;
    lab.until(&["cancelled"], 2 - stopped as u64).await?;
    assert_eq!(lab.probe.started(), both[..runs]);
    Ok(())
}

const TURN: usize = 0;
const WORK: usize = 1;

#[tokio::test]
async fn r2_9_work_that_is_claimed_as_the_user_stops_it_does_not_begin() -> Outcome {
    stopped_in_a_claim(WORK, WORK, 1).await
}

#[tokio::test]
async fn r2_9_work_that_is_claimed_as_the_user_stops_its_turn_does_not_begin() -> Outcome {
    stopped_in_a_claim(TURN, WORK, 1).await
}

#[tokio::test]
async fn r2_9_a_turn_that_is_claimed_as_the_user_stops_it_ends_with_the_work_that_is_queued()
-> Outcome {
    stopped_in_a_claim(TURN, TURN, 0).await
}

#[tokio::test]
async fn r2_9_a_stop_of_a_kind_reaches_its_running_work_before_the_store_writes() -> Outcome {
    let lab = Lab::open(&[("test.stops", "two"), ("test.gate", "one")]).await?;
    lab.queue("test.stops", RequestedBy::User, 3).await?;
    lab.submit("test.gate", RequestedBy::User).await?;
    let _loop = lab.run_loop();
    lab.started(3).await?;
    let release = lab.hold_the_writer().await?;
    let (told, stopped) = tokio::join!(lab.ctx.runner.cancel_all("test.stops"), async {
        let stopped = lab.goes_on(1).await;
        release.send(())?;
        stopped
    });
    told?;
    stopped?;
    lab.until(&["cancelled"], 3).await?;
    lab.probe.gate.add_permits(1);
    lab.until(&["succeeded"], 1).await?;
    assert_eq!(lab.probe.started().len(), 3);
    Ok(())
}

#[tokio::test]
async fn r2_9_work_that_is_claimed_as_the_user_stops_its_kind_does_not_begin() -> Outcome {
    let lab = Lab::open(&[("test.stops", "two")]).await?;
    let queued = lab.queue("test.stops", RequestedBy::User, 3).await?;
    let release = lab.hold_the_claim_of(&queued[1]).await?;
    let (told, ()) = tokio::join!(lab.ctx.runner.cancel_all("test.stops"), async {
        tokio::task::yield_now().await;
        drop(release);
    });
    told?;
    lab.until(&["cancelled"], 3).await?;
    assert_eq!(lab.probe.started(), queued[..1]);
    Ok(())
}

#[tokio::test]
async fn r2_9_the_end_of_1_stop_of_a_kind_does_not_end_the_next_one() -> Outcome {
    let lab = Lab::open(&[("test.stops", "one")]).await?;
    let release = lab.hold_the_writer().await?;
    let stop = || {
        let runner = Arc::clone(&lab.ctx.runner);
        tokio::spawn(async move { runner.cancel_all("test.stops").await })
    };
    let first = stop();
    let runner = Arc::clone(&lab.ctx.runner);
    let queued = tokio::spawn(async move {
        let nothing = Subject::default();
        let user = RequestedBy::User;
        runner.submit("test.stops", user, nothing, json!({})).await
    });
    let _loop = lab.run_loop();
    tokio::task::yield_now().await;
    let second = stop();
    tokio::task::yield_now().await;
    release.send(())?;
    first.await??;
    queued.await??;
    second.await??;
    lab.until(&["cancelled"], 1).await?;
    assert_eq!(lab.probe.started(), [] as [String; 0]);
    Ok(())
}

#[tokio::test]
async fn r2_9_a_kind_that_the_user_stopped_runs_when_it_is_asked_again() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one")]).await?;
    lab.submit("test.gate", RequestedBy::User).await?;
    lab.ctx.runner.cancel_all("test.gate").await?;
    lab.submit("test.gate", RequestedBy::User).await?;
    lab.probe.gate.add_permits(1);
    let _loop = lab.run_loop();
    lab.until(&["succeeded"], 1).await
}

#[tokio::test(flavor = "multi_thread")]
async fn r2_9_200_cancels_that_race_the_claims_leave_nothing_running() -> Outcome {
    let lab = Lab::open(&[("test.stops", "two")]).await?;
    let queued = lab.queue("test.stops", RequestedBy::User, 200).await?;
    let _loop = lab.run_loop();
    lab.started(2).await?;
    let mut cancels = JoinSet::new();
    for id in queued {
        let runner = Arc::clone(&lab.ctx.runner);
        cancels.spawn(async move { runner.cancel(&id).await });
    }
    cancels
        .join_all()
        .await
        .into_iter()
        .collect::<Result<(), _>>()?;
    lab.until(&["cancelled"], 200).await?;
    let started = lab.probe.started();
    assert_eq!(started.iter().collect::<BTreeSet<_>>().len(), started.len());
    Ok(())
}

#[tokio::test]
async fn r2_40_a_run_that_panics_at_its_cancel_ends_failed() -> Outcome {
    let lab = Lab::open(&[("test.panics_when_cancelled", "one")]).await?;
    let id = lab
        .submit("test.panics_when_cancelled", RequestedBy::User)
        .await?;
    let _loop = lab.run_loop();
    lab.started(1).await?;
    lab.cancel(&id).await?;
    lab.until(&["failed"], 1).await?;
    assert_eq!(lab.get(&id).await?["error_code"], json!("run_panicked"));
    Ok(())
}

#[tokio::test]
async fn r2_40_a_cancel_that_the_store_refused_does_not_stop_a_later_run() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one")]).await?;
    let id = lab.submit("test.gate", RequestedBy::User).await?;
    lab.ctx.store.before_commit(|db| {
        let sql = "SELECT count(*) FROM operations WHERE state = 'cancelled'";
        assert_eq!(db.query_row(sql, [], |row| row.get(0)), Ok(0));
    })?;
    assert_eq!(code(lab.cancel(&id).await), Some(ErrorCode::StorePanicked));
    lab.probe.gate.add_permits(1);
    let _loop = lab.run_loop();
    lab.until(&["succeeded"], 1).await
}

#[tokio::test]
async fn r2_40_a_refused_cancel_whose_caller_left_does_not_stop_a_later_run() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one")]).await?;
    let id = lab.submit("test.gate", RequestedBy::User).await?;
    lab.ctx.store.before_commit(|db| {
        let sql = "SELECT count(*) FROM operations WHERE state = 'cancelled'";
        assert_eq!(db.query_row(sql, [], |row| row.get(0)), Ok(0));
    })?;
    let release = lab.hold_the_writer().await?;
    tokio::select! {
        biased;
        told = lab.ctx.runner.cancel(&id) => panic!("the store answered: {told:?}"),
        () = ready(()) => {}
    }
    release.send(())?;
    lab.probe.gate.add_permits(1);
    let _loop = lab.run_loop();
    lab.until(&["succeeded"], 1).await
}

#[tokio::test]
async fn r2_40_a_stop_of_a_kind_that_the_store_refused_does_not_stop_a_later_run() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one")]).await?;
    lab.submit("test.gate", RequestedBy::User).await?;
    lab.ctx.store.before_commit(|db| {
        let sql = "SELECT count(*) FROM operations WHERE state = 'cancelled'";
        assert_eq!(db.query_row(sql, [], |row| row.get(0)), Ok(0));
    })?;
    let refused = lab.ctx.runner.cancel_all("test.gate").await;
    assert_eq!(code(refused), Some(ErrorCode::StorePanicked));
    lab.probe.gate.add_permits(1);
    let _loop = lab.run_loop();
    lab.until(&["succeeded"], 1).await
}

#[tokio::test]
async fn r2_40_a_cancel_that_panics_leaves_its_row_queued_and_says_so() -> Outcome {
    let mut lab = Lab::open(&[("test.gate", "one")]).await?;
    let id = lab.submit("test.gate", RequestedBy::User).await?;
    let before = lab.rows().await?;
    lab.heard()?;
    lab.ctx.store.before_commit(|db| {
        let sql = "SELECT count(*) FROM operations WHERE state = 'cancelled'";
        assert_eq!(db.query_row(sql, [], |row| row.get(0)), Ok(0));
    })?;
    assert_eq!(code(lab.cancel(&id).await), Some(ErrorCode::StorePanicked));
    assert_eq!(lab.rows().await?, before);
    assert_eq!(lab.heard()?, [] as [Value; 0]);
    Ok(())
}
