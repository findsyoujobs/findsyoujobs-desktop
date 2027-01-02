mod common;

use std::error::Error;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use common::{context, start};
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, ActionSpec, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_store::{Connection, MIGRATIONS, Store, StoreError};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::broadcast::error::TryRecvError;
use tokio::sync::oneshot;

type Outcome = Result<(), Box<dyn Error>>;

const WAIT: Duration = Duration::from_secs(30);

const LANGUAGES: [&str; 13] = [
    "en", "de", "es", "fr", "hi", "it", "ja", "nl", "pl", "pt", "ru", "zh", "ar",
];
const THEMES: [&str; 3] = ["light", "system", "dark"];

#[expect(
    clippy::disallowed_methods,
    reason = "the wait is on the event, and a broken read fails the test after `WAIT` instead of hanging it"
)]
fn arrived<T>(events: &mpsc::Receiver<T>) -> Result<T, mpsc::RecvTimeoutError> {
    events.recv_timeout(WAIT)
}

fn row(operations: impl Into<Value>, logs: impl Into<Value>) -> Value {
    json!({
        "language": "en",
        "theme": "system",
        "country": null,
        "operations_retention_days": operations.into(),
        "log_retention_days": logs.into(),
        "scoring_cap": 4,
        "spend_limit_month_usd": 25.0,
        "spend_limit_day_usd": 3.0,
        "extra_usage_allowed": false,
        "autopilot_apply": false,
        "autopilot_min_score": 75,
        "stops_before_submit": false,
    })
}

fn arabic_and_dark() -> Value {
    json!({
        "language": "ar",
        "theme": "dark",
        "country": "AE",
        "operations_retention_days": 365,
        "log_retention_days": 7,
        "scoring_cap": 4,
        "spend_limit_month_usd": 25.0,
        "spend_limit_day_usd": 3.0,
        "extra_usage_allowed": false,
        "autopilot_apply": false,
        "autopilot_min_score": 75,
        "stops_before_submit": false,
    })
}

