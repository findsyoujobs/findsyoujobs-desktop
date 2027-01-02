//! What a tool of Casey's changed, and how the user puts it back (R13.2).

use findsyoujobs_sources::board::{Board, is_open_board, lists_newest};
use findsyoujobs_store::chats::{self, CardState, Message};
use findsyoujobs_store::{Connection, StoreError, sources};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::reply::Call;
use crate::dispatch::Turn;
use crate::error::{CoreError, ErrorCode};
use crate::sources::{Enabled, Follow, Unfollow};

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
        message.card.as_ref().map(read).transpose().map_err(broken)
    }

    /// The steps that put a job board back, or none when the change is of something else.
    pub(super) fn board_steps(&self) -> Result<Option<Vec<BoardStep>>, CoreError> {
        let steps = self.undo.iter().map(|call| BoardStep::of(call).transpose());
        steps.collect::<Option<Result<_, _>>>().transpose()
    }
}

/// What a change of a source is of.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Company,
    Feed,
    JobBoard,
}

impl SourceKind {
    pub(super) fn of(steps: &[BoardStep]) -> Self {
        let followed = steps.iter().find_map(|step| match step {
            BoardStep::Follow(board) | BoardStep::Unfollow(board) => Some(board.source.name),
            BoardStep::Turn(_) => None,
        });
        match followed {
            Some(source) if !lists_newest(source) => Self::Company,
            Some(source) if !is_open_board(source) => Self::Feed,
            _ => Self::JobBoard,
        }
    }
}

fn broken(error: serde_json::Error) -> CoreError {
    let detail = format!("the stored change of a step is broken: {error}");
    CoreError::new(ErrorCode::StoreFailed, detail)
}

/// 1 step of the undo of a change of a job board.
pub(super) enum BoardStep {
    Follow(Board),
    Unfollow(Board),
    Turn(Enabled),
}

impl BoardStep {
    fn of(Call { tool, args }: &Call) -> Result<Option<Self>, CoreError> {
        let args = Value::Object(args.clone());
        Ok(Some(match tool.as_str() {
            "sources.follow" => {
                let Follow { company } = Follow::deserialize(args).map_err(broken)?;
                Self::Follow(Board::find(&company)?)
            }
            "sources.unfollow" => {
                let Unfollow { url } = Unfollow::deserialize(args).map_err(broken)?;
                Self::Unfollow(Board::find(&url)?)
            }
            "sources.set_enabled" => Self::Turn(Enabled::deserialize(args).map_err(broken)?),
            _ => return Ok(None),
        }))
    }

    /// Takes the step in the transaction of `db`. It is no turn of the switch by hand, so the undo of an earlier change
    /// still puts the switch where it was before that change.
    pub(super) fn take(&self, db: &Connection, now: i64) -> Result<(), StoreError> {
        match self {
            Self::Follow(board) => sources::follow(db, &board.url, board.source.name, now),
            Self::Unfollow(board) => sources::unfollow(db, &board.url),
            Self::Turn(Enabled { source, is_enabled }) => {
                sources::set_enabled(db, source, *is_enabled)
            }
        }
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
        "applicant.change" => "applicant.get",
        "llm.routes.set" | "llm.routes.set_all" => "llm.routes.get",
        "applications.move"
        | "applications.update"
        | "applications.archive"
        | "applications.set_settled"
        | "applications.remove" => "applications.get",
        "jobs.trash" | "jobs.restore" | "jobs.apply" | "jobs.set_referrer" => "jobs.get",
        _ => return None,
    })
}

/// What `asked` changed, from what its action read `before` and what the tool `returned`. None when all
/// is as it was.
pub(super) fn of(asked: &Call, before: &Value, returned: &Value) -> Option<Change> {
    let args = Value::Object(asked.args.clone());
    let id = &args["id"];
    let was = |it: bool, tool: &str, id: &Value| {
        let undo = it.then(|| call(tool, [("id", id.clone())]));
        (Vec::new(), Vec::from_iter(undo))
    };
    let (fields, undo) = match asked.tool.as_str() {
        "applicant.change" => facts(asked, &before["facts"], &returned["facts"]),
        "llm.routes.set" | "llm.routes.set_all" => routes(before, returned),
        "applications.archive" => {
            let was_there = before["card"]["is_archived"] == false;
            was(was_there, "applications.restore", id)
        }
        "applications.remove" => was(true, "applications.restore", id),
        "jobs.trash" => was(before["trashed_at"].is_null(), "jobs.restore", id),
        "jobs.restore" => was(before["trashed_at"].is_i64(), "jobs.trash", id),
        "jobs.apply" => {
            let application = &returned["card"]["id"];
            let is_new = before["is_tracked"] == false;
            was(is_new, "applications.remove", application)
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
        _ => values(asked, before, returned),
    };
    let about = [before, &before["card"], returned]
        .into_iter()
        .find(|one| one["company"].is_string())
        .map(|one| [&one["title"], &one["company"]]);
    let about = about.into_iter().flatten().flat_map(words).collect();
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

/// The facts about the user that got another value, and the call that writes the old ones back.
fn facts(asked: &Call, before: &Value, after: &Value) -> (Vec<FieldChange>, Vec<Call>) {
    let named = asked.args.get("facts").and_then(Value::as_object).cloned();
    let named = Call {
        tool: asked.tool.clone(),
        args: named.unwrap_or_default(),
    };
    let (fields, undo) = values(&named, before, after);
    let back = undo
        .into_iter()
        .map(|old| call(&old.tool, [("facts", Value::Object(old.args))]));
    (fields, back.collect())
}

fn call<const N: usize>(tool: &str, args: [(&str, Value); N]) -> Call {
    Call {
        tool: tool.to_owned(),
        args: Map::from_iter(args.map(|(name, value)| (name.to_owned(), value))),
    }
}

/// Lets Casey `act` on a job board, and keeps how the user puts it back on the step that `turn` is at. Both are in the
/// transaction of `db`, so the user's own turn of the switch comes before both or after both (R5.40).
pub(crate) fn of_board(
    db: &Connection,
    turn: &Turn,
    about: &str,
    (url, source): (Option<&str>, &str),
    act: impl FnOnce() -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let read = || {
        let followed = sources::followed(db)?;
        let is_followed = followed.iter().any(|board| Some(&*board.url) == url);
        Ok::<_, StoreError>((is_followed, !sources::turned_off(db)?.contains(source)))
    };
    let (was_followed, was_on) = read()?;
    act()?;
    let (is_followed, is_on) = read()?;
    let follows = match (was_followed, is_followed) {
        (false, true) => Some(call("sources.unfollow", [("url", json!(url))])),
        (true, false) => Some(call("sources.follow", [("company", json!(url))])),
        _ => None,
    };
    let is_turned = was_on != is_on;
    let undo_turns_on = was_followed && !is_followed && is_open_board(source);
    let switch = (is_turned || undo_turns_on).then(|| {
        let args = [("source", json!(source)), ("is_enabled", json!(was_on))];
        call("sources.set_enabled", args)
    });
    let undo: Vec<_> = follows.into_iter().chain(switch).collect();
    if undo.is_empty() {
        return Ok(());
    }
    let field = is_turned.then(|| FieldChange {
        name: "is_enabled".to_owned(),
        from: vec![was_on.to_string()],
        to: vec![is_on.to_string()],
    });
    let about = if is_open_board(source) { source } else { about };
    let change = Change {
        about: vec![about.to_owned()],
        fields: Vec::from_iter(field),
        undo,
    };
    let step = chats::step(db, &turn.operation_id)?;
    chats::set_card(db, &step, Some(&(json!(change), CardState::Open)))
}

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
