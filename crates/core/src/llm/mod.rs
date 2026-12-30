//! A call to a model at a provider that the candidate connected (`coding-agent/specs/03-llm.md`,
//! `coding-agent/adr/0005-the-model-client.md`).

mod cli;
mod errors;
mod gate;
#[cfg(target_os = "macos")]
mod group;
pub mod holds;
mod http;
mod ledger;
mod left;
mod prices;
mod providers;
pub mod settings;
mod sse;
pub mod subscriptions;
mod tools;

use std::sync::Arc;
use std::time::Duration;

pub use reqwest::Url;
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::clock::Clock;
use crate::error::{CoreError, ErrorCode};

pub(crate) use gate::forbid_extra;
use http::Heard;
pub(crate) use ledger::interrupted;
pub use ledger::{Caller, complete};
pub(crate) use prices::at_most;
pub use prices::{Billing, CostSource};
pub use providers::{Company, Provider};
pub use tools::{Installed, Tools};

/// How the app talks to a provider.
#[derive(Clone)]
pub enum Engine {
    Http(Address),
    /// The candidate's own `claude`, which answers on their plan.
    Command(Installed),
}

/// Where a provider answers, and in which format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    pub format: Format,
    pub base_url: Url,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Anthropic's Messages format.
    Anthropic,
    /// OpenAI's `/chat/completions` format.
    OpenAiChat,
}

/// The work a call is for. Each kind but the test has a route to a provider and a model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Score,
    Tailor,
    Cover,
    Research,
    Extract,
    Draft,
    Apply,
    Chat,
    Mail,
    #[serde(skip)]
    LlmTest,
}

impl Kind {
    /// The work that the candidate gives to a model.
    const ROUTED: [Self; 9] = [
        Self::Score,
        Self::Tailor,
        Self::Cover,
        Self::Research,
        Self::Extract,
        Self::Draft,
        Self::Apply,
        Self::Chat,
        Self::Mail,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Score => "score",
            Self::Tailor => "tailor",
            Self::Cover => "cover",
            Self::Research => "research",
            Self::Extract => "extract",
            Self::Draft => "draft",
            Self::Apply => "apply",
            Self::Chat => "chat",
            Self::Mail => "mail",
            Self::LlmTest => "llm_test",
        }
    }
}

/// The price of a call for 1 kind of work. The user agrees to it with a press, and the work starts no call past it.
#[derive(Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CallPrice {
    pub provider: String,
    pub model: String,
    /// In US dollars: the most by the app's price list, or what the dearest call so far cost if that is more. Null when a
    /// plan pays or the list does not have the model. A run then makes 1 paid call at most for each job.
    #[cfg_attr(feature = "schema", schemars(schema_with = "settings::dollars"))]
    pub each_usd: Option<f64>,
}

/// What the app asks a model. It has no `Debug`, so no log line can print a prompt:
///
/// ```compile_fail,E0277
/// fn log(request: &findsyoujobs_core::llm::Request) {
///     println!("{request:?}");
/// }
/// ```
pub struct Request {
    pub kind: Kind,
    pub system: String,
    pub messages: Vec<Message>,
    pub max_tokens: u32,
}

pub struct Message {
    pub role: Role,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

/// A complete answer. Like [`Request`], it has no `Debug`:
///
/// ```compile_fail,E0277
/// fn log(reply: &findsyoujobs_core::llm::Reply) {
///     println!("{reply:?}");
/// }
/// ```
#[derive(Clone, Serialize, Deserialize)]
pub struct Reply {
    pub text: String,
    /// The model that answered, by the provider's name for it.
    pub model: String,
    pub usage: Usage,
}

/// What a call used, as the provider reports it. `None` means that it reported no number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    /// The whole prompt, with the tokens read from and written to a cache.
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
    pub tokens_cache_read: Option<u64>,
    pub tokens_cache_write: Option<u64>,
    pub cost_usd: Option<f64>,
    /// The plan does not cover the call, so it costs money. The ledger keeps this as the source of the cost.
    #[serde(skip)]
    pub pays_extra: bool,
}

/// 1 attempt at a provider.
#[derive(Clone, Copy)]
pub struct Call<'a> {
    pub provider: Provider,
    pub engine: &'a Engine,
    pub model: &'a str,
    pub key: Option<&'a str>,
    /// Whether the call may go on once the plan is used up and it costs money.
    pub may_pay_extra: bool,
    pub request: &'a Request,
}

/// What a running call has to tell.
pub enum Progress<'a> {
    /// The provider's id for the call, which comes with the headers.
    Reference(&'a str),
    /// The plan does not cover the call, so it costs money from here on. With the time until the plan resets,
    /// if the provider says it.
    PaysExtra(Option<Duration>),
    /// The next piece of the answer. The answer is complete only when the call returns it.
    Text(&'a str),
}

/// How far a call that failed got, which decides what it cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reach {
    /// No model worked on it: no connection opened, or the status was not 200.
    Refused,
    /// The provider may have worked, and the app does not know how much.
    #[default]
    BrokeOff,
    /// The whole reply came, and it is no answer.
    Whole,
}

/// A call that gave no complete answer.
#[derive(Clone, Debug)]
pub struct Failure {
    pub error: CoreError,
    /// The last usage the stream reported, because a failed call can cost money too.
    pub usage: Usage,
    pub reach: Reach,
    /// How long the provider asks the app to wait.
    pub retry_after: Option<Duration>,
}

/// The app's 1 way to a model. It keeps its connections open between calls.
pub struct Client {
    http: reqwest::Client,
    clock: Arc<Clock>,
}

impl Client {
    pub fn new(clock: Arc<Clock>) -> Result<Self, CoreError> {
        Ok(Self {
            http: http::client()?,
            clock,
        })
    }

    /// Sends 1 request and reads its reply to the end. Every failure is a named error, and a
    /// stream that stops early is never an answer. A cancel closes the connection, or ends the
    /// tool with everything it started.
    pub async fn run(
        &self,
        call: Call<'_>,
        cancel: &CancellationToken,
        report: impl FnMut(Progress<'_>),
    ) -> Result<Reply, Box<Failure>> {
        let mut heard = Heard::default();
        let asked = async {
            match call.engine {
                Engine::Http(at) => {
                    http::exchange(&self.http, &self.clock, &call, at, &mut heard, report).await
                }
                Engine::Command(tool) => {
                    cli::exchange(&self.clock, tool, &call, &mut heard, report).await
                }
            }
        };
        let ended = tokio::select! {
            biased;
            () = cancel.cancelled() => Err(CoreError::new(ErrorCode::Cancelled, "the run was cancelled")),
            ended = asked => ended,
        };
        let Heard {
            usage,
            retry_after,
            reach,
            ..
        } = heard;
        let failed = |error, reach| {
            Box::new(Failure {
                error,
                usage,
                reach,
                retry_after,
            })
        };
        ended.map_err(|error| failed(error, reach))?;
        heard
            .answer(&call)
            .map_err(|error| failed(error, Reach::Whole))
    }

    /// The ids of the models that the provider lists at its address.
    pub(crate) async fn models(
        &self,
        provider: Provider,
        at: &Address,
        key: Option<&str>,
    ) -> Result<Vec<String>, CoreError> {
        http::models(&self.http, &self.clock, provider, at, key).await
    }
}
