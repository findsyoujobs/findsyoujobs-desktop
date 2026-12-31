use std::collections::HashMap;
use std::error::Error;
use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, PoisonError};

use findsyoujobs_sources::http::{Http, Network, is_public};
use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, DnType, IsCa, KeyPair};
use reqwest::Certificate;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, watch};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::pki_types::PrivateKeyDer;

#[derive(Clone, Debug, Default)]
pub struct Request {
    pub method: String,
    pub host: String,
    pub path: String,
    pub headers: HashMap<String, String>,
    pub body: String,
}

pub enum Answer {
    Whole(Vec<u8>),
    After(Arc<Notify>, Vec<u8>),
    Stuck(Vec<u8>, Arc<Notify>),
}

pub fn reply(status: u16, headers: &[(&str, &str)], body: &[u8]) -> Answer {
    let mut head = format!("HTTP/1.1 {status} Test\r\nconnection: close\r\n");
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("content-length: {}\r\n\r\n", body.len()));
    Answer::Whole([head.as_bytes(), body].concat())
}

pub fn ok(body: &str) -> Answer {
    reply(200, &[], body.as_bytes())
}

pub fn redirect(to: &str) -> Answer {
    reply(302, &[("location", to)], b"")
}

type Respond = dyn Fn(&Request) -> Answer + Send + Sync;

pub struct Server {
    pub address: SocketAddr,
    pub seen: watch::Sender<Vec<Request>>,
    connections: Arc<Mutex<usize>>,
    roots: Vec<Certificate>,
}

impl Server {
    pub async fn plain(
        respond: impl Fn(&Request) -> Answer + Send + Sync + 'static,
    ) -> io::Result<Server> {
        Server::start(None, Vec::new(), Arc::new(respond)).await
    }

    pub async fn tls(
        hosts: &[&str],
        respond: impl Fn(&Request) -> Answer + Send + Sync + 'static,
    ) -> Result<Server, Box<dyn Error>> {
        let mut authority = CertificateParams::default();
        authority.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        authority
            .distinguished_name
            .push(DnType::CommonName, "findsyoujobs test authority");
        let authority = CertifiedIssuer::self_signed(authority, KeyPair::generate()?)?;
        let key = KeyPair::generate()?;
        let names: Vec<String> = hosts.iter().map(ToString::to_string).collect();
        let certificate = CertificateParams::new(names)?.signed_by(&key, &authority)?;
        #[expect(
            deprecated,
            reason = "the client uses ring, and rustls marks it for having no post-quantum keys"
        )]
        let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(
                vec![certificate.der().clone()],
                PrivateKeyDer::try_from(key.serialize_der())?,
            )?;
        let roots = vec![Certificate::from_der(authority.der())?];
        Ok(Server::start(
            Some(TlsAcceptor::from(Arc::new(config))),
            roots,
            Arc::new(respond),
        )
        .await?)
    }

    async fn start(
        tls: Option<TlsAcceptor>,
        roots: Vec<Certificate>,
        respond: Arc<Respond>,
    ) -> io::Result<Server> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let seen = watch::Sender::default();
        let connections = Arc::new(Mutex::new(0));
        let (log, count) = (seen.clone(), connections.clone());
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                *count.lock().unwrap_or_else(PoisonError::into_inner) += 1;
                tokio::spawn(serve(stream, tls.clone(), log.clone(), respond.clone()));
            }
        });
        Ok(Server {
            address,
            seen,
            connections,
            roots,
        })
    }

    pub fn seen(&self) -> Vec<Request> {
        self.seen.borrow().clone()
    }

    pub fn paths(&self) -> Vec<String> {
        self.seen()
            .into_iter()
            .map(|request| request.path)
            .collect()
    }

    pub fn connections(&self) -> usize {
        *self
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn network(&self) -> Network {
        let server = self.address;
        Network {
            lookup: Arc::new(move |name| {
                Box::pin(async move {
                    match name.as_str() {
                        "inside.example" => Ok(vec![SocketAddr::from(([192, 168, 1, 1], 0))]),
                        "half.example" => Ok(vec![
                            SocketAddr::from(([1, 1, 1, 1], 0)),
                            SocketAddr::from(([10, 0, 0, 5], 0)),
                        ]),
                        "missing.example" => Err(io::Error::other("no such name")),
                        "empty.example" => Ok(Vec::new()),
                        _ => Ok(vec![server]),
                    }
                })
            }),
            may_reach: Arc::new(move |address| address == server || is_public(address.ip())),
            roots: self.roots.clone(),
            pause_ms: 0..=0,
            ..Network::default()
        }
    }

    pub fn http(&self) -> Result<Http, Box<dyn Error>> {
        Ok(Http::with(self.network())?)
    }
}

async fn serve(
    stream: TcpStream,
    tls: Option<TlsAcceptor>,
    log: watch::Sender<Vec<Request>>,
    respond: Arc<Respond>,
) {
    let served = match tls {
        Some(tls) => match tls.accept(stream).await {
            Ok(stream) => answer(stream, &log, respond.as_ref()).await,
            Err(refused) => Err(refused),
        },
        None => answer(stream, &log, respond.as_ref()).await,
    };
    if let Err(broken) = served {
        eprintln!("the test server lost a connection: {broken}");
    }
}

async fn answer(
    mut stream: impl AsyncRead + AsyncWrite + Unpin,
    log: &watch::Sender<Vec<Request>>,
    respond: &Respond,
) -> io::Result<()> {
    let request = read(&mut stream).await?;
    log.send_modify(|seen| seen.push(request.clone()));
    eprintln!("ASKED {} {} {}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis(), request.host, request.path);
    if let Some(wait) = std::env::var("TRACE_WAIT").ok().and_then(|wait| wait.parse().ok()) { tokio::time::sleep(std::time::Duration::from_millis(wait)).await; }
    match respond(&request) {
        Answer::Whole(bytes) => stream.write_all(&bytes).await?,
        Answer::After(released, bytes) => {
            released.notified().await;
            stream.write_all(&bytes).await?;
        }
        Answer::Stuck(bytes, sent) => {
            stream.write_all(&bytes).await?;
            stream.flush().await?;
            sent.notify_one();
            stream.read_to_end(&mut Vec::new()).await?;
        }
    }
    stream.shutdown().await
}

async fn read(stream: &mut (impl AsyncRead + Unpin)) -> io::Result<Request> {
    let mut bytes = Vec::new();
    let head = loop {
        if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
            break end;
        }
        if stream.read_buf(&mut bytes).await? == 0 {
            return Err(io::Error::other("the client closed before a whole request"));
        }
    };
    let text = String::from_utf8_lossy(&bytes[..head]).into_owned();
    let mut lines = text.lines();
    let mut first = lines.next().unwrap_or_default().split(' ');
    let headers: HashMap<String, String> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_ascii_lowercase(), value.trim().to_string()))
        .collect();
    let length: usize = headers
        .get("content-length")
        .and_then(|text| text.parse().ok())
        .unwrap_or(0);
    while bytes.len() < head + 4 + length {
        if stream.read_buf(&mut bytes).await? == 0 {
            return Err(io::Error::other("the client closed before a whole body"));
        }
    }
    Ok(Request {
        method: first.next().unwrap_or_default().to_string(),
        path: first.next().unwrap_or_default().to_string(),
        host: headers.get("host").cloned().unwrap_or_default(),
        body: String::from_utf8_lossy(&bytes[head + 4..]).into_owned(),
        headers,
    })
}
