use std::error::Error;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use findsyoujobs::navigation::{follow, open_outside, own_page, stays};
use findsyoujobs::with_core;
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_store::Store;
use serde_json::json;
use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};
use tauri::{App, Manager, RunEvent, Url};
use tempfile::TempDir;

type StandIn<T> = (TempDir, T, mpsc::Receiver<String>);
type Outcome = Result<(), Box<dyn Error>>;

const WAIT: Duration = Duration::from_secs(30);

#[expect(
    clippy::disallowed_methods,
    reason = "the wait is on the event, and a link that never opens fails the test after `WAIT` instead of hanging it"
)]
fn arrived<T>(events: &mpsc::Receiver<T>) -> Result<T, mpsc::RecvTimeoutError> {
    events.recv_timeout(WAIT)
}

const OWN: &str = if cfg!(windows) {
    "http://tauri.localhost/"
} else {
    "tauri://localhost/"
};

const TO_A_REMOTE_PAGE: [(&str, &str); 8] = [
    ("a click on <a href>", "https://a.b/link"),
    ("a click on <a target=_blank>", "https://a.b/blank"),
    ("window.open", "http://a.b/open"),
    ("location.href", "http://127.0.0.1:8000/href"),
    ("a form that posts", "https://a.b/form"),
    ("a meta refresh", "https://a.b/refresh"),
    ("an iframe", "https://a.b/frame"),
    ("a redirect of the app's own page", "https://a.b/redirect"),
];

const OPENS_NOWHERE: [&str; 6] = [
    "javascript:alert(1)",
    "file:///etc/passwd",
    "data:text/html,<h1>a</h1>",
    "blob:tauri://localhost/1b9e",
    "about:blank",
    "https://user:secret@a.b/",
];

fn dispatcher() -> Result<StandIn<Dispatcher>, Box<dyn Error>> {
    let folder = TempDir::new()?;
    let store = Arc::new(Store::open(folder.path())?);
    let (opened, opening) = mpsc::channel();
    let mut ctx = Ctx::new(
        PathBuf::from("data-dir-under-test"),
        store,
        Arc::new(Clock::start(0)),
    )?;
    ctx.open_link = Arc::new(move |link| {
        opened
            .send(link.as_str().to_owned())
            .map_err(io::Error::other)
    });
    Ok((folder, Dispatcher::start(ACTIONS, || ctx)?, opening))
}

fn app() -> Result<StandIn<App<MockRuntime>>, Box<dyn Error>> {
    let (folder, dispatcher, opening) = dispatcher()?;
    let app = with_core(mock_builder(), dispatcher).build(mock_context(noop_assets()))?;
    Ok((folder, app, opening))
}

#[test]
fn r1_9_the_window_stays_on_the_apps_own_pages() -> Outcome {
    let own = Url::parse(OWN)?;
    for path in ["", "index.html", "settings?tab=about#version"] {
        assert!(stays(&own, &own.join(path)?), "{path}");
    }
    let dev = Url::parse("http://localhost:1520")?;
    assert!(stays(&dev, &Url::parse("http://localhost:1520/settings")?));
    Ok(())
}

#[test]
fn r1_9_the_window_refuses_every_remote_page_however_it_gets_there() -> Outcome {
    let own = Url::parse(OWN)?;
    for (how, link) in TO_A_REMOTE_PAGE {
        assert!(!stays(&own, &Url::parse(link)?), "{how}");
    }
    for link in OPENS_NOWHERE.into_iter().chain(["mailto:x@y.z"]) {
        assert!(!stays(&own, &Url::parse(link)?), "{link}");
    }
    Ok(())
}

#[test]
fn r1_9_a_page_that_differs_in_only_its_scheme_host_or_port_is_refused() -> Outcome {
    let dev = Url::parse("http://localhost:1520")?;
    for link in [
        "https://localhost:1520/",
        "http://localhost.a.b:1520/",
        "http://127.0.0.1:1520/",
        "http://localhost:1521/",
        "http://localhost/",
        "http://localhost:1520@a.b/",
    ] {
        assert!(!stays(&dev, &Url::parse(link)?), "{link}");
    }
    let shipped = Url::parse("tauri://localhost/")?;
    for link in [
        "tauri://a.b/",
        "tauri://localhost:1520/",
        "http://localhost/",
    ] {
        assert!(!stays(&shipped, &Url::parse(link)?), "{link}");
    }
    Ok(())
}

#[test]
fn r1_9_a_refused_web_or_mail_link_opens_once_in_the_browser() -> Outcome {
    let (_folder, app, opening) = app()?;
    let own = Url::parse(OWN)?;
    for link in TO_A_REMOTE_PAGE
        .map(|(_, link)| link)
        .into_iter()
        .chain(["mailto:x@y.z"])
    {
        assert!(!follow(app.handle(), &own, &Url::parse(link)?), "{link}");
        assert_eq!(arrived(&opening)?, link);
    }
    assert_eq!(opening.try_recv(), Err(mpsc::TryRecvError::Empty));
    Ok(())
}

#[test]
fn r1_9_a_page_of_the_app_loads_in_the_window_and_not_in_the_browser() -> Outcome {
    let (_folder, app, opening) = app()?;
    let own = Url::parse(OWN)?;
    assert!(follow(app.handle(), &own, &own.join("settings")?));
    assert!(!follow(
        app.handle(),
        &own,
        &Url::parse("https://a.b/after")?
    ));
    assert_eq!(arrived(&opening)?, "https://a.b/after");
    Ok(())
}

#[test]
fn r1_9_a_refused_link_answers_as_app_open_external_does() -> Outcome {
    let (_folder, dispatcher, opening) = dispatcher()?;
    for link in OPENS_NOWHERE {
        let through_the_window =
            tauri::async_runtime::block_on(open_outside(&dispatcher, &Url::parse(link)?));
        let through_the_action = tauri::async_runtime::block_on(
            dispatcher.dispatch("app.open_external", json!({ "url": link })),
        );
        assert_eq!(json!(through_the_window), json!(through_the_action));
        assert_eq!(
            json!(through_the_window)["Err"]["code"],
            "link_refused",
            "{link}"
        );
    }
    assert_eq!(opening.try_recv(), Err(mpsc::TryRecvError::Empty));
    Ok(())
}

#[test]
fn r1_9_the_apps_own_page_is_the_dev_server_in_development_and_the_bundle_in_a_release() -> Outcome
{
    let mut context = mock_context(noop_assets());
    context.config_mut().build.dev_url = Some(Url::parse("http://localhost:1520")?);
    let app = mock_builder().build(context)?;
    assert_eq!(
        own_page(app.config(), true)?.as_str(),
        "http://localhost:1520/"
    );
    assert_eq!(own_page(app.config(), false)?.as_str(), OWN);
    Ok(())
}

#[test]
fn r1_9_only_with_core_opens_the_window_so_none_opens_without_the_rule() -> Outcome {
    let context: tauri::Context<MockRuntime> = tauri::generate_context!(test = true);
    assert!(
        context
            .config()
            .app
            .windows
            .iter()
            .all(|window| !window.create)
    );
    let (_folder, dispatcher, _opening) = dispatcher()?;
    let app = with_core(mock_builder(), dispatcher).build(context)?;
    app.run_return(|app, event| {
        if matches!(event, RunEvent::Ready) {
            let windows = app.webview_windows();
            assert_eq!(windows.keys().collect::<Vec<_>>(), ["main"]);
            for window in windows.into_values() {
                assert!(window.destroy().is_ok());
            }
        }
    });
    Ok(())
}
