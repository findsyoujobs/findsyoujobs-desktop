use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::dispatch::Ctx;
use crate::error::CoreError;
use crate::identity;

/// The input of an action that takes none: `{}`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NoInput {}

/// The output of an action that returns nothing: `{}`.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NoOutput {}

/// How the running binary was built.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Build {
    Release,
    Debug,
}

/// The output of `app.info`.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct AppInfo {
    pub version: &'static str,
    pub data_dir: PathBuf,
    pub os: &'static str,
    pub arch: &'static str,
    pub build: Build,
}

pub async fn info(ctx: Ctx, _input: NoInput) -> Result<AppInfo, CoreError> {
    Ok(AppInfo {
        version: identity().version,
        data_dir: ctx.data_dir,
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        build: if cfg!(debug_assertions) {
            Build::Debug
        } else {
            Build::Release
        },
    })
}

/// Lets the schedule begin, so no scan starts before the window drew.
pub async fn ready(ctx: Ctx, _input: NoInput) -> Result<NoOutput, CoreError> {
    ctx.schedule.shown.notify_one();
    Ok(NoOutput {})
}
