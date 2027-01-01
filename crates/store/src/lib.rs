//! The app's SQLite database. Every SQL statement lives in this crate.

pub mod applicant;
pub mod applications;
pub mod apply;
mod backup;
pub mod chats;
pub mod documents;
mod due;
pub mod holds;
pub mod jobs;
pub mod llm;
pub mod mail;
mod migrate;
pub mod nudges;
pub mod onboarding;
mod open;
pub mod ops;
pub mod people;
pub mod prefs;
pub mod resume;
pub mod settings;
pub mod sources;
mod threads;
pub mod usage;
mod version;
mod words;

use std::fmt;
use std::path::{Path, PathBuf};

pub use rusqlite::Connection;
use rusqlite::TransactionBehavior;
use uuid::Uuid;

pub use due::DueAt;
pub use migrate::MIGRATIONS;
pub use open::make_folder;
use ops::RequestedBy;
use threads::{Lane, Worker};
pub use words::add_functions;

/// The database's file name inside the data folder.
pub const FILE_NAME: &str = "findsyoujobs.sqlite";

/// Every SQL statement a query runs, by module. A test prepares each against the latest schema.
pub const STATEMENTS: &[&[&str]] = &[
    applicant::STATEMENTS,
    applications::STATEMENTS,
    apply::STATEMENTS,
    chats::STATEMENTS,
    documents::STATEMENTS,
    holds::STATEMENTS,
    jobs::STATEMENTS,
    llm::STATEMENTS,
    mail::STATEMENTS,
    nudges::STATEMENTS,
    onboarding::STATEMENTS,
    ops::STATEMENTS,
    people::STATEMENTS,
    prefs::STATEMENTS,
    resume::STATEMENTS,
    settings::STATEMENTS,
    sources::STATEMENTS,
    usage::STATEMENTS,
];

/// Why the store could not open, or a job could not finish.
#[derive(Debug)]
pub enum StoreError {
    TooNew {
        found: u32,
        known: u32,
    },
    Unreadable {
        path: PathBuf,
        reason: String,
    },
    FolderUnwritable {
        path: PathBuf,
        reason: String,
    },
    BackupFailed {
        needed_bytes: u64,
        reason: String,
    },
    MigrationFailed {
        version: u32,
        reason: String,
    },
    NoLane {
        kind: String,
        requested_by: RequestedBy,
    },
    Panicked(String),
    Sqlite(rusqlite::Error),
    /// The job's own reason to take back what it wrote.
    Refused(Box<dyn std::error::Error + Send + Sync>),
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooNew { found, known } => write!(
                formatter,
                "the database is at version {found} and this app knows version {known}"
            ),
            Self::Unreadable { path, reason } => {
                write!(formatter, "{} is unreadable: {reason}", path.display())
            }
            Self::FolderUnwritable { path, reason } => {
                write!(formatter, "{} is not writable: {reason}", path.display())
            }
            Self::BackupFailed {
                needed_bytes,
                reason,
            } => write!(
                formatter,
                "the backup needs {needed_bytes} bytes and failed: {reason}"
            ),
            Self::MigrationFailed { version, reason } => {
                write!(formatter, "migration {version} failed: {reason}")
            }
            Self::NoLane { kind, requested_by } => {
                write!(
                    formatter,
                    "the kind {kind} has no lane when {requested_by} asks"
                )
            }
            Self::Panicked(detail) => write!(formatter, "the store job stopped: {detail}"),
            Self::Sqlite(error) => write!(formatter, "{error}"),
            Self::Refused(reason) => write!(formatter, "{reason}"),
        }
    }
}

impl std::error::Error for StoreError {}

/// The open database: 1 thread that writes, and 1 that reads beside it.
pub struct Store {
    writer: Worker,
    reader: Worker,
}

impl Store {
    /// Opens the database in `folder`. An older one is backed up and migrated first.
    pub fn open(folder: &Path) -> Result<Self, StoreError> {
        Self::open_with(folder, MIGRATIONS)
    }

    /// Opens the database with another list of migrations, so a test can make other versions.
    pub fn open_with(folder: &Path, migrations: &[&str]) -> Result<Self, StoreError> {
        let (writer, reader) = open::open(folder, migrations)?;
        Ok(Self {
            writer: Worker::start(Lane {
                folder: folder.to_owned(),
                connection: Some(writer),
                connect: open::writer,
                transaction: TransactionBehavior::Immediate,
                #[cfg(feature = "test-seams")]
                before_commit: None,
            }),
            reader: Worker::start(Lane {
                folder: folder.to_owned(),
                connection: Some(reader),
                connect: open::reader,
                transaction: TransactionBehavior::Deferred,
                #[cfg(feature = "test-seams")]
                before_commit: None,
            }),
        })
    }

    /// Runs `job` in 1 transaction, which commits when the job returns `Ok` and rolls back otherwise.
    pub async fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&Connection) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, StoreError> {
        self.writer.call(job, |_| ()).await
    }

    /// [`Store::write`], then `committed` on the writer thread, before the next job runs. It runs
    /// after every commit, also when the caller left, and never after a rollback. It must not hold
    /// this store, because a store that drops on its own writer thread waits for itself.
    pub async fn write_then<T: Send + 'static>(
        &self,
        job: impl FnOnce(&Connection) -> Result<T, StoreError> + Send + 'static,
        committed: impl FnOnce(&T) + Send + 'static,
    ) -> Result<T, StoreError> {
        self.writer.call(job, committed).await
    }

    /// Runs `check` inside every later write, after its job and before its commit, so a Rust test
    /// can break a job from outside.
    #[cfg(feature = "test-seams")]
    pub fn before_commit(
        &self,
        check: impl Fn(&Connection) + Send + 'static,
    ) -> Result<(), StoreError> {
        self.writer
            .run(Box::new(|lane| lane.before_commit = Some(Box::new(check))))
    }

    /// Runs `job` on the read-only connection, where it sees 1 state of the database.
    pub async fn read<T: Send + 'static>(
        &self,
        job: impl FnOnce(&Connection) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, StoreError> {
        self.reader.call(job, |_| ()).await
    }

    /// Finishes the jobs already asked, then closes both connections. The reader goes first, because
    /// SQLite deletes the `-wal` and the `-shm` only when the last connection can write.
    pub fn close(&self) -> Result<(), StoreError> {
        let reader = self.reader.close();
        self.writer.close().and(reader)
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        if let Err(error) = self.close() {
            eprintln!("the store did not close: {error}");
        }
    }
}

/// A new UUIDv7. Ids sort in the order this process made them.
pub fn new_id() -> String {
    Uuid::now_v7().to_string()
}

fn database(folder: &Path) -> PathBuf {
    folder.join(FILE_NAME)
}

fn beside(folder: &Path, suffix: &str) -> PathBuf {
    folder.join(format!("{FILE_NAME}{suffix}"))
}
