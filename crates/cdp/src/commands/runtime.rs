use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::client::Command;
use crate::commands::browser::Done;
use crate::error::CdpError;

/// A frame of a page.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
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

/// A value Chrome keeps for the app in an isolated world, until [`ReleaseObject`] or the document's end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteObjectId(pub String);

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

    /// Keeps the value in Chrome, and gives its [`RemoteObjectId`].
    pub fn keeping(context_id: ExecutionContextId, expression: impl Into<String>) -> Self {
        Self {
            return_by_value: false,
            ..Self::new(context_id, expression)
        }
    }
}

/// Runs a function on an object, in the object's own isolated world, and waits for its promise if it
/// gives one.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CallFunctionOn<'a> {
    object_id: &'a RemoteObjectId,
    function_declaration: &'a str,
    arguments: Vec<Argument>,
    return_by_value: bool,
    await_promise: bool,
}

#[derive(Serialize)]
struct Argument {
    value: Value,
}

impl<'a> CallFunctionOn<'a> {
    pub fn new(object_id: &'a RemoteObjectId, function: &'a str, arguments: Vec<Value>) -> Self {
        Self {
            object_id,
            function_declaration: function,
            arguments: arguments
                .into_iter()
                .map(|value| Argument { value })
                .collect(),
            return_by_value: true,
            await_promise: true,
        }
    }

    /// Keeps the value in Chrome, and gives its [`RemoteObjectId`].
    pub fn keeping(object_id: &'a RemoteObjectId, function: &'a str) -> Self {
        Self {
            return_by_value: false,
            ..Self::new(object_id, function, Vec::new())
        }
    }
}

impl Command for CallFunctionOn<'_> {
    const METHOD: &'static str = "Runtime.callFunctionOn";
    type Reply = Evaluated;
}

/// Asks for what an object holds.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GetProperties {
    pub object_id: RemoteObjectId,
    pub own_properties: bool,
}

/// The answer to [`GetProperties`].
#[derive(Debug, PartialEq, Deserialize)]
pub struct Properties {
    pub result: Vec<Property>,
}

/// 1 thing an object holds.
#[derive(Debug, PartialEq, Deserialize)]
pub struct Property {
    pub value: Option<PropertyValue>,
}

/// What a property holds. Only an object has an id.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyValue {
    pub object_id: Option<RemoteObjectId>,
}

impl Command for GetProperties {
    const METHOD: &'static str = "Runtime.getProperties";
    type Reply = Properties;
}

/// Lets Chrome forget an object.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseObject {
    pub object_id: RemoteObjectId,
}

impl Command for ReleaseObject {
    const METHOD: &'static str = "Runtime.releaseObject";
    type Reply = Done;
}

/// Ends the script that runs now.
#[derive(Serialize)]
pub struct TerminateExecution {}

impl Command for TerminateExecution {
    const METHOD: &'static str = "Runtime.terminateExecution";
    type Reply = Done;
}

/// Lets a target go on that waits for the app since it attached.
#[derive(Serialize)]
pub struct RunIfWaitingForDebugger {}

impl Command for RunIfWaitingForDebugger {
    const METHOD: &'static str = "Runtime.runIfWaitingForDebugger";
    type Reply = Done;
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
    object_id: Option<RemoteObjectId>,
}

#[derive(Debug, PartialEq, Deserialize)]
struct ExceptionDetails {
    text: String,
    exception: RemoteObject,
}

impl Evaluated {
    /// The expression's value. `undefined` gives `null`.
    pub fn into_value(self) -> Result<Value, CdpError> {
        let result = self.into_result()?;
        match result.unserializable_value {
            Some(value) => Err(CdpError::NotJson { value }),
            None => Ok(result.value),
        }
    }

    /// The id of the object the expression gave, when [`Evaluate::keeping`] ran it.
    pub fn into_object(self) -> Result<RemoteObjectId, CdpError> {
        let result = self.into_result()?;
        result.object_id.ok_or_else(|| CdpError::NotAnObject {
            value: result.value.to_string(),
        })
    }

    fn into_result(self) -> Result<RemoteObject, CdpError> {
        if let Some(ExceptionDetails { text, exception }) = self.exception_details {
            let thrown = exception
                .description
                .unwrap_or_else(|| exception.value.to_string());
            return Err(CdpError::Threw {
                thrown: format!("{text}: {thrown}"),
            });
        }
        Ok(self.result)
    }
}

impl Command for Evaluate {
    const METHOD: &'static str = "Runtime.evaluate";
    type Reply = Evaluated;
}
