//! The QA launcher of the project skill `verify-findsyoujobs`.
//!
//! With `FINDSYOUJOBS_QA_FOLDER` set, it runs the app on that data folder through
//! `findsyoujobs::start`, the function the shipped binary calls, and opens a door: a port on this
//! machine that runs 1 script in the window's page per connection and sends back its value. The
//! door opens when the page has loaded, since a webview answers no script before that. The
//! app takes no focus and no Dock icon. All of the window but a 2 point strip sits past the right
//! edge of the screen, because a window with nothing on screen counts as hidden and stops painting.
//! It turns the dialogs of the macOS keychain off for its own process.
//!
//! With the variable unset, it is the test of that door and of the skill's `driver.js`. A
//! `cargo test` build embeds no UI, and a webview whose page never loaded answers no script. So the
//! test serves an empty page, opens it in place of the UI with `FINDSYOUJOBS_QA_PAGE`, and builds
//! its own controls there. The test's window stays hidden, except on Linux. GTK gives a hidden
//! window no size, so there it shows on the test's own X server.

mod listed;
#[expect(
    dead_code,
    reason = "the launcher sets up its own window, so this file needs only the X server"
)]
mod real_window;

use std::error::Error;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Once, mpsc};
use std::time::{Duration, Instant};
use std::{env, io, process, thread};

use listed::has_listed;
use real_window::{Helper, Screen};
#[cfg(target_os = "macos")]
use security_framework::os::macos::keychain::SecKeychain;
use serde_json::{Value, json};
use tauri::plugin::{self, TauriPlugin};
use tauri::webview::PageLoadEvent;
use tauri::{App, AppHandle, Builder, Manager, PhysicalPosition, WebviewWindow, Wry};
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

const FOLDER: &str = "FINDSYOUJOBS_QA_FOLDER";
const PAGE: &str = "FINDSYOUJOBS_QA_PAGE";
const EMPTY_PAGE: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n<!doctype html><html><head><title>QA</title></head><body></body></html>";
const DOOR: &str = "door ";
const DRIVER: &str = include_str!("../../../.claude/skills/verify-findsyoujobs/driver.js");
const PAST_EVERY_SCREEN: f64 = 100_000.0;
const STRIP_ON_SCREEN: f64 = 2.0;
const WAIT: Duration = Duration::from_secs(30);

fn main() -> Outcome {
    match env::var_os(FOLDER) {
        Some(folder) => app(folder),
        None if has_listed("the_door_runs_the_driver_on_a_page") => Ok(()),
        None => the_door_runs_the_driver_on_a_page(),
    }
}

fn app(folder: OsString) -> Outcome {
    #[cfg(target_os = "macos")]
    let _no_dialog = SecKeychain::disable_user_interaction()?;
    let mut context = tauri::generate_context!(test = true);
    let page = env::var(PAGE).ok().map(|page| page.parse()).transpose()?;
    let in_a_test = page.is_some();
    if in_a_test {
        context.config_mut().build.dev_url = page;
    }
    for window in &mut context.config_mut().app.windows {
        window.focus = false;
        window.visible = !in_a_test || cfg!(target_os = "linux");
        window.visible_on_all_workspaces = true;
        window.x = Some(PAST_EVERY_SCREEN);
        window.y = Some(0.0);
    }
    let builder = Builder::default().plugin(door());
    #[cfg(target_os = "macos")]
    let builder = builder.activate_ignoring_other_apps(false);
    findsyoujobs::start(
        builder,
        context,
        Path::new(&folder),
        findsyoujobs::main_display,
        stay_out_of_the_dock,
    )
}

fn stay_out_of_the_dock(_app: &mut App) {
    #[cfg(target_os = "macos")]
    _app.set_activation_policy(tauri::ActivationPolicy::Accessory);
}

fn door() -> TauriPlugin<Wry> {
    let opened = Once::new();
    plugin::Builder::new("qa-door")
        .on_page_load(move |webview, load| {
            eprintln!("the page {} {:?}", load.url(), load.event());
            if load.event() == PageLoadEvent::Finished {
                let app = webview.app_handle().clone();
                opened.call_once(|| {
                    thread::spawn(move || {
                        if let Err(error) = serve(&app) {
                            eprintln!("the door could not open: {error}");
                            process::exit(1);
                        }
                    });
                });
            }
        })
        .build()
}

