//! P22: from every older schema with random rows, migration keeps every row and its backup, and a
//! newer schema is refused. Each case has the 6 notes of `EDGES`, up to 40 drawn ones, an operation for
//! each, 1 settings row, and an app that closed or was killed. It then runs every version of the app's own migrations and
//! of 4 later ones.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

use findsyoujobs_store::{FILE_NAME, MIGRATIONS, Store, StoreError, add_functions};
use proptest::prelude::*;
use proptest::test_runner::{RngSeed, TestCaseResult};
use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags};
use tempfile::TempDir;

const LATER: [&str; 4] = [
    "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT NOT NULL, weight REAL, file BLOB);",
    "ALTER TABLE notes ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;",
    "CREATE TABLE moved (
        id INTEGER PRIMARY KEY, body TEXT NOT NULL, weight REAL, file BLOB,
        pinned INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0, 1))
    );
    INSERT INTO moved SELECT * FROM notes;
    DROP TABLE notes;
    ALTER TABLE moved RENAME TO notes;",
    "CREATE INDEX notes_by_body ON notes (body);",
];

/// The tables whose rows the app ships. A migration that brings a new kind of work or a job board adds
/// rows to them.
const SHIPPED: [&str; 3] = ["kind_lanes", "llm_routes", "sources"];

/// The columns whose value a later migration moved into another column of the same table, and how to
/// read the old value there.
const MOVED: [(&str, &str, &str); 4] = [
    (
        "mail_folders",
        "uid_validity",
        "CAST(substr(cursor, 1, instr(cursor, ':') - 1) AS INTEGER)",
    ),
    (
        "mail_folders",
        "last_uid",
        "CAST(substr(cursor, instr(cursor, ':') + 1) AS INTEGER)",
    ),
    (
        "mails",
        "uid_validity",
        "CAST(substr(server_id, 1, instr(server_id, ':') - 1) AS INTEGER)",
    ),
    (
        "mails",
        "uid",
        "CAST(substr(server_id, instr(server_id, ':') + 1) AS INTEGER)",
    ),
];

/// The columns whose value a migration sets for every user on purpose, and the schema version that it makes.
const SET: [(&str, &str, usize); 1] = [("settings", "autopilot_apply", 50)];

type Note = (i64, String, Option<f64>, Option<Vec<u8>>);
type Edge = (i64, &'static str, Option<f64>, Option<&'static [u8]>);
type Rows = BTreeMap<String, Vec<Vec<Value>>>;

/// The rows that a migration is most likely to lose or change. Drawn rows alone hold an empty file in 1 of
/// 200 notes.
const EDGES: [Edge; 6] = [
    (i64::MIN, "", None, None),
    (-1, " \t\r\n ", Some(-0.5), Some(b"")),
    (0, "0", Some(0.0), Some(b"\0")),
    (
        1,
        "\0after a zero",
        Some(f64::MIN_POSITIVE),
        Some(b"\xff\0"),
    ),
    (2, "'; DROP TABLE notes; --", Some(1e300), None),
    (
        i64::MAX,
        "e\u{301} \u{202e}\u{1f1ee}\u{1f1f3}",
        Some(-1e-300),
        Some(b"1"),
    ),
];

#[derive(Debug)]
struct Drawn {
    killed: bool,
    notes: Vec<Note>,
    days: (Option<i64>, Option<i64>),
}

fn drawn() -> impl Strategy<Value = Drawn> {
    let notes = prop::collection::btree_map(
        any::<i64>(),
        (
            any::<String>(),
            any::<Option<f64>>(),
            any::<Option<Vec<u8>>>(),
        ),
        0..40,
    );
    let days = (
        prop::option::of(prop::sample::select(vec![30, 90, 365])),
        prop::option::of(prop::sample::select(vec![7, 30, 90])),
    );
    (any::<bool>(), notes, days).prop_map(|(killed, mut notes, days)| {
        for (id, body, weight, file) in EDGES {
            notes.insert(id, (body.to_owned(), weight, file.map(<[u8]>::to_vec)));
        }
        Drawn {
            killed,
            notes: notes
                .into_iter()
                .map(|(id, (body, weight, file))| (id, body, weight, file))
                .collect(),
            days,
        }
    })
}

fn read_only(path: &Path) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
}

fn tables(db: &Connection) -> rusqlite::Result<Vec<(String, String)>> {
    db.prepare(
        "SELECT schema.name, group_concat(columns.name)
        FROM sqlite_schema AS schema, pragma_table_info(schema.name) AS columns
        WHERE schema.type = 'table' GROUP BY schema.name",
    )?
    .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
    .collect()
}

fn reads(db: &Connection, table: &str, column: &str) -> rusqlite::Result<String> {
    let moved = MOVED.iter().find(|one| (one.0, one.1) == (table, column));
    Ok(match moved {
        Some((_, _, now)) if !db.column_exists(None, table, column)? => (*now).to_owned(),
        _ => column.to_owned(),
    })
}

fn rows(db: &Connection, tables: &[(String, String)]) -> rusqlite::Result<Rows> {
    tables
        .iter()
        .map(|(table, columns)| {
            let columns = columns
                .split(',')
                .map(|column| reads(db, table, column))
                .collect::<rusqlite::Result<Vec<_>>>()?
                .join(", ");
            let mut select =
                db.prepare(&format!("SELECT {columns} FROM {table} ORDER BY {columns}"))?;
            let width = select.column_count();
            let rows = select
                .query_map([], |row| (0..width).map(|at| row.get(at)).collect())?
                .collect::<rusqlite::Result<_>>()?;
            Ok((table.clone(), rows))
        })
        .collect()
}

