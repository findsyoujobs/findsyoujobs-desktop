//! What each way to read a mailbox has in common.

use std::fmt;
use std::time::Duration;

use crate::message::{Headers, Mail};
use crate::{gmail, graph, imap};

/// Why the app could not read a mailbox. No text here comes from a mail.
#[derive(Debug)]
pub enum Failure {
    /// No connection, or it broke.
    Unreachable(String),
    /// The server refused the address or the password, or the sign-in no longer counts.
    Refused,
    /// The candidate said no at the provider, or left out the right to read mail.
    Denied,
    /// The candidate's employer or school has to allow the app first.
    NeedsApproval,
    /// The account that the candidate signed in with has no mail at this provider.
    NoInbox,
    /// The provider refused the app itself, whoever signs in. It holds the provider's own words.
    AppRefused(String),
    /// The server answered something the app can't use.
    Unreadable(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(why) => write!(formatter, "the mail server is out of reach: {why}"),
            Self::Refused => formatter.write_str("the mail server refused the sign-in"),
            Self::Denied => formatter.write_str("the candidate did not let the app read the mail"),
            Self::NeedsApproval => formatter.write_str("an administrator has to allow the app"),
            Self::NoInbox => formatter.write_str("the account has no inbox"),
            Self::AppRefused(words) => formatter.write_str(words),
            Self::Unreadable(why) => write!(formatter, "the mail server's answer: {why}"),
        }
    }
}

impl std::error::Error for Failure {}

/// What a folder holds, where the server says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    /// Every mail of the mailbox, as Gmail's "All Mail" does.
    All,
    Junk,
    /// Mail the candidate wrote or threw away.
    Own,
    Mail,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub name: String,
    pub holds: Holds,
}

/// The headers of 1 mail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// What the server calls the mail in its folder.
    pub id: String,
    /// When the server got it, in milliseconds since 1970, UTC. A sender can't forge it.
    pub received_at: i64,
    pub headers: Headers,
}

/// Some of the new mail of a folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Part {
    pub listed: Vec<Listed>,
    /// Where the next check goes on once the app dealt with this part. `None` leaves it where it was.
    pub cursor: Option<String>,
    /// Where the next part starts, or `None` when this is the last one.
    pub next: Option<String>,
    /// How long the provider wants the app to wait before it asks for the next part.
    pub rest: Duration,
}

/// A mailbox that the app signed in to.
pub enum Mailbox {
    Imap(Box<imap::Mailbox>),
    Gmail(gmail::Mailbox),
    Graph(graph::Mailbox),
}

impl Mailbox {
    /// Every folder that holds mail.
    pub async fn folders(&mut self) -> Result<Vec<Folder>, Failure> {
        match self {
            Self::Imap(mailbox) => mailbox.folders().await,
            Self::Gmail(mailbox) => mailbox.folders().await,
            Self::Graph(mailbox) => mailbox.folders().await,
        }
    }

    /// Some of the mail of a folder after `from`. With no `from`, or one that the provider no longer
    /// knows, that which came since `since`, in milliseconds since 1970, UTC.
    pub async fn newer(
        &mut self,
        folder: &str,
        from: Option<&str>,
        since: i64,
    ) -> Result<Part, Failure> {
        match self {
            Self::Imap(mailbox) => mailbox.newer(folder, from, since).await,
            Self::Gmail(mailbox) => mailbox.newer(folder, from, since).await,
            Self::Graph(mailbox) => mailbox.newer(folder, from, since).await,
        }
    }

    /// 1 whole mail, or `None` when this folder does not hold it now.
    pub async fn mail(&mut self, folder: &str, id: &str) -> Result<Option<Mail>, Failure> {
        match self {
            Self::Imap(mailbox) => mailbox.mail(folder, id).await,
            Self::Gmail(mailbox) => mailbox.mail(folder, id).await,
            Self::Graph(mailbox) => mailbox.mail(folder, id).await,
        }
    }

    pub async fn close(self) -> Result<(), Failure> {
        match self {
            Self::Imap(mailbox) => mailbox.close().await,
            Self::Gmail(_) | Self::Graph(_) => Ok(()),
        }
    }
}
