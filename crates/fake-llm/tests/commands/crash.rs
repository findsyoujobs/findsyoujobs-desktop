//! The app is killed in the middle of a call, as by a crash or a Force Quit, so none of its own code runs
//! at its end. Each test starts itself again as that app.

use std::error::Error;
use std::ffi::OsString;
#[cfg(unix)]
use std::os::unix::process::{CommandExt, ExitStatusExt};
#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::{env, fs};

use serde_json::json;

use crate::rig::{CLAUDE, Folder, Grandchild, Outcome, REPLY, Rig, answer, lines, soon};

const FOLDER: &str = "FINDSYOUJOBS_TEST_FOLDER_OF_THE_KILLED_APP";

/// Where the killed app ran. The user can fly to another time zone, or change the language, before the next
/// start, and the start time of a program must read the same.
const ELSEWHERE: [(&str, &str); 2] = [("TZ", "Pacific/Kiritimati"), ("LC_ALL", "de_DE.UTF-8")];

/// The app that a test kills: it asks for an answer that never comes.
async fn asks(folder: OsString) -> Outcome {
    let mut rig = Rig::new()?;
    rig.tools = Folder::at(folder.into()).tools();
    let ended = rig.ask().await?;
    Err(format!("the call ended: {}", ended.is_ok()).into())
}

/// An app of its own process in the middle of a call.
struct Running {
    app: Child,
    tool: Alive,
    child: Alive,
}

type Alive = std::pin::Pin<Box<dyn Future<Output = Outcome>>>;

impl Running {
    async fn in_a_call(test: &str, folder: &Folder) -> Result<Self, Box<dyn Error>> {
        let (tool, child) = (Grandchild::expected().await?, Grandchild::expected().await?);
        let run = json!({
            "alive": tool.address()?, "child": child.address()?, "hangs": true,
            "out": lines(&answer(REPLY)[..1]),
        });
        folder.install(CLAUDE, &json!([run]))?;
        let app = Command::new(env::current_exe()?)
            .args(["--exact", test])
            .env(FOLDER, folder.path())
            .envs(ELSEWHERE)
            .stdout(Stdio::null())
            .spawn()?;
        Ok(Self {
            app,
            tool: Box::pin(tool.lives().await?),
            child: Box::pin(child.lives().await?),
        })
    }

    /// The file that the app keeps for its next start, once it is there.
    async fn record(folder: &Folder) -> Result<PathBuf, Box<dyn Error>> {
        let kept = async {
            loop {
                let records = folder.data().join("tools");
                if records.exists()
                    && let Some(record) = fs::read_dir(records)?.next().transpose()?
                    && record.metadata()?.len() > 0
                {
                    return Ok(record.path());
                }
                tokio::task::yield_now().await;
            }
        };
        soon(kept).await?
    }

    /// `kill -9` on macOS and Linux, and `TerminateProcess` on Windows.
    fn kill(&mut self) -> Outcome {
        self.app.kill()?;
        self.app.wait()?;
        Ok(())
    }
}

#[tokio::test]
async fn r3_4_an_app_that_is_killed_takes_the_tool_and_its_child_with_it_20_of_20_times() -> Outcome
{
    if let Some(folder) = env::var_os(FOLDER) {
        return asks(folder).await;
    }
    let this =
        "crash::r3_4_an_app_that_is_killed_takes_the_tool_and_its_child_with_it_20_of_20_times";
    let mut ended = 0;
    for _ in 0..20 {
        let folder = Folder::new()?;
        let mut running = Running::in_a_call(this, &folder).await?;
        running.kill()?;
        running.tool.await?;
        running.child.await?;
        ended += 1;
    }
    assert_eq!(ended, 20);
    println!("the tool and its child ended with the app {ended} of 20 times");
    Ok(())
}

/// The folder of the call, as the tool saw it.
async fn call_folder(folder: &Folder) -> Result<PathBuf, Box<dyn Error>> {
    let start = folder.started(CLAUDE, "-p").await?;
    Ok(start["folder"].as_str().ok_or("no folder")?.into())
}

