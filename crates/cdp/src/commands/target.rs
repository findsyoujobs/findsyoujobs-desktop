use serde::{Deserialize, Serialize};

use crate::client::{Command, EventKind, SessionId};
use crate::commands::browser::Done;
use crate::commands::runtime::FrameId;

/// A tab, an iframe from another site, a worker, or another thing Chrome runs.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TargetId(pub String);

impl TargetId {
    /// The tab's main frame. Chrome gives it the id of its target.
    pub fn main_frame(&self) -> FrameId {
        FrameId(self.0.clone())
    }
}

/// A cookie jar and its tabs, apart from the profile's own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserContextId(pub String);

/// What Chrome says about a target.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetInfo {
    pub target_id: TargetId,
    /// `page`, `iframe`, `worker` or another kind.
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    /// The tab that opened this one.
    pub opener_id: Option<TargetId>,
}

/// Turns [`TargetCreated`] and [`TargetDestroyed`] on for every target.
#[derive(Serialize)]
pub struct SetDiscoverTargets {
    pub discover: bool,
}

impl Command for SetDiscoverTargets {
    const METHOD: &'static str = "Target.setDiscoverTargets";
    type Reply = Done;
}

/// Opens a tab in the background, in a window of its own. On Linux, a tab behind another in the same
/// window draws 1 frame a second from its first press on, and each move of the mouse waits for a frame.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTarget {
    url: String,
    background: bool,
    new_window: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    browser_context_id: Option<BrowserContextId>,
}

impl CreateTarget {
    /// A tab in `context`, or in the profile's own context when that is `None`.
    pub fn new(url: impl Into<String>, context: Option<BrowserContextId>) -> Self {
        Self {
            url: url.into(),
            background: true,
            new_window: true,
            browser_context_id: context,
        }
    }
}

/// The answer to [`CreateTarget`].
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedTarget {
    pub target_id: TargetId,
}

impl Command for CreateTarget {
    const METHOD: &'static str = "Target.createTarget";
    type Reply = CreatedTarget;
}

/// Opens a session on a target. Its calls and events share the 1 pipe.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachToTarget {
    target_id: TargetId,
    flatten: bool,
}

impl AttachToTarget {
    pub fn new(target_id: TargetId) -> Self {
        Self {
            target_id,
            flatten: true,
        }
    }
}

/// The answer to [`AttachToTarget`].
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedSession {
    pub session_id: SessionId,
}

impl Command for AttachToTarget {
    const METHOD: &'static str = "Target.attachToTarget";
    type Reply = OpenedSession;
}

/// Opens a session on each iframe from another site and each worker of the target it is sent to.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetAutoAttach {
    auto_attach: bool,
    wait_for_debugger_on_start: bool,
    flatten: bool,
}

impl SetAutoAttach {
    /// With `wait_for_debugger_on_start`, each new target waits for `Runtime.runIfWaitingForDebugger`.
    pub fn new(wait_for_debugger_on_start: bool) -> Self {
        Self {
            auto_attach: true,
            wait_for_debugger_on_start,
            flatten: true,
        }
    }
}

impl Command for SetAutoAttach {
    const METHOD: &'static str = "Target.setAutoAttach";
    type Reply = Done;
}

/// Closes a tab. Chrome answers before the tab is gone, and [`TargetDestroyed`] says when it is.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloseTarget {
    pub target_id: TargetId,
}

impl Command for CloseTarget {
    const METHOD: &'static str = "Target.closeTarget";
    type Reply = Done;
}

/// Makes an empty browser context.
#[derive(Serialize)]
pub struct CreateBrowserContext {}

/// The answer to [`CreateBrowserContext`].
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedBrowserContext {
    pub browser_context_id: BrowserContextId,
}

impl Command for CreateBrowserContext {
    const METHOD: &'static str = "Target.createBrowserContext";
    type Reply = CreatedBrowserContext;
}

/// Closes a browser context and every tab in it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisposeBrowserContext {
    pub browser_context_id: BrowserContextId,
}

impl Command for DisposeBrowserContext {
    const METHOD: &'static str = "Target.disposeBrowserContext";
    type Reply = Done;
}

/// A target appeared.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetCreated {
    pub target_info: TargetInfo,
}

impl EventKind for TargetCreated {
    const METHOD: &'static str = "Target.targetCreated";
}

/// A target is gone.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetDestroyed {
    pub target_id: TargetId,
}

impl EventKind for TargetDestroyed {
    const METHOD: &'static str = "Target.targetDestroyed";
}

/// A session opened, by [`AttachToTarget`] or by [`SetAutoAttach`].
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachedToTarget {
    pub session_id: SessionId,
    pub target_info: TargetInfo,
}

impl EventKind for AttachedToTarget {
    const METHOD: &'static str = "Target.attachedToTarget";
}

/// A session ended.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetachedFromTarget {
    pub session_id: SessionId,
}

impl EventKind for DetachedFromTarget {
    const METHOD: &'static str = "Target.detachedFromTarget";
}
