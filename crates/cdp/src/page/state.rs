use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::watch;

use super::Driver;
use super::traffic::Traffic;
use crate::client::{Client, Event, SessionId};
use crate::commands::browser::DownloadWillBegin;
use crate::commands::network::{
    self, LoadingFailed, LoadingFinished, RequestWillBeSent, ResponseReceived,
};
use crate::commands::page::{
    AddScriptToEvaluateOnNewDocument, DialogKind, Disposition, Enable, Frame, FrameDetached,
    FrameNavigated, FrameRequestedNavigation, FrameTree, GetFrameTree, HandleJavaScriptDialog,
    JavaScriptDialogOpening, LifecycleEvent, LoaderId, NavigatedWithinDocument,
    SetInterceptFileChooserDialog, SetLifecycleEventsEnabled,
};
use crate::commands::runtime::{FrameId, RunIfWaitingForDebugger};
use crate::commands::target::{
    AttachedToTarget, DetachedFromTarget, SetAutoAttach, TargetCreated, TargetDestroyed, TargetId,
};
use crate::error::CdpError;

/// 1 document of the page: its own, or that of an iframe at any depth.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Document {
    pub session: SessionId,
    pub frame: FrameId,
    pub parent: Option<FrameId>,
    pub loader: LoaderId,
}

/// A dialog the page opened, and how the app answered it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dialog {
    pub kind: DialogKind,
    pub message: String,
    pub accepted: bool,
}

/// The answer to the next dialog that says `message`. Without one, the app accepts an alert and
/// dismisses every other dialog, because accepting it can be a submit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogAnswer {
    pub message: String,
    pub accept: bool,
    pub prompt_text: Option<String>,
}

/// What Chrome has said about the page so far.
#[derive(Default)]
pub(super) struct PageState {
    pub documents: Vec<Document>,
    parents: HashMap<SessionId, SessionId>,
    /// Where the page's own document stands now.
    pub url: String,
    /// The page's own documents, the newest last.
    pub arrived: Vec<LoaderId>,
    pub loaded: bool,
    /// The documents, of any frame, that asked the network for nothing for 500 ms.
    pub quiet: Vec<LoaderId>,
    pub traffic: Traffic,
    /// The page's workers of any kind, which send requests of their own.
    pub workers: Vec<SessionId>,
    /// The app hears the requests of the page, so it hears those of each new worker too.
    pub hears: bool,
    /// The frames that asked for a new document of their own, the newest last.
    pub asked: Vec<FrameId>,
    /// The app itself leaves the document, so a `beforeunload` dialog is accepted.
    pub leaving: bool,
    pub driver: Driver,
    /// The candidate pressed the mouse or a key on the page.
    pub has_candidates_press: bool,
    pub expected: Option<DialogAnswer>,
    pub dialogs: Vec<Dialog>,
    pub downloads: Vec<String>,
    /// The tabs the page opened that the app has not taken yet, the oldest first.
    pub opened: VecDeque<TargetId>,
    pub ended: Option<CdpError>,
    pub destroyed: bool,
}

/// Chrome's `worker`, `shared_worker` and `service_worker`.
const WORKER: &str = "worker";

enum Answer {
    None,
    Attached(SessionId, String),
    Dialog(SessionId, HandleJavaScriptDialog),
}

pub(super) struct Listener {
    pub client: Client,
    pub target: TargetId,
    pub session: SessionId,
    pub state: Arc<watch::Sender<PageState>>,
}

impl Listener {
    pub(super) async fn listen(self: Arc<Self>, mut events: Receiver<Event>) {
        loop {
            let event = match events.recv().await {
                Ok(event) => event,
                Err(RecvError::Lagged(missed)) => {
                    return self.end(CdpError::EventsLost { missed });
                }
                Err(RecvError::Closed) => {
                    let ended = self.client.events().err();
                    return self.end(ended.unwrap_or(CdpError::TargetDestroyed));
                }
            };
            let mut heard = Ok(Answer::None);
            self.state.send_if_modified(|state| {
                let last = state.traffic.last;
                heard = self.hear(state, &event);
                !matches!(heard, Ok(Answer::None))
                    || state.is_news(&event)
                    || state.traffic.last != last
            });
            match heard {
                Ok(Answer::None) => {}
                Ok(Answer::Attached(session, kind)) => {
                    tokio::spawn(self.clone().prepare_child(session, kind));
                }
                Ok(Answer::Dialog(session, answer)) => {
                    tokio::spawn(self.clone().answer(session, answer));
                }
                Err(error) => self.end(error),
            }
            if self.state.borrow().destroyed {
                return;
            }
        }
    }

