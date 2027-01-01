//! The candidate's mailbox, the mail the app read in it, and the applications each mail is about.
//! The text of a mail is never here.

use std::fmt;
use std::time::Duration;

use rusqlite::types::{FromSql, FromSqlResult, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row, named_params};
use serde::{Deserialize, Serialize};

use crate::applications::{self, Stage};
use crate::apply;
use crate::ops::named;
use crate::{DueAt, StoreError};

/// The app reads a mailbox this often.
const CHECK_EVERY: Duration = Duration::from_mins(10);
/// A run that waits for a code looks for it this often.
const LOOK_EVERY: Duration = Duration::from_secs(10);
/// A code or a link that nobody used goes after this many milliseconds.
const KEPT_FOR: i64 = 7 * 24 * 60 * 60 * 1_000;

/// Neither a rule nor a model could say what the mail is. A model that answers `unknown` did say it.
macro_rules! is_unsorted {
    () => {
        "m.kind = 'unknown' AND m.sorted_by = 'rule'"
    };
}

/// The mail fits more than 1 application, and says something of 1 of them.
macro_rules! is_shared {
    () => {
        "m.kind NOT IN ('unknown', 'verification')
            AND (SELECT count(*) FROM mail_applications WHERE mail_id = m.id) > 1"
    };
}
pub(crate) use is_shared;

const SETTINGS: &str = "SELECT mail_agreed_at, mail_is_on, mail_uses_model FROM settings";
const TURN_ON: &str =
    "UPDATE settings SET mail_is_on = 1, mail_agreed_at = ?1 WHERE mail_is_on = 0";
const TURN_OFF: &str = "UPDATE settings SET mail_is_on = 0";
const USE_MODEL: &str = "UPDATE settings SET mail_uses_model = ?1";
const ACCOUNT: &str = "SELECT provider, address, host, port, is_picked, only_folder, connected_at,
    asked_at, read_at, error_code FROM mail_account";
const CONNECT: &str = "INSERT INTO mail_account (id, provider, address, host, port, connected_at)
    VALUES (1, ?1, ?2, ?3, ?4, ?5)
    ON CONFLICT (id) DO UPDATE SET port = ?4, connected_at = ?5, asked_at = NULL, error_code = NULL";
const IS_SAME: &str = "SELECT EXISTS (SELECT 1 FROM mail_account
    WHERE provider = ?1 AND address = ?2 AND host IS ?3)";
const PICK: &str = "UPDATE mail_account SET is_picked = 1, only_folder = ?1, asked_at = NULL";
const ASK: &str = "UPDATE mail_account SET asked_at = ?1";
const CHECKED: &str = "UPDATE mail_account SET error_code = ?2,
    read_at = CASE WHEN ?2 IS NULL THEN ?1 ELSE read_at END";
const FORGET_ACCOUNT: &str = "DELETE FROM mail_account";
const FORGET_FOLDERS: &str = "DELETE FROM mail_folders";
const FORGET_MAILS: &str = "DELETE FROM mails";
const FOLDER: &str = "SELECT cursor FROM mail_folders WHERE name = ?1";
const READ_UP_TO: &str = "INSERT INTO mail_folders (name, cursor) VALUES (?1, ?2)
    ON CONFLICT (name) DO UPDATE SET cursor = ?2";
const TRACKED: &str = "SELECT a.id, job.company, job.title, job.location_text, job.canonical_url,
      (SELECT json_group_array(json_array(m.sender, m.sender_name)) FROM mail_applications AS t
        JOIN mails AS m ON m.id = t.mail_id WHERE t.application_id = a.id AND t.rule = 'user')
    FROM applications AS a JOIN jobs AS job ON job.id = a.job_id
    WHERE a.removed_at IS NULL
      AND (?1 >= (SELECT min(created_at) FROM application_events WHERE application_id = a.id)
        OR ?1 >= a.applied_at)";