/// The tables of a store at `version` without the columns that a later migration sets.
fn without_set(tables: &[(String, String)], version: usize) -> Vec<(String, String)> {
    let is_kept = |table: &str, column: &str| {
        let mut later = SET.iter().filter(|(_, _, sets)| version < *sets);
        !later.any(|(of, name, _)| (*of, *name) == (table, column))
    };
    let keep = |(table, columns): &(String, String)| {
        let columns = columns.split(',').filter(|column| is_kept(table, column));
        (table.clone(), columns.collect::<Vec<_>>().join(","))
    };
    tables.iter().map(keep).collect()
}

fn fill(db: &Connection, drawn: &Drawn) -> rusqlite::Result<()> {
    if db.table_exists(None, "settings")? {
        db.execute(
            "UPDATE settings SET operations_retention_days = ?1, log_retention_days = ?2",
            drawn.days,
        )?;
    }
    if db.table_exists(None, "operations")? {
        let mut insert = db.prepare(
            "INSERT INTO operations (id, kind, state, requested_by, input, created_at)
            VALUES (?1, 'data_export', 'succeeded', 'user', ?2, ?1)",
        )?;
        for (id, body, _, _) in &drawn.notes {
            insert.execute((id, body))?;
        }
    }
    if db.column_exists(None, "mails", "uid")? {
        let mut folder = db.prepare("INSERT INTO mail_folders VALUES (?1, ?2, ?3)")?;
        let mut mail = db.prepare(
            "INSERT INTO mails (id, folder, uid_validity, uid, sender, sender_name, subject, received_at, kind, sorted_by)
            VALUES (?1, ?1, ?2, ?3, '', '', ?4, ?2, 'unknown', 'rule')",
        )?;
        for (id, body, _, _) in &drawn.notes {
            folder.execute((id.to_string(), id, !id))?;
            mail.execute((id.to_string(), id, !id, body))?;
        }
    }
    if db.table_exists(None, "notes")? {
        let mut insert =
            db.prepare("INSERT INTO notes (id, body, weight, file) VALUES (?1, ?2, ?3, ?4)")?;
        for (id, body, weight, file) in &drawn.notes {
            insert.execute((id, body, weight, file))?;
        }
    }
    Ok(())
}

fn files(folder: &Path) -> std::io::Result<BTreeMap<OsString, Vec<u8>>> {
    fs::read_dir(folder)?
        .map(|entry| {
            let entry = entry?;
            Ok((entry.file_name(), fs::read(entry.path())?))
        })
        .collect()
}

struct Left {
    folder: TempDir,
    tables: Vec<(String, String)>,
    rows: Rows,
}

fn leave(migrations: &[&str], drawn: &Drawn) -> Result<Left, TestCaseError> {
    let folder = TempDir::new()?;
    let db = Connection::open(folder.path().join(FILE_NAME))?;
    add_functions(&db)?;
    db.execute_batch("PRAGMA synchronous = OFF; PRAGMA journal_mode = WAL; BEGIN;")?;
    db.execute_batch(&migrations.concat())?;
    db.pragma_update(None, "user_version", migrations.len() as u32)?;
    fill(&db, drawn)?;
    db.execute_batch("COMMIT")?;
    let tables = tables(&db)?;
    let rows = rows(&db, &tables)?;
    let folder = if drawn.killed {
        let copy = TempDir::new()?;
        for (name, bytes) in files(folder.path())? {
            fs::write(copy.path().join(name), bytes)?;
        }
        copy
    } else {
        folder
    };
    db.close().map_err(|(_, error)| error)?;
    Ok(Left {
        folder,
        tables,
        rows,
    })
}

fn refuses(left: &Left, version: usize, schema: &[&str]) -> TestCaseResult {
    let before = files(left.folder.path())?;
    for older in 0..version {
        let refused = Store::open_with(left.folder.path(), &schema[..older]);
        prop_assert!(
            matches!(refused, Err(StoreError::TooNew { found, known })
                if (found as usize, known as usize) == (version, older)),
            "P22: an app at version {} opened version {}, {:?}",
            older,
            version,
            refused.err()
        );
        prop_assert!(
            files(left.folder.path())? == before,
            "P22: an app at version {older} changed the bytes of version {version}"
        );
    }
    Ok(())
}

fn migrates(left: &Left, version: usize, schema: &[&str]) -> TestCaseResult {
    let folder = left.folder.path();
    Store::open_with(folder, schema)?.close()?;

    let state = format!("P22: from version {version}");
    let backup = read_only(&folder.join("backups").join(format!("{version}.sqlite")))?;
    prop_assert_eq!(&tables(&backup)?, &left.tables, "{}", state);
    prop_assert_eq!(&rows(&backup, &left.tables)?, &left.rows, "{}", state);
    let unset = without_set(&left.tables, version);
    let before = rows(&backup, &unset)?;
    let after = read_only(&folder.join(FILE_NAME))?;
    let mut kept = rows(&after, &unset)?;
    for table in SHIPPED {
        if let Some(shipped) = kept.get_mut(table) {
            shipped.retain(|row| before[table].contains(row));
        }
    }
    prop_assert_eq!(&kept, &before, "{}", state);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: ProptestConfig::default().cases / 64,
        rng_seed: RngSeed::Fixed(22),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn p22_migration_keeps_every_row_and_its_backup_and_a_newer_schema_is_refused(
        drawn in drawn()
    ) {
        let schema: Vec<&str> = MIGRATIONS.iter().copied().chain(LATER).collect();
        for version in 1..=schema.len() {
            let left = leave(&schema[..version], &drawn)?;
            refuses(&left, version, &schema)?;
            if version < schema.len() {
                migrates(&left, version, &schema)?;
            }
        }
    }
}