fn serve(app: &AppHandle) -> Outcome {
    let window = app
        .get_webview_window("main")
        .ok_or("the app has no main window")?;
    park_at_the_right_edge(&window)?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    println!("{DOOR}{}", listener.local_addr()?.port());
    for visitor in listener.incoming() {
        if let Err(error) = answer(&window, visitor?) {
            eprintln!("the door sent a visitor no answer: {error}");
        }
    }
    Ok(())
}

fn park_at_the_right_edge(window: &WebviewWindow) -> Outcome {
    let mut rightmost = None;
    for screen in window.available_monitors()? {
        let right = screen.position().x + i32::try_from(screen.size().width)?;
        if rightmost.as_ref().is_none_or(|(edge, _)| right > *edge) {
            rightmost = Some((right, screen));
        }
    }
    let (right, screen) = rightmost.ok_or("the machine has no screen")?;
    let strip = (STRIP_ON_SCREEN * screen.scale_factor()).round() as i32;
    let quarter_down = screen.position().y + i32::try_from(screen.size().height / 4)?;
    window.set_position(PhysicalPosition::new(right - strip, quarter_down))?;
    window.set_always_on_top(true)?;
    Ok(())
}

fn answer(window: &WebviewWindow, mut visitor: TcpStream) -> Outcome {
    let mut script = String::new();
    visitor.read_to_string(&mut script)?;
    let (value, answered) = mpsc::channel();
    window.eval_with_callback(script, move |answer| {
        if value.send(answer).is_err() {
            eprintln!("the page answered after its visitor left");
        }
    })?;
    visitor.write_all(answered.recv()?.as_bytes())?;
    Ok(())
}

fn first_line(app: &mut Child) -> Result<String, Box<dyn Error>> {
    let output = app.stdout.take().ok_or("the app has no stdout")?;
    let (said, heard) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        said.send(BufReader::new(output).read_line(&mut line).map(|_| line))
    });
    #[expect(
        clippy::disallowed_methods,
        reason = "the wait is on the app's first line, and an app that never writes it fails the test after 30 s instead of hanging it"
    )]
    let line = heard.recv_timeout(WAIT);
    let line = line.map_err(|error| format!("the app wrote no line in {WAIT:?}: {error}"))??;
    Ok(line.trim().to_owned())
}

fn serve_an_empty_page() -> Result<String, Box<dyn Error>> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let address = format!("http://{}/", listener.local_addr()?);
    thread::spawn(move || {
        for reader in listener.incoming() {
            thread::spawn(move || {
                if let Err(error) = reader.and_then(send_the_empty_page) {
                    eprintln!("the test could not serve its empty page: {error}");
                }
            });
        }
    });
    Ok(address)
}

fn send_the_empty_page(mut reader: TcpStream) -> io::Result<()> {
    let mut lines = BufReader::new(&reader).lines();
    while lines
        .next()
        .transpose()?
        .is_some_and(|line| !line.is_empty())
    {}
    reader.write_all(EMPTY_PAGE.as_bytes())
}

fn ask(port: u16, script: &str) -> Result<Value, Box<dyn Error>> {
    let mut door = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
    door.set_read_timeout(Some(WAIT))?;
    door.write_all(script.as_bytes())?;
    door.shutdown(Shutdown::Write)?;
    let mut answer = String::new();
    door.read_to_string(&mut answer)?;
    Ok(serde_json::from_str(&answer)?)
}

fn drive(port: u16, verb: &str, args: &Value) -> Result<Value, Box<dyn Error>> {
    let script =
        format!("(() => {{\n{DRIVER}\nreturn JSON.stringify(run({verb:?}, {args}));\n}})()");
    let Value::String(answer) = ask(port, &script)? else {
        return Err(format!("the driver's {verb} answered no text").into());
    };
    Ok(serde_json::from_str(&answer)?)
}

