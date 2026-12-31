use std::collections::HashMap;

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

/// A request that waits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestId(pub String);

/// A request waits until [`ContinueRequest`] or [`FailRequest`] names it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestPaused {
    pub request_id: RequestId,
    pub request: Request,
    /// What asks for it, such as `Document` for a page or a frame, or `Ping` for a beacon.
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
    pub headers: HashMap<String, String>,
    /// Whether it has a body. An empty body counts as none.
    #[serde(default)]
    pub has_post_data: bool,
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
    /// A page that asked to go elsewhere stays as it is.
    pub fn aborted(request_id: RequestId) -> Self {
        Self {
            request_id,
            error_reason: "Aborted",
        }
    }
}

impl Command for FailRequest {
    const METHOD: &'static str = "Fetch.failRequest";
    type Reply = Done;
}
