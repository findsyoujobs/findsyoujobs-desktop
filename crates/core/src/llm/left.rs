//! What an app that was killed leaves behind, and how the next one clears it
//! (`coding-agent/specs/03-llm.md` section 5.1). The app keeps 1 file in its own data folder for each
//! program that it runs, from the start of the program to its end. The next app ends a program only by such
//! a file, and never by a name.

use std::path::{Path, PathBuf};
use std::{fs, io};

#[cfg(unix)]
use nix::sys::signal::{Signal, killpg};
#[cfg(unix)]
use nix::unistd::Pid;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Left {
    /// The folder that the program started in.
    folder: PathBuf,
    /// `None` on Windows, which ends the program with the app by itself.
    program: Option<Program>,
}

/// The system gives the number of a process that ended to a new one, so only the number and the moment of
/// the start together prove which process it is.
#[derive(PartialEq, Serialize, Deserialize)]
struct Program {
    id: u32,
    started: String,
}

/// Keeps `record` for the next app: the process `id` runs now in `folder`.
pub(super) async fn keep(record: &Path, folder: &Path, id: u32) -> io::Result<()> {
    write(record, folder, running(id).await?)
}

fn write(record: &Path, folder: &Path, program: Option<Program>) -> io::Result<()> {
    let left = Left {
        folder: folder.to_owned(),
        program,
    };
    if let Some(records) = record.parent() {
        fs::create_dir_all(records)?;
    }
    fs::write(record, serde_json::to_vec(&left)?)
}

/// Removes the folder of a program that ended, and then its record. A folder that stays keeps its record, or
/// gets one, so the next app tries again.
pub(super) fn remove(record: &Path, folder: &Path) -> io::Result<()> {
    if let Err(error) = unless_gone(fs::remove_dir_all(folder)) {
        if !record.exists() {
            write(record, folder, None)?;
        }
        return Err(error);
    }
    unless_gone(fs::remove_file(record))
}

fn unless_gone(removed: io::Result<()>) -> io::Result<()> {
    match removed {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}

/// Ends each program that an earlier app left running, and removes its folder.
pub(super) async fn clear(records: &Path) -> io::Result<()> {
    let files = match fs::read_dir(records) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        files => files?,
    };
    for file in files {
        let record = file?.path();
        if let Err(error) = end(&record).await {
            let record = record.display();
            eprintln!("what the last app left by {record} may still be there: {error}");
        }
    }
    Ok(())
}

async fn end(record: &Path) -> io::Result<()> {
    let left: Left = match serde_json::from_slice(&fs::read(record)?) {
        Ok(left) => left,
        Err(error) => {
            eprintln!("{} names no folder: {error}", record.display());
            return fs::remove_file(record);
        }
    };
    #[cfg(unix)]
    if let Some(program) = left.program
        && running(program.id).await?.as_ref() == Some(&program)
    {
        let group = i32::try_from(program.id).map_err(io::Error::other)?;
        killpg(Pid::from_raw(group), Signal::SIGKILL)?;
    }
    remove(record, &left.folder)
}

/// The process with this number, or `None` when there is none.
#[cfg(target_os = "macos")]
async fn running(id: u32) -> io::Result<Option<Program>> {
    let ps = tokio::process::Command::new("/bin/ps")
        .args(["-o", "lstart=", "-p", &id.to_string()])
        .envs([("LC_ALL", "C"), ("TZ", "UTC")])
        .output()
        .await?;
    if !ps.stderr.is_empty() {
        return Err(io::Error::other(String::from_utf8_lossy(&ps.stderr)));
    }
    let started = String::from_utf8_lossy(&ps.stdout).trim().to_owned();
    Ok((!started.is_empty()).then_some(Program { id, started }))
}

/// The start is counted from the start of the computer, so it comes with the id of that start. The name of
/// the program can hold a space and a bracket, so the fields are counted after its last bracket.
#[cfg(target_os = "linux")]
async fn running(id: u32) -> io::Result<Option<Program>> {
    let stat = match fs::read_to_string(format!("/proc/{id}/stat")) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        stat => stat?,
    };
    let computer = fs::read_to_string("/proc/sys/kernel/random/boot_id")?;
    let ticks = stat
        .rsplit_once(')')
        .and_then(|(_, fields)| fields.split_whitespace().nth(19))
        .ok_or_else(|| io::Error::other("the system names no start of a process"))?;
    let started = format!("{ticks} {}", computer.trim());
    Ok(Some(Program { id, started }))
}

#[cfg(windows)]
async fn running(_id: u32) -> io::Result<Option<Program>> {
    Ok(None)
}
