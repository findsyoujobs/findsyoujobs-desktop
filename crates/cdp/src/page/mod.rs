//! 1 tab, and what the app does in it: load, read, fill, press and print. Every act ends by reading
//! its effect in the page, never by the reply to its command.

mod cast;
mod error;
mod hands;
mod keys;
mod read;
mod state;
mod traffic;
mod verbs;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::runtime::Handle;
use tokio::select;
use tokio::sync::watch;
use tokio::task::JoinSet;

use crate::client::{Client, Command, SessionId};
use crate::commands::dom::{BackendNodeId, DescribeNode, ResolveNode};
use crate::commands::emulation::SetFocusEmulationEnabled;
use crate::commands::network::{self, ClearDataForOrigin, DeleteCookies, GetCookies};
use crate::commands::page::{Crash, Navigate, StopLoading};
use crate::commands::runtime::{
    CallFunctionOn, CreateIsolatedWorld, Evaluate, ExecutionContextId, FrameId, GetProperties,
    ReleaseObject, RemoteObjectId, TerminateExecution,
};
use crate::commands::target::{
    AttachToTarget, BrowserContextId, CloseTarget, CreateTarget, TargetId,
};
use crate::error::CdpError;
use state::{Document, Listener, PageState};

pub use cast::Cast;
pub use error::PageError;
pub use hands::{Driver, Hand};
pub use keys::{Key, Keystroke, Leave, TypingPlan};
pub use read::{AxEntry, Paper, PdfOptions};
pub use state::{Dialog, DialogAnswer};
pub use traffic::{Answered, Sent};
pub use verbs::{MousePath, PathStep, Pressed, WheelTurn};

const WORLD: &str = "findsyoujobs";
const VERBS: &str = include_str!("verbs.js").trim_ascii_end();
const ARRIVAL: &str = "({url: location.href, status: performance.getEntriesByType('navigation')[0]?.responseStatus ?? 0})";
const NAVIGATED: &str = "the page moved on or removed it";
const SWAPPING: &str = "Not attached to an active page";

/// An open tab. Its clones share it, and the tab closes when the last one drops.
#[derive(Clone)]
pub struct Page(Arc<Tab>);

struct Tab {
    client: Client,
    target: TargetId,
    session: SessionId,
    state: Arc<watch::Sender<PageState>>,
    mouse: Mutex<Point>,
    input: tokio::sync::Mutex<()>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
struct Point {
    x: f64,
    y: f64,
}

/// A node of the page, in whichever frame holds it. It ends with its document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    document: Document,
    id: BackendNodeId,
}

/// Where a load ended.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Arrival {
    pub url: String,
    /// 0 when no server answered, as for `about:blank`.
    pub status: u16,
}

/// A moment in the page's life. [`Page::loaded_after`] waits for the first load after it.
#[derive(Clone, Copy, Debug)]
pub struct LoadMark(usize);

struct Leaving<'a>(&'a Page);

impl Drop for Leaving<'_> {
    fn drop(&mut self) {
        self.0.0.state.send_modify(|state| state.leaving = false);
    }
}

impl Drop for Tab {
    fn drop(&mut self) {
        if self.state.borrow().is_gone() {
            return;
        }
        let client = self.client.clone();
        let mut open = vec![self.target.clone()];
        self.state.send_modify(|state| {
            state.leaving = true;
            open.extend(state.opened.drain(..));
        });
        if let Ok(runtime) = Handle::try_current() {
            runtime.spawn(async move {
                for target_id in open {
                    if let Err(error) = client.call(None, &CloseTarget { target_id }).await {
                        eprintln!("a dropped tab did not close: {error}");
                    }
                }
            });
        }
    }
}

impl Page {
    /// Removes the cookies that Chrome sends to `origin` and everything else the site keeps in the
    /// profile. No page of the site has to be open.
    pub async fn forget(&self, origin: &str) -> Result<(), PageError> {
        let of = || GetCookies {
            urls: vec![format!("{origin}/")],
        };
        for cookie in self.call(&of()).await?.cookies {
            self.call(&DeleteCookies(cookie)).await?;
        }
        self.call(&ClearDataForOrigin {
            origin: origin.to_owned(),
            storage_types: "all",
        })
        .await?;
        let left = self.call(&of()).await?.cookies.len();
        match left {
            0 => Ok(()),
            left => Err(PageError::CookiesStay { left }),
        }
    }

