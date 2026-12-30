//! The mail that answers the candidate's applications (`coding-agent/specs/10-mail.md`). The app reads
//! the mailbox, keeps no text of a mail, and changes nothing in the mailbox.

mod check;
mod sort;
mod wait;
mod watch;

use findsyoujobs_mail::imap::{Mailbox, SignIn, label};
use findsyoujobs_mail::mailbox::{Failure, Holds};
use findsyoujobs_mail::trust::Trust;
use findsyoujobs_store::applications::Stage;
use findsyoujobs_store::mail::{self as rows, Attached, Kind, SortedBy};
use findsyoujobs_store::ops::{self, RequestedBy};
use findsyoujobs_store::{Connection, StoreError};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::Notify;

use crate::app::{NoInput, NoOutput};
use crate::applications::ApplicationInput;
use crate::clock::Deadline;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::secrets::Secret;
use crate::settings::known;

pub(crate) use check::run as run_check;
pub(crate) use sort::run as run_sort;
pub use wait::wait_for_verification;
pub use watch::watch;

/// The kind of operation that reads the new mail.
pub const CHECK: &str = "mail_check";
/// The kind of operation that asks a model what 1 mail says.
pub const SORT: &str = "mail";

const PASSWORD: &str = "mail/imap";
const MOST_SIGNALS: u16 = 200;

/// The app's side of the mailbox.
#[derive(Default)]
pub struct Postbox {
    /// The authority of a test's mail server. The app trusts those of the operating system.
    trust: Option<Trust>,
    /// Something changed that says when the next check comes.
    changed: Notify,
}

impl Postbox {
    #[cfg(feature = "test-seams")]
    pub fn trusting(trust: Trust) -> Self {
        Self {
            trust: Some(trust),
            ..Self::default()
        }
    }
}

/// The output of `mail.status` and of each action that changes it.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct MailStatus {
    /// Whether the candidate turned mail on. The app reads no mail while it is off.
    pub is_on: bool,
    /// When they agreed to it, in milliseconds since 1970, UTC.
    #[cfg_attr(feature = "schema", schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64)))]
    pub agreed_at: Option<i64>,
    /// Whether a model may read a mail that no rule of the app can sort.
    pub uses_model: bool,
    pub mailbox: Option<MailboxStatus>,
    pub is_checking: bool,
}

/// The connected mailbox. Its password never leaves the core.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct MailboxStatus {
    pub address: String,
    pub host: String,
    pub port: u16,
    /// What the app may read, or null until the candidate picks it. It reads nothing before that.
    pub reads: Option<MailScope>,
    /// When the app last read the mailbox to its end.
    #[cfg_attr(feature = "schema", schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64)))]
    pub read_at: Option<i64>,
    /// Why the last check failed. After `mail_refused` the app tries no more until the candidate
    /// connects the mailbox again.
    pub error_code: Option<ErrorCode>,
}

/// The mail that the app may read: 1 folder or label, or all mail when it names none.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct MailScope {
    /// The server's own name for the folder.
    pub folder: Option<String>,
    /// The folder's name as the candidate knows it.
    pub label: Option<String>,
}

/// The mail that the candidate lets the app read: 1 folder or label, or all mail when it names none.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PickedScope {
    pub folder: Option<String>,
}

impl From<rows::Reads> for MailScope {
    fn from(reads: rows::Reads) -> Self {
        let folder = match reads {
            rows::Reads::All => None,
            rows::Reads::Folder(name) => Some(name),
        };
        Self {
            label: folder.as_deref().map(label),
            folder,
        }
    }
}

impl From<PickedScope> for rows::Reads {
    fn from(scope: PickedScope) -> Self {
        scope.folder.map_or(Self::All, Self::Folder)
    }
}

/// The input of `mail.connect`. It has no `Debug`, because it holds the password.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ConnectMailbox {
    pub address: String,
    /// The name of the IMAP server, such as `imap.gmail.com`.
    pub host: String,
    /// Its port for TLS, which is 993 at almost every provider.
    pub port: u16,
    /// An app password. It goes to the keychain.
    pub password: String,
    /// What the app may read. Without it, the app connects and reads nothing until
    /// `mail.settings.set` names it.
    pub reads: Option<PickedScope>,
}

