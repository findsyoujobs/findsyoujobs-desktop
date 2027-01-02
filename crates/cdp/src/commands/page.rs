use serde::{Deserialize, Serialize};

use crate::client::{Command, EventKind};
use crate::commands::browser::Done;
use crate::commands::runtime::FrameId;

/// 1 document of a frame. Each navigation to a new document gets a new one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoaderId(pub String);

/// Turns the page's events on.
#[derive(Serialize)]
pub struct Enable {}

impl Command for Enable {
    const METHOD: &'static str = "Page.enable";
    type Reply = Done;
}

/// Runs `source` in every document of the session, before the document's own scripts.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddScriptToEvaluateOnNewDocument {
    pub source: &'static str,
    /// In the document that is there now, too.
    pub run_immediately: bool,
}

impl Command for AddScriptToEvaluateOnNewDocument {
    const METHOD: &'static str = "Page.addScriptToEvaluateOnNewDocument";
    type Reply = Done;
}

/// Turns [`LifecycleEvent`] on.
#[derive(Serialize)]
pub struct SetLifecycleEventsEnabled {
    pub enabled: bool,
}

impl Command for SetLifecycleEventsEnabled {
    const METHOD: &'static str = "Page.setLifecycleEventsEnabled";
    type Reply = Done;
}

/// Loads a URL. Chrome answers once the new document arrives or the load fails.
#[derive(Serialize)]
pub struct Navigate {
    pub url: String,
}

/// The answer to [`Navigate`].
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Navigated {
    /// `None` when the URL only moved inside the document that is open.
    pub loader_id: Option<LoaderId>,
    /// Chrome's name for the failure, such as `net::ERR_NAME_NOT_RESOLVED`.
    pub error_text: Option<String>,
    #[serde(default)]
    pub is_download: bool,
}

impl Command for Navigate {
    const METHOD: &'static str = "Page.navigate";
    type Reply = Navigated;
}

/// Gives up the loads that still run.
#[derive(Serialize)]
pub struct StopLoading {}

impl Command for StopLoading {
    const METHOD: &'static str = "Page.stopLoading";
    type Reply = Done;
}

/// Asks for the page's frames, without those that live in a session of their own.
#[derive(Serialize)]
pub struct GetFrameTree {}

/// The answer to [`GetFrameTree`].
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameTreeReply {
    pub frame_tree: FrameTree,
}

/// A frame and those inside it.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameTree {
    pub frame: Frame,
    #[serde(default)]
    pub child_frames: Vec<FrameTree>,
}

/// What Chrome says about a frame.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub id: FrameId,
    pub parent_id: Option<FrameId>,
    pub loader_id: LoaderId,
    pub url: String,
}

impl Command for GetFrameTree {
    const METHOD: &'static str = "Page.getFrameTree";
    type Reply = FrameTreeReply;
}

/// Replaces a document's HTML.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetDocumentContent {
    pub frame_id: FrameId,
    pub html: String,
}

impl Command for SetDocumentContent {
    const METHOD: &'static str = "Page.setDocumentContent";
    type Reply = Done;
}

/// Prints the page to a PDF. Every length is in inches.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintToPdf {
    pub paper_width: f64,
    pub paper_height: f64,
    pub margin_top: f64,
    pub margin_bottom: f64,
    pub margin_left: f64,
    pub margin_right: f64,
    pub print_background: bool,
}

/// A file Chrome sent, in base64.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct Base64File {
    pub data: String,
}

impl Command for PrintToPdf {
    const METHOD: &'static str = "Page.printToPDF";
    type Reply = Base64File;
}

/// Takes a PNG of what the page shows, or of a part of it that may reach beyond the view.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureScreenshot {
    #[serde(skip_serializing_if = "Option::is_none")]
    clip: Option<Clip>,
    capture_beyond_viewport: bool,
}

#[derive(Serialize)]
struct Clip {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    scale: f64,
}

impl CaptureScreenshot {
    /// The page from its top left corner, at this size.
    pub fn beyond_view(width: f64, height: f64) -> Self {
        Self {
            clip: Some(Clip {
                x: 0.0,
                y: 0.0,
                width,
                height,
                scale: 1.0,
            }),
            capture_beyond_viewport: true,
        }
    }
}

impl Command for CaptureScreenshot {
    const METHOD: &'static str = "Page.captureScreenshot";
    type Reply = Base64File;
}

