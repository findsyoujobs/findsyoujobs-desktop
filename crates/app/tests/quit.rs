//! Each quit path runs in a child process on the real event loop, because the loop takes the main
//! thread and ends the process. The child's window stays hidden. The child finds 1 operation that an
//! app before it left running, and 1 queued of a kind this app lacks. It is ready once the window
//! heard how the queued one ended.

mod listed;
mod real_window;

use std::collections::BTreeSet;
use std::error::Error;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use std::{env, fs, io, process, thread};

use findsyoujobs::CORE_EVENT;
#[cfg(unix)]
use findsyoujobs_core::browser::installed_at;
use findsyoujobs_core::dispatch::Dispatcher;
#[cfg(unix)]
use findsyoujobs_core::llm::Tools;
use findsyoujobs_store::{FILE_NAME, Store};
use listed::has_listed;
use real_window::{Helper, Screen, keep_out_of_the_dock, unseen_context};
use serde_json::json;
use tauri::async_runtime::block_on;
use tauri::plugin::{self, TauriPlugin};
use tauri::{AppHandle, Builder, Listener, Manager, RunEvent, Wry};
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

const FOLDER: &str = "FINDSYOUJOBS_QUIT_TEST_FOLDER";
/// The child of this variable starts Chrome before it is ready.
const CHROME: &str = "FINDSYOUJOBS_QUIT_TEST_CHROME";
const READY: &str = "the window is ready";
/// This limit ends a test that hangs. The app itself gives its tools 5 s and its Chrome 3 s to end, and a
/// busy Mac took over 5 s to start the fake `claude`.
const WAIT: Duration = Duration::from_secs(30);
#[cfg(unix)]
const SIGKILL: i32 = 9;

fn main() -> Outcome {
    match env::var_os(FOLDER) {
        Some(folder) => app(folder),
        None if has_listed("every_quit_path") => Ok(()),
        None => every_quit_path_leaves_only_the_main_file_and_no_app_starts_before_it_recovers(),
    }
}

fn app(folder: OsString) -> Outcome {
    let builder = Builder::default().plugin(closer());
    findsyoujobs::start(
        builder,
        unseen_context(),
        Path::new(&folder),
        findsyoujobs::main_display,
        keep_out_of_the_dock,
    )
}

