//! The app runs the schedule of the scan, and a window that gets the focus makes the app look at the time.

use std::error::Error;
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Deadline};
use findsyoujobs_core::dispatch::Dispatcher;
use findsyoujobs_store::{Connection, Store, StoreError};
use serde_json::{Value, json};
use tauri::async_runtime::{block_on, spawn};
use tauri::plugin::{self, TauriPlugin};
use tauri::test::{MockRuntime, mock_builder};
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

const HANGS: Deadline = Deadline::lasting(Duration::from_secs(30));

/// Tells the core that the window drew, then closes the window once a scan ended or none came.
fn draws() -> TauriPlugin<MockRuntime> {
    plugin::Builder::new("draws")
        .on_event(|app, event| {
            if let RunEvent::Ready = event {
                spawn(draw(app.clone()));
            }
        })
        .build()
}

async fn draw(app: AppHandle<MockRuntime>) {
    let core = app.state::<Dispatcher>();
    let mut events = core.subscribe();
    let ready = core.dispatch("app.ready", json!({})).await;
    assert_eq!(ready.ok(), Some(json!({})));
    let end = async {
        while let Ok(event) = events.recv().await {
            if json!(event)["state"] == "succeeded" {
                break;
            }
        }
    };
    if Clock::start(0).within(HANGS, end).await.is_err() {
        eprintln!("no scan came");
    }
    let window = app.get_webview_window("main");
    assert!(window.is_some_and(|window| window.close().is_ok()));
}

fn scans(db: &Connection) -> Result<Value, StoreError> {
    let sql = "SELECT json_group_array(json_array(kind, requested_by, state)) FROM operations";
    Ok(db.query_row(sql, [], |row| row.get(0))?)
}

#[test]
fn r5_20_the_app_starts_an_overdue_scan_by_itself_once_its_window_drew() -> Outcome {
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    let onboarded = "UPDATE onboarding SET step = 'done'; DELETE FROM sources";
    block_on(store.write(move |db| Ok(db.execute_batch(onboarded)?)))?;
    store.close()?;
    findsyoujobs::start(
        mock_builder().plugin(draws()),
        tauri::generate_context!(test = true),
        folder.path(),
        |_| Ok(None),
        |_| {},
    )?;
    let store = Store::open(folder.path())?;
    let ran = json!([["scan", "schedule", "succeeded"]]);
    assert_eq!(block_on(store.read(scans))?, ran);
    Ok(())
}

#[test]
fn r2_32_a_window_that_gets_the_focus_fires_the_wake_signal() {
    let (clock, _seam) = Clock::seam(0, 0);
    let mut woken = std::pin::pin!(clock.woken());
    assert!(!woken.as_mut().enable());
    for (event, wakes) in [
        (WindowEvent::Focused(false), false),
        (WindowEvent::Destroyed, false),
        (WindowEvent::Focused(true), true),
    ] {
        findsyoujobs::wake_on_focus(&clock, &event);
        assert_eq!(woken.as_mut().enable(), wakes, "{event:?}");
    }
}
