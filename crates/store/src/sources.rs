use rusqlite::Connection;

use crate::{StoreError, new_id};

const FOLLOW: &str = "INSERT INTO sources (id, url, source, origin, added_at)
    VALUES (?1, ?2, ?3, 'followed', ?4)
    ON CONFLICT (url) DO UPDATE SET origin = 'followed', enabled = 1";
const ENABLED: &str = "SELECT url, source FROM sources WHERE enabled = 1 ORDER BY added_at, id";
const UNFOLLOW: &str = "DELETE FROM sources WHERE url = ?1 AND origin = 'followed'";
const FOLLOWED: &str = "SELECT url, source,
        (SELECT company FROM jobs WHERE board_url = sources.url LIMIT 1)
    FROM sources WHERE origin = 'followed' ORDER BY added_at, id";

pub(crate) const STATEMENTS: &[&str] = &[FOLLOW, ENABLED, UNFOLLOW, FOLLOWED];

/// 1 job board the scan reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub url: String,
    /// The kind of job board, such as `greenhouse`.
    pub source: String,
}

/// 1 job board the candidate follows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Followed {
    pub source: Source,
    /// The company's name in its own postings, once the app has 1 of its jobs.
    pub company: Option<String>,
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

/// Takes a followed board out of every later scan. The jobs it gave stay.
pub fn unfollow(db: &Connection, url: &str) -> Result<(), StoreError> {
    db.execute(UNFOLLOW, [url])?;
    Ok(())
}

/// The boards the candidate follows, the oldest first.
pub fn followed(db: &Connection) -> Result<Vec<Followed>, StoreError> {
    let mut query = db.prepare(FOLLOWED)?;
    let rows = query.query_map([], |row| {
        Ok(Followed {
            source: Source {
                url: row.get(0)?,
                source: row.get(1)?,
            },
            company: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}
