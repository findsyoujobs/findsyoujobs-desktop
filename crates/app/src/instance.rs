//! 1 app per data folder on macOS and Linux, and 1 per user on Windows. A second launch brings the
//! first one's window forward and ends.

use std::error::Error;
use std::path::Path;

use tauri::{AppHandle, Builder, Manager, Runtime};

#[cfg(unix)]
mod unix;

#[cfg(unix)]
pub use unix::{ClaimError, FirstInstance, Launch, claim};

/// Makes `builder`'s app the only one. `None` means the app already runs: its window comes forward,
/// and this launch must end. On Windows a second launch ends its own process while Tauri builds it.
#[cfg_attr(
    windows,
    expect(
        unused_variables,
        reason = "the plugin claims a name of the Windows user, not a folder"
    )
)]
pub fn single<R: Runtime>(
    builder: Builder<R>,
    data_folder: &Path,
) -> Result<Option<Builder<R>>, Box<dyn Error>> {
    #[cfg(windows)]
    let only = tauri_plugin_single_instance::init(|app, _args, _folder| bring_window_forward(app));
    #[cfg(unix)]
    let only = {
        let Launch::First(first) = claim(data_folder)? else {
            return Ok(None);
        };
        let mut first = Some(first);
        tauri::plugin::Builder::<R>::new("single-instance")
            .on_event(move |app, event| {
                if matches!(event, tauri::RunEvent::Ready)
                    && let Some(first) = first.take()
                {
                    let app = app.clone();
                    first.on_second_launch(move || bring_window_forward(&app));
                }
            })
            .build()
    };
    Ok(Some(builder.plugin(only)))
}

fn bring_window_forward<R: Runtime>(app: &AppHandle<R>) {
    match forward(app) {
        Ok(()) => eprintln!("a second launch brought this window forward"),
        Err(error) => eprintln!("a second launch did not bring this window forward: {error}"),
    }
}

fn forward<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let window = app
        .get_webview_window("main")
        .ok_or(tauri::Error::WindowNotFound)?;
    window.unminimize()?;
    window.show()?;
    window.set_focus()
}
