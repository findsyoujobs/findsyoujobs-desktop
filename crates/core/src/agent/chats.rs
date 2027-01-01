//! The chats of the window: the list, the messages, and what the user does to them
//! (`coding-agent/specs/13-chat-agent.md` section 5.3).

use std::collections::{HashMap, HashSet};

use findsyoujobs_store::chats::{self as rows, CardState, Level, New, Role};
use findsyoujobs_store::ops::{self, RequestedBy, State, Work};
use findsyoujobs_store::{Connection, StoreError, holds, jobs, llm};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::change::{Change, FieldChange, Leaves, SourceKind, broken, to_undo};
use super::plan::Plan;
use super::reply::Call;
use super::step::{Ran, stands};
use super::turn;
use crate::app::NoOutput;
use crate::dispatch::{ACTIONS, Ctx, call};
use crate::error::{CoreError, ErrorCode};
use crate::event::Event;
use crate::llm::Kind;
use crate::llm::holds::Hold;
use crate::llm::settings::set_routes;
use crate::people;
use crate::settings::known;

const PAGE: u8 = 30;
const LONGEST_TEXT: usize = 20_000;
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
    /// What the turn, or the work that a turn queued, waits for before it goes on, or null.
    pub waits_for: Option<Hold>,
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
    /// The tool that Casey called, for a `tool` message.
    pub step: Option<ChatStep>,
    /// The plan of the turn, for the 1 message of Casey's that shows it.
    pub plan: Option<Plan>,
    /// What the tool changed, or null when nothing changed that the user can put back.
    pub change: Option<ChatChange>,
    /// Why Casey stopped.
    pub error_code: Option<ErrorCode>,
    #[cfg_attr(feature = "schema", schemars(range(min = 0, max = MOST)))]
    pub created_at: i64,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ChatStep {
    pub tool: String,
    pub state: StepState,
    pub error_code: Option<ErrorCode>,
}

/// What a tool of Casey's changed.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ChatChange {
    /// What the source is, or null for a change of something else.
    pub source: Option<SourceKind>,
    /// The title and the company of the job, or the board, or nothing for a setting.
    pub about: Vec<String>,
    /// The old value and the new one of each setting that changed.
    pub fields: Vec<FieldChange>,
    /// Whether `chats.undo` puts it back. It does so once.
    pub can_undo: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    /// A step of a plan that did not start.
    Todo,
    Running,
    /// The tool ended, and the work it queued waits for its turn, such as for credits.
    Waiting,
    Done,
    Failed,
    /// The turn ended before the tool did, or the user stopped the work that the tool queued.
    Stopped,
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

/// The input of `chats.undo`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct UndoChange {
    pub id: String,
    /// The message whose `change` goes back.
    pub message_id: String,
}

/// The input of `chats.send`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ChatSend {
    pub id: String,
    pub text: String,
    /// What the user looks at, or null when the screen says nothing of use.
    pub sees: Option<Sees>,
}

/// The screen the user is on, and what is open on it.
#[derive(Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Sees {
    pub screen: String,
    pub job_id: Option<String>,
    pub application_id: Option<String>,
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
    changing_then(ctx, id, job, |_| ()).await
}

pub(super) async fn changing_then<T: Send + 'static>(
    ctx: &Ctx,
    id: &str,
    job: impl FnOnce(&Connection, &str) -> Result<T, StoreError> + Send + 'static,
    then: impl FnOnce(&T) + Send + 'static,
) -> Result<T, CoreError> {
    let (tell, id) = (tell(ctx, id), id.to_owned());
    let job = move |db: &_| job(db, &id);
    let written = ctx.store.write_then(job, |written| {
        then(written);
        tell();
    });
    Ok(written.await?)
}

/// Tells every window that the chat changed.
fn tell(ctx: &Ctx, id: &str) -> impl FnOnce() + Send + 'static {
    let (events, changed) = (ctx.events.clone(), Event::ChatChanged { id: id.to_owned() });
    move || {
        if let Err(error) = events.send(changed) {
            eprintln!("no window heard that a chat changed: {error}");
        }
    }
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

