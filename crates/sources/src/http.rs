use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::future::Future;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::ops::RangeInclusive;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{ACCEPT, ACCEPT_LANGUAGE, RETRY_AFTER, USER_AGENT};
use reqwest::redirect::Policy;
use reqwest::{Certificate, Client, RequestBuilder, StatusCode};
use rustls::crypto::CryptoProvider;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc2822;
use tokio::time::Instant;
use url::{Host, Url};

const TIMEOUT: Duration = Duration::from_secs(20);
const MOST_BYTES: usize = 20 * 1024 * 1024;
const MOST_REDIRECTS: usize = 5;
const COOL_DOWN: Duration = Duration::from_secs(60);
const LONGEST_COOL_DOWN: Duration = Duration::from_secs(15 * 60);
const APP: &str = concat!("findsyoujobs/", env!("CARGO_PKG_VERSION"));
const BROWSER: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 \
                       (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36";
const BROWSER_ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";

/// Why a source could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceError {
    BadUrl {
        url: String,
        reason: String,
    },
    NotPublic {
        host: String,
    },
    TooManyRedirects {
        url: String,
    },
    Timeout {
        url: String,
    },
    Unreachable {
        url: String,
        reason: String,
    },
    TooLarge {
        url: String,
    },
    NotText {
        url: String,
    },
    RateLimited {
        host: String,
        retry_after: Duration,
    },
    CoolingDown {
        host: String,
        left: Duration,
    },
    Status {
        url: String,
        status: u16,
    },
    UnknownBoard {
        url: String,
    },
    BoardClosed {
        url: String,
    },
    /// The board wants a sign-in or a check at this address, in place of its own page.
    Walled {
        url: String,
    },
    /// The board no longer has this posting.
    PostingGone {
        url: String,
    },
    BadReply {
        url: String,
        reason: String,
    },
    /// The board listed jobs, and the app can't read 1 of them.
    NoneReadable {
        url: String,
        listed: usize,
        /// Why it can't read the first.
        reason: String,
    },
    /// The board has more jobs than it listed.
    Incomplete {
        url: String,
        listed: usize,
    },
    /// The app has no Chrome to read the board in.
    NoChrome {
        why: NoChrome,
        reason: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoChrome {
    Missing,
    TooOld,
    NotStarted,
}

impl fmt::Display for SourceError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SourceError::BadUrl { url, reason } => {
                write!(out, "{url} is not a web address: {reason}")
            }
            SourceError::NotPublic { host } => write!(out, "{host} is not on the public internet"),
            SourceError::TooManyRedirects { url } => {
                write!(out, "{url} redirected more than {MOST_REDIRECTS} times")
            }
            SourceError::Timeout { url } => {
                write!(out, "{url} took too long")
            }
            SourceError::Unreachable { url, reason } => {
                write!(out, "{url} could not be read: {reason}")
            }
            SourceError::TooLarge { url } => write!(out, "{url} sent more than 20 MB"),
            SourceError::Walled { url } => {
                write!(out, "the board wants a sign-in or a check at {url}")
            }
            SourceError::NotText { url } => write!(out, "{url} sent bytes that are not UTF-8 text"),
            SourceError::RateLimited { host, retry_after } => {
                write!(
                    out,
                    "{host} asked for a pause of {} seconds",
                    whole_seconds(*retry_after)
                )
            }
            SourceError::CoolingDown { host, left } => {
                write!(
                    out,
                    "{host} was skipped: its pause lasts {} more seconds",
                    whole_seconds(*left)
                )
            }
            SourceError::Status { url, status } => {
                write!(out, "{url} answered with status {status}")
            }
            SourceError::UnknownBoard { url } => {
                write!(out, "{url} is not a job board the app can read")
            }
            SourceError::BoardClosed { url } => write!(out, "{url} is closed or does not exist"),
            SourceError::PostingGone { url } => write!(out, "{url} is no longer on its board"),
            SourceError::BadReply { url, reason } => {
                write!(out, "{url} sent a reply the app can't read: {reason}")
            }
            SourceError::NoneReadable {
                url,
                listed,
                reason,
            } => write!(
                out,
                "{url} listed {listed} jobs and the app can read none of them: {reason}"
            ),
            SourceError::Incomplete { url, listed } => {
                write!(out, "{url} listed {listed} jobs and has more")
            }
            SourceError::NoChrome { reason, .. } => out.write_str(reason),
        }
    }
}

