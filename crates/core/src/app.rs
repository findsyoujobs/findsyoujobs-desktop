use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::identity;

/// The input of an action that takes none: `{}`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoInput {}

/// How the running binary was built.
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Build {
    Release,
    Debug,
}

/// The output of `app.info`.
#[derive(Serialize, JsonSchema)]
pub struct AppInfo {
    pub version: &'static str,
    pub data_dir: PathBuf,
    pub os: &'static str,
    pub arch: &'static str,
    pub build: Build,
}

/// The output of `app.ready`.
#[derive(Serialize, JsonSchema)]
pub struct Ready {
    pub first_frame_epoch_ms: u128,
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

pub async fn ready(ctx: Ctx, _input: NoInput) -> Result<Ready, CoreError> {
    let first_frame_epoch_ms = match ctx.first_frame.get() {
        Some(stamp) => *stamp,
        None => {
            let now = epoch_ms(SystemTime::now())?;
            *ctx.first_frame.get_or_init(|| now)
        }
    };
    Ok(Ready {
        first_frame_epoch_ms,
    })
}

fn epoch_ms(time: SystemTime) -> Result<u128, CoreError> {
    time.duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis())
        .map_err(|error| CoreError::new(ErrorCode::BadClock, error.to_string()))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::epoch_ms;
    use crate::error::ErrorCode;

    #[test]
    fn a_clock_before_1970_is_a_bad_clock() {
        assert_eq!(
            epoch_ms(UNIX_EPOCH - Duration::from_millis(1)).map_err(|error| error.code),
            Err(ErrorCode::BadClock)
        );
    }

    #[test]
    fn a_clock_after_1970_counts_milliseconds() {
        assert_eq!(
            epoch_ms(UNIX_EPOCH + Duration::from_millis(1_766_448_000_123)),
            Ok(1_766_448_000_123)
        );
    }
}
