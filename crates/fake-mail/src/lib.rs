//! A real IMAP server over TLS for tests, that stands in for the candidate's mail provider. It knows
//! only what a reader needs, answers `BAD` to anything else, and logs every command.

mod server;

use std::error::Error;
use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, DnType, IsCa, KeyPair};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::pki_types::PrivateKeyDer;

/// The host name in the certificate of every fake.
pub const HOST: &str = "localhost";

#[derive(Clone)]
struct Kept {
    uid: u32,
    received_at: i64,
    raw: Vec<u8>,
}

struct Folder {
    name: String,
    attributes: String,
    uid_validity: u32,
    next_uid: u32,
    mails: Vec<Kept>,
}

#[derive(Default)]
struct State {
    address: String,
    password: String,
    folders: Vec<Folder>,
    commands: Vec<String>,
    connections: usize,
    refusal: Option<String>,
    closed: Option<String>,
    breaks_on: Option<String>,
    held: Option<Held>,
}

/// An answer that waits until a test lets it go.
struct Held {
    command: String,
    reached: oneshot::Sender<()>,
    goes_on: oneshot::Receiver<()>,
}

/// A mailbox with an `INBOX`. It stops when the runtime that started it does.
pub struct FakeMail {
    address: SocketAddr,
    authority: Vec<u8>,
    state: Arc<Mutex<State>>,
}

fn locked(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl FakeMail {
    pub async fn start(address: &str, password: &str) -> Result<Self, Box<dyn Error>> {
        let mut authority = CertificateParams::default();
        authority.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let name = "findsyoujobs test mail authority";
        authority.distinguished_name.push(DnType::CommonName, name);
        let authority = CertifiedIssuer::self_signed(authority, KeyPair::generate()?)?;
        let key = KeyPair::generate()?;
        let names = vec![HOST.to_owned()];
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
        let listener = TcpListener::bind((HOST, 0)).await?;
        let fake = Self {
            address: listener.local_addr()?,
            authority: authority.der().to_vec(),
            state: Arc::new(Mutex::new(State {
                address: address.to_owned(),
                password: password.to_owned(),
                ..State::default()
            })),
        };
        fake.add_folder("INBOX", "");
        let acceptor = TlsAcceptor::from(Arc::new(config));
        tokio::spawn(server::listen(listener, acceptor, Arc::clone(&fake.state)));
        Ok(fake)
    }

    pub fn port(&self) -> u16 {
        self.address.port()
    }

    /// The certificate, as DER, that a client has to trust.
    pub fn authority(&self) -> &[u8] {
        &self.authority
    }

    /// Adds a folder with the attributes that `LIST` says, such as `\All`.
    pub fn add_folder(&self, name: &str, attributes: &str) {
        locked(&self.state).folders.push(Folder {
            name: name.to_owned(),
            attributes: attributes.to_owned(),
            uid_validity: 7,
            next_uid: 1,
            mails: Vec::new(),
        });
    }

    /// Puts a mail in a folder, as if it came at `received_at`, in milliseconds since 1970.
    pub fn deliver(&self, folder: &str, received_at: i64, raw: &[u8]) -> io::Result<()> {
        let mut state = locked(&self.state);
        let folder = find(&mut state.folders, folder)?;
        folder.mails.push(Kept {
            uid: folder.next_uid,
            received_at,
            raw: raw.to_vec(),
        });
        folder.next_uid += 1;
        Ok(())
    }

    /// Gives every mail of a folder a new uid and the folder a new UIDVALIDITY, as a server does
    /// that was built again.
    pub fn renumber(&self, folder: &str) -> io::Result<()> {
        let mut state = locked(&self.state);
        let folder = find(&mut state.folders, folder)?;
        folder.uid_validity += 1;
        for mail in &mut folder.mails {
            mail.uid += 40;
        }
        folder.next_uid += 40;
        Ok(())
    }

    /// Puts every mail of a folder in another one, under new uids.
    pub fn move_mails(&self, from: &str, to: &str) -> io::Result<()> {
        let mut state = locked(&self.state);
        let moved = std::mem::take(&mut find(&mut state.folders, from)?.mails);
        let to = find(&mut state.folders, to)?;
        for mail in moved {
            to.mails.push(Kept {
                uid: to.next_uid,
                ..mail
            });
            to.next_uid += 1;
        }
        Ok(())
    }

    /// Answers each sign-in with `NO` and this text, until `None` ends it.
    pub fn refuse(&self, answer: Option<&str>) {
        locked(&self.state).refusal = answer.map(str::to_owned);
    }

    /// Opens no folder, and answers with `NO` and this text, until `None` ends it.
    pub fn close_folders(&self, answer: Option<&str>) {
        locked(&self.state).closed = answer.map(str::to_owned);
    }

    /// Breaks the connection off at each command that holds this text, until `None` ends it.
    pub fn break_on(&self, command: Option<&str>) {
        locked(&self.state).breaks_on = command.map(str::to_owned);
    }

    /// Holds the answer to the next command that holds this text. The first channel says that the command
    /// came, and the second one lets the answer go.
    pub fn hold(&self, command: &str) -> (oneshot::Receiver<()>, oneshot::Sender<()>) {
        let (reached, came) = oneshot::channel();
        let (go, goes_on) = oneshot::channel();
        locked(&self.state).held = Some(Held {
            command: command.to_owned(),
            reached,
            goes_on,
        });
        (came, go)
    }

    /// Every command that came, without its tag. A `LOGIN` is here without the address and the
    /// password.
    pub fn commands(&self) -> Vec<String> {
        locked(&self.state).commands.clone()
    }

    pub fn forget_commands(&self) {
        locked(&self.state).commands.clear();
    }

    /// How many connections came.
    pub fn connections(&self) -> usize {
        locked(&self.state).connections
    }
}

fn find<'a>(folders: &'a mut [Folder], name: &str) -> io::Result<&'a mut Folder> {
    folders
        .iter_mut()
        .find(|folder| folder.name == name)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, name.to_owned()))
}