    /// Opens a blank tab in `context`, or among the profile's own when that is `None`. It runs at
    /// full speed in the background, and the app hears every frame inside it.
    pub async fn open(
        client: &Client,
        context: Option<BrowserContextId>,
    ) -> Result<Self, PageError> {
        let create = CreateTarget::new("about:blank", context);
        let target = client.call(None, &create).await?.target_id;
        Self::of(client, target).await
    }

    async fn of(client: &Client, target: TargetId) -> Result<Self, PageError> {
        let events = client.events()?;
        let attach = AttachToTarget::new(target.clone());
        let session = client.call(None, &attach).await?.session_id;
        let state = Arc::new(watch::Sender::new(PageState::default()));
        let listener = Arc::new(Listener {
            client: client.clone(),
            target: target.clone(),
            session: session.clone(),
            state: state.clone(),
        });
        tokio::spawn(listener.clone().listen(events));
        let page = Self(Arc::new(Tab {
            client: client.clone(),
            target,
            session,
            state,
            mouse: Mutex::default(),
            input: tokio::sync::Mutex::default(),
        }));
        listener.prepare(&page.0.session).await?;
        page.call(&SetFocusEmulationEnabled { enabled: true })
            .await?;
        Ok(page)
    }

    /// Loads `url`, and ends when the document and everything it asked for have arrived.
    pub async fn navigate(&self, url: &str) -> Result<Arrival, PageError> {
        self.load(url, |state| state.loaded).await
    }

    /// Loads `url`, and ends when the document has arrived. What it asked for can still be on its way.
    pub async fn go_to(&self, url: &str) -> Result<Arrival, PageError> {
        self.load(url, |_| true).await
    }

    /// Ends when the page's own document and everything it asked for have arrived.
    pub async fn loaded(&self) -> Result<(), PageError> {
        self.until(|state| state.loaded.then_some(())).await
    }

    async fn load(
        &self,
        url: &str,
        has_arrived: fn(&PageState) -> bool,
    ) -> Result<Arrival, PageError> {
        let _leaving = self.leaving();
        let url = url.to_owned();
        let reply = self.call(&Navigate { url: url.clone() }).await?;
        if reply.is_download {
            return Err(PageError::DownloadRefused { url });
        }
        if let Some(reason) = reply.error_text {
            return Err(self.why_no_load(url, reason).await?);
        }
        if let Some(loader) = reply.loader_id {
            let arrived = |state: &PageState| state.arrived.contains(&loader).then_some(());
            self.until(arrived).await?;
        }
        self.arrival(has_arrived).await
    }

    /// The moment before an act that may load a new document.
    pub fn mark(&self) -> LoadMark {
        LoadMark(self.0.state.borrow().arrived.len())
    }

    /// Ends when the first new document since `mark` has loaded.
    pub async fn loaded_after(&self, mark: LoadMark) -> Result<Arrival, PageError> {
        self.until(|state| (state.arrived.len() > mark.0).then_some(()))
            .await?;
        self.arrival(|state| state.loaded).await
    }

    /// Ends once the document of `node` has asked the network for nothing for 500 ms, or has left the
    /// page. Chrome says so once for each document, so what a later act asks for does not count.
    pub async fn quiet(&self, node: &Node) -> Result<(), PageError> {
        let Node { document, .. } = node;
        self.until(|state| {
            let is_quiet = state.quiet.contains(&document.loader);
            (is_quiet || !state.documents.contains(document)).then_some(())
        })
        .await
    }

    /// Hears each request with data that the page sends from now on, and forgets what it sent before.
    /// The frame that holds `node` is the one it listens to, or the page's own.
    pub async fn listen(&self, node: Option<&Node>) -> Result<(), PageError> {
        self.hear(node).await?;
        self.0.state.send_modify(|state| state.traffic.listen());
        Ok(())
    }