const HAS: &str = "SELECT EXISTS (SELECT 1 FROM mails WHERE folder = ?1 AND server_id = ?2)
    OR EXISTS (SELECT 1 FROM mails WHERE message_id = ?3 AND sender = ?4 AND subject = ?5)
    OR (?3 IS NULL AND EXISTS (SELECT 1 FROM mails
      WHERE received_at = ?6 AND message_id IS NULL AND sender = ?4 AND subject = ?5))";
const INSERT: &str = "INSERT INTO mails
    (id, message_id, folder, server_id, sender, sender_name, subject, received_at, kind,
     sorted_by, code, link, due_on)
    VALUES (:id, :message_id, :folder, :server_id, :sender, :sender_name, :subject, :received_at,
     :kind, 'rule', :code, :link, :due_on)";
const TIE: &str = "INSERT INTO mail_applications (mail_id, application_id, rule, seen_at)
    VALUES (?1, ?2, ?3, ?4)";
const UNTIE: &str = "DELETE FROM mail_applications WHERE mail_id = ?1";
const KEEP_TIE: &str = "DELETE FROM mail_applications WHERE mail_id = ?1 AND application_id <> ?2";
const CUT_TIE: &str = "DELETE FROM mail_applications WHERE mail_id = ?1 AND application_id = ?2";
/// Each shared mail with each application it can be about: 1 that went out before the mail came, and
/// that has no receipt of its own that reads the same. The form that went out first comes first.
const SHARED: &str = concat!(
    "SELECT m.id, m.sender, m.subject, m.received_at, m.kind, a.id AS application_id
    FROM mails AS m JOIN mail_applications AS t ON t.mail_id = m.id
    JOIN applications AS a ON a.id = t.application_id
    LEFT JOIN apply_runs AS run ON run.rowid = (
        SELECT max(rowid) FROM apply_runs WHERE application_id = a.id
            AND submitted_at IS NOT NULL AND status <> 'not_submitted')
    WHERE ",
    is_shared!(),
    " AND CASE WHEN run.id IS NULL
        THEN a.applied_at IS NOT NULL OR a.stage IN ('applied', 'interviewing', 'offer')
        ELSE ",
    apply::is_after_click!(),
    " END
      AND NOT (m.kind = 'confirmation' AND EXISTS (
        SELECT 1 FROM mail_applications AS its JOIN mails AS own ON own.id = its.mail_id
        WHERE its.application_id = a.id AND own.kind = 'confirmation'
          AND own.sender = m.sender AND own.subject = m.subject
          AND (SELECT count(*) FROM mail_applications WHERE mail_id = own.id) = 1))
    ORDER BY m.received_at, m.rowid, ifnull(run.submitted_at, a.applied_at), a.rowid"
);
const TIES: &str = "SELECT t.mail_id, t.application_id, job.title, job.company
    FROM mail_applications AS t JOIN applications AS a ON a.id = t.application_id
    JOIN jobs AS job ON job.id = a.job_id
    WHERE t.mail_id = ?1 AND a.removed_at IS NULL ORDER BY t.application_id";
const RESORT: &str = "UPDATE mails SET kind = ?2, due_on = ?3, sorted_by = 'model'
    WHERE id = ?1 AND kind = 'unknown'";
const SORT_FAILED: &str =
    "UPDATE mails SET sort_error = ?2, sort_attempts = sort_attempts + 1 WHERE id = ?1";
const UNSORTED: &str = concat!(
    "SELECT m.id FROM mails AS m WHERE ",
    is_unsorted!(),
    " AND m.sort_attempts < 3
      AND EXISTS (SELECT 1 FROM mail_applications AS t JOIN applications AS a ON a.id = t.application_id
        WHERE t.mail_id = m.id AND a.removed_at IS NULL)
      AND NOT EXISTS (SELECT 1 FROM operations WHERE kind = 'mail' AND input ->> 'id' = m.id
        AND state IN ('queued', 'running', 'waiting'))
    ORDER BY m.received_at, m.rowid"
);
const PLACE: &str = "UPDATE mails SET folder = ?1, server_id = ?2
    WHERE sender = ?4 AND subject = ?5 AND message_id IS ?3
      AND (?3 IS NOT NULL OR received_at = ?6)
      AND NOT EXISTS (SELECT 1 FROM mails WHERE folder = ?1 AND server_id = ?2)";
