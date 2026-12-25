use std::fmt;

use rusqlite::{Connection, OptionalExtension, Row, named_params};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{StoreError, new_id};

const INSERT: &str = "INSERT INTO jobs (
        id, canonical_url, fingerprint, title, company, location_text, workplace, description,
        posted_at, posted_text, salary_text, salary_min, salary_max, salary_currency,
        source, board_url, origin, trust_flags, search_text, role_key,
        ingested_at, feed_since, last_seen_at
    ) VALUES (
        :id, :canonical_url, :fingerprint, :title, :company, :location_text, :workplace, :description,
        :posted_at, :posted_text, :salary_text, :salary_min, :salary_max, :salary_currency,
        :source, :board_url, 'scan', :trust_flags, :search_text, :role_key,
        :now, :now, :now
    ) ON CONFLICT (canonical_url) DO UPDATE SET last_seen_at = :now, closed_at = NULL";
const INSERT_MANUAL: &str = "INSERT INTO jobs (
        id, canonical_url, content_hash, fingerprint, title, company, description,
        source, origin, search_text, role_key, ingested_at, feed_since
    ) VALUES (
        :id, :canonical_url, :content_hash, :fingerprint, :title, :company, :description,
        'manual', 'manual', :search_text, :role_key, :now, :now
    )";
const FIND: &str = "SELECT id FROM jobs WHERE canonical_url = ?1
    UNION ALL SELECT id FROM jobs WHERE content_hash = ?2";
const SEEN: &str = "UPDATE jobs SET last_seen_at = ?2, closed_at = NULL WHERE canonical_url = ?1";
const CLOSE_UNLISTED: &str = "UPDATE jobs SET closed_at = ?2
    WHERE board_url = ?1 AND closed_at IS NULL AND last_seen_at IS NOT ?2";

const SAME_ROLE: &str = "SELECT other.id, other.company, other.title, other.source,
        other.ingested_at, other.fingerprint,
        other.id IN (SELECT job_id FROM applications) AS is_tracked
    FROM jobs AS new JOIN jobs AS other ON other.role_key = new.role_key AND other.id <> new.id
    WHERE new.id = ?1
        AND (other.board_url IS NOT new.board_url OR other.location_text = new.location_text)
        AND other.closed_at IS NULL AND other.trashed_at IS NULL";
const PAIR: &str = "INSERT INTO job_duplicates (id, job_id, other_job_id, detected_at)
    VALUES (?1, ?2, ?3, ?4)";
const DISMISS: &str = "UPDATE job_duplicates SET dismissed_at = ?3
    WHERE (job_id, other_job_id) IN (VALUES (?1, ?2), (?2, ?1))";
const TRASH: &str = "UPDATE jobs SET feed_state = 'removed', trashed_at = ?2
    WHERE id = ?1 AND trashed_at IS NULL";
const RESTORE: &str = "UPDATE jobs SET feed_state = 'active', trashed_at = NULL, feed_since = ?2
    WHERE id = ?1 AND trashed_at IS NOT NULL";

macro_rules! passing {
    () => {
        "WITH passing AS (
            SELECT rowid AS at, posted_at, trashed_at IS NOT NULL AS is_trashed,
                closed_at IS NOT NULL AS is_closed,
                closed_at IS NULL AND ingested_at >= :new_since AS is_new,
                closed_at IS NOT NULL OR ifnull(posted_at < :older_before, 0) AS is_older
            FROM jobs
            WHERE id NOT IN (SELECT job_id FROM applications)
                AND (:posted_since IS NULL OR posted_at IS NULL OR posted_at >= :posted_since)
                AND workplace NOT IN (SELECT value FROM json_each(:without_workplaces))
                AND (NOT :only_with_pay OR salary_text <> '')
                AND NOT EXISTS (
                    SELECT 1 FROM json_each(:words) WHERE instr(search_text, value) = 0)
        ), tab AS (
            SELECT at, posted_at, is_new, is_older AND :tab <> 'closed' AS is_older FROM passing
            WHERE is_trashed = (:tab = 'trashed') AND (:tab <> 'new' OR is_new)
                AND (:tab <> 'closed' OR is_closed)
        ) "
    };
}

