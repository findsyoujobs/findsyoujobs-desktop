use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::hash::{DefaultHasher, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use findsyoujobs_store::{
    FILE_NAME, MIGRATIONS, STATEMENTS, Store, StoreError, add_functions, new_id, onboarding, prefs,
    resume, settings,
};
use rusqlite::types::{Type, Value};
use rusqlite::{Connection, OpenFlags};
use serde_json::json;
use tempfile::TempDir;
use tokio::sync::oneshot;

type Outcome = Result<(), Box<dyn Error>>;

const WAIT: Duration = Duration::from_secs(30);

#[expect(
    clippy::disallowed_methods,
    reason = "the wait is on the event, and a broken store fails the test after `WAIT` instead of hanging it"
)]
fn arrived<T>(events: &mpsc::Receiver<T>) -> Result<T, mpsc::RecvTimeoutError> {
    events.recv_timeout(WAIT)
}

const SETTINGS: &str = MIGRATIONS[0];
const NOTES: &str = "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT NOT NULL);";
const PINNED: &str = "ALTER TABLE notes ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;";
const BROKEN: &str = "ALTER TABLE notes ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
    UPDATE notes SET body = 'half done';
    CREATE TABLE broken (;";
const WITH_NOTES: &[&str] = &[SETTINGS, NOTES];
const WITH_PINNED: &[&str] = &[SETTINGS, NOTES, PINNED];
const WITH_BROKEN: &[&str] = &[SETTINGS, NOTES, BROKEN];

const ADD: &str = "INSERT INTO notes (body) VALUES (?1)";
const ADD_MANY: &str =
    "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n WHERE x < ?1)
    INSERT INTO notes (body) SELECT 'note ' || x FROM n";

fn notebook() -> Result<(TempDir, Store), Box<dyn Error>> {
    let folder = TempDir::new()?;
    let store = Store::open_with(folder.path(), WITH_NOTES)?;
    Ok((folder, store))
}

fn count(db: &Connection) -> Result<i64, StoreError> {
    Ok(db.query_row("SELECT count(*) FROM notes", [], |row| row.get(0))?)
}

fn add(db: &Connection, body: &str) -> Result<(), StoreError> {
    db.execute(ADD, [body])?;
    Ok(())
}

fn bodies(db: &Connection) -> rusqlite::Result<Vec<String>> {
    db.prepare("SELECT body FROM notes ORDER BY id")?
        .query_map([], |row| row.get(0))?
        .collect()
}

fn database(folder: &Path) -> PathBuf {
    folder.join(FILE_NAME)
}

fn beside(folder: &Path, suffix: &str) -> PathBuf {
    folder.join(format!("{FILE_NAME}{suffix}"))
}

fn backup(folder: &Path, name: &str) -> PathBuf {
    folder.join("backups").join(name)
}

fn read_only(path: &Path) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
}

fn user_version(db: &Connection) -> rusqlite::Result<u32> {
    db.query_row("PRAGMA user_version", [], |row| row.get(0))
}

fn names(folder: &Path) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let mut names = BTreeSet::new();
    for entry in fs::read_dir(folder)? {
        names.insert(entry?.file_name().to_string_lossy().into_owned());
    }
    Ok(names)
}

fn digest(content: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(content);
    format!("{} bytes, {:x}", content.len(), hasher.finish())
}

fn bytes(folder: &Path) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut files = BTreeMap::new();
    for name in names(folder)? {
        let path = folder.join(&name);
        if path.is_dir() {
            files.insert(format!("{name}/"), "a folder".to_owned());
            for (inner, content) in bytes(&path)? {
                files.insert(format!("{name}/{inner}"), content);
            }
        } else {
            files.insert(name, digest(&fs::read(path)?));
        }
    }
    Ok(files)
}

fn only_the_main_file() -> BTreeSet<String> {
    BTreeSet::from([FILE_NAME.to_owned()])
}

fn tables(db: &Connection) -> rusqlite::Result<Vec<String>> {
    db.prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")?
        .query_map([], |row| row.get(0))?
        .collect()
}

#[tokio::test]
async fn r2_2_a_fresh_folder_migrates_to_the_latest_version_with_no_backup() -> Outcome {
    let home = TempDir::new()?;
    let folder = home.path().join("findsyoujobs").join("dev");
    let store = Store::open(&folder)?;
    let version = store.read(|db| Ok(user_version(db)?)).await?;
    assert_eq!(usize::try_from(version)?, MIGRATIONS.len());
    assert!(!folder.join("backups").exists());
    Ok(())
}

#[test]
fn r2_2_reopening_the_latest_version_changes_no_byte() -> Outcome {
    let folder = TempDir::new()?;
    Store::open(folder.path())?.close()?;
    let before = bytes(folder.path())?;
    Store::open(folder.path())?.close()?;
    assert_eq!(bytes(folder.path())?, before);
    Ok(())
}

#[test]
fn r2_2_every_migration_file_runs_in_the_order_of_its_number() -> Outcome {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let mut files = Vec::new();
    for (name, number) in names(&folder)?.into_iter().zip(1..) {
        assert!(name.starts_with(&format!("{number:04}_")), "{name}");
        files.push(fs::read_to_string(folder.join(&name))?);
    }
    assert_eq!(files, MIGRATIONS);
    Ok(())
}

#[test]
fn r2_2_a_migration_that_fails_leaves_the_version_the_rows_and_the_bytes_as_they_were() -> Outcome {
    let folder = TempDir::new()?;
    let store = Store::open_with(folder.path(), WITH_NOTES)?;
    store.close()?;
    add(&Connection::open(database(folder.path()))?, "first")?;
    let before = digest(&fs::read(database(folder.path()))?);

    let refused = Store::open_with(folder.path(), WITH_BROKEN);

    assert!(
        matches!(&refused, Err(StoreError::MigrationFailed { version: 3, reason }) if reason.contains("syntax error")),
        "{:?}",
        refused.err()
    );
    assert_eq!(digest(&fs::read(database(folder.path()))?), before);
    let db = read_only(&database(folder.path()))?;
    assert_eq!(user_version(&db)?, 2);
    assert_eq!(bodies(&db)?, ["first"]);
    Ok(())
}

#[test]
fn r2_2_the_migrations_before_the_one_that_fails_stay_applied() -> Outcome {
    let folder = TempDir::new()?;
    let refused = Store::open_with(folder.path(), WITH_BROKEN);
    assert!(matches!(
        refused,
        Err(StoreError::MigrationFailed { version: 3, .. })
    ));
    let db = Connection::open(database(folder.path()))?;
    assert_eq!(user_version(&db)?, 2);
    assert_eq!(tables(&db)?, ["notes", "settings"]);
    Ok(())
}

/// What a user has at version 16: a job, an application for it, and a saved answer to a form's question.
const A_USERS_ROWS: &str = r#"
    INSERT INTO jobs (id, canonical_url, title, company, description, source, origin, ingested_at, feed_since)
    VALUES ('job', 'https://jobs.example/1', 'Cook', 'Hôtel Écu', 'Soups, stocks and sauces.', 'lever', 'scan', 1, 1);
    INSERT INTO applications (id, job_id, stage, origin, notes, applied_at)
    VALUES ('application', 'job', 'applied', 'discovered', 'Ask for Ana.', 2);
    INSERT INTO questions (key, label, options, answer, application_id, asked_at, answered_at)
    VALUES ('notice', 'Notice period', '[]', '30 days', 'application', 3, 4);"#;

/// Each table, index and trigger of a database, and each row of each table. The migrations give each source
/// a random id, so a source counts by its address.
fn content(db: &Connection) -> rusqlite::Result<Vec<String>> {
    let schema =
        "SELECT type || ' ' || name || ' ' || coalesce(sql, '') FROM sqlite_schema ORDER BY 1";
    let mut content = db
        .prepare(schema)?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for table in tables(db)? {
        let read = if table == "sources" { "url" } else { "*" };
        let mut select = db.prepare(&format!("SELECT {read} FROM {table}"))?;
        let columns = 0..select.column_count();
        let mut rows = select.query([])?;
        while let Some(row) = rows.next()? {
            let values = columns.clone().map(|column| row.get::<_, Value>(column));
            let values = values.collect::<rusqlite::Result<Vec<_>>>()?;
            content.push(format!("{table} {values:?}"));
        }
    }
    Ok(content)
}