    fn end(&self, error: CdpError) {
        self.state.send_modify(|state| state.end(error));
    }

    fn hear(&self, state: &mut PageState, event: &Event) -> Result<Answer, CdpError> {
        if let Some(TargetCreated { target_info: new }) = event.parse()? {
            if new.kind == "page" && new.opener_id.as_ref() == Some(&self.target) {
                state.opened.push_back(new.target_id);
                state.traffic.tabs += 1;
            }
            return Ok(Answer::None);
        }
        if let Some(destroyed) = event.parse::<TargetDestroyed>()? {
            state.opened.retain(|opened| *opened != destroyed.target_id);
            if destroyed.target_id == self.target {
                state.end(CdpError::TargetDestroyed);
                state.destroyed = true;
            }
            return Ok(Answer::None);
        }
        if let Some(detached) = event.parse::<DetachedFromTarget>()? {
            if detached.session_id == self.session {
                state.end(CdpError::TargetDetached);
            }
            state.forget_session(&detached.session_id);
            return Ok(Answer::None);
        }
        if let Some(download) = event.parse::<DownloadWillBegin>()? {
            if state.documents.iter().any(|d| d.frame == download.frame_id) {
                state.downloads.push(download.url);
            }
            return Ok(Answer::None);
        }
        let Some(session) = &event.session else {
            return Ok(Answer::None);
        };
        if *session != self.session && !state.parents.contains_key(session) {
            return Ok(Answer::None);
        }
        if let Some(attached) = event.parse::<AttachedToTarget>()? {
            let child = attached.session_id;
            state.parents.insert(child.clone(), session.clone());
            let kind = attached.target_info.kind;
            if kind.ends_with(WORKER) {
                state.workers.push(child.clone());
            }
            return Ok(Answer::Attached(child, kind));
        }
        if let Some(FrameNavigated { frame }) = event.parse()? {
            if *session == self.session && frame.id == self.target.main_frame() {
                state.arrived.push(frame.loader_id.clone());
                state.loaded = false;
                state.url.clone_from(&frame.url);
            }
            state.show(session, frame);
        } else if let Some(moved) = event.parse::<NavigatedWithinDocument>()? {
            if moved.frame_id == self.target.main_frame() {
                state.url = moved.url;
            }
        } else if let Some(FrameRequestedNavigation {
            frame_id,
            disposition,
        }) = event.parse()?
        {
            if disposition == Disposition::CurrentTab {
                state.asked.push(frame_id);
            }
        } else if let Some(FrameDetached { frame_id }) = event.parse()? {
            state
                .documents
                .retain(|d| d.session != *session || d.frame != frame_id);
        } else if let Some(LifecycleEvent {
            frame_id,
            loader_id,
            name,
        }) = event.parse()?
        {
            if name == "networkIdle" {
                state.quiet.push(loader_id);
            } else if name == "load"
                && frame_id == self.target.main_frame()
                && state.arrived.last() == Some(&loader_id)
            {
                state.loaded = true;
            }
        } else if let Some(sent) = event.parse::<RequestWillBeSent>()? {
            state.traffic.begin(sent, state.workers.contains(session));
        } else if let Some(answer) = event.parse::<ResponseReceived>()? {
            let (id, status) = (answer.request_id, answer.response.status);
            state.traffic.answer(&id, status);
        } else if let Some(LoadingFinished { request_id }) = event.parse()? {
            state.traffic.finish(&request_id);
        } else if let Some(LoadingFailed { request_id }) = event.parse()? {
            state.traffic.answer(&request_id, 0);
        } else if let Some(opened) = event.parse::<JavaScriptDialogOpening>()? {
            return Ok(Answer::Dialog(session.clone(), state.answer(opened)));
        } else if event.method == "Inspector.targetCrashed" {
            if *session == self.session {
                state.end(CdpError::TargetCrashed);
            } else {
                state.forget_session(&session.clone());
            }
        }
        Ok(Answer::None)
    }

    async fn answer(self: Arc<Self>, session: SessionId, answer: HandleJavaScriptDialog) {
        if let Err(error) = self.client.call(Some(&session), &answer).await {
            eprintln!("a dialog closed before its answer: {error}");
        }
    }

