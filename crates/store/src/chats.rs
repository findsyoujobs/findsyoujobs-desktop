//! Casey's chats: their messages, their level, and what the user read of them
//! (`coding-agent/specs/13-chat-agent.md` section 5.2).

use rusqlite::types::{FromSql, FromSqlResult, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row, named_params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ops::{State, named};
use crate::{StoreError, new_id};

macro_rules! is_unread {
    () => {
        "ifnull((SELECT max(created_at) FROM chat_messages
            WHERE chat_id = chats.id AND role = 'casey') > ifnull(chats.read_at, 0), 0)"
    };
}

macro_rules! chats {
    () => {
        concat!(
            "SELECT chats.id, chats.title, chats.face, chats.level, chats.updated_at, chats.job_id,
                job.title, job.company, turn.id, turn.state, last.body, last.error_code,
                EXISTS (SELECT 1 FROM chat_messages WHERE operation_id = last.operation_id
                    AND role = 'casey' AND card_state = 'done'), ",
            is_unread!(),
            " FROM chats LEFT JOIN jobs AS job ON job.id = chats.job_id
            LEFT JOIN operations AS turn ON turn.id = chats.turn_id AND turn.finished_at IS NULL
            LEFT JOIN chat_messages AS last ON last.rowid = (SELECT max(rowid) FROM chat_messages
                WHERE chat_id = chats.id AND role <> 'tool' AND card IS NULL)"
        )
    };
}

macro_rules! messages {
    () => {
        "SELECT rowid, id, operation_id, role, body, sees, card, card_state, error_code, created_at
        FROM chat_messages"
    };
}

const LIST: &str = concat!(
    chats!(),
    " ORDER BY chats.updated_at DESC, chats.rowid DESC LIMIT ?1 OFFSET ?2"
);
const GET: &str = concat!(chats!(), " WHERE chats.id = ?1");
const COUNTS: &str = concat!(
    "SELECT count(*), ifnull(sum(",
    is_unread!(),
    "), 0) FROM chats"
);
const NEW: &str = "INSERT INTO chats (id, title, job_id, face, created_at, updated_at)
    VALUES (?1, '', ?2, (ifnull((SELECT face FROM chats ORDER BY rowid DESC LIMIT 1), 11) + 1) % 12,
        ?3, ?3)";
const TO_OPEN: &str = "SELECT id FROM chats WHERE job_id IS ?1
    AND (job_id IS NOT NULL OR NOT EXISTS (SELECT 1 FROM chat_messages WHERE chat_id = chats.id))
    ORDER BY rowid DESC LIMIT 1";
const RENAME: &str = "UPDATE chats SET title = ?2 WHERE id = ?1";
const NAME: &str = "UPDATE chats SET title = ?2 WHERE id = ?1 AND title = ''";
const SET_LEVEL: &str = "UPDATE chats SET level = ?2 WHERE id = ?1";
const DELETE: &str = "DELETE FROM chats WHERE id = ?1";
const READ: &str = "UPDATE chats SET read_at = (SELECT max(?2, ifnull(max(created_at), 0))
        FROM chat_messages WHERE chat_id = ?1)
    WHERE id = ?1";
const ADD: &str = "INSERT INTO chat_messages
        (id, chat_id, operation_id, role, body, sees, card, card_state, error_code, created_at)
    VALUES (:id, :chat_id, :operation_id, :role, :body, :sees, :card, :card_state, :error_code, :now)";
const TOUCH: &str = "UPDATE chats SET updated_at = ?2 WHERE id = ?1";
const SET_BODY: &str = "UPDATE chat_messages SET body = ?2 WHERE id = ?1";
const SET_CARD: &str = "UPDATE chat_messages SET card = ?2, card_state = ?3 WHERE id = ?1";
const STEP: &str = "SELECT id FROM chat_messages WHERE operation_id = ?1 AND role = 'tool' ORDER BY rowid DESC LIMIT 1";
const SET_UNDO: &str =
    "UPDATE chat_messages SET card = json_set(card, '$.undo[#-1].args.is_enabled', json(?2))
    WHERE card ->> '$.undo[#-1].tool' = 'sources.set_enabled' AND card ->> '$.undo[#-1].args.source' = ?1
        AND CASE role WHEN 'tool' THEN body ->> '$.call.tool' END IN ('sources.follow', 'sources.unfollow')";
