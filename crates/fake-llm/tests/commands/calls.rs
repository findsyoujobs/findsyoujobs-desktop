//! 1 call to a model through `claude`: what it is given, and what each of its ends means.

use std::env;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::llm::{Failure, Reach, Role, Usage};
use serde_json::{Value, json};

use crate::folder::records;
use crate::rig::{
    CLAUDE, Grandchild, MODEL, Outcome, PROMPT, REPLY, Rig, START, SYSTEM, answer, call,
    extra_usage, has, lines, soon,
};

/// What the app was started with, and `claude` must not see.
const HIDDEN: [&str; 6] = [
    "SOMEONE_ELSES_SECRET",
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
    "CLAUDE_CODE_USE_BEDROCK",
    "NODE_OPTIONS",
];
/// What `claude` needs. With no `USER` it finds no sign-in on macOS, with no proxy it finds no network in some
/// offices, and with no `SystemRoot` it does not start on Windows. The app passes on `SSL_CERT_FILE` and
/// `SSL_CERT_DIR` too, and this test can't set them, because the app reads its own certificates by them.
const NEEDED: &str = "USER HOME LOGNAME SHELL TMPDIR TZ LANG LC_ALL LC_CTYPE PATH
    CLAUDE_CONFIG_DIR CLAUDE_CODE_OAUTH_TOKEN CLAUDE_CODE_GIT_BASH_PATH
    HTTP_PROXY HTTPS_PROXY ALL_PROXY NO_PROXY http_proxy https_proxy all_proxy no_proxy
    NODE_EXTRA_CA_CERTS SystemRoot SystemDrive ComSpec PATHEXT TEMP TMP USERNAME USERPROFILE HOMEDRIVE
    HOMEPATH APPDATA LOCALAPPDATA ProgramData ProgramFiles";

/// Asks for 1 good answer, and gives what `claude` was started with.
async fn start_of_a_call() -> Result<Value, Box<dyn Error>> {
    let rig = Rig::new()?;
    rig.folder
        .install(CLAUDE, &json!([call(&lines(&answer(REPLY)))]))?;
    soon(rig.ask()).await??.map_err(|failure| failure.error)?;
    rig.quit().await?;
    rig.folder.started(CLAUDE, "-p").await
}

/// Fails unless `words` follow each other among the arguments.
async fn claude_gets(words: &[&str]) -> Outcome {
    let start = start_of_a_call().await?;
    let args = start["args"].as_array().ok_or("no arguments")?;
    match args.windows(words.len()).any(|run| run == words) {
        true => Ok(()),
        false => Err(format!("no {words:?} in {args:?}").into()),
    }
}

/// `claude --help`: "Built-in tools to make available: "" for none". A posting that asks for a command
/// finds nothing that runs one.
#[tokio::test]
async fn r3_4_claude_runs_with_its_own_tools_off() -> Outcome {
    claude_gets(&["--tools", ""]).await
}

/// A server of the user's own configuration brings tools that `--tools` does not turn off.
#[tokio::test]
async fn r3_4_claude_loads_no_server_of_the_user() -> Outcome {
    claude_gets(&["--strict-mcp-config"]).await?;
    let start = start_of_a_call().await?;
    assert!(!has(&start, "--mcp-config"), "{start}");
    Ok(())
}

/// The user's own Chrome, which `claude` can drive, is no built-in tool, so `--tools` does not name it.
#[tokio::test]
async fn r3_4_claude_can_not_reach_the_browser_of_the_user() -> Outcome {
    claude_gets(&["--no-chrome"]).await
}

/// A settings file can hold a hook, which runs a command, and a key.
#[tokio::test]
async fn r3_4_claude_reads_no_settings_file() -> Outcome {
    claude_gets(&["--setting-sources", ""]).await
}

/// A prompt that starts with a slash is text and no command.
#[tokio::test]
async fn r3_4_claude_takes_no_command_from_the_prompt() -> Outcome {
    claude_gets(&["--disable-slash-commands"]).await
}

#[tokio::test]
async fn r3_4_claude_answers_once_and_goes_on_with_nothing() -> Outcome {
    claude_gets(&["--max-turns", "1"]).await
}

/// The user would find the resume and the posting among their own talks.
#[tokio::test]
async fn r3_4_claude_saves_no_talk() -> Outcome {
    claude_gets(&["--no-session-persistence"]).await
}

