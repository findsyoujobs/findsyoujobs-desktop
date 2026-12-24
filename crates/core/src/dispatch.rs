use std::any::Any;
use std::fmt;
use std::future::{Future, poll_fn};
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::task::Poll;

use findsyoujobs_store::Store;
#[cfg(feature = "schema")]
use schemars::{JsonSchema, Schema, schema_for};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::broadcast;

use crate::app;
use crate::error::{CoreError, ErrorCode};
use crate::event::Event;
use crate::link;
use crate::link::ExternalLink;
use crate::llm::Connection;
use crate::scoring;
use crate::settings;

/// A boxed future that can move between threads.
pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// What an action spends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cost {
    Free,
    LlmSpend,
    LinkedInMeter,
    Application,
}

/// Whether an action's effect can be taken back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reversibility {
    Read,
    ReversibleWrite,
    Irreversible,
}

/// The autopilot switch that must allow an irreversible action. Step 11 adds the first, "Apply on its own".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutonomyRule {}

/// 1 action: what the UI, Casey and the tests can call through [`Dispatcher::dispatch`].
pub struct ActionSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub cost: Cost,
    pub reversibility: Reversibility,
    pub autonomy: Option<AutonomyRule>,
    /// Only `crates/schema` turns on the `schema` feature, so the app links no schemars.
    #[cfg(feature = "schema")]
    pub input_schema: fn() -> Schema,
    #[cfg(feature = "schema")]
    pub output_schema: fn() -> Schema,
    pub call: fn(Ctx, Value) -> BoxFuture<Result<Value, CoreError>>,
}

/// Every action the app has, sorted by name.
pub static ACTIONS: &[ActionSpec] = &[
    ActionSpec {
        name: "app.info",
        description: "The app's version, data folder, operating system, CPU architecture and build kind",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: schema::<app::AppInfo>,
        call: |ctx, input| json_call(ctx, input, app::info),
    },
    ActionSpec {
        name: "app.open_external",
        description: "Opens an http, https or mailto link in the user's own browser or mail app, and returns the link as it opened. Refuses every other link",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        #[cfg(feature = "schema")]
        input_schema: schema::<link::OpenExternal>,
        #[cfg(feature = "schema")]
        output_schema: schema::<link::OpenedLink>,
        call: |ctx, input| json_call(ctx, input, link::open_external),
    },
    ActionSpec {
        name: "app.ready",
        description: "The UI sends it once, when it has mounted its first screen. It keeps nothing and returns {}",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: schema::<app::NoOutput>,
        call: |ctx, input| json_call(ctx, input, app::ready),
    },
    ActionSpec {
        name: "scoring.score",
        description: "Scores how well 1 job fits a resume, with the connected AI model: a score from 0 to 100, the reasons, a breakdown and the factors. It takes the resume and the posting as text, and stores nothing",
        cost: Cost::LlmSpend,
        reversibility: Reversibility::Read,
        autonomy: None,
        #[cfg(feature = "schema")]
        input_schema: schema::<scoring::ScoreInput>,
        #[cfg(feature = "schema")]
        output_schema: schema::<scoring::JobScore>,
        call: |ctx, input| json_call(ctx, input, scoring::score),
    },
    ActionSpec {
        name: "settings.get",
        description: "The app's language and theme, and how many days it keeps finished runs and step logs",
        cost: Cost::Free,
        reversibility: Reversibility::Read,
        autonomy: None,
        #[cfg(feature = "schema")]
        input_schema: schema::<app::NoInput>,
        #[cfg(feature = "schema")]
        output_schema: schema::<settings::Settings>,
        call: |ctx, input| json_call(ctx, input, settings::get),
    },
    ActionSpec {
        name: "settings.update",
        description: "Changes the settings it names, leaves the rest, and returns them all. A retention of null keeps things for good",
        cost: Cost::Free,
        reversibility: Reversibility::ReversibleWrite,
        autonomy: None,
        #[cfg(feature = "schema")]
        input_schema: schema::<settings::SettingsPatch>,
        #[cfg(feature = "schema")]
        output_schema: schema::<settings::Settings>,
        call: |ctx, input| json_call(ctx, input, settings::update),
    },
];

const EVENT_CAPACITY: usize = 1024;

/// Hands a checked link to the operating system, which opens it in the user's browser or mail app.
pub type OpenLink = Arc<dyn Fn(&ExternalLink) -> io::Result<()> + Send + Sync>;

