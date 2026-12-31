#[path = "../listed/mod.rs"]
mod listed;
#[path = "../real_window/mod.rs"]
mod real_window;
#[path = "../../../sources/tests/sources/server.rs"]
#[expect(
    dead_code,
    reason = "the board readers' own tests use the rest of this server"
)]
mod server;
#[cfg(target_os = "linux")]
#[path = "wayland.rs"]
mod wayland;

use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::{env, fs, process};

use findsyoujobs_core::browser::installed_at;
use findsyoujobs_core::clock::{Clock, Deadline};
use findsyoujobs_core::dispatch::Dispatcher;
use findsyoujobs_core::seams::{CHROME, CLOCK};
use findsyoujobs_store::Store;
use listed::has_listed;
use real_window::{HANG, Screen, keep_out_of_the_dock, unseen_context};
use serde_json::{Value, json};
use server::{Answer, Request, Server, reply};
use tauri::async_runtime::{block_on, spawn};
use tauri::plugin::{self, TauriPlugin};
use tauri::{AppHandle, Builder, Manager, RunEvent, Wry};
use tempfile::TempDir;
use tokio::process::Command;

type Outcome = Result<(), Box<dyn Error>>;

const TEST: &str = "r9_3_the_app_names_the_main_display_to_the_chrome_that_reads_a_job_board";
const FOLDER: &str = "FINDSYOUJOBS_JOB_BOARD_TEST_FOLDER";
/// 2026-12-31 at 00:00 UTC, the day of the recordings.
const RECORDED: &str = "1798675200000";
const JOB: &str = "/jobs/ai-software-engineer-investment-management-c-net-angular/57716391";

pub fn main() -> Outcome {
    if let Some(folder) = env::var_os(FOLDER) {
        return app(folder);
    }
    if has_listed(TEST) {
        return Ok(());
    }
    block_on(the_app_reads_reed(Screen::start()?.env()))?;
    #[cfg(target_os = "linux")]
    block_on(the_app_reads_reed(wayland::Wayland::start()?.env()))
        .map_err(|error| format!("on Wayland: {error}"))?;
    println!("test {TEST} ... ok");
    Ok(())
}

fn app(folder: OsString) -> Outcome {
    findsyoujobs::start(
        Builder::default().plugin(scans_at_ready()),
        unseen_context(),
        Path::new(&folder),
        findsyoujobs::main_display,
        keep_out_of_the_dock,
    )
}

fn scans_at_ready() -> TauriPlugin<Wry> {
    plugin::Builder::new("scans-at-ready")
        .on_event(|app, event| {
            if let RunEvent::Ready = event {
                let app = app.clone();
                spawn(async move {
                    match first_job(&app).await {
                        Ok(job) => {
                            println!("{job}");
                            app.exit(0);
                        }
                        Err(error) => {
                            eprintln!("the app read no job: {error}");
                            process::exit(1);
                        }
                    }
                });
            }
        })
        .build()
}

/// The first job that a scan of Reed for a software engineer in London finds.
async fn first_job(app: &AppHandle) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let core = app.state::<Dispatcher>();
    let london = json!([{ "geonames_id": 2_643_743, "label": "London", "kind": "city" }]);
    for wanted in [
        json!({ "titles": ["Software Engineer"] }),
        json!({ "places": london }),
    ] {
        core.dispatch("prefs.save", wanted).await?;
    }
    let boards = core.dispatch("sources.list", json!({})).await?["job_boards"].take();
    for board in boards.as_array().into_iter().flatten() {
        let source = &board["source"];
        let is_enabled = source == "reed";
        let switch = json!({ "source": source, "is_enabled": is_enabled });
        core.dispatch("sources.set_enabled", switch).await?;
    }
    let mut events = core.subscribe();
    let asked = core.dispatch("scan.run", json!({})).await?;
    loop {
        let event = serde_json::to_value(events.recv().await?)?;
        let runs = event["state"] == "queued" || event["state"] == "running";
        if event["id"] == asked["id"] && !runs {
            break;
        }
    }
    let sources = core.dispatch("sources.list", json!({})).await?;
    let unread = &sources["last_scan"]["unread"];
    if *unread != json!([]) {
        return Err(format!("the scan left out {unread}").into());
    }
    let list = core.dispatch("jobs.list", json!({ "tab": "all" })).await?;
    let first = json!({ "id": list["jobs"][0]["id"] });
    Ok(core.dispatch("jobs.get", first).await?)
}

async fn the_app_reads_reed(
    screen: impl IntoIterator<Item = (&str, impl AsRef<OsStr>)>,
) -> Outcome {
    let reed = Server::tls(&["www.reed.co.uk"], |request| match request.path.as_str() {
        _ if is_headless(request) => reply(403, &[], b"no"),
        path if path.starts_with(JOB) => page("reed-detail.html"),
        path if path.starts_with("/jobs?") => page("reed.html"),
        _ => reply(404, &[], b"not here"),
    })
    .await?;
    let home = TempDir::new()?;
    let folder = home.path().join("findsyoujobs");
    let store = Store::open(&folder)?;
    store
        .write(|db| Ok(db.execute("DELETE FROM sources", [])?))
        .await?;
    store.close()?;

    let app = Command::new(env::current_exe()?)
        .env(FOLDER, &folder)
        .env(CLOCK, RECORDED)
        .env(CHROME, chrome_on(&reed, home.path())?)
        .envs(screen)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let ended = Clock::start(0)
        .within(Deadline::lasting(HANG), app.wait_with_output())
        .await??;

    assert!(ended.status.success(), "the app ended {}", ended.status);
    let job: Value = serde_json::from_slice(&ended.stdout)?;
    assert_eq!(job["company"], "Akkodis");
    let text = job["description"].to_string();
    assert!(text.contains("RESTful APIs and microservices"), "{text}");
    let searches = reed
        .seen()
        .into_iter()
        .filter(|page| page.path.starts_with("/jobs?"));
    let headless: Vec<bool> = searches.map(|page| is_headless(&page)).collect();
    assert!(headless.starts_with(&[true, false]), "{headless:?}");
    Ok(())
}

fn is_headless(request: &Request) -> bool {
    let agent = request.headers.get("user-agent");
    agent.is_some_and(|agent| agent.contains("HeadlessChrome"))
}

fn page(name: &str) -> Answer {
    let root = env!("CARGO_MANIFEST_DIR");
    let kind = [("content-type", "text/html; charset=utf-8")];
    match fs::read(format!("{root}/../../fixtures/sources/boards/{name}")) {
        Ok(page) => reply(200, &kind, &page),
        Err(error) => reply(500, &[], error.to_string().as_bytes()),
    }
}

/// The computer's Chrome, which finds `server` at every address of Reed, and no other site.
fn chrome_on(server: &Server, home: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let installed = installed_at().into_iter().find(|chrome| chrome.exists());
    let chrome = installed.ok_or("this computer has no Google Chrome")?;
    let file = home.join("chrome");
    let script = format!(
        "#!/bin/sh\nexec '{}' \"$@\" --ignore-certificate-errors '--host-resolver-rules=MAP www.reed.co.uk {}, MAP * ~NOTFOUND'\n",
        chrome.display(),
        server.address
    );
    fs::write(&file, script)?;
    fs::set_permissions(&file, fs::Permissions::from_mode(0o700))?;
    Ok(file)
}
