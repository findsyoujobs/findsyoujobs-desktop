use serde::{Deserialize, Serialize};

use crate::client::{Command, EventKind};
use crate::commands::runtime::FrameId;
use crate::commands::target::BrowserContextId;

/// Asks Chrome for its version and its user agent.
#[derive(Serialize)]
pub struct GetVersion {}

/// What Chrome says it is.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    /// `Chrome/` and the full version.
    pub product: String,
    pub user_agent: String,
}

impl Command for GetVersion {
    const METHOD: &'static str = "Browser.getVersion";
    type Reply = Version;
}

/// Asks Chrome to exit. Chrome answers first, and the pipe closes later.
#[derive(Serialize)]
pub struct Close {}

/// The answer of a method that returns nothing the app reads.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct Done {}

impl Command for Close {
    const METHOD: &'static str = "Browser.close";
    type Reply = Done;
}

/// Refuses every download of a browser context, and turns [`DownloadWillBegin`] on.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetDownloadBehavior {
    behavior: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    browser_context_id: Option<BrowserContextId>,
    events_enabled: bool,
}

impl SetDownloadBehavior {
    /// For the tabs of `context`, or of the profile's own context when that is `None`.
    pub fn refuse(context: Option<BrowserContextId>) -> Self {
        Self {
            behavior: "deny",
            browser_context_id: context,
            events_enabled: true,
        }
    }
}

impl Command for SetDownloadBehavior {
    const METHOD: &'static str = "Browser.setDownloadBehavior";
    type Reply = Done;
}

/// A page started a download.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadWillBegin {
    pub frame_id: FrameId,
    pub url: String,
    pub suggested_filename: String,
}

impl EventKind for DownloadWillBegin {
    const METHOD: &'static str = "Browser.downloadWillBegin";
}
