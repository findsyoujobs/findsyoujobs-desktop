//! A call to a model at a provider that the candidate connected (`coding-agent/specs/03-llm.md`,
//! `coding-agent/adr/0005-the-model-client.md`).

mod errors;
mod http;
mod sse;

use std::sync::Arc;
use std::time::Duration;

pub use reqwest::Url;
use tokio_util::sync::CancellationToken;

use crate::clock::Clock;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

/// Whose rows of the error tables sort a reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    OpenRouter,
    Anthropic,
    OpenAi,
    Zai,
    ZaiCoding,
    OpenCode,
    /// A model on this computer.
    Local,
}

/// How the app talks to a provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Engine {
    /// Anthropic's Messages format.
    Anthropic { base_url: Url },
    /// OpenAI's `/chat/completions` format.
    OpenAiChat { base_url: Url },
}

/// The work a call is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Score,
    Tailor,
    Cover,
    Research,
    Extract,
    Draft,
    Apply,
    Chat,
    LlmTest,
}

impl Kind {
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
            Self::LlmTest => "llm_test",
        }
    }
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
pub struct Reply {
    pub text: String,
    /// The model that answered, by the provider's name for it.
    pub model: String,
    pub usage: Usage,
}

/// What a call used, as the provider reports it. `None` means that it reported no number.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    /// The whole prompt, with the tokens read from and written to a cache.
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
    pub tokens_cache_read: Option<u64>,
    pub tokens_cache_write: Option<u64>,
    pub cost_usd: Option<f64>,
}

/// 1 attempt at a provider.
#[derive(Clone, Copy)]
pub struct Call<'a> {
    pub provider: Provider,
    pub engine: &'a Engine,
    pub model: &'a str,
    pub key: Option<&'a str>,
    pub request: &'a Request,
}

/// What a running call has to tell.
pub enum Progress<'a> {
    /// The provider's id for the call, which comes with the headers.
    Reference(&'a str),
    /// The next piece of the answer. The answer is complete only when the call returns it.
    Text(&'a str),
}

/// A call that gave no complete answer.
#[derive(Clone, Debug)]
pub struct Failure {
    pub error: CoreError,
    /// The last usage the stream reported, because a failed call can cost money too.
    pub usage: Usage,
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
    /// stream that stops early is never an answer. A cancel closes the connection.
    pub async fn run(
        &self,
        call: Call<'_>,
        cancel: &CancellationToken,
        report: impl FnMut(Progress<'_>),
    ) -> Result<Reply, Box<Failure>> {
        http::run(&self.http, &self.clock, call, cancel, report).await
    }
}

/// The model that the candidate connected, and how to reach it. It holds their key, so it has no
/// `Debug`.
pub struct Connection {
    pub client: Client,
    pub provider: Provider,
    pub engine: Engine,
    pub model: String,
    pub key: Option<String>,
}

/// Asks the connected model. Every action that needs a model calls this 1 function.
pub async fn complete(ctx: &Ctx, request: &Request) -> Result<Reply, CoreError> {
    let Some(connection) = &ctx.model else {
        return Err(CoreError::new(
            ErrorCode::NoModel,
            format!("no model is connected for {}", request.kind.name()),
        ));
    };
    let call = Call {
        provider: connection.provider,
        engine: &connection.engine,
        model: &connection.model,
        key: connection.key.as_deref(),
        request,
    };
    connection
        .client
        .run(call, &CancellationToken::new(), |_progress| {})
        .await
        .map_err(|failure| failure.error)
}
