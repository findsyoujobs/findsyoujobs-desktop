//! 1 mailbox over IMAP and TLS. The app sends only `LOGIN`, `LIST`, `EXAMINE`, `UID SEARCH`,
//! `UID FETCH` with `BODY.PEEK` and `LOGOUT`, so nothing in the mailbox changes, not even which mail
//! is unread.

use std::sync::Arc;

use async_imap::error::Error as ImapError;
use async_imap::imap_proto::NameAttribute;
use async_imap::{Client, Session};
use futures_util::TryStreamExt;
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use rustls_platform_verifier::BuilderVerifierExt;
use time::OffsetDateTime;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

use crate::mailbox::{Failure, Folder, Holds, Listed, Part};
use crate::message::{Headers, Mail};

/// The first part of a mail that the app reads. The words come before any attached file.
const MOST_BYTES: u32 = 512 * 1024;
/// How many headers the app asks for at once.
const AT_ONCE: usize = 200;

impl From<ImapError> for Failure {
    fn from(error: ImapError) -> Self {
        match error {
            ImapError::Io(why) => Self::Unreachable(why.to_string()),
            ImapError::ConnectionLost => Self::Unreachable("the connection broke off".to_owned()),
            ImapError::No(_) => Self::Unreadable("it said no to a command".to_owned()),
            ImapError::Bad(_) => Self::Unreadable("it did not know a command".to_owned()),
            _ => Self::Unreadable("it is not IMAP".to_owned()),
        }
    }
}

/// Which certificates of a mail server the app accepts.
#[derive(Clone)]
pub struct Trust(Arc<ClientConfig>);

impl Trust {
    /// Those that the operating system accepts.
    pub fn system() -> Result<Self, Failure> {
        let broken = |error: rustls::Error| Failure::Unreachable(error.to_string());
        let config = ClientConfig::builder_with_provider(ring())
            .with_safe_default_protocol_versions()
            .and_then(BuilderVerifierExt::with_platform_verifier)
            .map_err(broken)?;
        Ok(Self(Arc::new(config.with_no_client_auth())))
    }

    /// Only those of 1 authority, for a mail server of a test.
    #[cfg(feature = "test-seams")]
    pub fn only(authority: &[u8]) -> Result<Self, Failure> {
        let broken = |error: rustls::Error| Failure::Unreachable(error.to_string());
        let mut roots = rustls::RootCertStore::empty();
        roots.add(authority.to_vec().into()).map_err(broken)?;
        let config = ClientConfig::builder_with_provider(ring())
            .with_safe_default_protocol_versions()
            .map_err(broken)?;
        Ok(Self(Arc::new(
            config.with_root_certificates(roots).with_no_client_auth(),
        )))
    }
}

#[expect(
    deprecated,
    reason = "the app's TLS uses ring, and rustls marks it for having no post-quantum keys"
)]
fn ring() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// Where a mailbox is, and who signs in.
#[derive(Clone)]
pub struct SignIn {
    pub host: String,
    pub port: u16,
    pub address: String,
    pub password: String,
}

/// Whether a server that refused a sign-in says that the password is not why (RFC 5530).
fn is_busy(answer: &str) -> bool {
    ["[UNAVAILABLE]", "[INUSE]", "[LIMIT]", "[SERVERBUG]"]
        .iter()
        .any(|code| answer.contains(code))
}

/// A day as IMAP writes it, such as `1-Dec-2026`.
fn day(at: i64) -> Result<String, Failure> {
    let time = OffsetDateTime::from_unix_timestamp(at.div_euclid(1_000))
        .map_err(|error| Failure::Unreadable(error.to_string()))?;
    let month = time.month().to_string();
    Ok(format!("{}-{}-{}", time.day(), &month[..3], time.year()))
}