/// What the app's own core answers to an action that the driver starts.
fn core(port: u16, name: &str, input: &Value) -> Result<Value, Box<dyn Error>> {
    let call = json!({"id": format!("{name} {input}"), "name": name, "input": input});
    let asked = Instant::now();
    while asked.elapsed() < WAIT {
        let answer = drive(port, "core", &call)?["core"].take();
        if answer["pending"] != true {
            return Ok(answer);
        }
    }
    Err(format!("the core did not answer {name} in {WAIT:?}").into())
}

const CONTROLS: &str = r#"
document.documentElement.lang = "en";
document.body.innerHTML = `
  <nav aria-label="Screens">
    <div><span>finds you jobs<span>.</span></span><p>Since 2026</p></div>
    <button aria-label="Settings" aria-current="page"><svg aria-hidden="true"></svg>Gear</button>
  </nav>
  <main>
    <h2>Fixture</h2>
    <label for="name">Name</label> <input id="name">
    <label>Theme <select id="theme"><option>Light</option><option>Dark</option></select></label>
    <label>Photo <input type="file" id="photo" style="opacity: 0"></label>
    <button id="count">Count</button>
    <button disabled>Off</button>
    <div style="position: relative; width: 120px">
      <button>Under</button>
      <div style="position: absolute; inset: 0"></div>
    </div>
    <div style="position: relative; width: 120px">
      <label>Shade <select><option>Blue</option><option>Red</option></select></label>
      <div style="position: absolute; inset: 0"></div>
    </div>
    <fieldset disabled><button>Locked</button></fieldset>
    <div style="overflow: hidden; height: 20px"><div style="height: 3000px"></div><button>Deep</button></div>
    <button style="display: none">Unseen</button>
    <button>Twin</button> <button>Twin</button>
    <details><summary>Rest</summary><button>Inside</button></details>
    <p id="echo"></p>
    <div id="root" aria-busy="true"><i></i></div>
  </main>`;
const root = document.getElementById("root");
const echo = document.getElementById("echo");
let clicks = 0;
document.getElementById("count").addEventListener("click", (event) => {
  clicks += 1;
  event.target.textContent = `Clicked ${clicks}`;
});
const twins = [...document.querySelectorAll("button")].filter((button) => button.textContent === "Twin");
twins.forEach((twin, at) => {
  twin.addEventListener("click", () => {
    echo.textContent = `pressed twin ${at + 1}`;
  });
});
document.getElementById("name").addEventListener("input", (event) => {
  echo.textContent = `typed ${event.target.value}`;
});
document.getElementById("theme").addEventListener("change", (event) => {
  echo.textContent = `picked ${event.target.value}`;
});
document.getElementById("photo").addEventListener("change", (event) => {
  const [file] = event.target.files;
  echo.textContent = `holds ${file.name}, ${file.size} bytes`;
});
document.body.animate([{ opacity: 1 }], { duration: 1000, iterations: Infinity });
document.body.animate([{ opacity: 1 }], { duration: 1000000 });
document.addEventListener("keydown", (event) => {
  echo.textContent = `pressed ${event.key}`;
  if (event.key === "F2") {
    echo.setAttribute("role", "alert");
    root.removeAttribute("aria-busy");
    root.replaceChildren();
    Object.defineProperty(document, "visibilityState", { value: "hidden" });
  }
});
"built"
"#;

const FIRST_SNAPSHOT: &str = r#"- navigation "Screens"
  - text "finds you jobs. Since 2026"
  - button "Settings" [current=page]
- main
  - heading "Fixture" [level=2]
  - text "Name"
  - textbox "Name"
  - text "Theme"
  - combobox "Theme" [value="Light"]
    - option "Light" [selected]
    - option "Dark"
  - text "Photo"
  - button "Photo"
  - button "Count"
  - button "Off" [disabled]
  - button "Under"
  - text "Shade"
  - combobox "Shade" [value="Blue"]
    - option "Blue" [selected]
    - option "Red"
  - group [disabled]
    - button "Locked" [disabled]
  - button "Deep"
  - button "Twin"
  - button "Twin"
  - button "Rest" [collapsed]
"#;

type Case = (&'static str, &'static str, Value, fn(&Value) -> bool);

