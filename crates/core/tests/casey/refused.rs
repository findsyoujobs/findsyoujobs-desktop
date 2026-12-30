use findsyoujobs_core::error::ErrorCode;
use serde_json::{Value, json};

use super::model::streamed;
use super::{App, Outcome, calls, code, says, shown};

/// Asks in a new chat at this level. Casey's first reply calls the tool, and the rest are `then`.
async fn asked_at(
    app: &App,
    level: &str,
    tool: &str,
    args: Value,
    then: &[String],
) -> Outcome<Value> {
    let chat = app.chat().await?;
    app.call("chats.set_level", json!({ "id": chat, "level": level }))
        .await?;
    app.fake.script(streamed(&calls("I start.", tool, args)));
    for reply in then {
        app.fake.script(streamed(reply));
    }
    app.send(&chat, "Do it").await?;
    app.rested(&chat).await
}

fn refused(with: &str) -> [(String, String, String); 2] {
    [
        ("tool".to_owned(), "I start.".to_owned(), with.to_owned()),
        ("casey".to_owned(), String::new(), with.to_owned()),
    ]
}

#[tokio::test]
async fn r13_6_with_the_switch_off_casey_is_refused_says_which_switch_and_stops() -> Outcome {
    let app = App::new().await?;
    app.call("settings.update", json!({ "autopilot_apply": false }))
        .await?;
    let chat = asked_at(
        &app,
        "autopilot",
        "apply.start",
        json!({ "id": "an-application" }),
        &[],
    )
    .await?;
    assert_eq!(shown(&chat)[1..], refused("autopilot_off"));
    assert_eq!(app.fake.requests().len(), 1, "the agent does not go on");
    let applying = app
        .call("operations.list", json!({ "kind": "apply" }))
        .await?;
    assert_eq!(applying["total"], 0);
    let own = app
        .call("apply.start", json!({ "id": "an-application" }))
        .await;
    assert_eq!(
        code(own),
        Some(ErrorCode::UnknownApplication),
        "the user's own press goes through"
    );
    let chat = asked_at(
        &app,
        "no_sending",
        "apply.start",
        json!({ "id": "an-application" }),
        &[],
    )
    .await?;
    assert_eq!(
        shown(&chat)[1..],
        refused("autopilot_off"),
        "a level allows nothing more"
    );
    Ok(())
}

#[tokio::test]
async fn r13_18_a_chat_at_read_only_opens_no_site_and_names_the_level() -> Outcome {
    let app = App::new().await?;
    let sources = ("sources.follow", json!({ "company": "Kelpie Pay" }));
    for (tool, args) in [
        ("scan.run", json!({})),
        ("apply.start", json!({ "id": "a" })),
        sources,
    ] {
        let chat = asked_at(&app, "read_only", tool, args, &[]).await?;
        assert_eq!(shown(&chat)[1..], refused("read_only"), "{tool}");
    }
    let scans = app
        .call("operations.list", json!({ "kind": "scan" }))
        .await?;
    assert_eq!(scans["total"], 0);
    let chat = asked_at(
        &app,
        "read_only",
        "jobs.list",
        json!({}),
        &[says("You have 0 jobs.")],
    )
    .await?;
    assert_eq!(shown(&chat)[1].2, "done", "it still reads the user's data");
    Ok(())
}
