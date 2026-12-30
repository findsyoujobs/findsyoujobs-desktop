use findsyoujobs_core::error::ErrorCode;
use serde_json::json;

use super::{App, Outcome, asked_at, code, says, shown};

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
