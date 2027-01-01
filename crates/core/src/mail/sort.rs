use findsyoujobs_mail::message::Mail;
use findsyoujobs_mail::sort::due;
use findsyoujobs_store::mail::{self as rows, Kind};
use findsyoujobs_store::ops::{RequestedBy, Subject};
use findsyoujobs_store::{Connection, StoreError, llm};
use serde::Deserialize;
use serde_json::json;

use super::{SORT, answered, close, open, write};
use crate::app::NoOutput;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::llm::{Kind as Work, Message, Request, Role, complete};
use crate::runner::kinds::OpCtx;
use crate::scoring::is_a_try;

const PROMPT: &str = include_str!("sort.md");
/// How much of a mail's text a model gets.
const MOST_LETTERS: usize = 2_000;
/// Room for 1 word and for a model that thinks before it writes.
const MAX_TOKENS: u32 = 2_048;

/// The mail that a model reads.
#[derive(Deserialize)]
pub(crate) struct Unsorted {
    id: String,
}

/// Whether the candidate lets a model read mail, and 1 is there for it.
fn can_ask(db: &Connection) -> Result<bool, StoreError> {
    let route = llm::route(db, Work::Mail.name())?;
    Ok(rows::settings(db)?.uses_model && route.model.is_some())
}

/// Queues a read of each mail that a model can still sort.
pub(super) async fn read_unsorted(ctx: &Ctx) -> Result<(), CoreError> {
    let find = |db: &Connection| {
        if rows::readable(db)?.is_none() || !can_ask(db)? {
            return Ok(Vec::new());
        }
        let mails = rows::unsorted(db)?.into_iter();
        Ok(mails
            .map(|id| (Subject::default(), json!({ "id": id })))
            .collect())
    };
    let runner = &ctx.runner;
    runner.submit_batch(SORT, RequestedBy::App, find).await
}

/// Reads 1 mail again, and asks a model what it says. The app keeps no text, so it is not in the
/// store.
pub(crate) async fn run(run: OpCtx, input: Unsorted) -> Result<NoOutput, CoreError> {
    let ctx = &run.core;
    let id = input.id.clone();
    let find = move |db: &Connection| {
        let mail = rows::get(db, &id)?.filter(|mail| mail.kind == Kind::Unknown);
        Ok((can_ask(db)?, rows::readable(db)?, mail))
    };
    let (true, Some((account, _)), Some(row)) = ctx.store.read(find).await? else {
        return Ok(NoOutput {});
    };
    let mut mailbox = open(ctx, &account).await?;
    let mail = answered(ctx, mailbox.mail(&row.folder, &row.server_id)).await;
    if mail.is_ok() {
        close(ctx, mailbox).await;
    }
    let sorted = match mail {
        Ok(Some(mail)) => ask_model(&run, &row, &mail).await,
        Ok(None) => Err(CoreError::new(
            ErrorCode::MailGone,
            "the mailbox no longer has it",
        )),
        Err(error) => Err(error),
    };
    let now = ctx.clock.now();
    match sorted {
        Ok((kind, due_on)) => {
            let keep =
                move |db: &Connection| rows::resort(db, &input.id, kind, due_on.as_deref(), now);
            write(ctx, &account, keep).await?;
            Ok(NoOutput {})
        }
        Err(error) => {
            let code = error.code();
            if is_a_try(code) && code != ErrorCode::MailUnreachable {
                let keep =
                    move |db: &Connection| rows::sort_failed(db, &input.id, &code.to_string());
                write(ctx, &account, keep).await?;
            }
            Err(error)
        }
    }
}

/// What a model says that a mail is, and the last day of a task in it.
async fn ask_model(
    run: &OpCtx,
    row: &rows::Mail,
    mail: &Mail,
) -> Result<(Kind, Option<String>), CoreError> {
    let text: String = mail.text.chars().take(MOST_LETTERS).collect();
    let (name, sender, subject) = (&row.sender_name, &row.sender, &row.subject);
    let request = Request {
        kind: Work::Mail,
        system: PROMPT.to_owned(),
        messages: vec![Message {
            role: Role::User,
            text: format!("=== MAIL ===\nFrom: {name} <{sender}>\nSubject: {subject}\n\n{text}"),
        }],
        max_tokens: MAX_TOKENS,
    };
    let kind = read(&complete(run, &request).await?.text)?;
    let due_on = (kind == Kind::Assessment)
        .then(|| due(mail, row.received_at))
        .flatten();
    Ok((kind, due_on))
}

#[derive(Deserialize)]
struct Answer {
    kind: Kind,
}

/// The kind that a reply names. A code or a link is never a model's to find.
fn read(reply: &str) -> Result<Kind, CoreError> {
    let unparseable = |detail: String| CoreError::new(ErrorCode::MailUnparseable, detail);
    let object = reply
        .find('{')
        .zip(reply.rfind('}'))
        .and_then(|(start, end)| reply.get(start..=end))
        .ok_or_else(|| unparseable("the reply has no JSON object".to_owned()))?;
    let answer: Answer = serde_json::from_str(object)
        .map_err(|error| unparseable(format!("the reply names no kind of mail: {error}")))?;
    if answer.kind == Kind::Verification {
        return Err(unparseable(
            "the reply names a kind that it was not asked for".to_owned(),
        ));
    }
    Ok(answer.kind)
}