const COUNTS: &str = concat!(
    passing!(),
    "SELECT count(*) FILTER (WHERE NOT is_trashed),
        count(*) FILTER (WHERE NOT is_trashed AND is_new),
        count(*) FILTER (WHERE NOT is_trashed AND is_closed),
        count(*) FILTER (WHERE is_trashed),
        (SELECT count(*) FROM tab WHERE is_older),
        (SELECT count(*) FROM jobs
            WHERE trashed_at IS NULL AND id NOT IN (SELECT job_id FROM applications))
    FROM passing"
);
const PAGE: &str = concat!(
    passing!(),
    "SELECT jobs.id, title, company, location_text, workplace, jobs.posted_at, source,
        salary_min, salary_max, salary_currency, salary_text, is_new, is_older,
        closed_at IS NOT NULL AS is_closed, trashed_at IS NOT NULL AS is_trashed,
        EXISTS (SELECT 1 FROM job_twins JOIN jobs AS twin ON twin.id = twin_id
            WHERE job_id = jobs.id AND twin.trashed_at IS NULL) AS is_duplicate
    FROM tab JOIN jobs ON jobs.rowid = tab.at
    ORDER BY is_older, tab.posted_at IS NULL, tab.posted_at * iif(:oldest_first, 1, -1), jobs.id
    LIMIT :limit OFFSET :offset"
);
const GET: &str = "SELECT id, canonical_url, title, company, location_text, workplace, description,
        posted_at, source, salary_min, salary_max, salary_currency, salary_text, fingerprint,
        last_seen_at, closed_at, trashed_at
    FROM jobs WHERE id = ?1";
const DUPLICATES: &str = "SELECT twin.id, twin.title, twin.company, twin.source,
        twin.ingested_at, twin.fingerprint,
        twin.id IN (SELECT job_id FROM applications) AS is_tracked
    FROM job_twins JOIN jobs AS twin ON twin.id = twin_id
    WHERE job_id = ?1 AND twin.trashed_at IS NULL ORDER BY twin.ingested_at, twin.id";

pub(crate) const STATEMENTS: &[&str] = &[
    INSERT,
    INSERT_MANUAL,
    FIND,
    SEEN,
    CLOSE_UNLISTED,
    SAME_ROLE,
    PAIR,
    DISMISS,
    TRASH,
    RESTORE,
    COUNTS,
    PAGE,
    GET,
    DUPLICATES,
];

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
    pub pay: Pay,
    /// The kind of job board, such as `greenhouse`.
    pub source: &'static str,
    /// The `sources.url` that listed it.
    pub board_url: Option<String>,
    /// A JSON list of strings.
    pub trust_flags: String,
    /// The folded words a search looks in.
    pub search_text: String,
    /// What 2 postings of 1 role share: the folded words of the company and the title.
    pub role_key: Option<String>,
}

/// The yearly pay in `currency`, and the posting's own words for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pay {
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub currency: Option<String>,
    pub text: String,
}

/// A part of the list, by where its jobs stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "JobTab")
)]
#[serde(rename_all = "snake_case")]
pub enum Tab {
    #[default]
    All,
    New,
    Closed,
    Trashed,
}

