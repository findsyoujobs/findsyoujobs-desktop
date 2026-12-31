use serde::{Deserialize, Serialize};

use crate::client::{Command, EventKind};
use crate::commands::browser::Done;

/// Pauses every request before it leaves, and turns [`RequestPaused`] on. A call to the browser itself
/// reaches the requests of every tab, frame and worker.
#[derive(Serialize)]
pub struct Enable {}

impl Command for Enable {
    const METHOD: &'static str = "Fetch.enable";
    type Reply = Done;
}

/// Pauses no request any more.
#[derive(Serialize)]
pub struct Disable {}

impl Command for Disable {
    const METHOD: &'static str = "Fetch.disable";
    type Reply = Done;
}

/// A request that waits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestId(pub String);

/// A request waits until [`ContinueRequest`] or [`FailRequest`] names it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestPaused {
    pub request_id: RequestId,
    pub request: Request,
    /// `Document` for the page of a tab or a frame.
    pub resource_type: String,
}

impl EventKind for RequestPaused {
    const METHOD: &'static str = "Fetch.requestPaused";
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub url: String,
    pub method: String,
    #[serde(default)]
    pub has_post_data: bool,
    /// The parts of the body, or none when Chrome does not tell them.
    #[serde(default)]
    pub post_data_entries: Vec<PostDataEntry>,
}

/// 1 part of a body.
#[derive(Debug, Deserialize)]
pub struct PostDataEntry {
    /// In base64. A file has none.
    pub bytes: Option<String>,
}

/// Lets a request go on as it is.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContinueRequest {
    pub request_id: RequestId,
}

impl Command for ContinueRequest {
    const METHOD: &'static str = "Fetch.continueRequest";
    type Reply = Done;
}

/// Ends a request that never left the computer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FailRequest {
    request_id: RequestId,
    error_reason: &'static str,
}

impl FailRequest {
    /// The page sees what it sees when an extension blocks a request.
    pub fn blocked(request_id: RequestId) -> Self {
        Self {
            request_id,
            error_reason: "BlockedByClient",
        }
    }
}

impl Command for FailRequest {
    const METHOD: &'static str = "Fetch.failRequest";
    type Reply = Done;
}