const SEE: &str =
    "UPDATE mail_applications SET seen_at = ?2 WHERE application_id = ?1 AND seen_at IS NULL";
const USE: &str = "UPDATE mails SET code = NULL, link = NULL, used_at = ?2 WHERE id = ?1";
const PURGE: &str = "UPDATE mails SET code = NULL, link = NULL
    WHERE (code IS NOT NULL OR link IS NOT NULL) AND received_at <= ?1";
const OLDEST_OPEN: &str =
    "SELECT min(received_at) FROM mails WHERE code IS NOT NULL OR link IS NOT NULL";
const VERIFICATION: &str = "SELECT m.id, m.code, m.link FROM mails AS m
    JOIN mail_applications AS t ON t.mail_id = m.id
    WHERE t.application_id = ?1 AND m.kind = 'verification' AND m.received_at >= ?2
      AND (m.code IS NOT NULL OR m.link IS NOT NULL)
      AND (SELECT count(*) FROM mail_applications WHERE mail_id = m.id) = 1
    ORDER BY m.received_at DESC, m.rowid DESC LIMIT 1";

macro_rules! mails {
    () => {
        concat!(
            "SELECT m.id, m.sender, m.sender_name, m.subject, m.received_at, m.kind, m.sorted_by, m.code,
                m.link, m.due_on, m.used_at, m.folder, m.server_id,
                (SELECT to_stage FROM application_events WHERE mail_id = m.id) AS moved_to,
                iif(",
            is_unsorted!(),
            " AND m.sort_attempts >= 3, m.sort_error, NULL) AS gave_up_by
            FROM mails AS m"
        )
    };
}

const LIST: &str = concat!(
    mails!(),
    " ORDER BY m.received_at DESC, m.rowid DESC LIMIT ?1"
);
const GET: &str = concat!(mails!(), " WHERE m.id = ?1");
const OF: &str = concat!(
    mails!(),
    " JOIN mail_applications AS t ON t.mail_id = m.id WHERE t.application_id = ?1
    ORDER BY m.received_at DESC, m.rowid DESC"
);
const CHOICES: &str = concat!(
    mails!(),
    " JOIN mail_applications AS t ON t.mail_id = m.id
    JOIN apply_runs AS run ON run.rowid = (
        SELECT max(rowid) FROM apply_runs WHERE application_id = t.application_id)
    WHERE t.application_id = ?1 AND run.status = 'unconfirmed' AND ",
    apply::is_after_click!(),
    " AND ",
    is_shared!(),
    " ORDER BY m.received_at DESC, m.rowid DESC"
);
const COUNT: &str = "SELECT count(*) FROM mails";

pub(crate) const STATEMENTS: &[&str] = &[
    SETTINGS,
    TURN_ON,
    TURN_OFF,
    USE_MODEL,
    ACCOUNT,
    CONNECT,
    IS_SAME,
    PICK,
    ASK,
    CHECKED,
    FORGET_ACCOUNT,
    FORGET_FOLDERS,
    FORGET_MAILS,
    FOLDER,
    READ_UP_TO,
    TRACKED,
    HAS,
    INSERT,
    TIE,
    UNTIE,
    KEEP_TIE,
    CUT_TIE,
    SHARED,
    TIES,
    RESORT,
    SORT_FAILED,
    UNSORTED,
    PLACE,
    SEE,
    USE,
    PURGE,
    OLDEST_OPEN,
    VERIFICATION,
    LIST,
    GET,
    OF,
    CHOICES,
    COUNT,
];

/// What a mail says about an application.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "MailKind")
)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Verification,
    Confirmation,
    Interview,
    Assessment,
    Rejection,
    Offer,
    Unknown,
}

impl Kind {
    /// The stage that a mail of this kind moves its application to.
    fn stage(self) -> Option<Stage> {
        match self {
            Self::Confirmation => Some(Stage::Applied),
            Self::Interview | Self::Assessment => Some(Stage::Interviewing),
            Self::Rejection => Some(Stage::Rejected),
            Self::Offer => Some(Stage::Offer),
            Self::Verification | Self::Unknown => None,
        }
    }
}