/// The input of `mail.settings.set`. A field it leaves out stays as it is.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MailSettings {
    pub reads: Option<PickedScope>,
    pub uses_model: Option<bool>,
}

/// The folders or labels of the connected mailbox.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct MailFolders {
    pub folders: Vec<MailFolder>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct MailFolder {
    /// The server's own name for it, which `mail.settings.set` takes.
    pub name: String,
    /// The name as the candidate knows it.
    pub label: String,
}

/// The newest mails that the app kept, at most 200.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct MailSignals {
    /// How many there are in all.
    pub total: u32,
    pub signals: Vec<MailSignal>,
}

/// What the app kept of 1 mail. The text is not here, because the app does not keep it.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct MailSignal {
    pub id: String,
    pub sender: String,
    pub sender_name: String,
    pub subject: String,
    #[cfg_attr(feature = "schema", schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64)))]
    pub received_at: i64,
    pub kind: Kind,
    pub sorted_by: SortedBy,
    /// A code that finishes an application, until it is used or 7 days old.
    pub code: Option<String>,
    /// A link that does the same.
    pub link: Option<String>,
    /// The last day of a coding test or another task, as YYYY-MM-DD.
    pub due_on: Option<String>,
    /// The stage it moved its application to, or null when it moved none.
    pub moved_to: Option<Stage>,
    /// The applications it may be about. The app moves 1 only when it is the only one.
    pub beside: Vec<MailApplication>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct MailApplication {
    pub id: String,
    pub title: String,
    pub company: String,
}

impl From<rows::Mail> for MailSignal {
    fn from(row: rows::Mail) -> Self {
        let beside = row.beside.into_iter().map(|one| MailApplication {
            id: one.id,
            title: one.title,
            company: one.company,
        });
        Self {
            id: row.id,
            sender: row.sender,
            sender_name: row.sender_name,
            subject: row.subject,
            received_at: row.received_at,
            kind: row.kind,
            sorted_by: row.sorted_by,
            code: row.code,
            link: row.link,
            due_on: row.due_on,
            moved_to: row.moved_to,
            beside: beside.collect(),
        }
    }
}

/// The input of `mail.attach`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AttachMail {
    pub mail_id: String,
    pub application_id: String,
}

pub async fn status(ctx: Ctx, _input: NoInput) -> Result<MailStatus, CoreError> {
    let read = |db: &Connection| {
        Ok((
            rows::settings(db)?,
            rows::account(db)?,
            ops::is_open(db, CHECK)?,
        ))
    };
    let (settings, account, is_checking) = ctx.store.read(read).await?;
    let mailbox = account.map(|account| {
        let error_code = account.error_code.as_deref();
        Ok::<_, CoreError>(MailboxStatus {
            error_code: error_code
                .map(|code| known("error_code", code))
                .transpose()?,
            address: account.address,
            host: account.host,
            port: account.port,
            reads: account.reads.map(MailScope::from),
            read_at: account.read_at,
        })
    });
    Ok(MailStatus {
        is_on: settings.is_on,
        agreed_at: settings.agreed_at,
        uses_model: settings.uses_model,
        mailbox: mailbox.transpose()?,
        is_checking,
    })
}

pub async fn enable(ctx: Ctx, input: NoInput) -> Result<MailStatus, CoreError> {
    let now = ctx.clock.now();
    ctx.store.write(move |db| rows::turn_on(db, now)).await?;
    ctx.mail.changed.notify_one();
    status(ctx, input).await
}

/// Mail is off before this returns, and a check that runs stops.
pub async fn disable(ctx: Ctx, input: NoInput) -> Result<MailStatus, CoreError> {
    ctx.store.write(rows::turn_off).await?;
    stop(&ctx).await?;
    status(ctx, input).await
}

async fn stop(ctx: &Ctx) -> Result<(), CoreError> {
    ctx.runner.cancel_all(CHECK).await?;
    ctx.runner.cancel_all(SORT).await?;
    ctx.mail.changed.notify_one();
    Ok(())
}

