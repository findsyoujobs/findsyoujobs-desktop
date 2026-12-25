//! Whether a tool is on this computer, and who is signed in to it.

#[cfg(unix)]
use std::env;
#[cfg(unix)]
use std::path::PathBuf;

use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::llm::Tool;
#[cfg(unix)]
use findsyoujobs_core::llm::Tools;
use serde_json::{Value, json};

use crate::app::App;
use crate::rig::{ALL, Outcome, Rig, has, signed_in, signed_out, soon};

fn found(provider: &str, state: &str, account: Value, plan: Value) -> Value {
    json!({ "provider": provider, "state": state, "account": account, "plan": plan })
}

#[tokio::test]
async fn r4_31_a_signed_in_tool_shows_its_account_and_plan_and_gets_no_prompt() -> Outcome {
    let app = App::new().await?;
    for (name, ..) in ALL {
        app.folder.install(name, &json!(signed_in(name)))?;
        let (account, plan) = match name {
            "claude" => (json!("someone@example.com"), json!("pro")),
            "codex" => (json!("someone@example.com"), json!("plus")),
            _ => (Value::Null, Value::Null),
        };
        assert_eq!(
            app.check(name).await?,
            found(name, "signed_in", account, plan)
        );
        for start in app.folder.log(name)? {
            for word in ["-p", "-p=", "exec"] {
                assert!(!has(&start, word), "{name} was asked for work: {start}");
            }
        }
    }
    Ok(())
}

#[tokio::test]
async fn r4_31_a_tool_that_nobody_signed_in_to_says_so() -> Outcome {
    let app = App::new().await?;
    for (name, ..) in ALL {
        app.folder.install(name, &json!(signed_out(name)))?;
        let expected = found(name, "signed_out", Value::Null, Value::Null);
        assert_eq!(app.check(name).await?, expected);
    }
    Ok(())
}

#[tokio::test]
async fn r4_31_a_missing_tool_is_missing_until_it_is_installed() -> Outcome {
    let app = App::new().await?;
    for (name, ..) in ALL {
        let expected = found(name, "missing", Value::Null, Value::Null);
        assert_eq!(app.check(name).await?, expected);
        app.folder.install(name, &json!(signed_in(name)))?;
        assert_eq!(app.check(name).await?["state"], "signed_in", "{name}");
    }
    Ok(())
}

/// A folder named like the tool is no tool.
#[tokio::test]
async fn r4_31_a_folder_with_the_name_of_a_tool_is_no_tool() -> Outcome {
    let rig = Rig::new()?;
    std::fs::create_dir(rig.folder.path().join("claude"))?;
    let tools = rig.folder.tools();
    assert!(tools.find(&rig.clock, Tool::Claude).await?.is_none());
    Ok(())
}

/// What a relative folder holds depends on where the app started, so a tool in one is never run.
#[cfg(unix)]
#[tokio::test]
async fn r4_31_a_tool_in_a_relative_folder_is_not_run() -> Outcome {
    let rig = Rig::new()?;
    rig.folder.install("claude", &json!(signed_in("claude")))?;
    let folder = rig.folder.path().canonicalize()?;
    let here = env::current_dir()?;
    let mut relative: PathBuf = here.components().skip(1).map(|_| "..").collect();
    relative.push(folder.strip_prefix("/")?);
    assert!(relative.join("claude").is_file(), "{}", relative.display());
    let tools = Tools::in_folders(relative.into());
    assert!(tools.find(&rig.clock, Tool::Claude).await?.is_none());
    Ok(())
}

/// A sign-in with an API key pays for each call, so it is no plan.
#[tokio::test]
async fn r4_31_a_tool_that_pays_by_api_key_is_no_subscription() -> Outcome {
    let app = App::new().await?;
    let account = json!({ "id": 1, "result": { "account": { "type": "apiKey" } } });
    for (name, plays) in [
        (
            "claude",
            json!([{ "out": r#"{"loggedIn":true,"authMethod":"api_key"}"# }]),
        ),
        (
            "codex",
            json!([{ "reads": 3, "hangs": true, "out": format!("{account}\n") }]),
        ),
        (
            "grok",
            json!([{ "out": "You are authenticated via an API key.\n" }]),
        ),
    ] {
        app.folder.install(name, &plays)?;
        let expected = found(name, "pays_per_call", Value::Null, Value::Null);
        assert_eq!(app.check(name).await?, expected);
        let refused = app.connect(name).await.err().map(|error| error.code());
        assert_eq!(refused, Some(ErrorCode::CliSignedOut), "{name}");
    }
    Ok(())
}

#[tokio::test]
async fn r4_31_a_status_that_makes_no_sense_or_never_comes_is_an_error_and_never_a_guess() -> Outcome
{
    let app = App::new().await?;
    for (name, ..) in ALL {
        for (plays, code) in [
            (
                json!([{ "reads": 0, "out": "<html>" }]),
                ErrorCode::UnknownReply,
            ),
            (
                json!([{ "reads": 0, "exit": 3, "err": "oops" }]),
                ErrorCode::UnknownReply,
            ),
        ] {
            app.folder.install(name, &plays)?;
            let error = soon(app.check(name)).await?.err().ok_or("it had a state")?;
            assert_eq!(error.code(), code, "{name}: {error}");
        }
        app.folder
            .install(name, &json!([{ "reads": 0, "hangs": true }]))?;
        let check = app.check(name);
        let late = soon(async {
            tokio::select! {
                biased;
                ended = check => ended,
                never = app.pass() => never,
            }
        });
        let error = late.await?.err().ok_or("it had a state")?;
        assert_eq!(error.code(), ErrorCode::Timeout, "{name}: {error}");
    }
    Ok(())
}

/// An app that the Finder starts has a short `PATH`. The one of the user's own shell names the
/// folder of the tool, among whatever else the shell prints.
#[cfg(unix)]
#[tokio::test]
async fn r3_4_a_tool_is_found_where_the_login_shell_looks() -> Outcome {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use findsyoujobs_core::llm::Tools;

    let rig = Rig::new()?;
    let folder = rig.folder.path().display();
    rig.folder.install("claude", &json!(signed_in("claude")))?;
    let shell = rig.folder.path().join("shell");
    fs::write(
        &shell,
        format!(
            "#!/bin/sh\necho Welcome back\n[ \"$1\" = -ilc ] || exit 1\nPATH=\"{folder}:$PATH\" /bin/sh -c \"$2\"\necho Bye\n"
        ),
    )?;
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o700))?;
    let tools = Tools::of_shell(shell);
    assert!(soon(tools.find(&rig.clock, Tool::Claude)).await??.is_some());
    assert!(soon(tools.find(&rig.clock, Tool::Grok)).await??.is_none());
    Ok(())
}
