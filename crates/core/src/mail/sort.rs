use findsyoujobs_mail::sort::due;
use findsyoujobs_store::mail::{self as rows, Kind};
use findsyoujobs_store::{Connection, StoreError, llm};
use serde::Deserialize;

use super::{answered, close, open, sign_in};
use crate::app::NoOutput;
use crate::error::{CoreError, ErrorCode};
use crate::llm::{Kind as Work, Message, Request, Role, complete};
use crate::runner::kinds::OpCtx;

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
pub(super) fn can_ask(db: &Connection) -> Result<bool, StoreError> {
    let route = llm::route(db, Work::Mail.name())?;
    Ok(rows::settings(db)?.uses_model && route.model.is_some())
}

/// Reads 1 mail again, and asks a model what it says. The app keeps no text, so it is not in the
/// store. A mail that is gone from the mailbox stays unsorted.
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
    let mut mailbox = open(ctx, &sign_in(ctx, &account).await?).await?;
    let is_same = answered(ctx, mailbox.examine(&row.folder)).await? == row.uid_validity;
    let mail = match is_same {
        true => answered(ctx, mailbox.mail(row.uid)).await?,
        false => None,
    };
    close(ctx, mailbox).await;
    let Some(mail) = mail else {
        return Ok(NoOutput {});
    };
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
    let kind = read(&complete(&run, &request).await?.text)?;
    let due_on = (kind == Kind::Assessment)
        .then(|| due(&mail, row.received_at))
        .flatten();
    let now = ctx.clock.now();
    let keep = move |db: &Connection| match rows::is_current(db, &account)? {
        true => rows::resort(db, &input.id, kind, due_on.as_deref(), now),
        false => Ok(()),
    };
    ctx.store.write(keep).await?;
    Ok(NoOutput {})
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
