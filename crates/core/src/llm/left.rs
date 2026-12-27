//! What an app that was killed leaves behind, and how the next one clears it
//! (`coding-agent/specs/03-llm.md` section 5.1). The app keeps 1 file in its own data folder for each
//! program that it runs, from the start of the program to its end. The next app ends a program only by such
//! a file, and never by a name.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

#[cfg(unix)]
use nix::sys::signal::{Signal, killpg};
#[cfg(unix)]
use nix::unistd::Pid;
use serde::{Deserialize, Serialize};

/// The system gives the number of a process that ended to a new one, so only the number and the moment of
/// the start together prove which process it is.
#[derive(PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Program {
    id: u32,
    started: String,
}

/// The folder that `record` stands for. Only the name of the record leads to it, so nothing that is written
/// in a record can name another folder.
pub(super) fn folder(record: &Path) -> PathBuf {
    let mut name = OsString::from("findsyoujobs-");
    name.push(record.file_name().unwrap_or_default());
    env::temp_dir().join(name)
}

/// Keeps `record` for the next app. No program runs yet in the folder of it.
pub(super) fn begin(record: &Path) -> io::Result<()> {
    write(record, None)
}

/// Adds to `record` that the process `id` runs now in the folder of it. On Windows it adds nothing,
/// because Windows ends the program with the app by itself.
pub(super) async fn keep(record: &Path, id: u32) -> io::Result<()> {
    write(record, running(id).await?.as_ref())
}

/// A kill of the app can cut a write, so the record gets its name only once it is whole.
fn write(record: &Path, program: Option<&Program>) -> io::Result<()> {
    if let Some(records) = record.parent() {
        fs::create_dir_all(records)?;
    }
    let whole = record.with_extension("new");
    fs::write(&whole, serde_json::to_vec(&program)?)?;
    fs::rename(whole, record)
}

/// Removes the folder of a program that ended, and then its record. A folder that stays keeps its record,
/// so the next app tries again.
pub(super) fn remove(record: &Path) -> io::Result<()> {
    let folder = folder(record);
    match fs::symlink_metadata(&folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Ok(found) if !found.is_dir() => {
            eprintln!("{} is no folder of the app, so it stays", folder.display());
        }
        _ => fs::remove_dir_all(&folder).map_err(|error| stays(&folder, &error))?,
    }
    match fs::remove_file(record) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        removed => removed.map_err(|error| stays(record, &error)),
    }
}

fn stays(path: &Path, error: &io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{} stays: {error}", path.display()))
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
    #[cfg_attr(
        windows,
        expect(unused_variables, reason = "Windows ended it with the app")
    )]
    let program = serde_json::from_slice(&fs::read(record)?).unwrap_or_else(|error| {
        eprintln!("{} is no record of the app: {error}", record.display());
        None::<Program>
    });
    #[cfg(unix)]
    if let Some(program) = program
        && running(program.id).await?.as_ref() == Some(&program)
    {
        let group = i32::try_from(program.id).map_err(io::Error::other)?;
        killpg(Pid::from_raw(group), Signal::SIGKILL)?;
    }
    remove(record)
}

/// The process with this number, or `None` when there is none.
#[cfg(target_os = "macos")]
async fn running(id: u32) -> io::Result<Option<Program>> {
    let ps = super::group::ps(&["-o", "lstart=", "-p", &id.to_string()]).await?;
    let started = ps.trim().to_owned();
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
