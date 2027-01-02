//! The people who can refer the candidate, what the app asked them, and what the candidate's account on
//! the site spent. The database holds the point of no return: a unique index refuses a second invite or
//! message to 1 person.

use std::fmt;

use rusqlite::types::{FromSql, FromSqlResult, Type, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row, named_params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::ops::{RequestedBy, State, named};
use crate::{StoreError, new_id};

macro_rules! ask {
    () => {
        "SELECT id, application_id, contact_id, kind, text, state, why, reads, created_at, due_at,
            sent_at, settled_at, spent_notes
        FROM referral_asks"
    };
}

const ACCOUNT: &str = "SELECT state, state_since, name, checked_at, read_at, next_send_at, membership,
    risk_pct, overrides, back_off, asks_first, note_asks, people_per_job, wait_days FROM people_account";
const SET_ACCOUNT: &str = "UPDATE people_account SET state = :state, state_since = :state_since,
    name = :name, checked_at = :checked_at, read_at = :read_at, next_send_at = :next_send_at,
    membership = :membership, risk_pct = :risk_pct, overrides = :overrides, back_off = :back_off,
    asks_first = :asks_first, note_asks = :note_asks, people_per_job = :people_per_job,
    wait_days = :wait_days";
const SPENDS: &str =
    "SELECT meter, spent_at FROM people_spends WHERE spent_at > ?1 ORDER BY spent_at";
const SPEND: &str =
    "INSERT INTO people_spends (id, meter, ask_id, spent_at) VALUES (?1, ?2, ?3, ?4)";
const FORGET_SPENDS: &str = "DELETE FROM people_spends WHERE spent_at <= ?1
        AND NOT EXISTS (SELECT 1 FROM referral_asks WHERE id = ask_id AND state = 'sending')";
const REFUND: &str = "DELETE FROM people_spends WHERE ask_id = ?1";
const PAUSES: &str = "SELECT signal, meter, counted, wait_ms, started_at, until_at, cleared_at
    FROM people_pauses ORDER BY started_at DESC, rowid DESC";
const PAUSE: &str = "INSERT INTO people_pauses
    (id, signal, meter, counted, wait_ms, started_at, until_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
const CLEAR_PAUSES: &str = "UPDATE people_pauses SET cleared_at = ?1
    WHERE cleared_at IS NULL AND until_at <= ?1";
const FIND: &str = "INSERT INTO contacts (id, handle, name, headline, place, degree, found_at)
    VALUES (:id, :handle, :name, :headline, :place, :degree, :now)
    ON CONFLICT (handle) DO UPDATE SET name = excluded.name, headline = excluded.headline,
        place = excluded.place, degree = ifnull(excluded.degree, degree)
    RETURNING id";
const FIT: &str =
    "INSERT INTO referral_people (application_id, contact_id, role, is_invited, found_at)
    VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (application_id, contact_id) DO NOTHING";
const SEARCHED: &str = "UPDATE referrals SET searched_at = ?2, next_page = next_page + 1
    WHERE application_id = ?1";
const WANT: &str = "INSERT INTO referrals (application_id, wanted_at) VALUES (?1, ?2)
    ON CONFLICT (application_id) DO UPDATE SET wanted_at = ?2, ended_at = NULL
    WHERE ended_at IS NOT NULL";
const PITCH: &str = "UPDATE referrals SET experience = ?2, employer = ?3, detail = ?4
    WHERE application_id = ?1";
const END: &str =
    "UPDATE referrals SET ended_at = ?2 WHERE application_id = ?1 AND ended_at IS NULL";
const EMPLOYERS: &str = "SELECT key, companies, handle, picked_at FROM people_employers";
const SET_EMPLOYER: &str = "INSERT INTO people_employers (key, companies, handle, picked_at)
    VALUES (?1, ?2, ?3, ?4)
    ON CONFLICT (key) DO UPDATE SET companies = excluded.companies, handle = excluded.handle,
        picked_at = excluded.picked_at";
const FORGET_EMPLOYER: &str = "DELETE FROM people_employers WHERE key = ?1";
const REFERRALS: &str = "SELECT r.application_id, job.id AS job_id, job.title, job.company,
        job.board_url, job.location_text, job.score, a.stage, r.wanted_at, r.next_page, r.searched_at, r.experience,
        r.employer, r.detail, r.ended_at, a.archived_at IS NOT NULL AS is_archived,
        job.closed_at IS NOT NULL AS is_closed
    FROM referrals AS r JOIN applications AS a ON a.id = r.application_id
    JOIN jobs AS job ON job.id = a.job_id
    WHERE a.removed_at IS NULL
    ORDER BY ifnull(job.score, -1) DESC, r.wanted_at, r.application_id";
const PEOPLE: &str =
    "SELECT f.application_id, f.role, f.is_invited, c.id, c.handle, c.name, c.headline,
        c.place, c.degree, c.found_at, c.accepted_at, c.never_at, c.archived_at
    FROM referral_people AS f JOIN contacts AS c ON c.id = f.contact_id
    ORDER BY f.application_id, f.found_at, c.degree IS NULL, c.degree, c.id";
const ASKS: &str = concat!(ask!(), " ORDER BY created_at, rowid");
const GET_ASK: &str = concat!(ask!(), " WHERE id = ?1");
const QUEUE: &str =
    "INSERT INTO referral_asks (id, application_id, contact_id, kind, text, state, created_at, due_at)
    SELECT :id, :application_id, :contact_id, :kind, :text, 'queued', :now, :now
    WHERE NOT EXISTS (SELECT 1 FROM referral_asks WHERE contact_id = :contact_id AND kind = :kind
            AND state IN ('queued', 'sending', 'sent', 'unconfirmed'))
        AND EXISTS (SELECT 1 FROM contacts WHERE id = :contact_id AND never_at IS NULL)";
const SENDING: &str =
    "UPDATE referral_asks SET state = 'sending', sent_at = ?2 WHERE id = ?1 AND state = 'queued'";
const BARE: &str =
    "UPDATE referral_asks SET text = '' WHERE id = ?1 AND state = 'queued' AND kind = 'invite'";
const SPENT_NOTES: &str = "UPDATE referral_asks SET spent_notes = ?2 WHERE id = ?1";
const LATER: &str = "UPDATE referral_asks SET due_at = ?2, why = coalesce(?3, why)
    WHERE id = ?1 AND state = 'queued'";
const BACK: &str = "UPDATE referral_asks SET state = 'queued', sent_at = NULL, due_at = ?2,
        spent_notes = iif(text = '', spent_notes, NULL)
    WHERE id = ?1 AND state IN ('queued', 'sending')";
const READ_AGAIN: &str = "UPDATE referral_asks SET reads = reads + 1, due_at = ?2,
        state = iif(reads + 1 >= ?3, 'unconfirmed', state),
        settled_at = iif(reads + 1 >= ?3, ?4, NULL)
    WHERE id = ?1 AND state = 'sending' RETURNING state";
const SETTLE: &str = "UPDATE referral_asks SET state = ?2, why = ?3, settled_at = ?4,
        spent_notes = iif(?2 = 'not_sent', NULL, spent_notes)
    WHERE id = ?1 AND state IN ('queued', 'sending', 'unconfirmed')";
const NO_NOTE: &str = "UPDATE referral_asks SET text = '' WHERE id = ?1 AND kind = 'invite'
        AND NOT EXISTS (SELECT 1 FROM people_spends WHERE ask_id = ?1 AND meter = 'notes')";
const STOP: &str = "UPDATE referral_asks SET state = 'cancelled', settled_at = ?2 WHERE id = ?1 AND state = 'queued'";
const STOP_OF: &str = "UPDATE referral_asks SET state = 'cancelled', settled_at = ?2
    WHERE contact_id = ?1 AND state = 'queued'";
const STOP_OF_APPLICATION: &str = "UPDATE referral_asks SET state = 'cancelled', settled_at = ?2
    WHERE application_id = ?1 AND state = 'queued'";
const TRIES: &str = "SELECT application_id, state, finished_at, error_code, id, requested_by,
        (SELECT state FROM operations AS first WHERE first.id = operations.retry_of), max(rowid)
    FROM operations WHERE kind = ?1 AND application_id IS NOT NULL GROUP BY application_id";
const NEVER: &str = "UPDATE contacts SET never_at = ?2 WHERE id = ?1 AND never_at IS NULL";
const ACCEPTED: &str = "UPDATE contacts SET accepted_at = ?2, degree = 1
    WHERE handle = ?1 COLLATE NOCASE AND accepted_at IS NULL
        AND EXISTS (SELECT 1 FROM referral_asks WHERE contact_id = contacts.id AND kind = 'invite'
            AND state IN ('sending', 'sent', 'unconfirmed'))";
const ARCHIVE: &str = "UPDATE contacts SET archived_at = ?1
    WHERE archived_at IS NULL AND accepted_at IS NULL AND id IN (SELECT contact_id FROM referral_asks
        WHERE kind = 'invite' AND state IN ('sent', 'unconfirmed') AND sent_at <= ?2)";
const REPLY: &str = "INSERT INTO replies (id, contact_id, quote, read_at) VALUES (?1, ?2, ?3, ?4)
    ON CONFLICT (contact_id, quote) DO NOTHING";
const ANSWER: &str = "UPDATE replies SET answer = ?2 WHERE id = ?1 AND answer IS NULL";
const REPLIES: &str =
    "SELECT id, contact_id, quote, answer, read_at FROM replies ORDER BY read_at, rowid";
const HEARD: &str = "SELECT c.name, r.quote, r.answer, r.read_at
    FROM replies AS r JOIN contacts AS c ON c.id = r.contact_id
    WHERE r.answer IS NOT NULL AND r.contact_id IN (SELECT contact_id FROM referral_asks
        WHERE application_id = ?1 AND state IN ('sending', 'sent', 'unconfirmed'))
    ORDER BY r.read_at DESC, r.rowid DESC";

const REFERRER: &str = "SELECT name, contact, may_name FROM referrers WHERE job_id = ?1";
const SET_REFERRER: &str = "INSERT INTO referrers (job_id, name, contact, may_name)
    VALUES (?1, ?2, ?3, ?4) ON CONFLICT (job_id) DO UPDATE
    SET name = excluded.name, contact = excluded.contact, may_name = excluded.may_name";
const FORGET_REFERRER: &str = "DELETE FROM referrers WHERE job_id = ?1";
const REFERRED_BY: &str = "SELECT name, contact, 1 FROM (
        SELECT r.name, r.contact, 0 AS after, 0 AS at
        FROM referrers AS r JOIN applications AS a ON a.job_id = r.job_id
        WHERE a.id = ?1 AND r.may_name
        UNION ALL
        SELECT c.name, '', 1, yes.read_at
        FROM replies AS yes JOIN contacts AS c ON c.id = yes.contact_id
        WHERE yes.answer = 'yes' AND yes.contact_id IN (SELECT contact_id FROM referral_asks
            WHERE application_id = ?1 AND state IN ('sending', 'sent', 'unconfirmed'))
            AND NOT EXISTS (SELECT 1 FROM replies AS no WHERE no.contact_id = yes.contact_id
                AND no.answer = 'no' AND (no.read_at, no.rowid) > (yes.read_at, yes.rowid))
    ) ORDER BY after, at LIMIT 1";

pub(crate) const STATEMENTS: &[&str] = &[
    ACCOUNT,
    SET_ACCOUNT,
    SPENDS,
    SPEND,
    FORGET_SPENDS,
    REFUND,
    PAUSES,
    PAUSE,
    CLEAR_PAUSES,
    FIND,
    FIT,
    SEARCHED,
    WANT,
    PITCH,
    END,
    EMPLOYERS,
    SET_EMPLOYER,
    FORGET_EMPLOYER,
    REFERRALS,
    PEOPLE,
    ASKS,
    GET_ASK,
    QUEUE,
    SENDING,
    BARE,
    SPENT_NOTES,
    LATER,
    BACK,
    READ_AGAIN,
    SETTLE,
    NO_NOTE,
    STOP,
    STOP_OF,
    STOP_OF_APPLICATION,
    TRIES,
    NEVER,
    ACCEPTED,
    ARCHIVE,
    REPLY,
    ANSWER,
    REPLIES,
    HEARD,
    REFERRER,
    SET_REFERRER,
    FORGET_REFERRER,
    REFERRED_BY,
];

const LONGEST_WINDOW_MS: i64 = 31 * 24 * 60 * 60 * 1_000;

/// Where the candidate's account on the site stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "PeopleAccountState")
)]
#[serde(rename_all = "snake_case")]
pub enum AccountState {
    /// The candidate has not connected it, or disconnected it.
    Off,
    Connected,
    SignedOut,
    /// The site asks the candidate to prove who they are.
    Checkpoint,
    /// The session works again after a check, and the candidate has not said that asks go on.
    ToContinue,
}

