//! 1 turn of a chat: Casey asks the model, runs the tool it names, and asks again
//! (`coding-agent/specs/13-chat-agent.md` section 5.1).

use std::sync::Arc;

use findsyoujobs_store::chats::{self, CardState, Chat, Message as Kept, New, Role};
use findsyoujobs_store::{Connection, StoreError, ops, settings};
use serde::Deserialize;
use serde_json::{Value, json};

use super::change::{self, Change};
use super::chats::{changing, changing_then, unknown};
use super::plan::{self, Plan, PlanStep};
use super::prompt;
use super::reply::{Call, Reply};
use super::step::{Outcome, Ran, settled};
use super::tools::TOOLS;
use super::{MOST_CALLS, SYSTEM};
use crate::app::NoOutput;
use crate::apply::page::OpenPage;
use crate::dispatch::{ACTIONS, Caller, Ctx, Turn, allowed, call};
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
        page: OpenPage::default(),
    };
    tokio::select! {
        biased;
        () = cancel.cancelled() => {
            core.runner.end_what_waits(&id).await?;
            Err(CoreError::new(ErrorCode::Cancelled, "the user stopped the turn"))
        }
        ended = answering.whole() => ended,
    }
}

/// Runs the tool, and says what it changed of what its action `reads`.
async fn called(
    ctx: Ctx,
    reads: Option<&str>,
    asked: &Call,
) -> Result<(Value, Option<Change>), CoreError> {
    let before = match reads {
        Some(read) => {
            let of = asked.args.get("id").map(|id| json!({ "id": id }));
            call(ACTIONS, ctx.clone(), read, of.unwrap_or(json!({}))).await?
        }
        None => Value::Null,
    };
    let args = Value::Object(asked.args.clone());
    let returned = call(ACTIONS, ctx, &asked.tool, args).await?;
    let changed = change::of(asked, &before, &returned);
    Ok((returned, changed))
}

