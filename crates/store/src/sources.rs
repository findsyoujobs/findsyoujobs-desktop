use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use rusqlite::{Connection, Row};

use crate::{DueAt, StoreError, new_id};

const FOLLOW: &str = "INSERT INTO sources (id, url, source, origin, added_at, followed_at)
    VALUES (?1, ?2, ?3, 'followed', ?4, ?4)
    ON CONFLICT (url) DO UPDATE SET followed_at = ifnull(followed_at, ?4), enabled = 1";
const ENABLED: &str = "SELECT url, source, company FROM sources WHERE enabled = 1
    ORDER BY followed_at IS NULL, followed_at, rowid";
const NAME: &str = "UPDATE sources SET company = ?2 WHERE url = ?1";
const UNFOLLOW: &str = "UPDATE sources SET followed_at = NULL WHERE url = ?1";
const DROP_UNFOLLOWED: &str =
    "DELETE FROM sources WHERE url = ?1 AND origin = 'followed' AND followed_at IS NULL";
const FOLLOWED: &str = "SELECT url, source, ifnull(company,
        (SELECT company FROM jobs WHERE board_url = sources.url LIMIT 1))
    FROM sources WHERE followed_at IS NOT NULL ORDER BY followed_at, rowid";
const TURN_OFF: &str = "INSERT OR IGNORE INTO boards_off (source) VALUES (?1)";
const TURN_ON: &str = "DELETE FROM boards_off WHERE source = ?1";
const TURNED_OFF: &str = "SELECT source FROM boards_off";
const PAGES: &str = "SELECT read_at, is_refusal FROM board_pages
    WHERE source = ?1 AND read_at BETWEEN ?2 AND ?3 ORDER BY read_at DESC";
const KEEP_PAGE: &str = "INSERT INTO board_pages (source, url, read_at, is_refusal)
    VALUES (?1, ?2, ?3, ?4)";
const FORGET_PAGES: &str = "DELETE FROM board_pages WHERE source = ?1 AND read_at < ?2";
const LAST_READS: &str = "SELECT url, max(read_at) FROM board_pages WHERE source = ?1 GROUP BY url";

const HOUR: i64 = 60 * 60 * 1_000;
/// Longer than a scan takes to come back to any search of a candidate.
const PAGES_KEPT: i64 = 30 * 24 * HOUR;

pub(crate) const STATEMENTS: &[&str] = &[
    FOLLOW,
    ENABLED,
    NAME,
    UNFOLLOW,
    DROP_UNFOLLOWED,
    FOLLOWED,
    TURN_OFF,
    TURN_ON,
    TURNED_OFF,
    PAGES,
    KEEP_PAGE,
    FORGET_PAGES,
    LAST_READS,
];

/// 1 job board. The app ships with some, and the candidate follows others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub url: String,
    /// The kind of job board, such as `greenhouse`.
    pub source: String,
    /// The company's name, once the app knows it.
    pub company: Option<String>,
}

/// Adds a board the candidate follows. A board already there becomes followed and is turned on.
pub fn follow(db: &Connection, url: &str, source: &str, now: i64) -> Result<(), StoreError> {
    db.execute(FOLLOW, (new_id(), url, source, now))?;
    set_enabled(db, source, true)
}

/// The boards the scan reads: the followed ones, the oldest first, then the others in the order they ship in.
pub fn enabled(db: &Connection) -> Result<Vec<Source>, StoreError> {
    boards(db, ENABLED)
}

/// Keeps the name that a board's page gives its company.
pub fn name(db: &Connection, url: &str, company: &str) -> Result<(), StoreError> {
    db.execute(NAME, [url, company])?;
    Ok(())
}

/// Stops following a board. A scan goes on reading it only if the app ships with it. The jobs it gave stay.
pub fn unfollow(db: &Connection, url: &str) -> Result<(), StoreError> {
    db.execute(UNFOLLOW, [url])?;
    db.execute(DROP_UNFOLLOWED, [url])?;
    Ok(())
}

/// The boards the candidate follows, the oldest first.
pub fn followed(db: &Connection) -> Result<Vec<Source>, StoreError> {
    boards(db, FOLLOWED)
}

/// Turns a job board of many companies on or off. Each one is on until the candidate turns it off.
pub fn set_enabled(db: &Connection, source: &str, is_enabled: bool) -> Result<(), StoreError> {
    let turn = if is_enabled { TURN_ON } else { TURN_OFF };
    db.execute(turn, [source])?;
    Ok(())
}

/// The job boards of many companies that the candidate turned off.
pub fn turned_off(db: &Connection) -> Result<BTreeSet<String>, StoreError> {
    let mut query = db.prepare(TURNED_OFF)?;
    let read = query.query_map([], |row| row.get(0))?;
    Ok(read.collect::<Result<_, _>>()?)
}

/// Whether the app may load another page of a job board that gives a number of them an hour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Taken,
    /// The hour has none left, and this is the time to the next one.
    NoneLeft(Duration),
    /// The board refused the app within the hour, and this is the rest of it.
    Refused(Duration),
}

/// Takes 1 of the `most` pages that a job board gives in any hour, and keeps when.
pub fn take_page(
    db: &Connection,
    source: &str,
    url: &str,
    most: u32,
    now: i64,
) -> Result<Page, StoreError> {
    let mut query = db.prepare_cached(PAGES)?;
    let page = |row: &Row<'_>| Ok((row.get(0)?, row.get(1)?));
    let pages = query.query_map((source, now - HOUR + 1, now), page)?;
    let pages: Vec<(i64, bool)> = pages.collect::<Result<_, _>>()?;
    let left = |since: i64| Duration::from_millis((since + HOUR - now).unsigned_abs());
    if let Some((since, _)) = pages.iter().find(|(_, is_refusal)| *is_refusal) {
        return Ok(Page::Refused(left(*since)));
    }
    if let Some((since, _)) = pages.get((most as usize).saturating_sub(1)) {
        return Ok(Page::NoneLeft(left(*since)));
    }
    db.execute(FORGET_PAGES, (source, now - PAGES_KEPT))?;
    db.execute(KEEP_PAGE, (source, url, now, false))?;
    Ok(Page::Taken)
}

/// Keeps that a job board refused the app at this page.
pub fn page_refused(db: &Connection, source: &str, url: &str, now: i64) -> Result<(), StoreError> {
    db.execute(KEEP_PAGE, (source, url, now, true))?;
    Ok(())
}

/// When the app last loaded each page of a job board that gives a number of them an hour.
pub fn last_reads(db: &Connection, source: &str) -> Result<HashMap<String, i64>, StoreError> {
    let mut query = db.prepare(LAST_READS)?;
    let reads = query.query_map([source], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(reads.collect::<Result<_, _>>()?)
}

/// When a pause that a board's host asked for at `now` is over.
pub fn pause_over(now: i64, asked: Duration) -> DueAt {
    DueAt::after(now, asked)
}

fn boards(db: &Connection, query: &str) -> Result<Vec<Source>, StoreError> {
    let mut query = db.prepare(query)?;
    let read = |row: &Row<'_>| {
        Ok(Source {
            url: row.get(0)?,
            source: row.get(1)?,
            company: row.get(2)?,
        })
    };
    Ok(query.query_map([], read)?.collect::<Result<_, _>>()?)
}
