use std::fmt;

use findsyoujobs_core::dispatch::{ActionSpec, output_schema};
use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::event::{CORE_EVENT, Event};
use serde_json::{Map, Value, json};

/// Why the contract could not be written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContractError {
    /// The schema of this action, or of `ErrorCode` or `Event`, has no title to name its type by.
    Untitled(String),
    /// 2 different schemas carry this 1 name, so the UI would get 2 types with 1 name.
    TwoSchemasOneName(String),
}

impl fmt::Display for ContractError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Untitled(owner) => write!(formatter, "a schema of {owner} has no title"),
            Self::TwoSchemasOneName(name) => {
                write!(formatter, "2 different schemas are both named {name}")
            }
        }
    }
}

impl std::error::Error for ContractError {}

/// The 1 JSON Schema document the UI's types come from: each action's input and output, the
/// error codes, the events and the Tauri event that carries them. Every type sits once in `$defs`.
pub fn contract(actions: &[ActionSpec]) -> Result<Value, ContractError> {
    let mut defs = Map::new();
    let mut table = Map::new();
    for action in actions {
        let input = hoist((action.input_schema)(), action.name, &mut defs)?;
        let output = hoist((action.output_schema)(), action.name, &mut defs)?;
        table.insert(
            action.name.to_owned(),
            json!({
                "type": "object",
                "properties": { "input": input, "output": output },
                "required": ["input", "output"],
                "additionalProperties": false
            }),
        );
    }
    let names: Vec<&str> = actions.iter().map(|action| action.name).collect();
    let error_code = hoist(output_schema::<ErrorCode>(), "ErrorCode", &mut defs)?;
    let event = hoist(output_schema::<Event>(), "Event", &mut defs)?;
    Ok(json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "Contract",
        "description": "What the UI and the core send each other. crates/schema writes it from the core's types.",
        "type": "object",
        "properties": {
            "actions": {
                "type": "object",
                "properties": table,
                "required": names,
                "additionalProperties": false
            },
            "error_code": error_code,
            "event": event,
            "event_channel": { "const": CORE_EVENT }
        },
        "required": ["actions", "error_code", "event", "event_channel"],
        "additionalProperties": false,
        "$defs": defs
    }))
}

fn hoist(
    schema: schemars::Schema,
    owner: &str,
    defs: &mut Map<String, Value>,
) -> Result<Value, ContractError> {
    let Value::Object(mut root) = schema.to_value() else {
        return Err(ContractError::Untitled(owner.to_owned()));
    };
    let Some(title) = root.get("title").and_then(Value::as_str).map(str::to_owned) else {
        return Err(ContractError::Untitled(owner.to_owned()));
    };
    root.remove("$schema");
    if let Some(Value::Object(nested)) = root.remove("$defs") {
        for (name, mut nested) in nested {
            if let Some(nested) = nested.as_object_mut() {
                nested.insert("title".to_owned(), json!(name));
            }
            define(defs, name, nested)?;
        }
    }
    define(defs, title.clone(), Value::Object(root))?;
    Ok(json!({ "$ref": format!("#/$defs/{title}") }))
}

fn define(defs: &mut Map<String, Value>, name: String, schema: Value) -> Result<(), ContractError> {
    match defs.get(&name) {
        Some(known) if *known != schema => Err(ContractError::TwoSchemasOneName(name)),
        Some(_) => Ok(()),
        None => {
            defs.insert(name, schema);
            Ok(())
        }
    }
}
