//! The app's actions as Casey's tools (R13.1). The input of each is the JSON Schema that the types of
//! the window come from, so the app carries no schema library.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde_json::{Map, Value};

use crate::app::NoOutput;
use crate::apply::page::{self, TypeText};
use crate::dispatch::{ACTIONS, ActionSpec, Agent, Cost, Ctx};
use crate::error::{CoreError, ErrorCode};

const LINE_BREAKS: [char; 7] = [
    '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
];

fn all() -> impl Iterator<Item = &'static ActionSpec> {
    let is_tool =
        |action: &&ActionSpec| !matches!(action.agent, Agent::Excluded(_) | Agent::Withheld(..));
    ACTIONS.iter().filter(is_tool)
}

/// The action that Casey calls by this name, or none when it may call none.
pub(super) fn tool(name: &str) -> Option<&'static ActionSpec> {
    all().find(|action| action.name == name)
}

/// Types 1 line for Casey. The page gets a line break as a press of Enter, and a chat can send on it.
pub(crate) async fn type_line(ctx: Ctx, input: TypeText) -> Result<NoOutput, CoreError> {
    if input.text.contains(LINE_BREAKS) {
        return Err(CoreError::new(
            ErrorCode::NoLineBreak,
            "a line break may send something in the user's name, and the app can't stop that yet",
        ));
    }
    page::type_text(ctx, input).await
}

/// The list of tools that ends the system text: each action Casey may call, then the types that their
/// inputs name.
pub(super) static TOOLS: LazyLock<Result<String, String>> = LazyLock::new(|| {
    let contract: Value = serde_json::from_str(include_str!("../../../../ui/src/api/schema.json"))
        .map_err(|error| format!("the schema of the actions is broken: {error}"))?;
    let mut types = BTreeMap::new();
    let lines = all()
        .map(|action| line(&contract, action, &mut types))
        .collect::<Result<Vec<_>, _>>()?;
    let types: Vec<_> = types
        .iter()
        .map(|(name, schema)| format!("- {name}: {schema}"))
        .collect();
    Ok(format!(
        "Tools:\n\n{}\n\nTypes:\n\n{}\n",
        lines.join("\n"),
        types.join("\n")
    ))
});

fn line(
    contract: &Value,
    action: &ActionSpec,
    types: &mut BTreeMap<String, Value>,
) -> Result<String, String> {
    let name = action.name;
    let input = contract
        .pointer(&format!(
            "/properties/actions/properties/{name}/properties/input"
        ))
        .ok_or_else(|| format!("the schema of the actions has no input for {name}"))?;
    let cost = match action.cost {
        Cost::Free => "free",
        Cost::LlmSpend(_) => "a paid model call, or the user's plan",
        Cost::LinkedInMeter => "the user's LinkedIn limit",
        Cost::Application => "an application sent to an employer",
    };
    let input = trimmed(contract, input, types);
    Ok(format!(
        "- {name} (cost: {cost}): {}. Input: {input}",
        action.description
    ))
}

/// A schema without what only a generator reads. Each type it names goes into `types`.
fn trimmed(contract: &Value, schema: &Value, types: &mut BTreeMap<String, Value>) -> Value {
    match schema {
        Value::Object(fields) => {
            let reference = fields.get("$ref").and_then(Value::as_str);
            if let Some(name) = reference.and_then(|path| path.strip_prefix("#/$defs/")) {
                if !types.contains_key(name) {
                    types.insert(name.to_owned(), Value::Null);
                    let named = trimmed(contract, &contract["$defs"][name], types);
                    types.insert(name.to_owned(), named);
                }
                return Value::String(name.to_owned());
            }
            let kept = fields
                .iter()
                .filter(|(key, value)| match key.as_str() {
                    "title" | "format" => !value.is_string(),
                    "additionalProperties" => !value.is_boolean(),
                    _ => true,
                })
                .map(|(key, value)| (key.clone(), trimmed(contract, value, types)));
            Value::Object(kept.collect::<Map<_, _>>())
        }
        Value::Array(items) => items
            .iter()
            .map(|item| trimmed(contract, item, types))
            .collect(),
        other => other.clone(),
    }
}
