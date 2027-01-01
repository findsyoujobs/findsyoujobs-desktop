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
use crate::runner::OperationId;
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

pub(super) fn broken(error: serde_json::Error) -> CoreError {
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

/// What an action leaves in a chat when it changes something.
#[derive(Clone, Debug, Default)]
pub enum Leaves {
    #[default]
    Nothing,
    /// Casey made this call in this turn, so the step that the turn is at gets the card of the change.
    Card(OperationId, Call),
    /// The user puts back the change of this message of this chat, so its card is marked as undone.
    Undone { chat: String, message: String },
}

impl Leaves {
    /// Lets `act` change what `read` reads, and leaves its mark in the chat. All of it is in the transaction of `db`.
    pub(crate) fn with<T>(
        &self,
        db: &Connection,
        read: impl Fn() -> Result<Value, StoreError>,
        act: impl FnOnce() -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        match self {
            Self::Nothing => act(),
            Self::Card(turn, asked) => {
                let before = read()?;
                let acted = act()?;
                if let Some(change) = of(asked, &before, &read()?) {
                    keep(db, turn, &change)?;
                }
                Ok(acted)
            }
            Self::Undone { chat, message } => {
                let change = to_undo(db, chat, message)?;
                let acted = act()?;
                chats::set_card(db, message, Some(&(json!(change), CardState::Done)))?;
                Ok(acted)
            }
        }
    }
}

/// Keeps the card of a change on the step that the turn is at.
fn keep(db: &Connection, turn: &str, change: &Change) -> Result<(), StoreError> {
    let step = chats::step(db, turn)?;
    chats::set_card(db, &step, Some(&(json!(change), CardState::Open)))
}

/// The change of a step that the user can still put back.
pub(super) fn to_undo(db: &Connection, chat: &str, message: &str) -> Result<Change, CoreError> {
    let mut messages = chats::messages(db, chat)?.into_iter();
    let step = messages.find(|one| one.id == message);
    match step.as_ref().map(Change::of).transpose()?.flatten() {
        Some((change, CardState::Open)) => Ok(change),
        _ => {
            let detail = format!("the message {message} has nothing to undo");
            Err(CoreError::new(ErrorCode::InvalidInput, detail))
        }
    }
}

/// What `asked` changed, from what the app held `before` and `after` it. None when all is as it was, and when the
/// tool has no undo.
fn of(asked: &Call, before: &Value, after: &Value) -> Option<Change> {
    let args = Value::Object(asked.args.clone());
    let id = &args["id"];
    let was = |it: bool, tool: &str, id: &Value| {
        let undo = it.then(|| call(tool, [("id", id.clone())]));
        (Vec::new(), Vec::from_iter(undo))
    };
    let (fields, undo) = match asked.tool.as_str() {
        "llm.routes.set" | "llm.routes.set_all" => routes(before, after),
        "applications.archive" => {
            let was_there = before["card"]["is_archived"] == false;
            was(was_there, "applications.restore", id)
        }
        "applications.remove" => was(true, "applications.restore", id),
        "jobs.trash" => was(before["trashed_at"].is_null(), "jobs.restore", id),
        "jobs.restore" => was(before["trashed_at"].is_i64(), "jobs.trash", id),
        "jobs.apply" => {
            let application = &after["application"];
            let is_new = before["application"] != *application;
            was(is_new, "applications.remove", application)
        }
        "people.set" => {
            let (choices, back) = values(asked, before, after);
            let (limits, numbers) = own_limits(before, after);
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
                to: words(&after["referrer"][part]),
            });
            let changed = changed.into_iter().filter(|one| one.from != one.to);
            (changed.collect(), values(asked, before, after).1)
        }
        "settings.update"
        | "prefs.save"
        | "applications.move"
        | "applications.update"
        | "applications.set_settled" => values(asked, before, after),
        _ => return None,
    };
    let about = [before, &before["card"]]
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
    keep(db, &turn.operation_id, &change)
}

/// The limits that the user set by hand and that are others now.
fn own_limits(before: &Value, after: &Value) -> (Vec<FieldChange>, Vec<Call>) {
    let of = |account: &Value| account["own"].as_array().cloned().unwrap_or_default();
    let (old, new) = (of(before), of(after));
    let most = |own: &[Value], limit: &Value| {
        let is_it =
            |one: &&Value| ["meter", "window"].map(|part| one[part] == limit[part]) == [true; 2];
        own.iter()
            .find(is_it)
            .map_or(Value::Null, |one| one["most"].clone())
    };
    let added = new.iter().filter(|limit| most(&old, limit).is_null());
    let changed = old.iter().chain(added).filter_map(|limit| {
        let (from, to) = (most(&old, limit), most(&new, limit));
        let (meter, span) = (&limit["meter"], &limit["window"]);
        let field = FieldChange {
            name: format!("{}_{}", meter.as_str()?, span.as_str()?),
            from: words(&from),
            to: words(&to),
        };
        let limit = json!({ "meter": meter, "span": span, "most": from });
        (from != to).then(|| (field, call("people.set", [("limit", limit)])))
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
