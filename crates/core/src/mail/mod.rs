//! The mail that answers the candidate's applications (`coding-agent/specs/10-mail.md`). The app reads
//! the mailbox, keeps no text of a mail, and changes nothing in the mailbox.

mod check;
mod sign_in;
mod sort;
mod wait;
mod watch;

use std::sync::{Mutex, PoisonError};

use findsyoujobs_mail::imap::{self, SignIn};
use findsyoujobs_mail::mailbox::{Failure, Holds, Mailbox};
use findsyoujobs_mail::oauth::App;
use findsyoujobs_mail::{gmail, graph, trust::Trust};
use findsyoujobs_store::applications::Stage;
use findsyoujobs_store::mail::{self as rows, Attached, Kind, Provider, SortedBy};
use findsyoujobs_store::ops;
use findsyoujobs_store::{Connection, StoreError};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use url::Url;

use crate::app::{NoInput, NoOutput};
use crate::applications::ApplicationInput;
use crate::clock::Deadline;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::runner::Asker;
use crate::secrets::Secret;
use crate::settings::known;

pub(crate) use check::run as run_check;
use sign_in::SignInAt;
pub use sign_in::{SignInMailbox, cancel_sign_in, sign_in};
pub(crate) use sort::run as run_sort;
pub use wait::wait_for_verification;
pub use watch::watch;

/// The kind of operation that reads the new mail.
pub const CHECK: &str = "mail_check";
/// The kind of operation that asks a model what 1 mail says.
pub const SORT: &str = "mail";

const MOST_SIGNALS: u16 = 200;

/// The app's side of the mailbox.
#[derive(Default)]
pub struct Postbox {
    /// The authority of a test's mail server. The app trusts those of the operating system.
    trust: Option<Trust>,
    /// The app at a test's Google and at a test's Microsoft. A build knows its own.
    google: Option<App>,
    microsoft: Option<App>,
    /// Something changed that says when the next check comes.
    changed: Notify,
    /// It ends the sign-in that waits for the candidate.
    waits: Mutex<CancellationToken>,
}

impl Postbox {
    #[cfg(feature = "test-seams")]
    pub fn trusting(trust: Trust) -> Self {
        Self {
            trust: Some(trust),
            ..Self::default()
        }
    }

    #[cfg(feature = "test-seams")]
    #[must_use]
    pub fn at_google(self, app: App) -> Self {
        Self {
            google: Some(app),
            ..self
        }
    }

    #[cfg(feature = "test-seams")]
    #[must_use]
    pub fn at_microsoft(self, app: App) -> Self {
        Self {
            microsoft: Some(app),
            ..self
        }
    }