fn open(folder: &TempDir) -> Result<(Arc<Store>, Dispatcher), Box<dyn Error>> {
    let store = Arc::new(Store::open(folder.path())?);
    let ctx = Ctx::new(
        PathBuf::new(),
        Arc::clone(&store),
        Arc::new(Clock::start(0)),
    )?;
    Ok((store, Dispatcher::start(ACTIONS, || ctx)?))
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
        (
            json!({
                "language": "en",
                "theme": "system",
                "operations_retention_days": 30,
                "log_retention_days": null,
            }),
            row(30, Value::Null),
        ),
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
async fn r1_16_a_kept_change_tells_the_window_and_a_refused_one_does_not() -> Outcome {
    let dispatcher = start(ACTIONS)?;
    let mut events = dispatcher.subscribe();
    let sepia = dispatcher
        .dispatch("settings.update", json!({ "theme": "sepia" }))
        .await;
    assert!(sepia.is_err());
    dispatcher.dispatch("settings.get", json!({})).await?;
    assert!(matches!(events.try_recv(), Err(TryRecvError::Empty)));
    dispatcher
        .dispatch("settings.update", json!({ "theme": "dark" }))
        .await?;
    assert_eq!(
        json!(events.try_recv()?),
        json!({ "type": "settings.changed" })
    );
    assert!(matches!(events.try_recv(), Err(TryRecvError::Empty)));
    Ok(())
}

#[tokio::test]
async fn r2_12_an_update_holds_after_a_restart() -> Outcome {
    let folder = TempDir::new()?;
    for (input, after) in [
        (json!({ "log_retention_days": 90 }), row(90, 90)),
        (json!({}), row(90, 90)),
    ] {
        let (_store, dispatcher) = open(&folder)?;
        assert_eq!(dispatcher.dispatch("settings.update", input).await?, after);
    }
    Ok(())
}

#[tokio::test]
async fn r1_16_every_language_with_every_theme_is_kept_and_no_other_setting_moves() -> Outcome {
    let dispatcher = start(ACTIONS)?;
    dispatcher
        .dispatch("settings.update", arabic_and_dark())
        .await?;
    let mut wanted = arabic_and_dark();
    for language in LANGUAGES {
        for theme in THEMES {
            for (field, pick) in [("language", language), ("theme", theme)] {
                wanted[field] = pick.into();
                assert_eq!(
                    dispatcher
                        .dispatch("settings.update", json!({ field: pick }))
                        .await?,
                    wanted
                );
            }
            assert_eq!(
                dispatcher.dispatch("settings.get", json!({})).await?,
                wanted
            );
        }
    }
    Ok(())
}

#[test]
fn r1_16_the_contract_offers_these_13_languages_and_3_themes_in_the_pickers_order() -> Outcome {
    for schema in [
        action("settings.update")?.input_schema,
        action("settings.update")?.output_schema,
        action("settings.get")?.output_schema,
    ] {
        let schema = serde_json::to_value(schema())?;
        for (field, name, words) in [
            ("language", "Language", json!(LANGUAGES)),
            ("theme", "Theme", json!(THEMES)),
        ] {
            assert_eq!(
                schema["properties"][field],
                json!({ "$ref": format!("#/$defs/{name}") })
            );
            assert_eq!(schema["$defs"][name]["enum"], words);
        }
    }
    Ok(())
}

#[tokio::test]
async fn r1_16_a_theme_and_a_language_are_read_back_after_the_store_closed_and_reopened() -> Outcome
{
    let folder = TempDir::new()?;
    let (store, dispatcher) = open(&folder)?;
    dispatcher
        .dispatch("settings.update", arabic_and_dark())
        .await?;
    store.close()?;

    let (_store, dispatcher) = open(&folder)?;
    assert_eq!(
        dispatcher.dispatch("settings.get", json!({})).await?,
        arabic_and_dark()
    );
    Ok(())
}

#[tokio::test]
async fn r1_16_an_unknown_language_or_theme_is_invalid_input_and_the_stored_row_stays() -> Outcome {
    let folder = TempDir::new()?;
    let (store, dispatcher) = open(&folder)?;
    dispatcher
        .dispatch("settings.update", arabic_and_dark())
        .await?;
    for refused in [
        json!({ "language": "xx" }),
        json!({ "language": "DE" }),
        json!({ "language": "" }),
        json!({ "language": null }),
        json!({ "language": 1 }),
        json!({ "theme": "sepia" }),
        json!({ "theme": null }),
        json!({ "language": "xx", "theme": "light" }),
        json!({ "language": "de", "theme": "sepia" }),
        json!({ "theme": "light", "log_retention_days": 8 }),
        json!({ "theme": "light", "country": "ZZ" }),
        json!({ "country": "in" }),
        json!({ "country": "" }),
        json!({ "country": null }),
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
            arabic_and_dark(),
            "{refused}"
        );
    }
    store.close()?;
    let (_store, dispatcher) = open(&folder)?;
    assert_eq!(
        dispatcher.dispatch("settings.get", json!({})).await?,
        arabic_and_dark()
    );
    Ok(())
}

#[tokio::test]
async fn r11_22_an_update_turns_autopilot_off_because_the_candidate_has_not_answered_yet() -> Outcome
{
    let folder = TempDir::new()?;
    let mut versions = MIGRATIONS.iter();
    let tick = versions.position(|version| version.contains("autopilot_min_score"));
    let old = Store::open_with(folder.path(), &MIGRATIONS[..tick.ok_or("no tick")?])?;
    let switch = |db: &Connection| {
        let read = "SELECT autopilot_apply FROM settings";
        Ok(db.query_row(read, [], |row| row.get::<_, bool>(0))?)
    };
    assert!(old.read(switch).await?, "the last version left it on");
    old.close()?;

    let (store, dispatcher) = open(&folder)?;
    let settings = dispatcher.dispatch("settings.get", json!({})).await?;
    assert_eq!(settings["autopilot_apply"], false);
    let yes = json!({ "autopilot_apply": true });
    dispatcher.dispatch("settings.update", yes).await?;
    store.close()?;
    let (_store, dispatcher) = open(&folder)?;
    let settings = dispatcher.dispatch("settings.get", json!({})).await?;
    assert_eq!(settings["autopilot_apply"], true, "the answer stays");
    Ok(())
}

