#[cfg(unix)]
use std::fs;
use std::fs::{DirBuilder, File};
use std::io;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::Path;

use rusqlite::{Connection, ErrorCode, OpenFlags};

use crate::backup::back_up;
use crate::migrate::migrate;
use crate::{StoreError, add_functions, database, version};

const WRITER_PRAGMAS: &str = "
    PRAGMA journal_mode = WAL;
    PRAGMA foreign_keys = ON;
    PRAGMA busy_timeout = 5000;
    PRAGMA synchronous = FULL;
    PRAGMA fullfsync = ON;
    PRAGMA checkpoint_fullfsync = ON;";
const READER_PRAGMAS: &str = "PRAGMA busy_timeout = 5000;";

/// Brings the database in `folder` to the newest of `migrations` and returns its 2 connections, the
/// writer's first.
pub(crate) fn open(
    folder: &Path,
    migrations: &[&str],
) -> Result<(Connection, Connection), StoreError> {
    let unwritable = |error: io::Error| StoreError::FolderUnwritable {
        path: folder.to_owned(),
        reason: error.to_string(),
    };
    make_folder(folder).map_err(unwritable)?;
    let found = version::read(folder)?;
    let pending = migrations.get(found as usize..).ok_or(StoreError::TooNew {
        found,
        known: migrations.len() as u32,
    })?;
    File::options()
        .append(true)
        .create(true)
        .open(database(folder))
        .map_err(unwritable)?;
    let mut writer = writer(folder).map_err(|error| named(folder, error))?;
    if found > 0 && !pending.is_empty() {
        back_up(&writer, folder, found)?;
    }
    migrate(&mut writer, found, pending)?;
    let reader = reader(folder).map_err(|error| named(folder, error))?;
    Ok((writer, reader))
}

pub(crate) fn writer(folder: &Path) -> rusqlite::Result<Connection> {
    connect(folder, OpenFlags::SQLITE_OPEN_READ_WRITE, WRITER_PRAGMAS)
}

pub(crate) fn reader(folder: &Path) -> rusqlite::Result<Connection> {
    connect(folder, OpenFlags::SQLITE_OPEN_READ_ONLY, READER_PRAGMAS)
}

fn connect(folder: &Path, access: OpenFlags, pragmas: &str) -> rusqlite::Result<Connection> {
    let db = Connection::open_with_flags(database(folder), access)?;
    db.execute_batch(pragmas)?;
    add_functions(&db)?;
    Ok(db)
}

fn named(folder: &Path, error: rusqlite::Error) -> StoreError {
    match error.sqlite_error_code() {
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => StoreError::Unreadable {
            path: database(folder),
            reason: error.to_string(),
        },
        Some(ErrorCode::ReadOnly | ErrorCode::CannotOpen) => StoreError::FolderUnwritable {
            path: folder.to_owned(),
            reason: error.to_string(),
        },
        _ => StoreError::Sqlite(error),
    }
}

/// Makes `folder` and its parents, for its user alone on macOS and Linux. A `folder` that already
/// exists keeps its owner's rights and closes to everyone else.
pub fn make_folder(folder: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(0o700);
    builder.create(folder)?;
    #[cfg(unix)]
    {
        let owners = fs::metadata(folder)?.permissions().mode() & 0o700;
        fs::set_permissions(folder, fs::Permissions::from_mode(owners))?;
    }
    Ok(())
}