const ALL: &str = concat!(messages!(), " WHERE chat_id = ?1 ORDER BY rowid");
const LAST: &str = concat!(
    messages!(),
    " WHERE chat_id = ?1 ORDER BY rowid DESC LIMIT ?2"
);
const CALLS: &str = "SELECT count(*) FROM chat_messages WHERE operation_id = ?1 AND role = 'tool'";
const TAKE_TURN: &str = "UPDATE chats SET turn_id = ?2 WHERE id = ?1
    AND NOT EXISTS (SELECT 1 FROM operations WHERE id = chats.turn_id AND finished_at IS NULL)";
const END_TURN: &str = "UPDATE chats SET turn_id = NULL WHERE id = ?1 AND NOT EXISTS
    (SELECT 1 FROM chat_messages WHERE chat_id = ?1 AND role = 'user' AND rowid > ?2)";
const STOP_TURN: &str = "UPDATE chats SET turn_id = NULL WHERE turn_id = ?1 RETURNING id";

pub(crate) const STATEMENTS: &[&str] = &[
    LIST, GET, COUNTS, NEW, TO_OPEN, RENAME, NAME, SET_LEVEL, DELETE, READ, ADD, TOUCH, SET_BODY,
    SET_CARD, STEP, SET_UNDO, ALL, LAST, CALLS, TAKE_TURN, END_TURN, STOP_TURN,
];

/// What a chat lets Casey do on its own. A level only narrows what the autopilot switches allow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Autopilot,
    /// Plans, tailors and fills, and sends no invite, message or application.
    NoSending,
    /// Reads the user's data and writes documents. Opens no site.
    ReadOnly,
}

/// Who a message is from. `tool` is 1 step of Casey's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "ChatRole")
)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Casey,
    Tool,
}

/// Whether a card still has something to come: a plan its next step, a change its undo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum CardState {
    Open,
    Done,
}

macro_rules! stored_as_its_word {
    ($($word:ty),+) => {$(
        impl std::fmt::Display for $word {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.serialize(formatter)
            }
        }

        impl FromSql for $word {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                named(value)
            }
        }
    )+};
}

stored_as_its_word!(Level, Role, CardState);

/// 1 chat as the list shows it.
pub struct Chat {
    pub id: String,
    /// Empty until the user writes or names it.
    pub title: String,
    /// Which of the 12 faces it wears.
    pub face: u8,
    pub level: Level,
    pub updated_at: i64,
    /// The job it is about: its id, its title and its company.
    pub job: Option<(String, String, String)>,
    /// The turn that has not ended.
    pub turn: Option<(String, State)>,
    /// The text of the newest message, or its error code, or nothing before the first.
    pub last: Option<(String, Option<String>)>,
    /// Whether the newest message ends a turn whose plan is done.
    pub plan_done: bool,
    pub is_unread: bool,
}

impl Chat {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let job_id: Option<String> = row.get(5)?;
        let turn_id: Option<String> = row.get(8)?;
        let last: Option<String> = row.get(10)?;
        Ok(Self {
            id: row.get(0)?,
            title: row.get(1)?,
            face: row.get(2)?,
            level: row.get(3)?,
            updated_at: row.get(4)?,
            job: job_id
                .map(|id| Ok::<_, rusqlite::Error>((id, row.get(6)?, row.get(7)?)))
                .transpose()?,
            turn: turn_id
                .map(|id| Ok::<_, rusqlite::Error>((id, row.get(9)?)))
                .transpose()?,
            last: last
                .map(|body| Ok::<_, rusqlite::Error>((body, row.get(11)?)))
                .transpose()?,
            plan_done: row.get(12)?,
            is_unread: row.get(13)?,
        })
    }
}