/// What ties a mail to an application.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    Link,
    Domain,
    Name,
    Sender,
    /// The candidate attached it.
    User,
}

/// Who found out what a mail says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SortedBy {
    Rule,
    Model,
}

macro_rules! word {
    ($name:ident) => {
        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.serialize(formatter)
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                named(value)
            }
        }
    };
}

word!(Kind);
word!(Provider);
word!(Rule);
word!(SortedBy);

/// What the candidate allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub agreed_at: Option<i64>,
    pub is_on: bool,
    pub uses_model: bool,
}

pub fn settings(db: &Connection) -> Result<Settings, StoreError> {
    Ok(db.query_row(SETTINGS, [], |row| {
        Ok(Settings {
            agreed_at: row.get(0)?,
            is_on: row.get(1)?,
            uses_model: row.get(2)?,
        })
    })?)
}

/// Turns mail on, and keeps when the candidate agreed.
pub fn turn_on(db: &Connection, now: i64) -> Result<(), StoreError> {
    db.execute(TURN_ON, [now])?;
    Ok(())
}

pub fn turn_off(db: &Connection) -> Result<(), StoreError> {
    db.execute(TURN_OFF, [])?;
    Ok(())
}

pub fn use_model(db: &Connection, uses_model: bool) -> Result<(), StoreError> {
    db.execute(USE_MODEL, [uses_model])?;
    Ok(())
}

/// Who keeps a mailbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "MailProvider")
)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Google,
    /// Any other one, over IMAP.
    Imap,
}

/// The 1 mailbox of the app. Its password or its token is in the keychain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub provider: Provider,
    pub address: String,
    /// The IMAP server, and its port.
    pub server: Option<(String, u16)>,
    /// What the app may read, or null until the candidate picks it. The app reads nothing before.
    pub reads: Option<Reads>,
    pub connected_at: i64,
    /// When a check was last queued.
    pub asked_at: Option<i64>,
    /// When the app last read it to the end.
    pub read_at: Option<i64>,
    /// Why the last check failed.
    pub error_code: Option<String>,
}

/// The mail that the app may read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reads {
    All,
    Folder(String),
}

pub fn account(db: &Connection) -> Result<Option<Account>, StoreError> {
    let account = db.query_row(ACCOUNT, [], |row| {
        let host: Option<String> = row.get(2)?;
        let port: Option<u16> = row.get(3)?;
        let is_picked: bool = row.get(4)?;
        let folder: Option<String> = row.get(5)?;
        Ok(Account {
            provider: row.get(0)?,
            address: row.get(1)?,
            server: host.zip(port),
            reads: is_picked.then(|| folder.map_or(Reads::All, Reads::Folder)),
            connected_at: row.get(6)?,
            asked_at: row.get(7)?,
            read_at: row.get(8)?,
            error_code: row.get(9)?,
        })
    });
    Ok(account.optional()?)
}

/// The mailbox that the app may read now: mail is on, and the candidate picked what to read.
pub fn readable(db: &Connection) -> Result<Option<(Account, Reads)>, StoreError> {
    if !settings(db)?.is_on {
        return Ok(None);
    }
    Ok(account(db)?.and_then(|account| {
        let reads = account.reads.clone()?;
        Some((account, reads))
    }))
}

/// Whether the app may still read what it could when `account` was read.
pub fn is_current(db: &Connection, account: &Account) -> Result<bool, StoreError> {
    Ok(readable(db)?.is_some_and(|(now, _)| {
        (now.connected_at, &now.address, &now.reads)
            == (account.connected_at, &account.address, &account.reads)
    }))
}