    /// Learns the addresses that the frame of `node` sends data to, or the page's own, until the app listens or the
    /// candidate takes the page. None of them takes the form, because nobody presses its submit meanwhile.
    pub async fn learn(&self, node: Option<&Node>) -> Result<(), PageError> {
        let _input = self.input().await?;
        self.hear(node).await?;
        self.0
            .state
            .send_modify(|state| state.traffic.learns = true);
        Ok(())
    }

    async fn hear(&self, node: Option<&Node>) -> Result<(), PageError> {
        match node {
            Some(node) => self.send_to(node, &network::Enable {}).await?,
            None => {
                self.call(&network::Enable {}).await?;
            }
        }
        let mut workers = Vec::new();
        self.0.state.send_modify(|state| {
            state.hears = true;
            workers.clone_from(&state.workers);
        });
        for worker in workers {
            match self.0.client.call(Some(&worker), &network::Enable {}).await {
                Ok(_) | Err(CdpError::TargetDetached | CdpError::TargetDestroyed) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    /// How many requests with data went to an address that the page sent nothing to while the app learned.
    pub fn news(&self) -> usize {
        self.0.state.borrow().traffic.news
    }

    /// Ends once the page has the answer to each request with data that it sent since the app put the
    /// first file in, or listened. A poll is not among them.
    pub async fn answered(&self) -> Result<Sent, PageError> {
        self.until(|state| state.traffic.sent(&state.documents))
            .await
    }

    /// Ends once the page sends more than it had in `sent`.
    pub async fn sends_after(&self, sent: Sent) -> Result<(), PageError> {
        self.until(|state| (state.traffic.requests() > sent.requests).then_some(()))
            .await
    }

    /// How many requests with data the page has sent since the app listened.
    pub fn requests(&self) -> usize {
        self.0.state.borrow().traffic.requests()
    }

    /// The status that each of the requests got that [`Page::requests`] counts, or 0 for one that failed.
    pub fn statuses(&self) -> Vec<Option<u16>> {
        self.0.state.borrow().traffic.statuses()
    }

    /// What the page got for the requests that [`Page::requests`] counts.
    pub fn answers(&self) -> Answered {
        self.0.state.borrow().traffic.answers()
    }

    /// Whether the server did not take a file that the app put in.
    pub fn has_lost_file(&self) -> bool {
        self.0.state.borrow().traffic.has_lost_file()
    }

    /// How long after the app put the last file in the page had the answer to its upload.
    pub fn upload_took(&self) -> Option<Duration> {
        self.0.state.borrow().traffic.upload_took
    }

    /// Whether a request still runs that holds a file, or that goes to the page's own site.
    pub fn uploads(&self) -> bool {
        let state = self.0.state.borrow();
        state.traffic.uploads(&state.documents)
    }

    async fn why_no_load(&self, url: String, reason: String) -> Result<PageError, PageError> {
        Ok(match reason.trim_start_matches("net::ERR_") {
            "HTTP_RESPONSE_CODE_FAILURE" => {
                let shown: Arrival = parsed(self.read(ARRIVAL).await?)?;
                let status = shown.status;
                PageError::HttpStatus { url, status }
            }
            "NAME_NOT_RESOLVED" | "NAME_RESOLUTION_FAILED" => PageError::Dns { url },
            name if name.starts_with("SSL_") || name.starts_with("CERT_") => {
                PageError::Tls { url, reason }
            }
            _ => PageError::LoadFailed { url, reason },
        })
    }

    async fn arrival(&self, has_arrived: fn(&PageState) -> bool) -> Result<Arrival, PageError> {
        loop {
            let loader = self
                .until(|state| has_arrived(state).then(|| state.arrived.last().cloned()))
                .await?;
            let read = self.read(ARRIVAL).await;
            if self.0.state.borrow().arrived.last() != loader.as_ref() {
                continue;
            }
            let arrival: Arrival = parsed(read?)?;
            return match (arrival.status, arrival.url.starts_with("chrome-error:")) {
                (0..400, false) => Ok(arrival),
                (0..400, true) => Err(PageError::LoadFailed {
                    url: arrival.url,
                    reason: "Chrome shows its error page".into(),
                }),
                (status, _) => Err(PageError::HttpStatus {
                    url: arrival.url,
                    status,
                }),
            };
        }
    }

    /// Where the page stands now.
    pub fn url(&self) -> String {
        self.0.state.borrow().url.clone()
    }

    /// Where the page stands, as soon as that is not `url`.
    pub async fn moved_from(&self, url: &str) -> Result<String, PageError> {
        self.until(|state| (state.url != url).then(|| state.url.clone()))
            .await
    }

    /// The value of `expression` in the page's own document, in a world its scripts cannot see.
    pub async fn read(&self, expression: &str) -> Result<Value, PageError> {
        let session = &self.0.session;
        let world = self
            .world(session, &self.0.target.main_frame())
            .await
            .map_err(moved_on)?;
        let evaluate = Evaluate::new(world, expression);
        let evaluated = self.0.client.call(Some(session), &evaluate).await;
        Ok(evaluated.map_err(moved_on)?.into_value()?)
    }

    /// Every node that matches `selector`, in every frame and every open shadow tree.
    pub async fn query(&self, selector: &str) -> Result<Vec<Node>, PageError> {
        let documents = self.documents()?;
        let mut found = Vec::new();
        for document in documents {
            let own = self.is_own(&document);
            match self.query_in(document, selector).await {
                Ok(nodes) => found.extend(nodes),
                Err(PageError::NodeGone { .. }) if !own => {}
                Err(error) => return Err(error),
            }
        }
        Ok(found)
    }

    /// The 1 node that matches `selector`.
    pub async fn find(&self, selector: &str) -> Result<Node, PageError> {
        let mut found = self.query(selector).await?;
        let selector = selector.to_owned();
        match (found.pop(), found.len()) {
            (Some(node), 0) => Ok(node),
            (None, _) => Err(PageError::SelectorMissing { selector }),
            (Some(_), others) => Err(PageError::SelectorAmbiguous {
                selector,
                found: others + 1,
            }),
        }
    }

    /// The 1 node that matches `selector`, as soon as there is one in any frame. It waits
    /// through every load of the page, for as long as its caller lets it.
    pub async fn wait_for(&self, selector: &str) -> Result<Node, PageError> {
        let appears = format!("{VERBS}.appears({})", json!(selector));
        loop {
            self.first_answer(&appears).await?;
            match self.find(selector).await {
                Err(PageError::SelectorMissing { .. } | PageError::NodeGone { .. }) => {}
                found => return found,
            }
        }
    }

    /// What `script` reads, as soon as it reads something in any frame. The script is a function that
    /// gets the app's helpers and gives `null` until then. It runs again at each change of the page's
    /// nodes and in each new document, for as long as its caller lets it.
    pub async fn wait_until<T: DeserializeOwned>(&self, script: &str) -> Result<T, PageError> {
        let until = format!(
            "(() => {{ const verbs = {VERBS}; return verbs.until(() => ({script})(verbs)); }})()"
        );
        parsed(self.first_answer(&until).await?)
    }

    async fn first_answer(&self, call: &str) -> Result<Value, PageError> {
        let mut state = self.0.state.subscribe();
        loop {
            let documents = {
                let now = state.borrow_and_update();
                now.still_open()?;
                now.documents.clone()
            };
            let mut watches = JoinSet::new();
            for document in documents.clone() {
                let (page, call) = (self.clone(), call.to_owned());
                watches.spawn(async move { page.evaluate_in(&document, call).await });
            }
            loop {
                select! {
                    Some(watched) = watches.join_next() => match watched {
                        Ok(Ok(answer)) => return Ok(answer),
                        Ok(Err(PageError::NodeGone { .. })) => {}
                        Ok(Err(error)) => return Err(error),
                        Err(cause) => return Err(CdpError::BrowserCrashed { cause: cause.to_string() }.into()),
                    },
                    changed = state.changed() => {
                        changed.map_err(|_| CdpError::TargetDestroyed)?;
                        let now = state.borrow_and_update();
                        now.still_open()?;
                        if now.documents != documents {
                            break;
                        }
                    }
                }
            }
        }
    }

    /// The oldest tab this page opened that nobody has taken yet, as soon as there is one. It may
    /// still load, so its first read is a [`Page::wait_for`].
    pub async fn opened(&self) -> Result<Self, PageError> {
        self.until(|state| (!state.opened.is_empty()).then_some(()))
            .await?;
        let mut taken = None;
        self.0
            .state
            .send_modify(|state| taken = state.opened.pop_front());
        let target = taken.ok_or(CdpError::TargetDestroyed)?;
        Self::of(&self.0.client, target).await
    }

    /// Answers the next dialog that says `answer.message` with `answer`.
    pub fn expect_dialog(&self, answer: Option<DialogAnswer>) {
        self.0.state.send_modify(|state| state.expected = answer);
    }

    /// Every dialog the page has opened, the newest last.
    pub fn dialogs(&self) -> Vec<Dialog> {
        self.0.state.borrow().dialogs.clone()
    }

    /// Ends once the page has started the download of `url`, which the app refuses.
    pub async fn downloaded(&self, url: &str) -> Result<(), PageError> {
        self.until(|state| state.downloads.iter().any(|d| d == url).then_some(()))
            .await
    }

    /// Why the tab ended, or `None` while it is open.
    pub fn ended(&self) -> Option<CdpError> {
        let heard = self.0.state.borrow().ended.clone();
        heard.or_else(|| self.0.client.end_of(&self.0.session))
    }

    /// Ends once the tab has ended.
    pub async fn closed(&self) {
        let mut state = self.0.state.subscribe();
        while self.ended().is_none() && state.changed().await.is_ok() {}
    }

    /// Gives up the loads that still run. Chrome refuses while a new document takes the page, and the
    /// event of that document can come before Chrome is done, so this asks until Chrome does it.
    pub async fn stop_loading(&self) -> Result<(), PageError> {
        loop {
            match self.call(&StopLoading {}).await {
                Err(PageError::Cdp(CdpError::Refused { message, .. })) if message == SWAPPING => {}
                stopped => return stopped.map(|_| ()),
            }
        }
    }

    /// Ends the script that runs now.
    pub async fn end_script(&self) -> Result<(), PageError> {
        self.call(&TerminateExecution {}).await?;
        Ok(())
    }

    /// Ends the page's renderer, and returns once Chrome says it is gone.
    pub async fn crash(&self) -> Result<(), PageError> {
        match self.call(&Crash {}).await {
            Ok(_) | Err(PageError::Cdp(CdpError::TargetCrashed)) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Closes the tab, and returns once Chrome says it is gone.
    pub async fn close(&self) -> Result<(), PageError> {
        self.0.state.send_modify(|state| state.leaving = true);
        let close = CloseTarget {
            target_id: self.0.target.clone(),
        };
        let closed = self.0.client.call(None, &close).await;
        let mut state = self.0.state.subscribe();
        if !state.borrow().is_gone() {
            closed?;
        }
        let gone = state.wait_for(PageState::is_gone).await;
        gone.map_err(|_| CdpError::TargetDestroyed)?;
        Ok(())
    }

    fn leaving(&self) -> Leaving<'_> {
        self.0.state.send_modify(|state| state.leaving = true);
        Leaving(self)
    }

    async fn call<C: Command>(&self, command: &C) -> Result<C::Reply, PageError> {
        Ok(self.0.client.call(Some(&self.0.session), command).await?)
    }

    fn documents(&self) -> Result<Vec<Document>, PageError> {
        let state = self.0.state.borrow();
        state.still_open()?;
        Ok(state.documents.clone())
    }

    fn is_own(&self, document: &Document) -> bool {
        document.frame == self.0.target.main_frame()
    }

    async fn until<T>(&self, ready: impl Fn(&PageState) -> Option<T>) -> Result<T, PageError> {
        let mut state = self.0.state.subscribe();
        loop {
            {
                let now = state.borrow_and_update();
                now.still_open()?;
                if let Some(ready) = ready(&now) {
                    return Ok(ready);
                }
            }
            state
                .changed()
                .await
                .map_err(|_| CdpError::TargetDestroyed)?;
        }
    }

    async fn world(
        &self,
        session: &SessionId,
        frame: &FrameId,
    ) -> Result<ExecutionContextId, CdpError> {
        let world = CreateIsolatedWorld {
            frame_id: frame.clone(),
            world_name: WORLD,
        };
        let world = self.0.client.call(Some(session), &world).await?;
        Ok(world.execution_context_id)
    }

    fn gone(&self, document: &Document, error: CdpError) -> PageError {
        let ended = matches!(
            error,
            CdpError::TargetCrashed | CdpError::TargetDetached | CdpError::TargetDestroyed
        );
        if ended && document.session != self.0.session {
            return gone(error.to_string());
        }
        moved_on(error)
    }

    async fn evaluate_in(&self, document: &Document, call: String) -> Result<Value, PageError> {
        let world = self.world(&document.session, &document.frame).await;
        let world = world.map_err(|error| self.gone(document, error))?;
        let evaluate = Evaluate::new(world, call);
        let evaluated = self.0.client.call(Some(&document.session), &evaluate).await;
        let evaluated = evaluated.map_err(|error| self.gone(document, error))?;
        Ok(evaluated.into_value()?)
    }

    /// What `script` reads in every frame, each thing with its node. The script is a function that
    /// gets the app's helpers and gives a list of `[node, what it reads]`.
    pub async fn survey<T: DeserializeOwned>(
        &self,
        script: &str,
    ) -> Result<Vec<(Node, T)>, PageError> {
        let documents = self.documents()?;
        let mut all = Vec::new();
        for document in documents {
            let own = self.is_own(&document);
            match self.survey_in(document, script).await {
                Ok(read) => all.extend(read),
                Err(PageError::NodeGone { .. }) if !own => {}
                Err(error) => return Err(error),
            }
        }
        Ok(all)
    }

    async fn survey_in<T: DeserializeOwned>(
        &self,
        document: Document,
        script: &str,
    ) -> Result<Vec<(Node, T)>, PageError> {
        let session = Some(&document.session);
        let client = &self.0.client;
        let lost = |error| self.gone(&document, error);
        let world = self.world(&document.session, &document.frame).await;
        let read = Evaluate::keeping(world.map_err(lost)?, format!("({script})({VERBS})"));
        let list = client.call(session, &read).await.map_err(lost)?;
        let list = list.into_object()?;
        let nodes =
            CallFunctionOn::keeping(&list, "function () { return this.map((item) => item[0]); }");
        let nodes = client.call(session, &nodes).await.map_err(lost)?;
        let nodes = self.nodes_of(&document, nodes.into_object()?).await?;
        let read = "function () { return this.map((item) => item[1]); }";
        let read = CallFunctionOn::new(&list, read, vec![]);
        let read = client.call(session, &read).await.map_err(lost)?;
        let read: Vec<T> = parsed(read.into_value()?)?;
        self.release(&document.session, list);
        Ok(nodes.into_iter().zip(read).collect())
    }

    async fn query_in(&self, document: Document, selector: &str) -> Result<Vec<Node>, PageError> {
        let session = Some(&document.session);
        let client = &self.0.client;
        let lost = |error| self.gone(&document, error);
        let world = self.world(&document.session, &document.frame).await;
        let find = format!("{VERBS}.find({})", json!(selector));
        let find = Evaluate::keeping(world.map_err(lost)?, find);
        let list = client.call(session, &find).await.map_err(lost)?;
        self.nodes_of(&document, list.into_object()?).await
    }

    async fn nodes_of(
        &self,
        document: &Document,
        list: RemoteObjectId,
    ) -> Result<Vec<Node>, PageError> {
        let session = Some(&document.session);
        let client = &self.0.client;
        let lost = |error| self.gone(document, error);
        let all = GetProperties {
            object_id: list.clone(),
            own_properties: true,
        };
        let all = client.call(session, &all).await.map_err(lost)?.result;
        let mut nodes = Vec::new();
        for object_id in all.into_iter().filter_map(|item| item.value?.object_id) {
            let describe = DescribeNode {
                object_id: object_id.clone(),
            };
            let node = client.call(session, &describe).await.map_err(lost)?.node;
            nodes.push(Node {
                document: document.clone(),
                id: node.backend_node_id,
            });
            self.release(&document.session, object_id);
        }
        self.release(&document.session, list);
        Ok(nodes)
    }

    fn release(&self, session: &SessionId, object_id: RemoteObjectId) {
        let (client, session) = (self.0.client.clone(), session.clone());
        tokio::spawn(async move {
            let release = ReleaseObject { object_id };
            if let Err(error) = client.call(Some(&session), &release).await {
                eprintln!("Chrome forgot an object with its document: {error}");
            }
        });
    }

    /// Ends once the document of `node`, or one around it, is about to give way to a new one. `asked`
    /// is how many documents the page's frames had asked for before the act.
    async fn leaves(&self, node: &Node, asked: usize) -> Result<(), PageError> {
        let documents = self.documents()?;
        let mut frames = vec![node.document.frame.clone()];
        let mut parent = node.document.parent.clone();
        while let Some(frame) = parent {
            let above = documents.iter().find(|above| above.frame == frame);
            parent = above.and_then(|above| above.parent.clone());
            frames.push(frame);
        }
        let is_leaving = |state: &PageState| {
            let mut since = state.asked.iter().skip(asked);
            since.any(|frame| frames.contains(frame)).then_some(())
        };
        self.until(is_leaving).await
    }

    fn still_there(&self, node: &Node) -> Result<(), PageError> {
        if self.documents()?.contains(&node.document) {
            Ok(())
        } else {
            Err(gone(NAVIGATED.into()))
        }
    }

    /// What `script` reads from `node`. The script is a function that gets the app's helpers, the node
    /// and `arguments`.
    pub async fn ask<T: DeserializeOwned>(
        &self,
        node: &Node,
        script: &str,
        arguments: Vec<Value>,
    ) -> Result<T, PageError> {
        let read = format!("((...given) => ({script})({VERBS}, ...given))");
        self.call_on(node, &read, arguments).await
    }

    async fn on<T: DeserializeOwned>(
        &self,
        node: &Node,
        verb: &str,
        arguments: Vec<Value>,
    ) -> Result<T, PageError> {
        self.call_on(node, &format!("{VERBS}.{verb}"), arguments)
            .await
    }

    async fn call_on<T: DeserializeOwned>(
        &self,
        node: &Node,
        function: &str,
        arguments: Vec<Value>,
    ) -> Result<T, PageError> {
        self.still_there(node)?;
        let session = &node.document.session;
        let lost = |error| self.gone(&node.document, error);
        let world = self.world(session, &node.document.frame).await;
        let resolve = ResolveNode {
            backend_node_id: node.id,
            execution_context_id: world.map_err(lost)?,
        };
        let resolved = self.0.client.call(Some(session), &resolve).await;
        let object = resolved.map_err(lost)?.object.object_id;
        let object = object.ok_or_else(|| gone("its document has left the page".into()))?;
        let function = format!(
            "async function (...given) {{
                if (!this.isConnected || this.ownerDocument !== document) {{
                    globalThis.giveUp?.();
                    return {{ gone: true }};
                }}
                return {{ done: await {function}(this, ...given) }};
            }}"
        );
        let call = CallFunctionOn::new(&object, &function, arguments);
        let answer = self.0.client.call(Some(session), &call).await;
        let answer = answer.map_err(lost)?.into_value()?;
        self.release(session, object);
        match answer {
            Value::Object(mut answer) if !answer.contains_key("gone") => {
                parsed(answer.remove("done").unwrap_or(Value::Null))
            }
            _ => Err(gone(NAVIGATED.into())),
        }
    }

    fn mouse(&self) -> Point {
        *self.0.mouse.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn mouse_is_at(&self, point: Point) {
        *self.0.mouse.lock().unwrap_or_else(PoisonError::into_inner) = point;
    }
}

fn gone(cause: String) -> PageError {
    PageError::NodeGone { cause }
}

fn moved_on(error: CdpError) -> PageError {
    match error {
        CdpError::Refused { message, .. } => gone(message),
        error => PageError::Cdp(error),
    }
}

fn parsed<T: DeserializeOwned>(value: Value) -> Result<T, PageError> {
    serde_json::from_value(value).map_err(|error| {
        PageError::Cdp(CdpError::BadReply {
            method: "Runtime.callFunctionOn",
            cause: error.to_string(),
        })
    })
}