/// A message to keep.
#[derive(Clone, Copy)]
pub struct New<'a> {
    pub chat_id: &'a str,
    /// The turn that writes it, or none for the user's own.
    pub operation_id: Option<&'a str>,
    pub role: Role,
    /// The text, or a step of Casey's as JSON.
    pub body: &'a str,
    /// What the user looked at when they wrote it, as JSON.
    pub sees: Option<&'a Value>,
    pub card: Option<&'a Value>,
    /// Why Casey stopped, when the message says that instead of a text.
    pub error_code: Option<&'a str>,
}

impl<'a> New<'a> {
    /// An empty message of the user's.
    pub fn in_chat(chat_id: &'a str) -> Self {
        Self {
            chat_id,
            operation_id: None,
            role: Role::User,
            body: "",
            sees: None,
            card: None,
            error_code: None,
        }
    }
}

/// 1 message, by its place in the chat.
pub struct Message {
    pub place: i64,
    pub id: String,
    pub operation_id: Option<String>,
    pub role: Role,
    pub body: String,
    pub sees: Option<Value>,
    pub card: Option<(Value, CardState)>,
    pub error_code: Option<String>,
    pub created_at: i64,
}

impl Message {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let state: Option<CardState> = row.get(7)?;
        Ok(Self {
            place: row.get(0)?,
            id: row.get(1)?,
            operation_id: row.get(2)?,
            role: row.get(3)?,
            body: row.get(4)?,
            sees: row.get(5)?,
            card: state
                .map(|state| Ok::<_, rusqlite::Error>((row.get(6)?, state)))
                .transpose()?,
            error_code: row.get(8)?,
            created_at: row.get(9)?,
        })
    }
}

