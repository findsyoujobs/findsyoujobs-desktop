use std::error::Error;
use std::iter;
use std::time::Duration;

use reqwest::header::{CONTENT_ENCODING, CONTENT_TYPE, HeaderMap, HeaderValue, RETRY_AFTER};
use reqwest::redirect::Policy;
use reqwest::{Request, Url};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use super::sse::Events;
use super::{Call, Engine, Failure, Progress, Provider, Reach, Reply, Role, Usage, errors};
use crate::clock::{Clock, Deadline, TimedOut};
use crate::error::{CoreError, ErrorCode};

const USER_AGENT: &str = concat!("findsyoujobs/", env!("CARGO_PKG_VERSION"));
const ANTHROPIC_VERSION: &str = "2026-10-21";
const REPLY_LIMIT: usize = 20 * 1024 * 1024;
const REFERENCES: [&str; 3] = ["x-generation-id", "request-id", "x-request-id"];

/// A client that follows no redirect, because it would send the key and the prompt to the address
/// that the redirect names. `reqwest` takes the TLS provider of the process, and the first client
/// sets it.
pub(super) fn client() -> Result<reqwest::Client, CoreError> {
    #[expect(
        deprecated,
        reason = "ADR 0005 takes ring, as the updater does, and no provider needs post-quantum keys"
    )]
    rustls::crypto::ring::default_provider()
        .install_default()
        .unwrap_or(());
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .redirect(Policy::none())
        .no_gzip()
        .build()
        .map_err(|error| connection_error(&error))
}

