use std::fmt;

use findsyoujobs_store::holds::{self, Reason};
use findsyoujobs_store::ops;
use findsyoujobs_store::settings::{self, Settings as Row};
#[cfg(feature = "schema")]
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::value::Error as UnknownWord;
use serde::de::{DeserializeOwned, IntoDeserializer};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::app::NoInput;
use crate::apply;
use crate::autopilot;
use crate::countries;
use crate::dispatch::{Caller, Ctx};
use crate::error::{CoreError, ErrorCode};
use crate::event::Event;
use crate::llm::forbid_extra;
use crate::places;
use crate::search;

type Days = Option<u16>;
type Cap = Option<u8>;
type Dollars = Option<f64>;

const OPERATIONS_RETENTION: [Days; 4] = [Some(30), Some(90), Some(365), None];
const LOG_RETENTION: [Days; 4] = [Some(7), Some(30), Some(90), None];

const SCORING_CAPS: [Cap; 6] = [Some(1), Some(2), Some(4), Some(8), Some(20), None];
const HIGHEST_LIMIT: f64 = 100_000.0;
const MINIMUM_SCORES: [u8; 10] = [50, 55, 60, 65, 70, 75, 80, 85, 90, 95];

/// A language of the UI, by its ISO 639-1 code.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Language {
    En,
    De,
    Es,
    Fr,
    Hi,
    It,
    Ja,
    Nl,
    Pl,
    Pt,
    Ru,
    Zh,
    Ar,
}

impl fmt::Display for Language {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

/// How the app looks. `system` follows the operating system's own theme.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Light,
    System,
    Dark,
}

impl fmt::Display for Theme {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

/// The output of `settings.get` and `settings.update`. A retention of `null` keeps things for good.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Settings {
    pub language: Language,
    pub theme: Theme,
    /// ISO 3166-1 alpha-2, or null until the user picks 1.
    pub country: Option<String>,
    #[cfg_attr(feature = "schema", schemars(schema_with = "operations_retention"))]
    pub operations_retention_days: Days,
    #[cfg_attr(feature = "schema", schemars(schema_with = "log_retention"))]
    pub log_retention_days: Days,
    /// How many jobs the app scores at once, or null for no limit.
    #[cfg_attr(feature = "schema", schemars(schema_with = "scoring_caps"))]
    pub scoring_cap: Cap,
    /// The dollars a month at which the app's own model work stops, from 0 to 100,000, or null for
    /// no limit.
    #[cfg_attr(feature = "schema", schemars(schema_with = "limit"))]
    pub spend_limit_month_usd: Dollars,
    /// The same for a day.
    #[cfg_attr(feature = "schema", schemars(schema_with = "limit"))]
    pub spend_limit_day_usd: Dollars,
    /// Whether the app may pay for calls once a plan is used up. While it is false, those calls wait for the
    /// plan to reset.
    pub extra_usage_allowed: bool,
    /// "Submit on autopilot": whether the app and Casey may send an application on their own. The user's
    /// own press on "Apply now" always may.
    pub autopilot_apply: bool,
    /// The lowest score of a job that the app applies to on its own, in steps of 5.
    #[cfg_attr(feature = "schema", schemars(schema_with = "minimum_scores"))]
    pub autopilot_min_score: u8,
    /// Whether the app fills each form and sends none, for a test run on an employer's live form.
    pub stops_before_submit: bool,
}

/// The input of `settings.update`. A field it leaves out stays as it is.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SettingsPatch {
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Language"))]
    pub language: Option<Language>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Theme"))]
    pub theme: Option<Theme>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub country: Option<String>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(schema_with = "operations_retention"))]
    pub operations_retention_days: Option<Days>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(schema_with = "log_retention"))]
    pub log_retention_days: Option<Days>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(schema_with = "scoring_caps"))]
    pub scoring_cap: Option<Cap>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(schema_with = "limit"))]
    pub spend_limit_month_usd: Option<Dollars>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(schema_with = "limit"))]
    pub spend_limit_day_usd: Option<Dollars>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "bool"))]
    pub extra_usage_allowed: Option<bool>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "bool"))]
    pub autopilot_apply: Option<bool>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(schema_with = "minimum_scores"))]
    pub autopilot_min_score: Option<u8>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "bool"))]
    pub stops_before_submit: Option<bool>,
}

impl TryFrom<Row> for Settings {
    type Error = CoreError;

    fn try_from(row: Row) -> Result<Self, CoreError> {
        Ok(Self {
            language: known("language", &row.language)?,
            theme: known("theme", &row.theme)?,
            country: row.country,
            operations_retention_days: row.operations_retention_days,
            log_retention_days: row.log_retention_days,
            scoring_cap: row.scoring_cap,
            spend_limit_month_usd: row.spend_limit_month_usd,
            spend_limit_day_usd: row.spend_limit_day_usd,
            extra_usage_allowed: row.extra_usage_allowed,
            autopilot_apply: row.autopilot_apply,
            autopilot_min_score: row.autopilot_min_score,
            stops_before_submit: row.stops_before_submit,
        })
    }
}

pub(crate) fn known<'de, T: Deserialize<'de>>(
    column: &str,
    stored: &'de str,
) -> Result<T, CoreError> {
    T::deserialize(stored.into_deserializer()).map_err(|error: UnknownWord| {
        CoreError::new(
            ErrorCode::StoreFailed,
            format!("the stored {column} is broken: {error}"),
        )
    })
}

/// The value of a JSON column.
pub(crate) fn stored<T: DeserializeOwned>(column: &str, value: Value) -> Result<T, CoreError> {
    serde_json::from_value(value).map_err(|error| {
        let detail = format!("the stored {column} is broken: {error}");
        CoreError::new(ErrorCode::StoreFailed, detail)
    })
}

