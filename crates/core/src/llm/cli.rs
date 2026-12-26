//! A call to a model through the candidate's own `claude`, on the plan that it is signed in to
//! (`coding-agent/specs/03-llm.md` section 5.1). A posting is text that anyone can write, and it can ask
//! a tool to run a command. So `claude` runs with its own tools off.

use std::ops::ControlFlow;
use std::time::Duration;

use serde_json::Value;

use super::gate::USED_UP;
use super::http::{Heard, read};
use super::tools::{End, Installed, PROGRAM, SYSTEM_FILE, Start};
use super::{Call, Message, Progress, Reach, Request, Role, Usage};
use crate::clock::{Clock, Deadline};
use crate::error::{CoreError, DETAIL_LIMIT, ErrorCode};

/// This many letters and digits in a row, in the request and in an error, make the error a quote.
const QUOTE: usize = 16;

/// Asks `claude` for 1 answer. `Ok` means that its last event came.
pub(super) async fn exchange(
    clock: &Clock,
    tool: &Installed,
    call: &Call<'_>,
    heard: &mut Heard,
    mut report: impl FnMut(Progress<'_>),
) -> Result<(), CoreError> {
    let hear = |line: &[u8]| event(&read(line)?, call, heard, clock.now(), &mut report);
    let end = tool.within(clock, Deadline::CLI_CALL, start(call), hear);
    match end.await? {
        End::Said(()) => Ok(()),
        End::Quit(quit) => {
            let said = unless_quoted(quit.complaint(), call.request);
            let why = format!("it ended with {:?} and no answer: {said}", quit.code);
            Err(failure(ErrorCode::UnknownReply, &why))
        }
    }
}

/// `--tools ""` turns the tools of `claude` off, by its own help. The flags after it leave out the servers
/// of the candidate's own `claude`, its hold on their Chrome, its settings files and its commands. Each of
/// them could start a program or act on a page.
fn start(call: &Call<'_>) -> Start {
    let args = [
        "-p",
        "--model",
        call.model,
        "--output-format",
        "stream-json",
        "--verbose",
        "--system-prompt-file",
        SYSTEM_FILE,
        "--tools",
        "",
        "--strict-mcp-config",
        "--no-chrome",
        "--setting-sources",
        "",
        "--disable-slash-commands",
        "--max-turns",
        "1",
        "--no-session-persistence",
    ];
    Start {
        args: args.map(str::to_owned).into(),
        system: Some(call.request.system.clone()),
        input: prompt(&call.request.messages),
    }
}

/// `claude` takes 1 text, so a talk of many turns names who said what.
fn prompt(messages: &[Message]) -> String {
    if let [only] = messages {
        return only.text.clone();
    }
    let turns = messages.iter().map(|message| {
        let who = match message.role {
            Role::User => "User",
            Role::Assistant => "Assistant",
        };
        format!("{who}:\n{}", message.text)
    });
    turns.collect::<Vec<_>>().join("\n\n")
}

fn event(
    event: &Value,
    call: &Call<'_>,
    heard: &mut Heard,
    now_ms: i64,
    report: &mut impl FnMut(Progress<'_>),
) -> Result<ControlFlow<()>, CoreError> {
    let subtype = event["subtype"].as_str();
    let kind = event["type"].as_str();
    match kind.ok_or_else(|| failure(ErrorCode::UnknownReply, "an event names no kind"))? {
        "system" if subtype == Some("init") => starts_on_the_plan(event)?,
        "system" if subtype == Some("api_retry") && event["error_status"].is_null() => {
            return Err(failure(ErrorCode::Network, "it lost the network"));
        }
        "rate_limit_event" => limits(&event["rate_limit_info"], call, heard, now_ms, report)?,
        "assistant" => {
            heard.model = event["message"]["model"].as_str().map(str::to_owned);
            heard.why = event["error"].as_str().unwrap_or_default().to_owned();
        }
        "result" => {
            count(event, &mut heard.usage);
            heard.reach = Reach::Whole;
            let text = event["result"].as_str().unwrap_or_default();
            if event["is_error"] == true || subtype != Some("success") {
                let status = &event["api_error_status"];
                let said = unless_quoted(text, call.request);
                let why = format!("{} {status} {said}", heard.why);
                return Err(failure(code_of(&heard.why, status), &why));
            }
            heard.say(text, report);
            heard.stop = event["stop_reason"].as_str().map(str::to_owned);
            return Ok(ControlFlow::Break(()));
        }
        _ => {}
    }
    Ok(ControlFlow::Continue(()))
}

/// Anthropic's `@anthropic-ai/claude-agent-sdk` types `apiKeySource` as `none` for a sign-in on a plan, and
/// as the place of the key for every other one.
fn starts_on_the_plan(init: &Value) -> Result<(), CoreError> {
    match init["apiKeySource"].as_str() {
        None | Some("none") => Ok(()),
        Some(source) => {
            let why = format!("it pays by the API key of {source}");
            Err(failure(ErrorCode::CliStartedOnKey, &why))
        }
    }
}

/// A plan that is used up ends the call, unless the account pays for extra usage and the user allowed the
/// app to use it. Then `claude` goes on, and the call costs money. `claude` can name a reset of the extra
/// usage itself, and that says nothing of the plan's.
fn limits(
    info: &Value,
    call: &Call<'_>,
    heard: &mut Heard,
    now_ms: i64,
    report: &mut impl FnMut(Progress<'_>),
) -> Result<(), CoreError> {
    let is_used_up = info["status"] == "rejected";
    let sells_more = matches!(
        info["overageStatus"].as_str(),
        Some("allowed" | "allowed_warning")
    );
    let is_of_the_extra = info["rateLimitType"] == "overage";
    let pays_extra = (is_used_up && sells_more)
        || info["isUsingOverage"] == true
        || info["overageInUse"] == true
        || is_of_the_extra;
    let resets = info["resetsAt"].as_i64().filter(|_| !is_of_the_extra);
    let resets_in = resets.and_then(|resets| wait(resets.checked_mul(1_000)?, now_ms));
    if pays_extra && !heard.usage.pays_extra {
        heard.usage.pays_extra = true;
        report(Progress::PaysExtra(resets_in));
    }
    let (code, why) = match (is_used_up, pays_extra) {
        (_, true) if !call.may_pay_extra => (ErrorCode::ExtraUsageOff, USED_UP),
        (true, _) if !sells_more => (ErrorCode::QuotaExceeded, "the plan is used up"),
        _ => return Ok(()),
    };
    heard.reach = Reach::Refused;
    heard.retry_after = resets_in;
    Err(failure(code, why))
}

/// The names of `SDKAssistantMessageError` in Anthropic's own `@anthropic-ai/claude-agent-sdk`. The status
/// of the server says the rest.
fn code_of(error: &str, status: &Value) -> ErrorCode {
    match (error, status.as_u64()) {
        ("authentication_failed" | "oauth_org_not_allowed", _) => ErrorCode::AuthFailed,
        ("billing_error", _) => ErrorCode::CreditsOut,
        ("rate_limit", _) => ErrorCode::RateLimited,
        ("overloaded" | "server_error", _) => ErrorCode::ProviderError,
        ("model_not_found", _) => ErrorCode::ModelUnavailable,
        ("max_output_tokens", _) => ErrorCode::ReplyCut,
        ("invalid_request", _) | (_, Some(400)) => ErrorCode::BadRequest,
        (_, Some(401)) => ErrorCode::AuthFailed,
        (_, Some(402)) => ErrorCode::CreditsOut,
        (_, Some(404)) => ErrorCode::ModelUnavailable,
        (_, Some(429)) => ErrorCode::RateLimited,
        (_, Some(500..=599)) => ErrorCode::ProviderError,
        _ => ErrorCode::UnknownReply,
    }
}

/// The tokens of every model, because `claude` makes side calls to a small one. Its dollars count only for
/// a call that the plan does not cover.
fn count(result: &Value, usage: &mut Usage) {
    let sum = |field: &str| {
        let models = result["modelUsage"].as_object().into_iter().flatten();
        models
            .filter_map(|(_, used)| used[field].as_u64())
            .reduce(u64::saturating_add)
    };
    let (read, written) = (sum("cacheReadInputTokens"), sum("cacheCreationInputTokens"));
    let cached = read.unwrap_or(0).saturating_add(written.unwrap_or(0));
    let usd = result["total_cost_usd"].as_f64();
    *usage = Usage {
        tokens_in: sum("inputTokens").map(|input| input.saturating_add(cached)),
        tokens_out: sum("outputTokens"),
        tokens_cache_read: read,
        tokens_cache_write: written,
        cost_usd: usd.filter(|_| usage.pays_extra),
        pays_extra: usage.pays_extra,
    };
}

/// The words of `claude` for the detail of an error, unless they repeat a part of the request. The app
/// keeps that detail, and a request holds the candidate's resume.
fn unless_quoted<'a>(said: &'a str, request: &Request) -> &'a str {
    let end = said.char_indices().nth(DETAIL_LIMIT);
    let shown = letters(&said[..end.map_or(said.len(), |(end, _)| end)]);
    let messages = request.messages.iter().map(|message| &message.text);
    let asked: Vec<String> = messages
        .chain([&request.system])
        .map(|text| letters(text).into_iter().collect())
        .collect();
    let is_quote = shown.windows(QUOTE).any(|run| {
        let run: String = run.iter().collect();
        asked.iter().any(|text| text.contains(&run))
    });
    match is_quote {
        true => "it quotes the request, so its words are left out",
        false => said,
    }
}

fn letters(text: &str) -> Vec<char> {
    let kept = text.chars().filter(|letter| letter.is_alphanumeric());
    kept.flat_map(char::to_lowercase).collect()
}

fn failure(code: ErrorCode, why: &str) -> CoreError {
    CoreError::new(code, format!("{PROGRAM}: {why}"))
}

fn wait(until_ms: i64, now_ms: i64) -> Option<Duration> {
    let wait = until_ms.checked_sub(now_ms)?;
    u64::try_from(wait).ok().map(Duration::from_millis)
}
