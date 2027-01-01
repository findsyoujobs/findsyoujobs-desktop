use std::error::Error;
use std::sync::{Arc, mpsc};

use findsyoujobs::look::{background, drawn};
use findsyoujobs::with_core;
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::settings::Theme;
use findsyoujobs_store::Store;
use serde_json::{Value, json};
use tauri::async_runtime::block_on;
use tauri::test::{MockRuntime, mock_builder};
use tauri::webview::Color;
use tauri::{Manager, RunEvent, Theme as Drawn};
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

const TOKENS: &str = include_str!("../../../ui/src/tokens.css");

fn page_opened_on(store: Arc<Store>, change: Value) -> Result<String, Box<dyn Error>> {
    let ctx = Ctx::new(
        "data-dir-under-test".into(),
        store,
        Arc::new(Clock::start(0)),
    )?;
    let dispatcher = Dispatcher::start(ACTIONS, || ctx)?;
    if !change.is_null() {
        block_on(dispatcher.dispatch("settings.update", change))?;
    }
    let context: tauri::Context<MockRuntime> = tauri::generate_context!(test = true);
    let app = with_core(mock_builder(), dispatcher).build(context)?;
    let (see, seen) = mpsc::channel();
    app.run_return(move |app, event| {
        if matches!(event, RunEvent::Ready) {
            for window in app.webview_windows().into_values() {
                assert!(see.send(window.url()).is_ok());
                assert!(window.destroy().is_ok());
            }
        }
    });
    let url = seen.try_recv()??;
    assert!(seen.try_recv().is_err(), "a second window opened");
    Ok(url.query().unwrap_or_default().to_owned())
}

#[test]
fn r1_16_the_page_opens_on_the_kept_language_and_theme_and_on_neither_when_they_do_not_read()
-> Outcome {
    let folder = TempDir::new()?;
    let store = Arc::new(Store::open(folder.path())?);
    for (change, page) in [
        (json!({}), "language=en&theme=system"),
        (
            json!({ "language": "ar", "theme": "light" }),
            "language=ar&theme=light",
        ),
        (json!({ "theme": "dark" }), "language=ar&theme=dark"),
    ] {
        assert_eq!(page_opened_on(Arc::clone(&store), change)?, page);
    }
    block_on(store.write(|db| {
        Ok(db.execute_batch(
            "PRAGMA ignore_check_constraints = ON;
            UPDATE settings SET theme = 'sepia';
            PRAGMA ignore_check_constraints = OFF;",
        )?)
    }))?;
    assert_eq!(page_opened_on(store, Value::Null)?, "");
    Ok(())
}

#[test]
fn sri_176_only_a_picked_theme_overrides_the_systems_own() {
    assert_eq!(drawn(Theme::Light), Some(Drawn::Light));
    assert_eq!(drawn(Theme::Dark), Some(Drawn::Dark));
    assert_eq!(drawn(Theme::System), None);
}

#[test]
fn the_window_has_the_pages_own_background_in_each_theme() -> Outcome {
    let of_the_page = |block: &str| -> Result<Color, Box<dyn Error>> {
        let (_, rules) = TOKENS.split_once(block).ok_or("no such block")?;
        let (_, value) = rules.split_once("--bg: ").ok_or("no --bg")?;
        let (hex, _) = value.split_once(';').ok_or("--bg has no end")?;
        Ok(hex.parse()?)
    };
    let light = of_the_page(":root {")?;
    let dark = of_the_page(r#":root[data-theme="dark"] {"#)?;
    assert_ne!(light, dark);
    for (kept, system, page) in [
        (Theme::Light, Drawn::Dark, light),
        (Theme::Dark, Drawn::Light, dark),
        (Theme::System, Drawn::Light, light),
        (Theme::System, Drawn::Dark, dark),
    ] {
        assert_eq!(background(kept, system), page, "{kept} on {system}");
    }
    Ok(())
}