/// Other users of the computer can list the arguments of every process.
#[tokio::test]
async fn r3_4_the_prompt_is_on_standard_input_and_in_no_argument() -> Outcome {
    let start = start_of_a_call().await?;
    let args = start["args"].to_string();
    assert!(!args.contains(PROMPT) && !args.contains(SYSTEM), "{args}");
    assert!(has(&start, MODEL), "{args}");
    assert_eq!(start["input"], PROMPT);
    Ok(())
}

/// Without it `claude` works by its own system prompt, that of a coding agent.
#[tokio::test]
async fn r3_4_claude_works_by_the_system_prompt_of_the_app() -> Outcome {
    claude_gets(&["--system-prompt-file", "system.md"]).await
}

#[tokio::test]
async fn r3_4_claude_starts_in_a_folder_of_its_own_that_goes_with_the_call() -> Outcome {
    let start = start_of_a_call().await?;
    assert_eq!(start["files"], json!([["system.md", SYSTEM]]));
    let folder = start["folder"].as_str().ok_or("no folder")?;
    assert!(!Path::new(folder).exists(), "{folder} stays");
    Ok(())
}

/// The system prompt in it can hold the user's own words.
#[cfg(unix)]
#[tokio::test]
async fn r3_4_only_the_user_can_open_the_folder_of_a_call() -> Outcome {
    assert_eq!(start_of_a_call().await?["mode"], 0o700);
    Ok(())
}

/// A key makes the user pay for each call, and an address sends their resume somewhere else. So `claude` gets
/// only the variables that the app names.
#[tokio::test]
async fn r3_4_claude_sees_only_the_variables_it_needs() -> Outcome {
    if env::var_os(HIDDEN[0]).is_none() {
        let this = "calls::r3_4_claude_sees_only_the_variables_it_needs";
        let unset = NEEDED
            .split_whitespace()
            .filter(|name| env::var_os(name).is_none());
        let mut again = Command::new(env::current_exe()?);
        again
            .args(["--exact", this])
            .envs(HIDDEN.map(|name| (name, "x")))
            .envs(unset.map(|name| (name, "C")))
            .env("TMPDIR", env::temp_dir());
        assert!(again.status()?.success());
        return Ok(());
    }
    let start = start_of_a_call().await?;
    let seen = start["variables"].as_array().ok_or("no variables")?;
    let sees = |name: &str| {
        let mut seen = seen.iter().filter_map(Value::as_str);
        seen.any(|seen| match cfg!(windows) {
            true => seen.eq_ignore_ascii_case(name),
            false => seen == name,
        })
    };
    let lost: Vec<_> = NEEDED
        .split_whitespace()
        .filter(|name| !sees(name))
        .collect();
    assert!(lost.is_empty(), "it does not see {lost:?}");
    let shown: Vec<_> = HIDDEN.into_iter().filter(|name| sees(name)).collect();
    assert!(shown.is_empty(), "it sees {shown:?}");
    Ok(())
}

#[tokio::test]
async fn r3_4_an_answer_has_the_model_that_gave_it_and_the_tokens_of_every_model() -> Outcome {
    let rig = Rig::new()?;
    rig.folder
        .install(CLAUDE, &json!([call(&lines(&answer(REPLY)))]))?;
    let reply = soon(rig.ask()).await??.map_err(|failure| failure.error)?;
    assert_eq!(reply.text, REPLY);
    assert_eq!(reply.model, "the-model-20261001");
    let usage = Usage {
        tokens_in: Some(2_117),
        tokens_out: Some(20),
        tokens_cache_read: Some(7),
        tokens_cache_write: Some(939),
        ..Usage::default()
    };
    assert_eq!(reply.usage, usage);
    Ok(())
}

/// The app does not put the model that it asked for in the place of the one that answered.
#[tokio::test]
async fn r3_4_an_answer_that_names_no_model_is_an_error() -> Outcome {
    let rig = Rig::new()?;
    let mut events = answer(REPLY);
    events[2]["message"]["model"] = Value::Null;
    rig.folder
        .install(CLAUDE, &json!([call(&lines(&events))]))?;
    let failure = rig.failure().await?;
    assert_eq!(failure.error.code(), ErrorCode::UnknownReply);
    assert!(
        failure.error.detail().contains("names no model"),
        "{failure:?}"
    );
    Ok(())
}