/// The name of a folder as the candidate knows it. IMAP writes a letter outside ASCII as UTF-16 in
/// base 64, between `&` and `-` (RFC 3501, section 5.1.3).
pub fn label(name: &str) -> String {
    let mut label = String::new();
    let mut rest = name;
    while let Some((plain, coded)) = rest.split_once('&') {
        let Some((coded, after)) = coded.split_once('-') else {
            return name.to_owned();
        };
        label.push_str(plain);
        match decoded(coded) {
            Some(_) if coded.is_empty() => label.push('&'),
            Some(letters) => label.push_str(&letters),
            None => return name.to_owned(),
        }
        rest = after;
    }
    label + rest
}

/// The UIDVALIDITY and the uid in the id of a mail, which is also the cursor after it.
fn numbers(id: &str) -> Option<(u32, u32)> {
    let (validity, uid) = id.split_once(':')?;
    Some((validity.parse().ok()?, uid.parse().ok()?))
}

fn decoded(coded: &str) -> Option<String> {
    const DIGITS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+,";
    let (mut units, mut held, mut bits) = (Vec::new(), 0_u32, 0);
    for digit in coded.chars() {
        held = (held << 6) | u32::try_from(DIGITS.find(digit)?).ok()?;
        bits += 6;
        if bits >= 16 {
            bits -= 16;
            units.push(u16::try_from(held >> bits).ok()?);
            held &= (1 << bits) - 1;
        }
    }
    String::from_utf16(&units).ok()
}

/// A mailbox that the app signed in to.
pub struct Mailbox {
    session: Session<TlsStream<TcpStream>>,
    /// The folder that is open, and its UIDVALIDITY.
    opened: Option<(String, u32)>,
}

impl Mailbox {
    /// Connects over TLS and signs in, 1 time.
    pub async fn open(trust: &Trust, sign_in: &SignIn) -> Result<Self, Failure> {
        let unreachable = |error: std::io::Error| Failure::Unreachable(error.to_string());
        let name = ServerName::try_from(sign_in.host.clone())
            .map_err(|_| Failure::Unreachable("its name is no host name".to_owned()))?;
        let stream = TcpStream::connect((sign_in.host.as_str(), sign_in.port))
            .await
            .map_err(unreachable)?;
        let stream = TlsConnector::from(Arc::clone(&trust.0))
            .connect(name, stream)
            .await
            .map_err(unreachable)?;
        let mut client = Client::new(stream);
        if client.read_response().await.map_err(unreachable)?.is_none() {
            return Err(Failure::Unreachable("it said nothing".to_owned()));
        }
        match client.login(&sign_in.address, &sign_in.password).await {
            Ok(session) => Ok(Self {
                session,
                opened: None,
            }),
            Err((ImapError::No(why), _)) if is_busy(&why) => {
                Err(Failure::Unreachable("it takes no sign-in now".to_owned()))
            }
            Err((ImapError::No(_), _)) => Err(Failure::Refused),
            Err((error, _)) => Err(error.into()),
        }
    }

    /// Every folder that holds mail.
    pub async fn folders(&mut self) -> Result<Vec<Folder>, Failure> {
        let names = self.session.list(Some(""), Some("*")).await?;
        let names: Vec<_> = names.try_collect().await?;
        let folder = |attributes: &[NameAttribute<'_>], name: &str| {
            let has = |attribute: NameAttribute<'_>| attributes.contains(&attribute);
            let holds = if has(NameAttribute::All) {
                Holds::All
            } else if has(NameAttribute::Junk) {
                Holds::Junk
            } else if has(NameAttribute::Sent)
                || has(NameAttribute::Drafts)
                || has(NameAttribute::Trash)
            {
                Holds::Own
            } else {
                Holds::Mail
            };
            (!has(NameAttribute::NoSelect)).then(|| Folder {
                name: name.to_owned(),
                holds,
            })
        };
        Ok(names
            .iter()
            .filter_map(|name| folder(name.attributes(), name.name()))
            .collect())
    }

