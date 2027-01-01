//! A web server for the pages of `fixtures/browser`, on this computer only.

use std::io;
use std::path::PathBuf;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, copy, sink};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;

const TLS_HANDSHAKE: u8 = 22;

/// The server ends when this drops.
pub struct Site {
    port: u16,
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
        let held = watch::Sender::new(0);
        let holds = held.clone();
        let server = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let holds = holds.clone();
                tokio::spawn(async move {
                    if let Err(error) = answer(stream, &holds).await {
                        eprintln!("the browser left before the answer: {error}");
                    }
                });
            }
        });
        Ok(Self { port, held, server })
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}/{path}", self.port)
    }
}

pub fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/browser")
        .join(name)
}

async fn answer(stream: TcpStream, held: &watch::Sender<usize>) -> io::Result<()> {
    let mut stream = BufReader::new(stream);
    if stream.fill_buf().await?.first() == Some(&TLS_HANDSHAKE) {
        return stream
            .write_all(b"HTTP/1.1 400 This port speaks HTTP\r\n\r\n")
            .await;
    }
    let mut request = String::new();
    stream.read_line(&mut request).await?;
    let mut header = String::new();
    while stream.read_line(&mut header).await? > "\r\n".len() {
        header.clear();
    }
    let path = request.split(' ').nth(1).unwrap_or("/");
    let path = path.split('?').next().unwrap_or_default();
    let (status, extra, page) = match path {
        "/never" => {
            held.send_modify(|held| *held += 1);
            copy(&mut stream, &mut sink()).await?;
            return Ok(());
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
        "/agent.js" => (
            "200 OK",
            "",
            b"onmessage = ({ ports }) => ports[0].postMessage(navigator.userAgent)".to_vec(),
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
    let kind = match path.ends_with(".js") {
        true => "javascript",
        false => "html",
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/{kind}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n",
        page.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(&page).await?;
    stream.shutdown().await
}