fn fails_with(answer: &Value, words: &str) -> bool {
    answer["ok"] == false && answer["error"].as_str().is_some_and(|e| e.contains(words))
}

fn snapshot_has(answer: &Value, line: &str) -> bool {
    answer["ok"] == true
        && answer["snapshot"]
            .as_str()
            .is_some_and(|s| s.contains(line))
}

fn cases() -> Vec<Case> {
    vec![
        (
            "the_snapshot_names_each_control_by_role_and_name_and_leaves_out_what_no_one_sees",
            "snapshot",
            json!({}),
            |answer| answer["snapshot"] == FIRST_SNAPSHOT,
        ),
        (
            "a_click_runs_the_buttons_handler",
            "click",
            json!({"role": "button", "name": "Count"}),
            |answer| snapshot_has(answer, "- button \"Clicked 1\"\n"),
        ),
        (
            "a_click_on_a_summary_opens_its_details",
            "click",
            json!({"role": "button", "name": "Rest"}),
            |answer| {
                snapshot_has(answer, "- button \"Rest\" [expanded]\n")
                    && snapshot_has(answer, "- button \"Inside\"\n")
            },
        ),
        (
            "a_click_on_a_disabled_button_fails",
            "click",
            json!({"role": "button", "name": "Off"}),
            |answer| fails_with(answer, "is disabled"),
        ),
        (
            "a_click_on_a_covered_button_fails_and_names_the_cover",
            "click",
            json!({"role": "button", "name": "Under"}),
            |answer| fails_with(answer, "is covered by <div"),
        ),
        (
            "a_click_on_a_button_in_a_disabled_group_fails",
            "click",
            json!({"role": "button", "name": "Locked"}),
            |answer| fails_with(answer, "is disabled"),
        ),
        (
            "a_click_on_a_button_no_user_can_scroll_to_fails",
            "click",
            json!({"role": "button", "name": "Deep"}),
            |answer| fails_with(answer, "lies where no user can scroll to"),
        ),
        (
            "a_select_on_a_covered_list_fails_and_names_the_cover",
            "select",
            json!({"role": "combobox", "name": "Shade", "option": "Red"}),
            |answer| fails_with(answer, "is covered by <div"),
        ),
        (
            "a_button_no_one_sees_is_not_found",
            "click",
            json!({"role": "button", "name": "Unseen"}),
            |answer| fails_with(answer, "no element is a button named \"Unseen\""),
        ),
        (
            "2_buttons_with_1_name_fail_the_click",
            "click",
            json!({"role": "button", "name": "Twin"}),
            |answer| fails_with(answer, "2 elements are a button named \"Twin\""),
        ),
        (
            "a_click_on_the_first_of_2_buttons_with_1_name_presses_that_one",
            "click",
            json!({"role": "button", "name": "Twin", "first": true}),
            |answer| snapshot_has(answer, "- text \"pressed twin 1\"\n"),
        ),
        (
            "a_fill_types_into_the_field_and_the_page_hears_it",
            "fill",
            json!({"role": "textbox", "name": "Name", "value": "Asha"}),
            |answer| {
                snapshot_has(answer, "- textbox \"Name\" [value=\"Asha\"]\n")
                    && snapshot_has(answer, "- text \"typed Asha\"\n")
            },
        ),
        (
            "a_fill_of_a_button_fails",
            "fill",
            json!({"role": "button", "name": "Clicked 1", "value": "x"}),
            |answer| fails_with(answer, "takes no text"),
        ),
        (
            "a_select_picks_the_option_and_the_page_hears_it",
            "select",
            json!({"role": "combobox", "name": "Theme", "option": "Dark"}),
            |answer| {
                snapshot_has(answer, "- combobox \"Theme\" [value=\"Dark\"]\n")
                    && snapshot_has(answer, "- text \"picked Dark\"\n")
            },
        ),
        (
            "a_select_of_an_option_the_list_lacks_fails_and_names_the_options",
            "select",
            json!({"role": "combobox", "name": "Theme", "option": "Sepia"}),
            |answer| {
                fails_with(
                    answer,
                    "has no option \"Sepia\". It has \"Light\", \"Dark\"",
                )
            },
        ),
        (
            "an_upload_hands_the_file_to_the_picker_and_the_page_hears_it",
            "upload",
            json!({"role": "button", "name": "Photo", "filename": "asha.pdf", "bytes": "AP8="}),
            |answer| snapshot_has(answer, "- text \"holds asha.pdf, 2 bytes\"\n"),
        ),
        (
            "an_upload_to_a_button_that_picks_no_file_fails",
            "upload",
            json!({"role": "button", "name": "Clicked 1", "filename": "asha.pdf", "bytes": ""}),
            |answer| fails_with(answer, "picks no file"),
        ),
        (
            "a_press_sends_the_key_to_the_page",
            "press",
            json!({"key": "Escape"}),
            |answer| snapshot_has(answer, "- text \"pressed Escape\"\n"),
        ),
        (
            "the_state_says_the_page_is_mounted_and_busy_and_counts_the_animations_that_will_end",
            "state",
            json!({}),
            |answer| {
                let state = &answer["state"];
                state["mounted"] == true
                    && state["busy"] == true
                    && state["alert"].is_null()
                    && state["moving"] == 1
            },
        ),
        (
            "a_press_can_change_the_page",
            "press",
            json!({"key": "F2"}),
            |answer| snapshot_has(answer, "- alert\n"),
        ),
        (
            "the_state_follows_the_page_and_quotes_its_alert",
            "state",
            json!({}),
            |answer| {
                let state = &answer["state"];
                state["visibility"] == "hidden"
                    && state["mounted"] == false
                    && state["busy"] == false
                    && state["alert"] == "pressed F2"
            },
        ),
        (
            "a_verb_the_driver_lacks_fails",
            "set",
            json!({}),
            |answer| fails_with(answer, "no verb \"set\""),
        ),
    ]
}

