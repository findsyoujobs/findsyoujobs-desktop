//! Whether `claude` is on this computer, and who is signed in to it.

use std::env;
use std::ffi::OsString;
#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::path::PathBuf;
use std::process::Command;

use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::llm::Tools;
use serde_json::{Value, json};

use crate::app::App;
use crate::rig::{
    CLAUDE, Outcome, Rig, answer, call, has, lines, pays_by_key, plays, signed_in, signed_out,
    soon, status,
};

/// Each sends the calls of `claude` to another payer or address than the plan.
const OVERRIDES: [&str; 3] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
];
/// Set only in a test that started itself again.
const AGAIN: &str = "FINDSYOUJOBS_TEST_STARTED_ITSELF_AGAIN";

fn found(state: &str, account: Value, plan: Value) -> Value {
    json!({ "provider": CLAUDE, "state": state, "account": account, "plan": plan, "variable": null })
}

fn alone(state: &str) -> Value {
    found(state, Value::Null, Value::Null)
}

#[tokio::test]
async fn r4_31_a_signed_in_tool_shows_its_account_and_plan_and_gets_no_prompt() -> Outcome {
    let app = App::new().await?;
    app.folder.install(CLAUDE, &json!([signed_in()]))?;
    let expected = found("signed_in", json!("someone@example.com"), json!("pro"));
    assert_eq!(app.check(CLAUDE).await?, expected);
    let starts = app.folder.log(CLAUDE)?;
    assert_eq!(starts.len(), 1);
    assert!(!has(&starts[0], "-p"), "it was asked for work: {starts:?}");
    Ok(())
}

#[tokio::test]
async fn r4_31_a_tool_that_nobody_signed_in_to_says_so() -> Outcome {
    let app = App::new().await?;
    app.folder.install(CLAUDE, &json!([signed_out()]))?;
    assert_eq!(app.check(CLAUDE).await?, alone("signed_out"));
    Ok(())
}

#[tokio::test]
async fn r4_31_a_missing_tool_is_missing_until_it_is_installed() -> Outcome {
    let app = App::new().await?;
    assert_eq!(app.check(CLAUDE).await?, alone("missing"));
    app.folder.install(CLAUDE, &json!([signed_in()]))?;
    assert_eq!(app.check(CLAUDE).await?["state"], "signed_in");
    Ok(())
}

/// A folder named like the tool is no tool.
#[tokio::test]
async fn r4_31_a_folder_with_the_name_of_a_tool_is_no_tool() -> Outcome {
    let rig = Rig::new()?;
    std::fs::create_dir(rig.folder.path().join(CLAUDE))?;
    assert!(rig.tools.find(&rig.clock).await?.is_none());
    Ok(())
}

/// A file that can't run does not hide the tool in a later folder of the `PATH`.
#[cfg(unix)]
#[tokio::test]
async fn r4_31_a_file_that_can_not_run_is_no_tool() -> Outcome {
    let (rig, first) = (Rig::new()?, tempfile::TempDir::new()?);
    let notes = first.path().join(CLAUDE);
    fs::write(&notes, "notes")?;
    fs::set_permissions(&notes, fs::Permissions::from_mode(0o600))?;
    assert!(
        Tools::in_folders(first.path().into(), &rig.folder.data())
            .find(&rig.clock)
            .await?
            .is_none()
    );
    rig.folder.install(CLAUDE, &json!([signed_in()]))?;
    let both = env::join_paths([first.path(), rig.folder.path()])?;
    assert!(
        Tools::in_folders(both, &rig.folder.data())
            .find(&rig.clock)
            .await?
            .is_some()
    );
    Ok(())
}

/// What a relative folder holds depends on where the app started, so a tool in one is never run.
#[cfg(unix)]
#[tokio::test]
async fn r4_31_a_tool_in_a_relative_folder_is_not_run() -> Outcome {
    let rig = Rig::new()?;
    rig.folder.install(CLAUDE, &json!([signed_in()]))?;
    let folder = rig.folder.path().canonicalize()?;
    let here = env::current_dir()?;
    let mut relative: PathBuf = here.components().skip(1).map(|_| "..").collect();
    relative.push(folder.strip_prefix("/")?);
    assert!(relative.join(CLAUDE).is_file(), "{}", relative.display());
    let tools = Tools::in_folders(relative.into(), &rig.folder.data());
    assert!(tools.find(&rig.clock).await?.is_none());
    Ok(())
}

/// Every sign-in but the one on a plan pays for each call.
#[tokio::test]
async fn r4_31_a_tool_that_pays_by_api_key_is_no_subscription() -> Outcome {
    let app = App::new().await?;
    let method = |method: &str| status(json!({ "loggedIn": true, "authMethod": method }));
    for says in [
        pays_by_key(),
        method("api_key_helper"),
        method("third_party"),
    ] {
        app.folder.install(CLAUDE, &json!([says]))?;
        assert_eq!(app.check(CLAUDE).await?, alone("pays_per_call"));
        let refused = app.connect(CLAUDE).await.err().map(|error| error.code());
        assert_eq!(refused, Some(ErrorCode::CliPaysPerCall));
    }
    Ok(())
}

