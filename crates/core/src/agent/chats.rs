//! The chats of the window: the list, the messages, and what the user does to them
//! (`coding-agent/specs/13-chat-agent.md` section 5.3).

use findsyoujobs_store::chats::{self as rows, Level, Role};
use findsyoujobs_store::ops::State;
use findsyoujobs_store::{Connection, StoreError, jobs};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::app::NoOutput;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::event::Event;
use crate::settings::known;

const PAGE: u8 = 30;
const LONGEST_TITLE: usize = 60;
#[cfg(feature = "schema")]
const MOST: i64 = (1 << 53) - 1;

/// The input of `chats.list`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ChatsPage {
    /// How many chats to skip, 0 when it is left out.
    pub offset: Option<u32>,
    /// The most chats to return, 30 when it is left out.
    pub limit: Option<u8>,
}

/// 1 page of the chats, the one that changed last first.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Chats {
    /// How many chats there are, on every page together.
    pub total: u32,
    /// How many of them hold a message of Casey's that the user has not read.
    pub unread: u32,
    pub chats: Vec<ChatCard>,
}

/// 1 chat in the list.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ChatCard {
    pub id: String,
    /// The user's own name for it, or the start of their first message. Empty before that.
    pub title: String,
    /// Which of Casey's 12 faces it wears, from 0 to 11, for life.
    #[cfg_attr(feature = "schema", schemars(range(min = 0, max = 11)))]
    pub face: u8,
    pub mood: Mood,
    pub level: Level,
    /// The job it is about, or null.
    pub job: Option<ChatJob>,
    /// The operation that answers now, or null while Casey does nothing.
    pub turn: Option<ChatTurn>,
    pub is_unread: bool,
    /// The newest message's text, or null when there is none or it is an error.
    pub last_text: Option<String>,
    pub last_error: Option<ErrorCode>,
    #[cfg_attr(feature = "schema", schemars(range(min = 0, max = MOST)))]
    pub updated_at: i64,
}

/// How Casey looks in a chat.
#[derive(Clone, Copy, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    Happy,
    /// A plan is done.
    Joy,
    /// A turn goes on.
    Think,
    /// The chat is empty.
    Calm,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ChatJob {
    pub id: String,
    pub title: String,
    pub company: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ChatTurn {
    pub operation_id: String,
    pub state: State,
}

/// 1 chat with its messages, the oldest first.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Chat {
    pub card: ChatCard,
    pub messages: Vec<ChatMessage>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ChatMessage {
    pub id: String,
    /// The turn that wrote it, or null for the user's own.
    pub turn_id: Option<String>,
    pub role: Role,
    /// What the user or Casey says, or empty when `error_code` says it.
    pub text: String,
    /// Why Casey stopped.
    pub error_code: Option<ErrorCode>,
    #[cfg_attr(feature = "schema", schemars(range(min = 0, max = MOST)))]
    pub created_at: i64,
}

/// The input of `chats.new`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NewChat {
    /// The job the chat is about.
    pub job_id: Option<String>,
}

/// The chat that an action is about.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ChatInput {
    pub id: String,
}

/// The input of `chats.rename`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RenameChat {
    pub id: String,
    pub title: String,
}

/// The input of `chats.set_level`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ChatLevel {
    pub id: String,
    pub level: Level,
}

pub(super) fn unknown(id: &str) -> CoreError {
    CoreError::new(ErrorCode::UnknownChat, id)
}

/// Writes in 1 chat, then tells the window that it changed.
pub(super) async fn changing<T: Send + 'static>(
    ctx: &Ctx,
    id: &str,
    job: impl FnOnce(&Connection, &str) -> Result<T, StoreError> + Send + 'static,
) -> Result<T, CoreError> {
    let (events, id) = (ctx.events.clone(), id.to_owned());
    let changed = Event::ChatChanged { id: id.clone() };
    let tell = move |_: &T| {
        if let Err(error) = events.send(changed) {
            eprintln!("no window heard that a chat changed: {error}");
        }
    };
    Ok(ctx.store.write_then(move |db| job(db, &id), tell).await?)
}

impl TryFrom<rows::Chat> for ChatCard {
    type Error = CoreError;

    fn try_from(row: rows::Chat) -> Result<Self, CoreError> {
        let mood = match (&row.turn, &row.last) {
            (Some(_), _) => Mood::Think,
            (None, None) => Mood::Calm,
            (None, Some(_)) if row.plan_done => Mood::Joy,
            (None, Some(_)) => Mood::Happy,
        };
        let (last_text, last_error) = row.last.unzip();
        let last_error = last_error.flatten();
        Ok(Self {
            id: row.id,
            title: row.title,
            face: row.face,
            mood,
            level: row.level,
            job: row
                .job
                .map(|(id, title, company)| ChatJob { id, title, company }),
            turn: row.turn.map(|(operation_id, state)| ChatTurn {
                operation_id,
                state,
            }),
            is_unread: row.is_unread,
            last_text: last_text.filter(|_| last_error.is_none()),
            last_error: last_error
                .map(|code| known("error_code", &code))
                .transpose()?,
            updated_at: row.updated_at,
        })
    }
}

