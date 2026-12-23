use findsyoujobs_store::settings::{self, Settings as Row};
#[cfg(feature = "schema")]
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::json;

use crate::app::NoInput;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

type Days = Option<u16>;

const OPERATIONS_RETENTION: [Days; 4] = [Some(30), Some(90), Some(365), None];
const LOG_RETENTION: [Days; 4] = [Some(7), Some(30), Some(90), None];

/// The output of `settings.get` and `settings.update`. `null` keeps things for good.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Settings {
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

impl From<Row> for Settings {
    fn from(row: Row) -> Self {
        Self {
            operations_retention_days: row.operations_retention_days,
            log_retention_days: row.log_retention_days,
        }
    }
}

pub async fn get(ctx: Ctx, _input: NoInput) -> Result<Settings, CoreError> {
    Ok(ctx.store.read(settings::get).await?.into())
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
    let row = ctx.store.write(move |db| {
        let old = settings::get(db)?;
        let new = Row {
            operations_retention_days: operations.unwrap_or(old.operations_retention_days),
            log_retention_days: logs.unwrap_or(old.log_retention_days),
        };
        settings::set(db, new)?;
        Ok(new)
    });
    Ok(row.await?.into())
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

fn named<'de, D: Deserializer<'de>>(field: D) -> Result<Option<Days>, D::Error> {
    Days::deserialize(field).map(Some)
}

#[cfg(feature = "schema")]
fn operations_retention(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "enum": OPERATIONS_RETENTION })
}

#[cfg(feature = "schema")]
fn log_retention(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "enum": LOG_RETENTION })
}