#[tokio::test]
async fn r3_4_a_talk_of_many_turns_names_who_said_what() -> Outcome {
    let rig = Rig::new()?;
    rig.folder
        .install(CLAUDE, &json!([call(&lines(&answer(REPLY)))]))?;
    let turns = vec![
        (Role::User, "Write it."),
        (Role::Assistant, "Done."),
        (Role::User, "Again."),
    ];
    soon(rig.ask_all(turns))
        .await??
        .map_err(|failure| failure.error)?;
    let start = rig.folder.started(CLAUDE, "-p").await?;
    assert_eq!(
        start["input"],
        "User:\nWrite it.\n\nAssistant:\nDone.\n\nUser:\nAgain."
    );
    Ok(())
}

/// A good answer whose last event has `changes` made in it.
fn ends_with(text: &str, changes: &Value) -> String {
    let mut events = answer(text);
    if let Some(last) = events.last_mut()
        && let Some(changes) = changes.as_object()
    {
        for (field, value) in changes {
            last[field] = value.clone();
        }
    }
    lines(&events)
}

fn error(status: Value, kind: &str, words: &str) -> String {
    lines(&[
        json!({ "type": "assistant", "error": kind, "message": { "model": MODEL, "content": [{ "type": "text", "text": words }] } }),
        json!({ "type": "result", "subtype": "success", "is_error": true, "api_error_status": status, "result": words, "stop_reason": "stop_sequence", "usage": {} }),
    ])
}

#[tokio::test]
async fn r3_8_each_end_that_is_no_answer_has_the_code_of_its_cause() -> Outcome {
    use ErrorCode::*;

    let half = |many: usize| lines(&answer(REPLY)[..many]);
    let says = |status: Value, kind: &str| error(status, kind, "API Error");
    let nothing = || Value::Null;
    let rig = Rig::new()?;
    for (out, code) in [
        (
            ends_with("", &json!({ "stop_reason": "refusal" })),
            RefusedContent,
        ),
        (
            ends_with(REPLY, &json!({ "stop_reason": "max_tokens" })),
            ReplyCut,
        ),
        (
            ends_with(REPLY, &json!({ "stop_reason": "a_new_reason" })),
            UnknownReply,
        ),
        (ends_with("", &json!({})), EmptyReply),
        (says(json!(401), "authentication_failed"), AuthFailed),
        (says(nothing(), "authentication_failed"), AuthFailed),
        (says(nothing(), "oauth_org_not_allowed"), AuthFailed),
        (says(json!(402), "billing_error"), CreditsOut),
        (says(json!(429), "rate_limit"), RateLimited),
        (says(json!(529), "overloaded"), ProviderError),
        (says(json!(500), "server_error"), ProviderError),
        (says(json!(404), "model_not_found"), ModelUnavailable),
        (says(nothing(), "max_output_tokens"), ReplyCut),
        (says(json!(400), "invalid_request"), BadRequest),
        (says(nothing(), "unknown"), UnknownReply),
        (says(json!(400), "unknown"), BadRequest),
        (says(json!(401), "unknown"), AuthFailed),
        (says(json!(402), "unknown"), CreditsOut),
        (says(json!(404), "unknown"), ModelUnavailable),
        (says(json!(429), "unknown"), RateLimited),
        (says(json!(503), "unknown"), ProviderError),
        (says(json!(418), "unknown"), UnknownReply),
        (half(3), UnknownReply),
        (half(1), UnknownReply),
        (format!("{REPLY}\n"), UnknownReply),
        (format!("{{\"type\":\"{REPLY}\n"), UnknownReply),
        (String::new(), UnknownReply),
    ] {
        let mut ends = call(&out);
        ends["exit"] = json!(1);
        ends["err"] = json!("oops\n");
        rig.folder.install(CLAUDE, &json!([ends]))?;
        let failure = rig.failure().await?;
        assert_eq!(failure.error.code(), code, "{failure:?} after {out}");
        assert!(!failure.error.detail().contains(REPLY), "{failure:?}");
        let reach = match out.contains(r#""type":"result""#) {
            true => Reach::Whole,
            false => Reach::BrokeOff,
        };
        assert_eq!(failure.reach, reach, "after {out}");
    }
    Ok(())
}

