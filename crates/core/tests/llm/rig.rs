use std::error::Error;
use std::fs;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Seam};
use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::llm::{
    Address, Call, Client, Engine, Failure, Format, Kind, Message, Progress, Provider, Reply,
    Request, Role, Url, Usage,
};
use findsyoujobs_fake_llm::{FakeLlm, recorded_folder};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use tokio::sync::{oneshot, watch};
use tokio_util::sync::CancellationToken;

pub type Outcome = Result<(), Box<dyn Error>>;

/// 2025-12-23 00:00:00 UTC.
pub const START: i64 = 1_766_448_000_000;
pub const KEY: &str = "key-of-the-candidate";
pub const PROMPT: &str = "THE PROMPT'S OWN WORDS";
pub const REPLY: &str = "THE REPLY'S OWN WORDS";
pub const MODEL: &str = "the-model";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wire {
    Chat,
    Messages,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Preset {
    Openrouter,
    Anthropic,
    Openai,
    Google,
    Xai,
    Zai,
    ZaiCoding,
    Opencode,
    Local,
}

impl From<Preset> for Provider {
    fn from(preset: Preset) -> Self {
        match preset {
            Preset::Openrouter => Self::OpenRouter,
            Preset::Anthropic => Self::Anthropic,
            Preset::Openai => Self::OpenAi,
            Preset::Google => Self::Google,
            Preset::Xai => Self::Xai,
            Preset::Zai => Self::Zai,
            Preset::ZaiCoding => Self::ZaiCoding,
            Preset::Opencode => Self::OpenCode,
            Preset::Local => Self::Local,
        }
    }
}

/// The parts of a call that a test may change.
pub struct Ask {
    pub provider: Provider,
    pub engine: Engine,
    pub model: String,
    pub key: Option<String>,
    pub request: Request,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Reference(String),
    PaysExtra,
    Text(String),
}

pub fn text(piece: &str) -> Said {
    Said::Text(piece.to_owned())
}

pub struct Rig {
    pub fake: FakeLlm,
    pub seam: Seam,
    pub cancel: CancellationToken,
    client: Client,
    said: watch::Sender<Vec<Said>>,
}

impl Rig {
    pub async fn start() -> Result<Self, Box<dyn Error>> {
        let (clock, seam) = Clock::seam(START, 0);
        Ok(Self {
            fake: FakeLlm::start().await?,
            seam,
            cancel: CancellationToken::new(),
            client: Client::new(Arc::new(clock))?,
            said: watch::Sender::default(),
        })
    }

    pub fn ask(&self, preset: Preset, wire: Wire) -> Result<Ask, Box<dyn Error>> {
        self.ask_at(preset, wire, self.fake.url())
    }

    pub fn ask_at(&self, preset: Preset, wire: Wire, base: &str) -> Result<Ask, Box<dyn Error>> {
        let base_url = Url::parse(base)?;
        Ok(Ask {
            provider: preset.into(),
            engine: Engine::Http(Address {
                format: match wire {
                    Wire::Chat => Format::OpenAiChat,
                    Wire::Messages => Format::Anthropic,
                },
                base_url,
            }),
            model: MODEL.to_owned(),
            key: Some(KEY.to_owned()),
            request: Request {
                kind: Kind::Score,
                system: "Answer in 1 word.".to_owned(),
                messages: vec![user(PROMPT)],
                max_tokens: 8,
            },
        })
    }

    /// The future of the call is `Send`, because the runner spawns each run.
    pub fn run<'a>(
        &'a self,
        ask: &'a Ask,
    ) -> impl Future<Output = Result<Reply, Box<Failure>>> + Send + 'a {
        self.said.send_replace(Vec::new());
        let call = Call {
            provider: ask.provider,
            engine: &ask.engine,
            model: &ask.model,
            key: ask.key.as_deref(),
            may_pay_extra: false,
            request: &ask.request,
        };
        let hear = |progress: Progress<'_>| {
            let said = match progress {
                Progress::Reference(reference) => Said::Reference(reference.to_owned()),
                Progress::PaysExtra(_) => Said::PaysExtra,
                Progress::Text(piece) => Said::Text(piece.to_owned()),
            };
            self.said.send_modify(|all| all.push(said));
        };
        async move { self.client.run(call, &self.cancel, hear).await }
    }

    /// What the last call reported while it ran.
    pub fn said(&self) -> Vec<Said> {
        self.said.borrow().clone()
    }

    /// The pieces of text that the last call reported, joined.
    pub fn said_text(&self) -> String {
        let pieces = self.said();
        let pieces = pieces.iter().filter_map(|said| match said {
            Said::Text(piece) => Some(piece.as_str()),
            Said::Reference(_) | Said::PaysExtra => None,
        });
        pieces.collect()
    }

    /// Ends once the running call has reported `last`.
    pub async fn until_said(&self, last: &Said) -> Outcome {
        let mut said = self.said.subscribe();
        soon(said.wait_for(|all| all.last() == Some(last))).await??;
        Ok(())
    }
}

/// Ends with `event`, or fails once 10 s pass. A broken client that never brings the event fails its
/// test and does not hang it.
#[allow(
    clippy::disallowed_methods,
    reason = "a client that never brings an event must fail its test and not hang it. A test that passes ends on the event"
)]
pub async fn soon<T>(event: impl Future<Output = T>) -> Result<T, Box<dyn Error>> {
    Ok(tokio::time::timeout(Duration::from_secs(10), event).await?)
}

pub fn user(text: &str) -> Message {
    Message {
        role: Role::User,
        text: text.to_owned(),
    }
}

