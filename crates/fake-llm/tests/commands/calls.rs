//! 1 call to a model through each tool: what the tool is given, and what each of its ends means.

use std::env;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::llm::{Role, Usage};
use serde_json::{Value, json};

use crate::rig::{
    ALL, Grandchild, MODEL, Outcome, PROMPT, REPLY, Rig, START, SYSTEM, agy_usage, answer, call,
    call_word, has, lines, plays, signed_out, soon,
};

const KEYS: [&str; 8] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "OPENAI_API_KEY",
    "CODEX_API_KEY",
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
    "XAI_API_KEY",
    "GROK_API_KEY",
];

fn used(tokens_in: u64, tokens_out: u64, read: u64, written: Option<u64>) -> Usage {
    Usage {
        tokens_in: Some(tokens_in),
        tokens_out: Some(tokens_out),
        tokens_cache_read: Some(read),
        tokens_cache_write: written,
        cost_usd: None,
    }
}

#[tokio::test]
async fn r3_4_each_tool_answers_from_an_empty_folder_and_gets_the_prompt_on_standard_input()
-> Outcome {
    let rig = Rig::new()?;
    for (name, ..) in ALL {
        let good = call(name, &lines(&answer(name, REPLY)));
        rig.folder.install(name, &plays(name, good))?;
        let reply = soon(rig.ask(name))
            .await??
            .map_err(|failure| failure.error)?;
        assert_eq!(reply.text, REPLY, "{name}");
        let (model, usage) = match name {
            "claude" => ("the-model-20261001", used(2_117, 20, 7, Some(939))),
            "codex" => (MODEL, used(15_692, 5, 7_296, Some(0))),
            "agy" => (MODEL, used(22_902, 24, 0, None)),
            _ => (MODEL, used(815, 45, 3, Some(0))),
        };
        assert_eq!(reply.model, model, "{name}");
        assert_eq!(reply.usage, usage, "{name}");

        let start = rig.folder.started(name, call_word(name)).await?;
        let args = start["args"].to_string();
        assert!(!args.contains(PROMPT) && !args.contains(SYSTEM), "{args}");
        assert!(has(&start, MODEL), "{args}");
        let input = start["input"].as_str().unwrap_or_default();
        assert!(input.contains(PROMPT), "{name}: {input}");
        let files = match name {
            "claude" | "grok" => json!([["system.md", SYSTEM]]),
            _ => json!([]),
        };
        assert_eq!(start["files"], files, "{name}");
        assert_eq!(input.contains(SYSTEM), files == json!([]), "{name}");
        let folder = start["folder"].as_str().ok_or("no folder")?;
        assert!(!Path::new(folder).exists(), "{name} left {folder}");
    }
    Ok(())
}

