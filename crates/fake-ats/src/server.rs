use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::form::Sent;

/// The server. It listens on a free port of this computer until it is dropped.
///
/// The scenario in a page's path says what goes wrong. The page's own script plays most of them, and
/// the server plays these: `held` never answers a form, `broken` answers it with 500, and `gone`
/// answers every page with 404.
pub struct FakeAts {
    url: String,
    seen: Arc<watch::Sender<Seen>>,
    accepting: JoinHandle<io::Error>,
}

#[derive(Clone, Default)]
struct Seen {
    pages: Vec<String>,
    sent: Vec<Sent>,
    parsed: usize,
}

struct Request {
    method: String,
    path: String,
    content_type: String,
    body: Vec<u8>,
}

struct Reply {
    status: &'static str,
    kind: &'static str,
    location: Option<String>,
    body: Vec<u8>,
}

impl Reply {
    fn new(status: &'static str, kind: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            kind,
            location: None,
            body: body.into(),
        }
    }
}

fn pages() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/apply")
}

impl FakeAts {
    pub async fn start() -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}", listener.local_addr()?);
        let seen = Arc::new(watch::Sender::default());
        let accepting = tokio::spawn(accept(listener, Arc::clone(&seen)));
        Ok(Self {
            url,
            seen,
            accepting,
        })
    }

    /// The posting of `system` that plays `scenario`.
    pub fn posting(&self, system: &str, scenario: &str) -> String {
        format!("{}/{system}/{scenario}/jobs/1", self.url)
    }

    /// Every page that a browser asked for.
    pub fn pages(&self) -> Vec<String> {
        self.seen.borrow().pages.clone()
    }

    /// Every application form that was sent, in the order they came. A held one is among them.
    pub fn sent(&self) -> Vec<Sent> {
        self.seen.borrow().sent.clone()
    }

    /// How many resumes were sent to be read, before any form.
    pub fn parsed(&self) -> usize {
        self.seen.borrow().parsed
    }

    /// Waits until `count` forms have come.
    pub async fn until_sent(&self, count: usize) -> Result<(), watch::error::RecvError> {
        let mut seen = self.seen.subscribe();
        seen.wait_for(|seen| seen.sent.len() >= count)
            .await
            .map(drop)
    }
}

impl Drop for FakeAts {
    fn drop(&mut self) {
        self.accepting.abort();
    }
}

async fn accept(listener: TcpListener, seen: Arc<watch::Sender<Seen>>) -> io::Error {
    loop {
        match listener.accept().await {
            Ok((socket, _)) => {
                let seen = Arc::clone(&seen);
                tokio::spawn(async move {
                    if let Err(error) = serve(socket, &seen).await {
                        eprintln!("a browser left before its reply: {error}");
                    }
                });
            }
            Err(error) => return error,
        }
    }
}

async fn serve(mut socket: TcpStream, seen: &watch::Sender<Seen>) -> io::Result<()> {
    let Some(request) = receive(&mut socket).await? else {
        return Ok(());
    };
    let path = request.path.split('?').next().unwrap_or_default();
    let mut parts = path.trim_matches('/').splitn(3, '/');
    let (system, scenario) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let rest = parts.next().unwrap_or("");
    let reply = match (request.method.as_str(), rest) {
        ("POST", "submit") => {
            let sent = Sent::read(path, &request.content_type, &request.body);
            seen.send_modify(|seen| seen.sent.push(sent));
            match scenario {
                "held" => return hold(socket).await,
                "broken" => {
                    let words = "Internal Server Error";
                    Reply::new("500 Internal Server Error", "text/plain", words)
                }
                _ if system == "lever" => Reply {
                    location: Some(format!("/{system}/{scenario}/jobs/1/{}", lands(scenario))),
                    ..Reply::new("303 See Other", "text/plain", "")
                },
                _ => Reply::new("200 OK", "application/json", "{}"),
            }
        }
        ("POST", _) => {
            seen.send_modify(|seen| seen.parsed += 1);
            Reply::new("200 OK", "application/json", "{}")
        }
        _ if system == "favicon.ico" => Reply::new("404 Not Found", "text/plain", ""),
        _ => {
            seen.send_modify(|seen| seen.pages.push(request.path.clone()));
            page(system, scenario)
        }
    };
    let location = reply
        .location
        .map(|to| format!("location: {to}\r\n"))
        .unwrap_or_default();
    let head = format!(
        "HTTP/1.1 {}\r\ncontent-type: {}; charset=utf-8\r\n{location}content-length: {}\r\nconnection: close\r\n\r\n",
        reply.status,
        reply.kind,
        reply.body.len()
    );
    socket.write_all(head.as_bytes()).await?;
    socket.write_all(&reply.body).await?;
    socket.shutdown().await
}

fn lands(scenario: &str) -> &'static str {
    match scenario {
        "applied" => "already-received",
        "silent" => "",
        "spam" => "submit-failed",
        _ => "thanks",
    }
}

fn page(system: &str, scenario: &str) -> Reply {
    let missing = || Reply::new("404 Not Found", "text/html", "<h1>Page not found</h1>");
    if scenario == "gone"
        || !system
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return missing();
    }
    let file = |name: &str| std::fs::read_to_string(pages().join(name));
    match (file(&format!("{system}.html")), file("widgets.js")) {
        (Ok(page), Ok(widgets)) => {
            let page = page.replace("/* widgets */", &widgets);
            Reply::new("200 OK", "text/html", page)
        }
        _ => missing(),
    }
}

/// Keeps a form with no answer until the browser leaves.
async fn hold(mut socket: TcpStream) -> io::Result<()> {
    let mut nothing = [0; 1];
    socket.read(&mut nothing).await.map(drop)
}

async fn receive(socket: &mut TcpStream) -> io::Result<Option<Request>> {
    let mut reader = BufReader::new(socket);
    let mut line = String::new();
    if reader.read_line(&mut line).await? == 0 {
        return Ok(None);
    }
    let mut words = line.split(' ');
    let method = words.next().unwrap_or_default().to_owned();
    let path = words.next().unwrap_or_default().to_owned();
    let (mut length, mut content_type) = (0, String::new());
    loop {
        line.clear();
        reader.read_line(&mut line).await?;
        let Some((name, value)) = line.trim_end().split_once(": ") else {
            break;
        };
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().map_err(io::Error::other)?,
            "content-type" => content_type = value.to_owned(),
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).await?;
    Ok(Some(Request {
        method,
        path,
        content_type,
        body,
    }))
}
