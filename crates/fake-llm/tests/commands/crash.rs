//! The app is killed in the middle of a call, as by a crash or a Force Quit, so none of its own code runs
//! at its end. Each test starts itself again as that app.

use std::error::Error;
use std::ffi::OsString;
#[cfg(unix)]
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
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

    /// The file that the app keeps for its next start, once it is there and names the tool. On Windows it
    /// never names one.
    async fn record(folder: &Folder) -> Result<PathBuf, Box<dyn Error>> {
        let kept = async {
            loop {
                let records = folder.data().join("tools");
                if records.exists()
                    && let Some(record) = fs::read_dir(records)?.next().transpose()?
                    && (cfg!(windows) || fs::read_to_string(record.path())?.contains("started"))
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
        let call = call_folder(&folder).await?;
        folder.tools().end_left().await;
        assert!(!call.exists(), "{} stays", call.display());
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

/// The app of a test, on a folder for temporary files that no other test uses.
fn app_with_its_own_temp(
    test: &str,
    folder: &Folder,
    temp: &Path,
) -> Result<Child, Box<dyn Error>> {
    let app = Command::new(env::current_exe()?)
        .args(["--exact", test])
        .env(FOLDER, folder.path())
        .envs(["TMPDIR", "TMP", "TEMP"].map(|name| (name, temp)))
        .stdout(Stdio::null())
        .spawn()?;
    Ok(app)
}

/// The system prompt can hold the user's own words, and it is the first thing that the app writes for a
/// call. So the kill comes as soon as the file is there.
#[tokio::test]
async fn r3_4_a_kill_at_the_start_of_a_call_leaves_no_prompt_10_of_10_times() -> Outcome {
    const IS_NEXT: &str = "FINDSYOUJOBS_TEST_THE_NEXT_START";
    if let Some(folder) = env::var_os(FOLDER) {
        if env::var_os(IS_NEXT).is_some() {
            Folder::at(folder.into()).tools().end_left().await;
            return Ok(());
        }
        return asks(folder).await;
    }
    let this = "crash::r3_4_a_kill_at_the_start_of_a_call_leaves_no_prompt_10_of_10_times";
    let mut left = 0;
    for _ in 0..10 {
        let (folder, temp) = (Folder::new()?, tempfile::TempDir::new()?);
        folder.install(CLAUDE, &json!([{ "hangs": true }]))?;
        let mut app = app_with_its_own_temp(this, &folder, temp.path())?;
        let prompt = async {
            loop {
                for call in fs::read_dir(temp.path())? {
                    if call?.path().join("system.md").exists() {
                        return Ok::<_, std::io::Error>(());
                    }
                }
                tokio::task::yield_now().await;
            }
        };
        soon(prompt).await??;
        app.kill()?;
        app.wait()?;
        let next = Command::new(env::current_exe()?)
            .args(["--exact", this])
            .env(FOLDER, folder.path())
            .env(IS_NEXT, "1")
            .envs(["TMPDIR", "TMP", "TEMP"].map(|name| (name, temp.path())))
            .status()?;
        assert!(next.success());
        for file in fs::read_dir(temp.path())? {
            let name = file?.file_name();
            left += usize::from(name.to_string_lossy().starts_with("findsyoujobs-"));
        }
    }
    assert_eq!(left, 0, "the next start left {left} folders of 10 calls");
    Ok(())
}

/// Another program, or a person, can write to the data folder of the app.
#[tokio::test]
async fn r3_4_the_next_start_removes_no_folder_but_the_one_of_the_record() -> Outcome {
    let (folder, others) = (Folder::new()?, tempfile::TempDir::new()?);
    let records = folder.data().join("tools");
    fs::create_dir_all(&records)?;
    let victim = others.path().join("victim");
    fs::create_dir(&victim)?;
    fs::write(victim.join("file"), "")?;
    let in_temp = env::temp_dir().join(format!("findsyoujobs-victim-{}", std::process::id()));
    fs::create_dir_all(&in_temp)?;
    for named in [&victim, &victim.join("..").join("victim"), &in_temp] {
        for record in [
            json!({ "folder": named, "program": null }),
            json!({ "folder": named }),
        ] {
            let path = records.join("a-record");
            fs::write(&path, record.to_string())?;
            folder.tools().end_left().await;
            assert!(!path.exists(), "the record {record} stays");
            assert!(victim.join("file").exists(), "{record} removed a folder");
            assert!(in_temp.exists(), "{record} removed a folder");
        }
    }
    fs::remove_dir(&in_temp)?;
    Ok(())
}

/// What stands in the place of the folder of a record: a link to the folder of someone else, or a file.
#[cfg(unix)]
#[tokio::test]
async fn r3_4_the_next_start_leaves_alone_what_is_no_folder_of_the_app() -> Outcome {
    let (folder, others) = (Folder::new()?, tempfile::TempDir::new()?);
    let records = folder.data().join("tools");
    fs::create_dir_all(&records)?;
    fs::write(others.path().join("file"), "")?;
    let id = format!("no-folder-{}", std::process::id());
    let in_temp = env::temp_dir().join(format!("findsyoujobs-{id}"));
    for is_link in [true, false] {
        match is_link {
            true => std::os::unix::fs::symlink(others.path(), &in_temp)?,
            false => fs::write(&in_temp, "")?,
        }
        fs::write(records.join(&id), "null")?;
        folder.tools().end_left().await;
        assert!(!records.join(&id).exists());
        assert!(others.path().join("file").exists());
        fs::remove_file(&in_temp)?;
    }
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

/// The watch ends the tool too, once the app lets go of it, so it hides an app that does not. Windows has
/// no such watch.
#[cfg(unix)]
#[tokio::test]
async fn r3_4_the_app_itself_ends_the_tool_after_an_answer_an_error_and_a_cancel() -> Outcome {
    for (out, cancels) in [
        (lines(&answer(REPLY)), false),
        ("<html>\n".to_owned(), false),
        (String::new(), true),
    ] {
        let rig = Rig::new()?;
        let (tool, child) = (Grandchild::expected().await?, Grandchild::expected().await?);
        let run = json!({
            "alive": tool.address()?, "waits": true, "child": child.address()?, "hangs": true, "out": out,
        });
        rig.folder.install(CLAUDE, &json!([run]))?;
        let steps = async {
            let (goes_on, died) = (tool.lives().await?, child.lives().await?);
            let start = rig.folder.started(CLAUDE, "-p").await?;
            end_the_watch(start["process"].as_u64().ok_or("no process")?)?;
            if cancels {
                rig.cancel.cancel();
            }
            drop(goes_on);
            died.await
        };
        let (ended, died) = tokio::join!(soon(rig.ask()), steps);
        died?;
        assert_eq!(ended??.is_ok(), out.len() > 7, "{out:?}");
    }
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
    for record in [
        json!({ "id": other.id(), "started": "Thu Jan  1 00:00:00 1970" }).to_string(),
        format!("{{\"id\":{}", other.id()),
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
    }
    rig.quit().await?;
    assert_eq!(fs::read_dir(rig.folder.data().join("tools"))?.count(), 0);
    Ok(())
}
