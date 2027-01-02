//! An HTTPS server for tests that stands in for the API of a mail provider. It answers JSON alone:
//! the page where a candidate says yes is not here, so a test says it for them.

pub mod google;
pub mod microsoft;

use std::collections::HashMap;
use std::error::Error;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;

use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, DnType, IsCa, KeyPair};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::pki_types::PrivateKeyDer;
use url::{Url, form_urlencoded};

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

#[derive(Clone, Debug, Default)]
pub struct Request {
    pub method: String,
    /// The path with its question.
    pub path: String,
    pub token: Option<String>,
    /// How the app wants the answer.
    pub prefer: Option<String>,
    pub form: HashMap<String, String>,
}

impl Request {
    /// Each value of a parameter of the path.
    pub fn all(&self, name: &str) -> Vec<String> {
        let (_, query) = self.path.split_once('?').unwrap_or_default();
        let pairs = form_urlencoded::parse(query.as_bytes());
        let named = pairs.filter(|(key, _)| key == name);
        named.map(|(_, value)| value.into_owned()).collect()
    }

    pub fn value(&self, name: &str) -> Option<String> {
        self.all(name).pop()
    }

    pub fn field(&self, name: &str) -> &str {
        self.form.get(name).map_or("", String::as_str)
    }
}

pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Answer {
    pub fn json(status: u16, body: &serde_json::Value) -> Self {
        Self {
            status,
            body: body.to_string().into_bytes(),
        }
    }
}

type Respond = dyn Fn(&Request) -> Answer + Send + Sync;

pub struct Server {
    address: SocketAddr,
    authority: Vec<u8>,
}

impl Server {
    pub async fn start(
        respond: impl Fn(&Request) -> Answer + Send + Sync + 'static,
    ) -> Outcome<Self> {
        let mut authority = CertificateParams::default();
        authority.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let name = "findsyoujobs test web authority";
        authority.distinguished_name.push(DnType::CommonName, name);
        let authority = CertifiedIssuer::self_signed(authority, KeyPair::generate()?)?;
        let key = KeyPair::generate()?;
        let names = vec![Ipv4Addr::LOCALHOST.to_string()];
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
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let address = listener.local_addr()?;
        let tls = TlsAcceptor::from(Arc::new(config));
        let respond: Arc<Respond> = Arc::new(respond);
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let (tls, respond) = (tls.clone(), Arc::clone(&respond));
                tokio::spawn(async move {
                    if let Err(error) = serve(stream, tls, respond.as_ref()).await {
                        eprintln!("the test server lost a connection: {error}");
                    }
                });
            }
        });
        Ok(Self {
            address,
            authority: authority.der().to_vec(),
        })
    }

    pub fn url(&self, path: &str) -> Outcome<Url> {
        Ok(Url::parse(&format!("https://{}/{path}", self.address))?)
    }

    /// The certificate, as DER, that a client has to trust.
    pub fn authority(&self) -> &[u8] {
        &self.authority
    }
}

async fn serve(stream: TcpStream, tls: TlsAcceptor, respond: &Respond) -> io::Result<()> {
    let mut stream = tls.accept(stream).await?;
    let mut bytes = Vec::new();
    let head = loop {
        if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
            break end;
        }
        if stream.read_buf(&mut bytes).await? == 0 {
            return Ok(());
        }
    };
    let text = String::from_utf8_lossy(&bytes[..head]).into_owned();
    let named = |name: &str| {
        let mut lines = text.lines().filter_map(|line| line.split_once(": "));
        lines.find_map(|(key, value)| key.eq_ignore_ascii_case(name).then(|| value.to_owned()))
    };
    let length = named("content-length").and_then(|length| length.parse().ok());
    while bytes.len() < head + 4 + length.unwrap_or(0) {
        if stream.read_buf(&mut bytes).await? == 0 {
            return Ok(());
        }
    }
    let mut first = text.split(' ').map(str::to_owned);
    let answer = respond(&Request {
        method: first.next().unwrap_or_default(),
        path: first.next().unwrap_or_default(),
        token: named("authorization").and_then(|it| Some(it.strip_prefix("Bearer ")?.to_owned())),
        prefer: named("prefer"),
        form: form_urlencoded::parse(&bytes[head + 4..])
            .into_owned()
            .collect(),
    });
    let (status, length) = (answer.status, answer.body.len());
    let head = format!(
        "HTTP/1.1 {status} Test\r\ncontent-type: application/json\r\ncontent-length: {length}\r\n\
         connection: close\r\n\r\n"
    );
    stream
        .write_all(&[head.as_bytes(), &answer.body].concat())
        .await?;
    stream.shutdown().await
}
