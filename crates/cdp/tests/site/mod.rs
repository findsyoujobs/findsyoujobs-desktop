//! A web server for the pages of `fixtures/browser`, on this computer only.

use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;

type Submitted = Arc<Mutex<Vec<String>>>;

const TLS_HANDSHAKE: u8 = 22;

/// The server ends when this drops.
pub struct Site {
    port: u16,
    submitted: Submitted,
    /// How many requests came for `/never`, which gets no answer.
    pub held: watch::Sender<usize>,
    server: JoinHandle<()>,
}

impl Drop for Site {
    fn drop(&mut self) {
        self.server.abort();
    }
}

impl Site {
    pub async fn start() -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let submitted = Submitted::default();
        let held = watch::Sender::new(0);
        let (log, holds) = (submitted.clone(), held.clone());
        let server = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let (log, holds) = (log.clone(), holds.clone());
                tokio::spawn(async move {
                    if let Err(error) = answer(stream, &log, &holds).await {
                        eprintln!("the browser left before the answer: {error}");
                    }
                });
            }
        });
        Ok(Self {
            port,
            submitted,
            held,
            server,
        })
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}/{path}", self.port)
    }

    /// The form of each submit the server got: `name=value` lines, and `name=file name, its size`.
    pub fn submitted(&self) -> Vec<String> {
        let submitted = self.submitted.lock();
        submitted.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

pub fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/browser")
        .join(name)
}

async fn answer(
    stream: TcpStream,
    submitted: &Submitted,
    held: &watch::Sender<usize>,
) -> io::Result<()> {
    let mut stream = BufReader::new(stream);
    if stream.fill_buf().await?.first() == Some(&TLS_HANDSHAKE) {
        return stream
            .write_all(b"HTTP/1.1 400 This port speaks HTTP\r\n\r\n")
            .await;
    }
    let mut request = String::new();
    stream.read_line(&mut request).await?;
    let mut length = 0;
    loop {
        let mut header = String::new();
        stream.read_line(&mut header).await?;
        let header = header.trim_end().to_ascii_lowercase();
        if header.is_empty() {
            break;
        }
        if let Some(value) = header.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).await?;
    let path = request.split(' ').nth(1).unwrap_or("/");
    let path = path.split('?').next().unwrap_or_default();
    let (status, extra, page) = match path {
        "/never" => {
            held.send_modify(|held| *held += 1);
            stream.read_u8().await?;
            return Ok(());
        }
        "/submit" => {
            let form = form(&body);
            let page = format!(
                "<!doctype html><meta charset=utf-8><title>Thank you</title><h1 id=confirmation>Application received</h1><pre id=received>{form}</pre>"
            );
            let submitted = submitted.lock();
            submitted.unwrap_or_else(PoisonError::into_inner).push(form);
            ("200 OK", "", page.into_bytes())
        }
        "/moved" => ("302 Found", "Location: /blur.html\r\n", vec![]),
        "/status-999" => ("999 Go Away", "", b"no".to_vec()),
        "/empty-500" => ("500 Broken", "", vec![]),
        "/report.pdf" => (
            "200 OK",
            "Content-Disposition: attachment; filename=\"report.pdf\"\r\n",
            b"not really a PDF".to_vec(),
        ),
        "/stuck.html" => (
            "200 OK",
            "",
            b"<!doctype html><title>stuck</title><p id=there>there</p><img src=/never>".to_vec(),
        ),
        "/slow-form.html" => (
            "200 OK",
            "",
            b"<!doctype html><title>slow</title><form method=post action=/never><button id=send>Send</button></form>".to_vec(),
        ),
        "/script-moves.html" => (
            "200 OK",
            "",
            b"<!doctype html><script>location.replace('/blur.html')</script><img src=/never>"
                .to_vec(),
        ),
        "/download.html" => (
            "200 OK",
            "",
            b"<!doctype html><title>download</title><a id=get href=/report.pdf>Get</a>".to_vec(),
        ),
        _ => match std::fs::read(fixture(path.trim_start_matches('/'))) {
            Ok(page) => ("200 OK", "", page),
            Err(_) => ("404 Not Found", "", b"no such page".to_vec()),
        },
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n",
        page.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(&page).await?;
    stream.shutdown().await
}

fn form(body: &[u8]) -> String {
    let body: String = body.iter().copied().map(char::from).collect();
    let text = |value: &str| {
        let bytes = value.chars().filter_map(|byte| u8::try_from(byte).ok());
        String::from_utf8_lossy(&bytes.collect::<Vec<_>>()).into_owned()
    };
    let Some(boundary) = body.lines().next() else {
        return String::new();
    };
    let quoted = |head: &str, key: &str| {
        let after = head.split(&format!("; {key}=\"")).nth(1)?;
        after.split('"').next().map(str::to_owned)
    };
    let fields = body.split(boundary).filter_map(|part| {
        let (head, value) = part.split_once("\r\n\r\n")?;
        let value = value.strip_suffix("\r\n").unwrap_or(value);
        let name = quoted(head, "name")?;
        Some(match quoted(head, "filename") {
            Some(file) => format!("{name}={file}, {} bytes", value.chars().count()),
            None => format!("{name}={}", text(value)),
        })
    });
    fields.collect::<Vec<_>>().join("\n")
}
