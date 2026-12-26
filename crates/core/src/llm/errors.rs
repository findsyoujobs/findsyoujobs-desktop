//! Sorts a provider's reply into an error code by what its body says, by the tables of
//! `coding-agent/specs/03-llm.md` section 5.4. The first row that matches wins.

use serde_json::Value;

use super::{Call, Provider};
use crate::error::{CoreError, ErrorCode};

/// A reply with a status other than 200.
pub(super) fn before_a_stream(
    provider: Provider,
    key: Option<&str>,
    model: Option<&str>,
    status: u16,
    body: &[u8],
) -> CoreError {
    let error = error_in(body).unwrap_or_default();
    let named = match provider {
        Provider::OpenRouter => open_router(status, &error),
        Provider::Anthropic => anthropic(status, &error),
        Provider::OpenAi => open_ai(status, &error),
        Provider::Zai | Provider::ZaiCoding => zai(status, &error),
        Provider::OpenCode => open_code(status, &error),
        Provider::Google | Provider::Xai => google_or_xai(status, &error),
        Provider::Local | Provider::Claude | Provider::Codex | Provider::Agy | Provider::Grok => {
            None
        }
    };
    let code = named.unwrap_or_else(|| any(model, status, &error));
    let words = match error {
        Value::Null => String::from_utf8_lossy(body).into_owned(),
        error => words(&error),
    };
    failure(key, code, &format!("{status} {words}"))
}

/// A reply with status 200 that is no stream of events. Its body can be an answer, so the detail
/// quotes it only when it is a web page, such as a proxy's sign-in.
pub(super) fn instead_of_a_stream(call: &Call<'_>, content_type: &str, body: &[u8]) -> CoreError {
    if let Some(error) = error_in(body) {
        return inside_a_stream(call, &error);
    }
    let mut detail = format!(
        "200 with {content_type} and no stream, {} bytes",
        body.len()
    );
    if body.trim_ascii_start().starts_with(b"<") {
        detail = format!("{detail}: {}", String::from_utf8_lossy(body));
    }
    failure(call.key, ErrorCode::UnknownReply, &detail)
}

/// An `error` object inside a reply with status 200.
pub(super) fn inside_a_stream(call: &Call<'_>, error: &Value) -> CoreError {
    let code = match call.provider {
        Provider::OpenRouter => match error_type(error) {
            Some("content_policy_violation" | "refusal") => ErrorCode::RefusedContent,
            Some("rate_limit_exceeded") => ErrorCode::RateLimited,
            Some("provider_overloaded" | "provider_unavailable" | "server") => {
                ErrorCode::ProviderError
            }
            Some("timeout") => ErrorCode::Timeout,
            _ => ErrorCode::UnknownReply,
        },
        Provider::Anthropic => match error["type"].as_str() {
            Some("overloaded_error" | "api_error") => ErrorCode::ProviderError,
            _ => ErrorCode::UnknownReply,
        },
        _ => ErrorCode::UnknownReply,
    };
    failure(
        call.key,
        code,
        &format!("inside the stream: {}", words(error)),
    )
}

/// The error behind a stop reason that the tables name.
pub(super) fn of_stop(call: &Call<'_>, reason: &str, why: &str) -> Option<CoreError> {
    let code = match (call.provider, reason) {
        (_, "length" | "model_context_window_exceeded" | "max_tokens") => {
            let detail = format!(
                "the {} reply stopped at {reason}, with an output limit of {} tokens",
                call.request.kind.name(),
                call.request.max_tokens
            );
            return Some(failure(call.key, ErrorCode::ReplyCut, &detail));
        }
        (_, "refusal" | "content_filter") | (Provider::Zai | Provider::ZaiCoding, "sensitive") => {
            ErrorCode::RefusedContent
        }
        (Provider::Zai | Provider::ZaiCoding, "network_error") => ErrorCode::ProviderError,
        _ => return None,
    };
    let detail = format!("the reply stopped at {reason} {why}");
    Some(failure(call.key, code, detail.trim_end()))
}

/// The `error` of a body, which can be the only item of a list.
fn error_in(body: &[u8]) -> Option<Value> {
    let mut body: Value = serde_json::from_slice(body).ok()?;
    let object = match &mut body {
        Value::Array(items) => items.first_mut()?,
        body => body,
    };
    let error = object.get_mut("error")?.take();
    (!error.is_null()).then_some(error)
}

fn open_router(status: u16, error: &Value) -> Option<ErrorCode> {
    let blocked = || {
        error["metadata"]["reasons"].is_array()
            || message(error).is_some_and(|message| message.starts_with("Request blocked"))
            || matches!(
                error_type(error),
                Some("content_policy_violation" | "refusal")
            )
    };
    match (status, error["metadata"]["limit_source"].as_str()) {
        (401, _) if error["code"] == 401 || error["type"] == "authentication_error" => {
            Some(ErrorCode::AuthFailed)
        }
        (
            402 | 403,
            Some(
                "openrouter_key_limit"
                | "openrouter_guardrail_budget"
                | "openrouter_workspace_budget",
            ),
        ) => Some(ErrorCode::KeyLimit),
        (402, Some("openrouter_in_flight_budget")) => Some(ErrorCode::RateLimited),
        (402, None) if error.is_object() => Some(ErrorCode::CreditsOut),
        (403, _) if blocked() => Some(ErrorCode::RefusedContent),
        _ => None,
    }
}

