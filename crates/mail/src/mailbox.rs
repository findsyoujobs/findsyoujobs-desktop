//! What each way to read a mailbox has in common.

use std::fmt;
use std::time::Duration;

use crate::message::Headers;

/// Why the app could not read a mailbox. No text here comes from a mail.
#[derive(Debug)]
pub enum Failure {
    /// No connection, or it broke.
    Unreachable(String),
    /// The server refused the address or the password, or the sign-in no longer counts.
    Refused,
    /// The server answered something the app can't use.
    Unreadable(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(why) => write!(formatter, "the mail server is out of reach: {why}"),
            Self::Refused => formatter.write_str("the mail server refused the sign-in"),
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
