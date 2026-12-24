use rusqlite::Connection;

use crate::{StoreError, new_id};

const FOLLOW: &str = "INSERT INTO sources (id, url, source, origin, added_at)
    VALUES (?1, ?2, ?3, 'followed', ?4)
    ON CONFLICT (url) DO UPDATE SET origin = 'followed', enabled = 1";
const ENABLED: &str = "SELECT url, source FROM sources WHERE enabled = 1 ORDER BY added_at, id";

pub(crate) const STATEMENTS: &[&str] = &[FOLLOW, ENABLED];

/// 1 job board the scan reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub url: String,
    /// The kind of job board, such as `greenhouse`.
    pub source: String,
}

/// Adds a board the candidate follows. A board already there becomes followed and is turned on.
pub fn follow(db: &Connection, source: &Source, now: i64) -> Result<(), StoreError> {
    db.execute(FOLLOW, (new_id(), &source.url, &source.source, now))?;
    Ok(())
}

/// The boards the scan reads, the oldest first.
pub fn enabled(db: &Connection) -> Result<Vec<Source>, StoreError> {
    let mut query = db.prepare(ENABLED)?;
    let rows = query.query_map([], |row| {
        Ok(Source {
            url: row.get(0)?,
            source: row.get(1)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}
