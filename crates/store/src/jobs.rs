use std::collections::HashMap;
use std::fmt;

use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Row, ToSql, named_params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, from_value, json};

use crate::ops::State;
use crate::{StoreError, new_id};

macro_rules! found {
    () => {
        "SELECT id, canonical_url, board_url, title, company, location_text, workplace,
        job_types, description, posted_at, ingested_at, salary_min, salary_max, salary_currency,
        salary_text, misses, is_place_unclear
    FROM jobs WHERE origin = 'scan' AND brought_back_at IS NULL"
    };
}

const INSERT: &str = "INSERT INTO jobs (
        id, canonical_url, fingerprint, title, company, location_text, workplace, description,
        posted_at, posted_text, salary_text, salary_min, salary_max, salary_currency,
        source, board_url, origin, job_types, trust_flags, search_text, role_key,
        ingested_at, feed_since, last_seen_at
    ) VALUES (
        :id, :canonical_url, :fingerprint, :title, :company, :location_text, :workplace, :description,
        :posted_at, :posted_text, :salary_text, :salary_min, :salary_max, :salary_currency,
        :source, :board_url, 'scan', :job_types, :trust_flags, :search_text, :role_key,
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
const SEEN: &str = "UPDATE jobs SET last_seen_at = ?2, closed_at = NULL WHERE canonical_url = ?1
    RETURNING title, description <> '' AS has_words, has_text, misses IS NOT NULL AS is_left_out,
        trashed_at IS NOT NULL AS is_trashed, page_read_at, text_error IS NOT NULL AS has_failed";
const PAGE_READ: &str =
    "UPDATE jobs SET page_read_at = ?2, text_error = iif(description = '', ?3, NULL)
    WHERE canonical_url = ?1";
const TEXT_FAILED: &str = "UPDATE jobs SET text_error = ?2 WHERE id = ?1 AND description = ''";
const REFRESH: &str = "UPDATE jobs SET
        posting_version = posting_version + (title <> :title OR company <> :company
            OR location_text <> :location_text OR description <> :description),
        title = :title, company = :company, location_text = :location_text, workplace = :workplace,
        description = :description, fingerprint = :fingerprint, salary_text = :salary_text,
        salary_min = :salary_min, salary_max = :salary_max, salary_currency = :salary_currency,
        posted_at = ifnull(:posted_at, posted_at), job_types = :job_types,
        trust_flags = :trust_flags, search_text = :search_text, role_key = :role_key,
        score_attempts = 0, score_error = NULL, text_error = iif(:description = '', text_error, NULL)
    WHERE canonical_url = :canonical_url AND board_url IS :board_url
        AND (title <> :title OR company <> :company OR location_text <> :location_text
            OR workplace <> :workplace OR description <> :description
            OR salary_text <> :salary_text OR job_types <> :job_types
            OR posted_at IS NOT ifnull(:posted_at, posted_at))
    RETURNING id";
const FOUND: &str = concat!(found!(), " AND id = ?1");
const FOUND_AFTER: &str = concat!(found!(), " AND id > ?1 ORDER BY id LIMIT ?2");
const OPEN_TITLES: &str =
    "SELECT title FROM jobs WHERE origin = 'scan' AND closed_at IS NULL AND misses IS NULL";
const SET_FIT: &str = "UPDATE jobs SET misses = ?2, is_place_unclear = ?3 WHERE id = ?1";
const DROP_UNLISTED: &str = "DELETE FROM jobs
    WHERE board_url = ?1 AND misses IS NOT NULL AND description = '' AND trashed_at IS NULL
        AND last_seen_at IS NOT ?2 AND id NOT IN (SELECT job_id FROM applications)
        AND NOT EXISTS (SELECT 1 FROM json_each(?3)
            WHERE value = title OR value = substr(canonical_url, -length(value)))";
const CLOSE_UNLISTED: &str = "UPDATE jobs SET closed_at = ?2
    WHERE board_url = ?1 AND closed_at IS NULL AND last_seen_at IS NOT ?2
        AND NOT EXISTS (SELECT 1 FROM json_each(?3)
            WHERE value = title OR value = substr(canonical_url, -length(value)))";

const SAME_ROLE: &str = "SELECT other.id, other.company, other.title, other.source,
        other.ingested_at, other.fingerprint,
        other.id IN (SELECT job_id FROM applications WHERE removed_at IS NULL) AS is_tracked
    FROM jobs AS new JOIN jobs AS other ON other.role_key = new.role_key AND other.id <> new.id
    WHERE new.id = ?1
        AND (other.board_url IS NOT new.board_url OR other.location_text = new.location_text)
        AND other.closed_at IS NULL AND other.trashed_at IS NULL";
const PAIR: &str = "INSERT INTO job_duplicates (id, job_id, other_job_id, detected_at)
    SELECT ?1, ?2, ?3, ?4 WHERE NOT EXISTS (SELECT 1 FROM job_duplicates
        WHERE (job_id, other_job_id) IN (VALUES (?2, ?3), (?3, ?2)))";
const DISMISS: &str = "UPDATE job_duplicates SET dismissed_at = ?3
    WHERE (job_id, other_job_id) IN (VALUES (?1, ?2), (?2, ?1))";
const TRASH: &str = "UPDATE jobs SET feed_state = 'removed', trashed_at = ?2
    WHERE id = ?1 AND trashed_at IS NULL";
const RESTORE: &str = "UPDATE jobs SET feed_state = 'active', trashed_at = NULL, feed_since = ?2,
        misses = iif(trashed_at IS NULL, NULL, misses),
        brought_back_at = iif(trashed_at IS NULL, ?2, brought_back_at)
    WHERE id = ?1 AND (trashed_at IS NOT NULL OR misses IS NOT NULL)";

/// Whether the score still stands: it judged this posting, and the resume has had no major edit since.
macro_rules! is_current {
    () => {
        "ifnull(score IS NOT NULL AND scored_posting_version = posting_version
            AND scored_resume_version >= (SELECT major_version FROM resume), 0)"
    };
}

