use std::fmt;

use findsyoujobs_store::settings::{self, Settings as Row};
#[cfg(feature = "schema")]
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::value::Error as UnknownWord;
use serde::de::{DeserializeOwned, IntoDeserializer};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::app::NoInput;
use crate::countries;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

type Days = Option<u16>;

const OPERATIONS_RETENTION: [Days; 4] = [Some(30), Some(90), Some(365), None];
const LOG_RETENTION: [Days; 4] = [Some(7), Some(30), Some(90), None];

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
    let operations = patch.operations_retention_days;
    let logs = patch.log_retention_days;
    offered(
        "operations_retention_days",
        operations,
        OPERATIONS_RETENTION,
    )?;
    offered("log_retention_days", logs, LOG_RETENTION)?;
    if let Some(country) = &patch.country {
        countries::find(country)?;
    }
    let row = ctx.store.write(move |db| {
        let old = settings::get(db)?;
        let new = Row {
            operations_retention_days: operations.unwrap_or(old.operations_retention_days),
            log_retention_days: logs.unwrap_or(old.log_retention_days),
            language: patch
                .language
                .map_or(old.language, |language| language.to_string()),
            theme: patch.theme.map_or(old.theme, |theme| theme.to_string()),
            country: patch.country.or(old.country),
        };
        settings::set(db, &new)?;
        Ok(new)
    });
    row.await?.try_into()
}

fn offered(field: &str, asked: Option<Days>, windows: [Days; 4]) -> Result<(), CoreError> {
    match asked {
        Some(days) if !windows.contains(&days) => Err(CoreError::new(
            ErrorCode::InvalidInput,
            format!(
                "{field} must be one of {}, not {}",
                json!(windows),
                json!(days)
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