/// Runs `call` beside `steps`, and ends with the call, [`soon`]. A call that ends too early leaves
/// the rest of the steps undone, so its test fails and does not hang. The call looks first each time,
/// so it sees a deadline before the step that comes after it.
pub async fn beside<T>(
    call: impl Future<Output = T>,
    steps: impl Future<Output = Outcome>,
) -> Result<T, Box<dyn Error>> {
    let mut call = pin!(call);
    let ended = async {
        tokio::select! {
            biased;
            outcome = &mut call => Ok(outcome),
            done = steps => {
                done?;
                Ok(call.await)
            }
        }
    };
    soon(ended).await?
}

/// Lets the running call see the time that the test just moved.
pub async fn the_call_looks() {
    tokio::task::yield_now().await;
}

/// Lets the fake go on with a reply it holds.
pub fn go_on(open: oneshot::Sender<()>) -> Outcome {
    open.send(())
        .map_err(|()| "the client left before the fake could go on".into())
}

pub fn replied(outcome: Result<Reply, Box<Failure>>) -> Result<Reply, Box<dyn Error>> {
    outcome.map_err(|failure| failure.error.into())
}

pub fn failed(outcome: Result<Reply, Box<Failure>>) -> Result<Box<Failure>, Box<dyn Error>> {
    match outcome {
        Ok(reply) => Err(format!("a reply of {} characters", reply.text.len()).into()),
        Err(failure) => Ok(failure),
    }
}

pub fn code_named(name: &str) -> Result<ErrorCode, Box<dyn Error>> {
    const CODES: [ErrorCode; 16] = [
        ErrorCode::AuthFailed,
        ErrorCode::KeyLimit,
        ErrorCode::CreditsOut,
        ErrorCode::RefusedContent,
        ErrorCode::QuotaExceeded,
        ErrorCode::RateLimited,
        ErrorCode::ProviderError,
        ErrorCode::Timeout,
        ErrorCode::EmptyReply,
        ErrorCode::Network,
        ErrorCode::ReplyCut,
        ErrorCode::ReplyTooLarge,
        ErrorCode::ModelUnavailable,
        ErrorCode::BadRequest,
        ErrorCode::UnknownReply,
        ErrorCode::Cancelled,
    ];
    for code in CODES {
        if serde_json::to_value(code)? == name {
            return Ok(code);
        }
    }
    Err(format!("no error code reads {name}").into())
}

/// The usage a row of a fixture expects.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Tokens {
    pub tokens_in: Option<u64>,
    pub tokens_out: Option<u64>,
    pub tokens_cache_read: Option<u64>,
    pub tokens_cache_write: Option<u64>,
    pub cost_usd: Option<f64>,
}

impl From<Tokens> for Usage {
    fn from(tokens: Tokens) -> Self {
        Self {
            tokens_in: tokens.tokens_in,
            tokens_out: tokens.tokens_out,
            tokens_cache_read: tokens.tokens_cache_read,
            tokens_cache_write: tokens.tokens_cache_write,
            cost_usd: tokens.cost_usd,
            pays_extra: false,
        }
    }
}

pub fn used(tokens_in: u64, tokens_out: u64) -> Usage {
    Usage {
        tokens_in: Some(tokens_in),
        tokens_out: Some(tokens_out),
        ..Usage::default()
    }
}

/// The rows of a table in `fixtures/llm`.
pub fn table<Row: DeserializeOwned>(name: &str) -> Result<Vec<Row>, Box<dyn Error>> {
    let file = recorded_folder().join("..").join(name);
    let rows: Vec<Row> = serde_json::from_slice(&fs::read(file)?)?;
    assert!(!rows.is_empty(), "{name} holds no row");
    Ok(rows)
}

/// A complete stream of 1 format that says `pieces`, then reports 24 tokens in and 4 out.
pub fn events(wire: Wire, pieces: &[&str]) -> Vec<String> {
    let mut events = Vec::new();
    match wire {
        Wire::Chat => {
            for piece in pieces {
                events.push(chat_piece(piece));
            }
            events.push(chat_end("stop"));
            events.push("data: [DONE]\n\n".to_owned());
        }
        Wire::Messages => {
            events.push(message_start());
            for piece in pieces {
                events.push(message_piece(piece));
            }
            events.push(message_end("end_turn"));
            events.push("event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n".to_owned());
        }
    }
    events
}

pub fn chat_piece(piece: &str) -> String {
    let delta = serde_json::json!({
        "model": MODEL,
        "choices": [{ "index": 0, "delta": { "content": piece }, "finish_reason": null }],
    });
    format!("data: {delta}\n\n")
}

pub fn chat_end(reason: &str) -> String {
    let end = serde_json::json!({
        "model": MODEL,
        "choices": [{ "index": 0, "delta": {}, "finish_reason": reason }],
        "usage": { "prompt_tokens": 24, "completion_tokens": 4 },
    });
    format!("data: {end}\n\n")
}

pub fn message_start() -> String {
    let start = serde_json::json!({
        "type": "message_start",
        "message": { "model": MODEL, "usage": { "input_tokens": 24, "output_tokens": 1 } },
    });
    format!("event: message_start\ndata: {start}\n\n")
}

pub fn message_piece(piece: &str) -> String {
    let delta = serde_json::json!({
        "type": "content_block_delta",
        "index": 0,
        "delta": { "type": "text_delta", "text": piece },
    });
    format!("event: content_block_delta\ndata: {delta}\n\n")
}

pub fn message_end(reason: &str) -> String {
    let end = serde_json::json!({
        "type": "message_delta",
        "delta": { "stop_reason": reason },
        "usage": { "output_tokens": 4 },
    });
    format!("event: message_delta\ndata: {end}\n\n")
}