/// How far a cap drops after the site gave a signal, and whether the pause doubles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum BackOff {
    Safest,
    Moderate,
    MostAggressive,
}

/// What the site showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "PeopleSignal")
)]
#[serde(rename_all = "snake_case")]
pub enum Signal {
    /// It asked the app to slow down.
    Throttled,
    /// It takes no more sends of 1 kind.
    Limit,
    /// It limits the account.
    Restricted,
}

/// What a person does at the company, from their own headline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "PersonRole")
)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    HiringManager,
    Peer,
    Recruiter,
    Leadership,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "AskKind")
)]
#[serde(rename_all = "snake_case")]
pub enum AskKind {
    /// A connection invite. Its text is the note, and an empty one goes with no note.
    Invite,
    Message,
}

/// Where an ask stands. From `sending` on it went out or may have.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum AskState {
    Queued,
    /// The app is past the click, and reads what became of it.
    Sending,
    Sent,
    /// Nothing went out, and the site proves it.
    NotSent,
    /// The app cannot tell. It never sends it again.
    Unconfirmed,
    /// The candidate stopped it before it went out.
    Cancelled,
}

/// Why nothing goes to a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum NotAsked {
    /// The candidate said never to ask them.
    Never,
    /// The candidate stopped the ask.
    Stopped,
    /// The candidate had invited them before the app found them.
    AlreadyInvited,
    /// The site wants their email address with an invite.
    AsksForEmail,
    /// The site offers no invite to them.
    NoInvite,
    /// The site has no page of them any more.
    PersonGone,
    AlreadyConnected,
    /// The site takes no message to them.
    NotConnected,
    /// The name on their page can be another person's.
    AnotherName,
    /// The address of their page leads to another one now.
    ProfileMoved,
    /// The page changed the text before it went out.
    TextChanged,
    /// The chat that opened was not theirs alone, 2 times.
    WrongChat,
    /// A message of the candidate's own waits in the box.
    DraftInTheWay,
    /// It never showed on the site.
    NotThere,
}