/// `claude auth status` reports a plan also when 1 of these sends each call to another payer or address.
#[tokio::test]
async fn r4_31_a_variable_that_names_a_key_or_an_address_is_no_plan_and_gets_named() -> Outcome {
    let this = "status::r4_31_a_variable_that_names_a_key_or_an_address_is_no_plan_and_gets_named";
    let set = OVERRIDES
        .into_iter()
        .find(|name| env::var_os(name).is_some());
    let Some(set) = set else {
        for name in OVERRIDES {
            let mut again = Command::new(env::current_exe()?);
            let again = again.args(["--exact", this]).env(name, "x");
            assert!(again.status()?.success(), "{name}");
        }
        return Ok(());
    };
    let app = App::new().await?;
    app.folder.install(CLAUDE, &plays(call("")))?;
    let mut expected = alone("overridden");
    expected["variable"] = json!(set);
    assert_eq!(app.check(CLAUDE).await?, expected);
    let refused = app.connect(CLAUDE).await.err().ok_or("it connected")?;
    assert_eq!(refused.code(), ErrorCode::CliOverridden);
    assert!(refused.detail().contains(set), "{refused}");
    app.connect_unchecked().await?;
    let refused = app.work().await.err().ok_or("it worked")?;
    assert_eq!(refused.code(), ErrorCode::CliOverridden);
    assert!(app.folder.log(CLAUDE)?.is_empty(), "it was started");
    Ok(())
}

/// Some users turn a variable off by an empty value, and `claude` then goes on the plan.
#[tokio::test]
async fn r4_31_a_key_or_address_variable_with_no_value_leaves_the_plan_as_it_is() -> Outcome {
    if env::var_os(AGAIN).is_none() {
        let this = "status::r4_31_a_key_or_address_variable_with_no_value_leaves_the_plan_as_it_is";
        let mut again = Command::new(env::current_exe()?);
        again
            .args(["--exact", this])
            .env(AGAIN, "x")
            .envs(OVERRIDES.map(|name| (name, "")));
        assert!(again.status()?.success());
        return Ok(());
    }
    for name in OVERRIDES {
        assert_eq!(env::var_os(name), Some(OsString::new()), "{name}");
    }
    let app = App::new().await?;
    app.folder
        .install(CLAUDE, &plays(call(&lines(&answer("OK")))))?;
    assert_eq!(app.check(CLAUDE).await?["state"], "signed_in");
    app.connect(CLAUDE).await?;
    assert_eq!(app.work().await?, "OK");
    Ok(())
}

#[tokio::test]
async fn r4_31_a_status_that_makes_no_sense_or_never_comes_is_an_error_and_never_a_guess() -> Outcome
{
    let app = App::new().await?;
    for plays in [
        json!([{ "reads": 0, "out": "<html>" }]),
        json!([{ "reads": 0, "exit": 3, "err": "oops" }]),
    ] {
        app.folder.install(CLAUDE, &plays)?;
        let error = soon(app.check(CLAUDE)).await?;
        let error = error.err().ok_or("it had a state")?;
        assert_eq!(error.code(), ErrorCode::UnknownReply, "{error}");
    }
    app.folder
        .install(CLAUDE, &json!([{ "reads": 0, "hangs": true }]))?;
    let check = app.check(CLAUDE);
    let late = soon(async {
        tokio::select! {
            biased;
            ended = check => ended,
            never = app.pass() => never,
        }
    });
    let error = late.await?.err().ok_or("it had a state")?;
    assert_eq!(error.code(), ErrorCode::Timeout, "{error}");
    Ok(())
}

/// The app does not guess a shell, because another shell can name other folders.
#[tokio::test]
async fn r3_4_an_app_that_can_not_look_for_a_tool_says_why() -> Outcome {
    const AGAIN: &str = "FINDSYOUJOBS_TEST_NO_PLACE_TO_LOOK";
    let variable = if cfg!(windows) { "PATH" } else { "SHELL" };
    if env::var_os(AGAIN).is_none() {
        let this = "status::r3_4_an_app_that_can_not_look_for_a_tool_says_why";
        let mut again = Command::new(env::current_exe()?);
        let again = again.args(["--exact", this]).env(AGAIN, "1");
        assert!(again.env_remove(variable).status()?.success());
        return Ok(());
    }
    let rig = Rig::new()?;
    let tools = Tools::of_this_computer(&rig.folder.data());
    let looked = soon(tools.find(&rig.clock)).await?;
    let error = looked.err().ok_or("it looked somewhere")?;
    assert_eq!(error.code(), ErrorCode::UnknownReply);
    assert!(error.detail().contains(variable), "{error}");
    Ok(())
}

/// An app that the Finder starts has a short `PATH`. The one of the user's own shell names the
/// folder of the tool, among whatever else the shell prints.
#[cfg(unix)]
#[tokio::test]
async fn r3_4_a_tool_is_found_where_the_login_shell_looks() -> Outcome {
    let rig = Rig::new()?;
    let folder = rig.folder.path().display();
    let shell = rig.folder.path().join("shell");
    fs::write(
        &shell,
        format!(
            "#!/bin/sh\necho Welcome back\n[ \"$1\" = -ilc ] || exit 1\nPATH=\"{folder}:$PATH\" /bin/sh -c \"$2\"\necho Bye\n"
        ),
    )?;
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o700))?;
    rig.folder.install(CLAUDE, &json!([signed_in()]))?;
    let tools = Tools::of_shell(shell, &rig.folder.data());
    assert!(soon(tools.find(&rig.clock)).await??.is_some());
    Ok(())
}
