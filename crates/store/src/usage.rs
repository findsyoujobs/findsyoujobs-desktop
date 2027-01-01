//! What the model calls used and cost, over a span of the user's own calendar. SQLite reads the time
//! zone from the computer.

use rusqlite::{Connection, Row, named_params};

use crate::StoreError;

/// The dollars that count as spend. A plan and a model on this computer add none.
macro_rules! spend {
    () => {
        "ifnull(sum(cost_usd)
            FILTER (WHERE cost_source IN ('provider', 'price_list', 'extra_usage')), 0.0)"
    };
}

macro_rules! totals {
    () => {
        concat!(
            "count(*) AS calls,
            count(cost_usd)
                FILTER (WHERE cost_source IN ('provider', 'price_list', 'extra_usage')) AS paid,
            count(*) FILTER (WHERE cost_source = 'plan') AS plan,
            count(*) FILTER (WHERE cost_source = 'local') AS local,
            count(*) FILTER (WHERE cost_source IS NOT NULL AND cost_usd IS NULL) AS unpriced,
            ifnull(sum(tokens_in), 0) AS tokens_in, ifnull(sum(tokens_out), 0) AS tokens_out, ",
            spend!(),
            " AS spend_usd"
        )
    };
}

pub(crate) use {spend, totals};

const PERIOD: &str = "SELECT
    unixepoch(?1 / 1000, 'unixepoch', 'localtime', 'start of ' || ?2, 'utc') * 1000,
    unixepoch(?1 / 1000, 'unixepoch', 'localtime', 'start of ' || ?2, '+1 ' || ?2, 'utc') * 1000";
const TOTAL: &str = concat!(
    "SELECT ",
    totals!(),
    " FROM llm_calls WHERE created_at >= ?1"
);
const BY_KIND: &str = concat!(
    "SELECT kind, json_group_array(DISTINCT model) AS models, ",
    totals!(),
    " FROM llm_calls WHERE created_at >= ?1 GROUP BY kind"
);
const RUNS: &str = "SELECT kind, count(*) FROM operations
    WHERE created_at >= ?1 AND state NOT IN ('queued', 'waiting') GROUP BY kind";
const BY_MODEL: &str = concat!(
    "SELECT provider, model, json_group_array(DISTINCT cost_source) AS cost_sources, ",
    totals!(),
    " FROM llm_calls WHERE created_at >= ?1 AND state <> 'sent'
    GROUP BY provider, model ORDER BY spend_usd DESC, calls DESC, provider, model"
);
const FIRST_DAY: &str = "SELECT CASE :by
    WHEN 'day' THEN date(:now / 1000, 'unixepoch', 'localtime', 'start of month')
    WHEN 'week' THEN date(:now / 1000, 'unixepoch', 'localtime', 'weekday 0', '-27 days')
    ELSE date(min(:now, ifnull((SELECT min(created_at) FROM llm_calls), :now)) / 1000,
        'unixepoch', 'localtime', 'start of month') END";
const START_OF: &str = "SELECT unixepoch(?1, 'utc') * 1000";
const COLUMNS: &str = concat!(
    "WITH RECURSIVE bucket(day) AS (
        SELECT :first
        UNION ALL
        SELECT date(day, :step) FROM bucket
            WHERE date(day, :step) <= date(:now / 1000, 'unixepoch', 'localtime')
    )
    SELECT day, ",
    spend!(),
    " FROM bucket LEFT JOIN llm_calls ON created_at >= unixepoch(day, 'utc') * 1000
        AND created_at < unixepoch(day, :step, 'utc') * 1000
    GROUP BY day ORDER BY day"
);

pub(crate) const STATEMENTS: &[&str] = &[
    PERIOD, TOTAL, BY_KIND, RUNS, BY_MODEL, FIRST_DAY, START_OF, COLUMNS,
];

/// A span of the user's calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Day,
    Week,
    Month,
}

impl Period {
    fn name(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
        }
    }

    fn step(self) -> &'static str {
        match self {
            Self::Day => "+1 day",
            Self::Week => "+7 days",
            Self::Month => "+1 month",
        }
    }
}

/// What a group of calls used and cost.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Total {
    pub calls: u32,
    /// The calls whose cost adds to the spend.
    pub paid: u32,
    pub plan: u32,
    pub local: u32,
    /// The calls whose cost nobody knows, which the spend leaves out.
    pub unpriced: u32,
    pub tokens_in: i64,
    pub tokens_out: i64,
    pub spend_usd: f64,
}

/// The calls for 1 kind of work.
pub struct OfKind {
    pub kind: String,
    /// A JSON array of the models that did it.
    pub models: String,
    pub total: Total,
}

/// The calls to 1 model of 1 provider.
pub struct OfModel {
    pub provider: String,
    pub model: String,
    /// A JSON array of where the costs came from.
    pub cost_sources: String,
    pub total: Total,
}

/// The start of the user's day or month that `now_ms` is in, and the start of the next one.
pub fn calendar(db: &Connection, period: Period, now_ms: i64) -> Result<(i64, i64), StoreError> {
    Ok(db.query_row(PERIOD, (now_ms, period.name()), |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?)
}

/// Every call since `since_ms` together.
pub fn total(db: &Connection, since_ms: i64) -> Result<Total, StoreError> {
    Ok(db.query_row(TOTAL, [since_ms], total_row)?)
}

pub fn by_kind(db: &Connection, since_ms: i64) -> Result<Vec<OfKind>, StoreError> {
    let mut kinds = db.prepare(BY_KIND)?;
    let rows = kinds.query_map([since_ms], |row| {
        Ok(OfKind {
            kind: row.get("kind")?,
            models: row.get("models")?,
            total: total_row(row)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// How many operations of each kind started since `since_ms`.
pub fn runs(db: &Connection, since_ms: i64) -> Result<Vec<(String, u32)>, StoreError> {
    let mut runs = db.prepare(RUNS)?;
    let rows = runs.query_map([since_ms], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The most expensive model first.
pub fn by_model(db: &Connection, since_ms: i64) -> Result<Vec<OfModel>, StoreError> {
    let mut models = db.prepare(BY_MODEL)?;
    let rows = models.query_map([since_ms], |row| {
        Ok(OfModel {
            provider: row.get("provider")?,
            model: row.get("model")?,
            cost_sources: row.get("cost_sources")?,
            total: total_row(row)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The spend of each day of this month, of each of the last 4 weeks, or of each month since the
/// first call. Each column is the date it starts on, as YYYY-MM-DD, with its dollars. The first
/// number is the start of the first column.
pub fn columns(
    db: &Connection,
    by: Period,
    now_ms: i64,
) -> Result<(i64, Vec<(String, f64)>), StoreError> {
    let first: String = db.query_row(
        FIRST_DAY,
        named_params! { ":by": by.name(), ":now": now_ms },
        |row| row.get(0),
    )?;
    let start = db.query_row(START_OF, [&first], |row| row.get(0))?;
    let mut columns = db.prepare(COLUMNS)?;
    let rows = columns.query_map(
        named_params! { ":first": first, ":step": by.step(), ":now": now_ms },
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok((start, rows.collect::<rusqlite::Result<_>>()?))
}

pub(crate) fn total_row(row: &Row<'_>) -> rusqlite::Result<Total> {
    Ok(Total {
        calls: row.get("calls")?,
        paid: row.get("paid")?,
        plan: row.get("plan")?,
        local: row.get("local")?,
        unpriced: row.get("unpriced")?,
        tokens_in: row.get("tokens_in")?,
        tokens_out: row.get("tokens_out")?,
        spend_usd: row.get("spend_usd")?,
    })
}