/// What a reply says to the ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "ReplyAnswer")
)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Yes,
    No,
    /// A question, or a request such as a link to the job.
    Other,
}

macro_rules! stored_by_name {
    ($($name:ty),*) => {$(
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
    )*};
}

stored_by_name!(
    AccountState,
    BackOff,
    Signal,
    Role,
    AskKind,
    AskState,
    NotAsked,
    Answer
);

/// The candidate's account on the site, and what they chose for the asks. Every time in these tables is
/// in milliseconds since the Unix epoch.
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub state: AccountState,
    pub state_since: i64,
    /// The candidate's name on the site.
    pub name: String,
    /// When the app last read the session as working.
    pub checked_at: Option<i64>,
    /// When the app last read the replies.
    pub read_at: Option<i64>,
    /// No ask goes out before this.
    pub next_send_at: i64,
    /// The core's word for what the candidate pays the site for.
    pub membership: String,
    pub risk_pct: u8,
    pub overrides: Value,
    pub back_off: BackOff,
    /// Whether the app asks for a referral before it applies.
    pub asks_first: bool,
    /// Whether the invite's note carries the ask.
    pub note_asks: bool,
    pub people_per_job: u8,
    pub wait_days: u8,
}

impl Account {
    /// Whether an ask may go out at all.
    pub fn asks_people(&self) -> bool {
        self.asks_first && self.state != AccountState::Off
    }
}