/// Signs in 1 time, and keeps the mailbox only when the server took the password.
pub async fn connect(ctx: Ctx, input: ConnectMailbox) -> Result<MailStatus, CoreError> {
    if !ctx.store.read(rows::settings).await?.is_on {
        return Err(off());
    }
    let address = input.address.trim().to_owned();
    let host = input.host.trim().to_lowercase();
    let is_address = address
        .split_once('@')
        .is_some_and(|(name, domain)| !name.is_empty() && !domain.is_empty());
    if !is_address || host.is_empty() || input.port == 0 || input.password.trim().is_empty() {
        let detail = "it needs an address, a server, a port and a password";
        return Err(CoreError::new(ErrorCode::InvalidInput, detail));
    }
    let password = app_password(&input.password);
    let sign_in = SignIn {
        host: host.clone(),
        port: input.port,
        address: address.clone(),
        password: password.clone(),
    };
    let mailbox = open(&ctx, &sign_in).await?;
    close(&ctx, mailbox).await;
    stop(&ctx).await?;
    ctx.secrets
        .set(PASSWORD.to_owned(), Secret::new(password))
        .await?;
    let now = ctx.clock.now();
    let reads = input.reads.map(rows::Reads::from);
    ctx.store
        .write(move |db| {
            rows::connect(db, &address, &host, input.port, now)?;
            reads.map_or(Ok(()), |reads| rows::pick(db, &reads))
        })
        .await?;
    ctx.mail.changed.notify_one();
    status(ctx, NoInput {}).await
}

/// Gmail and others show an app password as 4 groups of 4 letters, and take it without the spaces.
fn app_password(typed: &str) -> String {
    let letters: String = typed.split_whitespace().collect();
    let is_app_password = letters.len() == 16 && letters.chars().all(|c| c.is_ascii_alphanumeric());
    if is_app_password {
        letters
    } else {
        typed.to_owned()
    }
}

/// The password goes first, so a failure never leaves one behind that no screen shows.
pub async fn disconnect(ctx: Ctx, input: NoInput) -> Result<MailStatus, CoreError> {
    ctx.secrets.delete(PASSWORD.to_owned()).await?;
    ctx.store.write(rows::disconnect).await?;
    stop(&ctx).await?;
    status(ctx, input).await
}

pub async fn set(ctx: Ctx, input: MailSettings) -> Result<MailStatus, CoreError> {
    let has_scope = input.reads.is_some();
    let written = ctx.store.write(move |db| {
        if let Some(uses_model) = input.uses_model {
            rows::use_model(db, uses_model)?;
        }
        if let Some(reads) = input.reads {
            rows::pick(db, &reads.into())?;
        }
        Ok(())
    });
    written.await?;
    if has_scope {
        stop(&ctx).await?;
    }
    status(ctx, NoInput {}).await
}

pub async fn check_now(ctx: Ctx, input: NoInput) -> Result<MailStatus, CoreError> {
    ask(&ctx, RequestedBy::User).await?;
    status(ctx, input).await
}

/// Queues a check, unless 1 waits or runs.
async fn ask(ctx: &Ctx, by: RequestedBy) -> Result<(), CoreError> {
    let (settings, account) = ctx
        .store
        .read(|db| Ok((rows::settings(db)?, rows::account(db)?)))
        .await?;
    if !settings.is_on {
        return Err(off());
    }
    if account.and_then(|account| account.reads).is_none() {
        let detail = "no mailbox is connected, or nobody picked what to read in it";
        return Err(CoreError::new(ErrorCode::NoMailbox, detail));
    }
    let now = ctx.clock.now();
    let claim = move |db: &Connection, _: &str| {
        let is_free = !ops::is_open(db, CHECK)?;
        rows::ask(db, now)?;
        Ok(is_free)
    };
    ctx.runner.submit_if(CHECK, by, json!({}), claim).await
}

pub async fn folders(ctx: Ctx, _input: NoInput) -> Result<MailFolders, CoreError> {
    let (settings, account) = ctx
        .store
        .read(|db| Ok((rows::settings(db)?, rows::account(db)?)))
        .await?;
    if !settings.is_on {
        return Err(off());
    }
    let account =
        account.ok_or_else(|| CoreError::new(ErrorCode::NoMailbox, "no mailbox is connected"))?;
    let mut mailbox = open(&ctx, &sign_in(&ctx, &account).await?).await?;
    let found = answered(&ctx, mailbox.folders()).await?;
    close(&ctx, mailbox).await;
    let folders = found
        .into_iter()
        .filter(|folder| folder.holds != Holds::Own);
    Ok(MailFolders {
        folders: folders
            .map(|folder| MailFolder {
                label: label(&folder.name),
                name: folder.name,
            })
            .collect(),
    })
}

