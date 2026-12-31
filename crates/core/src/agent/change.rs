//! What a tool of Casey's changed, and how the user puts it back (R13.2).

use findsyoujobs_store::chats::{CardState, Message};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::reply::Call;
use crate::error::{CoreError, ErrorCode};

/// The card of a change.
#[derive(Serialize, Deserialize)]
pub(super) struct Change {
    pub about: Vec<String>,
    pub fields: Vec<FieldChange>,
    /// The calls that put everything back.
    pub undo: Vec<Call>,
}

impl Change {
    /// What a step changed, and whether the user can still put it back.
    pub fn of(message: &Message) -> Result<Option<(Self, CardState)>, CoreError> {
        let read = |(card, state): &(Value, CardState)| Ok((Self::deserialize(card)?, *state));
        let read = message.card.as_ref().map(read).transpose();
        read.map_err(|error: serde_json::Error| {
            let detail = format!("the stored change of a step is broken: {error}");
            CoreError::new(ErrorCode::StoreFailed, detail)
        })
    }
}

/// 1 value that Casey changed, old and new, each as the words of its entries. An empty one was off or
/// not set.
#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct FieldChange {
    pub name: String,
    pub from: Vec<String>,
    pub to: Vec<String>,
}

/// The action that reads what a tool is about to change, or none when its change has no undo.
pub(super) fn reads(tool: &str) -> Option<&'static str> {
    Some(match tool {
        "settings.update" => "settings.get",
        "prefs.save" => "prefs.get",
        "people.set" => "people.get",
        "llm.routes.set" | "llm.routes.set_all" => "llm.routes.get",
        "applications.move"
        | "applications.update"
        | "applications.archive"
        | "applications.remove" => "applications.get",
        "jobs.trash" | "jobs.restore" | "jobs.apply" | "jobs.set_referrer" => "jobs.get",
        "sources.follow" | "sources.unfollow" => "sources.list",
        _ => return None,
    })
}

/// What `asked` changed, from what its action read `before` and what the tool `returned`. None when all
/// is as it was.
pub(super) fn of(asked: &Call, before: &Value, returned: &Value) -> Option<Change> {
    let args = Value::Object(asked.args.clone());
    let (id, url) = (&args["id"], &args["url"]);
    let was = |it: bool, tool: &str, name: &str, value: &Value| {
        let args = Map::from_iter([(name.to_owned(), value.clone())]);
        let tool = tool.to_owned();
        (
            Vec::new(),
            Vec::from_iter(it.then_some(Call { tool, args })),
        )
    };
    let (fields, undo) = match asked.tool.as_str() {
        "llm.routes.set" | "llm.routes.set_all" => routes(before, returned),
        "applications.archive" => {
            let was_there = before["card"]["is_archived"] == false;
            was(was_there, "applications.restore", "id", id)
        }
        "applications.remove" => was(true, "applications.restore", "id", id),
        "jobs.trash" => was(before["trashed_at"].is_null(), "jobs.restore", "id", id),
        "jobs.restore" => was(before["trashed_at"].is_i64(), "jobs.trash", "id", id),
        "jobs.apply" => {
            let application = &returned["card"]["id"];
            let is_new = before["is_tracked"] == false;
            was(is_new, "applications.remove", "id", application)
        }
        "jobs.set_referrer" => {
            let parts = [
                ("referrer_name", "name"),
                ("referrer_contact", "contact"),
                ("may_name_referrer", "may_name"),
            ];
            let changed = parts.map(|(name, part)| FieldChange {
                name: name.to_owned(),
                from: words(&before["referrer"][part]),
                to: words(&returned["referrer"][part]),
            });
            let changed = changed.into_iter().filter(|one| one.from != one.to);
            (changed.collect(), values(asked, before, returned).1)
        }
        "sources.follow" => {
            let is_new = returned["was_followed"] == false;
            was(is_new, "sources.unfollow", "url", &returned["url"])
        }
        "sources.unfollow" => {
            let mut followed = before["sources"].as_array().into_iter().flatten();
            let was_followed = followed.any(|board| board["url"] == *url);
            was(was_followed, "sources.follow", "company", url)
        }
        _ => values(asked, before, returned),
    };
    let about = [before, &before["card"], returned]
        .into_iter()
        .find(|one| one["company"].is_string())
        .map_or([url, &returned["url"]], |one| {
            [&one["title"], &one["company"]]
        });
    let about = about.into_iter().flat_map(words).collect();
    (!undo.is_empty()).then_some(Change {
        about,
        fields,
        undo,
    })
}

/// The arguments that got another value, and the call that writes the old values back.
fn values(asked: &Call, before: &Value, after: &Value) -> (Vec<FieldChange>, Vec<Call>) {
    let of = |from: &Value, name: &str| {
        let mut parts = [Some(from), from.get("card"), from.get("settings")].into_iter();
        parts.find_map(|part| part?.get(name)).cloned()
    };
    let changed = asked.args.keys().filter_map(|name| {
        let (old, new) = (of(before, name)?, of(after, name)?);
        (old != new).then(|| (name.clone(), old, new))
    });
    let changed: Vec<_> = changed.collect();
    if changed.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let mut args = asked.args.clone();
    args.retain(|name, _| name == "id");
    args.extend(
        changed
            .iter()
            .map(|(name, old, _)| (name.clone(), old.clone())),
    );
    let undo = Call {
        tool: asked.tool.clone(),
        args,
    };
    let fields = changed.iter().map(|(name, old, new)| FieldChange {
        name: name.clone(),
        from: words(old),
        to: words(new),
    });
    (fields.collect(), vec![undo])
}

/// The kinds of work that another model does now.
fn routes(before: &Value, after: &Value) -> (Vec<FieldChange>, Vec<Call>) {
    let of = |all: &Value| all["routes"].as_array().cloned().unwrap_or_default();
    let does = |route: &Value| [words(&route["provider"]), words(&route["model"])].concat();
    let both = of(before).into_iter().zip(of(after));
    let changed = both
        .filter(|(old, new)| old != new)
        .filter_map(|(old, new)| {
            let field = FieldChange {
                name: old["kind"].as_str()?.to_owned(),
                from: does(&old),
                to: does(&new),
            };
            let Value::Object(args) = old else {
                return None;
            };
            let tool = "llm.routes.set".to_owned();
            Some((field, Call { tool, args }))
        });
    changed.unzip()
}

/// A value as the words that the card shows.
fn words(value: &Value) -> Vec<String> {
    match value {
        Value::Null => Vec::new(),
        Value::String(word) => vec![word.clone()],
        Value::Array(entries) => entries.iter().flat_map(words).collect(),
        Value::Object(entry) => match entry.get("label") {
            Some(label) => words(label),
            None => vec![entry.values().flat_map(words).collect::<Vec<_>>().join(" ")],
        },
        Value::Bool(_) | Value::Number(_) => vec![value.to_string()],
    }
}