impl Error for SourceError {}

impl SourceError {
    /// Whether the same request can get a better answer a few minutes later.
    pub fn may_pass(&self) -> bool {
        matches!(
            self,
            SourceError::Timeout { .. }
                | SourceError::Unreachable { .. }
                | SourceError::RateLimited { .. }
                | SourceError::CoolingDown { .. }
                | SourceError::Status { .. }
                | SourceError::NotText { .. }
                | SourceError::BadReply { .. }
        )
    }

    /// How long the host still asks the app to leave it alone.
    pub fn pause(&self) -> Duration {
        match self {
            SourceError::RateLimited { retry_after, .. } => *retry_after,
            SourceError::CoolingDown { left, .. } => *left,
            _ => Duration::ZERO,
        }
    }
}

fn whole_seconds(time: Duration) -> u64 {
    time.as_millis().div_ceil(1000) as u64
}

/// Who a request says it comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    /// The app and its version, for an API that serves programs.
    App,
    /// A desktop browser, for a search page that serves people.
    Browser,
}

/// A page, with the address that served it after any redirect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub url: Url,
    pub body: String,
}

pub type Lookup = dyn Fn(String) -> Pin<Box<dyn Future<Output = io::Result<Vec<SocketAddr>>> + Send>>
    + Send
    + Sync;
pub type MayReach = dyn Fn(SocketAddr) -> bool + Send + Sync;
pub type Now = dyn Fn() -> Instant + Send + Sync;

/// What [`Http`] takes from the machine it runs on. A test replaces a part of it to serve pages itself.
#[derive(Clone)]
pub struct Network {
    pub lookup: Arc<Lookup>,
    pub may_reach: Arc<MayReach>,
    /// Certificate authorities trusted beside the operating system's own.
    pub roots: Vec<Certificate>,
    pub pause_ms: RangeInclusive<u64>,
    /// How long a whole answer may take.
    pub timeout: Duration,
    /// The time that the pause of a host counts by.
    pub now: Arc<Now>,
}

impl Default for Network {
    fn default() -> Network {
        Network {
            lookup: Arc::new(|name| {
                Box::pin(async move { Ok(tokio::net::lookup_host((name, 0)).await?.collect()) })
            }),
            may_reach: Arc::new(|address| is_public(address.ip())),
            roots: Vec::new(),
            pause_ms: 300..=900,
            timeout: TIMEOUT,
            now: Arc::new(Instant::now),
        }
    }
}