#[tokio::test]
async fn r1_16_a_database_from_before_the_theme_and_the_language_opens_in_english_and_system()
-> Outcome {
    let folder = TempDir::new()?;
    let old = Store::open_with(folder.path(), &MIGRATIONS[..1])?;
    old.write(|db| {
        Ok(db.execute_batch(
            "UPDATE settings SET operations_retention_days = 365, log_retention_days = NULL",
        )?)
    })
    .await?;
    old.close()?;

    let (_store, dispatcher) = open(&folder)?;
    assert_eq!(
        dispatcher.dispatch("settings.get", json!({})).await?,
        row(365, Value::Null)
    );
    Ok(())
}

#[tokio::test]
async fn r1_16_a_stored_word_the_app_does_not_know_is_store_failed_until_a_pick_replaces_it()
-> Outcome {
    for (field, stored, other, pick) in [
        (
            "language",
            "xx",
            json!({ "theme": "dark" }),
            json!({ "language": "ar" }),
        ),
        (
            "theme",
            "sepia",
            json!({ "language": "ar" }),
            json!({ "theme": "dark" }),
        ),
    ] {
        let folder = TempDir::new()?;
        let (store, dispatcher) = open(&folder)?;
        store
            .write(move |db| {
                Ok(db.execute_batch(&format!(
                    "PRAGMA ignore_check_constraints = ON;
                    UPDATE settings SET {field} = '{stored}';
                    PRAGMA ignore_check_constraints = OFF;"
                ))?)
            })
            .await?;

        let read = dispatcher.dispatch("settings.get", json!({})).await;
        let error = read.err().ok_or("the unknown word was read")?;
        assert_eq!(error.code(), ErrorCode::StoreFailed);
        let named = format!("the stored {field} is broken: unknown variant `{stored}`");
        assert!(error.detail().starts_with(&named), "{error}");

        assert_eq!(
            dispatcher
                .dispatch("settings.update", other)
                .await
                .map_err(|error| error.code()),
            Err(ErrorCode::StoreFailed)
        );
        assert_eq!(
            dispatcher.dispatch("settings.get", json!({})).await,
            Err(error)
        );

        let mut healed = row(90, 30);
        healed[field] = pick[field].clone();
        assert_eq!(dispatcher.dispatch("settings.update", pick).await?, healed);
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
        assert_eq!(arrived(&released), Ok(()));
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

#[tokio::test]
async fn r11_46_the_stop_before_submit_reads_back_as_it_was_set_and_holds_after_a_restart()
-> Outcome {
    let folder = TempDir::new()?;
    let (store, dispatcher) = open(&folder)?;
    let stops = json!({ "stops_before_submit": true });
    dispatcher.dispatch("settings.update", stops).await?;
    dispatcher
        .dispatch("settings.update", json!({ "theme": "dark" }))
        .await?;
    store.close()?;
    let (_store, dispatcher) = open(&folder)?;
    let told = dispatcher.dispatch("settings.get", json!({})).await?;
    assert_eq!(told["stops_before_submit"], true);
    for wrong in [json!("true"), json!(1), Value::Null] {
        let refused = dispatcher
            .dispatch(
                "settings.update",
                json!({ "stops_before_submit": wrong.clone() }),
            )
            .await;
        let code = refused.err().map(|error| error.code());
        assert_eq!(code, Some(ErrorCode::InvalidInput), "{wrong}");
    }
    let told = dispatcher.dispatch("settings.get", json!({})).await?;
    assert_eq!(told["stops_before_submit"], true);
    Ok(())
}
