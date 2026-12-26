use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::client::Command;
use crate::commands::dom::BackendNodeId;
use crate::commands::runtime::FrameId;

/// Asks for what a screen reader reads in 1 frame.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetFullAxTree {
    pub frame_id: FrameId,
}

/// The answer to [`GetFullAxTree`].
#[derive(Debug, PartialEq, Deserialize)]
pub struct AxNodes {
    pub nodes: Vec<AxNode>,
}

/// 1 thing a screen reader reads.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AxNode {
    pub node_id: String,
    pub ignored: bool,
    pub role: Option<AxValue>,
    pub name: Option<AxValue>,
    pub value: Option<AxValue>,
    pub description: Option<AxValue>,
    #[serde(default)]
    pub properties: Vec<AxProperty>,
    #[serde(default)]
    pub child_ids: Vec<String>,
    #[serde(rename = "backendDOMNodeId")]
    pub backend_node_id: Option<BackendNodeId>,
}

/// A value a screen reader reads.
#[derive(Debug, PartialEq, Deserialize)]
pub struct AxValue {
    #[serde(default)]
    pub value: Value,
}

/// A state of a node, such as `required`.
#[derive(Debug, PartialEq, Deserialize)]
pub struct AxProperty {
    pub name: String,
    pub value: AxValue,
}

impl Command for GetFullAxTree {
    const METHOD: &'static str = "Accessibility.getFullAXTree";
    type Reply = AxNodes;
}
