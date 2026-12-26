use super::*;

pub const SURFACE: &str = "jobs.scan_again";

impl Lab {
    pub async fn retry(&self, id: &str) -> Result<Value, CoreError> {
        self.call("operations.retry", json!({ "id": id })).await
    }
}

#[tokio::test]
async fn r2_11_a_retry_is_a_new_row_that_asks_the_same_and_the_old_one_names_it() -> Outcome {
    let mut lab = Lab::open(&[("test.echo", "one")]).await?;
    lab.add_each_state("test.echo").await?;
    let old = lab.rows().await?;
    for state in ["failed", "cancelled", "interrupted"] {
        let answer = lab.retry(state).await?;
        let id = answer["id"].as_str().ok_or("no id")?;
        assert_eq!(answer, lab.get(id).await?);
        assert_eq!(lab.get(state).await?["retried_as"], json!(id));
        assert_eq!(lab.heard()?, [changed(id, "test.echo", "queued")]);
        let row = lab.rows().await?.pop().ok_or("no row")?;
        assert_eq!(
            row,
            json!({
                "id": id,
                "kind": "test.echo",
                "state": "queued",
                "requested_by": "user",
                "job_id": "job-1",
                "application_id": null,
                "contact_id": null,
                "batch_id": null,
                "parent_id": null,
                "retry_of": state,
                "input": "{\"depth\":3}",
                "result": null,
                "error_code": null,
                "error_detail": null,
                "created_at": START,
                "started_at": null,
                "finished_at": null,
                "finished_running_ms": null,
            })
        );
    }
    assert_eq!(lab.rows().await?[..old.len()], old);

    let _loop = lab.run_loop();
    lab.until(&["succeeded"], 5).await
}

#[tokio::test]
async fn r2_11_a_retry_keeps_the_whole_subject_and_whoever_asked() -> Outcome {
    let lab = Lab::open(&[("test.refuses", "one")]).await?;
    let subject = Subject {
        job_id: Some("job".into()),
        application_id: Some("application".into()),
        contact_id: Some("contact".into()),
    };
    let input = json!({ "guidance": "Résumé, not \"CV\"" });
    let runner = &lab.ctx.runner;
    let old = runner
        .submit("test.refuses", RequestedBy::User, subject, input)
        .await?;
    let _loop = lab.run_loop();
    lab.until(&["failed"], 1).await?;
    let new = runner.retry(&old, RequestedBy::Agent).await?;
    lab.until(&["failed"], 2).await?;
    let rows = lab.rows().await?;
    let retried = json!({ "id": new, "requested_by": "agent", "retry_of": old });
    assert_eq!(rows[1], with(rows[0].clone(), retried));
    Ok(())
}

#[tokio::test]
async fn r2_11_the_old_row_names_its_newest_retry_alone_and_in_the_list() -> Outcome {
    let lab = Lab::open(&[("test.echo", "one")]).await?;
    lab.add_each_state("test.echo").await?;
    lab.retry("failed").await?;
    let newest = lab.retry("failed").await?["id"].clone();
    let of_newest = lab.cancel(newest.as_str().ok_or("no id")?).await?;
    assert_eq!(of_newest["retried_as"], Value::Null);
    let third = lab.retry(of_newest["id"].as_str().ok_or("no id")?).await?;
    assert_eq!(lab.get("failed").await?["retried_as"], newest);
    let page = lab.call("operations.list", json!({})).await?;
    let named: BTreeMap<_, _> = page["operations"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|row| !row["retried_as"].is_null())
        .map(|row| (row["id"].to_string(), row["retried_as"].clone()))
        .collect();
    let expected = BTreeMap::from([
        (json!("failed").to_string(), newest.clone()),
        (newest.to_string(), third["id"].clone()),
    ]);
    assert_eq!(named, expected);
    Ok(())
}

#[tokio::test]
async fn r2_11_what_can_not_be_retried_is_refused_by_name_and_writes_no_row() -> Outcome {
    let mut lab = Lab::open(&[]).await?;
    lab.route("test.from_surface", "user", "one").await?;
    lab.route("test.gone", "user", "one").await?;
    lab.add_each_state("test.echo").await?;
    lab.sql(
        "INSERT INTO operations (id, kind, state, requested_by, created_at)
        SELECT 'the failed ' || value, value, 'failed', 'user', 0
        FROM json_each('[\"test.from_surface\", \"test.gone\", \"test.gate\"]')",
        [],
    )
    .await?;
    let before = lab.rows().await?;
    for (id, refusal, detail) in [
        (
            "queued",
            ErrorCode::NotRetryable,
            "operation queued is queued",
        ),
        (
            "running",
            ErrorCode::NotRetryable,
            "operation running is running",
        ),
        (
            "waiting",
            ErrorCode::NotRetryable,
            "operation waiting is waiting",
        ),
        (
            "unconfirmed",
            ErrorCode::NotRetryable,
            "operation unconfirmed is unconfirmed",
        ),
        (
            "succeeded",
            ErrorCode::NotRetryable,
            "operation succeeded is succeeded",
        ),
        (
            "the failed test.from_surface",
            ErrorCode::RetryFromSurface,
            SURFACE,
        ),
        ("the failed test.gone", ErrorCode::UnknownKind, "test.gone"),
        (
            "the failed test.gate",
            ErrorCode::NoLane,
            "the kind test.gate has no lane when user asks",
        ),
    ] {
        let refused = lab.retry(id).await.map(|row| row["id"].clone());
        assert_eq!(refused, Err(CoreError::new(refusal, detail)), "{id}");
    }
    assert_eq!(lab.rows().await?, before);
    assert_eq!(lab.heard()?, [] as [Value; 0]);
    Ok(())
}

#[tokio::test]
async fn r2_11_a_retry_of_a_row_with_a_broken_input_fails_and_writes_no_row() -> Outcome {
    let lab = Lab::open(&[("test.echo", "one")]).await?;
    lab.add_each_state("test.echo").await?;
    lab.sql("UPDATE operations SET input = '{\"depth\": '", [])
        .await?;
    let before = lab.rows().await?;
    let refused = lab.retry("interrupted").await;
    assert_eq!(code(refused), Some(ErrorCode::StoreFailed));
    assert_eq!(lab.rows().await?, before);
    Ok(())
}

#[tokio::test]
async fn r2_40_a_retry_that_panics_writes_no_row_and_leaves_the_old_one() -> Outcome {
    let mut lab = Lab::open(&[("test.echo", "one")]).await?;
    lab.add_each_state("test.echo").await?;
    let before = lab.rows().await?;
    lab.ctx.store.before_commit(|db| {
        let sql = "SELECT count(*) FROM operations WHERE retry_of IS NOT NULL";
        assert_eq!(db.query_row(sql, [], |row| row.get(0)), Ok(0));
    })?;
    let refused = lab.retry("failed").await;
    assert_eq!(code(refused), Some(ErrorCode::StorePanicked));
    assert_eq!(lab.rows().await?, before);
    assert_eq!(lab.heard()?, [] as [Value; 0]);
    Ok(())
}
