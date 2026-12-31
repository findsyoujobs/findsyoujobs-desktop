use findsyoujobs_core::error::ErrorCode;
use serde_json::{Value, json};

use super::turn::told;
use super::{App, Outcome, calls, code, says};

/// Casey calls 1 tool in a new chat. Returns the chat and the message of that call.
async fn changed(app: &App, tool: &str, args: Value) -> Outcome<(String, Value)> {
    let replies = [calls("I change it.", tool, args), says("Done.")];
    let chat = app.asked("Change it", &replies).await?;
    let id = chat["card"]["id"].as_str().ok_or("no id")?.to_owned();
    let mut messages = chat["messages"].as_array().into_iter().flatten();
    let call = messages.find(|message| message["role"] == "tool");
    Ok((id, call.ok_or("no call")?.clone()))
}

async fn undo(app: &App, chat: &str, message: &Value) -> Outcome<Value> {
    let input = json!({ "id": chat, "message_id": message["id"] });
    Ok(app.call("chats.undo", input).await?)
}

#[tokio::test]
async fn r13_2_a_changed_setting_names_its_old_value_and_the_user_puts_it_back() -> Outcome {
    let app = App::new().await?;
    for (tool, read, old, new, fields) in [
        (
            "settings.update",
            "settings.get",
            json!({ "spend_limit_day_usd": null, "theme": "system" }),
            json!({ "spend_limit_day_usd": 5.0, "theme": "dark" }),
            json!([
                { "name": "spend_limit_day_usd", "from": [], "to": ["5.0"] },
                { "name": "theme", "from": ["system"], "to": ["dark"] },
            ]),
        ),
        (
            "prefs.save",
            "prefs.get",
            json!({ "titles": ["Data engineer"], "pay_floor": null }),
            json!({
                "titles": ["Data engineer", "Analyst"],
                "pay_floor": { "amount": 2_500_000, "currency": "INR" },
                "freshness_days": 30,
            }),
            json!([
                { "name": "pay_floor", "from": [], "to": ["2500000 INR"] },
                { "name": "titles", "from": ["Data engineer"], "to": ["Data engineer", "Analyst"] },
            ]),
        ),
    ] {
        app.call(tool, old.clone()).await?;
        if tool == "prefs.save" {
            app.call(tool, json!({ "freshness_days": 30 })).await?;
        }
        let (chat, call) = changed(&app, tool, new).await?;
        assert_eq!(call["change"]["fields"], fields, "{tool}");
        assert_eq!(call["change"]["can_undo"], true);
        undo(&app, &chat, &call).await?;
        let kept = app.call(read, json!({})).await?;
        for (name, value) in old.as_object().ok_or("no fields")? {
            assert_eq!(&kept[name], value, "{name}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn r13_2_casey_changes_how_long_an_application_waits_and_the_user_puts_it_back() -> Outcome {
    let app = App::new().await?;
    let to = json!({ "wait_days": 3, "people_per_job": 2 });
    let (chat, call) = changed(&app, "people.set", to).await?;
    let fields = json!([{ "name": "wait_days", "from": ["2"], "to": ["3"] }]);
    assert_eq!(call["change"]["fields"], fields);
    let settings = async || {
        let account = app.call("people.get", json!({})).await?;
        Ok::<_, Box<dyn std::error::Error>>(account["settings"].clone())
    };
    assert_eq!(settings().await?["wait_days"], 3);
    undo(&app, &chat, &call).await?;
    assert_eq!(settings().await?["wait_days"], 2);
    Ok(())
}

#[tokio::test]
async fn r12_26_casey_keeps_who_refers_the_user_and_the_user_puts_it_back() -> Outcome {
    let app = App::new().await?;
    let job = app.job("Data-engineer").await?;
    let referrer = async || {
        let job = app.call("jobs.get", json!({ "id": job })).await?;
        Ok::<_, Box<dyn std::error::Error>>(job["referrer"].clone())
    };
    let mira = |may_name: bool| json!({ "name": "Mira K.", "contact": "", "may_name": may_name });
    let to = json!({ "id": job, "referrer": mira(false) });
    let (chat, call) = changed(&app, "jobs.set_referrer", to).await?;
    let fields = json!([
        { "name": "referrer_name", "from": [], "to": ["Mira K."] },
        { "name": "referrer_contact", "from": [], "to": [""] },
        { "name": "may_name_referrer", "from": [], "to": ["false"] },
    ]);
    assert_eq!(call["change"]["fields"], fields);
    undo(&app, &chat, &call).await?;
    assert_eq!(referrer().await?, json!(null));

    let to = json!({ "id": job, "referrer": mira(false) });
    app.call("jobs.set_referrer", to).await?;
    let to = json!({ "id": job, "referrer": mira(true) });
    let (chat, call) = changed(&app, "jobs.set_referrer", to).await?;
    let fields = json!([{ "name": "may_name_referrer", "from": ["false"], "to": ["true"] }]);
    assert_eq!(call["change"]["fields"], fields);
    undo(&app, &chat, &call).await?;
    assert_eq!(referrer().await?, mira(false));
    Ok(())
}

#[tokio::test]
async fn an_undone_change_is_undone_once_and_casey_knows() -> Outcome {
    let app = App::new().await?;
    let job = app.job("Data-engineer").await?;
    let (chat, call) = changed(&app, "jobs.trash", json!({ "id": job })).await?;
    assert_eq!(
        call["change"]["about"],
        json!(["Data-engineer", "Kelpie Pay"])
    );
    assert_eq!(call["change"]["fields"], json!([]));
    let chat_after = undo(&app, &chat, &call).await?;
    assert_eq!(chat_after["messages"][1]["change"]["can_undo"], false);
    let kept = app.call("jobs.get", json!({ "id": job })).await?;
    assert!(kept["trashed_at"].is_null(), "{kept}");
    let again = json!({ "id": chat, "message_id": call["id"] });
    assert_eq!(
        code(app.call("chats.undo", again).await),
        Some(ErrorCode::InvalidInput)
    );
    app.fake
        .script(super::model::streamed(&says("You put it back.")));
    app.send(&chat, "What now?").await?;
    app.rested(&chat).await?;
    let last = told(&app.fake.requests().pop().ok_or("no request")?)?;
    assert!(last[2].1.contains("The user undid this"), "{last:?}");
    Ok(())
}

#[tokio::test]
async fn each_change_that_another_action_takes_back_has_its_undo() -> Outcome {
    let app = App::new().await?;
    let sent = app.application("Data-engineer").await?;
    let sent = json!({ "id": sent });
    let stage = async || {
        Ok::<_, Box<dyn std::error::Error>>(app.call("applications.get", sent.clone()).await?)
    };

    let (chat, call) = changed(&app, "applications.archive", sent.clone()).await?;
    assert_eq!(
        call["change"]["about"],
        json!(["Data-engineer", "Kelpie Pay"])
    );
    assert_eq!(stage().await?["card"]["is_archived"], true);
    undo(&app, &chat, &call).await?;
    assert_eq!(stage().await?["card"]["is_archived"], false);

    let to = json!({ "id": sent["id"], "stage": "interviewing" });
    let (chat, call) = changed(&app, "applications.move", to).await?;
    let fields = json!([{ "name": "stage", "from": ["queued"], "to": ["interviewing"] }]);
    assert_eq!(call["change"]["fields"], fields);
    undo(&app, &chat, &call).await?;
    assert_eq!(stage().await?["card"]["stage"], "queued");

    let board = json!({ "company": "https://boards.greenhouse.io/kelpie" });
    let (chat, call) = changed(&app, "sources.follow", board).await?;
    let followed = async || {
        app.call("sources.list", json!({}))
            .await
            .map(|list| list.to_string().contains("kelpie"))
    };
    assert!(followed().await?);
    undo(&app, &chat, &call).await?;
    assert!(!followed().await?);
    Ok(())
}

/// With a resume in the store, a new route also starts the call that reads titles from it.
#[tokio::test]
async fn a_kind_of_work_goes_back_to_the_model_it_had() -> Outcome {
    let app = App::new().await?;
    let route = json!({ "kind": "mail", "provider": null });
    let (chat, call) = changed(&app, "llm.routes.set", route).await?;
    assert_eq!(call["change"]["fields"][0]["name"], "mail");
    assert_eq!(call["change"]["fields"][0]["to"], json!([]));
    undo(&app, &chat, &call).await?;
    let routes = app.call("llm.routes.get", json!({})).await?.to_string();
    assert!(!routes.contains("\"provider\":null"), "{routes}");
    Ok(())
}

#[tokio::test]
async fn a_call_that_changed_nothing_has_no_card_and_nothing_to_undo() -> Outcome {
    let app = App::new().await?;
    let kept = app
        .call("settings.update", json!({ "theme": "dark" }))
        .await?;
    assert_eq!(kept["theme"], "dark");
    for (tool, args) in [
        ("settings.update", json!({ "theme": "dark" })),
        ("jobs.list", json!({})),
        ("jobs.trash", json!({ "id": "no-job" })),
    ] {
        let (chat, call) = changed(&app, tool, args).await?;
        assert!(call["change"].is_null(), "{tool}: {call}");
        let undo = json!({ "id": chat, "message_id": call["id"] });
        assert_eq!(
            code(app.call("chats.undo", undo).await),
            Some(ErrorCode::InvalidInput)
        );
    }
    Ok(())
}