#[test]
fn r2_2_a_crash_at_any_point_of_the_migrations_leaves_a_whole_version_that_opens() -> Outcome {
    for (start, held) in [(0, ""), (16, A_USERS_ROWS)] {
        let steps = Connection::open_in_memory()?;
        add_functions(&steps)?;
        let mut whole = vec![content(&steps)?];
        for (migration, version) in MIGRATIONS.iter().zip(1..) {
            steps.execute_batch(migration)?;
            if version == start {
                steps.execute_batch(held)?;
            }
            whole.push(content(&steps)?);
        }

        let folder = TempDir::new()?;
        Store::open_with(folder.path(), &MIGRATIONS[..start])?.close()?;
        Connection::open(database(folder.path()))?.execute_batch(held)?;
        let store = Store::open(folder.path())?;
        let main = fs::read(database(folder.path()))?;
        let log = fs::read(beside(folder.path(), "-wal"))?;
        store.close()?;
        let frames = frames(&log)?;
        let page = frames[1] - frames[0];
        let ends = frames.iter().filter(|at| be32(&log, *at + 4) != 0);
        let ends: Vec<usize> = ends.map(|at| at + page).collect();
        assert_eq!(
            ends.len(),
            MIGRATIONS.len() - start,
            "1 commit for each migration"
        );

        let mut versions = BTreeSet::new();
        let mut before = WAL_HEADER;
        for end in ends {
            let mut lost_a_page = log.clone();
            lost_a_page[before..before + page].fill(0);
            let crashes = [
                ("after a commit", &log[..end]),
                ("before the last page of a commit", &log[..end - page]),
                ("inside the last page of a commit", &log[..end - page / 2]),
                ("with a page that never reached the disk", &lost_a_page),
            ];
            for (when, left) in crashes {
                let crashed = TempDir::new()?;
                fs::write(database(crashed.path()), &main)?;
                fs::write(beside(crashed.path(), "-wal"), left)?;
                let db = Connection::open(database(crashed.path()))?;
                db.execute_batch("PRAGMA synchronous = OFF;")?;
                add_functions(&db)?;
                let version = user_version(&db)? as usize;
                assert_eq!(content(&db)?, whole[version], "version {version}, {when}");
                let check: String = db.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
                assert_eq!(check, "ok", "version {version}, {when}");
                db.close().map_err(|(_, error)| error)?;
                if versions.insert(version) {
                    Store::open(crashed.path())?.close()?;
                    let db = read_only(&database(crashed.path()))?;
                    assert_eq!(
                        content(&db)?,
                        whole[MIGRATIONS.len()],
                        "from version {version}"
                    );
                }
            }
            before = end;
        }
        assert_eq!(versions, (start..=MIGRATIONS.len()).collect());
    }
    Ok(())
}

/// The table that a migration makes holds how far SQLite waits for the disk while that migration runs.
/// [1 is NORMAL, which syncs at a checkpoint, and 2 is FULL, which syncs at each commit][levels].
///
/// [levels]: https://www.sqlite.org/pragma.html#pragma_synchronous
#[tokio::test]
async fn r2_2_only_the_last_migration_waits_for_the_disk_and_every_commit_after_it() -> Outcome {
    let folder = TempDir::new()?;
    let waits = |table: &str| {
        format!("CREATE TABLE {table} AS SELECT synchronous AS waits FROM pragma_synchronous;")
    };
    let migrations = [waits("a"), waits("b"), waits("c")];
    let migrations = migrations.each_ref().map(String::as_str);
    let store = Store::open_with(folder.path(), &migrations)?;
    let sql = "SELECT a.waits, b.waits, c.waits FROM a, b, c";
    let levels: [i64; 3] = store
        .read(move |db| {
            Ok(db.query_row(sql, [], |row| Ok([row.get(0)?, row.get(1)?, row.get(2)?]))?)
        })
        .await?;
    assert_eq!(levels, [1, 1, 2]);
    assert_eq!(pragmas(&store).await?["synchronous"], "2");
    store.close()?;
    let store = Store::open_with(folder.path(), &migrations)?;
    let level = pragmas(&store).await?["synchronous"].clone();
    assert_eq!(level, "2", "with no migration to run");
    Ok(())
}

#[test]
fn r2_3_every_table_of_the_latest_schema_has_a_writer() -> Outcome {
    let folder = TempDir::new()?;
    Store::open(folder.path())?.close()?;
    assert_eq!(
        tables(&read_only(&database(folder.path()))?)?,
        [
            "app_clock",
            "applicant",
            "application_events",
            "applications",
            "apply_runs",
            "boards_off",
            "chat_messages",
            "chats",
            "contacts",
            "documents",
            "form_answers",
            "held_back",
            "job_duplicates",
            "job_split_text",
            "job_split_text_config",
            "job_split_text_data",
            "job_split_text_docsize",
            "job_split_text_idx",
            "job_text",
            "job_text_config",
            "job_text_data",
            "job_text_idx",
            "jobs",
            "kind_lanes",
            "llm_calls",
            "llm_holds",
            "llm_providers",
            "llm_routes",
            "mail_account",
            "mail_applications",
            "mail_folders",
            "mails",
            "nudges",
            "onboarding",
            "operations",
            "people_account",
            "people_employers",
            "people_pauses",
            "people_spends",
            "questions",
            "referral_asks",
            "referral_people",
            "referrals",
            "referrers",
            "replies",
            "resume",
            "run_questions",
            "run_steps",
            "search_prefs",
            "settings",
            "sources"
        ]
    );
    Ok(())
}