fn closer() -> TauriPlugin<Wry> {
    let (tell, told) = mpsc::channel();
    let mut told = Some(told);
    plugin::Builder::new("closer")
        .setup(|app, _api| {
            app.listen_any(CORE_EVENT, move |event| {
                if event.payload().contains(r#""state":"failed""#)
                    && let Err(error) = tell.send(())
                {
                    eprintln!("the child heard the end twice: {error}");
                }
            });
            Ok(())
        })
        .on_event(move |app, event| {
            if let RunEvent::Ready = event
                && let Some(told) = told.take()
            {
                let app = app.clone();
                thread::spawn(move || {
                    if let Err(error) = close_when_told(&app, &told) {
                        eprintln!("the child could not close its window: {error}");
                        process::exit(1);
                    }
                });
            }
        })
        .build()
}

fn close_when_told(app: &AppHandle, ended: &mpsc::Receiver<()>) -> Outcome {
    arrived(ended, WAIT).map_err(|error| format!("the queued operation did not end: {error}"))?;
    if env::var_os(CHROME).is_some() {
        let core = app.state::<Dispatcher>();
        let status = block_on(core.dispatch("browser.status", json!({})));
        let status = status.map_err(|error| error.to_string())?;
        if status["chrome"].is_null() {
            return Err("this computer has no Google Chrome".into());
        }
    }
    println!("{READY}");
    if io::stdin().read_line(&mut String::new())? > 0 {
        let window = app.get_webview_window("main").ok_or("no main window")?;
        window.close()?;
    }
    Ok(())
}

type Quit = fn(&mut Child) -> Outcome;

fn every_quit_path_leaves_only_the_main_file_and_no_app_starts_before_it_recovers() -> Outcome {
    let paths: &[(&str, Quit)] = &[
        ("the last window closes", |app| {
            let mut told = app.stdin.take().ok_or("the child has no stdin")?;
            Ok(writeln!(told, "close")?)
        }),
        #[cfg(unix)]
        ("SIGTERM", |app| send("-TERM", app)),
        #[cfg(unix)]
        ("SIGINT", |app| send("-INT", app)),
        #[cfg(unix)]
        ("SIGHUP", |app| send("-HUP", app)),
        #[cfg(target_os = "macos")]
        ("the quit event of a Quit a logout and a shutdown", |app| {
            let script = format!(
                "ObjC.import('AppKit');
                $.NSRunningApplication.runningApplicationWithProcessIdentifier({}).terminate",
                app.id()
            );
            run(Command::new("osascript").args(["-l", "JavaScript", "-e", &script]))
        }),
    ];
    let screen = Screen::start()?;
    let dock = Dock::watch()?;
    let mut results: Vec<_> = paths
        .iter()
        .map(|(path, quit)| {
            let name = format!("r2_42_{}", path.replace(' ', "_"));
            (name, quits_clean(*quit, &screen, &dock))
        })
        .collect();
    #[cfg(unix)]
    {
        let kill: (&str, Quit) = ("SIGKILL", |app| send("-KILL", app));
        for (path, quit) in paths.iter().chain([&kill]) {
            let name = format!(
                "r3_4_the_tool_of_a_call_and_its_child_end_by_{}",
                path.replace(' ', "_")
            );
            results.push((name, ends_the_tool(*quit, &screen)));
        }
        start_a_first_chrome()?;
        for (path, quit) in paths {
            let name = format!("r9_9_chrome_is_gone_after_{}", path.replace(' ', "_"));
            results.push((name, ends_chrome(*quit, &screen)));
        }
    }
    let name = "r2_40_an_app_that_can_not_recover_ends_with_the_store_s_error";
    results.push((name.to_owned(), ends_before_its_window(&screen)));
    let mut failed = 0;
    for (name, result) in &results {
        match result {
            Ok(()) => println!("test {name} ... ok"),
            Err(error) => {
                failed += 1;
                println!("test {name} ... FAILED\n    {error}");
            }
        }
    }
    if failed > 0 {
        return Err(format!("{failed} of {} tests failed", results.len()).into());
    }
    Ok(())
}

fn the_app_on(folder: &Path, screen: &Screen) -> Result<Command, Box<dyn Error>> {
    let mut app = Command::new(env::current_exe()?);
    app.env(FOLDER, folder)
        .envs(screen.env())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    Ok(app)
}

fn ends_before_its_window(screen: &Screen) -> Outcome {
    let home = TempDir::new()?;
    let folder = home.path().join("findsyoujobs");
    leave_operations(&folder)?;
    let store = Store::open(&folder)?;
    block_on(store.write(|db| {
        Ok(db.execute_batch(
            "CREATE TRIGGER broken BEFORE UPDATE ON operations WHEN NEW.state = 'interrupted'
            BEGIN SELECT RAISE(ABORT, 'the disk is full'); END",
        )?)
    }))?;
    store.close()?;
    let mut app = the_app_on(&folder, screen)?
        .stderr(Stdio::piped())
        .spawn()?;
    let (output, errors) = (app.stdout.take(), app.stderr.take());
    let mut said = String::new();
    BufReader::new(output.ok_or("the child has no stdout")?).read_line(&mut said)?;
    let status = ended(app)?;
    let errors = io::read_to_string(errors.ok_or("the child has no stderr")?)?;
    if status.success() || !said.is_empty() || !errors.contains("the disk is full") {
        return Err(format!("the app said {said:?} and ended {status}: {errors}").into());
    }
    Ok(())
}

fn quits_clean(quit: Quit, screen: &Screen, dock: &Dock) -> Outcome {
    let home = TempDir::new()?;
    let folder = home.path().join("findsyoujobs");
    leave_operations(&folder)?;
    let mut app = once_ready(the_app_on(&folder, screen)?.spawn()?)?;
    let wal = format!("{FILE_NAME}-wal");
    if !folder.join(&wal).exists() {
        return Err(format!("no {wal} while the app runs, so its close proves nothing").into());
    }

    quit(&mut app)?;

    let id = app.id();
    let status = ended(app)?;
    dock.stayed_out(id)?;
    if !status.success() {
        return Err(format!("the app ended {status}").into());
    }
    let mut left = BTreeSet::new();
    for entry in fs::read_dir(&folder)? {
        left.insert(entry?.file_name());
    }
    if left != BTreeSet::from([FILE_NAME.into()]) {
        return Err(format!("the app left {left:?}").into());
    }
    both_operations_ended_after_the_time_the_store_held(&folder)
}

fn once_ready(mut app: Child) -> Result<Child, Box<dyn Error>> {
    let mut said = String::new();
    let output = app.stdout.take().ok_or("the child has no stdout")?;
    BufReader::new(output).read_line(&mut said)?;
    if said.trim() != READY {
        return Err(format!("the child said {said:?} and ended {}", ended(app)?).into());
    }
    Ok(app)
}

/// The app ends in the middle of a call. The fake `claude` and its child hold a pipe open for as long
/// as they live, so the pipe ends once both have. Before that call, the app clears the folder of a call
/// that an app before it left.
#[cfg(unix)]
fn ends_the_tool(quit: Quit, screen: &Screen) -> Outcome {
    let home = TempDir::new()?;
    let folder = home.path().join("findsyoujobs");
    leave_operations(&folder)?;
    leave_a_test_of_claude(&folder)?;
    let left = format!("left-{}", process::id());
    let left_call = env::temp_dir().join(format!("findsyoujobs-{left}"));
    fs::create_dir(&left_call)?;
    fs::create_dir(folder.join("tools"))?;
    fs::write(folder.join("tools").join(left), "null")?;
    let shell = fake_tools(home.path())?;
    let (tell, told) = mpsc::channel();
    let pipe = home.path().join("alive");
    thread::spawn(move || {
        let heard = fs::File::open(pipe)
            .map(BufReader::new)
            .and_then(|mut pipe| {
                let mut said = String::new();
                pipe.read_line(&mut said)?;
                tell.send(said).map_err(io::Error::other)?;
                io::read_to_string(pipe)
            });
        match heard {
            Ok(rest) => tell.send(rest).map_err(io::Error::other),
            Err(error) => Err(error),
        }
    });

    let mut app = the_app_on(&folder, screen)?.env("SHELL", shell).spawn()?;
    let started = arrived(&told, WAIT).map_err(|error| format!("no call started: {error}"));
    if started.is_err() {
        run(&mut kill("-KILL", app.id()))?;
    }
    if started? != "the child runs\n" {
        return Err("the fake tool said something else".into());
    }
    app = once_ready(app)?;

    quit(&mut app)?;

    let status = ended(app)?;
    if !status.success() && status.signal() != Some(SIGKILL) {
        return Err(format!("the app ended {status}").into());
    }
    if left_call.exists() {
        return Err("the app kept the folder that an app before it left".into());
    }
    arrived(&told, WAIT).map_err(|_| format!("the tool or its child still ran after {WAIT:?}"))?;
    let store = Store::open(&folder)?;
    let left: (String, String) = block_on(store.read(|db| {
        Ok(db.query_row(
            "SELECT operations.state, llm_calls.state FROM operations
            JOIN llm_calls ON llm_calls.operation_id = operations.id",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?)
    }))?;
    if left != ("running".to_owned(), "sent".to_owned()) {
        return Err(format!("the next start finds {left:?}, and has nothing to recover").into());
    }
    block_on(Tools::in_folders(OsString::new(), &folder).end_left());
    if fs::read_dir(folder.join("tools"))?.count() > 0 {
        return Err("the next start leaves the folder of the call".into());
    }
    Ok(store.close()?)
}

/// The app gives Chrome 20 s to start. The first Chrome on a new GitHub machine can need longer, so the
/// first one here is not the app's:
/// <https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/52957959124/job/163963524242>.
#[cfg(unix)]
fn start_a_first_chrome() -> Outcome {
    let profile = TempDir::new()?;
    let chrome = installed_at().into_iter().find(|chrome| chrome.is_file());
    let ended = Command::new(chrome.ok_or("this computer has no Google Chrome")?)
        .args(["--headless", "--no-first-run", "--use-mock-keychain"])
        .args(["--disable-updater-scheduler", "--dump-dom", "about:blank"])
        .arg("--disable-features=MacAppCodeSignClone")
        .arg(format!("--user-data-dir={}", profile.path().display()))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if !ended.success() {
        return Err(format!("the first Chrome ended {ended}").into());
    }
    Ok(())
}

/// The lock on Chrome's profile names the process that runs there. A Chrome that the app killed leaves
/// the lock behind, so only the process tells whether Chrome still runs.
#[cfg(unix)]
fn ends_chrome(quit: Quit, screen: &Screen) -> Outcome {
    let home = TempDir::new()?;
    let folder = home.path().join("findsyoujobs");
    leave_operations(&folder)?;
    let mut app = once_ready(the_app_on(&folder, screen)?.env(CHROME, "1").spawn()?)?;
    let lock = fs::read_link(folder.join("chrome-pdf").join("SingletonLock"))
        .map_err(|error| format!("Chrome runs with no lock on its profile: {error}"))?;
    let named = lock.to_str().and_then(|lock| lock.rsplit_once('-'));
    let (_, chrome) = named.ok_or_else(|| format!("{lock:?} names no process"))?;
    let chrome = chrome.parse()?;
    if !runs(chrome)? {
        return Err("Chrome does not run before the quit, so its end proves nothing".into());
    }

    quit(&mut app)?;

    let status = ended(app)?;
    if !status.success() {
        return Err(format!("the app ended {status}").into());
    }
    if runs(chrome)? {
        return Err("the app ended, and its Chrome still runs".into());
    }
    Ok(())
}

#[cfg(unix)]
fn runs(id: u32) -> io::Result<bool> {
    Ok(kill("-0", id).output()?.status.success())
}

#[cfg(unix)]
fn leave_a_test_of_claude(folder: &Path) -> Outcome {
    let store = Store::open(folder)?;
    block_on(store.write(|db| {
        Ok(db.execute_batch(
            r#"INSERT INTO llm_providers (provider, has_key, added_at) VALUES ('claude', 0, 0);
            INSERT INTO operations (id, kind, state, requested_by, created_at, input)
            VALUES ('test', 'llm_test', 'queued', 'user', 0, '{"provider":"claude"}');"#,
        )?)
    }))?;
    Ok(store.close()?)
}

/// A shell whose `PATH` starts with a folder of 1 fake tool.
#[cfg(unix)]
fn fake_tools(home: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let script = |name: &str, lines: &str| {
        let file = home.join(name);
        fs::write(&file, format!("#!/bin/sh\n{lines}\n"))?;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o700))?;
        Ok::<_, io::Error>(file)
    };
    run(Command::new("mkfifo").arg(home.join("alive")))?;
    script(
        "claude",
        r#"if [ "$1" = auth ]; then echo '{"loggedIn":true,"authMethod":"claude.ai"}'; exit; fi
exec 3>"$(dirname "$0")/alive"
sleep 300 &
echo "the child runs" >&3
wait"#,
    )?;
    let path = r#"PATH="$(dirname "$0"):$PATH" exec /bin/sh -c "$2""#;
    Ok(script("shell", path)?)
}

const HELD_MS: i64 = 86_400_000;

fn leave_operations(folder: &Path) -> Outcome {
    let store = Store::open(folder)?;
    block_on(store.write(|db| {
        db.execute("UPDATE app_clock SET running_ms = ?1", [HELD_MS])?;
        db.execute(
            "INSERT INTO operations (id, kind, state, requested_by, created_at)
            VALUES ('cut', 'data_export', 'running', 'user', 0),
                ('queued', 'data_export', 'queued', 'user', 0)",
            [],
        )?;
        Ok(())
    }))?;
    Ok(store.close()?)
}

fn both_operations_ended_after_the_time_the_store_held(folder: &Path) -> Outcome {
    let store = Store::open(folder)?;
    let ended: Vec<(String, Option<String>, bool)> = block_on(store.read(|db| {
        let mut rows = db.prepare(
            "SELECT state, error_code, coalesce(finished_running_ms, 0) >= ?1 FROM operations
            ORDER BY id",
        )?;
        let rows = rows.query_map([HELD_MS], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }))?;
    let expected = [
        ("interrupted".to_owned(), None, true),
        ("failed".to_owned(), Some("unknown_kind".to_owned()), true),
    ];
    if ended != expected {
        return Err(format!("the operations ended as {ended:?}").into());
    }
    Ok(store.close()?)
}

#[expect(
    clippy::disallowed_methods,
    reason = "the wait is on the event, and a broken app fails the test after `limit` instead of hanging it"
)]
fn arrived<T>(events: &mpsc::Receiver<T>, limit: Duration) -> Result<T, mpsc::RecvTimeoutError> {
    events.recv_timeout(limit)
}