macro_rules! lacks_score {
    () => {
        concat!(
            "closed_at IS NULL AND trashed_at IS NULL AND misses IS NULL AND has_text AND NOT ",
            is_current!()
        )
    };
}

/// Whether the app may ask a model about the job without the user opening it.
macro_rules! needs_score {
    () => {
        concat!(lacks_score!(), " AND score_attempts < 3")
    };
}

/// Whether no run that goes on holds the job without a score. A job that failed in a run waits for the run's end.
macro_rules! is_idle {
    () => {
        "id NOT IN (SELECT job_id FROM operations WHERE state <> 'succeeded' AND batch_id IN (
            SELECT batch_id FROM operations
            WHERE kind = 'score' AND state IN ('queued', 'running', 'waiting')))"
    };
}

/// A column of the scan that ended last. A scan that somebody stopped before its start is none.
macro_rules! last_scan {
    ($column:literal) => {
        concat!(
            "(SELECT ",
            $column,
            " FROM operations WHERE kind = 'scan' AND started_at IS NOT NULL AND finished_at IS NOT NULL
                ORDER BY finished_running_ms DESC, rowid DESC LIMIT 1)"
        )
    };
}

macro_rules! in_tab {
    () => {
        "is_trashed = (:tab = 'trashed') AND (:tab <> 'new' OR is_new)
            AND (is_trashed OR is_closed = (:tab = 'closed'))
            AND (is_trashed OR is_closed OR is_left_out = (:tab = 'left_out'))"
    };
}

/// Whether the job is in the tab "All" when no filter is set.
macro_rules! in_list {
    () => {
        "trashed_at IS NULL AND closed_at IS NULL AND misses IS NULL
            AND id NOT IN (SELECT job_id FROM applications WHERE removed_at IS NULL)"
    };
}

/// Whether the job is in sight in the tab "All", and no model gave it a score.
macro_rules! is_unscored {
    () => {
        concat!(
            in_list!(),
            " AND score IS NULL AND has_text AND score_attempts < 3 AND ifnull(posted_at >= ?1, 1)"
        )
    };
}

/// `searched` holds the jobs that match the words, and says of each if it passes the filters, and if it does without the one of the
/// unclear places. `tab` holds those of the tab that pass.
/// `shown_at` is the place of a job that the user already sees, and a score takes none of those out of the filters.
/// `doubt` is 0 when a job is sure to be in a wanted place, 1 when the app has not read its place, and 2 when the place is unclear.
macro_rules! searched {
    () => {
        concat!(
            "WITH typed AS MATERIALIZED (
            SELECT key AS word, value ->> 0 AS name FROM json_each(:words)
        ), names AS MATERIALIZED (
            SELECT word.key AS word, name.value AS name
            FROM json_each(:words) AS word, json_each(word.value) AS name
        ), shown AS MATERIALIZED (
            SELECT value AS shown_id, key AS shown_at FROM json_each(:shown)
        ), in_text AS (
            SELECT word, job_text.rowid AS at
            FROM names CROSS JOIN job_text ON job_text MATCH '\"' || replace(name, '\"', '') || '\"'
            UNION ALL
            SELECT word, job_split_text.rowid
            FROM names CROSS JOIN job_split_text
                ON job_split_text MATCH '\"' || replace(split_word(name), '\"', '') || '\"'
        ), searched AS MATERIALIZED (
            SELECT *, may_pass AND NOT (:hide_unclear_places AND doubt = 2) AS passes FROM (SELECT jobs.rowid AS at, id, shown_at, posted_at, score AS listed_score, trashed_at IS NOT NULL AS is_trashed,
                misses IS NOT NULL AS is_left_out, closed_at IS NOT NULL AS is_closed,
                closed_at IS NULL AND ingested_at >= :new_since AS is_new,
                ifnull(posted_at < :older_before, 0)
                    AND (trashed_at IS NOT NULL OR closed_at IS NULL AND misses IS NULL) AS is_older, is_place_unread,
                is_place_unclear * (2 - is_place_unread) AS doubt, is_text_short,
                NOT has_text AND NOT is_text_short AS is_unread,
                ",
            needs_score!(),
            " AND ",
            is_idle!(),
            " AS is_to_score, ",
            lacks_score!(),
            " AND score_attempts >= 3 AND ",
            is_idle!(),
            " AS is_given_up,
                (:posted_since IS NULL OR posted_at IS NULL OR posted_at >= :posted_since)
                    AND workplace NOT IN (SELECT value FROM json_each(:without_workplaces))
                    AND (NOT :only_with_pay OR salary_text <> '')
                    AND (:min_score IS NULL OR score IS NULL OR score >= :min_score
                        OR shown_at IS NOT NULL) AS may_pass
            FROM jobs INDEXED BY ix_jobs_list LEFT JOIN shown ON shown_id = id
            WHERE id NOT IN (SELECT job_id FROM applications WHERE removed_at IS NULL)
                AND json_array_length(:words) = (
                    SELECT count(*) FROM typed
                    WHERE instr(search_text, name) > 0 OR (word, jobs.rowid) IN in_text))
        ), tab AS (
            SELECT at, id, shown_at, posted_at, listed_score, is_new, is_to_score, is_given_up, is_place_unread, doubt, is_text_short,
                is_older
            FROM searched WHERE passes AND ",
            in_tab!(),
            ") "
        )
    };
}

