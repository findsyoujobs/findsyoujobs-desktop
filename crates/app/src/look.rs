//! What the window needs to look right before its page has drawn.

use std::error::Error;
use std::path::PathBuf;

use findsyoujobs_core::dispatch::Dispatcher;
use findsyoujobs_core::settings::{Language, Theme};
use serde::Deserialize;
use serde_json::json;
use tauri::Theme as Drawn;
use tauri::webview::Color;

const LIGHT: Color = Color(0xF5, 0xF5, 0xF7, 0xFF);
const DARK: Color = Color(0x16, 0x16, 0x18, 0xFF);

#[derive(Deserialize)]
struct Kept {
    language: Language,
    theme: Theme,
}

/// The page with the kept language and theme in its address, and that theme. The page starts from
/// its address, because `settings.get` answers only after its first paint.
pub(crate) fn kept(dispatcher: &Dispatcher) -> Result<(PathBuf, Theme), Box<dyn Error>> {
    let settings = tauri::async_runtime::block_on(dispatcher.dispatch("settings.get", json!({})))?;
    let Kept { language, theme } = Kept::deserialize(settings)?;
    let page = format!("index.html?language={language}&theme={theme}");
    Ok((page.into(), theme))
}

/// The page's own background, `--bg` in `tokens.css`, for a window that the OS draws in `system`.
pub fn background(kept: Theme, system: Drawn) -> Color {
    match (kept, system) {
        (Theme::Dark, _) | (Theme::System, Drawn::Dark) => DARK,
        _ => LIGHT,
    }
}