impl fmt::Display for Tab {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

/// What a list of jobs asks for.
#[derive(Clone, Debug)]
pub struct Query {
    pub tab: Tab,
    /// The folded words a job must hold, each of them.
    pub words: Vec<String>,
    /// A job posted before this is left out. One with no date stays.
    pub posted_since: Option<i64>,
    pub without_workplaces: Vec<String>,
    pub only_with_pay: bool,
    pub oldest_first: bool,
    /// A job the app found since this is new.
    pub new_since: i64,
    /// A job posted before this is older.
    pub older_before: i64,
    pub offset: u32,
    pub limit: u16,
}

/// How many jobs pass the filters of a [`Query`], by tab.
#[derive(Clone, Copy, Debug)]
pub struct Counts {
    pub all: u32,
    pub new: u32,
    pub closed: u32,
    pub trashed: u32,
    /// The older ones in the tab of the query.
    pub older: u32,
    /// Every job outside the trash, with no filter.
    pub unfiltered: u32,
}

/// 1 row of the list.
#[derive(Clone, Debug)]
pub struct Listed {
    pub id: String,
    pub title: String,
    pub company: String,
    pub location_text: String,
    pub workplace: String,
    pub posted_at: Option<i64>,
    pub source: String,
    pub pay: Pay,
    pub is_new: bool,
    pub is_older: bool,
    pub is_closed: bool,
    pub is_trashed: bool,
    pub is_duplicate: bool,
}

/// A whole job.
#[derive(Clone, Debug)]
pub struct Job {
    pub id: String,
    pub canonical_url: Option<String>,
    pub title: String,
    pub company: String,
    pub location_text: String,
    pub workplace: String,
    pub description: String,
    pub posted_at: Option<i64>,
    pub source: String,
    pub pay: Pay,
    pub fingerprint: Option<i64>,
    pub last_seen_at: Option<i64>,
    pub closed_at: Option<i64>,
    pub trashed_at: Option<i64>,
}

/// Another job that may be the same role.
#[derive(Clone, Debug)]
pub struct Twin {
    pub id: String,
    pub company: String,
    pub title: String,
    pub source: String,
    pub ingested_at: i64,
    /// Whether the user has an application for it.
    pub is_tracked: bool,
    pub fingerprint: Option<i64>,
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
    /// The folded words a search looks in.
    pub search_text: String,
    /// What 2 postings of 1 role share: the folded words of the company and the title.
    pub role_key: Option<String>,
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
            ":search_text": job.search_text,
            ":role_key": job.role_key,
            ":now": now,
        },
    )?;
    Ok(id)
}

/// Keeps a new job and returns its id. If another board already listed the same link, that job is
/// seen again instead, and no job has the id.
pub fn insert(db: &Connection, job: &ScannedJob, now: i64) -> Result<String, StoreError> {
    let id = new_id();
    db.prepare_cached(INSERT)?.execute(named_params! {
        ":id": id,
        ":canonical_url": job.canonical_url,
        ":fingerprint": job.fingerprint,
        ":title": job.title,
        ":company": job.company,
        ":location_text": job.location_text,
        ":workplace": job.workplace,
        ":description": job.description,
        ":posted_at": job.posted_at,
        ":posted_text": job.posted_text,
        ":salary_text": job.pay.text,
        ":salary_min": job.pay.min,
        ":salary_max": job.pay.max,
        ":salary_currency": job.pay.currency,
        ":source": job.source,
        ":board_url": job.board_url,
        ":trust_flags": job.trust_flags,
        ":search_text": job.search_text,
        ":role_key": job.role_key,
        ":now": now,
    })?;
    Ok(id)
}

/// The open jobs of other boards that name the same role at the same company as this one.
pub fn same_role(db: &Connection, id: &str) -> Result<Vec<Twin>, StoreError> {
    let mut query = db.prepare_cached(SAME_ROLE)?;
    let twins = query.query_map([id], twin)?;
    Ok(twins.collect::<Result<_, _>>()?)
}

/// Keeps that 2 jobs may be the same role.
pub fn pair(db: &Connection, id: &str, other: &str, now: i64) -> Result<(), StoreError> {
    db.prepare_cached(PAIR)?
        .execute((new_id(), id, other, now))?;
    Ok(())
}