impl Resolve for Network {
    fn resolve(&self, name: Name) -> Resolving {
        let network = self.clone();
        Box::pin(async move {
            let found = (network.lookup)(name.as_str().to_string()).await?;
            if !found.iter().all(|address| (network.may_reach)(*address)) {
                return Err(SourceError::NotPublic {
                    host: name.as_str().to_string(),
                }
                .into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

struct Gate {
    may_reach: Arc<MayReach>,
    cooling: Mutex<HashMap<String, Instant>>,
    now: Arc<Now>,
}

impl Gate {
    fn check(&self, url: &Url) -> Result<(), SourceError> {
        let port = url.port_or_known_default().unwrap_or_default();
        let (host, open) = match url.host() {
            Some(Host::Ipv4(ip)) => (ip.to_string(), (self.may_reach)((ip, port).into())),
            Some(Host::Ipv6(ip)) => (ip.to_string(), (self.may_reach)((ip, port).into())),
            Some(Host::Domain(name)) => (
                name.to_string(),
                !name.trim_end_matches('.').ends_with(".local"),
            ),
            None => (String::new(), false),
        };
        if !open {
            return Err(SourceError::NotPublic { host });
        }
        let cooling = self.cooling.lock().unwrap_or_else(PoisonError::into_inner);
        let left = cooling
            .get(&host)
            .map(|until| until.saturating_duration_since((self.now)()));
        match left.filter(|left| !left.is_zero()) {
            Some(left) => Err(SourceError::CoolingDown { host, left }),
            None => Ok(()),
        }
    }

    fn cool(&self, host: &str, asked: Duration) {
        let until = (self.now)() + asked;
        let mut cooling = self.cooling.lock().unwrap_or_else(PoisonError::into_inner);
        let latest = cooling.entry(host.to_string()).or_insert(until);
        *latest = until.max(*latest);
    }
}

/// The 1 HTTP client every source reads through.
///
/// It reaches public addresses only, on the first request and after each redirect. It leaves a host alone for as
/// long as that host asks with a 429.
pub struct Http {
    client: Client,
    gate: Arc<Gate>,
    pause_ms: RangeInclusive<u64>,
}

impl Http {
    pub fn new() -> Result<Http, SourceError> {
        Http::with(Network::default())
    }

    pub fn with(network: Network) -> Result<Http, SourceError> {
        use_ring();
        let gate = Arc::new(Gate {
            may_reach: network.may_reach.clone(),
            cooling: Mutex::default(),
            now: network.now.clone(),
        });
        let hops = gate.clone();
        let pause_ms = network.pause_ms.clone();
        let client = Client::builder()
            .timeout(network.timeout)
            .no_proxy()
            .tls_certs_merge(network.roots.clone())
            .redirect(Policy::custom(move |hop| {
                let refused = if hop.previous().len() > MOST_REDIRECTS {
                    Err(SourceError::TooManyRedirects {
                        url: hop.previous()[0].to_string(),
                    })
                } else {
                    web_address(hop.url().as_str()).and_then(|url| hops.check(&url))
                };
                match refused {
                    Ok(()) => hop.follow(),
                    Err(why) => hop.error(why),
                }
            }))
            .dns_resolver(Arc::new(network))
            .build()
            .map_err(|broken| failure("the HTTP client", &broken))?;
        Ok(Http {
            client,
            gate,
            pause_ms,
        })
    }

    pub async fn get(&self, url: &str, agent: Agent) -> Result<Reply, SourceError> {
        let request = self.client.get(self.open(url)?);
        let request = match agent {
            Agent::App => request.header(USER_AGENT, APP),
            Agent::Browser => request
                .header(USER_AGENT, BROWSER)
                .header(ACCEPT, BROWSER_ACCEPT)
                .header(ACCEPT_LANGUAGE, "en-US,en;q=0.9"),
        };
        self.send(url, request).await
    }

    pub async fn post_json(
        &self,
        url: &str,
        body: &serde_json::Value,
    ) -> Result<Reply, SourceError> {
        self.send(
            url,
            self.client
                .post(self.open(url)?)
                .header(USER_AGENT, APP)
                .json(body),
        )
        .await
    }

    /// The wait a person would leave between 2 pages of 1 site.
    #[expect(
        clippy::disallowed_methods,
        reason = "R5.4 asks for this pause, and this is the 1 pacing function"
    )]
    pub async fn page_pause(&self) {
        tokio::time::sleep(Duration::from_millis(fastrand::u64(self.pause_ms.clone()))).await;
    }

    fn open(&self, url: &str) -> Result<Url, SourceError> {
        let url = web_address(url)?;
        self.gate.check(&url)?;
        Ok(url)
    }

    async fn send(&self, asked: &str, request: RequestBuilder) -> Result<Reply, SourceError> {
        let mut response = request
            .send()
            .await
            .map_err(|broken| failure(asked, &broken))?;
        let url = response.url().clone();
        if response.status() == StatusCode::TOO_MANY_REQUESTS {
            let host = url.host_str().unwrap_or_default().to_string();
            let header = response
                .headers()
                .get(RETRY_AFTER)
                .and_then(|value| value.to_str().ok());
            let retry_after = cool_down(header, OffsetDateTime::now_utc());
            self.gate.cool(&host, retry_after);
            return Err(SourceError::RateLimited { host, retry_after });
        }
        if !response.status().is_success() {
            return Err(SourceError::Status {
                url: asked.to_string(),
                status: response.status().as_u16(),
            });
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|broken| failure(asked, &broken))?
        {
            if bytes.len() + chunk.len() > MOST_BYTES {
                return Err(SourceError::TooLarge {
                    url: asked.to_string(),
                });
            }
            bytes.extend_from_slice(&chunk);
        }
        let body = String::from_utf8(bytes).map_err(|_| SourceError::NotText {
            url: asked.to_string(),
        })?;
        Ok(Reply { url, body })
    }
}

fn use_ring() {
    if CryptoProvider::get_default().is_none() {
        #[expect(
            deprecated,
            reason = "ring has no post-quantum keys, and the other provider, aws-lc-rs, builds C code"
        )]
        let ring = rustls::crypto::ring::default_provider();
        drop(ring.install_default());
    }
}

pub(crate) fn web_address(raw: &str) -> Result<Url, SourceError> {
    let bad = |reason: String| SourceError::BadUrl {
        url: raw.to_string(),
        reason,
    };
    let url = Url::parse(raw).map_err(|broken| bad(broken.to_string()))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(bad(format!("its scheme is {}", url.scheme())));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(bad("it carries a login".to_string()));
    }
    Ok(url)
}

fn failure(url: &str, broken: &reqwest::Error) -> SourceError {
    let mut deepest: &(dyn Error + 'static) = broken;
    while let Some(cause) = deepest.source() {
        deepest = cause;
    }
    if let Some(named) = deepest.downcast_ref::<SourceError>() {
        return named.clone();
    }
    let url = url.to_string();
    if broken.is_timeout() {
        return SourceError::Timeout { url };
    }
    SourceError::Unreachable {
        url,
        reason: deepest.to_string(),
    }
}

fn cool_down(retry_after: Option<&str>, now: OffsetDateTime) -> Duration {
    let asked = retry_after.map(str::trim).filter(|value| !value.is_empty());
    let Some(asked) = asked else {
        return COOL_DOWN;
    };
    if asked.bytes().all(|digit| digit.is_ascii_digit()) {
        let seconds = asked.parse().unwrap_or(u64::MAX);
        return Duration::from_secs(seconds).min(LONGEST_COOL_DOWN);
    }
    OffsetDateTime::parse(asked, &Rfc2822)
        .ok()
        .and_then(|until| Duration::try_from(until - now).ok())
        .map_or(COOL_DOWN, |left| left.min(LONGEST_COOL_DOWN))
}

/// True when a server on the public internet can have this address.
///
/// The refused ranges are the ones the IANA registries mark as not globally reachable:
/// <https://www.iana.org/assignments/iana-ipv4-special-registry> and
/// <https://www.iana.org/assignments/iana-ipv6-special-registry>.
pub fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => is_public_v6(ip),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    !matches!(
        ip.octets(),
        [0 | 10 | 127 | 224..=255, ..]
            | [100, 64..=127, ..]
            | [169, 254, ..]
            | [172, 16..=31, ..]
            | [192, 0, 0 | 2, _]
            | [192, 88, 99, _]
            | [192, 168, ..]
            | [198, 18 | 19, ..]
            | [198, 51, 100, _]
            | [203, 0, 113, _]
    )
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let embedded = |high: u16, low: u16| {
        let ([a, b], [c, d]) = (high.to_be_bytes(), low.to_be_bytes());
        is_public_v4(Ipv4Addr::new(a, b, c, d))
    };
    match ip.segments() {
        [0, 0, 0, 0, 0, 0xffff, high, low] | [0x64, 0xff9b, 0, 0, 0, 0, high, low] => {
            embedded(high, low)
        }
        [0x2002, high, low, ..] => embedded(high, low),
        [0x2001, 0..=0x1ff | 0xdb8, ..] | [0x3fff, 0..=0xfff, ..] => false,
        [first, ..] => (0x2000..=0x3fff).contains(&first),
    }
}
