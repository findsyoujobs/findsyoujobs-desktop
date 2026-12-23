//! Each quit path runs in a child process on the real event loop, because the loop takes the main
//! thread and ends the process. The child's window stays hidden.

use std::collections::BTreeSet;
use std::error::Error;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::Duration;
use std::{env, fs, io, process, thread};

use findsyoujobs_store::{FILE_NAME, Store};
use tauri::plugin::{self, TauriPlugin};
use tauri::{AppHandle, Builder, Manager, RunEvent, Wry};
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

const FOLDER: &str = "FINDSYOUJOBS_QUIT_TEST_FOLDER";
const READY: &str = "the window is ready";
const WAIT: Duration = Duration::from_secs(5);

fn main() -> Outcome {
    match env::var_os(FOLDER) {
        Some(folder) => app(folder),
        None => every_quit_path_leaves_only_the_main_file(),
    }
}

fn app(folder: OsString) -> Outcome {
    let mut context = tauri::generate_context!(test = true);
    for window in &mut context.config_mut().app.windows {
        window.visible = false;
        window.focus = false;
    }
    let builder = Builder::default().plugin(unseen());
    findsyoujobs::start(builder, context, Path::new(&folder))
}

fn unseen() -> TauriPlugin<Wry> {
    plugin::Builder::new("unseen")
        .setup(|_app, _api| {
            #[cfg(target_os = "macos")]
            _app.set_activation_policy(tauri::ActivationPolicy::Prohibited)?;
            Ok(())
        })
        .on_event(|app, event| {
            if let RunEvent::Ready = event {
                let app = app.clone();
                thread::spawn(move || {
                    if let Err(error) = close_when_told(&app) {
                        eprintln!("the child could not close its window: {error}");
                        process::exit(1);
                    }
                });
            }
        })
        .build()
}

fn close_when_told(app: &AppHandle) -> Outcome {
    println!("{READY}");
    if io::stdin().read_line(&mut String::new())? > 0 {
        let window = app.get_webview_window("main").ok_or("no main window")?;
        window.close()?;
    }
    Ok(())
}

type Quit = fn(&mut Child) -> Outcome;

fn every_quit_path_leaves_only_the_main_file() -> Outcome {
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
    let mut failed = 0;
    for (path, quit) in paths {
        let name = format!("r2_42_{}", path.replace(' ', "_"));
        match quits_clean(*quit, &screen) {
            Ok(()) => println!("test {name} ... ok"),
            Err(error) => {
                failed += 1;
                println!("test {name} ... FAILED\n    {error}");
            }
        }
    }
    if failed > 0 {
        return Err(format!("{failed} of {} quit paths failed", paths.len()).into());
    }
    Ok(())
}

fn quits_clean(quit: Quit, screen: &Screen) -> Outcome {
    let home = TempDir::new()?;
    let folder = home.path().join("findsyoujobs");
    let mut app = Command::new(env::current_exe()?)
        .env(FOLDER, &folder)
        .envs(screen.display())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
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

    let status = ended(app)?;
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
    Ok(Store::open(&folder)?.close()?)
}

fn ended(mut app: Child) -> Result<ExitStatus, Box<dyn Error>> {
    let id = app.id();
    let (done, waiting) = mpsc::channel();
    thread::spawn(move || done.send(app.wait()));
    match waiting.recv_timeout(WAIT) {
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

/// On Linux the child draws on its own X server, so the test needs no desktop.
struct Screen(Option<(Child, String)>);

impl Screen {
    fn start() -> Result<Self, Box<dyn Error>> {
        if !cfg!(target_os = "linux") {
            return Ok(Self(None));
        }
        let mut server = Command::new("Xvfb")
            .args(["-displayfd", "1"])
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("Xvfb did not start: {error}"))?;
        let mut number = String::new();
        let output = server.stdout.take().ok_or("Xvfb has no stdout")?;
        BufReader::new(output).read_line(&mut number)?;
        Ok(Self(Some((server, format!(":{}", number.trim())))))
    }

    fn display(&self) -> Option<(&str, &str)> {
        self.0.as_ref().map(|(_, name)| ("DISPLAY", name.as_str()))
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        if let Some((server, _)) = &mut self.0
            && let Err(error) = server.kill().and_then(|()| server.wait())
        {
            eprintln!("Xvfb still runs: {error}");
        }
    }
}