fn anthropic(status: u16, error: &Value) -> Option<ErrorCode> {
    match (status, error["type"].as_str()?) {
        (401, "authentication_error") => Some(ErrorCode::AuthFailed),
        (402, "billing_error") => Some(ErrorCode::CreditsOut),
        (429, _) if error["details"]["error_code"] == "enforced_spend_limit_reached" => {
            Some(ErrorCode::KeyLimit)
        }
        (403, "permission_error") => Some(ErrorCode::BadRequest),
        _ => None,
    }
}

fn open_ai(status: u16, error: &Value) -> Option<ErrorCode> {
    match (status, error["code"].as_str()?) {
        (401, "invalid_api_key") => Some(ErrorCode::AuthFailed),
        (
            429,
            "api_key_spend_limit_exceeded"
            | "project_spend_limit_exceeded"
            | "organization_spend_limit_exceeded",
        ) => Some(ErrorCode::KeyLimit),
        (429, "credit_balance_exhausted") => Some(ErrorCode::CreditsOut),
        (429, "organization_usage_limit_exceeded") => Some(ErrorCode::QuotaExceeded),
        (429, _) if error["type"] == "insufficient_quota" => Some(ErrorCode::UnknownReply),
        (404, "model_not_found") => Some(ErrorCode::ModelUnavailable),
        _ => None,
    }
}

/// Z.ai's own code is in `code` on `/chat/completions` and in `type` on Messages, as a string or as
/// a number.
fn zai(status: u16, error: &Value) -> Option<ErrorCode> {
    let number = |field: &Value| match field {
        Value::String(code) => code.parse().ok(),
        field => field.as_u64(),
    };
    let code = number(&error["code"]).or_else(|| number(&error["type"]))?;
    Some(match (status, code) {
        (401, 1000 | 1001 | 1003) => ErrorCode::AuthFailed,
        (_, 1113 | 1309 | 1314) => ErrorCode::CreditsOut,
        (_, 1308 | 1310 | 1313 | 1316..=1321) => ErrorCode::QuotaExceeded,
        (_, 1302) => ErrorCode::RateLimited,
        (_, 1301) => ErrorCode::RefusedContent,
        (_, 1210 | 1212..=1215 | 1220..=1222 | 1261) => ErrorCode::BadRequest,
        (_, 1211 | 1311) => ErrorCode::ModelUnavailable,
        (_, 1200 | 1230 | 1234 | 1305) => ErrorCode::ProviderError,
        _ => ErrorCode::UnknownReply,
    })
}

/// Both refuse a key with status 400 too, so the words of the message tell it from a bad request.
fn google_or_xai(status: u16, error: &Value) -> Option<ErrorCode> {
    let is_the_key = message(error).is_some_and(|message| message.contains("API key"));
    match status {
        401 => Some(ErrorCode::AuthFailed),
        400 | 403 if is_the_key => Some(ErrorCode::AuthFailed),
        402 => Some(ErrorCode::CreditsOut),
        _ => None,
    }
}

fn open_code(status: u16, error: &Value) -> Option<ErrorCode> {
    (status == 401 && error["type"] == "authentication_error").then_some(ErrorCode::AuthFailed)
}

fn any(model: Option<&str>, status: u16, error: &Value) -> ErrorCode {
    let says = |words: &str| message(error).is_some_and(|message| message.contains(words));
    match status {
        404 if model.is_some_and(says) => ErrorCode::ModelUnavailable,
        400 if says("is not a valid model ID") => ErrorCode::ModelUnavailable,
        429 => ErrorCode::RateLimited,
        500..=599 => ErrorCode::ProviderError,
        400 => ErrorCode::BadRequest,
        _ => ErrorCode::UnknownReply,
    }
}

fn message(error: &Value) -> Option<&str> {
    error["message"].as_str().or(error.as_str())
}

/// OpenRouter's own name for an error, in `metadata` on `/chat/completions` and beside the message
/// on Messages.
fn error_type(error: &Value) -> Option<&str> {
    error["metadata"]["error_type"]
        .as_str()
        .or(error["error_type"].as_str())
}

/// The provider's names for the error, its message and a moderator's reasons. The other fields stay
/// out, because `flagged_input` and `patterns` can quote the prompt.
fn words(error: &Value) -> String {
    let mut words = Vec::new();
    words.extend(error["code"].as_str());
    words.extend(error["type"].as_str());
    words.extend(error_type(error));
    words.push(message(error).unwrap_or("with no message"));
    if let Some(reasons) = error["metadata"]["reasons"].as_array() {
        words.extend(reasons.iter().filter_map(Value::as_str));
    }
    words.join(" ")
}

/// Hides the key, because a provider can repeat it in its message.
fn failure(key: Option<&str>, code: ErrorCode, detail: &str) -> CoreError {
    match key {
        Some(key) if !key.is_empty() => CoreError::new(code, detail.replace(key, "[the key]")),
        _ => CoreError::new(code, detail),
    }
}
