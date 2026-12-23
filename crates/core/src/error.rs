use std::fmt;

use serde::Serialize;

/// Why an action failed. The UI shows the translation of `error.<code>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    UnknownAction,
    InvalidInput,
    InvalidOutput,
    BadClock,
    ActionPanicked,
}

/// A failure that crosses to the UI. `detail` is for the log, never for a screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CoreError {
    pub code: ErrorCode,
    pub detail: String,
}

const DETAIL_LIMIT: usize = 200;

impl CoreError {
    /// Keeps the first 200 characters of a longer detail, so a detail never echoes a long name whole.
    pub fn new(code: ErrorCode, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        let detail = match detail.char_indices().nth(DETAIL_LIMIT) {
            Some((end, _)) => format!(
                "{}... (cut from {} characters)",
                &detail[..end],
                detail.chars().count()
            ),
            None => detail,
        };
        Self { code, detail }
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: {}", self.code, self.detail)
    }
}

impl std::error::Error for CoreError {}