type Told = (&'static str, &'static str, Value, fn(&Value) -> bool);

fn told_by_the_core() -> [Told; 3] {
    [
        (
            "r11_46_the_stop_before_submit_goes_on_in_the_running_app",
            "settings.update",
            json!({"stops_before_submit": true}),
            |answer| answer["value"]["stops_before_submit"] == true,
        ),
        (
            "r11_46_the_running_app_says_that_the_stop_is_on",
            "settings.get",
            json!({}),
            |answer| answer["value"]["stops_before_submit"] == true,
        ),
        (
            "a_setting_that_the_app_lacks_is_an_error",
            "settings.update",
            json!({"stops_before_the_end": true}),
            |answer| {
                let error = answer["error"].as_str();
                error.is_some_and(|error| error.contains("stops_before_the_end"))
            },
        ),
    ]
}

fn the_door_runs_the_driver_on_a_page() -> Outcome {
    let screen = Screen::start()?;
    let home = TempDir::new()?;
    let app = Command::new(env::current_exe()?)
        .env(FOLDER, home.path().join("findsyoujobs"))
        .env(PAGE, serve_an_empty_page()?)
        .envs(screen.env())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut app = Helper(app);
    let said = first_line(&mut app.0)?;
    let port: u16 = said
        .strip_prefix(DOOR)
        .ok_or(format!("the app said {said:?} and no door"))?
        .parse()?;
    if ask(port, CONTROLS)? != "built" {
        return Err("the door did not build the page".into());
    }
    let cases = cases();
    let mut failed = 0;
    for (name, verb, args, holds) in &cases {
        let answer = drive(port, verb, args)?;
        if holds(&answer) {
            println!("test {name} ... ok");
        } else {
            failed += 1;
            println!("test {name} ... FAILED\n    {verb} {args} answered {answer:#}");
        }
    }
    let told = told_by_the_core();
    for (name, action, input, holds) in &told {
        let answer = core(port, action, input)?;
        if holds(&answer) {
            println!("test {name} ... ok");
        } else {
            failed += 1;
            println!("test {name} ... FAILED\n    {action} {input} answered {answer:#}");
        }
    }
    if failed > 0 {
        let all = cases.len() + told.len();
        return Err(format!("{failed} of {all} driver cases failed").into());
    }
    Ok(())
}
