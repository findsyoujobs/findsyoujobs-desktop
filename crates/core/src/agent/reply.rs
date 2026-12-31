use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// What the model answers at each step of a turn: a message, or a message and 1 tool call.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reply {
    pub say: String,
    /// The steps ahead, when the model is about to spend something. It comes with the call of the first one.
    #[serde(default)]
    pub plan: Vec<Step>,
    pub call: Option<Call>,
}

/// 1 step of a plan, and the tool that does it.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub step: String,
    pub tool: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub tool: String,
    #[serde(default)]
    pub args: Map<String, Value>,
}

impl Reply {
    /// Reads the 1 JSON object of an answer. The error says what is wrong in words the model can act on.
    pub fn read(answer: &str) -> Result<Self, String> {
        let object = answer
            .find('{')
            .zip(answer.rfind('}'))
            .and_then(|(start, end)| answer.get(start..=end))
            .ok_or("the reply has no JSON object")?;
        let reply: Self = serde_json::from_str(object)
            .map_err(|error| format!("the reply is not 1 object in a form you know: {error}"))?;
        if reply.say.trim().is_empty() {
            return Err("`say` is empty".to_owned());
        }
        if reply.call.is_none() && !reply.plan.is_empty() {
            return Err("`plan` comes with the call of its first step".to_owned());
        }
        Ok(reply)
    }
}