    /// Opens a folder read-only, and returns its UIDVALIDITY. A new value means that every uid the
    /// app knows of the folder is worth nothing.
    async fn examine(&mut self, folder: &str) -> Result<u32, Failure> {
        if let Some((name, validity)) = &self.opened
            && name == folder
        {
            return Ok(*validity);
        }
        let validity = self.session.examine(folder).await?.uid_validity;
        let validity = validity
            .ok_or_else(|| Failure::Unreadable("the folder has no UIDVALIDITY".to_owned()))?;
        self.opened = Some((folder.to_owned(), validity));
        Ok(validity)
    }

    /// The mail of a folder after `from`, the lowest uid first. With no `from`, or one from before
    /// the folder got a new UIDVALIDITY, that which came since the day of `since`, in milliseconds
    /// since 1970, UTC.
    pub async fn newer(
        &mut self,
        folder: &str,
        from: Option<&str>,
        since: i64,
    ) -> Result<Part, Failure> {
        let validity = self.examine(folder).await?;
        let last = from
            .and_then(numbers)
            .filter(|(known, _)| *known == validity)
            .map(|(_, last)| last);
        let query = match last {
            Some(last) => format!("UID {}:*", last.saturating_add(1)),
            None => format!("SINCE {}", day(since)?),
        };
        let found = self.session.uid_search(query).await?;
        let mut uids: Vec<u32> = found
            .into_iter()
            .filter(|uid| last.is_none_or(|last| *uid > last))
            .collect();
        uids.sort_unstable();
        let has_more = uids.len() > AT_ONCE;
        uids.truncate(AT_ONCE);
        let Some(last) = uids.last() else {
            return Ok(Part::default());
        };
        let cursor = format!("{validity}:{last}");
        Ok(Part {
            listed: self.headers(validity, &uids).await?,
            next: has_more.then(|| cursor.clone()),
            cursor: Some(cursor),
        })
    }

    /// The headers of these mails, the lowest uid first. A mail that is gone is left out.
    async fn headers(&mut self, validity: u32, uids: &[u32]) -> Result<Vec<Listed>, Failure> {
        let uids: Vec<String> = uids.iter().map(u32::to_string).collect();
        let query = "(UID INTERNALDATE BODY.PEEK[HEADER.FIELDS (FROM SUBJECT MESSAGE-ID)])";
        let fetched = self.session.uid_fetch(uids.join(","), query).await?;
        let mut fetched: Vec<_> = fetched.try_collect().await?;
        fetched.sort_unstable_by_key(|fetch| fetch.uid);
        fetched
            .iter()
            .filter_map(|fetch| Some((fetch.uid?, fetch)))
            .map(|(uid, fetch)| {
                let date = fetch
                    .internal_date()
                    .ok_or_else(|| Failure::Unreadable("a mail has no INTERNALDATE".to_owned()))?;
                Ok(Listed {
                    id: format!("{validity}:{uid}"),
                    received_at: date.timestamp_millis(),
                    headers: Headers::read(fetch.header().unwrap_or_default()),
                })
            })
            .collect()
    }

    /// 1 whole mail, or `None` when it is gone.
    pub async fn mail(&mut self, folder: &str, id: &str) -> Result<Option<Mail>, Failure> {
        let validity = self.examine(folder).await?;
        let Some((_, uid)) = numbers(id).filter(|(known, _)| *known == validity) else {
            return Ok(None);
        };
        let query = format!("(UID BODY.PEEK[]<0.{MOST_BYTES}>)");
        let fetched = self.session.uid_fetch(uid.to_string(), query).await?;
        let fetched: Vec<_> = fetched.try_collect().await?;
        let found = fetched.iter().find(|fetch| fetch.uid == Some(uid));
        Ok(found.and_then(|fetch| fetch.body()).map(Mail::read))
    }

    pub async fn close(mut self) -> Result<(), Failure> {
        Ok(self.session.logout().await?)
    }
}
