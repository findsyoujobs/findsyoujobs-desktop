use findsyoujobs_core::apply::page::OpenPage;
use findsyoujobs_core::dispatch::{ACTIONS, Agent, Caller, Ctx, Turn, call};
use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_store::Connection;
use findsyoujobs_store::chats::Level;
use serde_json::{Value, json};

use super::{Outcome, context};

const LEVELS: [Level; 3] = [Level::Autopilot, Level::NoSending, Level::ReadOnly];

/// How a call ends when a turn makes it in a chat at this level: its answer, or the code and why.
async fn casey(
    ctx: &Ctx,
    level: Level,
    action: &str,
    input: Value,
) -> Result<Value, (ErrorCode, String)> {
    let turn = Turn {
        operation_id: "a-turn".to_owned(),
        level,
        page: OpenPage::default(),
    };
    let ctx = Ctx {
        caller: Caller::Agent(turn),
        ..ctx.clone()
    };
    let answer = call(ACTIONS, ctx, action, input).await;
    answer.map_err(|error| (error.code(), error.detail().to_owned()))
}

async fn code(ctx: &Ctx, level: Level, action: &str, input: Value) -> Option<ErrorCode> {
    let refused = casey(ctx, level, action, input).await.err();
    refused.map(|(code, _)| code)
}

#[tokio::test]
async fn r13_6_with_the_switch_off_only_the_users_own_press_applies() -> Outcome {
    let (ctx, _folder) = context()?;
    let press = json!({ "id": "an-application" });
    let on = code(&ctx, Level::Autopilot, "apply.start", press.clone()).await;
    assert_eq!(on, Some(ErrorCode::UnknownApplication), "it goes through");
    let off = json!({ "autopilot_apply": false });
    call(ACTIONS, ctx.clone(), "settings.update", off).await?;
    let (refused, why) = casey(&ctx, Level::Autopilot, "apply.start", press.clone())
        .await
        .err()
        .ok_or("Casey applied")?;
    assert_eq!(refused, ErrorCode::AutopilotOff);
    assert!(why.contains("\"Submit on autopilot\""), "{why}");
    for level in [Level::NoSending, Level::ReadOnly] {
        let refused = code(&ctx, level, "apply.start", press.clone()).await;
        assert!(
            matches!(refused, Some(ErrorCode::AutopilotOff | ErrorCode::ReadOnly)),
            "a level allows nothing more: {level:?} {refused:?}"
        );
    }
    let own = call(ACTIONS, ctx, "apply.start", press).await;
    assert_eq!(
        own.err().map(|error| error.code()),
        Some(ErrorCode::UnknownApplication)
    );
    Ok(())
}

#[tokio::test]
async fn r13_18_a_level_only_narrows_what_casey_may_do() -> Outcome {
    use ErrorCode::{NoPage, ReadOnly, UnknownApplication, UnknownJob};
    let (ctx, _folder) = context()?;
    let id = || json!({ "id": "a" });
    for (action, input, at_each_level) in [
        ("jobs.list", json!({}), [None, None, None]),
        (
            "documents.generate",
            json!({ "application_id": "a" }),
            [Some(UnknownApplication); 3],
        ),
        (
            "jobs.trash",
            id(),
            [Some(UnknownJob), Some(UnknownJob), Some(ReadOnly)],
        ),
        ("scan.run", json!({}), [None, None, Some(ReadOnly)]),
        (
            "browser.observe",
            json!({}),
            [Some(NoPage), Some(NoPage), Some(ReadOnly)],
        ),
        (
            "apply.start",
            id(),
            [
                Some(UnknownApplication),
                Some(UnknownApplication),
                Some(ReadOnly),
            ],
        ),
    ] {
        for (level, expected) in LEVELS.into_iter().zip(at_each_level) {
            let ended = code(&ctx, level, action, input.clone()).await;
            assert_eq!(ended, expected, "{action} at {level:?}");
        }
    }
    Ok(())
}

