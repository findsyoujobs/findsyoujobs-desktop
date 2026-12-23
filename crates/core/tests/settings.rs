mod common;

use std::error::Error;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use common::{context, start};
use findsyoujobs_core::dispatch::{ACTIONS, ActionSpec, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_store::{Store, StoreError};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::oneshot;

type Outcome = Result<(), Box<dyn Error>>;

const WAIT: Duration = Duration::from_secs(5);

fn row(operations: impl Into<Value>, logs: impl Into<Value>) -> Value {
    json!({
        "operations_retention_days": operations.into(),
        "log_retention_days": logs.into(),
    })
}

fn action(name: &str) -> Result<&'static ActionSpec, Box<dyn Error>> {
    let action = ACTIONS.iter().find(|action| action.name == name);
    Ok(action.ok_or("the action is not in the table")?)
}

#[tokio::test]
async fn r2_12_a_new_store_keeps_runs_90_days_and_step_logs_30_days() -> Outcome {
    let dispatcher = start(ACTIONS)?;
    assert_eq!(
        dispatcher.dispatch("settings.get", json!({})).await?,
        row(90, 30)
    );
    Ok(())
}

#[tokio::test]
async fn r2_12_an_update_changes_only_the_fields_it_names_and_returns_the_row() -> Outcome {
    let dispatcher = start(ACTIONS)?;
    for (patch, after) in [
        (json!({ "operations_retention_days": 365 }), row(365, 30)),
        (json!({ "log_retention_days": 7 }), row(365, 7)),
        (json!({}), row(365, 7)),
        (
            json!({ "operations_retention_days": null }),
            row(Value::Null, 7),
        ),
        (row(30, Value::Null), row(30, Value::Null)),
    ] {
        assert_eq!(
            dispatcher
                .dispatch("settings.update", patch.clone())
                .await?,
            after,
            "{patch}"
        );
        assert_eq!(
            dispatcher.dispatch("settings.get", json!({})).await?,
            after,
            "{patch}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r2_12_the_schema_offers_each_window_and_the_store_takes_each() -> Outcome {
    let dispatcher = start(ACTIONS)?;
    for (field, windows) in [
        (
            "operations_retention_days",
            [json!(30), json!(90), json!(365), Value::Null],
        ),
        (
            "log_retention_days",
            [json!(7), json!(30), json!(90), Value::Null],
        ),
    ] {
        for schema in [
            action("settings.update")?.input_schema,
            action("settings.update")?.output_schema,
            action("settings.get")?.output_schema,
        ] {
            let described = serde_json::to_value(schema())?["properties"][field].take();
            assert_eq!(described, json!({ "enum": windows }), "{field}");
        }
        for window in windows {
            let after = dispatcher
                .dispatch("settings.update", json!({ field: window }))
                .await?;
            assert_eq!(after[field], window, "{field}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn r2_12_a_window_nobody_offers_is_invalid_input_and_changes_nothing() -> Outcome {
    let dispatcher = start(ACTIONS)?;
    for refused in [
        json!({ "operations_retention_days": 7 }),
        json!({ "operations_retention_days": 0 }),
        json!({ "operations_retention_days": -30 }),
        json!({ "operations_retention_days": 30.5 }),
        json!({ "operations_retention_days": 65_626 }),
        json!({ "operations_retention_days": "30" }),
        json!({ "operations_retention_days": true }),
        json!({ "log_retention_days": 365 }),
        json!({ "log_retention_days": [7] }),
        json!({ "operations_retention_days": 30, "log_retention_days": 8 }),
        json!({ "operations_retention_days": 31, "log_retention_days": 7 }),
        json!({ "log_retention_days": 7, "screenshot_retention_days": 7 }),
    ] {
        assert_eq!(
            dispatcher
                .dispatch("settings.update", refused.clone())
                .await
                .map_err(|error| error.code()),
            Err(ErrorCode::InvalidInput),
            "{refused}"
        );
        assert_eq!(
            dispatcher.dispatch("settings.get", json!({})).await?,
            row(90, 30),
            "{refused}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r2_12_a_refused_window_names_its_field_and_the_windows_offered() -> Outcome {
    let refused = start(ACTIONS)?
        .dispatch("settings.update", json!({ "log_retention_days": 365 }))
        .await;
    assert_eq!(
        refused,
        Err(CoreError::new(
            ErrorCode::InvalidInput,
            "log_retention_days must be one of [7,30,90,null], not 365"
        ))
    );
    Ok(())
}

#[tokio::test]
async fn r2_12_2_updates_at_once_of_2_fields_both_hold() -> Outcome {
    let dispatcher = start(ACTIONS)?;
    for (operations, logs) in [(30, 7), (365, 90), (90, 30)] {
        let (first, second) = tokio::join!(
            dispatcher.dispatch(
                "settings.update",
                json!({ "operations_retention_days": operations })
            ),
            dispatcher.dispatch("settings.update", json!({ "log_retention_days": logs })),
        );
        first?;
        second?;
        assert_eq!(
            dispatcher.dispatch("settings.get", json!({})).await?,
            row(operations, logs)
        );
    }
    Ok(())
}

#[tokio::test]
async fn r2_12_an_update_holds_after_a_restart() -> Outcome {
    let folder = TempDir::new()?;
    for (input, after) in [
        (json!({ "log_retention_days": 90 }), row(90, 90)),
        (json!({}), row(90, 90)),
    ] {
        let store = Arc::new(Store::open(folder.path())?);
        let dispatcher = Dispatcher::start(ACTIONS, || Ctx::new(PathBuf::new(), store))?;
        assert_eq!(dispatcher.dispatch("settings.update", input).await?, after);
    }
    Ok(())
}

#[tokio::test]
async fn r2_1_settings_get_answers_while_a_write_is_open() -> Outcome {
    let (ctx, _folder) = context()?;
    let store = Arc::clone(&ctx.store);
    let dispatcher = Dispatcher::start(ACTIONS, || ctx)?;
    let (entered, inside) = oneshot::channel();
    let (release, released) = mpsc::channel();
    let write = store.write(move |_| {
        assert_eq!(entered.send(()), Ok(()));
        assert_eq!(released.recv_timeout(WAIT), Ok(()));
        Ok(())
    });
    let read = async {
        inside.await?;
        let answer = dispatcher.dispatch("settings.get", json!({})).await;
        release.send(())?;
        Ok::<_, Box<dyn Error>>(answer?)
    };
    let (wrote, answer) = tokio::join!(write, read);
    wrote?;
    assert_eq!(answer?, row(90, 30));
    Ok(())
}

#[tokio::test]
async fn r2_40_a_closed_store_answers_settings_with_store_panicked() -> Outcome {
    let (ctx, _folder) = context()?;
    let store = Arc::clone(&ctx.store);
    let dispatcher = Dispatcher::start(ACTIONS, || ctx)?;
    store.close()?;
    for name in ["settings.get", "settings.update"] {
        assert_eq!(
            dispatcher
                .dispatch(name, json!({}))
                .await
                .map_err(|error| error.code()),
            Err(ErrorCode::StorePanicked),
            "{name}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r2_1_each_store_failure_crosses_with_its_own_code_and_what_failed() -> Outcome {
    let path = PathBuf::new;
    let reason = String::new;
    let (ctx, _folder) = context()?;
    let sqlite = ctx.store.read(|db| Ok(db.execute_batch("SELECT nobody")?));
    let sqlite = sqlite.await.err().ok_or("the broken statement ran")?;
    for (failure, code) in [
        (
            StoreError::TooNew { found: 9, known: 4 },
            ErrorCode::DatabaseTooNew,
        ),
        (
            StoreError::Unreadable {
                path: path(),
                reason: reason(),
            },
            ErrorCode::DatabaseUnreadable,
        ),
        (
            StoreError::FolderUnwritable {
                path: path(),
                reason: reason(),
            },
            ErrorCode::DataFolderUnwritable,
        ),
        (
            StoreError::BackupFailed {
                needed_bytes: 1,
                reason: reason(),
            },
            ErrorCode::BackupFailed,
        ),
        (
            StoreError::MigrationFailed {
                version: 3,
                reason: reason(),
            },
            ErrorCode::MigrationFailed,
        ),
        (StoreError::Panicked(reason()), ErrorCode::StorePanicked),
        (sqlite, ErrorCode::StoreFailed),
    ] {
        let detail = failure.to_string();
        assert_eq!(CoreError::from(failure), CoreError::new(code, detail));
    }
    Ok(())
}
