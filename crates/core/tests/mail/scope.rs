use std::pin::pin;
use std::sync::mpsc;

use super::*;
use findsyoujobs_core::mail::watch;
use futures_util::FutureExt;
use tokio::sync::mpsc::unbounded_channel;

#[tokio::test]
async fn r10_1_the_app_sends_only_commands_that_read() -> Outcome {
    let app = App::connected().await?;
    app.queued(TIDELINE).await?;
    app.arrives("greenhouse-receipt", 1)?;
    app.receives(
        1,
        &written("lunch", "Friend <f@home.example>", "Lunch?", "At 1?"),
    )?;
    app.receives(
        2,
        &written("own", ADDRESS, "Your application to Tideline Systems", "Hi"),
    )?;
    app.check().await?;
    let headers = "(UID INTERNALDATE BODY.PEEK[HEADER.FIELDS (FROM SUBJECT MESSAGE-ID)])";
    assert_eq!(
        app.mail.commands(),
        [
            "LOGIN",
            "LIST \"\" *",
            "EXAMINE \"INBOX\"",
            "UID SEARCH SINCE 15-Nov-2026",
            &format!("UID FETCH 1,2,3 {headers}"),
            "UID FETCH 1 (UID BODY.PEEK[]<0.524288>)",
            "LOGOUT",
        ]
    );
    app.mail.forget_commands();
    app.check().await?;
    let search = "UID SEARCH UID 4:*".to_owned();
    assert!(app.mail.commands().contains(&search));
    Ok(())
}

#[tokio::test]
async fn r10_4b_the_app_reads_nothing_before_a_pick_and_only_the_picked_folder_after() -> Outcome {
    let app = App::new().await?;
    let id = app.queued(TIDELINE).await?;
    app.mail
        .add_folder("Bewerbungen &- &ANw-bersicht", "\\HasNoChildren");
    app.mail.add_folder("Sent", "\\Sent");
    app.arrives("rejection", 5)?;
    let folder = "Bewerbungen &- &ANw-bersicht";
    app.mail
        .deliver(folder, DEC_1 + DAY, &fixture("greenhouse-receipt")?)?;
    app.call("mail.enable", json!({})).await?;
    app.connect(PASSWORD, Value::Null).await?;
    let refused = app.call("mail.check_now", json!({})).await;
    assert_eq!(code(refused), Some(ErrorCode::NoMailbox));
    let folders = app.call("mail.folders", json!({})).await?;
    let expected = json!({ "folders": [
        { "name": "INBOX", "label": "INBOX" },
        { "name": folder, "label": "Bewerbungen & Übersicht" },
    ] });
    assert_eq!(folders, expected);
    let reads = json!({ "reads": { "folder": folder } });
    let status = app.call("mail.settings.set", reads).await?;
    let picked = json!({ "folder": folder, "label": "Bewerbungen & Übersicht" });
    assert_eq!(status["mailbox"]["reads"], picked);
    app.mail.forget_commands();
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "applied");
    let opened = app.mail.commands();
    let opened: Vec<_> = opened
        .iter()
        .filter(|command| command.starts_with("EXAMINE"))
        .collect();
    assert_eq!(opened, [&format!("EXAMINE \"{folder}\"")]);
    Ok(())
}

#[tokio::test]
async fn r10_5_a_folder_with_all_mail_stands_for_the_others_and_spam_is_read_too() -> Outcome {
    let app = App::connected().await?;
    app.mail.add_folder("[Gmail]", "\\Noselect");
    app.mail.add_folder("[Gmail]/All Mail", "\\All");
    app.mail.add_folder("[Gmail]/Spam", "\\Junk");
    app.mail.add_folder("[Gmail]/Trash", "\\Trash");
    app.check().await?;
    let opened = app.mail.commands();
    let opened: Vec<_> = opened
        .iter()
        .filter(|command| command.starts_with("EXAMINE"))
        .collect();
    assert_eq!(
        opened,
        ["EXAMINE \"[Gmail]/All Mail\"", "EXAMINE \"[Gmail]/Spam\""]
    );
    Ok(())
}

#[tokio::test]
async fn r10_16_the_app_checks_by_itself_every_10_minutes() -> Outcome {
    let app = App::connected().await?;
    let id = app.queued(TIDELINE).await?;
    tokio::spawn(watch(app.ctx.clone()));
    let done = "SELECT count(*) FROM operations WHERE kind = 'mail_check' AND state = 'succeeded'";
    app.until(done, 1).await?;
    app.arrives("greenhouse-receipt", 1)?;
    app.seam.run(Duration::from_mins(9));
    assert_eq!(app.count(done).await?, 1);
    app.seam.run(Duration::from_mins(1));
    app.until(done, 2).await?;
    assert_eq!(app.stage(&id).await?, "applied");
    let by = "SELECT count(*) FROM operations WHERE requested_by = 'schedule'";
    assert_eq!(app.count(by).await?, 2);
    Ok(())
}

#[tokio::test]
async fn r10_5_a_check_that_breaks_off_keeps_the_200_mails_it_got_through() -> Outcome {
    let app = App::connected().await?;
    let id = app.queued(TIDELINE).await?;
    app.arrives("greenhouse-receipt", 1)?;
    for _ in 1..200 {
        app.receives(
            1,
            &written("lunch", "Friend <f@home.example>", "Lunch?", "At 1?"),
        )?;
    }
    app.arrives("rejection", 5)?;
    app.mail.break_on(Some("UID FETCH 201 "));
    let status = app.check().await?;
    assert_eq!(status["mailbox"]["error_code"], "mail_unreachable");
    assert_eq!(app.stage(&id).await?, "applied");
    app.mail.break_on(None);
    app.mail.forget_commands();
    let status = app.check().await?;
    assert_eq!(status["mailbox"]["error_code"], Value::Null);
    assert_eq!(app.stage(&id).await?, "rejected");
    let searches: Vec<_> = app.mail.commands();
    assert!(searches.contains(&"UID SEARCH UID 201:*".to_owned()));
    Ok(())
}

#[tokio::test]
async fn r10_3_mail_that_is_turned_off_stops_a_check_that_runs() -> Outcome {
    let app = App::connected().await?;
    app.queued(TIDELINE).await?;
    app.arrives("greenhouse-receipt", 1)?;
    let (tell, mut keeps_a_mail) = unbounded_channel();
    let (release, released) = mpsc::channel::<()>();
    app.ctx.store.before_commit(move |db| {
        let mails = db.query_row("SELECT count(*) FROM mails", [], |row| row.get(0));
        if mails == Ok(1) {
            tell.send(()).unwrap_or_default();
            while released.recv().is_ok() {}
        }
    })?;
    app.call("mail.check_now", json!({})).await?;
    let limit = Deadline::lasting(Duration::from_secs(30));
    let kept = Clock::start(0).within(limit, keeps_a_mail.recv()).await?;
    kept.ok_or("the store is gone")?;
    let mut off = pin!(app.call("mail.disable", json!({})));
    assert!(off.as_mut().now_or_never().is_none(), "the store was free");
    drop(release);
    off.await?;
    app.settled().await?;
    let stopped =
        "SELECT count(*) FROM operations WHERE kind = 'mail_check' AND state = 'cancelled'";
    assert_eq!(app.count(stopped).await?, 1);
    Ok(())
}
