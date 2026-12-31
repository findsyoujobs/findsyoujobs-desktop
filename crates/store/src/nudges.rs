//! The nudges that Casey showed, and the replies that can make one
//! (`coding-agent/specs/13-chat-agent.md`, R13.13).

use rusqlite::Connection;

use crate::StoreError;

const HAS_TODAY: &str = "SELECT EXISTS (SELECT 1 FROM nudges
    WHERE date(shown_at / 1000, 'unixepoch', 'localtime') = date(?1 / 1000, 'unixepoch', 'localtime'))";
const HAS: &str = "SELECT EXISTS (SELECT 1 FROM nudges WHERE kind = ?1 AND key = ?2)";
const LAST: &str = "SELECT max(shown_at) FROM nudges WHERE kind = ?1";
const KEEP: &str = "INSERT INTO nudges (kind, key, shown_at) VALUES (?1, ?2, ?3)";
const REPLIES: &str = "SELECT m.id, a.id, j.company FROM mails AS m
    JOIN mail_applications AS t ON t.mail_id = m.id
    JOIN applications AS a ON a.id = t.application_id JOIN jobs AS j ON j.id = a.job_id
    WHERE m.received_at >= ?1 AND m.kind IN ('interview', 'assessment', 'offer')
        AND t.seen_at IS NULL AND a.removed_at IS NULL
    ORDER BY m.received_at DESC, m.rowid DESC";

pub(crate) const STATEMENTS: &[&str] = &[HAS_TODAY, HAS, LAST, KEEP, REPLIES];

/// Good news from an employer that the user has not seen.
pub struct Reply {
    pub mail_id: String,
    pub application_id: String,
    pub company: String,
}

/// Whether the user got a nudge on the day of `now`, in their time zone.
pub fn has_today(db: &Connection, now: i64) -> Result<bool, StoreError> {
    Ok(db.query_row(HAS_TODAY, [now], |row| row.get(0))?)
}

pub fn has(db: &Connection, kind: &str, key: &str) -> Result<bool, StoreError> {
    Ok(db.query_row(HAS, [kind, key], |row| row.get(0))?)
}

/// When the user last got a nudge of this kind.
pub fn last(db: &Connection, kind: &str) -> Result<Option<i64>, StoreError> {
    Ok(db.query_row(LAST, [kind], |row| row.get(0))?)
}

pub fn keep(db: &Connection, kind: &str, key: &str, now: i64) -> Result<(), StoreError> {
    db.execute(KEEP, (kind, key, now))?;
    Ok(())
}

/// The replies that came since `since`, the newest first.
pub fn replies(db: &Connection, since: i64) -> Result<Vec<Reply>, StoreError> {
    let mut query = db.prepare(REPLIES)?;
    let replies = query.query_map([since], |row| {
        Ok(Reply {
            mail_id: row.get(0)?,
            application_id: row.get(1)?,
            company: row.get(2)?,
        })
    })?;
    Ok(replies.collect::<Result<_, _>>()?)
}
