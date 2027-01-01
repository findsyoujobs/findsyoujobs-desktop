use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, mpsc, oneshot};

use crate::commands::target::{AttachedToTarget, DetachedFromTarget, TargetDestroyed, TargetId};
use crate::error::CdpError;

/// A method the client can call. The type's fields are the method's params.
pub trait Command: Serialize {
    const METHOD: &'static str;
    type Reply: DeserializeOwned;
}

/// An event the app reads. The type's fields are the event's params.
pub trait EventKind: DeserializeOwned {
    const METHOD: &'static str;
}

/// 1 session on 1 target. Calls and events that carry none belong to the browser itself.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SessionId(pub String);

/// Something Chrome reported on its own.
#[derive(Clone, Debug)]
pub struct Event {
    pub method: String,
    pub session: Option<SessionId>,
    pub params: Arc<RawValue>,
}

impl Event {
    /// The event as an `E`, or `None` when it is of another kind.
    pub fn parse<E: EventKind>(&self) -> Result<Option<E>, CdpError> {
        if self.method != E::METHOD {
            return Ok(None);
        }
        serde_json::from_str(self.params.get())
            .map(Some)
            .map_err(|error| CdpError::BadMessage {
                cause: format!("{}: {error}", self.method),
            })
    }
}

const DENIED: &[&str] = &["Runtime.enable"];
const EVENT_CAPACITY: usize = 1024;
const SESSION_NOT_FOUND: i64 = -32001;

/// A CDP client over Chrome's 2 pipe ends. Its clones share the 1 connection.
#[derive(Clone)]
pub struct Client(Arc<Connection>);

impl Client {
    /// Starts the client on what Chrome writes and what Chrome reads. It ends when either closes.
    pub fn start(
        reader: impl AsyncRead + Send + Unpin + 'static,
        writer: impl AsyncWrite + Send + Unpin + 'static,
    ) -> Self {
        let (outgoing, messages) = mpsc::unbounded_channel();
        let connection = Arc::new(Connection {
            next_id: AtomicU64::new(1),
            first_script: OnceLock::new(),
            state: Mutex::new(State::Open(Open {
                calls: HashMap::new(),
                sessions: HashMap::new(),
                outgoing,
                events: broadcast::channel(EVENT_CAPACITY).0,
            })),
        });
        tokio::spawn(write_messages(connection.clone(), writer, messages));
        tokio::spawn(read_messages(connection.clone(), reader));
        Self(connection)
    }

    /// Sends `command` and waits for Chrome's answer.
    ///
    /// Chrome may never answer, and this crate holds no timer, so the caller bounds the call with its
    /// own deadline. A call dropped at that deadline may still have run in Chrome.
    ///
    /// The call goes to `session`, or to the browser itself when that is `None`. It fails at once
    /// when the pipe closes or its session ends, because Chrome answers no call after either.
    pub async fn call<C: Command>(
        &self,
        session: Option<&SessionId>,
        command: &C,
    ) -> Result<C::Reply, CdpError> {
        let method = C::METHOD;
        if DENIED.contains(&method) {
            return Err(CdpError::Denied { method });
        }
        let id = self.0.next_id.fetch_add(1, Ordering::Relaxed);
        let request = Request {
            id,
            method,
            session_id: session,
            params: command,
        };
        let mut message = serde_json::to_vec(&request).map_err(|error| CdpError::BadParams {
            method,
            cause: error.to_string(),
        })?;
        message.push(0);
        let (answer, reply) = oneshot::channel();
        let call = PendingCall {
            method,
            session: session.cloned(),
            answer,
        };
        self.0.state().open()?.send(id, call, message)?;
        let _forget = ForgetCall(&self.0, id);
        let result = reply.await.map_err(|dropped| CdpError::BrowserCrashed {
            cause: dropped.to_string(),
        })??;
        serde_json::from_str(result.get()).map_err(|error| CdpError::BadReply {
            method,
            cause: error.to_string(),
        })
    }

    /// Has each page from now on run `script` before its own scripts, in every frame.
    pub fn run_first(&self, script: &'static str) {
        self.0.first_script.get_or_init(|| script);
    }

