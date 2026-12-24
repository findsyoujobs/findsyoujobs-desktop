use rusqlite::{Connection, OptionalExtension};

use crate::StoreError;

const GET: &str =
    "SELECT markdown, version, source_format, source_filename, updated_at FROM resume";
const SAVE: &str =
    "INSERT INTO resume (id, markdown, version, source_format, source_filename, updated_at)
    VALUES (1, ?1, 1, ?2, ?3, ?4)
    ON CONFLICT (id) DO UPDATE SET
      markdown = excluded.markdown,
      version = version + 1,
      source_format = excluded.source_format,
      source_filename = excluded.source_filename,
      updated_at = excluded.updated_at
    RETURNING version";

pub(crate) const STATEMENTS: &[&str] = &[GET, SAVE];

/// The text of a resume and where it came from. The core owns the words that `source_format` can
/// hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub markdown: String,
    pub source_format: String,
    pub source_filename: Option<String>,
    /// Milliseconds since 1970, UTC.
    pub updated_at: i64,
}

/// The 1 resume the app keeps. Its version starts at 1 and goes up by 1 with each save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resume {
    pub version: u32,
    pub source: Source,
}

/// The kept resume, or `None` before the first save.
pub fn get(db: &Connection) -> Result<Option<Resume>, StoreError> {
    Ok(db
        .query_row(GET, [], |row| {
            Ok(Resume {
                version: row.get(1)?,
                source: Source {
                    markdown: row.get(0)?,
                    source_format: row.get(2)?,
                    source_filename: row.get(3)?,
                    updated_at: row.get(4)?,
                },
            })
        })
        .optional()?)
}

/// Replaces the kept resume.
pub fn save(db: &Connection, source: Source) -> Result<Resume, StoreError> {
    let version = db.query_row(
        SAVE,
        (
            &source.markdown,
            &source.source_format,
            &source.source_filename,
            source.updated_at,
        ),
        |row| row.get(0),
    )?;
    Ok(Resume { version, source })
}