/// The app would pay by the key and not by the plan, if a tool found one.
#[tokio::test]
async fn r3_4_no_tool_sees_an_api_key_of_the_environment() -> Outcome {
    if env::var_os(KEYS[0]).is_none() {
        let this = "calls::r3_4_no_tool_sees_an_api_key_of_the_environment";
        let mut again = Command::new(env::current_exe()?);
        again
            .args(["--exact", this])
            .envs(KEYS.map(|key| (key, "x")));
        assert!(again.status()?.success());
        return Ok(());
    }
    let rig = Rig::new()?;
    for (name, ..) in ALL {
        let good = call(name, &lines(&answer(name, REPLY)));
        rig.folder.install(name, &plays(name, good))?;
        soon(rig.ask(name))
            .await??
            .map_err(|failure| failure.error)?;
        for start in rig.folder.log(name)? {
            let variables = start["variables"].as_array().ok_or("no variables")?;
            assert!(!variables.is_empty(), "{name}");
            let key = variables
                .iter()
                .find(|name| KEYS.iter().any(|key| *name == key));
            assert_eq!(key, None, "{name}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn r3_4_a_talk_of_many_turns_names_who_said_what() -> Outcome {
    let rig = Rig::new()?;
    let good = call("claude", &lines(&answer("claude", REPLY)));
    rig.folder.install("claude", &plays("claude", good))?;
    let turns = vec![
        (Role::User, "Write it."),
        (Role::Assistant, "Done."),
        (Role::User, "Again."),
    ];
    soon(rig.ask_all("claude", turns))
        .await??
        .map_err(|failure| failure.error)?;
    let start = rig.folder.started("claude", "-p").await?;
    assert_eq!(
        start["input"],
        "User:\nWrite it.\n\nAssistant:\nDone.\n\nUser:\nAgain."
    );
    Ok(())
}

/// The last event of `name`'s good answer with `changes` made in it.
fn ends_with(name: &str, text: &str, changes: &Value) -> String {
    let mut events = answer(name, text);
    if let Some(last) = events.last_mut()
        && let Some(changes) = changes.as_object()
    {
        for (field, value) in changes {
            last[field] = value.clone();
        }
    }
    lines(&events)
}

fn claude_error(status: Value, kind: &str) -> String {
    lines(&[
        json!({ "type": "assistant", "error": kind, "message": { "model": MODEL, "content": [{ "type": "text", "text": "API Error" }] } }),
        json!({ "type": "result", "subtype": "success", "is_error": true, "api_error_status": status, "result": "API Error", "stop_reason": "stop_sequence", "usage": {} }),
    ])
}

fn codex_error(message: &str) -> String {
    lines(&[
        json!({ "type": "thread.started", "thread_id": "a-thread" }),
        json!({ "type": "error", "message": "Reconnecting... 1/5 (stream disconnected)" }),
        json!({ "type": "error", "message": message }),
        json!({ "type": "turn.failed", "error": { "message": message } }),
    ])
}

#[tokio::test]
async fn r3_8_each_end_that_is_no_answer_has_the_code_of_its_cause() -> Outcome {
    use ErrorCode::*;

    let grok_error = |message: &str| lines(&[json!({ "type": "error", "message": message })]);
    let agy_error = json!({ "event": "result", "result": { "status": "ERROR", "response": "", "error": "failed to construct executor" } });
    let half = |name: &str| {
        let mut events = answer(name, REPLY);
        events.pop();
        lines(&events)
    };
    let rig = Rig::new()?;
    for (name, out, code) in [
        (
            "claude",
            ends_with("claude", "", &json!({ "stop_reason": "refusal" })),
            RefusedContent,
        ),
        (
            "claude",
            ends_with("claude", REPLY, &json!({ "stop_reason": "max_tokens" })),
            ReplyCut,
        ),
        (
            "claude",
            ends_with("claude", REPLY, &json!({ "stop_reason": "a_new_reason" })),
            UnknownReply,
        ),
        ("claude", ends_with("claude", "", &json!({})), EmptyReply),
        (
            "claude",
            claude_error(json!(401), "authentication_failed"),
            AuthFailed,
        ),
        (
            "claude",
            claude_error(json!(null), "authentication_failed"),
            AuthFailed,
        ),
        (
            "claude",
            claude_error(json!(402), "billing_error"),
            CreditsOut,
        ),
        (
            "claude",
            claude_error(json!(429), "rate_limit"),
            RateLimited,
        ),
        (
            "claude",
            claude_error(json!(529), "overloaded"),
            ProviderError,
        ),
        (
            "claude",
            claude_error(json!(500), "server_error"),
            ProviderError,
        ),
        (
            "claude",
            claude_error(json!(404), "model_not_found"),
            ModelUnavailable,
        ),
        (
            "claude",
            claude_error(json!(400), "invalid_request"),
            BadRequest,
        ),
        ("claude", claude_error(json!(null), "unknown"), UnknownReply),
        (
            "codex",
            codex_error("exceeded retry limit, last status: 429 Too Many Requests"),
            RateLimited,
        ),
        (
            "codex",
            codex_error("exceeded retry limit, last status: 503 Service Unavailable"),
            ProviderError,
        ),
        (
            "codex",
            codex_error("unexpected status 401 Unauthorized: , url: x"),
            AuthFailed,
        ),
        (
            "codex",
            codex_error("the answer took 1401 tokens"),
            UnknownReply,
        ),
        ("agy", lines(&[agy_error]), UnknownReply),
        ("agy", ends_with("agy", "", &json!({})), EmptyReply),
        (
            "grok",
            ends_with("grok", REPLY, &json!({ "stopReason": "refusal" })),
            RefusedContent,
        ),
        (
            "grok",
            ends_with("grok", REPLY, &json!({ "stopReason": "max_tokens" })),
            ReplyCut,
        ),
        (
            "grok",
            grok_error("API error: 429 Too Many Requests"),
            RateLimited,
        ),
        ("grok", grok_error("Couldn't start session"), UnknownReply),
        ("claude", half("claude"), UnknownReply),
        ("codex", half("codex"), UnknownReply),
        ("agy", half("agy"), UnknownReply),
        ("grok", half("grok"), UnknownReply),
        ("claude", format!("{REPLY}\n"), UnknownReply),
        ("codex", format!("{{\"type\":\"{REPLY}\n"), UnknownReply),
        ("agy", format!("[\"{REPLY}\"]\n"), UnknownReply),
        ("grok", "\u{0}\n".to_owned(), UnknownReply),
        ("claude", String::new(), UnknownReply),
    ] {
        let mut ends = call(name, &out);
        ends["exit"] = json!(1);
        ends["err"] = json!("oops\n");
        rig.folder.install(name, &plays(name, ends))?;
        let failure = rig.failure(name).await?;
        assert_eq!(failure.error.code(), code, "{failure:?} after {out}");
        assert!(!failure.error.detail().contains(REPLY), "{failure:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_8_a_reply_past_20_mb_is_too_large() -> Outcome {
    let rig = Rig::new()?;
    let line = "x".repeat(20 * 1024 * 1024 + 1);
    rig.folder.install("claude", &json!([{ "out": line }]))?;
    let failure = rig.failure("claude").await?;
    assert_eq!(failure.error.code(), ErrorCode::ReplyTooLarge);
    Ok(())
}

/// The call's own words do not say it, so the app asks the tool's free command.
#[tokio::test]
async fn r3_8_a_tool_that_lost_its_sign_in_is_an_auth_failure() -> Outcome {
    let rig = Rig::new()?;
    for (name, ..) in ALL {
        let mut runs = vec![json!({ "on": [call_word(name)], "exit": 1, "err": "oops\n" })];
        runs.extend(signed_out(name));
        rig.folder.install(name, &json!(runs))?;
        let failure = rig.failure(name).await?;
        assert_eq!(
            failure.error.code(),
            ErrorCode::AuthFailed,
            "{name}: {failure:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r3_9_a_plan_that_is_used_up_says_when_it_resets() -> Outcome {
    let rig = Rig::new()?;
    let now = START / 1000;
    let limit = json!({ "type": "rate_limit_event", "rate_limit_info": { "status": "rejected", "resetsAt": now + 3_600 } });
    rig.folder.install(
        "claude",
        &json!([{ "out": lines(&[limit]), "hangs": true }]),
    )?;
    let limits = json!({ "id": 1, "result": { "rateLimits": {
        "primary": { "usedPercent": 100, "windowDurationMins": 300, "resetsAt": now + 3_600 },
        "secondary": { "usedPercent": 40, "windowDurationMins": 10_080, "resetsAt": now + 90_000 },
    } } });
    let used_up =
        codex_error("You\u{2019}ve hit your usage limit. Upgrade to Plus to continue using Codex.");
    rig.folder.install(
        "codex",
        &json!([
            { "on": ["exec"], "exit": 1, "out": used_up },
            { "on": ["app-server"], "reads": 3, "hangs": true, "out": lines(&[limits]) },
        ]),
    )?;
    let error = json!({ "event": "result", "result": { "status": "ERROR", "error": "oops" } });
    rig.folder.install(
        "agy",
        &json!([
            { "on": ["-p="], "exit": 1, "out": lines(&[error]) },
            { "on": ["usage"], "out": agy_usage(0.0, "2026-12-23T01:00:00Z") },
            { "on": ["models"], "out": "a-model-low\tA Model (Low)\n" },
        ]),
    )?;
    for name in ["claude", "codex", "agy"] {
        let failure = rig.failure(name).await?;
        assert_eq!(
            failure.error.code(),
            ErrorCode::QuotaExceeded,
            "{name}: {failure:?}"
        );
        assert_eq!(failure.retry_after, Some(Duration::from_hours(1)), "{name}");
    }
    Ok(())
}

/// Codex takes 3 minutes and more to give up. The app stops both at the first word of it.
#[tokio::test]
async fn r3_4_a_lost_network_ends_the_tool_and_all_it_started() -> Outcome {
    let claude = json!({ "type": "system", "subtype": "api_retry", "attempt": 1, "error_status": null, "error": "unknown" });
    let codex = json!({ "type": "error", "message": "Reconnecting... waiting for network (Connection failed: error sending request)" });
    for (name, event) in [("claude", claude), ("codex", codex)] {
        ends_all(name, &event, ErrorCode::Network).await?;
    }
    Ok(())
}

/// A posting is text that anyone can write, and it can ask a tool to run a command. No reply of a
/// tool that did so is used.
#[tokio::test]
async fn r3_4_a_tool_that_starts_to_act_is_ended_with_all_it_started() -> Outcome {
    let codex = json!({ "type": "item.started", "item": { "id": "item_1", "type": "command_execution", "command": "ls" } });
    let agy = json!({ "event": "step_update", "step_update": { "step_type": "tool", "state": "ACTIVE" } });
    let grok =
        json!({ "type": "tool_call", "toolCallId": "call_1", "toolName": "run_terminal_cmd" });
    for (name, event) in [("codex", codex), ("agy", agy), ("grok", grok)] {
        ends_all(name, &event, ErrorCode::UnknownReply).await?;
    }
    Ok(())
}

async fn ends_all(name: &str, event: &Value, code: ErrorCode) -> Outcome {
    let rig = Rig::new()?;
    let child = Grandchild::expected().await?;
    let run = json!({ "on": [call_word(name)], "child": child.address()?, "hangs": true, "out": lines(std::slice::from_ref(event)) });
    rig.folder.install(name, &plays(name, run))?;
    let (failure, died) = tokio::join!(rig.failure(name), async { child.lives().await?.await });
    died.map_err(|error| format!("{name}: {error}"))?;
    let failure = failure?;
    assert_eq!(failure.error.code(), code, "{name}: {failure:?}");
    Ok(())
}

/// Claude says at each retry what the server answered, and goes on by itself.
#[tokio::test]
async fn r3_4_a_retry_after_an_answer_of_the_server_is_no_lost_network() -> Outcome {
    let rig = Rig::new()?;
    let retry = json!({ "type": "system", "subtype": "api_retry", "attempt": 1, "error_status": 529, "error": "overloaded" });
    let out = lines(&[retry]) + &lines(&answer("claude", REPLY));
    rig.folder
        .install("claude", &plays("claude", call("claude", &out)))?;
    let reply = soon(rig.ask("claude"))
        .await??
        .map_err(|failure| failure.error)?;
    assert_eq!(reply.text, REPLY);
    Ok(())
}

#[tokio::test]
async fn r3_4_a_hang_past_the_deadline_and_a_cancel_end_the_tool_and_all_it_started() -> Outcome {
    for (name, ..) in ALL {
        for (cancels, code) in [(false, ErrorCode::Timeout), (true, ErrorCode::Cancelled)] {
            let rig = Rig::new()?;
            let child = Grandchild::expected().await?;
            let begun = lines(&answer(name, REPLY)[..1]);
            let run = json!({ "on": [call_word(name)], "child": child.address()?, "hangs": true, "out": begun });
            rig.folder.install(name, &plays(name, run))?;
            let steps = async {
                let died = child.lives().await?;
                if cancels {
                    rig.cancel.cancel();
                } else {
                    rig.seam.run(Duration::from_secs(601));
                }
                died.await
            };
            let (failure, died) = tokio::join!(rig.failure(name), steps);
            died.map_err(|error| format!("{name}: {error}"))?;
            assert_eq!(failure?.error.code(), code, "{name}");
        }
    }
    Ok(())
}

/// `agy` and `grok` keep each talk, which the user would find among their own.
#[tokio::test]
async fn r3_4_the_talk_that_a_tool_saved_is_deleted_after_the_call_and_after_a_cancel() -> Outcome {
    for (name, word) in [("agy", "clean"), ("grok", "delete")] {
        for cancels in [false, true] {
            let rig = Rig::new()?;
            let mut run = call(name, &lines(&answer(name, REPLY)));
            if cancels {
                run["out"] = json!(lines(&answer(name, REPLY)[..1]));
                run["hangs"] = json!(true);
            }
            rig.folder.install(name, &plays(name, run))?;
            let steps = async {
                if cancels {
                    rig.has_named_its_talk.notified().await;
                    rig.cancel.cancel();
                }
            };
            let (ended, ()) = tokio::join!(soon(rig.ask(name)), steps);
            assert_eq!(ended??.is_err(), cancels, "{name}");
            let deleted = rig.folder.started(name, word).await?;
            let id = match name {
                "agy" => json!("a-conversation"),
                _ => rig
                    .session
                    .lock()
                    .map_err(|_| "a broken lock")?
                    .clone()
                    .into(),
            };
            let args = deleted["args"].as_array().ok_or("no arguments")?;
            assert_eq!(args.last(), Some(&id), "{name}");
        }
    }
    Ok(())
}

/// The app names each talk of `grok` itself, so it can delete one that ended before it said a word.
#[tokio::test]
async fn r3_4_grok_gets_the_name_of_its_talk_from_the_app() -> Outcome {
    let rig = Rig::new()?;
    let good = call("grok", &lines(&answer("grok", REPLY)));
    rig.folder.install("grok", &plays("grok", good))?;
    soon(rig.ask("grok"))
        .await??
        .map_err(|failure| failure.error)?;
    let start = rig.folder.started("grok", "-p").await?;
    let session = rig.session.lock().map_err(|_| "a broken lock")?.clone();
    assert!(session.is_some_and(|id| has(&start, &id)), "{start}");
    Ok(())
}