/// The handles every action receives.
#[derive(Clone)]
pub struct Ctx {
    pub events: broadcast::Sender<Event>,
    pub data_dir: PathBuf,
    /// The model that every AI action asks, once the candidate has connected one.
    pub model: Option<Arc<Connection>>,
    pub open_link: OpenLink,
    pub store: Arc<Store>,
}

impl Ctx {
    pub fn new(data_dir: PathBuf, store: Arc<Store>) -> Self {
        Self {
            events: broadcast::channel(EVENT_CAPACITY).0,
            data_dir,
            model: None,
            open_link: Arc::new(link::open_in_browser),
            store,
        }
    }
}

/// The start refused a table: this irreversible action names no autonomy rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoAutonomyRule {
    pub action: &'static str,
}

impl fmt::Display for NoAutonomyRule {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the irreversible action {} has no autonomy rule",
            self.action
        )
    }
}

impl std::error::Error for NoAutonomyRule {}

/// Fails with the first irreversible action in `actions` that has no autonomy rule.
fn check_autonomy_rules(actions: &[ActionSpec]) -> Result<(), NoAutonomyRule> {
    match actions.iter().find(|action| {
        action.reversibility == Reversibility::Irreversible && action.autonomy.is_none()
    }) {
        Some(action) => Err(NoAutonomyRule {
            action: action.name,
        }),
        None => Ok(()),
    }
}

/// The 1 path from a caller to an action.
pub struct Dispatcher {
    actions: &'static [ActionSpec],
    ctx: Ctx,
}

impl Dispatcher {
    /// Refuses to start when an irreversible action has no autonomy rule. Builds the context only
    /// after the check passes.
    pub fn start(
        actions: &'static [ActionSpec],
        ctx: impl FnOnce() -> Ctx,
    ) -> Result<Self, NoAutonomyRule> {
        check_autonomy_rules(actions)?;
        Ok(Self {
            actions,
            ctx: ctx(),
        })
    }

    /// Runs the action called `name` on `input`.
    pub async fn dispatch(&self, name: &str, input: Value) -> Result<Value, CoreError> {
        let action = self
            .actions
            .iter()
            .find(|action| action.name == name)
            .ok_or_else(|| CoreError::new(ErrorCode::UnknownAction, name))?;
        let ctx = self.ctx.clone();
        let mut call = pin!(async move { (action.call)(ctx, input).await });
        poll_fn(
            |cx| match panic::catch_unwind(AssertUnwindSafe(|| call.as_mut().poll(cx))) {
                Ok(poll) => poll,
                Err(payload) => Poll::Ready(Err(CoreError::new(
                    ErrorCode::ActionPanicked,
                    panicked(action.name, payload.as_ref()),
                ))),
            },
        )
        .await
    }

    /// A receiver of every event the core sends from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.ctx.events.subscribe()
    }
}

fn panicked(action: &str, payload: &(dyn Any + Send)) -> String {
    let message = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str));
    match message {
        Some(message) => format!("{action} panicked: {message}"),
        None => format!("{action} panicked"),
    }
}

/// Wraps a typed action as an [`ActionSpec::call`]: JSON in, JSON out.
pub fn json_call<I, O, F>(
    ctx: Ctx,
    input: Value,
    action: fn(Ctx, I) -> F,
) -> BoxFuture<Result<Value, CoreError>>
where
    I: DeserializeOwned + 'static,
    O: Serialize,
    F: Future<Output = Result<O, CoreError>> + Send + 'static,
{
    Box::pin(async move {
        let kind = match input {
            Value::Object(_) => None,
            Value::String(_) => Some("a string"),
            Value::Number(_) => Some("a number"),
            Value::Bool(_) => Some("a boolean"),
            Value::Null => Some("null"),
            Value::Array(_) => Some("an array"),
        };
        if let Some(kind) = kind {
            return Err(CoreError::new(
                ErrorCode::InvalidInput,
                format!("the input must be a JSON object, not {kind}"),
            ));
        }
        let input = serde_json::from_value(input)
            .map_err(|error| CoreError::new(ErrorCode::InvalidInput, error.to_string()))?;
        let output = action(ctx, input).await?;
        serde_json::to_value(output)
            .map_err(|error| CoreError::new(ErrorCode::InvalidOutput, error.to_string()))
    })
}

/// The JSON Schema of `T`.
#[cfg(feature = "schema")]
pub fn schema<T: JsonSchema>() -> Schema {
    schema_for!(T)
}