fn message(row: rows::Message) -> Result<ChatMessage, CoreError> {
    let error_code = row.error_code.as_deref();
    Ok(ChatMessage {
        id: row.id,
        turn_id: row.operation_id,
        role: row.role,
        text: row.body,
        error_code: error_code
            .map(|code| known("error_code", code))
            .transpose()?,
        created_at: row.created_at,
    })
}

pub async fn list(ctx: Ctx, input: ChatsPage) -> Result<Chats, CoreError> {
    let (offset, limit) = (input.offset.unwrap_or(0), input.limit.unwrap_or(PAGE));
    let read = move |db: &_| rows::list(db, offset, limit);
    let (total, unread, chats) = ctx.store.read(read).await?;
    let chats = chats.into_iter().map(ChatCard::try_from);
    Ok(Chats {
        total,
        unread,
        chats: chats.collect::<Result<_, _>>()?,
    })
}

pub async fn get(ctx: Ctx, input: ChatInput) -> Result<Chat, CoreError> {
    let id = input.id.clone();
    let read = move |db: &_| {
        let Some(chat) = rows::get(db, &id)? else {
            return Ok(None);
        };
        Ok(Some((chat, rows::messages(db, &id)?)))
    };
    let read = ctx.store.read(read).await?;
    let (chat, messages) = read.ok_or_else(|| unknown(&input.id))?;
    let messages = messages.into_iter().map(message);
    Ok(Chat {
        messages: messages.collect::<Result<_, _>>()?,
        card: chat.try_into()?,
    })
}

async fn card(ctx: &Ctx, id: String) -> Result<ChatCard, CoreError> {
    let asked = id.clone();
    let chat = ctx.store.read(move |db| rows::get(db, &asked)).await?;
    chat.ok_or_else(|| unknown(&id))?.try_into()
}

/// Opens a chat. A job has 1 chat, and an empty chat is as good as a new one.
pub async fn open(ctx: Ctx, input: NewChat) -> Result<ChatCard, CoreError> {
    let (job_id, now) = (input.job_id.clone(), ctx.clock.now());
    let open = move |db: &_| {
        if let Some(id) = &job_id
            && jobs::get(db, id)?.is_none()
        {
            return Ok(None);
        }
        rows::open(db, job_id.as_deref(), now).map(Some)
    };
    let id = ctx.store.write(open).await?;
    let no_job = || CoreError::new(ErrorCode::UnknownJob, input.job_id.unwrap_or_default());
    change(ctx, id.ok_or_else(no_job)?, |_, _| Ok(())).await
}

/// Writes 1 change to a chat and returns the chat, or says that there is none.
async fn change(
    ctx: Ctx,
    id: String,
    write: impl FnOnce(&Connection, &str) -> Result<(), StoreError> + Send + 'static,
) -> Result<ChatCard, CoreError> {
    changing(&ctx, &id, write).await?;
    card(&ctx, id).await
}

pub async fn rename(ctx: Ctx, input: RenameChat) -> Result<ChatCard, CoreError> {
    let title = input.title.trim().to_owned();
    if title.is_empty() || title.chars().count() > LONGEST_TITLE {
        let detail = format!("a chat's name has 1 to {LONGEST_TITLE} characters");
        return Err(CoreError::new(ErrorCode::InvalidInput, detail));
    }
    change(ctx, input.id, move |db, id| rows::rename(db, id, &title)).await
}

pub async fn set_level(ctx: Ctx, input: ChatLevel) -> Result<ChatCard, CoreError> {
    change(ctx, input.id, move |db, id| {
        rows::set_level(db, id, input.level)
    })
    .await
}

pub async fn read(ctx: Ctx, input: ChatInput) -> Result<ChatCard, CoreError> {
    let now = ctx.clock.now();
    change(ctx, input.id, move |db, id| rows::read(db, id, now)).await
}

/// Deletes a chat with its messages, and stops its turn first.
pub async fn delete(ctx: Ctx, input: ChatInput) -> Result<NoOutput, CoreError> {
    let id = input.id;
    if let Some(turn) = card(&ctx, id.clone()).await?.turn {
        ctx.runner.cancel(&turn.operation_id).await?;
    }
    changing(&ctx, &id, rows::delete).await?;
    Ok(NoOutput {})
}
