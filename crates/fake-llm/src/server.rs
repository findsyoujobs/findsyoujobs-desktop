use std::collections::{HashMap, VecDeque};
use std::io;
use std::path::Path;
use std::process;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::recording::{Recording, recorded_folder, sha256_of};
use crate::reply::{Reply, Step};

/// A request as the fake server received it.
#[derive(Clone, Debug)]
pub struct Received {
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Received {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn json(&self) -> serde_json::Result<Value> {
        serde_json::from_slice(&self.body)
    }
}

/// The server. It listens on a free port of this computer until it is dropped. Another program can still
/// call the server that had this port before, so only a request below `url` gets a reply and counts.
pub struct FakeLlm {
    url: String,
    state: Arc<State>,
    accepting: JoinHandle<io::Error>,
}

type Answer = Box<dyn Fn(&Received) -> Reply + Send + Sync>;

struct State {
    own_path: String,
    recordings: HashMap<String, Recording>,
    scripted: Mutex<VecDeque<Reply>>,
    otherwise: Mutex<Option<Answer>>,
    log: watch::Sender<Log>,
}

#[derive(Default)]
struct Log {
    requests: Vec<Received>,
    clients_left: usize,
}

impl FakeLlm {
    /// Replays the recordings of this repository.
    pub async fn start() -> io::Result<Self> {
        Self::with_recordings(&recorded_folder()).await
    }

    pub async fn with_recordings(folder: &Path) -> io::Result<Self> {
        Self::listening(folder, format!("/{}", process::id())).await
    }

    /// Stands for a web site. Its pages name paths of their own, so each request to its port counts.
    pub async fn site() -> io::Result<Self> {
        Self::listening(&recorded_folder(), String::new()).await
    }

    async fn listening(folder: &Path, own_path: String) -> io::Result<Self> {
        let state = Arc::new(State {
            own_path: own_path.clone(),
            recordings: Recording::all_in(folder)?,
            scripted: Mutex::default(),
            otherwise: Mutex::default(),
            log: watch::Sender::default(),
        });
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}{own_path}", listener.local_addr()?);
        let accepting = tokio::spawn(accept(listener, Arc::clone(&state)));
        Ok(Self {
            url,
            state,
            accepting,
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    /// Gives `reply` to the next request that has no scripted reply yet. A recording answers only
    /// when no scripted reply is left.
    pub fn script(&self, reply: Reply) {
        self.state.scripted().push_back(reply);
    }

    /// Answers every request that has no scripted reply left, in place of the recordings.
    pub fn otherwise(&self, answer: impl Fn(&Received) -> Reply + Send + Sync + 'static) {
        *self.state.otherwise() = Some(Box::new(answer));
    }

    pub fn requests(&self) -> Vec<Received> {
        self.state.log.borrow().requests.clone()
    }

    /// How many clients closed their connection before the end of their reply.
    pub fn clients_left(&self) -> usize {
        self.state.log.borrow().clients_left
    }

    pub async fn until_a_client_left(&self) -> Result<(), watch::error::RecvError> {
        let mut log = self.state.log.subscribe();
        log.wait_for(|log| log.clients_left > 0).await.map(drop)
    }
}

impl Drop for FakeLlm {
    fn drop(&mut self) {
        self.accepting.abort();
    }
}

impl State {
    fn scripted(&self) -> std::sync::MutexGuard<'_, VecDeque<Reply>> {
        self.scripted.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn otherwise(&self) -> std::sync::MutexGuard<'_, Option<Answer>> {
        self.otherwise
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn reply_to(&self, request: &Received) -> Reply {
        if let Some(reply) = self.scripted().pop_front() {
            return reply;
        }
        if let Some(answer) = self.otherwise().as_ref() {
            return answer(request);
        }
        let asked = match request.json() {
            Ok(asked) => sha256_of(&asked),
            Err(error) => {
                return Reply::new(599, &[]).chunk(format!("the request is not JSON: {error}"));
            }
        };
        match self.recordings.get(&asked) {
            Some(recording) => recording.reply(),
            None => Reply::new(599, &[]).chunk(format!("no recording of {asked}")),
        }
    }
}

async fn accept(listener: TcpListener, state: Arc<State>) -> io::Error {
    loop {
        match listener.accept().await {
            Ok((socket, _)) => {
                tokio::spawn(serve(socket, Arc::clone(&state)));
            }
            Err(error) => return error,
        }
    }
}

async fn serve(mut socket: TcpStream, state: Arc<State>) -> io::Result<()> {
    socket.set_nodelay(true)?;
    let mut request = receive(&mut socket).await?;
    let Some(path) = request.path.strip_prefix(&state.own_path) else {
        return send(&mut socket, Reply::new(404, &[])).await;
    };
    request.path = path.to_owned();
    let reply = state.reply_to(&request);
    state.log.send_modify(|log| log.requests.push(request));
    let sent = send(&mut socket, reply).await;
    if sent.is_err() {
        state.log.send_modify(|log| log.clients_left += 1);
    }
    sent
}

async fn receive(socket: &mut TcpStream) -> io::Result<Received> {
    let mut reader = BufReader::new(socket);
    let mut line = String::new();
    reader.read_line(&mut line).await?;
    let path = line.split(' ').nth(1).ok_or(io::ErrorKind::InvalidData)?;
    let path = path.to_owned();
    let mut headers = Vec::new();
    loop {
        line.clear();
        reader.read_line(&mut line).await?;
        let Some((name, value)) = line.trim_end().split_once(": ") else {
            break;
        };
        headers.push((name.to_owned(), value.to_owned()));
    }
    let mut request = Received {
        path,
        headers,
        body: Vec::new(),
    };
    let length = request.header("content-length").unwrap_or("0");
    let length = length.parse().map_err(io::Error::other)?;
    request.body.resize(length, 0);
    reader.read_exact(&mut request.body).await?;
    Ok(request)
}

/// Fails when the client closes its connection before the end.
async fn send(socket: &mut TcpStream, reply: Reply) -> io::Result<()> {
    for step in reply.into_steps() {
        match step {
            Step::Write(bytes) => socket.write_all(&bytes).await?,
            Step::Hold { reached, open } => {
                if reached.send(()).is_err() {
                    return Err(io::Error::other("the test let go of the reply"));
                }
                let mut nothing = [0; 1];
                tokio::select! {
                    Ok(()) = open => {}
                    read = socket.read(&mut nothing) => {
                        read?;
                        return Err(io::ErrorKind::ConnectionAborted.into());
                    }
                }
            }
        }
    }
    socket.shutdown().await
}
