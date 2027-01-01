//! How the window looks around its page, and before the page has drawn.

use std::error::Error;
use std::path::PathBuf;

use findsyoujobs_core::dispatch::Dispatcher;
use findsyoujobs_core::event::Event;
use findsyoujobs_core::settings::{Language, Theme};
use serde::Deserialize;
use serde_json::json;
use tauri::webview::Color;
use tauri::{AppHandle, Manager, Runtime, Theme as Drawn, WebviewWindow};
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;

const LIGHT: Color = Color(0xF5, 0xF5, 0xF7, 0xFF);
const DARK: Color = Color(0x16, 0x16, 0x18, 0xFF);

#[derive(Deserialize)]
struct Kept {
    language: Language,
    theme: Theme,
}

/// The page with the kept language and theme in its address, and that theme. The page starts from
/// its address, because `settings.get` answers only after its first paint.
pub(crate) async fn kept(
    dispatcher: &Dispatcher,
) -> Result<(PathBuf, Theme), Box<dyn Error + Send + Sync>> {
    let settings = dispatcher.dispatch("settings.get", json!({})).await?;
    let Kept { language, theme } = Kept::deserialize(settings)?;
    let page = format!("index.html?language={language}&theme={theme}");
    Ok((page.into(), theme))
}

/// The theme for the OS to draw a window's title bar and controls in. `None` follows the system.
pub fn drawn(kept: Theme) -> Option<Drawn> {
    match kept {
        Theme::Light => Some(Drawn::Light),
        Theme::Dark => Some(Drawn::Dark),
        Theme::System => None,
    }
}

/// Draws each window in the kept theme again after a setting changes, until the core closes the channel.
pub(crate) async fn follow<R: Runtime>(app: AppHandle<R>, mut events: Receiver<Event>) {
    loop {
        match events.recv().await {
            Ok(Event::SettingsChanged) | Err(RecvError::Lagged(_)) => {
                if let Err(error) = draw_again(&app).await {
                    eprintln!("the window keeps its old theme: {error}");
                }
            }
            Ok(_) => {}
            Err(RecvError::Closed) => return,
        }
    }
}

async fn draw_again<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let (_, theme) = kept(&app.state::<Dispatcher>()).await?;
    for window in app.webview_windows().into_values() {
        window.set_theme(drawn(theme))?;
        paint(&window, theme)?;
    }
    Ok(())
}

pub(crate) fn paint<R: Runtime>(window: &WebviewWindow<R>, kept: Theme) -> tauri::Result<()> {
    window.set_background_color(Some(background(kept, window.theme()?)))
}

/// The page's own background, `--bg` in `tokens.css`, for a window that the OS draws in `system`.
pub fn background(kept: Theme, system: Drawn) -> Color {
    match (kept, system) {
        (Theme::Dark, _) | (Theme::System, Drawn::Dark) => DARK,
        _ => LIGHT,
    }
}