fn ended(mut app: Child) -> Result<ExitStatus, Box<dyn Error>> {
    let id = app.id();
    let (done, waiting) = mpsc::channel();
    thread::spawn(move || done.send(app.wait()));
    match arrived(&waiting, WAIT) {
        Ok(status) => Ok(status?),
        Err(_) => {
            run(&mut kill("-KILL", id))?;
            Err(format!("the app still ran after {WAIT:?}").into())
        }
    }
}

fn kill(signal: &str, id: u32) -> Command {
    let mut kill = if cfg!(windows) {
        let mut kill = Command::new("taskkill");
        kill.args(["/F", "/PID"]);
        kill
    } else {
        let mut kill = Command::new("kill");
        kill.arg(signal);
        kill
    };
    kill.arg(id.to_string());
    kill
}

#[cfg(unix)]
fn send(signal: &str, app: &Child) -> Outcome {
    run(&mut kill(signal, app.id()))
}

fn run(command: &mut Command) -> Outcome {
    let output = command.output()?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "{command:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    )
    .into())
}

struct Dock(Option<(Helper, mpsc::Receiver<io::Result<String>>)>);

impl Dock {
    fn watch() -> Result<Self, Box<dyn Error>> {
        if !cfg!(target_os = "macos") {
            return Ok(Self(None));
        }
        let mut listener = Helper(
            Command::new("lsappinfo")
                .args([
                    "listen",
                    "+kLSNotifyApplicationCreation",
                    "+kLSNotifyApplicationTypeChanged",
                    "+kLSNotifyApplicationDeath",
                    "metainfo",
                    "forever",
                ])
                .stdout(Stdio::piped())
                .spawn()?,
        );
        let output = listener.0.stdout.take().ok_or("lsappinfo has no stdout")?;
        let (said, records) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                if said.send(line).is_err() {
                    break;
                }
            }
        });
        #[expect(
            clippy::disallowed_methods,
            reason = "the wait is on lsappinfo's first line, and a silent lsappinfo fails the test after `WAIT` instead of hanging it"
        )]
        while !records.recv_timeout(WAIT)??.contains("sessionID=") {}
        Ok(Self(Some((listener, records))))
    }

    fn stayed_out(&self, id: u32) -> Outcome {
        let Some((_, records)) = &self.0 else {
            return Ok(());
        };
        let pid = format!("\"pid\"={id} ");
        let end = Instant::now() + WAIT;
        let mut app = None;
        loop {
            #[expect(
                clippy::disallowed_methods,
                reason = "the wait is on macOS's next record, and a record that never comes fails the test after `WAIT` instead of hanging it"
            )]
            let waited = records.recv_timeout(end.saturating_duration_since(Instant::now()));
            let record = waited.map_err(|error| {
                format!("macOS never said app {id} started in the background and ended: {error}")
            })??;
            let Some(name) = record
                .split(", ")
                .find(|field| field.starts_with("\"LSASN\"="))
            else {
                continue;
            };
            if record.contains(&pid) && record.contains("\"ApplicationType\"=\"BackgroundOnly\"") {
                app = Some(name.to_owned());
            }
            if app.as_deref() != Some(name) {
                continue;
            }
            if record.contains("\"ApplicationType\"=\"Foreground\"") {
                return Err(format!("macOS showed the app in the Dock: {record}").into());
            }
            if record.starts_with("Notification: kLSNotifyApplicationDeath ") {
                return Ok(());
            }
        }
    }
}