/// Keeps a mailbox the app signed in to. The mail of another mailbox goes.
pub fn connect(
    db: &Connection,
    provider: Provider,
    address: &str,
    server: Option<&(String, u16)>,
    now: i64,
) -> Result<(), StoreError> {
    let provider = provider.to_string();
    let (host, port) = server.map(|(host, port)| (host, port)).unzip();
    let is_same = db.query_row(IS_SAME, (&provider, address, host), |row| row.get(0));
    if !is_same? {
        disconnect(db)?;
    }
    db.execute(CONNECT, (&provider, address, host, port, now))?;
    Ok(())
}

/// Forgets the mailbox and every mail. The applications stay where the mails moved them.
pub fn disconnect(db: &Connection) -> Result<(), StoreError> {
    db.execute(FORGET_ACCOUNT, [])?;
    db.execute(FORGET_FOLDERS, [])?;
    db.execute(FORGET_MAILS, [])?;
    Ok(())
}

/// Keeps what the app may read.
pub fn pick(db: &Connection, reads: &Reads) -> Result<(), StoreError> {
    let folder = match reads {
        Reads::All => None,
        Reads::Folder(name) => Some(name),
    };
    db.execute(PICK, [folder])?;
    Ok(())
}

/// Keeps that a check was asked for now, so the next one comes 10 minutes later.
pub fn ask(db: &Connection, now: i64) -> Result<(), StoreError> {
    db.execute(ASK, [now])?;
    Ok(())
}

/// Keeps how a check ended.
pub fn checked(db: &Connection, error_code: Option<&str>, now: i64) -> Result<(), StoreError> {
    db.execute(CHECKED, (now, error_code))?;
    Ok(())
}

/// When the next check comes. A mailbox that failed with the code `refused` gets none.
pub fn next_check(db: &Connection, refused: &str, now: i64) -> Result<Option<DueAt>, StoreError> {
    let account = readable(db)?.map(|(account, _)| account);
    let account = account.filter(|account| account.error_code.as_deref() != Some(refused));
    Ok(account.map(|account| match account.asked_at {
        Some(asked_at) if asked_at <= now => DueAt::after(asked_at, CHECK_EVERY),
        _ => DueAt::after(now, Duration::ZERO),
    }))
}

/// When the oldest code or link has to go.
pub fn next_purge(db: &Connection) -> Result<Option<DueAt>, StoreError> {
    let oldest: Option<i64> = db.query_row(OLDEST_OPEN, [], |row| row.get(0))?;
    Ok(oldest.map(|received_at| DueAt::kept(received_at.saturating_add(KEPT_FOR), KEPT_FOR)))
}

/// When a run that waits for a code looks again.
pub fn next_look(now: i64) -> DueAt {
    DueAt::after(now, LOOK_EVERY)
}

/// When a check goes on that a provider told to rest.
pub fn next_part(now: i64, rest: Duration) -> DueAt {
    DueAt::after(now, rest)
}

/// How far the app read a folder, in the words of its provider.
pub fn cursor(db: &Connection, folder: &str) -> Result<Option<String>, StoreError> {
    Ok(db
        .query_row(FOLDER, [folder], |row| row.get(0))
        .optional()?)
}

pub fn read_up_to(db: &Connection, folder: &str, cursor: &str) -> Result<(), StoreError> {
    db.execute(READ_UP_TO, (folder, cursor))?;
    Ok(())
}

/// An application that was under way at a time, with what a mail can name it by.
#[derive(Clone, Debug)]
pub struct Tracked {
    pub id: String,
    pub company: String,
    pub title: String,
    pub location: String,
    pub url: Option<String>,
    /// The address and the name of each sender whose mail the candidate attached to it.
    pub senders: Vec<(String, String)>,
}