/// 1 thing the account did on the site, by the core's word for its kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spend {
    pub meter: String,
    pub spent_at: i64,
}

/// A time in which the site gets no work of the kind that drew a signal.
#[derive(Clone, Debug, PartialEq)]
pub struct Pause {
    pub signal: Signal,
    /// The kind of send that a limit stops. Any other signal stops everything.
    pub meter: Option<String>,
    /// How much the account had done when the signal came, for the core.
    pub counted: Value,
    pub wait_ms: i64,
    pub started_at: i64,
    /// `None` when the site says that it lasts for good.
    pub until_at: Option<i64>,
    /// When the site answered as it should again.
    pub cleared_at: Option<i64>,
}

/// A person as a search of the site shows them.
#[derive(Clone, Debug)]
pub struct Found {
    pub handle: String,
    pub name: String,
    pub headline: String,
    pub place: String,
    pub degree: Option<u8>,
    pub role: Role,
    pub is_invited: bool,
}

/// What the app says of the candidate in every ask for 1 job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pitch {
    pub experience: String,
    pub employer: String,
    /// A line of the candidate's own resume, for the message after an accept.
    pub detail: String,
}

/// A company as the site lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "ListedCompany")
)]
pub struct Company {
    /// The last part of the address of its page.
    pub handle: String,
    pub name: String,
    /// What the site says under the name, such as the trade and the city.
    pub about: String,
}

/// Which company on the site an employer is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Employer {
    pub key: String,
    /// The companies that it could be.
    pub companies: Vec<Company>,
    /// The one that it is, or none until somebody says, and none when it is none of them.
    pub handle: Option<String>,
    /// When the app or the candidate said which. The candidate has to say it while there is no time.
    pub picked_at: Option<i64>,
}

/// An application that waits for a referral, or waited.
#[derive(Clone, Debug)]
pub struct Referral {
    pub application_id: String,
    pub job_id: String,
    pub title: String,
    pub company: String,
    /// The employer's own job board, or none for a job that came from no board.
    pub board_url: Option<String>,
    pub place: String,
    pub score: Option<u8>,
    pub stage: crate::applications::Stage,
    pub wanted_at: i64,
    /// The page of the search that comes next, from 1.
    pub next_page: u32,
    pub searched_at: Option<i64>,
    pub pitch: Option<Pitch>,
    /// When the wait ended and the application went on.
    pub ended_at: Option<i64>,
    /// Whether the candidate put the application away.
    pub is_archived: bool,
    /// Whether the board closed the posting.
    pub is_closed: bool,
}

