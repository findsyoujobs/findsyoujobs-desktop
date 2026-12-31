use std::error::Error;
use std::sync::mpsc;

use tauri::plugin::{self, TauriPlugin};
use tauri::test::{MockRuntime, mock_builder};
use tauri::{Manager, RunEvent};
use tempfile::TempDir;

fn closes_at_ready(saw: mpsc::Sender<&'static str>) -> TauriPlugin<MockRuntime> {
    plugin::Builder::new("closes-at-ready")
        .on_event(move |app, event| {
            if let RunEvent::Ready = event {
                assert!(saw.send("the event loop is ready").is_ok());
                let window = app.get_webview_window("main");
                assert!(window.is_some_and(|window| window.close().is_ok()));
            }
        })
        .build()
}

#[test]
fn start_asks_for_the_main_display_then_calls_before_launch_before_the_event_loop_starts()
-> Result<(), Box<dyn Error>> {
    let folder = TempDir::new()?;
    let (saw, seen) = mpsc::channel();
    findsyoujobs::start(
        mock_builder().plugin(closes_at_ready(saw.clone())),
        tauri::generate_context!(test = true),
        folder.path(),
        |_| {
            assert!(saw.send("the main display").is_ok());
            Ok(None)
        },
        |_| assert!(saw.send("before launch").is_ok()),
    )?;
    assert_eq!(
        seen.try_iter().collect::<Vec<_>>(),
        [
            "the main display",
            "before launch",
            "the event loop is ready"
        ]
    );
    Ok(())
}
