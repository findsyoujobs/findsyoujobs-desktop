use serde::Serialize;

/// The Tauri event that carries every core event to the window.
pub const CORE_EVENT: &str = "core-event";

/// A message from the core to the UI, tagged by `type`. Step 2 adds the first, `operation.progress`.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type")]
pub enum Event {}