/// The last operation of 1 kind for an application.
#[derive(Clone, Debug)]
pub struct Try {
    pub id: String,
    pub application_id: String,
    pub requested_by: RequestedBy,
    pub state: State,
    pub ended_at: Option<i64>,
    pub error_code: Option<String>,
    /// How the one ended that this one repeats.
    pub repeats: Option<State>,
}

/// A person the app found for an application.
#[derive(Clone, Debug)]
pub struct Person {
    pub application_id: String,
    pub role: Role,
    /// An invite from the candidate waited for this person before the app found them.
    pub is_invited: bool,
    pub contact_id: String,
    pub handle: String,
    pub name: String,
    pub headline: String,
    pub place: String,
    pub degree: Option<u8>,
    pub found_at: i64,
    pub accepted_at: Option<i64>,
    /// When the candidate said never to ask this person.
    pub never_at: Option<i64>,
    pub archived_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub id: String,
    pub application_id: String,
    pub contact_id: String,
    pub kind: AskKind,
    pub text: String,
    pub state: AskState,
    /// Why nothing went out.
    pub why: Option<NotAsked>,
    /// How often the app looked for it on the site and found nothing.
    pub reads: u32,
    pub created_at: i64,
    /// When the app may next send it, or read what became of it.
    pub due_at: i64,
    pub sent_at: Option<i64>,
    pub settled_at: Option<i64>,
    /// How many notes the account had for the month, when this invite took the last one or found none left.
    pub spent_notes: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub id: String,
    pub contact_id: String,
    /// Its first line.
    pub quote: String,
    /// `None` until a model has read it.
    pub answer: Option<Answer>,
    pub read_at: i64,
}

/// A reply that a model has read, from a person whom 1 application asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub name: String,
    /// The first line of the reply.
    pub quote: String,
    pub answer: Answer,
    pub read_at: i64,
}

/// A person outside the people site who refers the candidate for 1 job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Referrer {
    pub name: String,
    /// An email address, a phone number or nothing.
    pub contact: String,
    /// They said that the candidate may use their name. Without it, a form that asks gets "No".
    pub may_name: bool,
}

pub fn account(db: &Connection) -> Result<Account, StoreError> {
    Ok(db.query_row(ACCOUNT, [], |row| {
        Ok(Account {
            state: row.get(0)?,
            state_since: row.get(1)?,
            name: row.get(2)?,
            checked_at: row.get(3)?,
            read_at: row.get(4)?,
            next_send_at: row.get(5)?,
            membership: row.get(6)?,
            risk_pct: row.get(7)?,
            overrides: row.get(8)?,
            back_off: row.get(9)?,
            asks_first: row.get(10)?,
            note_asks: row.get(11)?,
            people_per_job: row.get(12)?,
            wait_days: row.get(13)?,
        })
    })?)
}

pub fn set_account(db: &Connection, account: &Account) -> Result<(), StoreError> {
    db.execute(
        SET_ACCOUNT,
        named_params! {
            ":state": account.state.to_string(),
            ":state_since": account.state_since,
            ":name": account.name,
            ":checked_at": account.checked_at,
            ":read_at": account.read_at,
            ":next_send_at": account.next_send_at,
            ":membership": account.membership,
            ":risk_pct": account.risk_pct,
            ":overrides": account.overrides,
            ":back_off": account.back_off.to_string(),
            ":asks_first": account.asks_first,
            ":note_asks": account.note_asks,
            ":people_per_job": account.people_per_job,
            ":wait_days": account.wait_days,
        },
    )?;
    Ok(())
}

