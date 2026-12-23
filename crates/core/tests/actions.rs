use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use findsyoujobs_core::dispatch::{ACTIONS, Cost, Ctx, Dispatcher, NoAutonomyRule, Reversibility};
use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::identity;
use serde_json::{Value, json};

fn dispatcher() -> Result<Dispatcher, NoAutonomyRule> {
    Dispatcher::start(ACTIONS, || Ctx::new(PathBuf::from("data-dir-under-test")))
}

fn keys(object: Option<&Value>) -> BTreeSet<String> {
    object
        .and_then(Value::as_object)
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default()
}

fn names(list: Option<&Value>) -> BTreeSet<String> {
    list.and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn first_frame(ready: &Value) -> u128 {
    ready
        .get("first_frame_epoch_ms")
        .and_then(Value::as_u64)
        .map(u128::from)
        .unwrap_or_default()
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis())
        .unwrap_or_default()
}

#[test]
fn r1_3_step_1_ships_app_info_and_app_ready_free_and_read_only() {
    let rows: Vec<_> = ACTIONS
        .iter()
        .map(|action| {
            (
                action.name,
                action.cost,
                action.reversibility,
                action.autonomy.is_none(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("app.info", Cost::Free, Reversibility::Read, true),
            ("app.ready", Cost::Free, Reversibility::Read, true),
        ]
    );
}

#[test]
fn r1_3_every_action_has_a_description() {
    for action in ACTIONS {
        assert!(!action.description.trim().is_empty(), "{}", action.name);
    }
}

#[test]
fn r1_3_names_are_unique_and_sorted() {
    assert!(
        ACTIONS.windows(2).all(|pair| pair[0].name < pair[1].name),
        "{:?}",
        ACTIONS.iter().map(|action| action.name).collect::<Vec<_>>()
    );
}

#[test]
fn r1_3_every_input_and_output_schema_describes_an_object() -> Result<(), serde_json::Error> {
    for action in ACTIONS {
        for schema in [(action.input_schema)(), (action.output_schema)()] {
            let schema = serde_json::to_value(schema)?;
            assert_eq!(
                schema.get("type"),
                Some(&json!("object")),
                "{}",
                action.name
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn r1_3_every_action_returns_exactly_the_fields_its_output_schema_lists()
-> Result<(), Box<dyn std::error::Error>> {
    let dispatcher = dispatcher()?;
    for action in ACTIONS {
        let input = serde_json::to_value((action.input_schema)())?;
        assert_eq!(
            names(input.get("required")),
            BTreeSet::new(),
            "{}",
            action.name
        );
        let output = dispatcher.dispatch(action.name, json!({})).await?;
        let schema = serde_json::to_value((action.output_schema)())?;
        assert_eq!(
            keys(Some(&output)),
            keys(schema.get("properties")),
            "{}",
            action.name
        );
        assert_eq!(
            names(schema.get("required")),
            keys(Some(&output)),
            "{}",
            action.name
        );
    }
    Ok(())
}

#[tokio::test]
async fn r1_3_app_info_returns_the_version_data_folder_os_arch_and_build()
-> Result<(), Box<dyn std::error::Error>> {
    let info = dispatcher()?.dispatch("app.info", json!({})).await?;
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    assert_eq!(
        info,
        json!({
            "version": identity().version,
            "data_dir": "data-dir-under-test",
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "build": build,
        })
    );
    Ok(())
}

#[tokio::test]
async fn r1_2_app_info_and_app_ready_refuse_an_input_field_they_do_not_take()
-> Result<(), NoAutonomyRule> {
    let dispatcher = dispatcher()?;
    for name in ["app.info", "app.ready"] {
        assert_eq!(
            dispatcher
                .dispatch(name, json!({ "verbose": true }))
                .await
                .map_err(|error| error.code),
            Err(ErrorCode::InvalidInput),
            "{name}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r1_3_app_ready_stamps_the_first_frame_with_the_wall_clock()
-> Result<(), Box<dyn std::error::Error>> {
    let before = now_ms();
    let ready = dispatcher()?.dispatch("app.ready", json!({})).await?;
    let after = now_ms();
    let stamp = first_frame(&ready);
    assert!(
        before <= stamp && stamp <= after,
        "{before} <= {ready} <= {after}"
    );
    Ok(())
}

#[tokio::test]
async fn r1_3_app_ready_called_twice_keeps_the_first_stamp()
-> Result<(), Box<dyn std::error::Error>> {
    let dispatcher = dispatcher()?;
    let first = dispatcher.dispatch("app.ready", json!({})).await?;
    let stamp = first_frame(&first);
    while now_ms() <= stamp {}
    let second = dispatcher.dispatch("app.ready", json!({})).await?;
    assert_eq!(second, first);
    Ok(())
}

#[tokio::test]
async fn r1_3_app_ready_out_of_order_with_app_info_changes_neither()
-> Result<(), Box<dyn std::error::Error>> {
    let dispatcher = dispatcher()?;
    let info_before = dispatcher.dispatch("app.info", json!({})).await?;
    let ready = dispatcher.dispatch("app.ready", json!({})).await?;
    let stamp = first_frame(&ready);
    while now_ms() <= stamp {}
    let info_after = dispatcher.dispatch("app.info", json!({})).await?;
    let ready_again = dispatcher.dispatch("app.ready", json!({})).await?;
    assert_eq!(info_after, info_before);
    assert_eq!(ready_again, ready);
    Ok(())
}

#[tokio::test]
async fn r1_3_each_dispatcher_keeps_its_own_first_frame() -> Result<(), Box<dyn std::error::Error>>
{
    let earlier = dispatcher()?.dispatch("app.ready", json!({})).await?;
    let stamp = first_frame(&earlier);
    while now_ms() <= stamp {}
    let later = dispatcher()?.dispatch("app.ready", json!({})).await?;
    assert!(first_frame(&later) > stamp, "{later} after {earlier}");
    Ok(())
}
