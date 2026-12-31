//! The app's real window on a page that tries to leave for another site. It runs in a child process
//! on the real event loop, because the loop takes the main thread. The child's window stays hidden.

mod listed;
mod real_window;

use std::error::Error;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{self, Command};
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};
use std::{env, thread};

use findsyoujobs::with_core;
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_store::Store;
use listed::has_listed;
use real_window::{Screen, keep_out_of_the_dock, unseen_context};
use tauri::plugin;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Builder, Manager, Url, Wry};
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

const CHILD: &str = "FINDSYOUJOBS_LEAVE_TEST_CHILD";
const TEST: &str = "r1_9_the_real_window_stays_on_its_page_and_hands_the_link_to_the_browser";
const WAIT: Duration = Duration::from_secs(60);
/// WebView2 may send a page's GET while the app still decides, so a refused page can be requested.
/// <https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2navigationstartingeventargs#get_cancel>
/// It also ends a refused navigation with `NavigationCompleted`, so the page the window stayed on
/// can report its load again.
/// <https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/navigation-events>
const WEBVIEW2: bool = cfg!(windows);

#[expect(
    clippy::disallowed_methods,
    reason = "the wait is on the event, and a window that never answers fails the test after 1 minute instead of hanging it"
)]
fn arrived(events: &mpsc::Receiver<Seen>, until: Instant) -> Result<Seen, RecvTimeoutError> {
    events.recv_timeout(until.saturating_duration_since(Instant::now()))
}

#[derive(Debug, PartialEq)]
enum Seen {
    Loaded(String),
    Opened(String),
    Requested(String),
}

fn main() -> Outcome {
    if env::var_os(CHILD).is_some() {
        return app();
    }
    if has_listed(TEST) {
        return Ok(());
    }
    let screen = Screen::start()?;
    let status = Command::new(env::current_exe()?)
        .env(CHILD, "")
        .envs(screen.env())
        .status()?;
    if !status.success() {
        println!("test {TEST} ... FAILED");
        return Err(format!("the app ended {status}").into());
    }
    println!("test {TEST} ... ok");
    Ok(())
}

fn app() -> Outcome {
    let (see, seen) = mpsc::channel();
    let own = serve(|_page| Ok(()))?;
    let asked = see.clone();
    let outside = serve(move |page| {
        asked
            .send(Seen::Requested(page.into()))
            .map_err(io::Error::other)
    })?;

    let folder = TempDir::new()?;
    let mut ctx = Ctx::new(
        folder.path().into(),
        Arc::new(Store::open(folder.path())?),
        Arc::new(Clock::start(0)),
    )?;
    let opened = see.clone();
    ctx.open_link = Arc::new(move |link| {
        opened
            .send(Seen::Opened(link.as_str().to_owned()))
            .map_err(io::Error::other)
    });

    let mut context = unseen_context();
    context.config_mut().build.dev_url = Some(own.clone());
    let watcher = plugin::Builder::<Wry>::new("watcher").on_page_load(move |_window, page| {
        if page.event() == PageLoadEvent::Finished {
            assert!(see.send(Seen::Loaded(page.url().to_string())).is_ok());
        }
    });
    let builder = Builder::default().plugin(watcher.build());
    let mut app = with_core(builder, Dispatcher::start(ACTIONS, || ctx)?).build(context)?;
    keep_out_of_the_dock(&mut app);

    let handle = app.handle().clone();
    thread::spawn(move || {
        if let Err(error) = try_to_leave(&handle, &own, &outside, &seen) {
            eprintln!("{error}");
            process::exit(1);
        }
        handle.exit(0);
    });
    app.run(|_app, _event| {});
    Ok(())
}

fn try_to_leave(app: &AppHandle, own: &Url, outside: &Url, seen: &mpsc::Receiver<Seen>) -> Outcome {
    let start = own.join("index.html?language=en&theme=system")?;
    let stayed = Seen::Loaded(start.to_string());
    let next = |tried: &str, wanted: Seen| {
        let until = Instant::now() + WAIT;
        loop {
            match arrived(seen, until) {
                Ok(seen) if seen == wanted => return Ok(()),
                Ok(Seen::Requested(_)) if WEBVIEW2 => (),
                Ok(seen) if WEBVIEW2 && seen == stayed => (),
                Ok(seen) => return Err(format!("{tried}: {seen:?}, not {wanted:?}")),
                Err(error) => return Err(format!("{tried}: {error}, no {wanted:?}")),
            }
        }
    };
    next("the app starts", Seen::Loaded(start.to_string()))?;
    let window = app.get_webview_window("main").ok_or("no main window")?;
    for (tried, script) in [
        ("a navigation", "location.href = "),
        ("a new window", "window.open"),
    ] {
        let link = outside.join(&tried.replace(' ', "-"))?;
        window.eval(format!("{script}('{link}')"))?;
        next(tried, Seen::Opened(link.into()))?;
        let at = window.url()?;
        if at != start {
            return Err(format!("{tried}: the window left for {at}").into());
        }
    }
    let settings = own.join("settings")?;
    window.eval(format!("location.href = '{settings}'"))?;
    next("a page of the app", Seen::Loaded(settings.into()))?;
    Ok(())
}

/// Serves an empty page at every path of the URL it returns, and tells `asked` each one requested.
/// WebKit may connect ahead of a request and send nothing, so each connection has its own thread.
fn serve(
    asked: impl Fn(Url) -> io::Result<()> + Clone + Send + 'static,
) -> Result<Url, Box<dyn Error>> {
    let server = TcpListener::bind(("127.0.0.1", 0))?;
    let site = Url::parse(&format!("http://{}", server.local_addr()?))?;
    let own = site.clone();
    thread::spawn(move || {
        for connection in server.incoming() {
            let (own, asked) = (own.clone(), asked.clone());
            thread::spawn(move || {
                if let Err(error) = connection
                    .map_err(Into::into)
                    .and_then(|connection| answer(connection, &own, asked))
                {
                    eprintln!("the server at {own} missed a request: {error}");
                }
            });
        }
    });
    Ok(site)
}

fn answer(mut connection: TcpStream, own: &Url, asked: impl Fn(Url) -> io::Result<()>) -> Outcome {
    let mut request = BufReader::new(connection.try_clone()?).lines();
    let Some(first) = request.next() else {
        return Ok(());
    };
    let first = first?;
    let path = first.split(' ').nth(1).ok_or("a request with no path")?;
    for header in request {
        if header?.is_empty() {
            break;
        }
    }
    asked(own.join(path)?)?;
    connection.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    )?;
    Ok(())
}