/// The applications that were under way at `at`.
pub fn tracked(db: &Connection, at: i64) -> Result<Vec<Tracked>, StoreError> {
    let mut query = db.prepare(TRACKED)?;
    let rows = query.query_map([at], |row| {
        let senders: serde_json::Value = row.get(5)?;
        let senders = serde_json::from_value(senders).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(5, rusqlite::types::Type::Text, error.into())
        })?;
        Ok(Tracked {
            id: row.get(0)?,
            company: row.get(1)?,
            title: row.get(2)?,
            location: row.get(3)?,
            url: row.get(4)?,
            senders,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// A mail the app read, as its headers and what the app took from its text.
#[derive(Clone, Debug)]
pub struct New {
    pub id: String,
    pub message_id: Option<String>,
    pub folder: String,
    /// What the provider calls it.
    pub server_id: String,
    pub sender: String,
    pub sender_name: String,
    pub subject: String,
    pub received_at: i64,
    pub kind: Kind,
    pub code: Option<String>,
    pub link: Option<String>,
    pub due_on: Option<String>,
    /// The applications it may be about.
    pub beside: Vec<(String, Rule)>,
    /// It is about the 1 application in `beside`, so it may move it.
    pub is_sure: bool,
}

/// Keeps a mail and moves its application: both or nothing.
/// Returns whether the mail is new to the app. Of a mail that it has, the app keeps the new place.
pub fn take(db: &Connection, new: &New, now: i64) -> Result<bool, StoreError> {
    let known_by = (
        &new.folder,
        &new.server_id,
        &new.message_id,
        &new.sender,
        &new.subject,
        new.received_at,
    );
    if db.query_row(HAS, known_by, |row| row.get(0))? {
        db.execute(PLACE, known_by)?;
        return Ok(false);
    }
    let id = &new.id;
    db.execute(
        INSERT,
        named_params! {
            ":id": id,
            ":message_id": new.message_id,
            ":folder": new.folder,
            ":server_id": new.server_id,
            ":sender": new.sender,
            ":sender_name": new.sender_name,
            ":subject": new.subject,
            ":received_at": new.received_at,
            ":kind": new.kind.to_string(),
            ":code": new.code,
            ":link": new.link,
            ":due_on": new.due_on,
        },
    )?;
    for (application, rule) in &new.beside {
        db.execute(TIE, (id, application, rule.to_string(), None::<i64>))?;
    }
    if let ([(application, _)], true) = (new.beside.as_slice(), new.is_sure) {
        follow(db, application, id, new.kind, new.received_at, now)?;
    }
    tell_apart(db, now)?;
    Ok(true)
}

fn follow(
    db: &Connection,
    application: &str,
    mail: &str,
    kind: Kind,
    received_at: i64,
    now: i64,
) -> Result<(), StoreError> {
    let Some(to) = kind.stage() else {
        return Ok(());
    };
    applications::follow_mail(db, application, to, mail, received_at, now)?;
    apply::tell_by_mail(db, application, now)
}

/// A mail that fits more than 1 application, with each that it can be about.
struct Shared {
    id: String,
    sender: String,
    subject: String,
    received_at: i64,
    kind: Kind,
    fits: Vec<String>,
}

impl Shared {
    /// Whether it is a receipt for the same applications in the same words, as an employer sends 1 for
    /// each form.
    fn is_like(&self, other: &Self) -> bool {
        self.kind == Kind::Confirmation
            && (self.kind, &self.sender, &self.subject, &self.fits)
                == (other.kind, &other.sender, &other.subject, &other.fits)
    }
}

/// Gives each mail that fits more than 1 application to the 1 it is about, once the app can tell: no
/// other went out before the mail came, or each of them has a like receipt. The first mail is then of
/// the form that went out first.
pub(crate) fn tell_apart(db: &Connection, now: i64) -> Result<(), StoreError> {
    while let Some((mail, application)) = told_apart(shared(db)?) {
        db.execute(KEEP_TIE, (&mail.id, &application))?;
        follow(db, &application, &mail.id, mail.kind, mail.received_at, now)?;
    }
    Ok(())
}

fn told_apart(shared: Vec<Shared>) -> Option<(Shared, String)> {
    let is_told = |mail: &Shared| {
        let like = shared.iter().filter(|other| mail.is_like(other)).count();
        mail.fits.len() == 1 || like >= mail.fits.len()
    };
    let at = shared.iter().position(is_told)?;
    let mut mail = shared.into_iter().nth(at)?;
    let application = mail.fits.swap_remove(0);
    Some((mail, application))
}

fn shared(db: &Connection) -> Result<Vec<Shared>, StoreError> {
    let mut query = db.prepare(SHARED)?;
    let mut rows = query.query([])?;
    let mut shared: Vec<Shared> = Vec::new();
    while let Some(row) = rows.next()? {
        let id: String = row.get("id")?;
        let application = row.get("application_id")?;
        match shared.last_mut().filter(|last| last.id == id) {
            Some(last) => last.fits.push(application),
            None => shared.push(Shared {
                id,
                sender: row.get("sender")?,
                subject: row.get("subject")?,
                received_at: row.get("received_at")?,
                kind: row.get("kind")?,
                fits: vec![application],
            }),
        }
    }
    Ok(shared)
}

/// Keeps what a model says of a mail that no rule could sort, and moves its application. A mail that
/// was sorted meanwhile stays as it is.
pub fn resort(
    db: &Connection,
    id: &str,
    kind: Kind,
    due_on: Option<&str>,
    now: i64,
) -> Result<(), StoreError> {
    if db.execute(RESORT, (id, kind.to_string(), due_on))? == 0 {
        return Ok(());
    }
    let Some(mail) = get(db, id)? else {
        return Ok(());
    };
    match mail.beside.as_slice() {
        [only] => follow(db, &only.id, id, kind, mail.received_at, now),
        _ => tell_apart(db, now),
    }
}

/// Keeps why a model's read of a mail failed. It is 1 of 3 tries.
pub fn sort_failed(db: &Connection, id: &str, error_code: &str) -> Result<(), StoreError> {
    db.execute(SORT_FAILED, (id, error_code))?;
    Ok(())
}

/// The mails that a model can still read: each belongs to an application, nothing sorted it, no read of
/// it is open, and fewer than 3 failed.
pub fn unsorted(db: &Connection) -> Result<Vec<String>, StoreError> {
    let mut query = db.prepare(UNSORTED)?;
    let ids = query.query_map([], |row| row.get(0))?;
    Ok(ids.collect::<Result<_, _>>()?)
}

/// How an attach or a detach ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attached {
    Done,
    NoMail,
    NoApplication,
    /// It moved an application before.
    Moved,
}

/// Ties a mail to the application that the candidate picked, and to no other, and moves it.
pub fn attach(
    db: &Connection,
    id: &str,
    application: &str,
    now: i64,
) -> Result<Attached, StoreError> {
    let Some(mail) = get(db, id)? else {
        return Ok(Attached::NoMail);
    };
    if applications::get(db, application)?.is_none() {
        return Ok(Attached::NoApplication);
    }
    if mail.moved_to.is_some() {
        return Ok(Attached::Moved);
    }
    db.execute(UNTIE, [id])?;
    db.execute(TIE, (id, application, Rule::User.to_string(), Some(now)))?;
    follow(db, application, id, mail.kind, mail.received_at, now)?;
    tell_apart(db, now)?;
    Ok(Attached::Done)
}

/// Keeps that the candidate said these mails are not about the application. The app never ties them to
/// it again. A mail that 1 other application is left for moves that one. All of it or nothing.
pub fn detach(
    db: &Connection,
    ids: &[String],
    application: &str,
    now: i64,
) -> Result<Attached, StoreError> {
    if applications::get(db, application)?.is_none() {
        return Ok(Attached::NoApplication);
    }
    for id in ids {
        match get(db, id)? {
            None => return Ok(Attached::NoMail),
            Some(mail) if mail.moved_to.is_some() => return Ok(Attached::Moved),
            Some(_) => {}
        }
    }
    for id in ids {
        db.execute(CUT_TIE, (id, application))?;
        if let Some(mail) = get(db, id)?
            && let [only] = mail.beside.as_slice()
        {
            follow(db, &only.id, id, mail.kind, mail.received_at, now)?;
        }
    }
    tell_apart(db, now)?;
    Ok(Attached::Done)
}

/// Marks every mail of an application as seen.
pub fn see(db: &Connection, application: &str, now: i64) -> Result<(), StoreError> {
    db.execute(SEE, (application, now))?;
    Ok(())
}

/// Forgets each code and link that is 7 days old.
pub fn purge(db: &Connection, now: i64) -> Result<(), StoreError> {
    db.execute(PURGE, [now.saturating_sub(KEPT_FOR)])?;
    Ok(())
}

/// A code or a link that finishes an application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verification {
    pub code: Option<String>,
    pub link: Option<String>,
}

/// Takes the newest code or link of an application that came at `since` or later. It is used then,
/// so the app forgets it.
pub fn use_verification(
    db: &Connection,
    application: &str,
    since: i64,
    now: i64,
) -> Result<Option<Verification>, StoreError> {
    let found = db.query_row(VERIFICATION, (application, since), |row| {
        let found = Verification {
            code: row.get(1)?,
            link: row.get(2)?,
        };
        Ok((row.get::<_, String>(0)?, found))
    });
    let Some((id, found)) = found.optional()? else {
        return Ok(None);
    };
    db.execute(USE, (id, now))?;
    Ok(Some(found))
}

/// An application that a mail may be about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beside {
    pub id: String,
    pub title: String,
    pub company: String,
}