#[test]
fn r2_2_version_1_holds_1_settings_row_and_refuses_any_other_value_or_row() -> Outcome {
    let folder = TempDir::new()?;
    Store::open_with(folder.path(), &MIGRATIONS[..1])?.close()?;
    let db = Connection::open(database(folder.path()))?;
    let row: (i64, Option<i64>, Option<i64>) = db.query_row(
        "SELECT id, operations_retention_days, log_retention_days FROM settings",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    assert_eq!(row, (1, Some(90), Some(30)));
    for (column, allowed) in [
        ("operations_retention_days", [30, 90, 365]),
        ("log_retention_days", [7, 30, 90]),
    ] {
        let accepted: Vec<i64> = (-1..=400)
            .filter(|days| {
                db.execute(&format!("UPDATE settings SET {column} = ?1"), [days])
                    .is_ok()
            })
            .collect();
        assert_eq!(accepted, allowed, "{column}");
        db.execute(&format!("UPDATE settings SET {column} = NULL"), [])?;
    }
    assert!(
        db.execute("INSERT INTO settings (id) VALUES (2)", [])
            .is_err()
    );
    Ok(())
}

#[test]
fn r1_16_version_2_adds_english_and_system_to_the_row_and_refuses_an_unknown_word() -> Outcome {
    let folder = TempDir::new()?;
    Store::open_with(folder.path(), &MIGRATIONS[..1])?.close()?;
    Store::open_with(folder.path(), &MIGRATIONS[..2])?.close()?;
    let db = Connection::open(database(folder.path()))?;
    let words = || {
        db.query_row("SELECT language, theme FROM settings", [], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
    };
    assert_eq!(words()?, ("en".to_owned(), "system".to_owned()));
    for column in ["language", "theme"] {
        for refused in ["'xx'", "'EN'", "'Dark'", "''", "1", "NULL"] {
            assert!(
                db.execute(&format!("UPDATE settings SET {column} = {refused}"), [])
                    .is_err(),
                "{column} = {refused}"
            );
        }
    }
    assert_eq!(words()?, ("en".to_owned(), "system".to_owned()));
    Ok(())
}

const STATES: [&str; 8] = [
    "queued",
    "running",
    "waiting",
    "unconfirmed",
    "succeeded",
    "failed",
    "cancelled",
    "interrupted",
];
const REQUESTERS: [&str; 4] = ["user", "agent", "schedule", "app"];

#[test]
fn r2_7_an_operation_takes_only_a_known_state_and_a_known_requester() -> Outcome {
    let folder = TempDir::new()?;
    Store::open(folder.path())?.close()?;
    let db = Connection::open(database(folder.path()))?;
    let insert = |state: &str, requested_by: &str| {
        db.execute(
            "INSERT INTO operations (id, kind, state, requested_by, created_at)
            VALUES (?1, 'data_export', ?2, ?3, 0)",
            [new_id().as_str(), state, requested_by],
        )
    };
    for state in STATES {
        for requested_by in REQUESTERS {
            assert_eq!(insert(state, requested_by)?, 1, "{state} {requested_by}");
        }
    }
    for (state, requested_by) in [("done", "user"), ("", "user"), ("queued", "casey")] {
        assert!(
            insert(state, requested_by).is_err(),
            "{state} {requested_by}"
        );
    }
    Ok(())
}

#[test]
fn r2_14_version_3_gives_step_2_s_kinds_1_lane_for_each_requester() -> Outcome {
    let folder = TempDir::new()?;
    Store::open_with(folder.path(), &MIGRATIONS[..3])?.close()?;
    let db = Connection::open(database(folder.path()))?;
    let rows: BTreeSet<(String, String, String)> = db
        .prepare("SELECT kind, requested_by, lane FROM kind_lanes")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let expected = [
        ("maintenance", "maintenance"),
        ("data_export", "data"),
        ("data_import", "data"),
        ("data_move", "data"),
    ]
    .into_iter()
    .flat_map(|(kind, lane)| {
        REQUESTERS.map(|requested_by| (kind.into(), requested_by.into(), lane.into()))
    })
    .collect();
    assert_eq!(rows, expected);
    let again = "INSERT INTO kind_lanes (kind, requested_by, lane) VALUES (?1, ?2, 'other')";
    assert!(db.execute(again, ["maintenance", "user"]).is_err());
    assert!(db.execute(again, ["scan", "casey"]).is_err());
    assert_eq!(db.execute(again, ["scan", "user"])?, 1);
    Ok(())
}

#[test]
fn r2_44_version_3_starts_1_running_time_at_0_and_refuses_a_second() -> Outcome {
    let folder = TempDir::new()?;
    Store::open_with(folder.path(), &MIGRATIONS[..3])?.close()?;
    let db = Connection::open(database(folder.path()))?;
    let row: (i64, i64) = db.query_row("SELECT id, running_ms FROM app_clock", [], |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    assert_eq!(row, (1, 0));
    assert!(
        db.execute("INSERT INTO app_clock (id, running_ms) VALUES (2, 0)", [])
            .is_err()
    );
    Ok(())
}

fn first_statement_that_fails(db: &Connection) -> Option<String> {
    STATEMENTS
        .iter()
        .copied()
        .flatten()
        .find_map(|sql| db.prepare(sql).err())
        .map(|error| error.to_string())
}

#[test]
fn r2_2_every_named_statement_prepares_against_the_latest_schema() -> Outcome {
    let folder = TempDir::new()?;
    Store::open(folder.path())?.close()?;
    let db = Connection::open(database(folder.path()))?;
    add_functions(&db)?;
    assert!(STATEMENTS.iter().copied().flatten().count() > 0);
    assert_eq!(first_statement_that_fails(&db), None);

    db.execute_batch("ALTER TABLE settings RENAME COLUMN log_retention_days TO log_days")?;
    assert!(
        first_statement_that_fails(&db)
            .is_some_and(|error| error.contains("no such column: log_retention_days"))
    );
    Ok(())
}

#[test]
fn r2_6_migrating_keeps_the_old_database_whole_as_its_backup() -> Outcome {
    let folder = TempDir::new()?;
    Store::open_with(folder.path(), WITH_NOTES)?.close()?;
    add(&Connection::open(database(folder.path()))?, "kept")?;

    Store::open_with(folder.path(), WITH_PINNED)?.close()?;

    assert_eq!(
        names(&folder.path().join("backups"))?,
        BTreeSet::from(["2.sqlite".to_owned()])
    );
    let old = read_only(&backup(folder.path(), "2.sqlite"))?;
    assert_eq!(user_version(&old)?, 2);
    assert_eq!(bodies(&old)?, ["kept"]);
    assert!(old.prepare("SELECT pinned FROM notes").is_err());
    let checked: String = old.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    assert_eq!(checked, "ok");
    let new = read_only(&database(folder.path()))?;
    assert_eq!(user_version(&new)?, 3);
    assert_eq!(bodies(&new)?, ["kept"]);
    assert!(new.prepare("SELECT pinned FROM notes").is_ok());
    Ok(())
}

#[test]
fn r2_6_after_a_migration_that_failed_the_next_open_makes_a_fresh_backup_and_migrates() -> Outcome {
    let folder = TempDir::new()?;
    Store::open_with(folder.path(), WITH_NOTES)?.close()?;
    add(&Connection::open(database(folder.path()))?, "first")?;
    assert!(Store::open_with(folder.path(), WITH_BROKEN).is_err());
    assert_eq!(
        bodies(&read_only(&backup(folder.path(), "2.sqlite"))?)?,
        ["first"]
    );
    add(&Connection::open(database(folder.path()))?, "second")?;

    Store::open_with(folder.path(), WITH_PINNED)?.close()?;

    assert_eq!(
        bodies(&read_only(&backup(folder.path(), "2.sqlite"))?)?,
        ["first", "second"]
    );
    assert_eq!(user_version(&read_only(&database(folder.path()))?)?, 3);
    Ok(())
}

#[test]
fn r2_6_a_backup_that_a_kill_cut_short_is_replaced() -> Outcome {
    let folder = TempDir::new()?;
    Store::open_with(folder.path(), WITH_NOTES)?.close()?;
    add(&Connection::open(database(folder.path()))?, "kept")?;
    fs::create_dir(folder.path().join("backups"))?;
    fs::write(backup(folder.path(), "2.sqlite.partial"), [7; 1000])?;
    fs::write(backup(folder.path(), "2.sqlite.partial-journal"), [7; 1000])?;

    Store::open_with(folder.path(), WITH_PINNED)?.close()?;

    assert_eq!(
        names(&folder.path().join("backups"))?,
        BTreeSet::from(["2.sqlite".to_owned()])
    );
    assert_eq!(
        bodies(&read_only(&backup(folder.path(), "2.sqlite"))?)?,
        ["kept"]
    );
    Ok(())
}

#[test]
fn r2_6_a_4th_backup_keeps_the_newest_3_by_version_and_no_other_file_goes() -> Outcome {
    let folder = TempDir::new()?;
    let mut migrations = vec![SETTINGS, NOTES];
    migrations.resize(11, "SELECT 1;");
    Store::open_with(folder.path(), &migrations)?.close()?;
    fs::create_dir(folder.path().join("backups"))?;
    for name in ["8.sqlite", "9.sqlite", "10.sqlite", "mine.sqlite", "7.txt"] {
        fs::write(backup(folder.path(), name), name)?;
    }
    migrations.push(PINNED);

    Store::open_with(folder.path(), &migrations)?.close()?;

    assert_eq!(
        names(&folder.path().join("backups"))?,
        ["9.sqlite", "10.sqlite", "11.sqlite", "mine.sqlite", "7.txt"]
            .map(str::to_owned)
            .into()
    );
    Ok(())
}

#[test]
fn r2_6_a_backup_that_fails_stops_the_migration_and_names_the_bytes_it_needs() -> Outcome {
    let folder = TempDir::new()?;
    Store::open_with(folder.path(), WITH_NOTES)?.close()?;
    let db = Connection::open(database(folder.path()))?;
    db.execute(ADD_MANY, [5000])?;
    db.execute("DELETE FROM notes WHERE id > 2500", [])?;
    let free_pages: u32 = db.query_row("PRAGMA freelist_count", [], |row| row.get(0))?;
    let page_size: u32 = db.query_row("PRAGMA page_size", [], |row| row.get(0))?;
    db.close().map_err(|(_, error)| error)?;
    assert!(free_pages > 0);
    fs::write(folder.path().join("backups"), "a file, not a folder")?;
    let before = bytes(folder.path())?;
    let size = fs::metadata(database(folder.path()))?.len();

    let refused = Store::open_with(folder.path(), WITH_PINNED);

    assert!(
        matches!(refused, Err(StoreError::BackupFailed { needed_bytes, .. })
            if needed_bytes == size - u64::from(free_pages * page_size)),
        "{:?}",
        refused.err()
    );
    assert_eq!(bytes(folder.path())?, before);
    Ok(())
}

#[test]
fn r2_6_a_leftover_that_can_not_go_fails_the_backup_and_nothing_migrates() -> Outcome {
    for leftover in ["2.sqlite.partial", "2.sqlite.partial-journal"] {
        let folder = TempDir::new()?;
        Store::open_with(folder.path(), WITH_NOTES)?.close()?;
        fs::create_dir_all(backup(folder.path(), leftover))?;
        let before = bytes(folder.path())?;

        let refused = Store::open_with(folder.path(), WITH_PINNED);

        assert!(
            matches!(refused, Err(StoreError::BackupFailed { .. })),
            "{leftover}: {:?}",
            refused.err()
        );
        assert_eq!(bytes(folder.path())?, before, "{leftover}");
    }
    Ok(())
}

#[test]
fn r2_6_a_folder_name_with_quotes_spaces_and_url_marks_backs_up_and_migrates() -> Outcome {
    let home = TempDir::new()?;
    let folder = home.path().join(if cfg!(windows) {
        "O'Brien's jobs %41 #1 é"
    } else {
        "O'Brien's jobs ?mode=ro %41 #1 \"é\""
    });
    Store::open_with(&folder, WITH_NOTES)?.close()?;
    Store::open_with(&folder, WITH_PINNED)?.close()?;
    assert_eq!(names(home.path())?.len(), 1);
    assert_eq!(user_version(&read_only(&database(&folder))?)?, 3);
    assert_eq!(user_version(&read_only(&backup(&folder, "2.sqlite"))?)?, 2);
    Ok(())
}

const WAL_HEADER: usize = 32;
const FRAME_HEADER: usize = 24;

fn be32(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn frames(wal: &[u8]) -> Result<Vec<usize>, Box<dyn Error>> {
    let page = usize::try_from(be32(wal, 8))?;
    Ok((WAL_HEADER..wal.len())
        .step_by(FRAME_HEADER + page)
        .collect())
}

fn commit(db: &mut Connection, version: u32, sql: &str) -> rusqlite::Result<()> {
    let transaction = db.transaction()?;
    transaction.execute_batch(sql)?;
    transaction.pragma_update(None, "user_version", version)?;
    transaction.commit()
}

fn copy_the_3_files(from: &Path, to: &Path) -> Outcome {
    for suffix in ["", "-wal", "-shm"] {
        if beside(from, suffix).exists() {
            fs::copy(beside(from, suffix), beside(to, suffix))?;
        }
    }
    Ok(())
}

/// The bytes a newer app leaves when it is killed: version 5 in the main file, then the commits of
/// versions 6 and 9999 in the `-wal` alone.
fn killed_newer_app(folder: &Path) -> Outcome {
    let live = TempDir::new()?;
    let mut db = Connection::open(database(live.path()))?;
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;")?;
    commit(&mut db, 5, "CREATE TABLE five (id INTEGER PRIMARY KEY);")?;
    db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
    commit(&mut db, 6, "CREATE TABLE six (id INTEGER PRIMARY KEY);")?;
    commit(
        &mut db,
        9999,
        "CREATE TABLE future (id INTEGER PRIMARY KEY);",
    )?;
    copy_the_3_files(live.path(), folder)?;
    let wal = fs::read(beside(folder, "-wal"))?;
    let pages: Vec<u32> = frames(&wal)?.into_iter().map(|at| be32(&wal, at)).collect();
    assert_eq!(pages, [1, 3, 1, 4]);
    Ok(())
}

fn killed_newer_app_with_its_wal(
    folder: &Path,
    change: impl FnOnce(&mut Vec<u8>) -> Outcome,
) -> Outcome {
    killed_newer_app(folder)?;
    edit(&beside(folder, "-wal"), change)
}

fn edit(path: &Path, change: impl FnOnce(&mut Vec<u8>) -> Outcome) -> Outcome {
    let mut bytes = fs::read(path)?;
    change(&mut bytes)?;
    fs::write(path, bytes)?;
    Ok(())
}

fn checksum(word: fn([u8; 4]) -> u32, bytes: &[u8], start: (u32, u32)) -> (u32, u32) {
    let (words, _) = bytes.as_chunks::<4>();
    let (pairs, _) = words.as_chunks::<2>();
    pairs.iter().fold(start, |(first, second), pair| {
        let first = first.wrapping_add(word(pair[0])).wrapping_add(second);
        (
            first,
            second.wrapping_add(word(pair[1])).wrapping_add(first),
        )
    })
}

fn write_every_checksum_again(wal: &mut [u8], word: fn([u8; 4]) -> u32) -> Outcome {
    let put = |at: usize, sum: (u32, u32), wal: &mut [u8]| {
        wal[at..at + 4].copy_from_slice(&sum.0.to_be_bytes());
        wal[at + 4..at + 8].copy_from_slice(&sum.1.to_be_bytes());
    };
    let page = usize::try_from(be32(wal, 8))?;
    let mut sum = checksum(word, &wal[..24], (0, 0));
    put(24, sum, wal);
    for at in frames(wal)? {
        sum = checksum(word, &wal[at..at + 8], sum);
        sum = checksum(word, &wal[at + 24..at + 24 + page], sum);
        put(at + 16, sum, wal);
    }
    Ok(())
}

fn as_sqlite_reads_it(folder: &Path) -> Result<rusqlite::Result<u32>, Box<dyn Error>> {
    let copy = TempDir::new()?;
    copy_the_3_files(folder, copy.path())?;
    Ok(Connection::open(database(copy.path())).and_then(|db| user_version(&db)))
}

type Make = Box<dyn Fn(&Path) -> Outcome>;

fn cut_the_wal(length: impl Fn(&[usize]) -> usize + 'static) -> Make {
    Box::new(move |folder| {
        killed_newer_app_with_its_wal(folder, |wal| {
            let frames = frames(wal)?;
            wal.truncate(length(&frames));
            Ok(())
        })
    })
}

fn flip_in_the_wal(at: impl Fn(&[usize]) -> usize + 'static) -> Make {
    Box::new(move |folder| {
        killed_newer_app_with_its_wal(folder, |wal| {
            let frames = frames(wal)?;
            wal[at(&frames)] ^= 0xff;
            Ok(())
        })
    })
}

/// A `-wal` with 1 commit at version 9999, whole but for a page size that SQLite never writes.
fn a_wal_with_pages_of(size: u32) -> Make {
    Box::new(move |folder| {
        killed_newer_app_with_its_wal(folder, |wal| {
            wal.truncate(WAL_HEADER);
            wal[8..12].copy_from_slice(&size.to_be_bytes());
            let mut frame = vec![0; FRAME_HEADER + usize::try_from(size)?];
            frame[3] = 1;
            frame[7] = 4;
            frame[8..16].copy_from_slice(&wal[16..24]);
            if let Some(version) = frame.get_mut(FRAME_HEADER + 60..FRAME_HEADER + 64) {
                version.copy_from_slice(&9999_u32.to_be_bytes());
            }
            wal.extend(frame);
            write_every_checksum_again(wal, u32::from_le_bytes)
        })
    })
}

fn closed_at_version(version: u32) -> Make {
    Box::new(move |folder| {
        let mut db = Connection::open(database(folder))?;
        db.execute_batch("PRAGMA journal_mode=WAL;")?;
        commit(&mut db, version, NOTES)?;
        Ok(())
    })
}

#[test]
fn r2_5_a_newer_version_is_read_as_sqlite_reads_it_and_no_byte_changes() -> Outcome {
    let states: Vec<(&str, Make, u32)> = vec![
        ("closed at version 5", closed_at_version(5), 5),
        ("closed at version 9999", closed_at_version(9999), 9999),
        ("killed", Box::new(killed_newer_app), 9999),
        (
            "killed, with no -shm",
            Box::new(|folder| {
                killed_newer_app(folder)?;
                Ok(fs::remove_file(beside(folder, "-shm"))?)
            }),
            9999,
        ),
        (
            "the -wal cut inside its last frame",
            cut_the_wal(|frames| frames[3] + 2000),
            6,
        ),
        (
            "the -wal cut 1 byte short",
            cut_the_wal(|frames| frames[3] + frames[1] - frames[0] - 1),
            6,
        ),
        (
            "the -wal cut to its first frame, which no commit follows",
            cut_the_wal(|frames| frames[1]),
            5,
        ),
        ("the -wal cut to its header", cut_the_wal(|_| 32), 5),
        ("the -wal cut inside its header", cut_the_wal(|_| 20), 5),
        ("an empty -wal", cut_the_wal(|_| 0), 5),
        (
            "a bad checksum in the newest page 1",
            flip_in_the_wal(|frames| frames[2] + 24 + 200),
            6,
        ),
        (
            "a bad checksum in the last frame",
            flip_in_the_wal(|frames| frames[3] + 24 + 300),
            6,
        ),
        (
            "a page number changed in the last frame",
            flip_in_the_wal(|frames| frames[3] + 2),
            6,
        ),
        (
            "the first half of the last frame's checksum changed",
            flip_in_the_wal(|frames| frames[3] + 16),
            6,
        ),
        (
            "the second half of the last frame's checksum changed",
            flip_in_the_wal(|frames| frames[3] + 20),
            6,
        ),
        (
            "the first salt changed in the last frame",
            flip_in_the_wal(|frames| frames[3] + 8),
            6,
        ),
        (
            "the second salt changed in the last frame",
            flip_in_the_wal(|frames| frames[3] + 12),
            6,
        ),
        ("a bad -wal magic number", flip_in_the_wal(|_| 3), 5),
        ("a bad salt in the -wal header", flip_in_the_wal(|_| 16), 5),
        ("a -wal with pages of 0 bytes", a_wal_with_pages_of(0), 5),
        (
            "a -wal with pages of 256 bytes",
            a_wal_with_pages_of(256),
            5,
        ),
        (
            "a -wal with pages of 1000 bytes",
            a_wal_with_pages_of(1000),
            5,
        ),
        (
            "a -wal with pages of 128 KiB",
            a_wal_with_pages_of(131_072),
            5,
        ),
        (
            "the first half of the -wal header's checksum changed",
            flip_in_the_wal(|_| 24),
            5,
        ),
        (
            "the second half of the -wal header's checksum changed",
            flip_in_the_wal(|_| 28),
            5,
        ),
        (
            "a -wal with big-endian checksums",
            Box::new(|folder| {
                killed_newer_app_with_its_wal(folder, |wal| {
                    wal[3] = 0x83;
                    write_every_checksum_again(wal, u32::from_be_bytes)
                })
            }),
            9999,
        ),
    ];
    for (name, make, version) in states {
        let folder = TempDir::new()?;
        make(folder.path())?;
        let before = bytes(folder.path())?;
        assert_eq!(as_sqlite_reads_it(folder.path())?, Ok(version), "{name}");

        let refused = Store::open_with(folder.path(), &[SETTINGS]);

        assert!(
            matches!(refused, Err(StoreError::TooNew { found, known: 1 }) if found == version),
            "{name}: {:?}",
            refused.err()
        );
        assert_eq!(bytes(folder.path())?, before, "{name}");
    }
    Ok(())
}

#[test]
fn r2_5_a_file_that_is_no_database_is_refused_and_no_byte_changes() -> Outcome {
    let states: Vec<(&str, Make)> = vec![
        (
            "not SQLite",
            Box::new(|folder| {
                Ok(fs::write(
                    database(folder),
                    "The candidate's notes, saved here by mistake.\n".repeat(80),
                )?)
            }),
        ),
        (
            "the first 50 bytes",
            Box::new(|folder| {
                closed_at_version(1)(folder)?;
                edit(&database(folder), |main| {
                    main.truncate(50);
                    Ok(())
                })
            }),
        ),
        (
            "the first 99 bytes",
            Box::new(|folder| {
                closed_at_version(1)(folder)?;
                edit(&database(folder), |main| {
                    main.truncate(99);
                    Ok(())
                })
            }),
        ),
        (
            "the first 100 bytes",
            Box::new(|folder| {
                closed_at_version(1)(folder)?;
                edit(&database(folder), |main| {
                    main.truncate(100);
                    Ok(())
                })
            }),
        ),
        (
            "a header over garbage",
            Box::new(|folder| {
                closed_at_version(1)(folder)?;
                edit(&database(folder), |main| {
                    main[100..].fill(0xff);
                    Ok(())
                })
            }),
        ),
        (
            "an empty main file beside a -wal that holds commits",
            Box::new(|folder| {
                killed_newer_app(folder)?;
                Ok(fs::write(database(folder), "")?)
            }),
        ),
        (
            "no main file beside a -wal that holds commits",
            Box::new(|folder| {
                killed_newer_app(folder)?;
                Ok(fs::remove_file(database(folder))?)
            }),
        ),
        (
            "a folder in place of the database",
            Box::new(|folder| Ok(fs::create_dir(database(folder))?)),
        ),
        (
            "a folder in place of the -wal",
            Box::new(|folder| {
                closed_at_version(1)(folder)?;
                Ok(fs::create_dir(beside(folder, "-wal"))?)
            }),
        ),
        (
            "a -wal in a later format",
            Box::new(|folder| {
                killed_newer_app_with_its_wal(folder, |wal| {
                    wal[4..8].copy_from_slice(&3_007_001_u32.to_be_bytes());
                    write_every_checksum_again(wal, u32::from_le_bytes)
                })
            }),
        ),
    ];
    for (name, make) in states {
        let folder = TempDir::new()?;
        make(folder.path())?;
        let before = bytes(folder.path())?;

        let refused = Store::open_with(folder.path(), &[SETTINGS]);

        assert!(
            matches!(&refused, Err(StoreError::Unreadable { path, reason })
                if *path == database(folder.path()) && !reason.is_empty()),
            "{name}: {:?}",
            refused.err()
        );
        assert_eq!(bytes(folder.path())?, before, "{name}");
    }
    Ok(())
}

#[tokio::test]
async fn r2_5_an_empty_file_is_a_new_store() -> Outcome {
    let folder = TempDir::new()?;
    fs::write(database(folder.path()), "")?;
    let store = Store::open_with(folder.path(), WITH_NOTES)?;
    assert_eq!(store.read(count).await?, 0);
    Ok(())
}

#[tokio::test]
async fn r2_5_an_empty_file_beside_a_wal_with_no_commit_is_a_new_store() -> Outcome {
    let folder = TempDir::new()?;
    cut_the_wal(|_| 32)(folder.path())?;
    fs::write(database(folder.path()), "")?;
    let store = Store::open_with(folder.path(), WITH_NOTES)?;
    assert_eq!(store.read(count).await?, 0);
    Ok(())
}

#[tokio::test]
async fn r2_5_a_folder_this_version_left_when_it_was_killed_opens_with_every_commit() -> Outcome {
    let (live, store) = notebook()?;
    store.write(|db| add(db, "committed")).await?;
    let killed = TempDir::new()?;
    copy_the_3_files(live.path(), killed.path())?;
    assert!(fs::metadata(beside(killed.path(), "-wal"))?.len() > 0);

    let store = Store::open_with(killed.path(), WITH_PINNED)?;

    assert_eq!(
        store.read(|db| Ok(bodies(db)?)).await?,
        ["committed".to_owned()]
    );
    assert_eq!(
        bodies(&read_only(&backup(killed.path(), "2.sqlite"))?)?,
        ["committed"]
    );
    Ok(())
}

#[cfg(unix)]
mod unix {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn mode(path: &Path) -> Result<u32, Box<dyn Error>> {
        Ok(fs::metadata(path)?.permissions().mode() & 0o777)
    }

    fn set_mode(path: &Path, mode: u32) -> Outcome {
        Ok(fs::set_permissions(path, fs::Permissions::from_mode(mode))?)
    }

    #[test]
    fn r2_34_the_folders_the_store_makes_open_to_their_owner_only() -> Outcome {
        let home = TempDir::new()?;
        let app = home.path().join("findsyoujobs");
        let folder = app.join("dev");
        Store::open_with(&folder, WITH_NOTES)?.close()?;
        Store::open_with(&folder, WITH_PINNED)?.close()?;
        assert_eq!(mode(&app)?, 0o700);
        assert_eq!(mode(&folder)?, 0o700);
        assert_eq!(mode(&folder.join("backups"))?, 0o700);
        Ok(())
    }

    #[test]
    fn r2_34_a_data_folder_that_others_could_read_closes_to_them_at_the_next_start() -> Outcome {
        let home = TempDir::new()?;
        let folder = home.path().join("findsyoujobs");
        fs::create_dir(&folder)?;
        set_mode(&folder, 0o755)?;
        Store::open_with(&folder, WITH_NOTES)?.close()?;
        assert_eq!(mode(&folder)?, 0o700);
        Ok(())
    }

    #[test]
    fn r2_1_a_read_only_place_is_named_and_gets_no_folder() -> Outcome {
        let home = TempDir::new()?;
        set_mode(home.path(), 0o555)?;
        let folder = home.path().join("findsyoujobs");
        let refused = Store::open(&folder);
        set_mode(home.path(), 0o755)?;
        assert!(
            matches!(&refused, Err(StoreError::FolderUnwritable { path, .. }) if *path == folder),
            "{:?}",
            refused.err()
        );
        assert!(!folder.exists());
        Ok(())
    }

    #[test]
    fn r2_1_a_read_only_folder_is_named_with_and_without_a_database_in_it() -> Outcome {
        for with_a_database in [false, true] {
            let folder = TempDir::new()?;
            if with_a_database {
                Store::open(folder.path())?.close()?;
            }
            let before = bytes(folder.path())?;
            set_mode(folder.path(), 0o555)?;
            let refused = Store::open(folder.path());
            set_mode(folder.path(), 0o755)?;
            assert!(
                matches!(&refused, Err(StoreError::FolderUnwritable { path, .. }) if path == folder.path()),
                "with a database: {with_a_database}, {:?}",
                refused.err()
            );
            assert_eq!(bytes(folder.path())?, before);
        }
        Ok(())
    }

    #[test]
    fn r2_1_a_read_only_database_is_named_at_the_start_and_not_at_the_first_write() -> Outcome {
        let folder = TempDir::new()?;
        Store::open(folder.path())?.close()?;
        set_mode(&database(folder.path()), 0o444)?;
        let before = bytes(folder.path())?;
        let refused = Store::open(folder.path());
        assert!(
            matches!(&refused, Err(StoreError::FolderUnwritable { path, .. }) if path == folder.path()),
            "{:?}",
            refused.err()
        );
        assert_eq!(bytes(folder.path())?, before);
        Ok(())
    }

    #[test]
    fn r2_5_bytes_the_app_may_not_read_are_unreadable_and_stay() -> Outcome {
        for (suffix, version) in [("", 1), ("-wal", 9999)] {
            let folder = TempDir::new()?;
            if version == 1 {
                closed_at_version(1)(folder.path())?;
            } else {
                killed_newer_app(folder.path())?;
            }
            let before = bytes(folder.path())?;
            set_mode(&beside(folder.path(), suffix), 0o000)?;
            let refused = Store::open(folder.path());
            set_mode(&beside(folder.path(), suffix), 0o644)?;
            assert!(
                matches!(&refused, Err(StoreError::Unreadable { .. })),
                "{suffix:?}: {:?}",
                refused.err()
            );
            assert_eq!(bytes(folder.path())?, before, "{suffix:?}");
        }
        Ok(())
    }

    #[tokio::test]
    #[expect(clippy::panic, reason = "the test needs jobs that panic")]
    async fn r2_40_a_connection_that_can_not_reopen_after_a_panic_is_tried_again_at_the_next_job()
    -> Outcome {
        let home = TempDir::new()?;
        let folder = home.path().join("here");
        let away = home.path().join("away");
        let store = Store::open_with(&folder, WITH_NOTES)?;
        store.write(|db| add(db, "first")).await?;

        let (from, to) = (folder.clone(), away.clone());
        let read = store
            .read(move |_| -> Result<(), StoreError> {
                fs::rename(from, to).map_err(|error| StoreError::Panicked(error.to_string()))?;
                panic!("the reader broke")
            })
            .await;
        let wrote = store
            .write(|_| -> Result<(), StoreError> { panic!("the writer broke") })
            .await;
        for (answer, message) in [(read, "the reader broke"), (wrote, "the writer broke")] {
            assert!(
                matches!(&answer, Err(StoreError::Panicked(detail))
                    if detail.contains(message) && detail.contains("unable to open database file")),
                "{answer:?}"
            );
        }
        assert!(store.read(count).await.is_err());
        assert!(store.write(|db| add(db, "lost")).await.is_err());

        fs::rename(&away, &folder)?;
        store.write(|db| add(db, "second")).await?;
        assert_eq!(
            store.read(|db| Ok(bodies(db)?)).await?,
            ["first".to_owned(), "second".to_owned()]
        );
        store.close()?;
        assert_eq!(names(&folder)?, only_the_main_file());
        Ok(())
    }
}

#[cfg(target_os = "macos")]
mod full_disk {
    use std::process::Command;

    use super::*;

    struct SmallDisk {
        mount: PathBuf,
        _image: TempDir,
    }

    impl SmallDisk {
        fn of_4_mb() -> Result<Self, Box<dyn Error>> {
            let image = TempDir::new()?;
            let file = image.path().join("small.dmg");
            let mount = image.path().join("mount");
            run(Command::new("hdiutil")
                .args(["create", "-quiet", "-size", "4m", "-fs", "HFS+"])
                .args(["-volname", "findsyoujobs-test"])
                .arg(&file))?;
            run(Command::new("hdiutil")
                .args(["attach", "-quiet", "-nobrowse", "-mountpoint"])
                .args([&mount, &file]))?;
            Ok(Self {
                mount,
                _image: image,
            })
        }
    }

    impl Drop for SmallDisk {
        fn drop(&mut self) {
            if let Err(error) = run(Command::new("hdiutil")
                .args(["detach", "-quiet", "-force"])
                .arg(&self.mount))
            {
                eprintln!("the small disk stayed mounted: {error}");
            }
        }
    }

    fn run(command: &mut Command) -> Outcome {
        let output = command.output()?;
        if output.status.success() {
            return Ok(());
        }
        Err(format!(
            "{command:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into())
    }

    #[test]
    fn r2_6_a_disk_too_full_for_the_backup_stops_the_migration_and_keeps_every_byte() -> Outcome {
        let disk = SmallDisk::of_4_mb()?;
        let folder = disk.mount.join("findsyoujobs");
        Store::open_with(&folder, WITH_NOTES)?.close()?;
        let db = Connection::open(database(&folder))?;
        db.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA journal_mode=OFF;")?;
        db.execute(ADD_MANY, [150_000])?;
        db.execute_batch("PRAGMA journal_mode=WAL;")?;
        db.close().map_err(|(_, error)| error)?;
        let before = fs::read(database(&folder))?;

        let refused = Store::open_with(&folder, WITH_PINNED);

        assert!(
            matches!(&refused, Err(StoreError::BackupFailed { needed_bytes, reason })
                if *needed_bytes == before.len() as u64 && reason.contains("full")),
            "{:?}",
            refused.err()
        );
        assert!(fs::read(database(&folder))? == before);
        assert_eq!(names(&folder.join("backups"))?, BTreeSet::new());
        assert_eq!(user_version(&read_only(&database(&folder))?)?, 2);
        Ok(())
    }

    #[tokio::test]
    async fn r2_1_a_write_on_a_full_disk_fails_whole_and_the_store_still_works() -> Outcome {
        let disk = SmallDisk::of_4_mb()?;
        let store = Store::open_with(&disk.mount.join("findsyoujobs"), WITH_NOTES)?;
        store.write(|db| add(db, "first")).await?;

        let refused = store
            .write(|db| Ok(db.execute(ADD_MANY, [1_000_000])?))
            .await;

        assert!(
            matches!(&refused, Err(StoreError::Sqlite(error)) if error.to_string().contains("full")),
            "{refused:?}"
        );
        store.write(|db| add(db, "second")).await?;
        assert_eq!(
            store.read(|db| Ok(bodies(db)?)).await?,
            ["first".to_owned(), "second".to_owned()]
        );
        Ok(())
    }
}

#[tokio::test]
async fn r2_1_a_read_after_a_write_sees_what_it_committed() -> Outcome {
    let (_folder, store) = notebook()?;
    let id = store
        .write(|db| {
            add(db, "hello")?;
            Ok(db.last_insert_rowid())
        })
        .await?;
    let found: (i64, String) = store
        .read(|db| {
            Ok(db.query_row("SELECT id, body FROM notes", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?)
        })
        .await?;
    assert_eq!(found, (id, "hello".to_owned()));
    Ok(())
}

#[tokio::test]
async fn r2_1_a_write_that_returns_an_error_changes_no_row() -> Outcome {
    let (_folder, store) = notebook()?;
    let refused = store
        .write(|db| {
            add(db, "half")?;
            db.execute("INSERT INTO notes (body) VALUES (NULL)", [])?;
            Ok(())
        })
        .await;
    assert!(
        matches!(&refused, Err(StoreError::Sqlite(error)) if error.to_string().contains("notes.body")),
        "{refused:?}"
    );
    assert_eq!(store.read(count).await?, 0);
    store.write(|db| add(db, "whole")).await?;
    assert_eq!(store.read(count).await?, 1);
    Ok(())
}

#[tokio::test]
async fn r2_1_the_reader_can_not_write() -> Outcome {
    let (_folder, store) = notebook()?;
    let refused = store.read(|db| add(db, "from the reader")).await;
    assert!(
        matches!(&refused, Err(StoreError::Sqlite(error)) if error.to_string().contains("readonly")),
        "{refused:?}"
    );
    assert_eq!(store.read(count).await?, 0);
    Ok(())
}

#[tokio::test]
async fn r2_1_2_reads_finish_while_a_write_is_open_and_see_none_of_it() -> Outcome {
    let (_folder, store) = notebook()?;
    store.write(|db| add(db, "before")).await?;
    let (entered, inside) = oneshot::channel();
    let (release, released) = mpsc::channel();
    let write = store.write(move |db| {
        add(db, "during")?;
        assert_eq!(entered.send(()), Ok(()));
        assert_eq!(arrived(&released), Ok(()));
        Ok(())
    });
    let reads = async {
        inside.await?;
        let seen = tokio::join!(store.read(count), store.read(count));
        release.send(())?;
        Ok::<_, Box<dyn Error>>((seen.0?, seen.1?))
    };
    let (wrote, seen) = tokio::join!(write, reads);
    wrote?;
    assert_eq!(seen?, (1, 1));
    assert_eq!(store.read(count).await?, 2);
    Ok(())
}

#[tokio::test]
async fn r2_1_1_read_job_sees_1_state_of_the_store() -> Outcome {
    let (_folder, store) = notebook()?;
    let (entered, inside) = oneshot::channel();
    let (release, released) = mpsc::channel();
    let read = store.read(move |db| {
        let first = count(db)?;
        assert_eq!(entered.send(()), Ok(()));
        assert_eq!(arrived(&released), Ok(()));
        Ok((first, count(db)?))
    });
    let write = async {
        inside.await?;
        store.write(|db| add(db, "between")).await?;
        release.send(())?;
        Ok::<_, Box<dyn Error>>(())
    };
    let (seen, wrote) = tokio::join!(read, write);
    wrote?;
    assert_eq!(seen?, (0, 0));
    assert_eq!(store.read(count).await?, 1);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn r2_1_1_000_calls_from_50_tasks_finish_with_no_locked_database() -> Outcome {
    let (_folder, store) = notebook()?;
    let store = Arc::new(store);
    let tasks: Vec<_> = (0..50)
        .map(|task| {
            let store = Arc::clone(&store);
            tokio::spawn(async move {
                for call in 0..20 {
                    if call % 5 == 0 {
                        store
                            .write(move |db| add(db, &format!("{task} {call}")))
                            .await?;
                    } else {
                        store.read(count).await?;
                    }
                }
                Ok::<_, StoreError>(())
            })
        })
        .collect();
    for task in tasks {
        task.await??;
    }
    assert_eq!(store.read(count).await?, 200);
    Ok(())
}

#[tokio::test]
async fn r2_1_a_read_finishes_while_a_100_000_row_write_still_holds_its_transaction() -> Outcome {
    let (_folder, store) = notebook()?;
    let (entered, inside) = oneshot::channel();
    let (release, released) = mpsc::channel();
    let write = store.write(move |db| {
        db.execute(ADD_MANY, [100_000])?;
        assert_eq!(entered.send(()), Ok(()));
        assert_eq!(arrived(&released), Ok(()));
        count(db)
    });
    let read = async {
        inside.await?;
        let seen = store.read(count).await?;
        release.send(())?;
        Ok::<_, Box<dyn Error>>(seen)
    };
    let (wrote, seen) = tokio::join!(write, read);
    assert_eq!((seen?, wrote?), (0, 100_000));
    assert_eq!(store.read(count).await?, 100_000);
    Ok(())
}

#[tokio::test]
async fn r2_16_what_follows_a_commit_sees_it_and_runs_before_the_next_job_and_before_the_caller_hears()
-> Outcome {
    let (folder, store) = notebook()?;
    let file = folder.path().join(FILE_NAME);
    let (told, heard) = mpsc::channel();
    let follows = |note: &'static str| {
        let (told, file) = (told.clone(), file.clone());
        move |_: &i64| {
            let seen = Connection::open(&file).map(|other| count(&other));
            assert_eq!(told.send(format!("{note}, then {seen:?}")), Ok(()));
        }
    };
    let job = |note: &'static str| {
        let told = told.clone();
        move |db: &Connection| {
            add(db, note)?;
            assert_eq!(told.send(format!("{note} runs")), Ok(()));
            count(db)
        }
    };
    let (first, second) = tokio::join!(
        store.write_then(job("first"), follows("first")),
        store.write_then(job("second"), follows("second"))
    );
    assert_eq!((first?, second?), (1, 2));
    assert_eq!(
        heard.try_iter().collect::<Vec<_>>(),
        [
            "first runs",
            "first, then Ok(Ok(1))",
            "second runs",
            "second, then Ok(Ok(2))"
        ]
    );
    Ok(())
}

#[tokio::test]
#[expect(clippy::panic, reason = "the test needs a job that panics")]
async fn r2_16_nothing_follows_a_job_that_rolled_back() -> Outcome {
    let (_folder, store) = notebook()?;
    let (told, heard) = mpsc::channel();
    let follows = || {
        let told = told.clone();
        move |(): &()| assert_eq!(told.send(()), Ok(()))
    };
    let refused = store
        .write_then(|db| Ok(db.execute_batch("SELECT nothing")?), follows())
        .await;
    assert!(matches!(refused, Err(StoreError::Sqlite(_))));
    let broke = store
        .write_then(
            |_| -> Result<(), StoreError> { panic!("the job broke") },
            follows(),
        )
        .await;
    assert!(matches!(broke, Err(StoreError::Panicked(_))));
    store.write_then(|_| Ok(()), follows()).await?;
    assert_eq!(heard.try_iter().count(), 1);
    Ok(())
}

#[tokio::test]
#[expect(clippy::panic, reason = "the check breaks each job that added a note")]
async fn r2_40_a_check_before_the_commit_sees_the_job_s_rows_and_can_break_it() -> Outcome {
    let (_folder, store) = notebook()?;
    store.before_commit(|db| {
        if !matches!(count(db), Ok(0)) {
            panic!("the check broke");
        }
    })?;
    store.write(|_| Ok(())).await?;
    let broken = store.write(|db| add(db, "lost")).await;
    assert!(matches!(broken, Err(StoreError::Panicked(_))));
    assert_eq!(store.read(count).await?, 0);
    Ok(())
}

#[tokio::test]
async fn r2_16_what_follows_a_commit_runs_when_its_caller_left() -> Outcome {
    let (_folder, store) = notebook()?;
    let (release, released) = mpsc::channel();
    let (told, heard) = mpsc::channel();
    let counts = move |db: &_| {
        assert_eq!(arrived(&released), Ok(()));
        count(db)
    };
    let write = store.write_then(counts, move |_| assert_eq!(told.send(()), Ok(())));
    tokio::select! {
        biased;
        answer = write => return Err(format!("the write ended first: {answer:?}").into()),
        () = std::future::ready(()) => {}
    }
    release.send(())?;
    store.write(count).await?;
    assert_eq!(heard.try_iter().count(), 1);
    Ok(())
}

#[tokio::test]
async fn r2_1_a_write_whose_caller_left_still_commits_whole() -> Outcome {
    let (_folder, store) = notebook()?;
    let (release, released) = mpsc::channel();
    let running = store.write(move |db| {
        assert_eq!(arrived(&released), Ok(()));
        add(db, "running")
    });
    let queued = store.write(|db| add(db, "queued"));
    tokio::select! {
        biased;
        answers = async { tokio::join!(running, queued) } => {
            return Err(format!("the writes ended first: {answers:?}").into());
        }
        () = std::future::ready(()) => {}
    }
    release.send(())?;
    store.write(|db| add(db, "after")).await?;
    assert_eq!(
        store.read(|db| Ok(bodies(db)?)).await?,
        ["running", "queued", "after"]
    );
    Ok(())
}

async fn pragmas(store: &Store) -> Result<BTreeMap<&'static str, String>, StoreError> {
    store
        .write(|db| {
            [
                "journal_mode",
                "foreign_keys",
                "busy_timeout",
                "synchronous",
                "fullfsync",
                "checkpoint_fullfsync",
            ]
            .into_iter()
            .map(|name| {
                let value = db.pragma_query_value(None, name, |row| {
                    row.get_ref(0).map(|value| match value.as_i64() {
                        Ok(number) => number.to_string(),
                        Err(_) => String::from_utf8_lossy(value.as_bytes().unwrap_or_default())
                            .into_owned(),
                    })
                })?;
                Ok((name, value))
            })
            .collect()
        })
        .await
}

#[tokio::test]
#[expect(clippy::panic, reason = "the test needs a job that panics")]
async fn r2_40_a_write_that_panics_rolls_back_answers_store_panicked_and_reopens() -> Outcome {
    let (_folder, store) = notebook()?;
    let durable = BTreeMap::from([
        ("journal_mode", "wal".to_owned()),
        ("foreign_keys", "1".to_owned()),
        ("busy_timeout", "5000".to_owned()),
        ("synchronous", "2".to_owned()),
        ("fullfsync", "1".to_owned()),
        ("checkpoint_fullfsync", "1".to_owned()),
    ]);
    assert_eq!(pragmas(&store).await?, durable);

    let refused = store
        .write(|db| -> Result<(), StoreError> {
            add(db, "half")?;
            panic!("the job broke")
        })
        .await;

    assert!(
        matches!(&refused, Err(StoreError::Panicked(detail)) if detail.contains("the job broke")),
        "{refused:?}"
    );
    assert_eq!(store.read(count).await?, 0);
    store.write(|db| add(db, "whole")).await?;
    assert_eq!(store.read(count).await?, 1);
    assert_eq!(pragmas(&store).await?, durable);
    Ok(())
}

#[tokio::test]
#[expect(clippy::panic, reason = "the test needs a job that panics")]
async fn r2_40_a_read_that_panics_answers_store_panicked_and_the_next_read_works() -> Outcome {
    let (_folder, store) = notebook()?;
    store.write(|db| add(db, "kept")).await?;
    let refused = store
        .read(|db| -> Result<(), StoreError> { panic!("read {} rows", count(db)?) })
        .await;
    assert!(
        matches!(&refused, Err(StoreError::Panicked(detail)) if detail.contains("read 1 rows")),
        "{refused:?}"
    );
    assert_eq!(store.read(count).await?, 1);
    assert!(store.read(|db| add(db, "from the reader")).await.is_err());
    Ok(())
}

#[tokio::test]
#[expect(clippy::panic, reason = "the test needs a job that panics")]
async fn r2_40_a_settings_write_that_panics_before_its_commit_keeps_the_old_values() -> Outcome {
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    let old = store.read(settings::get).await?;
    let refused = store
        .write(|db| -> Result<(), StoreError> {
            settings::set(
                db,
                &settings::Settings {
                    operations_retention_days: None,
                    log_retention_days: None,
                    language: "ar".to_owned(),
                    theme: "dark".to_owned(),
                    country: Some("IN".to_owned()),
                    scoring_cap: None,
                    spend_limit_month_usd: None,
                    spend_limit_day_usd: None,
                    extra_usage_allowed: true,
                    autopilot_apply: false,
                    stops_before_submit: false,
                    autopilot_min_score: 90,
                },
            )?;
            panic!("broke before the commit")
        })
        .await;
    assert!(matches!(refused, Err(StoreError::Panicked(_))));
    assert_eq!(store.read(settings::get).await?, old);
    Ok(())
}

#[tokio::test]
async fn r2_12_the_settings_a_job_sets_read_back_and_null_means_for_good() -> Outcome {
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    for (operations_retention_days, log_retention_days, language, theme, country) in [
        (Some(30), None, "ar", "dark", Some("AE")),
        (None, Some(7), "zh", "light", None),
        (Some(365), Some(90), "en", "system", Some("IN")),
    ] {
        let asked = settings::Settings {
            operations_retention_days,
            log_retention_days,
            language: language.to_owned(),
            theme: theme.to_owned(),
            country: country.map(str::to_owned),
            scoring_cap: country.map(|_| 8),
            spend_limit_month_usd: country.map(|_| 12.5),
            spend_limit_day_usd: country.map(|_| 0.0),
            extra_usage_allowed: country.is_some(),
            autopilot_apply: country.is_none(),
            stops_before_submit: country.is_some(),
            autopilot_min_score: country.map_or(75, |_| 50),
        };
        let sent = asked.clone();
        store.write(move |db| settings::set(db, &sent)).await?;
        assert_eq!(store.read(settings::get).await?, asked);
    }
    Ok(())
}

#[tokio::test]
async fn r2_12_a_stored_window_of_the_wrong_type_is_an_error_and_never_a_default() -> Outcome {
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    let outside = Connection::open(database(folder.path()))?;
    outside.execute_batch("PRAGMA ignore_check_constraints = ON")?;
    let stored_settings = |column: &str, value: &str| {
        outside.execute_batch(&format!(
            "UPDATE settings SET operations_retention_days = 90, log_retention_days = 30;
            UPDATE settings SET {column} = {value}"
        ))
    };
    let columns = ["operations_retention_days", "log_retention_days"];
    for (index, column) in columns.into_iter().enumerate() {
        let wrong = |found| rusqlite::Error::InvalidColumnType(index, column.to_owned(), found);
        for (value, refused) in [
            ("'forever'", wrong(Type::Text)),
            ("30.5", wrong(Type::Real)),
            ("x'1e'", wrong(Type::Blob)),
            ("-1", rusqlite::Error::IntegralValueOutOfRange(index, -1)),
            (
                "65536",
                rusqlite::Error::IntegralValueOutOfRange(index, 65_536),
            ),
        ] {
            stored_settings(column, value)?;
            let answer = store.read(settings::get).await;
            assert!(
                matches!(&answer, Err(StoreError::Sqlite(error)) if *error == refused),
                "{column} = {value}: {answer:?}"
            );
        }
    }
    for (column, for_good) in columns
        .into_iter()
        .zip([(None, Some(30)), (Some(90), None)])
    {
        stored_settings(column, "NULL")?;
        let read = store.read(settings::get).await?;
        assert_eq!(
            (read.operations_retention_days, read.log_retention_days),
            for_good,
            "{column} = NULL"
        );
    }
    outside.execute_batch("DELETE FROM settings")?;
    let answer = store.read(settings::get).await;
    assert!(
        matches!(
            answer,
            Err(StoreError::Sqlite(rusqlite::Error::QueryReturnedNoRows))
        ),
        "no row: {answer:?}"
    );
    Ok(())
}

#[tokio::test]
async fn r2_42_close_leaves_only_the_main_file_after_10_000_rows_written_and_read() -> Outcome {
    let (folder, store) = notebook()?;
    for round in 1..=20 {
        store.write(|db| Ok(db.execute(ADD_MANY, [500])?)).await?;
        assert_eq!(store.read(count).await?, round * 500);
    }
    assert!(beside(folder.path(), "-wal").exists() && beside(folder.path(), "-shm").exists());

    store.close()?;

    assert_eq!(names(folder.path())?, only_the_main_file());
    assert_eq!(count(&read_only(&database(folder.path()))?)?, 10_000);
    Ok(())
}

#[tokio::test]
#[expect(clippy::panic, reason = "the test needs a job that panics")]
async fn r2_42_close_leaves_only_the_main_file_when_the_last_write_panicked() -> Outcome {
    let (folder, store) = notebook()?;
    store.write(|db| add(db, "kept")).await?;
    let refused = store
        .write(|_| -> Result<(), StoreError> { panic!("the last job broke") })
        .await;
    assert!(refused.is_err());
    store.close()?;
    assert_eq!(names(folder.path())?, only_the_main_file());
    assert_eq!(
        bodies(&read_only(&database(folder.path()))?)?,
        ["kept".to_owned()]
    );
    Ok(())
}

#[tokio::test]
async fn r2_42_close_waits_for_the_jobs_asked_before_it() -> Outcome {
    let (folder, store) = notebook()?;
    let store = Arc::new(store);
    let (release, released) = mpsc::channel();
    let asked = [Some(released), None, None].map(|gate| {
        let store = Arc::clone(&store);
        tokio::spawn(async move {
            store
                .write(move |db| {
                    if let Some(gate) = gate {
                        assert_eq!(arrived(&gate), Ok(()));
                    }
                    add(db, "asked before the close")
                })
                .await
        })
    });
    tokio::task::yield_now().await;
    release.send(())?;

    store.close()?;

    assert_eq!(names(folder.path())?, only_the_main_file());
    assert_eq!(count(&read_only(&database(folder.path()))?)?, 3);
    for write in asked {
        write.await??;
    }
    Ok(())
}

#[tokio::test]
async fn r2_42_after_a_close_every_call_answers_store_panicked_and_a_second_close_is_fine()
-> Outcome {
    let (folder, store) = notebook()?;
    store.close()?;
    let answers = [
        store.read(count).await,
        store
            .write(|db| {
                add(db, "too late")?;
                count(db)
            })
            .await,
    ];
    for answer in answers {
        assert!(
            matches!(&answer, Err(StoreError::Panicked(detail)) if detail.contains("closed")),
            "{answer:?}"
        );
    }
    store.close()?;
    assert_eq!(names(folder.path())?, only_the_main_file());
    assert_eq!(count(&read_only(&database(folder.path()))?)?, 0);
    Ok(())
}

#[tokio::test]
async fn r2_42_a_store_that_is_dropped_closes_first() -> Outcome {
    let (folder, store) = notebook()?;
    store.write(|db| add(db, "kept")).await?;
    assert!(beside(folder.path(), "-wal").exists());
    drop(store);
    assert_eq!(names(folder.path())?, only_the_main_file());
    Ok(())
}

#[test]
fn r2_1_every_failure_says_what_failed_and_where() -> Outcome {
    let path = || PathBuf::from("the-data-folder");
    let reason = || "the reason".to_owned();
    let sqlite = Connection::open_in_memory()?.execute_batch("SELECT nobody");
    let sqlite = sqlite.err().ok_or("the broken statement ran")?;
    for (failure, parts) in [
        (StoreError::TooNew { found: 9, known: 4 }, ["9", "4"]),
        (
            StoreError::Unreadable {
                path: path(),
                reason: reason(),
            },
            ["the-data-folder", "the reason"],
        ),
        (
            StoreError::FolderUnwritable {
                path: path(),
                reason: reason(),
            },
            ["the-data-folder", "the reason"],
        ),
        (
            StoreError::BackupFailed {
                needed_bytes: 547_631_104,
                reason: reason(),
            },
            ["547631104 bytes", "the reason"],
        ),
        (
            StoreError::MigrationFailed {
                version: 3,
                reason: reason(),
            },
            ["migration 3", "the reason"],
        ),
        (StoreError::Panicked(reason()), ["store", "the reason"]),
        (StoreError::Sqlite(sqlite), ["no such column", "nobody"]),
    ] {
        let text = failure.to_string();
        for part in parts {
            assert!(text.contains(part), "{text} names no {part}");
        }
    }
    Ok(())
}

#[test]
fn r2_23_ids_are_uuid_v7_strings_that_sort_in_the_order_they_were_made() {
    let ids: Vec<String> = (0..1000).map(|_| new_id()).collect();
    for pair in ids.windows(2) {
        assert!(pair[0] < pair[1], "{pair:?}");
    }
    for id in &ids {
        assert_eq!(id.len(), 36, "{id}");
        assert_eq!(id.as_bytes()[14], b'7', "{id}");
    }
}

#[tokio::test]
async fn r4_16_the_preferences_a_job_sets_read_back_whole() -> Outcome {
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    let fresh = store.read(prefs::get).await?;
    assert_eq!((fresh.floor, fresh.places), (None, None));
    assert_eq!(fresh.job_types.as_array().map(Vec::len), Some(8));
    assert_eq!(fresh.scan_every, "day");
    let asked = prefs::Preferences {
        titles: json!(["Pilot"]),
        places: Some(json!([{ "geonames_id": 1_259_229, "label": "Pune", "kind": "city" }])),
        remote: false,
        hybrid: true,
        onsite: false,
        job_types: json!(["contract"]),
        floor: Some((1_200_000, "INR".to_owned())),
        freshness_days: Some(7),
        exclude_companies: json!(["Acme"]),
        exclude_keywords: json!(["clearance"]),
        scan_every: "app_open".to_owned(),
    };
    let sent = asked.clone();
    store.write(move |db| prefs::set(db, &sent)).await?;
    assert_eq!(store.read(prefs::get).await?, asked);
    Ok(())
}

#[tokio::test]
async fn r4_21_suggested_titles_are_old_when_the_resume_changed_after_them() -> Outcome {
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    let save = |db: &Connection| {
        let source = resume::Source {
            markdown: "# Asha Raman".to_owned(),
            source_format: "typed".to_owned(),
            source_filename: None,
            updated_at: 0,
        };
        resume::save(db, source, true, true)
    };
    store.write(save).await?;
    assert_eq!(store.read(prefs::suggested).await?, None);
    store
        .write(|db| prefs::suggest(db, &json!(["Pilot"]), 1))
        .await?;
    let kept = store.read(prefs::suggested).await?;
    assert_eq!(kept.map(|kept| kept.is_old), Some(false));
    store.write(save).await?;
    let kept = store.read(prefs::suggested).await?;
    assert_eq!(kept.map(|kept| kept.is_old), Some(true));
    Ok(())
}

#[tokio::test]
async fn r4_18_an_update_keeps_the_step_the_user_is_at_and_takes_the_steps_it_adds() -> Outcome {
    for at in ["wanted", "done"] {
        let folder = TempDir::new()?;
        let old = Store::open_with(folder.path(), &MIGRATIONS[..30])?;
        old.write(move |db| onboarding::set_step(db, at)).await?;
        old.close()?;
        let store = Store::open(folder.path())?;
        assert_eq!(store.read(onboarding::step).await?, at);
        for step in ["chrome", "mailbox", "people", "autopilot", "done"] {
            store
                .write(move |db| onboarding::set_step(db, step))
                .await?;
            assert_eq!(store.read(onboarding::step).await?, step);
        }
    }
    Ok(())
}

#[tokio::test]
async fn r4_18_onboarding_starts_at_the_language_and_keeps_the_step_across_a_restart() -> Outcome {
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    assert_eq!(store.read(onboarding::step).await?, "language");
    store.write(|db| onboarding::set_step(db, "wanted")).await?;
    store.close()?;
    let again = Store::open(folder.path())?;
    assert_eq!(again.read(onboarding::step).await?, "wanted");
    assert!(
        again
            .write(|db| onboarding::set_step(db, "a step nobody built"))
            .await
            .is_err()
    );
    Ok(())
}