/// How many chats there are, how many of them are unread, and 1 page of them, the newest first.
pub fn list(db: &Connection, offset: u32, limit: u8) -> Result<(u32, u32, Vec<Chat>), StoreError> {
    let (total, unread) = db.query_row(COUNTS, [], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let mut list = db.prepare_cached(LIST)?;
    let rows = list.query_map((limit, offset), Chat::from_row)?;
    Ok((total, unread, rows.collect::<Result<_, _>>()?))
}

pub fn get(db: &Connection, id: &str) -> Result<Option<Chat>, StoreError> {
    Ok(db.query_row(GET, [id], Chat::from_row).optional()?)
}

/// Opens a chat, with the face after the newest chat's, and returns its id. A job keeps the 1 chat it
/// has, and an empty chat is as good as a new one.
pub fn open(db: &Connection, job_id: Option<&str>, now: i64) -> Result<String, StoreError> {
    let old = db
        .query_row(TO_OPEN, [job_id], |row| row.get(0))
        .optional()?;
    if let Some(old) = old {
        return Ok(old);
    }
    let id = new_id();
    db.execute(NEW, (&id, job_id, now))?;
    Ok(id)
}

pub fn rename(db: &Connection, id: &str, title: &str) -> Result<(), StoreError> {
    db.execute(RENAME, (id, title))?;
    Ok(())
}

/// Names a chat that has no name yet.
pub fn name(db: &Connection, id: &str, title: &str) -> Result<(), StoreError> {
    db.execute(NAME, (id, title))?;
    Ok(())
}

pub fn set_level(db: &Connection, id: &str, level: Level) -> Result<(), StoreError> {
    db.execute(SET_LEVEL, (id, level.to_string()))?;
    Ok(())
}

pub fn read(db: &Connection, id: &str, now: i64) -> Result<(), StoreError> {
    db.execute(READ, (id, now))?;
    Ok(())
}

/// Deletes a chat with its messages.
pub fn delete(db: &Connection, id: &str) -> Result<(), StoreError> {
    db.execute(DELETE, [id])?;
    Ok(())
}

/// Keeps a message at the end of its chat, and returns the message's id.
pub fn add(db: &Connection, new: &New<'_>, now: i64) -> Result<String, StoreError> {
    let id = new_id();
    db.execute(
        ADD,
        named_params! {
            ":id": id,
            ":chat_id": new.chat_id,
            ":operation_id": new.operation_id,
            ":role": new.role.to_string(),
            ":body": new.body,
            ":sees": new.sees,
            ":card": new.card,
            ":card_state": new.card.map(|_| CardState::Open.to_string()),
            ":error_code": new.error_code,
            ":now": now,
        },
    )?;
    db.execute(TOUCH, (new.chat_id, now))?;
    Ok(id)
}

/// Replaces the body of a message, such as the one of a step that ended. Its card stays.
pub fn set_body(db: &Connection, id: &str, body: &str) -> Result<(), StoreError> {
    db.execute(SET_BODY, (id, body))?;
    Ok(())
}

pub fn set_card(
    db: &Connection,
    id: &str,
    card: Option<&(Value, CardState)>,
) -> Result<(), StoreError> {
    let (card, state) = card.map(|(card, state)| (card, state.to_string())).unzip();
    db.execute(SET_CARD, (id, card, state))?;
    Ok(())
}

/// The message of the step that a turn is at.
pub fn step(db: &Connection, turn: &str) -> Result<String, StoreError> {
    Ok(db.query_row(STEP, [turn], |row| row.get(0))?)
}

/// Puts the switch that the user just turned into each change that followed or unfollowed that job board, so its
/// undo leaves the switch there.
pub fn keep_switch(db: &Connection, source: &str, is_enabled: bool) -> Result<(), StoreError> {
    db.execute(SET_UNDO, (source, is_enabled.to_string()))?;
    Ok(())
}

/// Every message of a chat, the oldest first.
pub fn messages(db: &Connection, chat_id: &str) -> Result<Vec<Message>, StoreError> {
    let mut all = db.prepare_cached(ALL)?;
    let rows = all.query_map([chat_id], Message::from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The last messages of a chat, the oldest first.
pub fn last(db: &Connection, chat_id: &str, most: u8) -> Result<Vec<Message>, StoreError> {
    let mut last = db.prepare_cached(LAST)?;
    let rows = last.query_map((chat_id, most), Message::from_row)?;
    let mut rows = rows.collect::<Result<Vec<_>, _>>()?;
    rows.reverse();
    Ok(rows)
}

/// How many tools a turn called.
pub fn calls(db: &Connection, turn: &str) -> Result<u32, StoreError> {
    Ok(db.query_row(CALLS, [turn], |row| row.get(0))?)
}

/// Gives a chat its next turn, unless 1 still goes on. That one reads each new message itself.
pub fn take_turn(db: &Connection, id: &str, turn: &str) -> Result<bool, StoreError> {
    Ok(db.execute(TAKE_TURN, (id, turn))? == 1)
}

/// Ends the turn that read the chat up to `place`. It goes on, and this returns `false`, when the user
/// wrote more since.
pub fn end_turn(db: &Connection, id: &str, place: i64) -> Result<bool, StoreError> {
    Ok(db.execute(END_TURN, (id, place))? == 1)
}

/// Ends the turn that the user stopped, and says so in its chat. A turn that had ended before the stop
/// keeps its last words, and an operation that is no turn has no chat.
pub fn stopped(db: &Connection, turn: &str, now: i64) -> Result<(), StoreError> {
    let chat: Option<String> = db
        .query_row(STOP_TURN, [turn], |row| row.get(0))
        .optional()?;
    if let Some(chat) = chat {
        let line = New {
            operation_id: Some(turn),
            role: Role::Casey,
            error_code: Some("turn_stopped"),
            ..New::in_chat(&chat)
        };
        add(db, &line, now)?;
    }
    Ok(())
}