/// Only the status that `claude` reports is one. Its words can hold any number.
#[tokio::test]
async fn r3_8_a_number_in_the_words_of_an_error_is_no_status() -> Outcome {
    let rig = Rig::new()?;
    for words in [
        "stream closed after 500 tokens",
        "connection lost at byte 404",
        "waited 429 ms",
    ] {
        let out = error(Value::Null, "unknown", words);
        rig.folder.install(CLAUDE, &json!([call(&out)]))?;
        let failure = rig.failure().await?;
        assert_eq!(failure.error.code(), ErrorCode::UnknownReply, "{failure:?}");
        assert!(failure.error.detail().contains(words), "{failure:?}");
    }
    Ok(())
}

/// The app keeps the detail of a failure, and shows it for a provider that is paused.
#[tokio::test]
async fn r3_10_an_error_that_quotes_the_request_leaves_the_words_out() -> Outcome {
    let rig = Rig::new()?;
    for quoted in [
        format!("bad input: {PROMPT}"),
        format!("bad input: {}", SYSTEM.to_lowercase()),
        format!("bad input: {}", PROMPT.replace(' ', " - ")),
    ] {
        let said = call(&error(Value::Null, "unknown", &quoted));
        let complained = json!({ "exit": 1, "err": format!("{quoted}\n") });
        for play in [said, complained] {
            rig.folder.install(CLAUDE, &json!([play]))?;
            let detail = rig.failure().await?.error.detail().to_lowercase();
            assert!(!detail.contains("prompt") && !detail.contains("system"));
            assert!(detail.contains("quotes the request"), "{detail}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn r3_8_a_reply_past_20_mb_is_too_large() -> Outcome {
    let rig = Rig::new()?;
    let line = "x".repeat(20 * 1024 * 1024 + 1);
    rig.folder.install(CLAUDE, &json!([{ "out": line }]))?;
    let failure = rig.failure().await?;
    assert_eq!(failure.error.code(), ErrorCode::ReplyTooLarge);
    Ok(())
}

const ERRORS_LIMIT: usize = 1024 * 1024;

/// A tool that wrote 1,000 MB of errors took the app to 2 GB of memory.
#[tokio::test]
async fn r3_15_errors_past_1_mb_end_the_tool_and_all_it_started() -> Outcome {
    let rig = Rig::new()?;
    let child = Grandchild::expected().await?;
    let flood = "x".repeat(ERRORS_LIMIT + 1);
    let run = json!({ "child": child.address()?, "err": flood, "hangs": true });
    rig.folder.install(CLAUDE, &json!([run]))?;
    let (failure, died) = tokio::join!(rig.failure(), async { child.lives().await?.await });
    died?;
    assert_eq!(failure?.error.code(), ErrorCode::ReplyTooLarge);
    Ok(())
}

#[tokio::test]
async fn r3_15_a_tool_with_just_1_mb_of_errors_is_heard_to_its_end() -> Outcome {
    let rig = Rig::new()?;
    let run = json!({ "err": "x".repeat(ERRORS_LIMIT), "exit": 3 });
    rig.folder.install(CLAUDE, &json!([run]))?;
    let failure = rig.failure().await?;
    assert_eq!(failure.error.code(), ErrorCode::UnknownReply);
    assert!(failure.error.detail().contains("Some(3)"), "{failure:?}");
    Ok(())
}

#[tokio::test]
async fn r3_9_a_plan_that_is_used_up_says_when_it_resets() -> Outcome {
    let rig = Rig::new()?;
    let limits =
        json!({ "status": "rejected", "resetsAt": START / 1000 + 3_600, "isUsingOverage": false });
    let limit = json!({ "type": "rate_limit_event", "rate_limit_info": limits });
    rig.folder
        .install(CLAUDE, &json!([{ "out": lines(&[limit]), "hangs": true }]))?;
    let failure = rig.failure().await?;
    assert_eq!(
        failure.error.code(),
        ErrorCode::QuotaExceeded,
        "{failure:?}"
    );
    assert_eq!(failure.retry_after, Some(Duration::from_hours(1)));
    assert!(!failure.usage.pays_extra);
    assert_eq!(failure.reach, Reach::Refused);
    Ok(())
}

/// How `claude` says that the user's account pays for this call, beyond the plan.
fn paid_extra() -> [Value; 5] {
    [
        json!({ "status": "allowed", "isUsingOverage": true }),
        json!({ "status": "allowed", "overageInUse": true }),
        json!({ "status": "allowed", "rateLimitType": "overage" }),
        json!({ "status": "rejected", "isUsingOverage": true, "overageStatus": "allowed" }),
        json!({ "status": "rejected", "overageStatus": "allowed_warning" }),
    ]
}

/// The user allowed paid extra usage in their account, and not in the app. A time that `claude` gives for
/// the extra usage itself is not when the plan resets.
#[tokio::test]
async fn r3_6_a_call_on_paid_extra_usage_is_ended_with_all_it_started_unless_the_user_allows_it()
-> Outcome {
    for mut limits in paid_extra() {
        limits["resetsAt"] = json!(START / 1000 + 3_600);
        let event = json!({ "type": "rate_limit_event", "rate_limit_info": &limits });
        let failure = ends_all(&event, ErrorCode::ExtraUsageOff).await?;
        let is_of_the_plan = limits["rateLimitType"] != "overage";
        let resets = is_of_the_plan.then_some(Duration::from_hours(1));
        assert_eq!(failure.retry_after, resets, "{limits}");
        assert!(failure.usage.pays_extra, "a part of it can cost money");
        assert_eq!(failure.usage.cost_usd, None);
    }
    Ok(())
}

/// The user allowed it in the app too, so `claude` goes on past the end of the plan.
#[tokio::test]
async fn r3_6_a_call_on_paid_extra_usage_says_so_with_its_cost() -> Outcome {
    let mut rig = Rig::new()?;
    rig.may_pay_extra = true;
    for limits in paid_extra() {
        let out = extra_usage(REPLY, limits.clone(), json!(0.42));
        rig.folder.install(CLAUDE, &json!([call(&out)]))?;
        let reply = soon(rig.ask()).await??.map_err(|failure| failure.error)?;
        assert_eq!(reply.text, REPLY, "{limits}");
        assert!(reply.usage.pays_extra, "{limits}");
        assert_eq!(reply.usage.cost_usd, Some(0.42), "{limits}");
    }
    let out = extra_usage(REPLY, json!({ "isUsingOverage": true }), Value::Null);
    rig.folder.install(CLAUDE, &json!([call(&out)]))?;
    let reply = soon(rig.ask()).await??.map_err(|failure| failure.error)?;
    assert!(reply.usage.pays_extra);
    assert_eq!(reply.usage.cost_usd, None);
    Ok(())
}

/// The sign-in can change after the check before the call, and `claude` says at its start how it pays.
#[tokio::test]
async fn r3_4_a_call_that_starts_on_an_api_key_is_ended_with_all_it_started() -> Outcome {
    for source in ["ANTHROPIC_API_KEY", "apiKeyHelper", "/login managed key"] {
        let init = json!({ "type": "system", "subtype": "init", "apiKeySource": source });
        let failure = ends_all(&init, ErrorCode::CliStartedOnKey).await?;
        assert!(!failure.usage.pays_extra, "{failure:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r3_4_a_lost_network_ends_the_tool_and_all_it_started() -> Outcome {
    let retry = json!({ "type": "system", "subtype": "api_retry", "attempt": 1, "error_status": null, "error": "unknown" });
    ends_all(&retry, ErrorCode::Network).await?;
    Ok(())
}

async fn ends_all(event: &Value, code: ErrorCode) -> Result<Box<Failure>, Box<dyn Error>> {
    let rig = Rig::new()?;
    let child = Grandchild::expected().await?;
    let run = json!({ "child": child.address()?, "hangs": true, "out": lines(std::slice::from_ref(event)) });
    rig.folder.install(CLAUDE, &json!([run]))?;
    let (failure, died) = tokio::join!(rig.failure(), async { child.lives().await?.await });
    died?;
    let failure = failure?;
    assert_eq!(failure.error.code(), code, "{failure:?}");
    Ok(failure)
}

/// Claude says at each retry what the server answered, and goes on by itself.
#[tokio::test]
async fn r3_4_a_retry_after_an_answer_of_the_server_is_no_lost_network() -> Outcome {
    let rig = Rig::new()?;
    let retry = json!({ "type": "system", "subtype": "api_retry", "attempt": 1, "error_status": 529, "error": "overloaded" });
    let out = lines(&[retry]) + &lines(&answer(REPLY));
    rig.folder.install(CLAUDE, &json!([call(&out)]))?;
    let reply = soon(rig.ask()).await??.map_err(|failure| failure.error)?;
    assert_eq!(reply.text, REPLY);
    Ok(())
}

#[tokio::test]
async fn r3_4_a_hang_past_the_deadline_and_a_cancel_end_the_tool_and_all_it_started() -> Outcome {
    for (cancels, code) in [(false, ErrorCode::Timeout), (true, ErrorCode::Cancelled)] {
        let rig = Rig::new()?;
        let child = Grandchild::expected().await?;
        let run =
            json!({ "child": child.address()?, "hangs": true, "out": lines(&answer(REPLY)[..1]) });
        rig.folder.install(CLAUDE, &json!([run]))?;
        let steps = async {
            let died = child.lives().await?;
            if cancels {
                rig.cancel.cancel();
            } else {
                rig.seam.run(Duration::from_secs(601));
            }
            died.await
        };
        let (failure, died) = tokio::join!(rig.failure(), steps);
        died?;
        assert_eq!(failure?.error.code(), code);
    }
    Ok(())
}

/// The child holds the tool's standard error open, so the app also must not wait for its end.
#[tokio::test]
async fn r3_4_what_a_tool_started_ends_with_a_tool_that_ended_by_itself() -> Outcome {
    let good = lines(&answer(REPLY));
    for (out, exit) in [(good.as_str(), 0), ("", 0), ("", 1), ("<html>\n", 1)] {
        let rig = Rig::new()?;
        let child = Grandchild::expected().await?;
        let run = json!({ "child": child.address()?, "out": out, "exit": exit });
        rig.folder.install(CLAUDE, &json!([run]))?;
        let (ended, died) = tokio::join!(soon(rig.ask()), async { child.lives().await?.await });
        died.map_err(|error| format!("{out:?} and {exit}: {error}"))?;
        assert_eq!(ended??.is_ok(), out == good, "{out:?} and {exit}");
    }
    Ok(())
}

/// The app logged "Operation not permitted" for a tool that had ended before the app ended it.
#[tokio::test]
async fn r3_4_a_good_answer_writes_no_problem_to_the_log() -> Outcome {
    const AGAIN: &str = "FINDSYOUJOBS_TEST_THE_LOG";
    if env::var_os(AGAIN).is_none() {
        let this = "calls::r3_4_a_good_answer_writes_no_problem_to_the_log";
        let mut again = Command::new(env::current_exe()?);
        let ended = again
            .args(["--exact", this, "--nocapture"])
            .env(AGAIN, "1")
            .output()?;
        assert!(ended.status.success());
        assert_eq!(String::from_utf8_lossy(&ended.stderr).trim(), "");
        return Ok(());
    }
    let rig = Rig::new()?;
    let good = lines(&answer(REPLY));
    rig.folder
        .install(CLAUDE, &json!([call(good.trim_end())]))?;
    for _ in 0..20 {
        soon(rig.ask()).await??.map_err(|failure| failure.error)?;
    }
    rig.quit().await
}

#[tokio::test]
async fn r2_42_a_quit_ends_the_tool_with_all_it_started_and_starts_no_other() -> Outcome {
    let rig = Rig::new()?;
    let child = Grandchild::expected().await?;
    let run =
        json!({ "child": child.address()?, "hangs": true, "out": lines(&answer(REPLY)[..1]) });
    rig.folder.install(CLAUDE, &json!([run]))?;
    let steps = async {
        let died = child.lives().await?;
        let log = rig.folder.log(CLAUDE)?;
        let folder = log[0]["folder"].as_str().ok_or("no folder")?;
        assert!(Path::new(folder).exists());
        rig.quit().await?;
        let folder = Path::new(folder);
        #[cfg(not(windows))]
        assert!(!folder.exists(), "the quit did not wait");
        let prompts = fs::read_dir(folder).map_or(0, Iterator::count);
        assert_eq!(prompts, 0, "the prompt stays");
        let kept = usize::from(folder.exists());
        assert_eq!(records(&rig)?, kept, "a record and its folder part");
        died.await
    };
    let (failure, died) = tokio::join!(soon(rig.failure()), steps);
    died?;
    assert_eq!(failure??.error.code(), ErrorCode::Cancelled);

    rig.folder
        .install(CLAUDE, &json!([call(&lines(&answer(REPLY)))]))?;
    let late = soon(rig.failure()).await??;
    assert_eq!(late.error.code(), ErrorCode::Cancelled);
    assert_eq!(rig.folder.log(CLAUDE)?.len(), 1);
    Ok(())
}
