//! Each quit path runs in a child process on the real event loop, because the loop takes the main
//! thread and ends the process. The child's window stays hidden. The child finds 1 operation that an
//! app before it left running, and 1 queued of a kind this app lacks. It is ready once the window
//! heard how the queued one ended.

use std::collections::BTreeSet;
use std::error::Error;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use std::{env, fs, io, process, thread};

use findsyoujobs::CORE_EVENT;
use findsyoujobs_store::{FILE_NAME, Store};
use tauri::async_runtime::block_on;
use tauri::plugin::{self, TauriPlugin};
use tauri::{App, AppHandle, Builder, Listener, Manager, RunEvent, Wry};
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

const FOLDER: &str = "FINDSYOUJOBS_QUIT_TEST_FOLDER";
const READY: &str = "the window is ready";
const WAIT: Duration = Duration::from_secs(5);

fn main() -> Outcome {
    match env::var_os(FOLDER) {
        Some(folder) => app(folder),
        None => every_quit_path_leaves_only_the_main_file_and_no_app_starts_before_it_recovers(),
    }
}

fn app(folder: OsString) -> Outcome {
    let mut context = tauri::generate_context!(test = true);
    for window in &mut context.config_mut().app.windows {
        window.visible = false;
        window.focus = false;
    }
    let builder = Builder::default().plugin(closer());
    findsyoujobs::start(builder, context, Path::new(&folder), keep_out_of_the_dock)
}

fn keep_out_of_the_dock(_app: &mut App) {
    #[cfg(target_os = "macos")]
    _app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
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
    arrived(ended).map_err(|error| format!("the queued operation did not end: {error}"))?;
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
        .envs(screen.display())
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
    let mut app = the_app_on(&folder, screen)?.spawn()?;
    let mut said = String::new();
    let output = app.stdout.take().ok_or("the child has no stdout")?;
    BufReader::new(output).read_line(&mut said)?;
    if said.trim() != READY {
        return Err(format!("the child said {said:?} and ended {}", ended(app)?).into());
    }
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
    reason = "the wait is on the event, and a broken app fails the test after 5 s instead of hanging it"
)]
fn arrived<T>(events: &mpsc::Receiver<T>) -> Result<T, mpsc::RecvTimeoutError> {
    events.recv_timeout(WAIT)
}

fn ended(mut app: Child) -> Result<ExitStatus, Box<dyn Error>> {
    let id = app.id();
    let (done, waiting) = mpsc::channel();
    thread::spawn(move || done.send(app.wait()));
    match arrived(&waiting) {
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

struct Helper(Child);

impl Drop for Helper {
    fn drop(&mut self) {
        if let Err(error) = self.0.kill().and_then(|()| self.0.wait()) {
            eprintln!("a helper process still runs: {error}");
        }
    }
}

/// On Linux the child draws on its own X server, so the test needs no desktop.
struct Screen(Option<(Helper, String)>);

impl Screen {
    fn start() -> Result<Self, Box<dyn Error>> {
        if !cfg!(target_os = "linux") {
            return Ok(Self(None));
        }
        let mut server = Helper(
            Command::new("Xvfb")
                .args(["-displayfd", "1"])
                .stdout(Stdio::piped())
                .spawn()
                .map_err(|error| format!("Xvfb did not start: {error}"))?,
        );
        let mut number = String::new();
        let output = server.0.stdout.take().ok_or("Xvfb has no stdout")?;
        BufReader::new(output).read_line(&mut number)?;
        Ok(Self(Some((server, format!(":{}", number.trim())))))
    }

    fn display(&self) -> Option<(&str, &str)> {
        self.0.as_ref().map(|(_, name)| ("DISPLAY", name.as_str()))
    }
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
            reason = "the wait is on lsappinfo's first line, and a silent lsappinfo fails the test after 5 s instead of hanging it"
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
                reason = "the wait is on macOS's next record, and a record that never comes fails the test after 5 s instead of hanging it"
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