pub async fn get(ctx: Ctx, _input: NoInput) -> Result<Settings, CoreError> {
    ctx.store.read(settings::get).await?.try_into()
}

pub async fn update(ctx: Ctx, patch: SettingsPatch) -> Result<Settings, CoreError> {
    let limits_casey = [
        ("\"Submit on autopilot\"", patch.autopilot_apply),
        ("stops_before_submit", patch.stops_before_submit),
    ];
    for (name, asked) in limits_casey {
        if asked.is_some() && matches!(ctx.caller, Caller::Agent(_)) {
            let detail = format!("only the user turns {name} on or off");
            return Err(CoreError::new(ErrorCode::OnlyTheUser, detail));
        }
    }
    let operations = patch.operations_retention_days;
    let logs = patch.log_retention_days;
    offered(
        "operations_retention_days",
        operations,
        OPERATIONS_RETENTION,
    )?;
    offered("log_retention_days", logs, LOG_RETENTION)?;
    offered("scoring_cap", patch.scoring_cap, SCORING_CAPS)?;
    let min_score = patch.autopilot_min_score;
    offered("autopilot_min_score", min_score, MINIMUM_SCORES)?;
    for limit in [patch.spend_limit_month_usd, patch.spend_limit_day_usd] {
        if let Some(Some(limit)) = limit
            && !(0.0..=HIGHEST_LIMIT).contains(&limit)
        {
            let detail = format!("a spend limit is from 0 to {HIGHEST_LIMIT} dollars, not {limit}");
            return Err(CoreError::new(ErrorCode::InvalidInput, detail));
        }
    }
    let index = match &patch.country {
        Some(country) => {
            countries::find(country)?;
            Some(places::index().await?)
        }
        None => None,
    };
    let now_ms = ctx.clock.now();
    let row = ctx.runner.moving(move |db| {
        let old = settings::get(db)?;
        let is_turned = |stops| stops != old.stops_before_submit;
        if patch.stops_before_submit.is_some_and(is_turned) && ops::is_open(db, apply::KIND)? {
            let detail = "stops_before_submit changes only while no form is on its way";
            let refused = CoreError::new(ErrorCode::FormOnItsWay, detail);
            return Ok((Err(refused), Vec::new()));
        }
        let new = Row {
            operations_retention_days: operations.unwrap_or(old.operations_retention_days),
            log_retention_days: logs.unwrap_or(old.log_retention_days),
            language: patch
                .language
                .map_or(old.language, |language| language.to_string()),
            theme: patch.theme.map_or(old.theme, |theme| theme.to_string()),
            country: patch.country.or(old.country),
            scoring_cap: patch.scoring_cap.unwrap_or(old.scoring_cap),
            spend_limit_month_usd: patch
                .spend_limit_month_usd
                .unwrap_or(old.spend_limit_month_usd),
            spend_limit_day_usd: patch.spend_limit_day_usd.unwrap_or(old.spend_limit_day_usd),
            extra_usage_allowed: patch.extra_usage_allowed.unwrap_or(old.extra_usage_allowed),
            autopilot_apply: patch.autopilot_apply.unwrap_or(old.autopilot_apply),
            autopilot_min_score: min_score.unwrap_or(old.autopilot_min_score),
            stops_before_submit: patch.stops_before_submit.unwrap_or(old.stops_before_submit),
        };
        settings::set(db, &new)?;
        let checked = index.map_or(Ok(()), |index| search::check(db, index));
        let sets_a_limit =
            patch.spend_limit_month_usd.is_some() || patch.spend_limit_day_usd.is_some();
        let mut freed = match sets_a_limit {
            true => holds::clear_all(db, None, now_ms)?,
            false => Vec::new(),
        };
        match patch.extra_usage_allowed {
            Some(true) => {
                for hold in holds::open(db)? {
                    if hold.reason == Reason::ExtraUsageOff {
                        freed.extend(holds::clear(db, &hold.id, now_ms)?);
                    }
                }
            }
            Some(false) => forbid_extra(db, now_ms)?,
            None => {}
        }
        Ok((checked.map(|()| new), freed))
    });
    let row = row.await??;
    match patch.autopilot_apply {
        Some(true) => ctx.schedule.autopilot_on.notify_one(),
        Some(false) => autopilot::stop(&ctx).await?,
        None => {}
    }
    if let Err(error) = ctx.events.send(Event::SettingsChanged) {
        eprintln!("no window heard that a setting changed: {error}");
    }
    row.try_into()
}

fn offered<T: PartialEq + Serialize, const N: usize>(
    field: &str,
    asked: Option<T>,
    windows: [T; N],
) -> Result<(), CoreError> {
    match asked {
        Some(asked) if !windows.contains(&asked) => Err(CoreError::new(
            ErrorCode::InvalidInput,
            format!(
                "{field} must be one of {}, not {}",
                json!(&windows[..]),
                json!(asked)
            ),
        )),
        _ => Ok(()),
    }
}

pub(crate) fn named<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    field: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(field).map(Some)
}

#[cfg(feature = "schema")]
fn operations_retention(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "enum": OPERATIONS_RETENTION })
}

#[cfg(feature = "schema")]
fn log_retention(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "enum": LOG_RETENTION })
}

#[cfg(feature = "schema")]
fn scoring_caps(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "enum": SCORING_CAPS })
}

#[cfg(feature = "schema")]
fn minimum_scores(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "enum": MINIMUM_SCORES })
}

#[cfg(feature = "schema")]
pub(crate) fn limit(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": ["number", "null"] })
}
