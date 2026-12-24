use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::client::Command;
use crate::error::CdpError;

/// A frame of a page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameId(pub String);

/// A place an expression runs in. It ends when its frame navigates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionContextId(pub i64);

/// Makes a JavaScript world of the app's own in a frame. It shares the frame's DOM and none of its scripts.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateIsolatedWorld {
    pub frame_id: FrameId,
    pub world_name: &'static str,
}

/// The answer to [`CreateIsolatedWorld`].
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IsolatedWorld {
    pub execution_context_id: ExecutionContextId,
}

impl Command for CreateIsolatedWorld {
    const METHOD: &'static str = "Page.createIsolatedWorld";
    type Reply = IsolatedWorld;
}

/// Runs an expression in an isolated world, and waits for its promise if it gives one.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Evaluate {
    context_id: ExecutionContextId,
    expression: String,
    return_by_value: bool,
    await_promise: bool,
}

impl Evaluate {
    pub fn new(context_id: ExecutionContextId, expression: impl Into<String>) -> Self {
        Self {
            context_id,
            expression: expression.into(),
            return_by_value: true,
            await_promise: true,
        }
    }
}

/// The answer to [`Evaluate`]: a value, or what the expression threw.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Evaluated {
    result: RemoteObject,
    exception_details: Option<ExceptionDetails>,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RemoteObject {
    #[serde(default)]
    value: Value,
    unserializable_value: Option<String>,
    description: Option<String>,
}

#[derive(Debug, PartialEq, Deserialize)]
struct ExceptionDetails {
    text: String,
    exception: RemoteObject,
}

impl Evaluated {
    /// The expression's value. `undefined` gives `null`.
    pub fn into_value(self) -> Result<Value, CdpError> {
        if let Some(ExceptionDetails { text, exception }) = self.exception_details {
            let thrown = exception
                .description
                .unwrap_or_else(|| exception.value.to_string());
            return Err(CdpError::Threw {
                thrown: format!("{text}: {thrown}"),
            });
        }
        match self.result.unserializable_value {
            Some(value) => Err(CdpError::NotJson { value }),
            None => Ok(self.result.value),
        }
    }
}

impl Command for Evaluate {
    const METHOD: &'static str = "Runtime.evaluate";
    type Reply = Evaluated;
}