    pub(crate) fn first_script(&self) -> Option<&'static str> {
        self.0.first_script.get().copied()
    }

    /// Every event from now on. The receiver closes when the pipe does.
    pub fn events(&self) -> Result<broadcast::Receiver<Event>, CdpError> {
        Ok(self.0.state().open()?.events.subscribe())
    }

    /// Whether Chrome's pipe is still open.
    pub fn is_open(&self) -> bool {
        self.0.state().open().is_ok()
    }

    /// Why a call to `session` fails from now on, or `None` while the session is open.
    pub(crate) fn end_of(&self, session: &SessionId) -> Option<CdpError> {
        match &*self.0.state() {
            State::Ended(error) => Some(error.clone()),
            State::Open(open) => match open.sessions.get(session) {
                None => Some(CdpError::TargetDetached),
                Some(session) => session.crashed.then_some(CdpError::TargetCrashed),
            },
        }
    }

    /// Ends once Chrome's pipe closes.
    pub async fn closed(&self) {
        if let Ok(mut events) = self.events() {
            while !matches!(events.recv().await, Err(RecvError::Closed)) {}
        }
    }
}

struct Connection {
    next_id: AtomicU64,
    first_script: OnceLock<&'static str>,
    state: Mutex<State>,
}

enum State {
    Open(Open),
    Ended(CdpError),
}

struct Open {
    calls: HashMap<u64, PendingCall>,
    sessions: HashMap<SessionId, Session>,
    outgoing: mpsc::UnboundedSender<Outgoing>,
    events: broadcast::Sender<Event>,
}

struct PendingCall {
    method: &'static str,
    session: Option<SessionId>,
    answer: oneshot::Sender<Result<Box<RawValue>, CdpError>>,
}

struct Session {
    target: TargetId,
    above: Vec<SessionId>,
    crashed: bool,
}

struct Outgoing {
    id: u64,
    message: Vec<u8>,
}

struct ForgetCall<'a>(&'a Connection, u64);

