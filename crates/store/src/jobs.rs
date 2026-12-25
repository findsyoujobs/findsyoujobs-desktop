use rusqlite::{Connection, OptionalExtension, named_params};

use crate::{StoreError, new_id};

const INSERT: &str = "INSERT INTO jobs (
        id, canonical_url, fingerprint, title, company, location_text, workplace, description,
        posted_at, posted_text, salary_text, salary_min, salary_max, salary_currency,
        source, board_url, origin, trust_flags, ingested_at, feed_since, last_seen_at
    ) VALUES (
        :id, :canonical_url, :fingerprint, :title, :company, :location_text, :workplace, :description,
        :posted_at, :posted_text, :salary_text, :salary_min, :salary_max, :salary_currency,
        :source, :board_url, 'scan', :trust_flags, :now, :now, :now
    ) ON CONFLICT (canonical_url) DO UPDATE SET last_seen_at = :now, closed_at = NULL";
const INSERT_MANUAL: &str = "INSERT INTO jobs (
        id, canonical_url, content_hash, fingerprint, title, company, description,
        source, origin, ingested_at, feed_since
    ) VALUES (
        :id, :canonical_url, :content_hash, :fingerprint, :title, :company, :description,
        'manual', 'manual', :now, :now
    )";
const FIND: &str = "SELECT id FROM jobs WHERE canonical_url = ?1
    UNION ALL SELECT id FROM jobs WHERE content_hash = ?2";
const SEEN: &str = "UPDATE jobs SET last_seen_at = ?2, closed_at = NULL WHERE canonical_url = ?1";
const CLOSE_UNLISTED: &str = "UPDATE jobs SET closed_at = ?2
    WHERE board_url = ?1 AND closed_at IS NULL AND last_seen_at IS NOT ?2";

pub(crate) const STATEMENTS: &[&str] = &[INSERT, INSERT_MANUAL, FIND, SEEN, CLOSE_UNLISTED];

/// A job a scan found.
#[derive(Clone, Debug)]
pub struct ScannedJob {
    /// The database refuses a job with no link.
    pub canonical_url: Option<String>,
    pub fingerprint: Option<i64>,
    pub title: String,
    pub company: String,
    pub location_text: String,
    /// `remote`, `hybrid`, `onsite` or `unknown`.
    pub workplace: &'static str,
    pub description: String,
    /// Milliseconds since the Unix epoch, as every time in this table.
    pub posted_at: Option<i64>,
    pub posted_text: String,
    pub salary_text: String,
    /// The yearly pay in `salary_currency`.
    pub salary_min: Option<i64>,
    pub salary_max: Option<i64>,
    pub salary_currency: Option<String>,
    /// The kind of job board, such as `greenhouse`.
    pub source: &'static str,
    /// The `sources.url` that listed it.
    pub board_url: Option<String>,
    /// A JSON list of strings.
    pub trust_flags: String,
}

/// A job the candidate added by hand. The database refuses one with no link and no hash.
#[derive(Clone, Debug)]
pub struct ManualJob {
    pub canonical_url: Option<String>,
    /// The key of a job that has no link.
    pub content_hash: Option<String>,
    pub fingerprint: Option<i64>,
    pub title: String,
    pub company: String,
    pub description: String,
}

/// The id of the job with this one's link or text. If the app has none, it keeps this one.
pub fn find_or_insert(db: &Connection, job: &ManualJob, now: i64) -> Result<String, StoreError> {
    let known = db.query_row(FIND, (&job.canonical_url, &job.content_hash), |row| {
        row.get(0)
    });
    if let Some(id) = known.optional()? {
        return Ok(id);
    }
    let id = new_id();
    db.execute(
        INSERT_MANUAL,
        named_params! {
            ":id": id,
            ":canonical_url": job.canonical_url,
            ":content_hash": job.content_hash,
            ":fingerprint": job.fingerprint,
            ":title": job.title,
            ":company": job.company,
            ":description": job.description,
            ":now": now,
        },
    )?;
    Ok(id)
}

/// Keeps a new job. If another board already listed the same link, that job is seen again instead.
pub fn insert(db: &Connection, job: &ScannedJob, now: i64) -> Result<(), StoreError> {
    db.prepare_cached(INSERT)?.execute(named_params! {
        ":id": new_id(),
        ":canonical_url": job.canonical_url,
        ":fingerprint": job.fingerprint,
        ":title": job.title,
        ":company": job.company,
        ":location_text": job.location_text,
        ":workplace": job.workplace,
        ":description": job.description,
        ":posted_at": job.posted_at,
        ":posted_text": job.posted_text,
        ":salary_text": job.salary_text,
        ":salary_min": job.salary_min,
        ":salary_max": job.salary_max,
        ":salary_currency": job.salary_currency,
        ":source": job.source,
        ":board_url": job.board_url,
        ":trust_flags": job.trust_flags,
        ":now": now,
    })?;
    Ok(())
}

/// Marks the job at this link as listed at `now`, and open. Says whether the app has the job.
pub fn see(db: &Connection, canonical_url: Option<&str>, now: i64) -> Result<bool, StoreError> {
    Ok(db.prepare_cached(SEEN)?.execute((canonical_url, now))? > 0)
}

/// Closes the open jobs of a board that its read at `now` did not list, and counts them.
pub fn close_unlisted(db: &Connection, board_url: &str, now: i64) -> Result<usize, StoreError> {
    Ok(db.execute(CLOSE_UNLISTED, (board_url, now))?)
}
