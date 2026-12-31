//! The folder that `claude` starts in: it goes once the tool ended, and a folder that can't go keeps the
//! file that names it for the next start of the app.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde_json::{Value, json};
use tokio::net::TcpListener;

use crate::rig::{CLAUDE, Outcome, REPLY, Rig, answer, call, lines, soon};

/// A tool that says `out` only once `done` is dropped, and what it was started with.
struct Waiting {
    start: Value,
    done: tokio::net::TcpStream,
}

impl Waiting {
    fn install(rig: &Rig, door: &TcpListener, out: &str) -> Outcome {
        let mut run = call(out);
        run["alive"] = json!(door.local_addr()?.to_string());
        run["waits"] = json!(true);
        rig.folder.install(CLAUDE, &json!([run]))?;
        Ok(())
    }

    async fn at(rig: &Rig, door: &TcpListener) -> Result<Self, Box<dyn Error>> {
        let (done, _) = soon(door.accept()).await??;
        let start = rig.folder.started(CLAUDE, "-p").await?;
        Ok(Self { start, done })
    }

    fn folder(&self) -> Result<PathBuf, Box<dyn Error>> {
        Ok(self.start["folder"].as_str().ok_or("no folder")?.into())
    }
}

/// Keeps the system from removing `folder`: on Windows by an open file, as a program that still runs
/// does, and elsewhere by a folder in it that no one may change.
struct Held {
    #[cfg(windows)]
    _open: fs::File,
    #[cfg(unix)]
    locked: PathBuf,
}

impl Held {
    #[cfg(windows)]
    fn new(folder: &Path) -> io::Result<Self> {
        let mut file = fs::OpenOptions::new();
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut file, 0);
        let _open = file.write(true).create(true).open(folder.join("held"))?;
        Ok(Self { _open })
    }

    #[cfg(unix)]
    fn new(folder: &Path) -> io::Result<Self> {
        let locked = folder.join("held");
        fs::create_dir(&locked)?;
        fs::write(locked.join("file"), "")?;
        let held = Self { locked };
        held.may_change(0o500)?;
        Ok(held)
    }

    #[cfg(unix)]
    fn may_change(&self, mode: u32) -> io::Result<()> {
        let mode = std::os::unix::fs::PermissionsExt::from_mode(mode);
        fs::set_permissions(&self.locked, mode)
    }

    fn let_go(self) -> io::Result<()> {
        #[cfg(unix)]
        self.may_change(0o700)?;
        Ok(())
    }
}

pub fn records(rig: &Rig) -> io::Result<usize> {
    Ok(fs::read_dir(rig.folder.data().join("tools"))?.count())
}

#[tokio::test]
async fn r3_4_a_folder_that_stays_is_removed_by_a_later_start() -> Outcome {
    let rig = Rig::new()?;
    let door = TcpListener::bind("127.0.0.1:0").await?;
    Waiting::install(&rig, &door, &lines(&answer(REPLY)))?;
    let steps = async {
        let tool = Waiting::at(&rig, &door).await?;
        let folder = tool.folder()?;
        let held = Held::new(&folder)?;
        drop(tool.done);
        Ok::<_, Box<dyn Error>>((folder, held))
    };
    let (reply, steps) = tokio::join!(soon(rig.ask()), steps);
    let (folder, held) = steps?;
    assert_eq!(reply??.map_err(|failure| failure.error)?.text, REPLY);
    rig.quit().await?;
    assert!(folder.exists(), "the test did not hold the folder");
    assert_eq!(
        records(&rig)?,
        1,
        "no record leads to the folder that stays"
    );

    rig.folder.tools().end_left().await;
    assert!(folder.exists(), "the test did not hold the folder");
    assert_eq!(records(&rig)?, 1, "the next start gave the folder up");

    held.let_go()?;
    rig.folder.tools().end_left().await;
    assert!(!folder.exists(), "{} stays", folder.display());
    assert_eq!(records(&rig)?, 0);
    Ok(())
}

#[tokio::test]
async fn r3_4_the_log_names_a_folder_that_stays() -> Outcome {
    let test = "folder::r3_4_a_folder_that_stays_is_removed_by_a_later_start";
    let ran = std::process::Command::new(std::env::current_exe()?)
        .args(["--exact", test, "--nocapture"])
        .output()?;
    assert!(ran.status.success());
    let log = String::from_utf8_lossy(&ran.stderr);
    let mut lines = log.lines();
    let is_told = |line: &str| line.contains("findsyoujobs-") && line.contains(" stays: ");
    assert!(lines.next().is_some_and(is_told), "the call: {log}");
    let next = lines.next().ok_or("the next start says nothing")?;
    assert!(
        next.starts_with("what the last app left") && is_told(next),
        "{next}"
    );
    Ok(())
}

/// Without a record nothing leads the next start to the prompt, so the app writes none.
#[tokio::test]
async fn r3_4_a_call_with_no_place_for_its_record_starts_no_tool() -> Outcome {
    let rig = Rig::new()?;
    rig.folder
        .install(CLAUDE, &json!([call(&lines(&answer(REPLY)))]))?;
    fs::write(rig.folder.data(), "a file in the place of the data folder")?;
    rig.failure().await?;
    assert_eq!(rig.folder.log(CLAUDE)?.len(), 0);
    Ok(())
}

/// How a run ends. Each is another way out of the code that runs the tool.
#[cfg(unix)]
#[derive(Clone, Copy, Debug)]
enum Way {
    Answer,
    Failure,
    Cancel,
    Deadline,
    Quit,
}

/// The system lists a process until it ended and the app read how, so a tool that was only told to end is
/// still in the list. No system but Windows refuses to remove the folder of a process that runs.
#[cfg(unix)]
#[tokio::test]
async fn r3_4_the_folder_goes_only_after_the_tool_ended() -> Outcome {
    use Way::{Answer, Cancel, Deadline, Failure, Quit};
    let mut early = Vec::new();
    for way in [Answer, Failure, Cancel, Deadline, Quit] {
        let rig = Rig::new()?;
        let door = TcpListener::bind("127.0.0.1:0").await?;
        let out = match way {
            Failure => "<html>\n".to_owned(),
            _ => lines(&answer(REPLY)),
        };
        Waiting::install(&rig, &door, &out)?;
        let steps = async {
            let tool = Waiting::at(&rig, &door).await?;
            let (folder, id) = (tool.folder()?, tool.start["process"].to_string());
            let _open = match way {
                Answer | Failure => {
                    drop(tool.done);
                    None
                }
                _ => Some(tool.done),
            };
            match way {
                Answer | Failure => {}
                Cancel => rig.cancel.cancel(),
                Deadline => rig.seam.run(std::time::Duration::from_secs(601)),
                Quit => {
                    rig.quit().await?;
                    assert!(!folder.exists(), "the quit did not wait");
                }
            }
            let gone = async {
                while folder.exists() {
                    tokio::task::yield_now().await;
                }
            };
            soon(gone).await?;
            let listed = std::process::Command::new("ps")
                .args(["-o", "stat=", "-p", &id])
                .output()?;
            Ok::<_, Box<dyn Error>>(!listed.stdout.is_empty())
        };
        let (reply, is_listed) = tokio::join!(soon(rig.ask()), steps);
        assert_eq!(reply??.is_ok(), matches!(way, Answer), "{way:?}");
        if is_listed? {
            early.push(way);
        }
    }
    assert!(
        early.is_empty(),
        "the folder went before the tool: {early:?}"
    );
    Ok(())
}
