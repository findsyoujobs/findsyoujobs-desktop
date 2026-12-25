use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::client::Command;
use crate::commands::browser::Done;
use crate::commands::runtime::{ExecutionContextId, FrameId, RemoteObjectId};

/// A node for as long as it lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BackendNodeId(pub i64);

/// Asks what a node is.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DescribeNode {
    pub object_id: RemoteObjectId,
}

/// The answer to [`DescribeNode`].
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct DescribedNode {
    pub node: NodeDescription,
}

/// The id a node keeps for as long as it lives.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeDescription {
    pub backend_node_id: BackendNodeId,
}

impl Command for DescribeNode {
    const METHOD: &'static str = "DOM.describeNode";
    type Reply = DescribedNode;
}

/// Makes a node an object of an isolated world.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolveNode {
    pub backend_node_id: BackendNodeId,
    pub execution_context_id: ExecutionContextId,
}

/// The answer to [`ResolveNode`].
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct ResolvedNode {
    pub object: NodeObject,
}

/// A node as an object. It has no id when its document has left the page.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeObject {
    pub object_id: Option<RemoteObjectId>,
}

impl Command for ResolveNode {
    const METHOD: &'static str = "DOM.resolveNode";
    type Reply = ResolvedNode;
}

/// Asks where a node is drawn.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetBoxModel {
    pub backend_node_id: BackendNodeId,
}

/// The answer to [`GetBoxModel`].
#[derive(Debug, PartialEq, Deserialize)]
pub struct BoxModelReply {
    pub model: BoxModel,
}

/// The corners of a node's content box, from the top left, clockwise: x, then y.
#[derive(Debug, PartialEq, Deserialize)]
pub struct BoxModel {
    pub content: [f64; 8],
}

impl Command for GetBoxModel {
    const METHOD: &'static str = "DOM.getBoxModel";
    type Reply = BoxModelReply;
}

/// Asks for the iframe element that holds a frame. The session is the one the element lives in.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetFrameOwner {
    pub frame_id: FrameId,
}

impl Command for GetFrameOwner {
    const METHOD: &'static str = "DOM.getFrameOwner";
    type Reply = NodeDescription;
}

/// Puts files in a file input.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetFileInputFiles {
    pub files: Vec<PathBuf>,
    pub backend_node_id: BackendNodeId,
}

impl Command for SetFileInputFiles {
    const METHOD: &'static str = "DOM.setFileInputFiles";
    type Reply = Done;
}

/// Gives a node the keyboard.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Focus {
    pub backend_node_id: BackendNodeId,
}

impl Command for Focus {
    const METHOD: &'static str = "DOM.focus";
    type Reply = Done;
}