/// `goes_on` is the turn that has not ended, and `work` is what the message's own turn queued.
fn message(
    row: rows::Message,
    goes_on: Option<&str>,
    work: &[Work],
) -> Result<ChatMessage, CoreError> {
    let has_ended = row.operation_id.as_deref() != goes_on;
    let mut plan = None;
    let mut change = None;
    let (text, step) = match row.role {
        Role::Tool => {
            let ran = Ran::read(&row.body)?;
            if let Some((changed, state)) = Change::of(&row)? {
                change = Some(ChatChange {
                    source: changed.board_steps()?.as_deref().map(SourceKind::of),
                    about: changed.about,
                    fields: changed.fields,
                    can_undo: state == CardState::Open,
                });
            }
            let (state, error_code) = match ran.outcome {
                Some(outcome) if outcome.state == StepState::Waiting => stands(work)?,
                Some(outcome) => (outcome.state, outcome.code),
                None if has_ended => (StepState::Stopped, None),
                None => (StepState::Running, None),
            };
            let step = ChatStep {
                tool: ran.call.tool,
                state,
                error_code,
            };
            (ran.say, Some(step))
        }
        Role::Casey if row.card.is_some() => {
            let mut shown = Plan::of(&row)?;
            shown.settle(stands(work)?.0);
            if has_ended {
                shown.end(StepState::Stopped, None);
            }
            plan = Some(shown);
            (row.body, None)
        }
        Role::User | Role::Casey => (row.body, None),
    };
    let error_code = row.error_code.as_deref();
    Ok(ChatMessage {
        id: row.id,
        turn_id: row.operation_id,
        role: row.role,
        text,
        step,
        plan,
        change,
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
        let messages = rows::messages(db, &id)?;
        let turns = messages.iter().filter_map(|row| row.operation_id.clone());
        let turns: HashSet<_> = turns.collect();
        let work = |turn: String| Ok((ops::work_of(db, &turn, 0)?, turn));
        let works: Result<Vec<_>, StoreError> = turns.into_iter().map(work).collect();
        let works = works?.into_iter().map(|(work, turn)| (turn, work));
        let works: HashMap<_, _> = works.collect();
        Ok(Some((chat, holds::of_chat(db, &id)?, messages, works)))
    };
    let read = ctx.store.read(read).await?;
    let (chat, hold, messages, works) = read.ok_or_else(|| unknown(&input.id))?;
    let turn = chat.turn.as_ref().map(|(id, _)| id.clone());
    let messages = messages.into_iter().map(|row| {
        let work = row.operation_id.as_ref().and_then(|turn| works.get(turn));
        let work = work.map(Vec::as_slice).unwrap_or_default();
        message(row, turn.as_deref(), work)
    });
    Ok(Chat {
        messages: messages.collect::<Result<_, _>>()?,
        waits_for: hold.map(Hold::of).transpose()?,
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

/// The first line of a message, up to the last whole word that fits in a name.
fn name_of(text: &str) -> &str {
    let line = text.lines().next().unwrap_or_default();
    let Some((end, next)) = line.char_indices().nth(LONGEST_TITLE) else {
        return line;
    };
    let kept = &line[..end];
    match kept.rsplit_once(' ') {
        Some((words, _)) if next != ' ' => words,
        _ => kept,
    }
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

/// Puts back what 1 step of Casey's changed, with the calls that its card keeps. They run as the
/// user's own. Those of a job board run in the transaction that reads the card and ends it, so the user's
/// own turn of the switch never falls between them (R5.40).
pub async fn undo(ctx: Ctx, UndoChange { id, message_id }: UndoChange) -> Result<Chat, CoreError> {
    let (now, chat, message) = (ctx.clock.now(), id.clone(), message_id.clone());
    let put_back = move |db: &Connection| {
        let change = to_undo(db, &chat, &message)?;
        let Some(steps) = change.board_steps()? else {
            return Ok(Some(change.undo));
        };
        for step in steps {
            step.take(db, now)?;
        }
        rows::set_card(db, &message, Some(&(json!(change), CardState::Done)))?;
        Ok(None)
    };
    let told = tell(&ctx, &id);
    let told = |left: &Option<_>| {
        if left.is_none() {
            told();
        }
    };
    if let Some(calls) = ctx.store.write_then(put_back, told).await? {
        let leaves = Leaves::Undone {
            chat: id.clone(),
            message: message_id,
        };
        let as_undo = Ctx {
            leaves,
            ..ctx.clone()
        };
        let undone = put_all_back(as_undo, calls).await;
        tell(&ctx, &id)();
        undone?;
    }
    get(ctx, ChatInput { id }).await
}

/// Runs the calls of an undo as the user. Calls that are more than 1 share their transaction.
async fn put_all_back(ctx: Ctx, calls: Vec<Call>) -> Result<(), CoreError> {
    match calls.first().map_or("", |call| &call.tool) {
        "llm.routes.set" => set_routes(ctx, inputs(calls)?).await.map(drop),
        "people.set" => people::set_each(ctx, inputs(calls)?).await.map(drop),
        _ => {
            for Call { tool, args } in calls {
                call(ACTIONS, ctx.clone(), &tool, Value::Object(args)).await?;
            }
            Ok(())
        }
    }
}

fn inputs<T: DeserializeOwned>(calls: Vec<Call>) -> Result<Vec<T>, CoreError> {
    let inputs = calls
        .into_iter()
        .map(|call| serde_json::from_value(Value::Object(call.args)));
    inputs.collect::<Result<_, _>>().map_err(broken)
}

/// Keeps the user's message and queues the turn that answers it. A turn that goes on reads the message
/// at its next step. One that the user stopped before the message reads no more, so the message gets a
/// turn of its own.
pub async fn send(ctx: Ctx, input: ChatSend) -> Result<ChatCard, CoreError> {
    let told_to_stop = ctx.runner.told_to_stop();
    let (id, text) = (input.id, input.text.trim().to_owned());
    if text.is_empty() || text.chars().count() > LONGEST_TEXT {
        let detail = format!("a message has 1 to {LONGEST_TEXT} characters");
        return Err(CoreError::new(ErrorCode::InvalidInput, detail));
    }
    let has_model = |db: &Connection| Ok(llm::route(db, Kind::Chat.name())?.model.is_some());
    if !ctx.store.read(has_model).await? {
        return Err(CoreError::new(
            ErrorCode::NoModel,
            "no model does the work chat",
        ));
    }
    card(&ctx, id.clone()).await?;
    let (chat, now, sees) = (
        id.clone(),
        ctx.clock.now(),
        input.sees.map(|sees| json!(sees)),
    );
    let keep = move |db: &Connection, turn: &str| {
        let goes_on = rows::get(db, &chat)?.and_then(|chat| chat.turn);
        if let Some((goes_on, _)) = goes_on
            && told_to_stop.contains(&goes_on)
        {
            rows::stopped(db, &goes_on, now)?;
        }
        rows::name(db, &chat, name_of(&text))?;
        let message = New {
            body: &text,
            sees: sees.as_ref(),
            ..New::in_chat(&chat)
        };
        rows::add(db, &message, now)?;
        rows::take_turn(db, &chat, turn)
    };
    let input = json!({ "chat_id": id });
    ctx.runner
        .submit_if(turn::KIND, RequestedBy::Agent, input, keep)
        .await?;
    change(ctx, id, |_, _| Ok(())).await
}
