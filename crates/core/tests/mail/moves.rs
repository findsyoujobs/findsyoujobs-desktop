use super::*;

#[tokio::test]
async fn r10_12_each_mail_moves_its_own_application_and_a_second_check_changes_nothing() -> Outcome
{
    let app = App::connected().await?;
    let tideline = app.queued(TIDELINE).await?;
    let northwind = app.queued(NORTHWIND).await?;
    let lumen = app.queued(LUMEN).await?;
    let oakridge = app.queued(OAKRIDGE).await?;
    for name in [
        "greenhouse-receipt",
        "lever-receipt",
        "ashby-receipt",
        "workday-receipt",
        "newsletter",
        "broken-headers",
    ] {
        app.arrives(name, 1)?;
    }
    let status = app.check().await?;
    assert_eq!(status["mailbox"]["error_code"], Value::Null, "{status}");
    assert_eq!(status["mailbox"]["read_at"], NOW);
    for id in [&tideline, &northwind, &lumen, &oakridge] {
        let application = app.application(id).await?;
        assert_eq!(application["card"]["stage"], "applied", "{application}");
        assert_eq!(application["card"]["applied_at"], DEC_1 + DAY);
        assert_eq!(application["card"]["has_new_mail"], true);
        let last = &application["history"][0];
        assert_eq!(
            (&last["made_by"], &last["from_stage"]),
            (&json!("app"), &json!("queued"))
        );
        assert_eq!(last["mail"]["received_at"], DEC_1 + DAY);
        assert_eq!(application["mails"][0]["moved_to"], "applied");
    }
    assert_eq!(app.signals().await?.len(), 4);

    app.arrives("rejection", 5)?;
    app.arrives("assessment", 5)?;
    app.arrives("offer", 5)?;
    app.check().await?;
    assert_eq!(app.stage(&tideline).await?, "rejected");
    assert_eq!(app.stage(&northwind).await?, "interviewing");
    assert_eq!(app.stage(&lumen).await?, "offer");
    assert_eq!(app.stage(&oakridge).await?, "applied");
    let news = &app.application(&northwind).await?["card"]["news"];
    let expected =
        json!({ "kind": "assessment", "received_at": DEC_1 + 5 * DAY, "due_on": "2026-12-23" });
    assert_eq!(news, &expected);

    let before = app.rows().await?;
    app.mail.forget_commands();
    app.check().await?;
    assert_eq!(app.rows().await?, before);
    assert_eq!(app.fetched_mails(), 0);
    Ok(())
}

#[tokio::test]
async fn r10_12_a_move_that_the_candidate_took_back_stays_back_until_a_newer_mail() -> Outcome {
    let app = App::connected().await?;
    let id = app.queued(TIDELINE).await?;
    app.arrives("rejection", 5)?;
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "rejected");
    let back = json!({ "id": id, "stage": "applied" });
    app.call("applications.move", back).await?;
    app.receives(
        6,
        &written(
            "late",
            "Tideline Systems <no-reply@us.greenhouse-mail.io>",
            "Your application to Tideline Systems",
            "We would like to schedule a call with you.",
        ),
    )?;
    app.check().await?;
    assert_eq!(
        app.stage(&id).await?,
        "applied",
        "the mail is older than the move back"
    );
    app.receives(
        15,
        &written(
            "newer",
            "Tideline Systems <no-reply@us.greenhouse-mail.io>",
            "Your application to Tideline Systems",
            "We would like to schedule a call with you.",
        ),
    )?;
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "interviewing");
    Ok(())
}

#[tokio::test]
async fn mails_read_in_the_wrong_order_leave_the_application_where_the_newest_puts_it() -> Outcome {
    let app = App::connected().await?;
    let id = app.queued(LUMEN).await?;
    app.arrives("offer", 9)?;
    app.arrives("interview", 6)?;
    app.arrives("ashby-receipt", 1)?;
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "offer");
    assert_eq!(
        app.application(&id).await?["history"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    Ok(())
}

#[tokio::test]
async fn a_mail_that_came_before_the_application_moves_nothing() -> Outcome {
    let app = App::connected().await?;
    let id = app.queued(TIDELINE).await?;
    app.arrives("rejection", -3)?;
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "queued");
    assert_eq!(app.signals().await?[0]["beside"], json!([]));
    Ok(())
}

#[tokio::test]
async fn a_crash_between_the_mail_and_the_move_keeps_neither_and_the_next_check_does_both()
-> Outcome {
    let app = App::connected().await?;
    let tideline = app.queued(TIDELINE).await?;
    let northwind = app.queued(NORTHWIND).await?;
    app.arrives("greenhouse-receipt", 1)?;
    app.arrives("lever-receipt", 1)?;
    let breaks = "CREATE TRIGGER breaks BEFORE INSERT ON application_events
        WHEN NEW.application_id = (SELECT id FROM applications ORDER BY rowid DESC LIMIT 1)
        BEGIN SELECT RAISE(ABORT, 'the power went out'); END";
    let run = |sql: &'static str| app.ctx.store.write(move |db| Ok(db.execute_batch(sql)?));
    run(breaks).await?;
    let status = app.check().await?;
    assert_eq!(status["mailbox"]["error_code"], "store_failed");
    assert_eq!(app.stage(&tideline).await?, "applied");
    assert_eq!(app.stage(&northwind).await?, "queued");
    assert_eq!(app.count("SELECT count(*) FROM mails").await?, 1);
    assert_eq!(app.count("SELECT last_uid FROM mail_folders").await?, 1);
    run("DROP TRIGGER breaks").await?;
    app.check().await?;
    assert_eq!(app.stage(&northwind).await?, "applied");
    assert_eq!(app.count("SELECT count(*) FROM mails").await?, 2);
    Ok(())
}

#[tokio::test]
async fn a_server_that_breaks_off_fails_the_check_and_the_next_one_goes_on() -> Outcome {
    let app = App::connected().await?;
    let tideline = app.queued(TIDELINE).await?;
    let northwind = app.queued(NORTHWIND).await?;
    app.arrives("greenhouse-receipt", 1)?;
    app.arrives("lever-receipt", 1)?;
    app.mail.break_on(Some("UID FETCH 2 "));
    let status = app.check().await?;
    assert_eq!(
        status["mailbox"]["error_code"], "mail_unreachable",
        "{status}"
    );
    assert_eq!(app.stage(&tideline).await?, "applied");
    assert_eq!(app.stage(&northwind).await?, "queued");
    app.mail.break_on(None);
    let status = app.check().await?;
    assert_eq!(status["mailbox"]["error_code"], Value::Null);
    assert_eq!(app.stage(&northwind).await?, "applied");
    Ok(())
}
