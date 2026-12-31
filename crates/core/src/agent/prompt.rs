//! What a turn tells the model: the chat so far, what each tool gave back, and where the chat stands.

use findsyoujobs_store::chats::{self, CardState, Chat, Level, Message as Kept};
use serde_json::json;

use super::plan::Plan;
use super::step::Ran;
use crate::error::CoreError;
use crate::llm::{Message, Role};

/// Where the chat stands: what it is about, what it allows, and the user's language.
pub(super) fn now(chat: &Chat, language: &str, applies_on_its_own: bool) -> String {
    let level = match chat.level {
        Level::Autopilot => "Autopilot. You may do all that the autopilot switches allow.",
        Level::NoSending => {
            "No sending. You plan, tailor and fill, and nothing you start sends an invite, a message or an application."
        }
        Level::ReadOnly => {
            "Read only. You read the user's data and write documents, and you open no site and change nothing else."
        }
    };
    let switch = match applies_on_its_own {
        true => "on",
        false => "off, so you can't apply",
    };
    let about = chat.job.as_ref().map(|(id, title, company)| {
        format!("\nThe chat is about the job {id}: {title} at {company}.")
    });
    format!(
        "[Where this chat stands]\nIts level is {level}\n\"Submit on autopilot\" is {switch}.\nThe user's language, by its ISO 639-1 code, is {language}.{}\nReply with 1 JSON object.",
        about.unwrap_or_default()
    )
}

/// Adds what 1 side says. 2 messages in a row from 1 side become 1, because some providers refuse them.
pub(super) fn tell(told: &mut Vec<Message>, role: Role, text: &str) {
    match told.last_mut() {
        Some(last) if last.role == role => {
            last.text.push_str("\n\n");
            last.text.push_str(text);
        }
        _ => told.push(Message {
            role,
            text: text.to_owned(),
        }),
    }
}

/// The last messages of the chat as the model wrote and read them, and then `now`.
pub(super) fn messages(chat: &[Kept], now: &str) -> Result<Vec<Message>, CoreError> {
    let mut told = Vec::new();
    for kept in chat {
        match (kept.role, &kept.error_code) {
            (chats::Role::User, _) => {
                tell(&mut told, Role::User, &kept.body);
                if let Some(sees) = &kept.sees {
                    let sees = format!("[On the user's screen: {sees}]");
                    tell(&mut told, Role::User, &sees);
                }
            }
            (chats::Role::Casey, Some(code)) => {
                let ended = format!("[The app ended your turn and told the user why: {code}]");
                tell(&mut told, Role::User, &ended);
            }
            (chats::Role::Casey, None) if kept.card.is_some() => {
                tell(&mut told, Role::User, &Plan::of(kept)?.told());
            }
            (chats::Role::Casey, None) => {
                let said = json!({ "say": kept.body }).to_string();
                tell(&mut told, Role::Assistant, &said);
            }
            (chats::Role::Tool, _) => {
                let Ran { say, call, outcome } = Ran::read(&kept.body)?;
                let said = json!({ "say": say, "call": call }).to_string();
                tell(&mut told, Role::Assistant, &said);
                let came = outcome.map_or_else(
                    || "was cut off, and nobody knows how far it got]".to_owned(),
                    |outcome| outcome.told,
                );
                tell(&mut told, Role::User, &format!("[{} {came}", call.tool));
                if matches!(kept.card, Some((_, CardState::Done))) {
                    tell(&mut told, Role::User, "[The user undid this since]");
                }
            }
        }
    }
    tell(&mut told, Role::User, now);
    Ok(told)
}
