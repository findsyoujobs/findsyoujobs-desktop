//! 1 turn of a chat: Casey asks the model, runs the tool it names, and asks again
//! (`coding-agent/specs/13-chat-agent.md` section 5.1).

use findsyoujobs_store::chats::{self, Chat, Message as Kept, New, Role};
use findsyoujobs_store::{Connection, StoreError, ops, settings};
use serde::Deserialize;
use serde_json::Value;

use super::chats::{changing, unknown};
use super::prompt;
use super::reply::{Call, Reply};
use super::step::{Outcome, Ran, settled};
use super::tools::TOOLS;
use super::{MOST_CALLS, SYSTEM};
use crate::app::NoOutput;
use crate::dispatch::{ACTIONS, Caller, Ctx, Turn, call};
use crate::error::{CoreError, ErrorCode};
use crate::llm::{self, Kind, Message, Request, complete};
use crate::runner::kinds::OpCtx;

/// The kind of operation that answers the user in 1 chat.
pub const KIND: &str = "chat";
/// The most messages of the chat that the model reads.
const MOST_MESSAGES: u8 = 40;
const MAX_TOKENS: u32 = 4_096;

#[derive(Deserialize)]
pub(crate) struct Answer {
    chat_id: String,
}

/// Answers the user. Each step is on the disk before the next one starts, so a turn that waited for a
/// provider goes on from there. When the user stops it, the work it queued stops too.
pub(crate) async fn run(run: OpCtx, input: Answer) -> Result<NoOutput, CoreError> {
    let (cancel, core, id) = (run.cancel.clone(), run.core.clone(), run.id.clone());
    let answering = Answering {
        run,
        chat_id: input.chat_id,
    };
    tokio::select! {
        biased;
        () = cancel.cancelled() => {
            core.runner.cancel_work_of(&id).await?;
            Err(CoreError::new(ErrorCode::Cancelled, "the user stopped the turn"))
        }
        ended = answering.whole() => ended,
    }
}

struct Answering {
    run: OpCtx,
    chat_id: String,
}

/// What a step starts from.
struct Now {
    chat: Chat,
    last: Vec<Kept>,
    calls: u32,
    language: String,
    applies_on_its_own: bool,
}

impl Now {
    fn read(db: &Connection, chat: &str, turn: &str) -> Result<Option<Self>, StoreError> {
        let Some(found) = chats::get(db, chat)? else {
            return Ok(None);
        };
        let settings = settings::get(db)?;
        Ok(Some(Self {
            chat: found,
            last: chats::last(db, chat, MOST_MESSAGES)?,
            calls: chats::calls(db, turn)?,
            language: settings.language,
            applies_on_its_own: settings.autopilot_apply,
        }))
    }
}

impl Answering {
    /// Whatever ends the turn, the chat says why.
    async fn whole(&self) -> Result<NoOutput, CoreError> {
        let (code, ended) = match self.answer().await {
            Ok(None) => return Ok(NoOutput {}),
            Ok(Some(code)) => (code, Ok(NoOutput {})),
            Err(error) => (error.code(), Err(error)),
        };
        self.write("", Some(code), i64::MAX).await?;
        ended
    }

    /// Goes on until Casey has answered, or until the app has to stop it for the returned reason.
    async fn answer(&self) -> Result<Option<ErrorCode>, CoreError> {
        loop {
            let (chat, turn) = (self.chat_id.clone(), self.run.id.clone());
            let read = move |db: &_| Now::read(db, &chat, &turn);
            let now = self.run.core.store.read(read).await?;
            let now = now.ok_or_else(|| unknown(&self.chat_id))?;
            let stands = prompt::now(&now.chat, &now.language, now.applies_on_its_own);
            let reply = self.ask(prompt::messages(&now.last, &stands)?).await?;
            let Some(call) = reply.call else {
                let read_up_to = now.last.last().map_or(0, |message| message.place);
                if self.write(&reply.say, None, read_up_to).await? {
                    return Ok(None);
                }
                continue;
            };
            if now.calls == MOST_CALLS {
                return Ok(Some(ErrorCode::TooManyCalls));
            }
            if let Some(refused) = self.step(&now.chat, reply.say, call).await? {
                return Ok(Some(refused));
            }
        }
    }

