//! What a tool of Casey's changed, and how the user puts it back (R13.2).

use findsyoujobs_sources::board::Board;
use findsyoujobs_store::chats::{CardState, Message};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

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
        "sources.follow" | "sources.unfollow" | "sources.set_enabled" => "sources.list",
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
        "people.set" => {
            let (choices, back) = values(asked, before, returned);
            let (limits, numbers) = own_limits(before, returned);
            let fields = choices.into_iter().chain(limits).collect();
            (fields, [back, numbers].concat())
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
            let (_, unfollow) = was(is_new, "sources.unfollow", "url", &returned["url"]);
            let (fields, switch) = switched(before, &returned["source"], &json!(true));
            (fields, [unfollow, switch].concat())
        }
        "sources.unfollow" => {
            let asked = Board::find(url.as_str().unwrap_or_default());
            let is_it = |board: &&Value| asked.as_ref().is_ok_and(|it| board["url"] == it.url);
            let mut followed = before["sources"].as_array().into_iter().flatten();
            let board = followed.find(is_it).unwrap_or(&Value::Null);
            let (none, follow) = was(!board.is_null(), "sources.follow", "company", url);
            let (_, switch) = switched(before, &board["source"], &json!(true));
            (none, [follow, switch].concat())
        }
        "sources.set_enabled" => switched(before, &args["source"], &args["is_enabled"]),
        _ => values(asked, before, returned),
    };
    let about = [before, &before["card"], returned]
        .into_iter()
        .find(|one| one["company"].is_string());
    let about = match about {
        Some(one) => vec![&one["title"], &one["company"]],
        None => vec![url, &returned["url"], &args["source"]],
    };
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
    args.retain(|name, _| name == "id" || name == "source");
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

/// The switch of 1 kind of job board that is at `is_enabled` now. Following a board turns its kind on.
fn switched(before: &Value, source: &Value, is_enabled: &Value) -> (Vec<FieldChange>, Vec<Call>) {
    let mut off = before["turned_off"].as_array().into_iter().flatten();
    let was_enabled = !off.any(|board| board == source);
    let args = [("source", source), ("is_enabled", is_enabled)];
    let args = args.map(|(name, value)| (name.to_owned(), value.clone()));
    let call = Call {
        tool: "sources.set_enabled".to_owned(),
        args: Map::from_iter(args),
    };
    let now = Value::Object(call.args.clone());
    values(&call, &json!({ "is_enabled": was_enabled }), &now)
}

/// The limits whose number the user set by hand, before or now. A change of the plan takes them all away.
fn own_limits(before: &Value, after: &Value) -> (Vec<FieldChange>, Vec<Call>) {
    let of = |account: &Value| -> Vec<(Value, Value, Value)> {
        let meters = account["meters"].as_array().into_iter().flatten();
        let windows = meters.flat_map(|one| {
            let windows = one["windows"].as_array().into_iter().flatten();
            windows.map(|window| (&one["meter"], &window["span"], &window["own"]))
        });
        windows
            .map(|(meter, span, own)| (meter.clone(), span.clone(), own.clone()))
            .collect()
    };
    let now = of(after);
    let changed = of(before).into_iter().filter_map(|(meter, span, old)| {
        let new = now.iter().find(|new| (&new.0, &new.1) == (&meter, &span));
        let new = new.map_or(&Value::Null, |(.., own)| own);
        let field = FieldChange {
            name: format!("{}_{}", meter.as_str()?, span.as_str()?),
            from: words(&old),
            to: words(new),
        };
        let limit = json!({ "meter": meter, "span": span, "most": old });
        let tool = "people.set".to_owned();
        let args = Map::from_iter([("limit".to_owned(), limit)]);
        (*new != old).then_some((field, Call { tool, args }))
    });
    changed.unzip()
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