#[tokio::test]
async fn r3_4_the_next_start_removes_the_folder_of_the_call_that_a_kill_cut() -> Outcome {
    if let Some(folder) = env::var_os(FOLDER) {
        return asks(folder).await;
    }
    let this = "crash::r3_4_the_next_start_removes_the_folder_of_the_call_that_a_kill_cut";
    let folder = Folder::new()?;
    let mut running = Running::in_a_call(this, &folder).await?;
    let (record, call) = (Running::record(&folder).await?, call_folder(&folder).await?);
    running.kill()?;
    running.tool.await?;
    running.child.await?;
    assert!(call.exists());
    folder.tools().end_left().await;
    assert!(!call.exists(), "{} stays", call.display());
    assert!(!record.exists(), "{} stays", record.display());
    Ok(())
}

/// Ends the shell that ends the tool with the app, as the system can when its memory is full.
#[cfg(unix)]
fn end_the_watch(tool: u64) -> Outcome {
    let all = Command::new("ps")
        .args(["-A", "-o", "pid=,pgid=,args="])
        .output()?;
    let all = String::from_utf8_lossy(&all.stdout).into_owned();
    let mut watches = all.lines().filter_map(|line| {
        let mut fields = line.split_whitespace();
        let (id, group) = (fields.next()?, fields.next()?);
        (group.parse() == Ok(tool) && line.contains("read -r _")).then_some(id)
    });
    let watch = watches.next().ok_or("nothing watches the app")?;
    assert_eq!(watches.next(), None);
    let ended = Command::new("kill").args(["-KILL", watch]).status()?;
    assert!(ended.success());
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn r3_4_the_next_start_ends_a_tool_that_outlived_the_app_and_its_watch() -> Outcome {
    if let Some(folder) = env::var_os(FOLDER) {
        return asks(folder).await;
    }
    let this = "crash::r3_4_the_next_start_ends_a_tool_that_outlived_the_app_and_its_watch";
    let folder = Folder::new()?;
    let mut running = Running::in_a_call(this, &folder).await?;
    Running::record(&folder).await?;
    let start = folder.started(CLAUDE, "-p").await?;
    end_the_watch(start["process"].as_u64().ok_or("no process")?)?;
    running.kill()?;
    folder.tools().end_left().await;
    running.tool.await?;
    running.child.await
}

/// The system gave the number of the tool to another program since, or the disk broke the file.
#[cfg(unix)]
#[tokio::test]
async fn r3_4_the_next_start_ends_no_program_that_it_can_not_prove_the_app_started() -> Outcome {
    let folder = Folder::new()?;
    let records = folder.data().join("tools");
    fs::create_dir_all(&records)?;
    let mut other = Command::new("sleep").arg("60").process_group(0).spawn()?;
    let program = json!({ "id": other.id(), "started": "Thu Jan  1 00:00:00 1970" });
    let gone = Path::new("/nothing/is/here");
    for record in [
        json!({ "folder": gone, "program": program }).to_string(),
        format!("{{\"folder\":\"/\",\"program\":{{\"id\":{}", other.id()),
        String::new(),
    ] {
        fs::write(records.join("a-record"), record)?;
        folder.tools().end_left().await;
        assert!(!records.join("a-record").exists());
    }
    let id = other.id().to_string();
    assert!(
        Command::new("kill")
            .args(["-TERM", &id])
            .status()?
            .success()
    );
    const SIGTERM: i32 = 15;
    assert_eq!(other.wait()?.signal(), Some(SIGTERM), "the app ended it");
    Ok(())
}

#[tokio::test]
async fn r3_4_a_call_that_ended_leaves_no_file_for_the_next_start() -> Outcome {
    let rig = Rig::new()?;
    rig.folder
        .install(CLAUDE, &json!([{ "out": lines(&answer(REPLY)) }]))?;
    for _ in 0..5 {
        soon(rig.ask()).await??.map_err(|failure| failure.error)?;
        let records = rig.folder.data().join("tools");
        if records.exists() {
            assert_eq!(fs::read_dir(records)?.count(), 0);
        }
    }
    Ok(())
}