pub(super) async fn run(
    http: &reqwest::Client,
    clock: &Clock,
    call: Call<'_>,
    cancel: &CancellationToken,
    report: impl FnMut(Progress<'_>),
) -> Result<Reply, Box<Failure>> {
    let mut heard = Heard::default();
    let ended = tokio::select! {
        biased;
        () = cancel.cancelled() => Err(CoreError::new(ErrorCode::Cancelled, "the run was cancelled")),
        ended = exchange(http, clock, &call, &mut heard, report) => ended,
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

/// The ids of the models that a provider lists. It asks for no work, so it costs nothing.
pub(super) async fn models(
    http: &reqwest::Client,
    clock: &Clock,
    provider: Provider,
    engine: &Engine,
    key: Option<&str>,
) -> Result<Vec<String>, CoreError> {
    let (path, base_url) = match engine {
        Engine::OpenAiChat { base_url } => ("models", base_url),
        Engine::Anthropic { base_url } => ("v1/models?limit=1000", base_url),
    };
    let request = http
        .get(under(base_url, path))
        .headers(identified(engine, key)?)
        .build()
        .map_err(|error| connection_error(&error))?;
    let read = clock.within(Deadline::LLM_IDLE, async {
        let mut response = http.execute(request).await?;
        let mut body = Vec::new();
        while let Some(bytes) = response.chunk().await? {
            body.extend_from_slice(&bytes);
            if body.len() > REPLY_LIMIT {
                break;
            }
        }
        Ok((response.status().as_u16(), body))
    });
    let (status, body) = read
        .await
        .map_err(|TimedOut| timeout("no list of models before the deadline"))?
        .map_err(|error| connection_error(&error))?;
    if body.len() > REPLY_LIMIT {
        return Err(too_large());
    }
    if status != 200 {
        return Err(errors::before_a_stream(provider, key, None, status, &body));
    }
    let listed: Listed = read_json(&body, "the list of models")?;
    Ok(listed.data.into_iter().map(|model| model.id).collect())
}

#[derive(Deserialize)]
struct Listed {
    data: Vec<ListedModel>,
}

#[derive(Deserialize)]
struct ListedModel {
    id: String,
}

/// Reads the reply up to its last event. `Ok` means that the last event came.
async fn exchange(
    http: &reqwest::Client,
    clock: &Clock,
    call: &Call<'_>,
    heard: &mut Heard,
    mut report: impl FnMut(Progress<'_>),
) -> Result<(), CoreError> {
    let request = request(http, call).inspect_err(|_| heard.reach = Reach::Refused)?;
    let first = clock.within(Deadline::LLM_FIRST_BYTE, async {
        let mut response = http.execute(request).await?;
        if let Some(reference) = REFERENCES
            .iter()
            .find_map(|name| header(response.headers(), name))
        {
            report(Progress::Reference(reference));
        }
        let piece = response.chunk().await?;
        Ok((response, piece))
    });
    let (mut response, mut piece) = first
        .await
        .map_err(|TimedOut| timeout("no first byte before the deadline"))?
        .map_err(|error: reqwest::Error| {
            if error.is_connect() {
                heard.reach = Reach::Refused;
            }
            connection_error(&error)
        })?;

    let status = response.status().as_u16();
    if status != 200 {
        heard.reach = Reach::Refused;
    }
    let content_type = header(response.headers(), CONTENT_TYPE.as_str());
    let content_type = content_type.unwrap_or("no content type");
    let encoding = header(response.headers(), CONTENT_ENCODING.as_str())
        .filter(|encoding| !encoding.eq_ignore_ascii_case("identity"));
    let streams = status == 200 && encoding.is_none() && is_event_stream(content_type);
    let kind = match encoding {
        Some(encoding) => format!("{content_type} encoded as {encoding}"),
        None => content_type.to_owned(),
    };
    heard.retry_after = header(response.headers(), RETRY_AFTER.as_str())
        .and_then(|value| retry_after(value, clock.now()));
    let mut events = Events::default();
    let mut body = Vec::new();
    let mut size = 0;
    while let Some(bytes) = piece {
        size += bytes.len();
        if size > REPLY_LIMIT {
            return Err(too_large());
        }
        if streams {
            for event in events.completed_by(&bytes) {
                if heard.event(call, &event, &mut report)? {
                    return Ok(());
                }
            }
        } else {
            body.extend_from_slice(&bytes);
        }
        piece = clock
            .within(Deadline::LLM_IDLE, response.chunk())
            .await
            .map_err(|TimedOut| timeout("the reply went silent past the deadline"))?
            .map_err(|error| connection_error(&error))?;
    }
    Err(if streams {
        CoreError::new(
            ErrorCode::Network,
            "the stream closed before its last event",
        )
    } else if status == 200 {
        errors::instead_of_a_stream(call, &kind, &body)
    } else {
        errors::before_a_stream(call.provider, call.key, Some(call.model), status, &body)
    })
}

fn request(http: &reqwest::Client, call: &Call<'_>) -> Result<Request, CoreError> {
    let messages = call.request.messages.iter().map(|message| {
        let role = match message.role {
            Role::User => "user",
            Role::Assistant => "assistant",
        };
        json!({ "role": role, "content": message.text })
    });
    let system = &call.request.system;
    let mut headers = identified(call.engine, call.key)?;
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    let (url, body) = match call.engine {
        Engine::OpenAiChat { base_url } => {
            let limit = match call.provider {
                Provider::OpenAi => "max_completion_tokens",
                _ => "max_tokens",
            };
            let system = json!({ "role": "system", "content": system });
            let messages: Value = iter::once(system).chain(messages).collect();
            let body = json!({
                "model": call.model,
                "messages": messages,
                limit: call.request.max_tokens,
                "stream": true,
                "stream_options": { "include_usage": true },
            });
            (under(base_url, "chat/completions"), body)
        }
        Engine::Anthropic { base_url } => {
            let body = json!({
                "model": call.model,
                "system": system,
                "messages": messages.collect::<Value>(),
                "max_tokens": call.request.max_tokens,
                "stream": true,
            });
            (under(base_url, "v1/messages"), body)
        }
    };
    http.post(url)
        .headers(headers)
        .body(body.to_string())
        .build()
        .map_err(|error| connection_error(&error))
}

/// The headers that say who asks, in the way of each format.
fn identified(engine: &Engine, key: Option<&str>) -> Result<HeaderMap, CoreError> {
    let mut headers = HeaderMap::new();
    match engine {
        Engine::OpenAiChat { .. } => {
            if let Some(key) = key {
                headers.insert("authorization", secret(&format!("Bearer {key}"))?);
            }
        }
        Engine::Anthropic { .. } => {
            if let Some(key) = key {
                headers.insert("x-api-key", secret(key)?);
            }
            headers.insert(
                "anthropic-version",
                HeaderValue::from_static(ANTHROPIC_VERSION),
            );
        }
    }
    Ok(headers)
}

fn under(base: &Url, path: &str) -> String {
    format!("{}/{path}", base.as_str().trim_end_matches('/'))
}

fn secret(value: &str) -> Result<HeaderValue, CoreError> {
    let mut value = HeaderValue::from_str(value).map_err(|_| {
        CoreError::new(
            ErrorCode::InvalidInput,
            "the key holds a character that no header can carry",
        )
    })?;
    value.set_sensitive(true);
    Ok(value)
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}

fn is_event_stream(content_type: &str) -> bool {
    content_type
        .split(';')
        .next()
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("text/event-stream"))
}

/// The wait that `Retry-After` asks for, as seconds or as a date. A date in the past asks for none.
fn retry_after(value: &str, now_ms: i64) -> Option<Duration> {
    if let Ok(seconds) = value.parse() {
        return Some(Duration::from_secs(seconds));
    }
    let date = httpdate::parse_http_date(value).ok()?;
    let date = date.duration_since(std::time::UNIX_EPOCH).ok()?;
    let now = Duration::from_millis(u64::try_from(now_ms).ok()?);
    Some(date.saturating_sub(now))
}

fn too_large() -> CoreError {
    let detail = format!("the reply is larger than {REPLY_LIMIT} bytes");
    CoreError::new(ErrorCode::ReplyTooLarge, detail)
}

fn timeout(detail: &str) -> CoreError {
    CoreError::new(ErrorCode::Timeout, detail)
}

/// A request that could not leave, or a connection that broke. The detail ends with the cause.
fn connection_error(error: &reqwest::Error) -> CoreError {
    let code = if error.is_builder() {
        ErrorCode::InvalidInput
    } else {
        ErrorCode::Network
    };
    let mut detail = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        detail = format!("{detail}: {error}");
        cause = error.source();
    }
    CoreError::new(code, detail)
}

/// What a stream has said so far.
#[derive(Default)]
struct Heard {
    text: String,
    model: Option<String>,
    stop: Option<String>,
    why: String,
    usage: Usage,
    messages_usage: MessagesUsage,
    retry_after: Option<Duration>,
    reach: Reach,
}

impl Heard {
    /// Takes in 1 event, and says whether it was the last one.
    fn event(
        &mut self,
        call: &Call<'_>,
        event: &[u8],
        report: &mut impl FnMut(Progress<'_>),
    ) -> Result<bool, CoreError> {
        match call.engine {
            Engine::OpenAiChat { .. } => self.chat(call, event, report),
            Engine::Anthropic { .. } => self.messages(call, event, report),
        }
    }

    fn chat(
        &mut self,
        call: &Call<'_>,
        event: &[u8],
        report: &mut impl FnMut(Progress<'_>),
    ) -> Result<bool, CoreError> {
        if event == b"[DONE]" {
            return Ok(true);
        }
        let chunk: Chunk = read(event)?;
        if let Some(usage) = chunk.usage {
            self.usage = usage.into();
        }
        if let Some(error) = chunk.error {
            return Err(errors::inside_a_stream(call, &error));
        }
        self.model = chunk.model.or(self.model.take());
        let choices = chunk
            .choices
            .ok_or_else(|| CoreError::new(ErrorCode::UnknownReply, "an event holds no choices"))?;
        for choice in choices {
            if let Some(error) = choice.error {
                return Err(errors::inside_a_stream(call, &error));
            }
            self.say(&choice.delta.content.unwrap_or_default(), report);
            let refuses = choice.delta.refusal.is_some_and(|said| !said.is_empty());
            let stop = refuses.then(|| "refusal".to_owned());
            self.stop = self.stop.take().or(stop).or(choice.finish_reason);
        }
        Ok(false)
    }

    fn messages(
        &mut self,
        call: &Call<'_>,
        event: &[u8],
        report: &mut impl FnMut(Progress<'_>),
    ) -> Result<bool, CoreError> {
        match read(event)? {
            Event::MessageStart { message } => {
                self.model = Some(message.model);
                self.count(message.usage);
            }
            Event::ContentBlockStart {
                content_block: Block::Text { text },
            }
            | Event::ContentBlockDelta {
                delta: Block::TextDelta { text },
            } => self.say(&text, report),
            Event::MessageDelta { delta, usage } => {
                self.count(usage);
                self.stop = delta.stop_reason.or(self.stop.take());
                if let Some(details) = delta.stop_details {
                    let words = [details.category, details.explanation];
                    self.why = words.into_iter().flatten().collect::<Vec<_>>().join(": ");
                }
            }
            Event::Error { error } => return Err(errors::inside_a_stream(call, &error)),
            Event::MessageStop => return Ok(true),
            Event::ContentBlockStart { .. } | Event::ContentBlockDelta { .. } | Event::Other => {}
        }
        Ok(false)
    }

    fn say(&mut self, piece: &str, report: &mut impl FnMut(Progress<'_>)) {
        if !piece.is_empty() {
            self.text.push_str(piece);
            report(Progress::Text(piece));
        }
    }

    fn count(&mut self, usage: Option<MessagesUsage>) {
        if let Some(usage) = usage {
            self.messages_usage = usage.over(self.messages_usage);
            self.usage = self.messages_usage.into();
        }
    }

    /// The complete answer, once the last event came.
    fn answer(self, call: &Call<'_>) -> Result<Reply, CoreError> {
        let unknown = |detail: String| Err(CoreError::new(ErrorCode::UnknownReply, detail));
        let stop = self.stop.as_deref().unwrap_or("no finish reason");
        if let Some(error) = errors::of_stop(call, stop, &self.why) {
            return Err(error);
        }
        if self.text.trim().is_empty() {
            let detail = format!("the reply ended with no text: {stop}");
            return Err(CoreError::new(ErrorCode::EmptyReply, detail));
        }
        if !matches!(stop, "stop" | "end_turn") {
            return unknown(format!("the reply ended with {stop}"));
        }
        let Some(model) = self.model else {
            return unknown("the reply names no model".to_owned());
        };
        Ok(Reply {
            text: self.text,
            model,
            usage: self.usage,
        })
    }
}

fn read<T: DeserializeOwned>(event: &[u8]) -> Result<T, CoreError> {
    read_json(event, "an event")
}

/// The detail of a failure says only where it is, because the reader's own message can quote the
/// answer.
fn read_json<T: DeserializeOwned>(body: &[u8], what: &str) -> Result<T, CoreError> {
    serde_json::from_slice(body).map_err(|error| {
        let detail = format!(
            "{what} has an unexpected shape: {:?} at column {} of {}",
            error.classify(),
            error.column(),
            body.len()
        );
        CoreError::new(ErrorCode::UnknownReply, detail)
    })
}

#[derive(Deserialize)]
struct Chunk {
    model: Option<String>,
    choices: Option<Vec<Choice>>,
    usage: Option<ChatUsage>,
    error: Option<Value>,
}

#[derive(Deserialize)]
struct Choice {
    delta: ChatDelta,
    finish_reason: Option<String>,
    error: Option<Value>,
}

#[derive(Deserialize)]
struct ChatDelta {
    content: Option<String>,
    refusal: Option<String>,
}

#[derive(Deserialize)]
struct ChatUsage {
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
    prompt_tokens_details: Option<PromptTokens>,
    cost: Option<f64>,
}

#[derive(Default, Deserialize)]
struct PromptTokens {
    cached_tokens: Option<u64>,
    cache_write_tokens: Option<u64>,
}

impl From<ChatUsage> for Usage {
    fn from(usage: ChatUsage) -> Self {
        let details = usage.prompt_tokens_details.unwrap_or_default();
        Self {
            tokens_in: usage.prompt_tokens,
            tokens_out: usage.completion_tokens,
            tokens_cache_read: details.cached_tokens,
            tokens_cache_write: details.cache_write_tokens,
            cost_usd: usage.cost,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Event {
    MessageStart {
        message: Start,
    },
    ContentBlockStart {
        content_block: Block,
    },
    ContentBlockDelta {
        delta: Block,
    },
    MessageDelta {
        delta: End,
        usage: Option<MessagesUsage>,
    },
    MessageStop,
    Error {
        error: Value,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Start {
    model: String,
    usage: Option<MessagesUsage>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    Text {
        text: String,
    },
    TextDelta {
        text: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct End {
    stop_reason: Option<String>,
    stop_details: Option<StopDetails>,
}

#[derive(Deserialize)]
struct StopDetails {
    category: Option<String>,
    explanation: Option<String>,
}

/// Anthropic counts the tokens of the cache apart from `input_tokens`, and reports the numbers of
/// 1 call in 2 events.
#[derive(Clone, Copy, Default, Deserialize)]
struct MessagesUsage {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    cost: Option<f64>,
}

impl MessagesUsage {
    fn over(self, earlier: Self) -> Self {
        Self {
            input_tokens: self.input_tokens.or(earlier.input_tokens),
            output_tokens: self.output_tokens.or(earlier.output_tokens),
            cache_read_input_tokens: self
                .cache_read_input_tokens
                .or(earlier.cache_read_input_tokens),
            cache_creation_input_tokens: self
                .cache_creation_input_tokens
                .or(earlier.cache_creation_input_tokens),
            cost: self.cost.or(earlier.cost),
        }
    }
}

impl From<MessagesUsage> for Usage {
    fn from(usage: MessagesUsage) -> Self {
        let cached = [
            usage.cache_read_input_tokens,
            usage.cache_creation_input_tokens,
        ];
        let whole_prompt = |input| {
            cached
                .into_iter()
                .flatten()
                .fold(input, u64::saturating_add)
        };
        Self {
            tokens_in: usage.input_tokens.map(whole_prompt),
            tokens_out: usage.output_tokens,
            tokens_cache_read: usage.cache_read_input_tokens,
            tokens_cache_write: usage.cache_creation_input_tokens,
            cost_usd: usage.cost,
        }
    }
}
