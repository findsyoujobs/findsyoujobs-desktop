use super::*;
use findsyoujobs_core::mail::{wait_for_verification, watch};

#[tokio::test]
async fn r10_3_with_mail_off_nothing_connects() -> Outcome {
    let app = App::new().await?;
    let whole = json!({ "folder": null });
    assert_eq!(
        code(app.connect(PASSWORD, whole.clone()).await),
        Some(ErrorCode::MailOff)
    );
    for action in ["mail.check_now", "mail.folders"] {
        let refused = app.call(action, json!({})).await;
        assert_eq!(code(refused), Some(ErrorCode::MailOff), "{action}");
    }
    assert_eq!(app.mail.connections(), 0);

    app.call("mail.enable", json!({})).await?;
    app.connect(PASSWORD, whole).await?;
    let status = app.call("mail.disable", json!({})).await?;
    assert_eq!(
        (&status["is_on"], &status["agreed_at"]),
        (&json!(false), &json!(NOW))
    );
    let connections = app.mail.connections();
    tokio::spawn(watch(app.ctx.clone()));
    app.seam.run(Duration::from_hours(1));
    let limit = Deadline::MAIL_CODE;
    let waited = wait_for_verification(&app.ctx, "none", 0, limit).await;
    assert_eq!(code(waited), Some(ErrorCode::MailOff));
    app.settled().await?;
    assert_eq!(app.mail.connections(), connections);
    assert_eq!(app.count("SELECT count(*) FROM operations").await?, 0);
    Ok(())
}

#[tokio::test]
async fn r10_15_a_refused_password_is_tried_once_and_the_checks_stop_until_a_reconnect() -> Outcome
{
    let app = App::connected().await?;
    app.mail.refuse(Some(
        "[AUTHENTICATIONFAILED] Invalid credentials for asha.raman.jobs@example.com",
    ));
    tokio::spawn(watch(app.ctx.clone()));
    let failed = "SELECT count(*) FROM operations WHERE state = 'failed'";
    app.until(failed, 1).await?;
    assert_eq!(app.mail.commands(), ["LOGIN"]);
    for _ in 0..3 {
        app.seam.run(Duration::from_mins(10));
    }
    let status = app.settled().await?;
    assert_eq!(status["mailbox"]["error_code"], "mail_refused");
    assert_eq!(app.mail.commands(), ["LOGIN"]);
    let details = "SELECT count(*) FROM operations WHERE error_detail LIKE '%asha%'
        OR error_detail LIKE '%abcd%' OR input LIKE '%asha%'";
    assert_eq!(app.count(details).await?, 0);

    app.mail.refuse(None);
    app.connect(PASSWORD, Value::Null).await?;
    let done = "SELECT count(*) FROM operations WHERE state = 'succeeded'";
    app.until(done, 1).await?;
    let status = app.settled().await?;
    assert_eq!(status["mailbox"]["error_code"], Value::Null);
    let reads = json!({ "folder": null, "label": null });
    assert_eq!(status["mailbox"]["reads"], reads);
    Ok(())
}

#[tokio::test]
async fn a_server_with_no_room_for_a_sign_in_says_nothing_about_the_password() -> Outcome {
    let app = App::connected().await?;
    for answer in ["[UNAVAILABLE] Try later", "[LIMIT] Too many connections"] {
        app.mail.refuse(Some(answer));
        let status = app.check().await?;
        assert_eq!(
            status["mailbox"]["error_code"], "mail_unreachable",
            "{answer}"
        );
    }
    app.mail
        .refuse(Some("Your limit of wrong passwords is near"));
    let status = app.check().await?;
    assert_eq!(status["mailbox"]["error_code"], "mail_refused");
    Ok(())
}

#[tokio::test]
async fn r10_4b_a_folder_that_the_mailbox_no_longer_has_says_so_until_it_is_back() -> Outcome {
    let app = App::connected().await?;
    for (answer, says) in [
        ("[NONEXISTENT] Unknown Mailbox: Jobs", "mail_folder_gone"),
        ("Mailbox doesn't exist: Jobs", "mail_folder_gone"),
        ("[INUSE] Try later", "mail_unreachable"),
    ] {
        app.mail.close_folders(Some(answer));
        let status = app.check().await?;
        assert_eq!(status["mailbox"]["error_code"], says, "{answer}");
    }
    app.mail.close_folders(None);
    let status = app.check().await?;
    assert_eq!(status["mailbox"]["error_code"], Value::Null);
    Ok(())
}

#[tokio::test]
async fn r10_4_a_mailbox_is_kept_only_when_the_server_takes_the_password() -> Outcome {
    let app = App::new().await?;
    app.call("mail.enable", json!({})).await?;
    let whole = json!({ "folder": null });
    let refused = app.connect("wrong", whole.clone()).await;
    assert_eq!(code(refused), Some(ErrorCode::MailRefused));
    assert_eq!(
        app.call("mail.status", json!({})).await?["mailbox"],
        Value::Null
    );
    let spaced = app.connect(" abcd efgh ijkl mnop ", whole).await?;
    assert_eq!(spaced["mailbox"]["address"], ADDRESS);
    assert!(!spaced.to_string().contains("abcd"));
    for (field, value) in [
        ("address", json!("asha")),
        ("address", json!("@example.com")),
        ("host", json!(" ")),
        ("port", json!(0)),
        ("password", json!(" ")),
    ] {
        let mut input = json!({
            "address": ADDRESS, "host": HOST, "port": app.mail.port(), "password": PASSWORD,
        });
        input[field] = value;
        let refused = app.call("mail.connect", input).await;
        assert_eq!(code(refused), Some(ErrorCode::InvalidInput), "{field}");
    }
    Ok(())
}

#[tokio::test]
async fn a_server_whose_certificate_nobody_signed_gets_no_password() -> Outcome {
    let app = App::connected().await?;
    let other = FakeMail::start(ADDRESS, PASSWORD).await?;
    let input = json!({
        "address": ADDRESS, "host": HOST, "port": other.port(), "password": PASSWORD,
    });
    let refused = app.call("mail.connect", input).await;
    assert_eq!(code(refused), Some(ErrorCode::MailUnreachable));
    assert_eq!(other.commands(), Vec::<String>::new());
    Ok(())
}

#[tokio::test]
async fn r10_3_a_disconnect_deletes_the_password_and_every_mail_and_leaves_the_stages() -> Outcome {
    let app = App::connected().await?;
    let id = app.queued(TIDELINE).await?;
    app.arrives("greenhouse-receipt", 1)?;
    app.check().await?;
    let status = app.call("mail.disconnect", json!({})).await?;
    assert_eq!(status["mailbox"], Value::Null);
    assert!(app.ctx.secrets.get("mail/imap".to_owned()).await?.is_none());
    for table in [
        "SELECT count(*) FROM mails",
        "SELECT count(*) FROM mail_folders",
        "SELECT count(*) FROM mail_applications",
    ] {
        assert_eq!(app.count(table).await?, 0, "{table}");
    }
    let application = app.application(&id).await?;
    assert_eq!(application["card"]["stage"], "applied");
    assert_eq!(application["history"][0]["mail"], Value::Null);
    let refused = app.call("mail.check_now", json!({})).await;
    assert_eq!(code(refused), Some(ErrorCode::NoMailbox));
    Ok(())
}
