//! The window shows the app's own pages and no other. Every other link goes to `app.open_external`,
//! which opens a web or mail link in the user's own browser and refuses the rest.

use std::error::Error;

use findsyoujobs_core::dispatch::Dispatcher;
use findsyoujobs_core::error::CoreError;
use findsyoujobs_core::settings::Theme;
use serde_json::{Value, json};
use tauri::utils::config::Config;
use tauri::webview::NewWindowResponse;
use tauri::{App, AppHandle, Manager, Runtime, Url, WebviewUrl, WebviewWindowBuilder};

use crate::look;

const BUNDLED_PAGE: &str = if cfg!(windows) {
    "http://tauri.localhost/"
} else {
    "tauri://localhost/"
};

/// Opens each window of `tauri.conf.json` in the kept language and theme. A window opened another
/// way has no rule for its links.
pub(crate) fn open_windows<R: Runtime>(app: &App<R>) -> Result<(), Box<dyn Error>> {
    let own = own_page(app.config(), tauri::is_dev())?;
    let dispatcher = app.state::<Dispatcher>();
    let kept = tauri::async_runtime::block_on(look::kept(&dispatcher));
    let (page, theme) = kept.unwrap_or_else(|error| {
        eprintln!("the kept settings did not load, and the page says so: {error}");
        ("index.html".into(), Theme::System)
    });
    for config in &app.config().app.windows {
        let mut config = config.clone();
        config.url = WebviewUrl::App(page.clone());
        config.theme = look::drawn(theme);
        let (own, handle) = (own.clone(), app.handle().clone());
        let may_load = move |url: &Url| follow(&handle, &own, url);
        let window = WebviewWindowBuilder::from_config(app, &config)?
            .on_navigation(may_load.clone())
            .on_new_window(move |url, _features| {
                if may_load(&url) {
                    eprintln!("the app opens no second window for its own page {url}");
                }
                NewWindowResponse::Deny
            })
            .build()?;
        look::paint(&window, theme)?;
    }
    Ok(())
}

/// The page the window starts on: the dev server's in development, the bundled one in a release.
pub fn own_page(config: &Config, dev: bool) -> Result<Url, Box<dyn Error>> {
    match &config.build.dev_url {
        Some(url) if dev => Ok(url.clone()),
        _ => Ok(Url::parse(BUNDLED_PAGE)?),
    }
}

/// Whether the window may load `url`: only a page with the scheme, host and port of `own`.
pub fn stays(own: &Url, url: &Url) -> bool {
    (url.scheme(), url.host(), url.port()) == (own.scheme(), own.host(), own.port())
}

/// Tells the window whether to load `url`. A link the window refuses goes to [`open_outside`].
pub fn follow<R: Runtime>(app: &AppHandle<R>, own: &Url, url: &Url) -> bool {
    let stays = stays(own, url);
    if !stays {
        let (app, url) = (app.clone(), url.clone());
        tauri::async_runtime::spawn(async move {
            if let Err(error) = open_outside(&app.state::<Dispatcher>(), &url).await {
                eprintln!("the window refused a link, and it did not open: {error}");
            }
        });
    }
    stays
}

/// Hands `url` to `app.open_external`, the 1 path to the user's browser.
pub async fn open_outside(dispatcher: &Dispatcher, url: &Url) -> Result<Value, CoreError> {
    dispatcher
        .dispatch("app.open_external", json!({ "url": url }))
        .await
}