/// The list of R13.2, by the names the app has today.
#[tokio::test]
async fn r13_2_casey_is_told_why_only_the_user_may_call_an_excluded_action() -> Outcome {
    let (ctx, _folder) = context()?;
    let mut excluded = Vec::new();
    for action in ACTIONS {
        if let Agent::Excluded(reason) = action.agent {
            assert!(!reason.is_empty(), "{} gives no reason", action.name);
            for level in LEVELS {
                let refused = casey(&ctx, level, action.name, json!({})).await.err();
                let expected = (ErrorCode::OnlyTheUser, reason.to_owned());
                assert_eq!(refused, Some(expected), "{}", action.name);
            }
            excluded.push(action.name);
        }
    }
    assert_eq!(
        excluded,
        [
            "app.ready",
            "applicant.save",
            "apply.settle",
            "browser.hand_back",
            "browser.hide",
            "browser.input",
            "browser.show",
            "browser.take_control",
            "chats.delete",
            "chats.get",
            "chats.list",
            "chats.new",
            "chats.read",
            "chats.rename",
            "chats.send",
            "chats.set_level",
            "chats.undo",
            "llm.providers.connect",
            "llm.providers.disconnect",
            "mail.cancel_sign_in",
            "mail.connect",
            "mail.disable",
            "mail.disconnect",
            "mail.enable",
            "mail.seen",
            "mail.settings.set",
            "mail.sign_in",
            "nudges.next",
            "onboarding.complete",
            "resume.import",
            "resume.save",
        ]
    );
    Ok(())
}

#[tokio::test]
async fn r13_19_r13_28_r13_29_r13_30_each_act_on_a_page_is_refused_at_every_level_with_its_own_code()
-> Outcome {
    let (ctx, _folder) = context()?;
    let id = "a-1";
    for (action, input, own) in [
        ("browser.click", json!({ "id": id }), ErrorCode::NoClick),
        (
            "browser.choose",
            json!({ "id": id, "option": "Yes" }),
            ErrorCode::NoChoose,
        ),
        (
            "browser.type",
            json!({ "id": id, "text": "Asha" }),
            ErrorCode::NoType,
        ),
        (
            "browser.upload",
            json!({ "id": id, "document_id": "resume" }),
            ErrorCode::NoUpload,
        ),
    ] {
        for level in LEVELS {
            let refused = casey(&ctx, level, action, input.clone()).await;
            let (code, why) = refused.err().ok_or("it went on")?;
            assert_eq!(code, own, "{level:?}");
            assert!(why.contains("may send"), "{why}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn r13_2_casey_changes_a_setting_but_never_its_own_limit() -> Outcome {
    let (ctx, _folder) = context()?;
    let off = json!({ "autopilot_apply": false });
    call(ACTIONS, ctx.clone(), "settings.update", off).await?;
    let on = json!({ "autopilot_apply": true, "scoring_cap": 8 });
    let refused = code(&ctx, Level::Autopilot, "settings.update", on).await;
    assert_eq!(refused, Some(ErrorCode::OnlyTheUser));
    for stops in [true, false] {
        let stops = json!({ "stops_before_submit": stops });
        let refused = code(&ctx, Level::Autopilot, "settings.update", stops).await;
        assert_eq!(refused, Some(ErrorCode::OnlyTheUser));
    }
    let cap = json!({ "scoring_cap": 8 });
    let changed = casey(&ctx, Level::Autopilot, "settings.update", cap).await;
    let changed = changed.map_err(|(code, why)| format!("{code}: {why}"))?;
    assert_eq!(changed["scoring_cap"], 8);
    assert_eq!(changed["autopilot_apply"], false);
    Ok(())
}

#[tokio::test]
async fn r13_7_what_casey_queues_is_the_agents_and_names_the_turn() -> Outcome {
    let (ctx, _folder) = context()?;
    let user = call(ACTIONS, ctx.clone(), "scan.run", json!({})).await?;
    assert_eq!(user["requested_by"], "user");
    let id = user["id"].as_str().ok_or("no id")?.to_owned();
    ctx.runner.cancel(&id).await?;
    let casey = casey(&ctx, Level::Autopilot, "scan.run", json!({})).await;
    let casey = casey.map_err(|(code, why)| format!("{code}: {why}"))?;
    assert_eq!(casey["requested_by"], "agent");
    let read = |db: &Connection| {
        let mut rows = db.prepare("SELECT parent_id FROM operations ORDER BY rowid")?;
        let rows = rows.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<Result<Vec<Option<String>>, _>>()?)
    };
    let parents = ctx.store.read(read).await?;
    assert_eq!(parents, [None, Some("a-turn".to_owned())]);
    Ok(())
}
