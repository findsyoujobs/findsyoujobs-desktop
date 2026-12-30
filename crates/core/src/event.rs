use findsyoujobs_store::ops::State;
use serde::Serialize;

use crate::error::ErrorCode;
use crate::runner::OperationId;

/// The Tauri event that carries every core event to the window.
pub const CORE_EVENT: &str = "core-event";

/// A message from the core to the UI, tagged by `type`.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type")]
pub enum Event {
    /// An operation is in a new state, or its run reports how far it is, from 0 to 1.
    #[serde(rename = "operation.changed")]
    OperationChanged {
        id: OperationId,
        kind: String,
        state: State,
        progress: Option<f32>,
        progress_note: Option<String>,
        error_code: Option<ErrorCode>,
    },
    /// A live page came, went or moved to another address. `browser.pages` names those that are left.
    #[serde(rename = "browser.pages_changed")]
    PagesChanged,
}