/// Starts to send a picture of the page at each change, as a [`ScreencastFrame`].
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartScreencast {
    format: &'static str,
    quality: u8,
    max_width: u32,
    max_height: u32,
}

impl StartScreencast {
    /// JPEGs no larger than this, 1 for each frame Chrome draws. With `everyNthFrame` 2, a still page
    /// sends none, and so does every other change of a page that changes once.
    pub fn new(max_width: u32, max_height: u32) -> Self {
        Self {
            format: "jpeg",
            quality: 70,
            max_width,
            max_height,
        }
    }
}

impl Command for StartScreencast {
    const METHOD: &'static str = "Page.startScreencast";
    type Reply = Done;
}

/// Asks for the picture after the one that `session_id` names.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreencastFrameAck {
    pub session_id: i64,
}

impl Command for ScreencastFrameAck {
    const METHOD: &'static str = "Page.screencastFrameAck";
    type Reply = Done;
}

/// Ends what [`StartScreencast`] started.
#[derive(Serialize)]
pub struct StopScreencast {}

impl Command for StopScreencast {
    const METHOD: &'static str = "Page.stopScreencast";
    type Reply = Done;
}

/// A picture of the page, in base64.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreencastFrame {
    pub data: String,
    /// The picture's own number, for its [`ScreencastFrameAck`].
    pub session_id: i64,
    pub metadata: ScreencastFrameMetadata,
}

/// The view that a [`ScreencastFrame`] shows.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreencastFrameMetadata {
    pub device_height: f64,
}

impl EventKind for ScreencastFrame {
    const METHOD: &'static str = "Page.screencastFrame";
}

/// Answers the dialog that is open.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HandleJavaScriptDialog {
    pub accept: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_text: Option<String>,
}

impl Command for HandleJavaScriptDialog {
    const METHOD: &'static str = "Page.handleJavaScriptDialog";
    type Reply = Done;
}

/// Keeps Chrome from opening the operating system's file dialog when a page asks for a file.
#[derive(Serialize)]
pub struct SetInterceptFileChooserDialog {
    pub enabled: bool,
}

impl Command for SetInterceptFileChooserDialog {
    const METHOD: &'static str = "Page.setInterceptFileChooserDialog";
    type Reply = Done;
}

/// Ends the page's renderer.
#[derive(Serialize)]
pub struct Crash {}

impl Command for Crash {
    const METHOD: &'static str = "Page.crash";
    type Reply = Done;
}

/// A frame shows a new document.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct FrameNavigated {
    pub frame: Frame,
}

impl EventKind for FrameNavigated {
    const METHOD: &'static str = "Page.frameNavigated";
}

/// A frame changed its address and kept its document, as a script or a `#` link does.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NavigatedWithinDocument {
    pub frame_id: FrameId,
    pub url: String,
}

impl EventKind for NavigatedWithinDocument {
    const METHOD: &'static str = "Page.navigatedWithinDocument";
}

/// A frame asked for a new document, or asked for one to open elsewhere. From then until the new
/// document comes, Chrome answers no read of the old one.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameRequestedNavigation {
    pub frame_id: FrameId,
    pub disposition: Disposition,
}

/// Where a new document goes.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Disposition {
    CurrentTab,
    #[serde(other)]
    Elsewhere,
}

impl EventKind for FrameRequestedNavigation {
    const METHOD: &'static str = "Page.frameRequestedNavigation";
}

/// A frame left the session: the page removed it, or it moved to a session of its own.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameDetached {
    pub frame_id: FrameId,
}

impl EventKind for FrameDetached {
    const METHOD: &'static str = "Page.frameDetached";
}

/// A document reached a step of its load, such as `load`.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LifecycleEvent {
    pub frame_id: FrameId,
    pub loader_id: LoaderId,
    pub name: String,
}

impl EventKind for LifecycleEvent {
    const METHOD: &'static str = "Page.lifecycleEvent";
}

/// The page asked for a new window or tab, by a link, a script or a form.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct WindowOpen {
    pub url: String,
}

impl EventKind for WindowOpen {
    const METHOD: &'static str = "Page.windowOpen";
}

/// The kinds of dialog a page can open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DialogKind {
    Alert,
    Confirm,
    Prompt,
    Beforeunload,
}

/// The page opened a dialog, and waits for its answer.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct JavaScriptDialogOpening {
    pub message: String,
    #[serde(rename = "type")]
    pub kind: DialogKind,
}

impl EventKind for JavaScriptDialogOpening {
    const METHOD: &'static str = "Page.javascriptDialogOpening";
}
