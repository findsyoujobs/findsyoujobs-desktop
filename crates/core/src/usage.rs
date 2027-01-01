//! What the app's model work used and cost, and how much is left of the user's limits
//! (`coding-agent/specs/03-llm.md`, R3.18 and R3.20).

use findsyoujobs_store::usage::{self as rows, Period, Total};
use findsyoujobs_store::{Connection, StoreError, settings};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::llm::{CostSource, Provider};
use crate::people;
use crate::settings::known;
use crate::titles;

const DAY: i64 = 24 * 60 * 60 * 1_000;
#[cfg(feature = "schema")]
const MOST: i64 = (1 << 53) - 1;

/// The input of `usage.summary`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UsageInput {
    pub by: UsageBy,
}

/// The span that 1 column of the chart covers.
#[derive(Clone, Copy, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum UsageBy {
    /// Each day of this month.
    Day,
    /// Each of the last 4 weeks. A week starts on Monday.
    Week,
    /// Each month since the first call.
    Month,
}

/// The calls and the runs since the first column of the chart starts, in the user's time zone.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct UsageSummary {
    pub total: Used,
    pub last_7_days_usd: f64,
    /// How many operations started, with and without a model call.
    pub runs: u32,
    /// The oldest first. The last one still fills.
    pub columns: Vec<Column>,
    /// The kind of work that cost the most first.
    pub kinds: Vec<KindUsage>,
    /// The model that cost the most first.
    pub models: Vec<ModelUsage>,
    pub month: LimitUse,
    pub day: LimitUse,
}

/// What the app did: a kind of model work, or a kind of operation that calls no model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Work {
    Scan,
    Score,
    Tailor,
    Cover,
    Research,
    /// Reading the resume.
    Extract,
    Draft,
    Apply,
    Chat,
    /// Reading a mail that no rule can sort.
    Mail,
    /// Reading the mailbox, with no model.
    MailCheck,
    /// Finding people who can refer the candidate, and asking them.
    Referral,
    /// The test of a provider.
    LlmTest,
}

impl Work {
    /// The work that an operation of `kind` does.
    fn of_run(kind: &str) -> Result<Self, CoreError> {
        match kind {
            titles::KIND => Ok(Self::Extract),
            people::PITCH | people::REPLY => Ok(Self::Draft),
            people::CHECK | people::SIGN_IN | people::FIND | people::SEND | people::READ => {
                Ok(Self::Referral)
            }
            _ => known("kind", kind),
        }
    }
}

