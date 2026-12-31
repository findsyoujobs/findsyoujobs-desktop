use serde_json::{Value, json};

use super::{App, Outcome, asked_at, says, shown};

/// Whether the newest run of the form filler may send.
async fn sends(app: &App) -> Outcome<bool> {
    let newest = "SELECT sends FROM apply_runs ORDER BY rowid DESC LIMIT 1";
    let read =
        move |db: &findsyoujobs_store::Connection| Ok(db.query_row(newest, [], |row| row.get(0))?);
    Ok(app.ctx.store.read(read).await?)
}

/// This computer has no Chrome, so each run ends before it opens the posting.
#[tokio::test]
async fn r13_18_what_a_chat_at_no_sending_applies_to_may_not_be_sent() -> Outcome {
    let app = App::new().await?;
    let id = app.application("Data-engineer").await?;
    let press = json!({ "id": id });
    for (level, may_send) in [("no_sending", false), ("autopilot", true)] {
        let then = [says("Chrome is not here.")];
        let chat = asked_at(&app, level, "apply.start", press.clone(), &then).await?;
        assert_eq!(shown(&chat)[1].2, "browser_missing", "{level}: {chat}");
        assert_eq!(sends(&app).await?, may_send, "{level}");
    }
    app.call("apply.start", press.clone()).await?;
    app.until_idle().await?;
    assert!(sends(&app).await?, "the user's own press sends");
    let form = app.call("apply.get", press).await?;
    assert_eq!(form["runs"].as_array().map(Vec::len), Some(3));
    Ok(())
}

#[tokio::test]
async fn r13_18_casey_stops_and_names_the_level_when_the_run_stopped_before_submit() -> Outcome {
    let app = App::new().await?;
    let id = app.application("Data-engineer").await?;
    let stops = "CREATE TRIGGER at_the_last_button AFTER UPDATE ON operations
        WHEN new.kind = 'apply' AND new.state = 'failed' AND new.error_code <> 'no_sending'
        BEGIN UPDATE operations SET error_code = 'no_sending' WHERE id = new.id; END";
    app.ctx
        .store
        .write(|db| Ok(db.execute_batch(stops)?))
        .await?;
    let chat = asked_at(&app, "no_sending", "apply.start", json!({ "id": id }), &[]).await?;
    let ended: Vec<Value> = chat["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    assert_eq!(
        ended.last().ok_or("no message")?["error_code"],
        "no_sending"
    );
    assert_eq!(app.fake.requests().len(), 1, "the agent does not go on");
    Ok(())
}