/// Keeps that 2 jobs are different, whichever came first.
pub fn dismiss_pair(db: &Connection, id: &str, other: &str, now: i64) -> Result<(), StoreError> {
    db.execute(DISMISS, (id, other, now))?;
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

pub fn trash(db: &Connection, id: &str, now: i64) -> Result<(), StoreError> {
    db.execute(TRASH, (id, now))?;
    Ok(())
}

pub fn restore(db: &Connection, id: &str, now: i64) -> Result<(), StoreError> {
    db.execute(RESTORE, (id, now))?;
    Ok(())
}

/// The counts of every tab, and 1 page of the query's own tab: the newest first or last, then those
/// with no date, then the older ones.
pub fn list(db: &Connection, query: &Query) -> Result<(Counts, Vec<Listed>), StoreError> {
    let words = json!(query.words).to_string();
    let without = json!(query.without_workplaces).to_string();
    let tab = query.tab.to_string();
    let counts = db.prepare_cached(COUNTS)?.query_row(
        named_params! {
            ":tab": tab,
            ":words": words,
            ":posted_since": query.posted_since,
            ":without_workplaces": without,
            ":only_with_pay": query.only_with_pay,
            ":new_since": query.new_since,
            ":older_before": query.older_before,
        },
        |row| {
            Ok(Counts {
                all: row.get(0)?,
                new: row.get(1)?,
                closed: row.get(2)?,
                trashed: row.get(3)?,
                older: row.get(4)?,
                unfiltered: row.get(5)?,
            })
        },
    )?;
    let page = db
        .prepare_cached(PAGE)?
        .query_map(
            named_params! {
                ":tab": tab,
                ":words": words,
                ":posted_since": query.posted_since,
                ":without_workplaces": without,
                ":only_with_pay": query.only_with_pay,
                ":new_since": query.new_since,
                ":older_before": query.older_before,
                ":oldest_first": query.oldest_first,
                ":limit": query.limit,
                ":offset": query.offset,
            },
            |row| {
                Ok(Listed {
                    id: row.get("id")?,
                    title: row.get("title")?,
                    company: row.get("company")?,
                    location_text: row.get("location_text")?,
                    workplace: row.get("workplace")?,
                    posted_at: row.get("posted_at")?,
                    source: row.get("source")?,
                    pay: pay(row)?,
                    is_new: row.get("is_new")?,
                    is_older: row.get("is_older")?,
                    is_closed: row.get("is_closed")?,
                    is_trashed: row.get("is_trashed")?,
                    is_duplicate: row.get("is_duplicate")?,
                })
            },
        )?
        .collect::<Result<_, _>>()?;
    Ok((counts, page))
}

/// The job and the jobs that may be the same role, the oldest first.
pub fn get(db: &Connection, id: &str) -> Result<Option<(Job, Vec<Twin>)>, StoreError> {
    let job = db.query_row(GET, [id], |row| {
        Ok(Job {
            id: row.get("id")?,
            canonical_url: row.get("canonical_url")?,
            title: row.get("title")?,
            company: row.get("company")?,
            location_text: row.get("location_text")?,
            workplace: row.get("workplace")?,
            description: row.get("description")?,
            posted_at: row.get("posted_at")?,
            source: row.get("source")?,
            pay: pay(row)?,
            fingerprint: row.get("fingerprint")?,
            last_seen_at: row.get("last_seen_at")?,
            closed_at: row.get("closed_at")?,
            trashed_at: row.get("trashed_at")?,
        })
    });
    let Some(job) = job.optional()? else {
        return Ok(None);
    };
    let mut query = db.prepare(DUPLICATES)?;
    let twins = query.query_map([id], twin)?.collect::<Result<_, _>>()?;
    Ok(Some((job, twins)))
}

fn pay(row: &Row<'_>) -> rusqlite::Result<Pay> {
    Ok(Pay {
        min: row.get("salary_min")?,
        max: row.get("salary_max")?,
        currency: row.get("salary_currency")?,
        text: row.get("salary_text")?,
    })
}

fn twin(row: &Row<'_>) -> rusqlite::Result<Twin> {
    Ok(Twin {
        id: row.get("id")?,
        company: row.get("company")?,
        title: row.get("title")?,
        source: row.get("source")?,
        ingested_at: row.get("ingested_at")?,
        is_tracked: row.get("is_tracked")?,
        fingerprint: row.get("fingerprint")?,
    })
}
