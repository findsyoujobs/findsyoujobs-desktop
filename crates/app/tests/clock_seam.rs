#![cfg(feature = "test-seams")]

use std::error::Error;
use std::io::{self, Cursor, Read, Write};
use std::process::{Command, Stdio};
use std::time::Duration;
use std::{env, fs, future, thread};

use findsyoujobs::seams::{self, SeamError};
use findsyoujobs_core::clock::{Clock, Deadline};
use findsyoujobs_store::DueAt;
use tauri::async_runtime::block_on;
use tempfile::TempDir;
use tokio::sync::oneshot;

type Outcome = Result<(), Box<dyn Error>>;

const START: i64 = 1_766_448_000_000;
const DAY: Duration = Duration::from_hours(24);
const BROKEN: Deadline = Deadline::lasting(Duration::from_secs(10));

fn started_at(value: &str, lines: &'static str) -> Result<Clock, SeamError> {
    let start = seams::start(Some(value.into()))?;
    Ok(seams::clock(Clock::start(7), start, Cursor::new(lines)))
}

#[test]
fn r1_7_the_clock_seam_is_the_variable_spec_02_names() {
    assert_eq!(seams::CLOCK, "FINDSYOUJOBS_CLOCK");
}

#[test]
fn r1_7_with_no_variable_the_app_keeps_the_computers_clock() -> Outcome {
    let computers = Clock::start(7);
    let before = computers.now();
    let start = seams::start(None)?;
    let clock = seams::clock(computers, start, Cursor::new("move 86400000\n"));
    let now = clock.now();
    assert!((before..=Clock::start(0).now()).contains(&now));
    Ok(())
}

#[test]
fn r2_45_the_variable_sets_the_wall_time_and_keeps_the_running_time() -> Outcome {
    for (value, now) in [("1766448000000", START), ("0", 0), ("-1", -1)] {
        let started_before = Clock::start(7);
        let clock = started_at(value, "")?;
        assert_eq!(clock.now(), now, "{value}");
        let running = clock.running();
        assert!((7..=started_before.running()).contains(&running));
    }
    Ok(())
}

#[test]
fn r2_45_a_start_that_is_no_whole_number_of_ms_is_refused_by_name() {
    for value in ["", " 5", "5 ", "1e3", "12.5", "soon", "9223372036854775808"] {
        assert_eq!(
            started_at(value, "").err().map(|error| error.to_string()),
            Some(format!(
                "FINDSYOUJOBS_CLOCK is {value:?}, which is not a whole number of ms since 1970"
            ))
        );
    }
}

#[cfg(unix)]
#[test]
fn r2_45_a_start_that_is_no_text_is_refused() {
    let value: std::ffi::OsString = std::os::unix::ffi::OsStringExt::from_vec(vec![b'1', 0xff]);
    let refused = seams::start(Some(value.clone()));
    assert!(matches!(refused, Err(SeamError::NotATime(named)) if named == value));
}

#[test]
fn r2_45_each_line_moves_the_clock_as_its_verb_says() -> Outcome {
    for lines in [
        "move 1000\nmove -86400000\nrun 60000\nsleep 5\n",
        "move 1000\r\nmove -86400000\r\nrun 60000\r\nsleep 5",
    ] {
        let (clock, seam) = Clock::seam(START, 7);
        let woken = clock.woken();
        seams::follow(&seam, lines.as_bytes())?;
        assert_eq!(
            (clock.now(), clock.running()),
            (START + 1_000 - 86_400_000 + 60_000 + 5, 60_007)
        );
        block_on(Clock::start(0).within(BROKEN, woken))?;
    }
    Ok(())
}