#[derive(Clone, Debug)]
pub struct Mail {
    pub id: String,
    pub sender: String,
    pub sender_name: String,
    pub subject: String,
    pub received_at: i64,
    pub kind: Kind,
    pub sorted_by: SortedBy,
    /// Why the last of 3 tries of a model failed.
    pub gave_up_by: Option<String>,
    pub code: Option<String>,
    pub link: Option<String>,
    pub due_on: Option<String>,
    pub used_at: Option<i64>,
    pub folder: String,
    pub server_id: String,
    pub moved_to: Option<Stage>,
    pub beside: Vec<Beside>,
}

pub fn get(db: &Connection, id: &str) -> Result<Option<Mail>, StoreError> {
    Ok(collect(db, GET, [id])?.pop())
}

/// How many mails the app keeps, and the newest `most` of them.
pub fn list(db: &Connection, most: u16) -> Result<(u32, Vec<Mail>), StoreError> {
    let count = db.query_row(COUNT, [], |row| row.get(0))?;
    Ok((count, collect(db, LIST, [most])?))
}

/// The mails of 1 application, the newest first.
pub fn of(db: &Connection, application: &str) -> Result<Vec<Mail>, StoreError> {
    collect(db, OF, [application])
}

/// The mails that can say what became of the form of an application, and can be about another
/// application too. Only the candidate can tell. The newest comes first.
pub fn choices(db: &Connection, application: &str) -> Result<Vec<Mail>, StoreError> {
    collect(db, CHOICES, [application])
}

