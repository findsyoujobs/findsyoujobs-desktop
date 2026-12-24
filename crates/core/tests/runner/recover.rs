use super::*;

impl Lab {
    async fn state(&self, id: &str) -> Result<Value, CoreError> {
        Ok(self.get(id).await?["state"].clone())
    }
}

#[tokio::test]
async fn r2_10_a_start_interrupts_each_running_row_and_changes_no_other() -> Outcome {
    let mut lab = Lab::open(&[]).await?;
    lab.add_each_state("test.gate").await?;
    lab.sql(
        "INSERT INTO operations (id, kind, state, requested_by, created_at, started_at)
        VALUES ('gone', 'test.gone', 'running', 'app', 0, 1)",
        [],
    )
    .await?;
    lab.sql("UPDATE app_clock SET running_ms = 9000", [])
        .await?;
    let mut expected = lab.rows().await?;
    for row in &mut expected {
        if row["state"] == json!("running") {
            let interrupted = json!({
                "state": "interrupted",
                "finished_at": START + 60_000,
                "finished_running_ms": 9_000,
            });
            *row = with(row.clone(), interrupted);
        }
    }
    lab = lab.restarted(START + 60_000).await?;
    assert_eq!(lab.rows().await?, expected);
    assert_eq!(lab.ctx.store.read(ops::running_ms).await?, 9_000);

    let lab = lab.restarted(START + 120_000).await?;
    assert_eq!(lab.rows().await?, expected);
    Ok(())
}

#[tokio::test]
async fn r2_10_an_interrupted_operation_runs_again_only_as_its_retry() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one")]).await?;
    let old = lab.submit("test.gate", RequestedBy::Agent).await?;
    let looped = lab.run_loop();
    lab.started(1).await?;
    looped.abort();

    let lab = lab.restarted(START + 60_000).await?;
    let _loop = lab.run_loop();
    let new = lab.retry(&old).await?["id"].clone();
    lab.probe.gate.add_permits(2);
    lab.until(&["succeeded"], 1).await?;
    assert_eq!(json!(lab.probe.started()), json!([old, new]));
    assert_eq!(lab.state(&old).await?, json!("interrupted"));
    Ok(())
}

#[tokio::test]
async fn r2_40_a_recovery_that_panics_changes_no_row_and_the_next_start_recovers() -> Outcome {
    let lab = Lab::open(&[]).await?;
    lab.add_each_state("test.gate").await?;
    let before = lab.rows().await?;
    lab.ctx.store.before_commit(|db| {
        let sql = "SELECT count(*) FROM operations WHERE state = 'interrupted'";
        assert_eq!(db.query_row(sql, [], |row| row.get(0)), Ok(1));
    })?;
    let refused = lab.ctx.runner.recover().await;
    assert_eq!(code(refused), Some(ErrorCode::StorePanicked));
    assert_eq!(lab.rows().await?, before);

    let lab = lab.restarted(START).await?;
    assert_eq!(lab.state("running").await?, json!("interrupted"));
    Ok(())
}

#[tokio::test]
async fn r2_10_10_000_stuck_rows_are_interrupted_at_1_start_and_new_work_runs() -> Outcome {
    let lab = Lab::open(&[("test.echo", "one")]).await?;
    lab.sql(
        "WITH RECURSIVE stuck(number) AS
            (SELECT 1 UNION ALL SELECT number + 1 FROM stuck WHERE number < 10000)
        INSERT INTO operations (id, kind, state, requested_by, created_at, started_at)
        SELECT 'stuck ' || number, 'test.echo', 'running', 'app', 0, 1 FROM stuck",
        [],
    )
    .await?;
    let lab = lab.restarted(START).await?;
    assert_eq!(lab.total(&["interrupted"]).await?, 10_000);
    let _loop = lab.run_loop();
    lab.submit("test.echo", RequestedBy::User).await?;
    lab.until(&["succeeded"], 1).await?;
    assert_eq!(lab.total(&["interrupted"]).await?, 10_000);
    Ok(())
}

#[tokio::test]
async fn r2_10_a_second_app_on_the_same_data_starts_no_run_of_the_first_again() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one")]).await?;
    let id = lab.submit("test.gate", RequestedBy::User).await?;
    let _loop = lab.run_loop();
    lab.started(1).await?;

    let (second, _seam) = core(lab.folder.path(), START + 1, HELD)?;
    second.runner.recover().await?;
    let interrupted = lab.rows().await?;
    assert_eq!(interrupted[0]["state"], json!("interrupted"));
    let second_loop = tokio::spawn(dispatch_loop(second.clone()));
    let next = second
        .runner
        .submit(
            "test.gate",
            RequestedBy::User,
            Subject::default(),
            json!({}),
        )
        .await?;
    assert_eq!(lab.started(2).await?, [id.clone(), next.clone()]);

    let mut ended = second.events.subscribe();
    lab.probe.gate.add_permits(2);
    bounded(ended.recv()).await??;
    second_loop.abort();
    second.store.close()?;
    let last = lab.submit("test.gate", RequestedBy::User).await?;
    lab.probe.gate.add_permits(1);
    lab.until(&["succeeded"], 2).await?;
    assert_eq!(lab.rows().await?[0], interrupted[0]);
    assert_eq!(lab.probe.started(), [id, next, last]);
    Ok(())
}

#[tokio::test]
async fn r2_10_a_backup_taken_during_a_run_starts_with_that_run_interrupted() -> Outcome {
    let lab = Lab::open(&[("test.gate", "one")]).await?;
    let queued = lab.queue("test.gate", RequestedBy::User, 2).await?;
    let looped = lab.run_loop();
    lab.started(1).await?;
    let restored = TempDir::new()?;
    let backup = restored.path().join(FILE_NAME);
    let sql = format!(
        "COMMIT; VACUUM INTO '{}'; BEGIN IMMEDIATE;",
        backup.display()
    );
    lab.ctx
        .store
        .write(move |db| Ok(db.execute_batch(&sql)?))
        .await?;
    lab.probe.gate.add_permits(2);
    lab.until(&["succeeded"], 2).await?;
    looped.abort();

    let lab = Lab::on(restored, START + 60_000, HELD)?;
    lab.ctx.runner.recover().await?;
    assert_eq!(lab.state(&queued[0]).await?, json!("interrupted"));
    let _loop = lab.run_loop();
    lab.probe.gate.add_permits(2);
    lab.until(&["succeeded"], 1).await?;
    assert_eq!(lab.probe.started(), queued[1..]);
    Ok(())
}
