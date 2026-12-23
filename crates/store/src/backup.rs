use std::error::Error;
use std::fs::{self, File};
use std::io;
use std::path::Path;

use rusqlite::Connection;

use crate::StoreError;
use crate::open::make_folder;

const COPY: &str = "VACUUM INTO ?1";
const KEPT: usize = 3;

/// Copies the database to `backups/<version>.sqlite` and keeps the newest 3 copies.
pub(crate) fn back_up(db: &Connection, folder: &Path, version: u32) -> Result<(), StoreError> {
    let needed_bytes = used_bytes(db)?;
    copy(db, &folder.join("backups"), version).map_err(|error| StoreError::BackupFailed {
        needed_bytes,
        reason: error.to_string(),
    })
}

fn used_bytes(db: &Connection) -> rusqlite::Result<u64> {
    let read = |pragma| {
        let value = db.pragma_query_value(None, pragma, |row| row.get::<_, u32>(0));
        value.map(u64::from)
    };
    Ok((read("page_count")? - read("freelist_count")?) * read("page_size")?)
}

fn copy(db: &Connection, backups: &Path, version: u32) -> Result<(), Box<dyn Error>> {
    make_folder(backups)?;
    let partial = backups.join(format!("{version}.sqlite.partial"));
    let journal = backups.join(format!("{version}.sqlite.partial-journal"));
    let remove_partial = || remove(&partial).and_then(|()| remove(&journal));

    remove_partial()?;
    let copied = write(db, &partial, &backups.join(format!("{version}.sqlite")));
    if copied.is_err() {
        remove_partial()?;
    }
    copied?;
    #[cfg(unix)]
    File::open(backups)?.sync_all()?;
    Ok(keep_the_newest(backups)?)
}

fn write(db: &Connection, partial: &Path, backup: &Path) -> Result<(), Box<dyn Error>> {
    let name = partial.to_str().ok_or("the folder's name is not Unicode")?;
    db.execute(COPY, [name])?;
    File::options().write(true).open(partial)?.sync_all()?;
    Ok(fs::rename(partial, backup)?)
}

fn remove(path: &Path) -> io::Result<()> {
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn keep_the_newest(backups: &Path) -> io::Result<()> {
    let mut copies = Vec::new();
    for entry in fs::read_dir(backups)? {
        let path = entry?.path();
        if let Some(version) = version_of(&path) {
            copies.push((version, path));
        }
    }
    copies.sort_unstable();
    for (_, path) in copies.iter().rev().skip(KEPT) {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn version_of(backup: &Path) -> Option<u32> {
    let name = backup.file_name()?.to_str()?;
    name.strip_suffix(".sqlite")?.parse().ok()
}