/// Leaves out the older jobs in a closed fold. A tab with only older jobs has no fold.
macro_rules! in_sight {
    () => {
        "(:shows_older OR NOT is_older
            OR NOT EXISTS (SELECT 1 FROM tab AS other WHERE NOT other.is_older))"
    };
}

/// How many jobs a tab shows: those that `$holds` picks, without the older ones of a closed fold.
macro_rules! shown_in {
    ($holds:literal) => {
        concat!(
            "ifnull(nullif(count(*) FILTER (WHERE passes AND ",
            $holds,
            " AND (:shows_older OR NOT is_older)), 0), count(*) FILTER (WHERE passes AND ",
            $holds,
            "))"
        )
    };
}

macro_rules! in_order {
    () => {
        " ORDER BY tab.shown_at IS NULL, tab.shown_at, is_older AND NOT :shows_older, doubt, is_older, :by_score AND tab.listed_score IS NULL,
            iif(:by_score, tab.listed_score * iif(:reversed, 1, -1), 0), tab.posted_at IS NULL,
            tab.posted_at * iif(:reversed AND NOT :by_score, 1, -1), tab.id "
    };
}

const COUNTS: &str = concat!(
    searched!(),
    "SELECT ",
    shown_in!("NOT is_trashed AND NOT is_closed AND NOT is_left_out"),
    ", ",
    shown_in!("NOT is_trashed AND is_new AND NOT is_left_out"),
    ", ",
    shown_in!("NOT is_trashed AND is_closed"),
    ", ",
    shown_in!("is_trashed"),
    ", ",
    shown_in!("NOT is_trashed AND NOT is_closed AND is_left_out"),
    ",
        count(*) FILTER (WHERE NOT passes AND ",
    in_tab!(),
    "),
        (SELECT count(*) FROM tab WHERE is_older AND EXISTS (SELECT 1 FROM tab AS other WHERE NOT other.is_older)),
        count(*) FILTER (WHERE may_pass AND doubt = 2 AND ",
    in_sight!(),
    " AND ",
    in_tab!(),
    "),
        count(*) FILTER (WHERE may_pass AND doubt = 2 AND is_unread AND ",
    in_sight!(),
    " AND ",
    in_tab!(),
    "),
        (SELECT json_group_array(id) FROM (SELECT id FROM tab WHERE is_to_score AND ",
    in_sight!(),
    in_order!(),
    ")),
        (SELECT count(*) FROM tab WHERE is_given_up AND ",
    in_sight!(),
    "),
        (SELECT score_error FROM tab JOIN jobs ON jobs.rowid = tab.at WHERE is_given_up AND ",
    in_sight!(),
    " GROUP BY score_error ORDER BY count(*) DESC, score_error LIMIT 1),
        (SELECT count(*) FROM jobs WHERE ",
    in_list!(),
    ")
    FROM searched"
);
const BY_SOURCE: &str = concat!(
    "SELECT source, count(*) FROM jobs INDEXED BY ix_jobs_list WHERE ",
    in_list!(),
    " GROUP BY source"
);
const PAGE: &str = concat!(
    searched!(),
    ", page AS (SELECT * FROM tab",
    in_order!(),
    "LIMIT :limit OFFSET :offset)
    SELECT jobs.id, title, company, location_text, workplace, jobs.posted_at, source,
        salary_min, salary_max, salary_currency, salary_text, is_new, is_older,
        closed_at IS NOT NULL AS is_closed, trashed_at IS NOT NULL AS is_trashed, misses,
        doubt = 2 AS is_place_unclear, tab.is_place_unread, text_error, tab.is_text_short, jobs.score,
        jobs.score IS NOT NULL AND NOT ",
    is_current!(),
    " AS is_score_old, score_error IS NOT NULL AS has_score_failed,
        EXISTS (SELECT 1 FROM operations WHERE job_id = jobs.id
            AND kind = 'score' AND state IN ('queued', 'running', 'waiting')) AS is_scoring,
        EXISTS (SELECT 1 FROM job_twins JOIN jobs AS twin ON twin.id = twin_id
            WHERE job_id = jobs.id AND twin.trashed_at IS NULL AND twin.misses IS NULL) AS is_duplicate
    FROM page AS tab JOIN jobs ON jobs.rowid = tab.at",
    in_order!()
);
const STILL_TO_SCORE: &str = concat!(
    "SELECT id FROM (SELECT key AS place, value AS name FROM json_each(?1)) JOIN jobs ON id = name WHERE ",
    needs_score!(),
    " AND id NOT IN (SELECT job_id FROM applications WHERE removed_at IS NULL) AND ",
    is_idle!(),
    " GROUP BY id ORDER BY min(place)"
);
const MAY_SCORE_UNASKED: &str = concat!(
    "SELECT ",
    last_scan!("1"),
    " IS NOT NULL AND NOT EXISTS (SELECT 1 FROM operations WHERE kind = 'score' AND (
        state IN ('queued', 'waiting') OR state = 'running' AND requested_by <> 'schedule'
        OR (state = 'cancelled' OR error_code IN (SELECT value FROM json_each(?1)))
            AND finished_at >= ",
    last_scan!("started_at"),
    "))"
);
const UNSCORED: &str = concat!(
    "SELECT id, title, posted_at, ingested_at, is_place_unclear * (2 - is_place_unread) AS doubt FROM jobs WHERE ",
    is_unscored!(),
    " AND ",
    is_idle!(),
    " AND id NOT IN (SELECT job_id FROM operations WHERE kind = 'score' AND rowid > ",
    last_scan!("rowid"),
    " AND ifnull(error_code, '') NOT IN ('provider_changed', 'price_reached'))"
);
const COUNT_UNSCORED: &str = concat!("SELECT count(*) FROM jobs WHERE ", is_unscored!());
const GET: &str = concat!(
    "SELECT id, canonical_url, title, company, location_text, workplace, description,
        description = '' AND board_url IS NOT NULL AS is_unread,
        posted_at, source, salary_min, salary_max, salary_currency, salary_text, fingerprint,
        last_seen_at, closed_at, trashed_at, misses, posting_version,
        is_place_unclear AND NOT is_place_unread AS is_place_unclear, is_place_unread,
        closed_at IS NULL AND trashed_at IS NULL AND has_text
            AND id NOT IN (SELECT job_id FROM applications WHERE removed_at IS NULL) AS can_score,
        id IN (SELECT job_id FROM applications WHERE removed_at IS NULL) AS is_tracked,
        score, score_reasons, score_factors, score_breakdown_md, score_model, scored_at,
        scored_resume_version, scored_posting_version, score_error,
        scored_posting_version < posting_version AS has_posting_changed, ",
    is_current!(),
    " AS is_current,
        (SELECT state FROM operations WHERE job_id = jobs.id
            AND kind = 'score' AND state IN ('queued', 'running', 'waiting')) AS scoring
    FROM jobs WHERE id = ?1"
);
const SET_SCORE: &str = "UPDATE jobs SET score = :score, score_reasons = :reasons,
        score_factors = :factors, score_breakdown_md = :breakdown_md, score_model = :model,
        scored_at = :scored_at, scored_resume_version = :resume_version,
        scored_posting_version = :posting_version, score_attempts = 0, score_error = NULL
    WHERE id = :id";
const SCORE_FAILED: &str = "UPDATE jobs SET score_error = ?2, score_attempts = score_attempts + ?3
    WHERE id = ?1";
const LONGEST: &str = "SELECT ifnull(max(octet_length(title) + octet_length(company)
        + octet_length(location_text) + octet_length(description)), 0) + 32
    FROM jobs WHERE id IN (SELECT value FROM json_each(?1))";
const OF_BATCH: &str = concat!(
    "SELECT count(DISTINCT iif(scored_at >= started_at, jobs.id, NULL)), count(DISTINCT jobs.id),
        total(state <> 'succeeded' AND ",
    needs_score!(),
    " AND jobs.id NOT IN (SELECT job_id FROM applications WHERE removed_at IS NULL)) > 0,
        sum(input ->> '$.price.each_usd'), total(requested_by = 'schedule') > 0
    FROM operations JOIN jobs ON jobs.id = job_id WHERE batch_id = ?1"
);
const DUPLICATES: &str = "SELECT twin.id, twin.title, twin.company, twin.source,
        twin.ingested_at, twin.fingerprint,
        twin.id IN (SELECT job_id FROM applications WHERE removed_at IS NULL) AS is_tracked
    FROM job_twins JOIN jobs AS twin ON twin.id = twin_id
    WHERE job_id = ?1 AND twin.trashed_at IS NULL AND twin.misses IS NULL ORDER BY twin.ingested_at, twin.id";

pub(crate) const STATEMENTS: &[&str] = &[
    INSERT,
    INSERT_MANUAL,
    FIND,
    SEEN,
    PAGE_READ,
    TEXT_FAILED,
    REFRESH,
    FOUND,
    FOUND_AFTER,
    OPEN_TITLES,
    SET_FIT,
    DROP_UNLISTED,
    CLOSE_UNLISTED,
    SAME_ROLE,
    PAIR,
    DISMISS,
    TRASH,
    RESTORE,
    COUNTS,
    BY_SOURCE,
    PAGE,
    STILL_TO_SCORE,
    MAY_SCORE_UNASKED,
    UNSCORED,
    COUNT_UNSCORED,
    GET,
    SET_SCORE,
    SCORE_FAILED,
    LONGEST,
    OF_BATCH,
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
    /// A JSON list of the core's words for them.
    pub job_types: String,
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

/// A part of the list, by where its jobs stand. A job that its board has closed is in `Closed` alone,
/// and a trashed one is in `Trashed` alone.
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
    /// The open jobs that miss a part of the user's search.
    LeftOut,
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
    /// The words the user searches for, in lowercase, each with the other names of the place it names after it.
    /// The title, the company or the place holds the word as any part of it, or holds another name as whole
    /// words. The posting's text holds either as whole words.
    pub words: Vec<Vec<String>>,
    /// A job posted before this is left out. One with no date stays.
    pub posted_since: Option<i64>,
    pub without_workplaces: Vec<String>,
    pub only_with_pay: bool,
    pub hide_unclear_places: bool,
    /// A job with a lower score is left out. One with no score stays.
    pub min_score: Option<u8>,
    /// The best score first, or the newest first when it is off. A job with no score or no date
    /// comes after those that have one.
    pub by_score: bool,
    /// The lowest score first, or the oldest first.
    pub reversed: bool,
    /// Whether the user sees the older jobs. Then the unclear ones come after them, else all older ones come last.
    pub shows_older: bool,
    /// A job the app found since this is new.
    pub new_since: i64,
    /// A job posted before this is older.
    pub older_before: i64,
    /// The ids of the jobs that the user already sees. They come first, in this order.
    pub shown: Vec<String>,
    pub offset: u32,
    pub limit: u16,
}

/// How many jobs pass the filters of a [`Query`], by tab, without the older ones of a closed fold.
#[derive(Clone, Debug)]
pub struct Counts {
    pub all: u32,
    pub new: u32,
    pub closed: u32,
    pub trashed: u32,
    pub left_out: u32,
    /// The ones in the tab of the query that match its words and miss a filter.
    pub hidden: u32,
    /// The older ones in the tab of the query, or 0 if it holds no others, so it has no fold.
    pub older: u32,
    /// The ones in sight in the tab of the query whose place is unclear, with those that the filter hides.
    pub unclear: u32,
    /// The unclear ones whose posting the app has not read.
    pub unclear_unread: u32,
    /// The ids of the ones in sight in the tab of the query that need a score, in the order of the list.
    pub to_score: Vec<String>,
    /// The ones in sight that a model failed to score 3 times.
    pub gave_up: u32,
    /// The error that most of those got.
    pub gave_up_by: Option<String>,
    /// Every open job outside the trash that fits the user's search, with no filter.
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
    /// The part of the user's search that it misses, as the core's word for it.
    pub misses: Option<String>,
    /// Whether the app read its place and is not sure that it is a wanted one.
    pub is_place_unclear: bool,
    /// Whether its board gave no place, and the app has not read its page.
    pub is_place_unread: bool,
    /// Why the page of the posting gave no text, as the core's word for it.
    pub text_error: Option<String>,
    /// Whether the posting says too little to judge the job by.
    pub is_text_short: bool,
    pub is_duplicate: bool,
    pub score: Option<u8>,
    /// The posting or the resume changed after the score.
    pub is_score_old: bool,
    pub has_score_failed: bool,
    /// Its score waits in the queue or runs.
    pub is_scoring: bool,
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
    /// Whether the app left the posting's text on its board.
    pub is_unread: bool,
    pub posted_at: Option<i64>,
    pub source: String,
    pub pay: Pay,
    pub fingerprint: Option<i64>,
    pub last_seen_at: Option<i64>,
    pub closed_at: Option<i64>,
    pub trashed_at: Option<i64>,
    /// The part of the user's search that it misses, as the core's word for it.
    pub misses: Option<String>,
    /// Whether the app read its place and is not sure that it is a wanted one.
    pub is_place_unclear: bool,
    /// Whether its board gave no place, and the app has not read its page.
    pub is_place_unread: bool,
    /// Goes up by 1 when the board changes the posting's words.
    pub posting_version: u32,
    /// Whether it is open, out of the trash and with no application, and says enough to judge it by.
    pub can_score: bool,
    /// Whether the user has an application for it.
    pub is_tracked: bool,
    pub score: Option<Score>,
    /// Whether the score judged this posting and the resume as they are now.
    pub is_score_current: bool,
    pub has_posting_changed: bool,
    /// Why the last try to score it failed, as the core's word for it.
    pub score_error: Option<String>,
    /// `queued` or `running` while an operation is to score it.
    pub scoring: Option<State>,
}

/// How well a job fits the candidate, as the model that read it said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Score {
    pub score: u8,
    /// A JSON list, which only the core reads.
    pub reasons: Value,
    /// A JSON list, which only the core reads.
    pub factors: Value,
    pub breakdown_md: String,
    pub model: String,
    pub scored_at: i64,
    /// The resume and the posting it judged.
    pub resume_version: u32,
    pub posting_version: u32,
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
        ":job_types": job.job_types,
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

/// Keeps that 2 jobs may be the same role, unless the user said they are different.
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

/// What the app keeps of a job that a board lists again.
pub struct Kept {
    pub title: String,
    pub has_words: bool,
    /// Whether its text says enough to judge the job by.
    pub has_text: bool,
    /// Whether it missed a part of the user's search.
    pub is_left_out: bool,
    pub is_trashed: bool,
    /// When the app last read the job's page, on a board that keeps the text there.
    pub page_read_at: Option<i64>,
    /// Whether that page gave no text.
    pub has_failed: bool,
}

/// Marks the job at this link as listed at `now`, and open. Returns what the app keeps of it, or
/// `None` when it has no such job.
pub fn see(
    db: &Connection,
    canonical_url: Option<&str>,
    now: i64,
) -> Result<Option<Kept>, StoreError> {
    let mut seen = db.prepare_cached(SEEN)?;
    let kept = seen.query_row((canonical_url, now), |row| {
        Ok(Kept {
            title: row.get("title")?,
            has_words: row.get("has_words")?,
            has_text: row.get("has_text")?,
            is_left_out: row.get("is_left_out")?,
            is_trashed: row.get("is_trashed")?,
            page_read_at: row.get("page_read_at")?,
            has_failed: row.get("has_failed")?,
        })
    });
    Ok(kept.optional()?)
}

/// Keeps that the app read the page of the job at this link. If the app has no text of the job, it also keeps
/// why the page gave none.
pub fn page_read(
    db: &Connection,
    canonical_url: Option<&str>,
    now: i64,
    error: Option<&str>,
) -> Result<(), StoreError> {
    db.prepare_cached(PAGE_READ)?
        .execute((canonical_url, now, error))?;
    Ok(())
}

/// Keeps why a click got no text of the job. It is no page read of a scan, so the next scan still reads the page.
pub fn text_failed(db: &Connection, id: &str, error: &str) -> Result<(), StoreError> {
    db.prepare_cached(TEXT_FAILED)?.execute((id, error))?;
    Ok(())
}

/// Writes what the board says now over what the app keeps, when they differ. New words raise the
/// posting's version, so its score is old. The user's own marks on the job stay. Returns the id of the
/// job it changed. A job the user added by hand never changes.
pub fn refresh(db: &Connection, job: &ScannedJob) -> Result<Option<String>, StoreError> {
    let mut refresh = db.prepare_cached(REFRESH)?;
    let changed = named_params! {
        ":canonical_url": job.canonical_url,
        ":board_url": job.board_url,
        ":fingerprint": job.fingerprint,
        ":title": job.title,
        ":company": job.company,
        ":location_text": job.location_text,
        ":workplace": job.workplace,
        ":description": job.description,
        ":posted_at": job.posted_at,
        ":salary_text": job.pay.text,
        ":salary_min": job.pay.min,
        ":salary_max": job.pay.max,
        ":salary_currency": job.pay.currency,
        ":job_types": job.job_types,
        ":trust_flags": job.trust_flags,
        ":search_text": job.search_text,
        ":role_key": job.role_key,
    };
    Ok(refresh.query_row(changed, |row| row.get(0)).optional()?)
}

/// A job that a scan found, by what the user's search reads of it.
#[derive(Clone, Debug)]
pub struct FoundJob {
    pub id: String,
    pub canonical_url: Option<String>,
    pub board_url: Option<String>,
    pub title: String,
    pub company: String,
    pub location_text: String,
    pub workplace: String,
    pub job_types: Value,
    /// Empty when the app left the text on the board.
    pub description: String,
    pub posted_at: Option<i64>,
    /// When a scan first saw it.
    pub ingested_at: i64,
    pub pay: Pay,
    /// The part of the user's search that it misses, as the core's word for it.
    pub misses: Option<String>,
    /// Whether the app is not sure that its place is a wanted one.
    pub is_place_unclear: bool,
}

/// The job with this id if a scan found it, also a closed or a trashed one. It is none that the user brought back,
/// because no search judges such a job again.
pub fn found(db: &Connection, id: &str) -> Result<Option<FoundJob>, StoreError> {
    let mut query = db.prepare_cached(FOUND)?;
    Ok(query.query_row([id], found_job).optional()?)
}

/// At most `most` of those jobs in the order of their ids, from the first one after the id `last`. A negative
/// `most` is no limit.
pub fn found_after(db: &Connection, last: &str, most: i64) -> Result<Vec<FoundJob>, StoreError> {
    let mut query = db.prepare_cached(FOUND_AFTER)?;
    let jobs = query.query_map((last, most), found_job)?;
    Ok(jobs.collect::<Result<_, _>>()?)
}

fn found_job(row: &Row<'_>) -> rusqlite::Result<FoundJob> {
    Ok(FoundJob {
        id: row.get("id")?,
        canonical_url: row.get("canonical_url")?,
        board_url: row.get("board_url")?,
        title: row.get("title")?,
        company: row.get("company")?,
        location_text: row.get("location_text")?,
        workplace: row.get("workplace")?,
        job_types: row.get("job_types")?,
        description: row.get("description")?,
        posted_at: row.get("posted_at")?,
        ingested_at: row.get("ingested_at")?,
        pay: pay(row)?,
        misses: row.get("misses")?,
        is_place_unclear: row.get("is_place_unclear")?,
    })
}

/// The title of each open job that a scan found and that fits the user's search.
pub fn open_titles(db: &Connection) -> Result<Vec<String>, StoreError> {
    let mut query = db.prepare(OPEN_TITLES)?;
    let titles = query.query_map([], |row| row.get(0))?;
    Ok(titles.collect::<Result<_, _>>()?)
}

/// Keeps the part of the user's search that a job misses, and whether its place is unclear.
pub fn set_fit(
    db: &Connection,
    id: &str,
    misses: Option<&str>,
    is_place_unclear: bool,
) -> Result<(), StoreError> {
    db.prepare_cached(SET_FIT)?
        .execute((id, misses, is_place_unclear))?;
    Ok(())
}

/// Closes the open jobs of a board that its read at `now` did not list, and counts them. It deletes a left-out one
/// whose text the app never read, since nobody can read it any more. `unreadable` names each job that the board
/// lists and the app can't read, by its title or by the end of its link. A job with such a title or link may be 1
/// of those, so it stays as it was.
pub fn close_unlisted(
    db: &Connection,
    board_url: &str,
    now: i64,
    unreadable: &[String],
) -> Result<usize, StoreError> {
    let unlisted = (board_url, now, json!(unreadable).to_string());
    db.execute(DROP_UNLISTED, unlisted.clone())?;
    Ok(db.execute(CLOSE_UNLISTED, unlisted)?)
}

pub fn trash(db: &Connection, id: &str, now: i64) -> Result<(), StoreError> {
    db.execute(TRASH, (id, now))?;
    Ok(())
}

/// Takes a job out of the trash. A job that is not in it and that the search left out comes into the list, and
/// stays there whatever the user looks for.
pub fn restore(db: &Connection, id: &str, now: i64) -> Result<(), StoreError> {
    db.execute(RESTORE, (id, now))?;
    Ok(())
}

/// The filters of a [`Query`] as SQL reads them.
struct Filters {
    tab: String,
    words: String,
    without: String,
    shown: String,
}

impl Filters {
    fn of(query: &Query) -> Self {
        Self {
            tab: query.tab.to_string(),
            words: json!(query.words).to_string(),
            without: json!(query.without_workplaces).to_string(),
            shown: json!(query.shown).to_string(),
        }
    }

    fn params<'a>(&'a self, query: &'a Query) -> [(&'static str, &'a dyn ToSql); 13] {
        [
            (":tab", &self.tab),
            (":words", &self.words),
            (":posted_since", &query.posted_since),
            (":without_workplaces", &self.without),
            (":only_with_pay", &query.only_with_pay),
            (":hide_unclear_places", &query.hide_unclear_places),
            (":min_score", &query.min_score),
            (":new_since", &query.new_since),
            (":older_before", &query.older_before),
            (":shows_older", &query.shows_older),
            (":shown", &self.shown),
            (":by_score", &query.by_score),
            (":reversed", &query.reversed),
        ]
    }
}

/// How many jobs of each kind of job board are in the list, with no filter. A kind with none is not in it.
pub fn by_source(db: &Connection) -> Result<HashMap<String, u32>, StoreError> {
    let mut query = db.prepare_cached(BY_SOURCE)?;
    let read = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(read.collect::<Result<_, _>>()?)
}

/// The counts of every tab, and 1 page of the query's own tab in its order, the older ones last.
pub fn list(db: &Connection, query: &Query) -> Result<(Counts, Vec<Listed>), StoreError> {
    let filters = Filters::of(query);
    let filters = filters.params(query);
    let counts = db.prepare_cached(COUNTS)?.query_row(&filters[..], |row| {
        Ok(Counts {
            all: row.get(0)?,
            new: row.get(1)?,
            closed: row.get(2)?,
            trashed: row.get(3)?,
            left_out: row.get(4)?,
            hidden: row.get(5)?,
            older: row.get(6)?,
            unclear: row.get(7)?,
            unclear_unread: row.get(8)?,
            to_score: from_value(row.get(9)?).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(9, Type::Text, Box::new(error))
            })?,
            gave_up: row.get(10)?,
            gave_up_by: row.get(11)?,
            unfiltered: row.get(12)?,
        })
    })?;
    let page: [(&str, &dyn ToSql); 2] = [(":limit", &query.limit), (":offset", &query.offset)];
    let page = db
        .prepare_cached(PAGE)?
        .query_map(&[&filters[..], &page].concat()[..], |row| {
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
                misses: row.get("misses")?,
                is_place_unclear: row.get("is_place_unclear")?,
                is_place_unread: row.get("is_place_unread")?,
                text_error: row.get("text_error")?,
                is_text_short: row.get("is_text_short")?,
                is_duplicate: row.get("is_duplicate")?,
                score: row.get("score")?,
                is_score_old: row.get("is_score_old")?,
                has_score_failed: row.get("has_score_failed")?,
                is_scoring: row.get("is_scoring")?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok((counts, page))
}

/// Those of the named jobs that still need a score, each once, in the order of their names. It leaves out a job with
/// an application, 1 that a run holds, and 1 that a model failed to score 3 times.
pub fn still_to_score(db: &Connection, named: &[String]) -> Result<Vec<String>, StoreError> {
    let mut ids = db.prepare(STILL_TO_SCORE)?;
    let ids = ids.query_map([json!(named).to_string()], |row| row.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

/// A job that no model gave a score.
pub struct Unscored {
    pub id: String,
    pub title: String,
    pub posted_at: Option<i64>,
    pub ingested_at: i64,
    /// 0 when the job is sure to be in a wanted place, 1 when the app has not read its place, and 2 when it is unclear.
    pub doubt: u8,
}

/// Whether the app may queue scores that nobody asked for: a scan ended, no score waits, none runs that somebody
/// asked for, and since that scan began nobody stopped a score and none failed with a code of `stops`, a JSON list.
pub fn may_score_unasked(db: &Connection, stops: &Value) -> Result<bool, StoreError> {
    Ok(db.query_row(MAY_SCORE_UNASKED, [stops.to_string()], |row| row.get(0))?)
}

/// The jobs in sight that have no score, without those that had their call since the last scan began. A job posted
/// before `older_before` is out of sight.
pub fn unscored(db: &Connection, older_before: i64) -> Result<Vec<Unscored>, StoreError> {
    let mut jobs = db.prepare(UNSCORED)?;
    let jobs = jobs.query_map([older_before], |row| {
        Ok(Unscored {
            id: row.get("id")?,
            title: row.get("title")?,
            posted_at: row.get("posted_at")?,
            ingested_at: row.get("ingested_at")?,
            doubt: row.get("doubt")?,
        })
    })?;
    Ok(jobs.collect::<Result<_, _>>()?)
}

/// How many jobs in sight have no score and can get one.
pub fn count_unscored(db: &Connection, older_before: i64) -> Result<u32, StoreError> {
    Ok(db.query_row(COUNT_UNSCORED, [older_before], |row| row.get(0))?)
}

/// How many bytes the longest posting of the jobs adds to a prompt at most, with 32 for the labels of its parts.
pub fn longest(db: &Connection, ids: &[String]) -> Result<u32, StoreError> {
    Ok(db.query_row(LONGEST, [json!(ids).to_string()], |row| row.get(0))?)
}

/// How the jobs of a batch stand, each counted once.
pub struct Tally {
    pub scored: u32,
    pub total: u32,
    /// Whether a press can still score 1 of the others.
    pub is_open: bool,
    /// The price at which their calls stop, in US dollars, or `None` when their press named no price.
    pub most_usd: Option<f64>,
    /// Whether the app started it with no press.
    pub is_unasked: bool,
}

pub fn tally(db: &Connection, batch_id: &str) -> Result<Tally, StoreError> {
    let tally = |row: &Row<'_>| {
        Ok(Tally {
            scored: row.get(0)?,
            total: row.get(1)?,
            is_open: row.get(2)?,
            most_usd: row.get(3)?,
            is_unasked: row.get(4)?,
        })
    };
    Ok(db.query_row(OF_BATCH, [batch_id], tally)?)
}

/// Keeps a job's score over any earlier one.
pub fn set_score(db: &Connection, id: &str, score: &Score) -> Result<(), StoreError> {
    db.execute(
        SET_SCORE,
        named_params! {
            ":id": id,
            ":score": score.score,
            ":reasons": score.reasons,
            ":factors": score.factors,
            ":breakdown_md": score.breakdown_md,
            ":model": score.model,
            ":scored_at": score.scored_at,
            ":resume_version": score.resume_version,
            ":posting_version": score.posting_version,
        },
    )?;
    Ok(())
}

/// Keeps why a job got no score, and whether the try counts toward the 3 it gets. An earlier score
/// stays.
pub fn score_failed(db: &Connection, id: &str, code: &str, counts: bool) -> Result<(), StoreError> {
    db.execute(SCORE_FAILED, (id, code, counts))?;
    Ok(())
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
            is_unread: row.get("is_unread")?,
            posted_at: row.get("posted_at")?,
            source: row.get("source")?,
            pay: pay(row)?,
            fingerprint: row.get("fingerprint")?,
            last_seen_at: row.get("last_seen_at")?,
            closed_at: row.get("closed_at")?,
            trashed_at: row.get("trashed_at")?,
            misses: row.get("misses")?,
            is_place_unclear: row.get("is_place_unclear")?,
            is_place_unread: row.get("is_place_unread")?,
            posting_version: row.get("posting_version")?,
            can_score: row.get("can_score")?,
            is_tracked: row.get("is_tracked")?,
            score: score(row)?,
            is_score_current: row.get("is_current")?,
            has_posting_changed: row.get::<_, Option<bool>>("has_posting_changed")? == Some(true),
            score_error: row.get("score_error")?,
            scoring: row.get("scoring")?,
        })
    });
    let Some(job) = job.optional()? else {
        return Ok(None);
    };
    let mut query = db.prepare(DUPLICATES)?;
    let twins = query.query_map([id], twin)?.collect::<Result<_, _>>()?;
    Ok(Some((job, twins)))
}

fn score(row: &Row<'_>) -> rusqlite::Result<Option<Score>> {
    let Some(score) = row.get("score")? else {
        return Ok(None);
    };
    Ok(Some(Score {
        score,
        reasons: row.get("score_reasons")?,
        factors: row.get("score_factors")?,
        breakdown_md: row.get("score_breakdown_md")?,
        model: row.get("score_model")?,
        scored_at: row.get("scored_at")?,
        resume_version: row.get("scored_resume_version")?,
        posting_version: row.get("scored_posting_version")?,
    }))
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