impl Drop for ForgetCall<'_> {
    fn drop(&mut self) {
        if let State::Open(open) = &mut *self.0.state() {
            open.calls.remove(&self.1);
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request<'a, C> {
    id: u64,
    method: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    session_id: Option<&'a SessionId>,
    params: &'a C,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Incoming {
    id: Option<u64>,
    result: Option<Box<RawValue>>,
    error: Option<Refusal>,
    method: Option<String>,
    session_id: Option<SessionId>,
    params: Option<Box<RawValue>>,
}

#[derive(Deserialize)]
struct Refusal {
    code: i64,
    message: String,
}

#[derive(Deserialize)]
struct TargetCrashed {}

impl EventKind for TargetCrashed {
    const METHOD: &'static str = "Inspector.targetCrashed";
}

async fn write_messages(
    connection: Arc<Connection>,
    mut writer: impl AsyncWrite + Unpin,
    mut messages: mpsc::UnboundedReceiver<Outgoing>,
) {
    while let Some(Outgoing { id, message }) = messages.recv().await {
        if !connection.waits_for(id) {
            continue;
        }
        if let Err(error) = writer.write_all(&message).await {
            let failed = CdpError::BrowserCrashed {
                cause: error.to_string(),
            };
            connection.answer(id, |_| Err(failed));
        }
    }
}

async fn read_messages(connection: Arc<Connection>, reader: impl AsyncRead + Unpin) {
    let mut reader = BufReader::new(reader);
    let end = loop {
        let mut message = Vec::new();
        match reader.read_until(0, &mut message).await {
            Ok(_) if message.pop() == Some(0) => {
                if let Err(error) = connection.receive(&message) {
                    break error;
                }
            }
            Ok(_) => {
                break CdpError::BrowserCrashed {
                    cause: "the pipe closed".into(),
                };
            }
            Err(error) => {
                break CdpError::BrowserCrashed {
                    cause: error.to_string(),
                };
            }
        }
    };
    connection.end(end);
}

impl Connection {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn waits_for(&self, id: u64) -> bool {
        matches!(&*self.state(), State::Open(open) if open.calls.contains_key(&id))
    }

    fn answer(
        &self,
        id: u64,
        answer: impl FnOnce(&'static str) -> Result<Box<RawValue>, CdpError>,
    ) {
        if let State::Open(open) = &mut *self.state()
            && let Some(call) = open.calls.remove(&id)
        {
            let answer = answer(call.method);
            drop(call.answer.send(answer));
        }
    }

    fn receive(&self, message: &[u8]) -> Result<(), CdpError> {
        let bad = |cause: String| CdpError::BadMessage { cause };
        let text = std::str::from_utf8(message).map_err(|error| bad(error.to_string()))?;
        let message: Incoming = serde_json::from_str(&replace_lone_surrogates(text))
            .map_err(|error| bad(error.to_string()))?;
        match message {
            Incoming {
                id: Some(id),
                error: Some(refusal),
                ..
            } => self.answer(id, |method| Err(refusal.into_error(method))),
            Incoming {
                id: Some(id),
                result: Some(result),
                ..
            } => self.answer(id, |_| Ok(result)),
            Incoming {
                id: None,
                method: Some(method),
                params: Some(params),
                session_id: session,
                ..
            } => {
                let params = params.into();
                self.state().open()?.hear(Event {
                    method,
                    session,
                    params,
                })?;
            }
            _ => return Err(bad("neither a reply nor an event".into())),
        }
        Ok(())
    }

    fn end(&self, error: CdpError) {
        let state = std::mem::replace(&mut *self.state(), State::Ended(error.clone()));
        if let State::Open(mut open) = state {
            open.fail_calls(&error, |_| true);
        }
    }
}

impl State {
    fn open(&mut self) -> Result<&mut Open, CdpError> {
        match self {
            Self::Open(open) => Ok(open),
            Self::Ended(error) => Err(error.clone()),
        }
    }
}

impl Open {
    fn send(&mut self, id: u64, call: PendingCall, message: Vec<u8>) -> Result<(), CdpError> {
        let session = call.session.as_ref().and_then(|id| self.sessions.get(id));
        if session.is_some_and(|session| session.crashed) {
            return Err(CdpError::TargetCrashed);
        }
        self.calls.insert(id, call);
        self.outgoing
            .send(Outgoing { id, message })
            .map_err(|closed| CdpError::BrowserCrashed {
                cause: closed.to_string(),
            })
    }

    fn hear(&mut self, event: Event) -> Result<(), CdpError> {
        if let Some(attached) = event.parse::<AttachedToTarget>()? {
            let above = event.session.iter().flat_map(|parent| {
                let above = self.sessions.get(parent).map(|session| &session.above);
                above.into_iter().flatten().chain([parent])
            });
            let session = Session {
                target: attached.target_info.target_id,
                above: above.cloned().collect(),
                crashed: false,
            };
            self.sessions.insert(attached.session_id, session);
        } else if let Some(detached) = event.parse::<DetachedFromTarget>()? {
            let ended = detached.session_id;
            self.end_sessions(&CdpError::TargetDetached, |id, session| {
                *id == ended || session.above.contains(&ended)
            });
        } else if let Some(destroyed) = event.parse::<TargetDestroyed>()? {
            self.end_sessions(&CdpError::TargetDestroyed, |_, session| {
                session.target == destroyed.target_id
            });
        } else if event.parse::<TargetCrashed>()?.is_some() {
            let crashed = event.session.as_ref().ok_or(CdpError::BadMessage {
                cause: "a crash that names no session".into(),
            })?;
            if let Some(session) = self.sessions.get_mut(crashed) {
                session.crashed = true;
            }
            self.fail_calls(&CdpError::TargetCrashed, |session| session == Some(crashed));
        }
        drop(self.events.send(event));
        Ok(())
    }

    fn end_sessions(&mut self, error: &CdpError, ends: impl Fn(&SessionId, &Session) -> bool) {
        let ended: HashMap<_, _> = self
            .sessions
            .extract_if(|id, session| ends(id, session))
            .collect();
        self.fail_calls(error, |session| {
            session.is_some_and(|session| ended.contains_key(session))
        });
    }

    fn fail_calls(&mut self, error: &CdpError, ended: impl Fn(Option<&SessionId>) -> bool) {
        for (_, call) in self
            .calls
            .extract_if(|_, call| ended(call.session.as_ref()))
        {
            drop(call.answer.send(Err(error.clone())));
        }
    }
}

impl Refusal {
    fn into_error(self, method: &'static str) -> CdpError {
        if self.code == SESSION_NOT_FOUND {
            return CdpError::TargetDetached;
        }
        CdpError::Refused {
            method,
            code: self.code,
            message: self.message,
        }
    }
}

fn replace_lone_surrogates(json: &str) -> String {
    let mut whole = String::with_capacity(json.len());
    let mut rest = json;
    while let Some(at) = rest.find('\\') {
        whole.push_str(&rest[..at]);
        rest = &rest[at..];
        let next = rest.get(6..).and_then(escaped_unit);
        let (kept, length) = match (escaped_unit(rest), next) {
            (Some(0xD800..=0xDBFF), Some(0xDC00..=0xDFFF)) => (&rest[..12], 12),
            (Some(0xD800..=0xDFFF), _) => ("\\ufffd", 6),
            _ => {
                let escape = rest.get(..2).unwrap_or(rest);
                (escape, escape.len())
            }
        };
        whole.push_str(kept);
        rest = &rest[length..];
    }
    whole + rest
}

fn escaped_unit(json: &str) -> Option<u16> {
    let digits = json.strip_prefix("\\u")?.get(..4)?;
    u16::from_str_radix(digits, 16).ok()
}