/// What a group of calls used and cost.
#[derive(Default, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Used {
    pub calls: u32,
    /// The calls whose dollars are in the spend.
    pub paid: u32,
    /// The calls that a plan covers.
    pub plan: u32,
    /// The calls to a model on this computer.
    pub local: u32,
    /// The calls whose cost nobody knows. The spend leaves them out.
    pub unpriced: u32,
    #[cfg_attr(feature = "schema", schemars(range(min = 0, max = MOST)))]
    pub tokens_in: i64,
    #[cfg_attr(feature = "schema", schemars(range(min = 0, max = MOST)))]
    pub tokens_out: i64,
    pub spend_usd: f64,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Column {
    /// The date it starts on, as YYYY-MM-DD.
    pub starts_on: String,
    pub spend_usd: f64,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct KindUsage {
    pub kind: Work,
    pub runs: u32,
    /// The models that did it, and none for work without a model.
    pub models: Vec<String>,
    pub used: Used,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ModelUsage {
    pub provider: Provider,
    pub model: String,
    pub cost_sources: Vec<CostSource>,
    pub used: Used,
}

/// How far 1 spend limit is used.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct LimitUse {
    pub spend_usd: f64,
    /// The calls of this period whose cost nobody knows, so the limit does not count them.
    pub unpriced: u32,
    /// When the next period starts, in milliseconds since 1970, UTC.
    #[cfg_attr(feature = "schema", schemars(range(min = 0, max = MOST)))]
    pub resets_at: i64,
    /// The limit from the settings, or null when it is off.
    #[cfg_attr(feature = "schema", schemars(schema_with = "crate::settings::limit"))]
    pub limit_usd: Option<f64>,
}

impl From<Total> for Used {
    fn from(total: Total) -> Self {
        Self {
            calls: total.calls,
            paid: total.paid,
            plan: total.plan,
            local: total.local,
            unpriced: total.unpriced,
            tokens_in: total.tokens_in,
            tokens_out: total.tokens_out,
            spend_usd: total.spend_usd,
        }
    }
}

struct Read {
    total: Total,
    last_7_days: Total,
    columns: Vec<(String, f64)>,
    kinds: Vec<rows::OfKind>,
    runs: Vec<(String, u32)>,
    models: Vec<rows::OfModel>,
    month: LimitUse,
    day: LimitUse,
}

fn read(db: &Connection, by: Period, now_ms: i64) -> Result<Read, StoreError> {
    let limits = settings::get(db)?;
    let limit_use = |period, limit_usd| {
        let (start, resets_at) = rows::calendar(db, period, now_ms)?;
        let used = rows::total(db, start)?;
        Ok::<_, StoreError>(LimitUse {
            spend_usd: used.spend_usd,
            unpriced: used.unpriced,
            resets_at,
            limit_usd,
        })
    };
    let (since, columns) = rows::columns(db, by, now_ms)?;
    Ok(Read {
        total: rows::total(db, since)?,
        last_7_days: rows::total(db, now_ms - 7 * DAY)?,
        columns,
        kinds: rows::by_kind(db, since)?,
        runs: rows::runs(db, since)?,
        models: rows::by_model(db, since)?,
        month: limit_use(Period::Month, limits.spend_limit_month_usd)?,
        day: limit_use(Period::Day, limits.spend_limit_day_usd)?,
    })
}

pub async fn summary(ctx: Ctx, input: UsageInput) -> Result<UsageSummary, CoreError> {
    let by = match input.by {
        UsageBy::Day => Period::Day,
        UsageBy::Week => Period::Week,
        UsageBy::Month => Period::Month,
    };
    let now_ms = ctx.clock.now();
    let read = ctx.store.read(move |db| read(db, by, now_ms)).await?;
    let columns = read.columns.into_iter();
    let models = read.models.into_iter().map(|row| {
        Ok(ModelUsage {
            provider: known("provider", &row.provider)?,
            model: row.model,
            cost_sources: listed("cost_source", &row.cost_sources)?,
            used: row.total.into(),
        })
    });
    Ok(UsageSummary {
        total: read.total.into(),
        last_7_days_usd: read.last_7_days.spend_usd,
        runs: read.runs.iter().map(|(_, runs)| runs).sum(),
        columns: columns
            .map(|(starts_on, spend_usd)| Column {
                starts_on,
                spend_usd,
            })
            .collect(),
        kinds: kinds(read.kinds, read.runs)?,
        models: models.collect::<Result<_, CoreError>>()?,
        month: read.month,
        day: read.day,
    })
}

/// 1 row for each kind of work that ran or called a model.
fn kinds(called: Vec<rows::OfKind>, ran: Vec<(String, u32)>) -> Result<Vec<KindUsage>, CoreError> {
    let mut kinds = Vec::new();
    for row in called {
        kinds.push(KindUsage {
            kind: known("kind", &row.kind)?,
            runs: 0,
            models: listed("model", &row.models)?,
            used: row.total.into(),
        });
    }
    for (kind, runs) in ran {
        let kind = Work::of_run(&kind)?;
        match kinds.iter_mut().find(|row| row.kind == kind) {
            Some(row) => row.runs += runs,
            None => kinds.push(KindUsage {
                kind,
                runs,
                models: Vec::new(),
                used: Used::default(),
            }),
        }
    }
    kinds.sort_by(|one, other| {
        let by_spend = other.used.spend_usd.total_cmp(&one.used.spend_usd);
        by_spend.then(one.kind.cmp(&other.kind))
    });
    Ok(kinds)
}

fn listed<T: DeserializeOwned>(column: &str, json: &str) -> Result<Vec<T>, CoreError> {
    serde_json::from_str(json).map_err(|error| {
        let detail = format!("the stored {column} is broken: {error}");
        CoreError::new(ErrorCode::StoreFailed, detail)
    })
}

#[cfg(test)]
mod tests {
    use super::Work;
    use crate::error::CoreError;
    use crate::runner::kinds::KINDS;

    #[test]
    fn every_kind_of_operation_is_a_work_that_usage_can_name() -> Result<(), CoreError> {
        for kind in KINDS {
            Work::of_run(kind.name)?;
        }
        Ok(())
    }
}