#[test]
fn r2_45_a_line_that_is_no_clock_line_stops_there_and_is_named() {
    for line in [
        "",
        "jump 5",
        "run",
        "run ",
        "run -5",
        "sleep -1",
        "move",
        "move 1.5",
        "move 9223372036854775808",
        "run 18446744073709551616",
        "run 5 6",
        "RUN 5",
        " run 5",
        "run  5",
    ] {
        let (clock, seam) = Clock::seam(START, 0);
        let lines = format!("run 1\n{line}\nrun 2\n");
        let refused = seams::follow(&seam, lines.as_bytes());
        assert_eq!(
            refused.err().map(|error| error.to_string()),
            Some(format!(
                "{line:?} is no clock line, which is move, run or sleep and a number of ms"
            ))
        );
        assert_eq!(clock.now(), START + 1, "{line:?}");
    }
}

#[test]
fn r2_45_a_line_that_can_not_be_read_stops_there() {
    let (clock, seam) = Clock::seam(START, 0);
    let refused = seams::follow(&seam, b"run 1\nrun \xff\nrun 2\n".as_slice());
    assert!(matches!(refused, Err(SeamError::UnreadableLine(_))));
    assert_eq!(clock.now(), START + 1);
}

#[test]
fn r2_45_the_app_follows_the_lines_as_they_come() -> Outcome {
    let (lines, mut rig) = io::pipe()?;
    let clock = seams::clock(Clock::start(0), Some(START), io::BufReader::new(lines));
    for hour in 1..=3 {
        writeln!(rig, "run 3600000")?;
        let due = START + hour * 3_600_000;
        let wait = clock.until(DueAt::at(due, DAY));
        block_on(Clock::start(0).within(BROKEN, wait))?;
        assert_eq!(clock.now(), due);
    }
    Ok(())
}

#[test]
fn r2_45_a_wrong_line_ends_the_app_with_its_name() -> Outcome {
    const CHILD: &str = "FINDSYOUJOBS_CLOCK_SEAM_TEST_CHILD";
    if env::var_os(CHILD).is_some() {
        started_at("0", "jump 5\n")?;
        let never = future::poll_fn(|_| std::task::Poll::<()>::Pending);
        return Ok(block_on(Clock::start(0).within(BROKEN, never))?);
    }
    let child = Command::new(env::current_exe()?)
        .args([
            "--exact",
            "r2_45_a_wrong_line_ends_the_app_with_its_name",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .output()?;
    let said = String::from_utf8(child.stderr)?;
    assert_eq!(child.status.code(), Some(1), "{said}");
    assert!(said.contains("\"jump 5\" is no clock line"), "{said}");
    Ok(())
}

#[test]
fn r2_45_the_app_itself_refuses_a_start_that_is_no_time() -> Outcome {
    let home = TempDir::new()?;
    let mut app = Command::new(env!("CARGO_BIN_EXE_findsyoujobs"))
        .env("HOME", home.path())
        .env_remove("XDG_DATA_HOME")
        .env(seams::CLOCK, "soon")
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stderr = app.stderr.take().ok_or("the app has no stderr")?;
    let (done, ended) = oneshot::channel();
    thread::spawn(move || {
        let mut said = String::new();
        done.send(stderr.read_to_string(&mut said).map(|_| said))
    });
    let Ok(said) = block_on(Clock::start(0).within(BROKEN, ended)) else {
        app.kill()?;
        app.wait()?;
        return Err("the app did not refuse FINDSYOUJOBS_CLOCK within 10 s".into());
    };
    let said = said??;
    assert_eq!(app.wait()?.code(), Some(1), "{said}");
    assert!(said.contains("NotATime(\"soon\")"), "{said}");
    if cfg!(unix) {
        let data = if cfg!(target_os = "macos") {
            "Library/Application Support/findsyoujobs/dev"
        } else {
            ".local/share/findsyoujobs/dev"
        };
        let mut made: Vec<_> = fs::read_dir(home.path().join(data))?
            .map(|file| file.map(|file| file.file_name()))
            .collect::<io::Result<_>>()?;
        made.sort();
        assert_eq!(made, ["instance.lock", "starting.lock"]);
    }
    Ok(())
}
