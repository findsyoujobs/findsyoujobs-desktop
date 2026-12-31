//! 1 app per data folder on macOS and Linux, and 1 per user on Windows. A second launch brings the
//! first one's window forward and ends.

use std::error::Error;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::{fmt, io};

use findsyoujobs_store::make_folder;
use tauri::{AppHandle, Builder, Manager, Runtime};

#[cfg(unix)]
mod unix;

#[cfg(unix)]
pub use unix::{FirstInstance, Launch, claim};

/// Why a launch could not tell if it is the first: what it tried, on which path, and the error.
#[derive(Debug)]
pub struct ClaimError {
    tried: &'static str,
    path: PathBuf,
    error: io::Error,
}

impl fmt::Display for ClaimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.tried, self.path.display(), self.error)
    }
}

impl Error for ClaimError {}

fn failed(tried: &'static str, path: &Path) -> impl FnOnce(io::Error) -> ClaimError {
    let path = path.to_path_buf();
    move |error| ClaimError { tried, path, error }
}

fn open(path: &Path) -> io::Result<File> {
    File::options()
        .read(true)
        .append(true)
        .create(true)
        .open(path)
}

fn starting(data_folder: &Path) -> Result<File, ClaimError> {
    make_folder(data_folder).map_err(failed(
        "the app could not make its data folder",
        data_folder,
    ))?;
    let path = data_folder.join("starting.lock");
    open(&path)
        .and_then(|file| file.lock().map(|()| file))
        .map_err(failed("the app could not lock", &path))
}

/// Makes `builder`'s app the only one. `None` means the app already runs: its window comes forward,
/// and this launch must end. On Windows a second launch waits here until the first one is ready, and
/// ends its own process while Tauri builds it. So 2 launches never open the store at the same time.
pub fn single<R: Runtime>(
    builder: Builder<R>,
    data_folder: &Path,
) -> Result<Option<Builder<R>>, Box<dyn Error>> {
    #[cfg(windows)]
    let builder = {
        let mut starting = Some(starting(data_folder)?);
        let ready = tauri::plugin::Builder::<R>::new("starting")
            .on_event(move |_, event| {
                if matches!(event, tauri::RunEvent::Ready) {
                    drop(starting.take());
                }
            })
            .build();
        builder.plugin(ready)
    };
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