pub async fn signals(ctx: Ctx, _input: NoInput) -> Result<MailSignals, CoreError> {
    let list = |db: &Connection| rows::list(db, MOST_SIGNALS);
    let (total, mails) = ctx.store.read(list).await?;
    Ok(MailSignals {
        total,
        signals: mails.into_iter().map(MailSignal::from).collect(),
    })
}

/// Ties a mail to the application that the candidate picked.
pub async fn attach(ctx: Ctx, input: AttachMail) -> Result<MailSignal, CoreError> {
    let now = ctx.clock.now();
    let id = input.mail_id.clone();
    let write = move |db: &Connection| {
        let attached = rows::attach(db, &input.mail_id, &input.application_id, now)?;
        Ok((attached, rows::get(db, &input.mail_id)?))
    };
    match ctx.store.write(write).await? {
        (Attached::Done, Some(mail)) => Ok(mail.into()),
        (Attached::Moved, _) => Err(CoreError::new(ErrorCode::MailMoved, id)),
        (Attached::NoApplication, _) => Err(CoreError::new(ErrorCode::UnknownApplication, id)),
        (Attached::NoMail | Attached::Done, _) => Err(CoreError::new(ErrorCode::UnknownMail, id)),
    }
}

/// The candidate saw the mails beside an application.
pub async fn seen(ctx: Ctx, input: ApplicationInput) -> Result<NoOutput, CoreError> {
    let now = ctx.clock.now();
    let write = move |db: &Connection| rows::see(db, &input.id, now);
    ctx.store.write(write).await?;
    Ok(NoOutput {})
}

/// The mails beside an application, the newest first.
pub(crate) fn of(db: &Connection, application: &str) -> Result<Vec<MailSignal>, StoreError> {
    let mails = rows::of(db, application)?;
    Ok(mails.into_iter().map(MailSignal::from).collect())
}

fn off() -> CoreError {
    CoreError::new(ErrorCode::MailOff, "mail is off")
}

async fn sign_in(ctx: &Ctx, account: &rows::Account) -> Result<SignIn, CoreError> {
    let password = ctx.secrets.get(PASSWORD.to_owned()).await?.ok_or_else(|| {
        let detail = "the keychain has no password for the mailbox";
        CoreError::new(ErrorCode::MailRefused, detail)
    })?;
    Ok(SignIn {
        host: account.host.clone(),
        port: account.port,
        address: account.address.clone(),
        password: password.expose().to_owned(),
    })
}

async fn open(ctx: &Ctx, sign_in: &SignIn) -> Result<Mailbox, CoreError> {
    let system;
    let trust = match &ctx.mail.trust {
        Some(trust) => trust,
        None => {
            system = Trust::system()?;
            &system
        }
    };
    answered(ctx, Mailbox::open(trust, sign_in)).await
}

/// Says goodbye. The app has what it came for, so a server that breaks off here takes nothing away.
async fn close(ctx: &Ctx, mailbox: Mailbox) {
    if let Err(error) = answered(ctx, mailbox.close()).await {
        eprintln!("the mail server did not close the session: {error}");
    }
}

async fn answered<T>(
    ctx: &Ctx,
    step: impl Future<Output = Result<T, Failure>>,
) -> Result<T, CoreError> {
    let late = |_| CoreError::new(ErrorCode::MailUnreachable, "it gave no answer in time");
    let answer = ctx.clock.within(Deadline::MAIL_ANSWER, step).await;
    Ok(answer.map_err(late)??)
}

impl From<Failure> for CoreError {
    fn from(failure: Failure) -> Self {
        let code = match failure {
            Failure::Unreachable(_) => ErrorCode::MailUnreachable,
            Failure::Refused => ErrorCode::MailRefused,
            Failure::Unreadable(_) => ErrorCode::MailUnreadable,
        };
        Self::new(code, failure.to_string())
    }
}
