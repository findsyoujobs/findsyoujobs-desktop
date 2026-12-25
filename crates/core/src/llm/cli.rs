//! A call to a model through one of the candidate's own command-line tools, on the plan that the tool
//! is signed in to (`coding-agent/specs/03-llm.md` section 5.1). A posting is text that anyone can
//! write, and it can ask a tool to run a command. So the app ends a tool that starts to act, and uses
//! nothing it said.

use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_store::new_id;
use serde_json::{Value, json};
use tokio::runtime::Handle;

use super::http::{Heard, read};
use super::tools::{End, Installed, SYSTEM_FILE, SignIn, Start, Tool};
use super::{Call, Message, Progress, Role, Usage};
use crate::clock::{Clock, Deadline};
use crate::error::{CoreError, ErrorCode};

/// The last word of a tool.
enum Last {
    Answer,
    /// Why there is none, in the tool's own words.
    Failed(String),
}

type Heed = Result<ControlFlow<Last>, CoreError>;

const GO_ON: Heed = Ok(ControlFlow::Continue(()));

/// Asks the tool for 1 answer. `Ok` means that its last event came.
pub(super) async fn exchange(
    clock: &Arc<Clock>,
    tool: &Installed,
    call: &Call<'_>,
    heard: &mut Heard,
    mut report: impl FnMut(Progress<'_>),
) -> Result<(), CoreError> {
    let mut talk = Talk {
        clock,
        tool,
        id: None,
    };
    if tool.tool == Tool::Grok {
        talk.named(&new_id(), &mut report);
    }
    let start = start(tool.tool, call, talk.id.as_deref());
    let hear = |line: &[u8]| {
        let event = read(line)?;
        match tool.tool {
            Tool::Claude => claude(&event, heard, clock.now(), &mut report),
            Tool::Codex => codex(&event, heard, &mut report),
            Tool::Agy => agy(&event, heard, &mut talk, &mut report),
            Tool::Grok => grok(&event, heard, &mut report),
        }
    };
    let why = match tool.within(clock, Deadline::CLI_CALL, start, hear).await? {
        End::Said(Last::Answer) => {
            heard.model.get_or_insert_with(|| call.model.to_owned());
            return Ok(());
        }
        End::Said(Last::Failed(why)) => why,
        End::Quit(quit) => format!(
            "it ended with {:?} and no answer: {}",
            quit.code,
            quit.complaint()
        ),
    };
    let code = cause(clock, tool, code_in(&why), heard).await;
    Err(failure(tool.tool, code, &why))
}

fn start(tool: Tool, call: &Call<'_>, talk: Option<&str>) -> Start {
    let system = call.request.system.clone();
    let prompt = prompt(&call.request.messages);
    let both = |system: &str, prompt: &str| format!("{system}\n\n{prompt}");
    let model = call.model;
    let (args, system, input) = match tool {
        Tool::Claude => (
            vec![
                "-p",
                "--model",
                model,
                "--output-format",
                "stream-json",
                "--verbose",
                "--system-prompt-file",
                SYSTEM_FILE,
                "--tools",
                "",
                "--strict-mcp-config",
                "--setting-sources",
                "",
                "--disable-slash-commands",
                "--max-turns",
                "1",
                "--no-session-persistence",
            ],
            Some(system),
            prompt,
        ),
        Tool::Codex => (
            vec![
                "exec",
                "--json",
                "--ephemeral",
                "--sandbox",
                "read-only",
                "--skip-git-repo-check",
                "--ignore-user-config",
                "--ignore-rules",
                "-m",
                model,
                "-",
            ],
            None,
            both(&system, &prompt),
        ),
        Tool::Agy => {
            let content = both(&system, &prompt);
            let turn =
                json!({ "event": "user", "message": { "role": "user", "content": content } });
            (
                vec![
                    "--input-format",
                    "stream-json",
                    "--output-format",
                    "stream-json",
                    "--model",
                    model,
                    "--sandbox",
                    "--no-server",
                    "--disable-slash-commands",
                    "-p=",
                ],
                None,
                format!("{turn}\n"),
            )
        }
        Tool::Grok => (
            vec![
                "-p",
                "--model",
                model,
                "--output-format",
                "streaming-json",
                "--system-prompt-file",
                SYSTEM_FILE,
                "--session-id",
                talk.unwrap_or_default(),
                "--verbatim",
                "--disable-web-search",
                "--no-subagents",
                "--no-memory",
                "--no-plan",
                "--no-auto-update",
                "--sandbox",
                "read-only",
            ],
            Some(system),
            prompt,
        ),
    };
    Start {
        args: args.into_iter().map(str::to_owned).collect(),
        system,
        input,
        stays_open: false,
    }
}

/// A tool takes 1 text, so a talk of many turns names who said what.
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

fn claude(
    event: &Value,
    heard: &mut Heard,
    now_ms: i64,
    report: &mut impl FnMut(Progress<'_>),
) -> Heed {
    let subtype = event["subtype"].as_str();
    match kind(event, "type")? {
        "rate_limit_event" if event["rate_limit_info"]["status"] == "rejected" => {
            let resets = event["rate_limit_info"]["resetsAt"].as_i64();
            heard.retry_after = resets.and_then(|resets| wait(resets.checked_mul(1_000)?, now_ms));
            let why = "the plan is used up";
            Err(failure(Tool::Claude, ErrorCode::QuotaExceeded, why))
        }
        "system" if subtype == Some("api_retry") && event["error_status"].is_null() => {
            Err(lost_network(Tool::Claude))
        }
        "assistant" => {
            heard.model = event["message"]["model"].as_str().map(str::to_owned);
            heard.why = event["error"].as_str().unwrap_or_default().to_owned();
            GO_ON
        }
        "result" => {
            heard.usage = usage_of_claude(&event["modelUsage"]);
            let text = event["result"].as_str().unwrap_or_default();
            if event["is_error"] == true || subtype != Some("success") {
                let why = format!("{} {} {text}", heard.why, event["api_error_status"]);
                return match code_of_claude(&heard.why) {
                    Some(code) => Err(failure(Tool::Claude, code, &why)),
                    None => failed(&why),
                };
            }
            heard.say(text, report);
            heard.stop = event["stop_reason"].as_str().map(str::to_owned);
            Ok(ControlFlow::Break(Last::Answer))
        }
        _ => GO_ON,
    }
}

/// The names of `SDKAssistantMessageError` in Anthropic's own `@anthropic-ai/claude-agent-sdk`. The
/// status in the result says the rest.
fn code_of_claude(error: &str) -> Option<ErrorCode> {
    Some(match error {
        "authentication_failed" | "oauth_org_not_allowed" => ErrorCode::AuthFailed,
        "billing_error" => ErrorCode::CreditsOut,
        "rate_limit" => ErrorCode::RateLimited,
        "overloaded" | "server_error" => ErrorCode::ProviderError,
        "model_not_found" => ErrorCode::ModelUnavailable,
        "max_output_tokens" => ErrorCode::ReplyCut,
        "invalid_request" => ErrorCode::BadRequest,
        _ => return None,
    })
}

/// The tokens of every model, because `claude` makes side calls to a small one.
fn usage_of_claude(models: &Value) -> Usage {
    let sum = |field: &str| {
        let models = models.as_object().into_iter().flatten();
        models
            .filter_map(|(_, used)| used[field].as_u64())
            .reduce(u64::saturating_add)
    };
    let (read, written) = (sum("cacheReadInputTokens"), sum("cacheCreationInputTokens"));
    let cached = read.unwrap_or(0).saturating_add(written.unwrap_or(0));
    Usage {
        tokens_in: sum("inputTokens").map(|input| input.saturating_add(cached)),
        tokens_out: sum("outputTokens"),
        tokens_cache_read: read,
        tokens_cache_write: written,
        cost_usd: None,
    }
}

fn codex(event: &Value, heard: &mut Heard, report: &mut impl FnMut(Progress<'_>)) -> Heed {
    let message = event["message"].as_str().unwrap_or_default();
    match kind(event, "type")? {
        "item.started" | "item.completed" => match kind(&event["item"], "type")? {
            "agent_message" => {
                heard.text = event["item"]["text"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                GO_ON
            }
            "reasoning" | "error" => GO_ON,
            act => Err(acted(Tool::Codex, act)),
        },
        "turn.completed" => {
            let used = |field: &str| event["usage"][field].as_u64();
            heard.usage = Usage {
                tokens_in: used("input_tokens"),
                tokens_out: used("output_tokens"),
                tokens_cache_read: used("cached_input_tokens"),
                tokens_cache_write: used("cache_write_input_tokens"),
                cost_usd: None,
            };
            let text = std::mem::take(&mut heard.text);
            whole(heard, &text, report)
        }
        "error" if message.contains("waiting for network") => Err(lost_network(Tool::Codex)),
        "error" if message.starts_with("Reconnecting") => GO_ON,
        "error" => failed(message),
        "turn.failed" => failed(event["error"]["message"].as_str().unwrap_or_default()),
        _ => GO_ON,
    }
}

fn agy(
    event: &Value,
    heard: &mut Heard,
    talk: &mut Talk<'_>,
    report: &mut impl FnMut(Progress<'_>),
) -> Heed {
    match kind(event, "event")? {
        "init" => {
            if let Some(id) = event["conversation_id"].as_str() {
                talk.named(id, report);
            }
            GO_ON
        }
        "step_update" if event["step_update"]["step_type"] == "tool" => {
            Err(acted(Tool::Agy, "a tool"))
        }
        "result" => {
            let result = &event["result"];
            let used = |field: &str| result["usage"][field].as_u64();
            heard.usage = Usage {
                tokens_in: used("input_tokens"),
                tokens_out: used("output_tokens"),
                tokens_cache_read: used("cache_read_tokens"),
                tokens_cache_write: None,
                cost_usd: None,
            };
            if result["status"] != "SUCCESS" {
                return failed(result["error"].as_str().unwrap_or_default());
            }
            whole(
                heard,
                result["response"].as_str().unwrap_or_default(),
                report,
            )
        }
        _ => GO_ON,
    }
}

fn grok(event: &Value, heard: &mut Heard, report: &mut impl FnMut(Progress<'_>)) -> Heed {
    match kind(event, "type")? {
        "text" => {
            heard.say(event["data"].as_str().unwrap_or_default(), report);
            GO_ON
        }
        "tool_call" => Err(acted(Tool::Grok, "a tool")),
        "end" => {
            heard.count(serde_json::from_value(event["usage"].clone()).ok());
            heard.stop = event["stopReason"].as_str().map(str::to_owned);
            Ok(ControlFlow::Break(Last::Answer))
        }
        "error" => failed(event["message"].as_str().unwrap_or_default()),
        _ => GO_ON,
    }
}

fn kind<'a>(event: &'a Value, field: &str) -> Result<&'a str, CoreError> {
    let kind = event[field].as_str();
    kind.ok_or_else(|| CoreError::new(ErrorCode::UnknownReply, "an event names no kind"))
}

fn whole(heard: &mut Heard, text: &str, report: &mut impl FnMut(Progress<'_>)) -> Heed {
    heard.say(text, report);
    heard.stop = Some("stop".to_owned());
    Ok(ControlFlow::Break(Last::Answer))
}

fn failed(why: &str) -> Heed {
    Ok(ControlFlow::Break(Last::Failed(why.to_owned())))
}

fn failure(tool: Tool, code: ErrorCode, why: &str) -> CoreError {
    CoreError::new(code, format!("{}: {why}", tool.program()))
}

fn lost_network(tool: Tool) -> CoreError {
    failure(tool, ErrorCode::Network, "it lost the network")
}

fn acted(tool: Tool, act: &str) -> CoreError {
    let why = format!("it started {act}, so the app ended it");
    failure(tool, ErrorCode::UnknownReply, &why)
}

/// No tool but `claude` names its errors by a code, so this looks for the status of the server.
fn code_in(why: &str) -> ErrorCode {
    if why.contains("usage limit") {
        return ErrorCode::QuotaExceeded;
    }
    let mut words = why.split(|letter: char| !letter.is_ascii_alphanumeric());
    let code = words.find_map(|word| match word {
        "400" => Some(ErrorCode::BadRequest),
        "401" => Some(ErrorCode::AuthFailed),
        "402" => Some(ErrorCode::CreditsOut),
        "404" => Some(ErrorCode::ModelUnavailable),
        "429" => Some(ErrorCode::RateLimited),
        "500" | "502" | "503" | "504" | "529" => Some(ErrorCode::ProviderError),
        _ => None,
    });
    code.unwrap_or(ErrorCode::UnknownReply)
}

/// A tool's own words rarely say that nobody is signed in or that the plan is used up, so the app
/// asks its free commands. If they fail too, the first failure stands.
async fn cause(clock: &Clock, tool: &Installed, code: ErrorCode, heard: &mut Heard) -> ErrorCode {
    let asked = async {
        if code == ErrorCode::UnknownReply && tool.sign_in(clock).await? == SignIn::Nobody {
            return Ok(ErrorCode::AuthFailed);
        }
        if !matches!(code, ErrorCode::UnknownReply | ErrorCode::QuotaExceeded) {
            return Ok(code);
        }
        let Some(resets) = tool.resets_at(clock).await? else {
            return Ok(code);
        };
        heard.retry_after = wait(resets, clock.now());
        Ok::<_, CoreError>(ErrorCode::QuotaExceeded)
    };
    asked.await.unwrap_or_else(|error| {
        eprintln!(
            "{} did not say why a call failed: {error}",
            tool.tool.program()
        );
        code
    })
}

fn wait(until_ms: i64, now_ms: i64) -> Option<Duration> {
    let wait = until_ms.checked_sub(now_ms)?;
    u64::try_from(wait).ok().map(Duration::from_millis)
}

/// The talk that `agy` and `grok` save of each call. The app deletes it once the tool has ended,
/// however the call ended, so the candidate never finds it among their own.
struct Talk<'a> {
    clock: &'a Arc<Clock>,
    tool: &'a Installed,
    id: Option<String>,
}

impl Talk<'_> {
    fn named(&mut self, id: &str, report: &mut impl FnMut(Progress<'_>)) {
        report(Progress::Reference(id));
        self.id = Some(id.to_owned());
    }
}

impl Drop for Talk<'_> {
    fn drop(&mut self) {
        let Some(id) = self.id.take() else { return };
        let (clock, tool) = (Arc::clone(self.clock), self.tool.clone());
        let deleted = async move {
            let args: &[&str] = match tool.tool {
                Tool::Agy => &["conversations", "clean", "--yes", &id],
                _ => &["sessions", "delete", &id],
            };
            let name = tool.tool.program();
            match tool.ask(&clock, args).await {
                Ok(quit) if quit.code == Some(0) => {}
                Ok(quit) => eprintln!("{name} kept the talk {id}: {}", quit.complaint()),
                Err(error) => eprintln!("{name} kept the talk {id}: {error}"),
            }
        };
        match Handle::try_current() {
            Ok(runtime) => drop(runtime.spawn(deleted)),
            Err(error) => eprintln!("a talk was not deleted: {error}"),
        }
    }
}