struct Answering {
    run: OpCtx,
    chat_id: String,
    page: OpenPage,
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
            let (reply, ahead) = self.ask(prompt::messages(&now.last, &stands)?).await?;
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
            if let Some(stopped) = self.step(now, reply.say, call, ahead).await? {
                return Ok(Some(stopped));
            }
        }
    }

    /// Asks the model. An answer that is no reply gets 1 more try, which says what was wrong.
    async fn ask(&self, messages: Vec<Message>) -> Result<(Reply, Vec<PlanStep>), CoreError> {
        let broken = |error: &String| CoreError::new(ErrorCode::InvalidOutput, error);
        let read = |answer: &str| {
            let reply = Reply::read(answer)?;
            let ahead = plan::ahead(&reply.plan)?;
            Ok((reply, ahead))
        };
        let mut request = Request {
            kind: Kind::Chat,
            system: format!("{SYSTEM}\n{}", TOOLS.as_ref().map_err(broken)?),
            messages,
            max_tokens: MAX_TOKENS,
        };
        let answer = complete(&self.run, &request).await?.text;
        let wrong: String = match read(&answer) {
            Ok(reply) => return Ok(reply),
            Err(wrong) => wrong,
        };
        let why = format!(
            "[The app can't read that: {wrong}] Reply again with 1 JSON object in 1 of the 3 forms."
        );
        prompt::tell(&mut request.messages, llm::Role::Assistant, &answer);
        prompt::tell(&mut request.messages, llm::Role::User, &why);
        let answer = complete(&self.run, &request).await?.text;
        read(&answer).map_err(|wrong| CoreError::new(ErrorCode::AgentUnparseable, wrong))
    }

    /// Runs 1 tool as Casey, with its plan and its step on the disk first. Returns the code when the
    /// user's switch or the chat's level stopped it, because the turn ends there.
    async fn step(
        &self,
        now: Now,
        say: String,
        asked: Call,
        ahead: Vec<PlanStep>,
    ) -> Result<Option<ErrorCode>, CoreError> {
        let ctx = Ctx {
            caller: Caller::Agent(Turn {
                operation_id: self.run.id.clone(),
                level: now.chat.level,
                page: self.page.clone(),
            }),
            ..self.run.core.clone()
        };
        let may_run = allowed(ACTIONS, &ctx, &asked.tool).await.is_ok();
        let is_plan = |kept: &&Kept| {
            kept.role == Role::Casey
                && kept.card.is_some()
                && kept.operation_id.as_ref() == Some(&self.run.id)
        };
        let shown = now.last.iter().find(is_plan);
        let mut plan = shown.map(Plan::of).transpose()?.unwrap_or_default();
        plan.take(ahead);
        if may_run {
            plan.start(&say, &asked.tool);
        }
        let mut ran = Ran {
            say,
            call: asked,
            outcome: None,
        };
        let step = (ran.body()?, plan.card());
        let shown = shown.map(|message| message.id.clone());
        let (ids, newest) = self.begin(shown, step).await?;
        let reads = change::reads(&ran.call.tool).filter(|_| may_run);
        let (returned, changed) = match called(ctx, reads, &ran.call).await {
            Ok((returned, changed)) => (Ok(returned), changed),
            Err(error) => (Err(error), None),
        };
        let work = settled(&self.run, newest).await?;
        let outcome = Outcome::of(&returned, &work)?;
        plan.end(
            outcome.state,
            work.iter()
                .filter_map(|work| work.usd)
                .reduce(|all, usd| all + usd),
        );
        let limits = [
            ErrorCode::AutopilotOff,
            ErrorCode::NoSending,
            ErrorCode::ReadOnly,
        ];
        let stopped = outcome.code.filter(|code| limits.contains(code));
        ran.outcome = Some(outcome);
        let changed = changed.map(|changed| (json!(changed), CardState::Open));
        let (body, card) = (ran.body()?, plan.card());
        let end = move |db: &Connection, _: &str| {
            let (step, plan) = &ids;
            if let Some(plan) = plan {
                chats::set_card(db, plan, card.as_ref())?;
            }
            if changed.is_some() {
                chats::set_card(db, step, changed.as_ref())?;
            }
            chats::set_body(db, step, &body)
        };
        changing(&self.run.core, &self.chat_id, end).await?;
        Ok(stopped)
    }

    /// Keeps the step that starts, after the plan it is of. Returns the ids of both messages, and the
    /// place that the work of the step comes after.
    async fn begin(
        &self,
        shown: Option<String>,
        (body, card): (String, Option<(Value, CardState)>),
    ) -> Result<((String, Option<String>), i64), CoreError> {
        let (turn, now) = (self.run.id.clone(), self.run.core.clock.now());
        let start = move |db: &Connection, chat: &str| {
            let of_turn = New {
                operation_id: Some(&turn),
                role: Role::Tool,
                body: &body,
                ..New::in_chat(chat)
            };
            let plan = match (shown, &card) {
                (Some(id), _) => {
                    chats::set_card(db, &id, card.as_ref())?;
                    Some(id)
                }
                (None, Some((card, _))) => {
                    let plan = New {
                        role: Role::Casey,
                        body: "",
                        card: Some(card),
                        ..of_turn
                    };
                    Some(chats::add(db, &plan, now)?)
                }
                (None, None) => None,
            };
            Ok(((chats::add(db, &of_turn, now)?, plan), ops::newest(db)?))
        };
        changing(&self.run.core, &self.chat_id, start).await
    }

    /// Writes the last words of the turn and ends it, unless the user wrote after the place `read_up_to`. A
    /// Stop that comes later does not reach the work that the turn queued.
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
        let (runner, turn) = (Arc::clone(&self.run.core.runner), self.run.id.clone());
        let let_go = move |has_ended: &bool| {
            if *has_ended {
                runner.let_go_of_the_work_of(&turn);
            }
        };
        changing_then(&self.run.core, &self.chat_id, write, let_go).await
    }
}