    async fn prepare_child(self: Arc<Self>, session: SessionId, kind: String) {
        let hears = self.state.borrow().hears && kind.ends_with(WORKER);
        let prepared = async {
            if kind == "iframe" {
                self.prepare(&session).await?;
            }
            let run = RunIfWaitingForDebugger {};
            let runs = self.client.call(Some(&session), &run);
            if !hears {
                return runs.await;
            }
            let heard = self.client.call(Some(&session), &network::Enable {});
            let (heard, runs) = tokio::join!(heard, runs);
            heard.and(runs)
        };
        match prepared.await {
            Ok(_)
            | Err(CdpError::TargetDetached | CdpError::TargetDestroyed | CdpError::TargetCrashed) =>
                {}
            Err(error) => self.end(error),
        }
    }

    pub(super) async fn prepare(&self, session: &SessionId) -> Result<(), CdpError> {
        let own = *session == self.session;
        let known = session;
        let session = Some(session);
        self.client.call(session, &SetAutoAttach::new(true)).await?;
        self.client.call(session, &Enable {}).await?;
        if let Some(source) = self.client.first_script() {
            let run_immediately = true;
            let script = AddScriptToEvaluateOnNewDocument {
                source,
                run_immediately,
            };
            self.client.call(session, &script).await?;
        }
        let lifecycle = SetLifecycleEventsEnabled { enabled: true };
        self.client.call(session, &lifecycle).await?;
        let choosers = SetInterceptFileChooserDialog { enabled: true };
        self.client.call(session, &choosers).await?;
        let tree = self.client.call(session, &GetFrameTree {}).await?;
        self.state.send_modify(|state| {
            if own && state.url.is_empty() {
                state.url.clone_from(&tree.frame_tree.frame.url);
            }
            if own || state.parents.contains_key(known) {
                state.keep(known, tree.frame_tree);
            }
        });
        Ok(())
    }
}

impl PageState {
    fn end(&mut self, error: CdpError) {
        self.ended.get_or_insert(error);
    }

    pub fn still_open(&self) -> Result<(), CdpError> {
        self.ended.clone().map_or(Ok(()), Err)
    }

    /// The tab is destroyed, or the app can hear no more of it.
    pub fn is_gone(&self) -> bool {
        let deaf = matches!(
            self.ended,
            Some(CdpError::BrowserCrashed { .. } | CdpError::EventsLost { .. })
        );
        self.destroyed || deaf
    }

    fn is_news(&self, event: &Event) -> bool {
        self.ended.is_some()
            || event.method.starts_with("Page.")
            || event.method.starts_with("Target.")
            || event.method.starts_with("Browser.")
    }

    fn position(&self, session: &SessionId, frame: &FrameId) -> Option<usize> {
        self.documents
            .iter()
            .position(|d| d.session == *session && d.frame == *frame)
    }

    fn show(&mut self, session: &SessionId, frame: Frame) {
        let known = self.position(session, &frame.id);
        let document = Document {
            session: session.clone(),
            frame: frame.id,
            parent: frame.parent_id,
            loader: frame.loader_id,
        };
        match known {
            Some(at) => self.documents[at] = document,
            None => self.documents.push(document),
        }
    }

    fn keep(&mut self, session: &SessionId, tree: FrameTree) {
        let mut trees = vec![tree];
        while let Some(tree) = trees.pop() {
            if self.position(session, &tree.frame.id).is_none() {
                self.show(session, tree.frame);
            }
            trees.extend(tree.child_frames);
        }
    }

    fn forget_session(&mut self, session: &SessionId) {
        let mut gone = vec![session.clone()];
        while let Some(session) = gone.pop() {
            self.documents.retain(|d| d.session != session);
            self.parents.remove(&session);
            self.workers.retain(|worker| *worker != session);
            let below = self.parents.iter().filter(|(_, above)| **above == session);
            gone.extend(below.map(|(below, _)| below.clone()));
        }
    }

    fn answer(&mut self, opened: JavaScriptDialogOpening) -> HandleJavaScriptDialog {
        let JavaScriptDialogOpening { kind, message } = opened;
        let expected = self.expected.take_if(|answer| answer.message == message);
        let accept = match (&expected, kind) {
            (Some(answer), _) => answer.accept,
            (None, DialogKind::Alert) => true,
            (None, DialogKind::Beforeunload) => self.leaving,
            (None, DialogKind::Confirm | DialogKind::Prompt) => false,
        };
        self.dialogs.push(Dialog {
            kind,
            message,
            accepted: accept,
        });
        HandleJavaScriptDialog {
            accept,
            prompt_text: expected.and_then(|answer| answer.prompt_text),
        }
    }
}
