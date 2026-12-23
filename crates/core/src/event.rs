use serde::Serialize;

/// A message from the core to the UI, tagged by `type`. Step 2 adds the first, `operation.progress`.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type")]
pub enum Event {}