    /// Asks the model. An answer that is no reply gets 1 more try, which says what was wrong.
    async fn ask(&self, messages: Vec<Message>) -> Result<Reply, CoreError> {
        let broken = |error: &String| CoreError::new(ErrorCode::InvalidOutput, error);
        let mut request = Request {
            kind: Kind::Chat,
            system: format!("{SYSTEM}\n{}", TOOLS.as_ref().map_err(broken)?),
            messages,
            max_tokens: MAX_TOKENS,
        };
        let answer = complete(&self.run, &request).await?.text;
        let wrong = match Reply::read(&answer) {
            Ok(reply) => return Ok(reply),
            Err(wrong) => wrong,
        };
        let why = format!(
            "[The app can't read that: {wrong}] Reply again with 1 JSON object in 1 of the 3 forms."
        );
        prompt::tell(&mut request.messages, llm::Role::Assistant, &answer);
        prompt::tell(&mut request.messages, llm::Role::User, &why);
        let answer = complete(&self.run, &request).await?.text;
        Reply::read(&answer).map_err(|wrong| CoreError::new(ErrorCode::AgentUnparseable, wrong))
    }

    /// Runs 1 tool as Casey. Returns the code when the user's switch or the chat's level stopped it,
    /// because the turn ends there.
    async fn step(
        &self,
        chat: &Chat,
        say: String,
        asked: Call,
    ) -> Result<Option<ErrorCode>, CoreError> {
        let mut ran = Ran {
            say,
            tool: asked.tool,
            args: asked.args,
            outcome: None,
        };
        let (body, turn) = (ran.body()?, self.run.id.clone());
        let now = self.run.core.clock.now();
        let start = move |db: &Connection, chat: &str| {
            let step = New {
                operation_id: Some(&turn),
                role: Role::Tool,
                body: &body,
                ..New::in_chat(chat)
            };
            Ok((chats::add(db, &step, now)?, ops::newest(db)?))
        };
        let (id, newest) = changing(&self.run.core, &self.chat_id, start).await?;
        let ctx = Ctx {
            caller: Caller::Agent(Turn {
                operation_id: self.run.id.clone(),
                level: chat.level,
            }),
            ..self.run.core.clone()
        };
        let input = Value::Object(ran.args.clone());
        let returned = call(ACTIONS, ctx, &ran.tool, input).await;
        let work = settled(&self.run, newest).await?;
        let limits = [
            ErrorCode::AutopilotOff,
            ErrorCode::NoSending,
            ErrorCode::ReadOnly,
        ];
        let is_met = |limit: &ErrorCode| match &returned {
            Err(error) => error.code() == *limit,
            Ok(_) => work.iter().any(|work| work.code == Some(limit.to_string())),
        };
        let refused = limits.into_iter().find(is_met);
        ran.outcome = Some(Outcome::of(returned, &work));
        let body = ran.body()?;
        let end = move |db: &Connection, _: &str| chats::rewrite(db, &id, &body, None);
        changing(&self.run.core, &self.chat_id, end).await?;
        Ok(refused)
    }

    /// Writes the last words of the turn and ends it, unless the user wrote after the place `read_up_to`.
    async fn write(
        &self,
        text: &str,
        error_code: Option<ErrorCode>,
        read_up_to: i64,
    ) -> Result<bool, CoreError> {
        let (text, error_code) = (text.to_owned(), error_code.map(|code| code.to_string()));
        let (turn, now) = (self.run.id.clone(), self.run.core.clock.now());
        let write = move |db: &Connection, chat: &str| {
            let last = New {
                operation_id: Some(&turn),
                role: Role::Casey,
                body: &text,
                error_code: error_code.as_deref(),
                ..New::in_chat(chat)
            };
            chats::add(db, &last, now)?;
            chats::end_turn(db, chat, read_up_to)
        };
        changing(&self.run.core, &self.chat_id, write).await
    }
}