    /// Ends the sign-in that waits, and returns what ends the next one.
    fn wait(&self) -> CancellationToken {
        let next = CancellationToken::new();
        let mut waits = self.waits.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *waits, next.clone()).cancel();
        next
    }

    fn end_wait(&self) {
        let waits = self.waits.lock().unwrap_or_else(PoisonError::into_inner);
        waits.cancel();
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

/// The connected mailbox. Its password or token never leaves the core.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct MailboxStatus {
    pub provider: Provider,
    pub address: String,
    /// The IMAP server and its port, or null at a provider with a sign-in of its own.
    pub host: Option<String>,
    pub port: Option<u16>,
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

impl MailScope {
    fn new(provider: Provider, reads: rows::Reads) -> Self {
        let folder = match reads {
            rows::Reads::All => None,
            rows::Reads::Folder(name) => Some(name),
        };
        Self {
            label: folder.as_deref().map(|name| label(provider, name)),
            folder,
        }
    }
}

/// The name of a folder as the candidate knows it.
fn label(provider: Provider, name: &str) -> String {
    match provider {
        Provider::Imap => imap::label(name),
        Provider::Google | Provider::Microsoft => name.to_owned(),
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
    /// Why the app stopped its tries to sort it, or null.
    pub gave_up_by: Option<ErrorCode>,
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

impl TryFrom<rows::Mail> for MailSignal {
    type Error = CoreError;

    fn try_from(row: rows::Mail) -> Result<Self, CoreError> {
        let gave_up_by = row.gave_up_by.as_deref();
        let gave_up_by = gave_up_by.map(|code| known("sort_error", code));
        let beside = row.beside.into_iter().map(|one| MailApplication {
            id: one.id,
            title: one.title,
            company: one.company,
        });
        Ok(Self {
            id: row.id,
            sender: row.sender,
            sender_name: row.sender_name,
            subject: row.subject,
            received_at: row.received_at,
            kind: row.kind,
            sorted_by: row.sorted_by,
            gave_up_by: gave_up_by.transpose()?,
            code: row.code,
            link: row.link,
            due_on: row.due_on,
            moved_to: row.moved_to,
            beside: beside.collect(),
        })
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
        let error_code = error_code.map(|code| known("error_code", code));
        let (host, port) = account.server.unzip();
        let reads = account.reads;
        Ok::<_, CoreError>(MailboxStatus {
            provider: account.provider,
            error_code: error_code.transpose()?,
            address: account.address,
            host,
            port,
            reads: reads.map(|reads| MailScope::new(account.provider, reads)),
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
    let off = async { Ok(ctx.store.write(rows::turn_off).await?) };
    with_no_work(&ctx, off).await?;
    status(ctx, input).await
}

/// Ends every work on the mail and a sign-in that waits, then makes the change. No work on the mail
/// goes on or starts until the store has the change.
async fn with_no_work(
    ctx: &Ctx,
    change: impl Future<Output = Result<(), CoreError>>,
) -> Result<(), CoreError> {
    let kinds = [CHECK, SORT];
    ctx.mail.end_wait();
    let _until_the_end = kinds.map(|kind| ctx.runner.stop_all(kind));
    change.await?;
    for kind in kinds {
        ctx.runner.cancel_all(kind).await?;
    }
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
    let mailbox = over_imap(&ctx, &sign_in).await?;
    close(&ctx, mailbox).await;
    let server = Some((host, input.port));
    keep(&ctx, Provider::Imap, address, server, password, input.reads).await
}

/// Keeps a mailbox that took the app's sign-in. `secret` is its password or its token.
async fn keep(
    ctx: &Ctx,
    provider: Provider,
    address: String,
    server: Option<(String, u16)>,
    secret: String,
    reads: Option<PickedScope>,
) -> Result<MailStatus, CoreError> {
    let change = async {
        let old = ctx.store.read(rows::account).await?;
        if old.is_some_and(|old| (old.provider, &old.address) != (provider, &address)) {
            forget(ctx).await?;
        }
        let secret = Secret::new(secret);
        ctx.secrets.set(secret_of(provider), secret).await?;
        let now = ctx.clock.now();
        let reads = reads.map(rows::Reads::from);
        let write = move |db: &Connection| {
            rows::connect(db, provider, &address, server.as_ref(), now)?;
            reads.map_or(Ok(()), |reads| rows::pick(db, &reads))
        };
        Ok(ctx.store.write(write).await?)
    };
    with_no_work(ctx, change).await?;
    status(ctx.clone(), NoInput {}).await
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

/// Signs out of the mailbox.
pub async fn disconnect(ctx: Ctx, input: NoInput) -> Result<MailStatus, CoreError> {
    with_no_work(&ctx, forget(&ctx)).await?;
    status(ctx, input).await
}

/// Forgets the mailbox and its mail. The password or the token goes first, so a failure never leaves
/// one behind that no screen shows.
async fn forget(ctx: &Ctx) -> Result<(), CoreError> {
    let token = ctx.secrets.get(secret_of(Provider::Google)).await?;
    for provider in [Provider::Google, Provider::Imap, Provider::Microsoft] {
        ctx.secrets.delete(secret_of(provider)).await?;
    }
    ctx.store.write(rows::disconnect).await?;
    if let Some(token) = token {
        sign_in::revoke(ctx, token);
    }
    Ok(())
}

/// Where the keychain holds the password or the token of a mailbox.
fn secret_of(provider: Provider) -> String {
    format!("mail/{provider}")
}

pub async fn set(ctx: Ctx, input: MailSettings) -> Result<MailStatus, CoreError> {
    let has_scope = input.reads.is_some();
    let uses_model = input.uses_model;
    let write = move |db: &Connection| {
        if let Some(uses_model) = input.uses_model {
            rows::use_model(db, uses_model)?;
        }
        if let Some(reads) = input.reads {
            rows::pick(db, &reads.into())?;
        }
        Ok(())
    };
    let change = async { Ok(ctx.store.write(write).await?) };
    if has_scope {
        with_no_work(&ctx, change).await?;
    } else {
        let _until_the_end = (uses_model == Some(false)).then(|| ctx.runner.stop_all(SORT));
        change.await?;
    }
    if uses_model == Some(true) {
        sort::read_unsorted(&ctx).await?;
    }
    status(ctx, NoInput {}).await
}

pub async fn check_now(ctx: Ctx, input: NoInput) -> Result<MailStatus, CoreError> {
    sort::try_again(&ctx).await?;
    ask(&ctx, &ctx.caller).await?;
    status(ctx, input).await
}

/// Queues a check, unless 1 waits or runs.
async fn ask(ctx: &Ctx, by: impl Into<Asker>) -> Result<(), CoreError> {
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
    let mut mailbox = open(&ctx, &account).await?;
    let found = answered(&ctx, mailbox.folders()).await?;
    close(&ctx, mailbox).await;
    let folders = found
        .into_iter()
        .filter(|folder| folder.holds != Holds::Own);
    Ok(MailFolders {
        folders: folders
            .map(|folder| MailFolder {
                label: label(account.provider, &folder.name),
                name: folder.name,
            })
            .collect(),
    })
}

pub async fn signals(ctx: Ctx, _input: NoInput) -> Result<MailSignals, CoreError> {
    let list = |db: &Connection| rows::list(db, MOST_SIGNALS);
    let (total, mails) = ctx.store.read(list).await?;
    let signals = mails.into_iter().map(MailSignal::try_from);
    Ok(MailSignals {
        total,
        signals: signals.collect::<Result<_, _>>()?,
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
        (Attached::Done, Some(mail)) => mail.try_into(),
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

fn off() -> CoreError {
    CoreError::new(ErrorCode::MailOff, "mail is off")
}

/// Writes, unless the candidate turned mail off or changed the mailbox since the app read `account`.
async fn write(
    ctx: &Ctx,
    account: &rows::Account,
    job: impl FnOnce(&Connection) -> Result<(), StoreError> + Send + 'static,
) -> Result<(), CoreError> {
    let account = account.clone();
    let write = move |db: &Connection| match rows::is_current(db, &account)? {
        true => job(db),
        false => Ok(()),
    };
    Ok(ctx.store.write(write).await?)
}

async fn open(ctx: &Ctx, account: &rows::Account) -> Result<Mailbox, CoreError> {
    let secret = ctx.secrets.get(secret_of(account.provider)).await?;
    let secret = secret.ok_or_else(|| {
        let detail = "the keychain has no password for the mailbox";
        CoreError::new(ErrorCode::MailRefused, detail)
    })?;
    match (account.provider, &account.server) {
        (Provider::Google, _) => {
            let (trust, api, token) = sign_in_again(ctx, SignInAt::Google, secret).await?;
            Ok(Mailbox::Gmail(gmail::Mailbox::new(&trust, api, token)?))
        }
        (Provider::Microsoft, _) => {
            let (trust, api, token) = sign_in_again(ctx, SignInAt::Microsoft, secret).await?;
            Ok(Mailbox::Graph(graph::Mailbox::new(&trust, api, token)?))
        }
        (Provider::Imap, Some((host, port))) => {
            let sign_in = SignIn {
                host: host.clone(),
                port: *port,
                address: account.address.clone(),
                password: secret.expose().to_owned(),
            };
            over_imap(ctx, &sign_in).await
        }
        (Provider::Imap, None) => Err(CoreError::new(
            ErrorCode::NoMailbox,
            "the mailbox has no server",
        )),
    }
}

/// What reads a mailbox for about 1 hour: whom the app trusts, where the mail is, and the token. The provider may
/// give a newer token for the next time, and the app keeps that one.
async fn sign_in_again(
    ctx: &Ctx,
    at: SignInAt,
    last: Secret,
) -> Result<(Trust, Url, String), CoreError> {
    let (app, trust) = (sign_in::app(ctx, at)?, trust(ctx)?);
    let tokens = answered(ctx, app.refresh(&trust, last.expose())).await?;
    if let Some(next) = tokens.refresh {
        let account = secret_of(at.into());
        ctx.secrets.renew(account, last, Secret::new(next)).await?;
    }
    Ok((trust, app.api, tokens.access))
}

async fn over_imap(ctx: &Ctx, sign_in: &SignIn) -> Result<Mailbox, CoreError> {
    let mailbox = answered(ctx, imap::Mailbox::open(&trust(ctx)?, sign_in)).await?;
    Ok(Mailbox::Imap(Box::new(mailbox)))
}

fn trust(ctx: &Ctx) -> Result<Trust, CoreError> {
    match &ctx.mail.trust {
        Some(trust) => Ok(trust.clone()),
        None => Ok(Trust::system()?),
    }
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
            Failure::Denied => ErrorCode::MailDenied,
            Failure::NeedsApproval => ErrorCode::MailNeedsApproval,
            Failure::NoInbox => ErrorCode::MailNoInbox,
            Failure::AppRefused(_) => ErrorCode::MailAppRefused,
            Failure::Unreadable(_) => ErrorCode::MailUnreadable,
        };
        Self::new(code, failure.to_string())
    }
}