/// What the account did in the longest window of a budget, the oldest first.
pub fn spends(db: &Connection, now: i64) -> Result<Vec<Spend>, StoreError> {
    let mut query = db.prepare(SPENDS)?;
    let rows = query.query_map([now - LONGEST_WINDOW_MS], |row| {
        Ok(Spend {
            meter: row.get(0)?,
            spent_at: row.get(1)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Counts 1 thing the account does, before it does it.
pub fn spend(db: &Connection, meter: &str, ask: Option<&str>, now: i64) -> Result<(), StoreError> {
    db.execute(FORGET_SPENDS, [now - LONGEST_WINDOW_MS])?;
    db.execute(SPEND, (new_id(), meter, ask, now))?;
    Ok(())
}

/// Every pause there was, the newest first.
pub fn pauses(db: &Connection) -> Result<Vec<Pause>, StoreError> {
    let mut query = db.prepare(PAUSES)?;
    let rows = query.query_map([], |row| {
        Ok(Pause {
            signal: row.get(0)?,
            meter: row.get(1)?,
            counted: row.get(2)?,
            wait_ms: row.get(3)?,
            started_at: row.get(4)?,
            until_at: row.get(5)?,
            cleared_at: row.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn pause(db: &Connection, pause: &Pause) -> Result<(), StoreError> {
    db.execute(
        PAUSE,
        (
            new_id(),
            pause.signal.to_string(),
            &pause.meter,
            &pause.counted,
            pause.wait_ms,
            pause.started_at,
            pause.until_at,
        ),
    )?;
    Ok(())
}

/// Ends the pauses whose time is over, once the site answered as it should.
pub fn clear_pauses(db: &Connection, now: i64) -> Result<(), StoreError> {
    db.execute(CLEAR_PAUSES, [now])?;
    Ok(())
}

/// Starts the wait of an application for a referral. One that ended starts again.
pub fn want(db: &Connection, application_id: &str, now: i64) -> Result<(), StoreError> {
    db.execute(WANT, (application_id, now))?;
    Ok(())
}

/// Keeps the people of 1 search page for an application, and returns how many it had not found before.
pub fn found(
    db: &Connection,
    application_id: &str,
    people: &[Found],
    now: i64,
) -> Result<usize, StoreError> {
    let mut new = 0;
    for person in people {
        let contact: String = db.query_row(
            FIND,
            named_params! {
                ":id": new_id(),
                ":handle": person.handle,
                ":name": person.name,
                ":headline": person.headline,
                ":place": person.place,
                ":degree": person.degree,
                ":now": now,
            },
            |row| row.get(0),
        )?;
        let role = person.role.to_string();
        new += db.execute(FIT, (application_id, contact, role, person.is_invited, now))?;
    }
    db.execute(SEARCHED, (application_id, now))?;
    Ok(new)
}

pub fn set_pitch(db: &Connection, application_id: &str, pitch: &Pitch) -> Result<(), StoreError> {
    let Pitch {
        experience,
        employer,
        detail,
    } = pitch;
    db.execute(PITCH, (application_id, experience, employer, detail))?;
    Ok(())
}

/// Ends the wait of an application. The asks that are queued still go out.
pub fn end(db: &Connection, application_id: &str, now: i64) -> Result<(), StoreError> {
    db.execute(END, (application_id, now))?;
    Ok(())
}

/// Stops every ask for an application that has not gone out.
pub fn stop_all(db: &Connection, application_id: &str, now: i64) -> Result<usize, StoreError> {
    Ok(db.execute(STOP_OF_APPLICATION, (application_id, now))?)
}

/// The last operation of `kind` for each application that had one.
pub fn tries(db: &Connection, kind: &str) -> Result<Vec<Try>, StoreError> {
    let mut query = db.prepare(TRIES)?;
    let rows = query.query_map([kind], |row| {
        Ok(Try {
            application_id: row.get(0)?,
            state: row.get(1)?,
            ended_at: row.get(2)?,
            error_code: row.get(3)?,
            id: row.get(4)?,
            requested_by: row.get(5)?,
            repeats: row.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Every employer that the app looked up on the site.
pub fn employers(db: &Connection) -> Result<Vec<Employer>, StoreError> {
    let mut query = db.prepare(EMPLOYERS)?;
    let rows = query.query_map([], |row| {
        let companies: Value = row.get(1)?;
        Ok(Employer {
            key: row.get(0)?,
            companies: serde_json::from_value(companies).map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(1, Type::Text, Box::new(error))
            })?,
            handle: row.get(2)?,
            picked_at: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn set_employer(db: &Connection, employer: &Employer) -> Result<(), StoreError> {
    let Employer {
        key,
        companies,
        handle,
        picked_at,
    } = employer;
    db.execute(SET_EMPLOYER, (key, json!(companies), handle, picked_at))?;
    Ok(())
}

/// The next look at the site finds the employer's company anew.
pub fn forget_employer(db: &Connection, key: &str) -> Result<(), StoreError> {
    db.execute(FORGET_EMPLOYER, [key])?;
    Ok(())
}

/// Every application that waits or waited for a referral, the best-scored job first.
pub fn referrals(db: &Connection) -> Result<Vec<Referral>, StoreError> {
    let mut query = db.prepare(REFERRALS)?;
    let rows = query.query_map([], referral)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn referral(row: &Row<'_>) -> rusqlite::Result<Referral> {
    let experience: Option<String> = row.get("experience")?;
    let pitch = match experience {
        Some(experience) => Some(Pitch {
            experience,
            employer: row.get("employer")?,
            detail: row.get("detail")?,
        }),
        None => None,
    };
    Ok(Referral {
        application_id: row.get("application_id")?,
        job_id: row.get("job_id")?,
        title: row.get("title")?,
        company: row.get("company")?,
        board_url: row.get("board_url")?,
        place: row.get("location_text")?,
        score: row.get("score")?,
        stage: row.get("stage")?,
        wanted_at: row.get("wanted_at")?,
        next_page: row.get("next_page")?,
        searched_at: row.get("searched_at")?,
        pitch,
        ended_at: row.get("ended_at")?,
        is_archived: row.get("is_archived")?,
        is_closed: row.get("is_closed")?,
    })
}

/// Every person the app found, by application.
pub fn people(db: &Connection) -> Result<Vec<Person>, StoreError> {
    let mut query = db.prepare(PEOPLE)?;
    let rows = query.query_map([], |row| {
        Ok(Person {
            application_id: row.get(0)?,
            role: row.get(1)?,
            is_invited: row.get(2)?,
            contact_id: row.get(3)?,
            handle: row.get(4)?,
            name: row.get(5)?,
            headline: row.get(6)?,
            place: row.get(7)?,
            degree: row.get(8)?,
            found_at: row.get(9)?,
            accepted_at: row.get(10)?,
            never_at: row.get(11)?,
            archived_at: row.get(12)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Every ask, the oldest first.
pub fn asks(db: &Connection) -> Result<Vec<Ask>, StoreError> {
    let mut query = db.prepare(ASKS)?;
    let rows = query.query_map([], ask)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub fn get_ask(db: &Connection, id: &str) -> Result<Option<Ask>, StoreError> {
    Ok(db.query_row(GET_ASK, [id], ask).optional()?)
}

fn ask(row: &Row<'_>) -> rusqlite::Result<Ask> {
    Ok(Ask {
        id: row.get("id")?,
        application_id: row.get("application_id")?,
        contact_id: row.get("contact_id")?,
        kind: row.get("kind")?,
        text: row.get("text")?,
        state: row.get("state")?,
        why: row.get("why")?,
        reads: row.get("reads")?,
        created_at: row.get("created_at")?,
        due_at: row.get("due_at")?,
        sent_at: row.get("sent_at")?,
        settled_at: row.get("settled_at")?,
        spent_notes: row.get("spent_notes")?,
    })
}

/// Queues an ask. `false` says that this person has 1 of the kind, or is never to be asked.
pub fn queue(
    db: &Connection,
    application_id: &str,
    contact_id: &str,
    kind: AskKind,
    text: &str,
    now: i64,
) -> Result<bool, StoreError> {
    let queued = db.execute(
        QUEUE,
        named_params! {
            ":id": new_id(),
            ":application_id": application_id,
            ":contact_id": contact_id,
            ":kind": kind.to_string(),
            ":text": text,
            ":now": now,
        },
    )?;
    Ok(queued == 1)
}

/// Passes the point of no return of an ask, before the click, and counts what it spends. `false` says
/// that it may not go out: it went out before, or the candidate stopped it.
pub fn sending(db: &Connection, id: &str, meters: &[&str], now: i64) -> Result<bool, StoreError> {
    if db.execute(SENDING, (id, now))? != 1 {
        return Ok(false);
    }
    for meter in meters {
        spend(db, meter, Some(id), now)?;
    }
    Ok(true)
}

/// Takes the note off an invite that has not gone out.
pub fn make_bare(db: &Connection, id: &str) -> Result<(), StoreError> {
    db.execute(BARE, [id])?;
    Ok(())
}

/// Keeps that an invite took the last of the month's `most` notes, or found none left.
pub fn spent_notes(db: &Connection, id: &str, most: u32) -> Result<(), StoreError> {
    db.execute(SPENT_NOTES, (id, most))?;
    Ok(())
}

/// Keeps an ask that nobody tried to send for a later time.
pub fn put_off(
    db: &Connection,
    id: &str,
    due_at: i64,
    why: Option<NotAsked>,
) -> Result<(), StoreError> {
    db.execute(LATER, (id, due_at, why.map(|why| why.to_string())))?;
    Ok(())
}

/// Goes back before the point of no return, when the site says that nothing went out, and gives back
/// what it counted.
pub fn put_back(db: &Connection, id: &str, due_at: i64) -> Result<(), StoreError> {
    db.execute(BACK, (id, due_at))?;
    db.execute(REFUND, [id])?;
    Ok(())
}

/// Keeps that the site shows no trace of an ask that may have gone out. After `most` such reads nobody
/// can tell.
pub fn read_again(
    db: &Connection,
    id: &str,
    due_at: i64,
    most: u32,
    now: i64,
) -> Result<Option<AskState>, StoreError> {
    let state = db.query_row(READ_AGAIN, (id, due_at, most, now), |row| row.get(0));
    Ok(state.optional()?)
}

/// Keeps that an ask is on the site. An invite that no note was counted for went out bare.
pub fn sent(db: &Connection, id: &str, now: i64) -> Result<(), StoreError> {
    db.execute(SETTLE, (id, AskState::Sent.to_string(), None::<&str>, now))?;
    db.execute(NO_NOTE, [id])?;
    Ok(())
}

/// Keeps that nothing went out, and gives back what it counted.
pub fn not_sent(db: &Connection, id: &str, why: NotAsked, now: i64) -> Result<(), StoreError> {
    let state = AskState::NotSent.to_string();
    db.execute(SETTLE, (id, state, Some(why.to_string()), now))?;
    db.execute(REFUND, [id])?;
    Ok(())
}

/// Stops an ask before it goes out. `false` says that it went out, or may have.
pub fn stop(db: &Connection, id: &str, now: i64) -> Result<bool, StoreError> {
    Ok(db.execute(STOP, (id, now))? == 1)
}

/// Keeps that the candidate wants nothing more sent to a person.
pub fn never_ask(db: &Connection, contact_id: &str, now: i64) -> Result<(), StoreError> {
    db.execute(NEVER, (contact_id, now))?;
    db.execute(STOP_OF, (contact_id, now))?;
    Ok(())
}

/// Keeps who accepted an invite of the app, by the last part of their address. It returns how many did.
pub fn accepted(db: &Connection, handles: &[String], now: i64) -> Result<usize, StoreError> {
    let mut accept = db.prepare(ACCEPTED)?;
    handles
        .iter()
        .try_fold(0, |sum, handle| Ok(sum + accept.execute((handle, now))?))
}

/// Puts away each person whose invite went out before `sent_before` and who never accepted.
pub fn archive_stale(db: &Connection, sent_before: i64, now: i64) -> Result<usize, StoreError> {
    Ok(db.execute(ARCHIVE, (now, sent_before))?)
}

/// Keeps the first line of a reply. `false` says that it was there.
pub fn reply(db: &Connection, contact_id: &str, quote: &str, now: i64) -> Result<bool, StoreError> {
    Ok(db.execute(REPLY, (new_id(), contact_id, quote, now))? == 1)
}

pub fn answer(db: &Connection, reply_id: &str, answer: Answer) -> Result<(), StoreError> {
    db.execute(ANSWER, (reply_id, answer.to_string()))?;
    Ok(())
}

/// Every reply, the oldest first.
pub fn replies(db: &Connection) -> Result<Vec<Reply>, StoreError> {
    let mut query = db.prepare(REPLIES)?;
    let rows = query.query_map([], |row| {
        Ok(Reply {
            id: row.get(0)?,
            contact_id: row.get(1)?,
            quote: row.get(2)?,
            answer: row.get(3)?,
            read_at: row.get(4)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// What the people whom an application asked wrote back, the newest first.
pub fn heard(db: &Connection, application_id: &str) -> Result<Vec<Heard>, StoreError> {
    let mut query = db.prepare(HEARD)?;
    let rows = query.query_map([application_id], |row| {
        Ok(Heard {
            name: row.get(0)?,
            quote: row.get(1)?,
            answer: row.get(2)?,
            read_at: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn referrer_of(row: &Row<'_>) -> rusqlite::Result<Referrer> {
    Ok(Referrer {
        name: row.get(0)?,
        contact: row.get(1)?,
        may_name: row.get(2)?,
    })
}

/// The person whom the candidate entered for a job.
pub fn referrer(db: &Connection, job_id: &str) -> Result<Option<Referrer>, StoreError> {
    let found = db.query_row(REFERRER, [job_id], referrer_of);
    Ok(found.optional()?)
}

pub fn set_referrer(
    db: &Connection,
    job_id: &str,
    referrer: Option<&Referrer>,
) -> Result<(), StoreError> {
    match referrer {
        Some(Referrer {
            name,
            contact,
            may_name,
        }) => db.execute(SET_REFERRER, (job_id, name, contact, may_name))?,
        None => db.execute(FORGET_REFERRER, [job_id])?,
    };
    Ok(())
}

/// Whom a form of an application may name as its referrer: the person the candidate entered with their
/// permission, or else the first one whom the app asked and who said yes and took nothing back.
pub fn referred_by(db: &Connection, application_id: &str) -> Result<Option<Referrer>, StoreError> {
    let found = db.query_row(REFERRED_BY, [application_id], referrer_of);
    Ok(found.optional()?)
}