fn collect(
    db: &Connection,
    sql: &str,
    input: impl rusqlite::Params,
) -> Result<Vec<Mail>, StoreError> {
    let mut query = db.prepare(sql)?;
    let mails: Vec<Mail> = query.query_map(input, mail)?.collect::<Result<_, _>>()?;
    let mut ties = db.prepare(TIES)?;
    mails
        .into_iter()
        .map(|mail| {
            let beside = ties.query_map([&mail.id], |row| {
                Ok(Beside {
                    id: row.get(1)?,
                    title: row.get(2)?,
                    company: row.get(3)?,
                })
            })?;
            let beside = beside.collect::<Result<_, _>>()?;
            Ok(Mail { beside, ..mail })
        })
        .collect()
}

fn mail(row: &Row<'_>) -> rusqlite::Result<Mail> {
    Ok(Mail {
        id: row.get("id")?,
        sender: row.get("sender")?,
        sender_name: row.get("sender_name")?,
        subject: row.get("subject")?,
        received_at: row.get("received_at")?,
        kind: row.get("kind")?,
        sorted_by: row.get("sorted_by")?,
        gave_up_by: row.get("gave_up_by")?,
        code: row.get("code")?,
        link: row.get("link")?,
        due_on: row.get("due_on")?,
        used_at: row.get("used_at")?,
        folder: row.get("folder")?,
        server_id: row.get("server_id")?,
        moved_to: row.get("moved_to")?,
        beside: Vec::new(),
    })
}
