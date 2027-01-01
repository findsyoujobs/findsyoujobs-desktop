use super::*;

const FRONTEND: [&str; 3] = [
    "Tideline Systems",
    "Frontend Engineer",
    "https://job-boards.greenhouse.io/tideline/jobs/4410099",
];

#[tokio::test]
async fn r10_12_a_mail_that_fits_2_applications_moves_neither_and_the_candidate_picks_1() -> Outcome
{
    let app = App::connected().await?;
    let backend = app.queued(TIDELINE).await?;
    let frontend = app.queued(FRONTEND).await?;
    app.arrives("unnamed-role-rejection", 5)?;
    app.check().await?;
    for id in [&backend, &frontend] {
        let application = app.application(id).await?;
        assert_eq!(application["card"]["stage"], "queued");
        assert_eq!(application["card"]["news"], Value::Null);
        assert_eq!(
            application["mails"][0]["beside"].as_array().map(Vec::len),
            Some(2)
        );
    }
    let mail = app.signals().await?[0]["id"].clone();
    let attach = json!({ "mail_id": mail, "application_id": frontend });
    let attached = app.call("mail.attach", attach.clone()).await?;
    assert_eq!(attached["moved_to"], "rejected");
    assert_eq!(app.stage(&frontend).await?, "rejected");
    assert_eq!(app.stage(&backend).await?, "queued");
    assert_eq!(app.application(&backend).await?["mails"], json!([]));
    assert_eq!(
        code(app.call("mail.attach", attach).await),
        Some(ErrorCode::MailMoved)
    );
    Ok(())
}

#[tokio::test]
async fn r10_17_an_unmatched_mail_is_kept_and_its_sender_is_known_once_it_is_attached() -> Outcome {
    let app = App::connected().await?;
    let id = app.queued(NORTHWIND).await?;
    let from = "Mira Holt <mira@talentbridge.example>";
    let text = "We would like to schedule a call with you.";
    let first = written("a", from, "Interview for your application", text);
    app.receives(3, &first)?;
    app.check().await?;
    let mail = app.signals().await?[0].clone();
    assert_eq!(
        (&mail["beside"], &mail["kind"]),
        (&json!([]), &json!("interview"))
    );
    assert_eq!(app.stage(&id).await?, "queued");
    let attach = json!({ "mail_id": mail["id"], "application_id": id });
    app.call("mail.attach", attach).await?;
    assert_eq!(app.stage(&id).await?, "interviewing");
    let bad = "Unfortunately, we are not moving forward with your application.";
    app.receives(6, &written("b", from, "Update", bad))?;
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "rejected");
    for (mail, application, expected) in [
        ("none", id.as_str(), ErrorCode::UnknownMail),
        (
            mail["id"].as_str().unwrap_or_default(),
            "none",
            ErrorCode::UnknownApplication,
        ),
    ] {
        let input = json!({ "mail_id": mail, "application_id": application });
        assert_eq!(code(app.call("mail.attach", input).await), Some(expected));
    }
    Ok(())
}

#[tokio::test]
async fn a_mail_about_another_role_at_the_same_employer_moves_nothing() -> Outcome {
    let app = App::connected().await?;
    let id = app.queued(TIDELINE).await?;
    app.arrives("other-role-rejection", 5)?;
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "queued");
    assert_eq!(app.signals().await?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn r10_5_the_same_mail_in_2_folders_or_under_a_new_number_counts_once() -> Outcome {
    let app = App::connected().await?;
    let id = app.queued(TIDELINE).await?;
    app.mail.add_folder("Jobs", "");
    let raw = fixture("greenhouse-receipt")?;
    let unnamed = String::from_utf8(raw.clone())?.replace("Message-ID", "X-Id");
    for folder in ["INBOX", "Jobs"] {
        app.mail.deliver(folder, DEC_1 + DAY, &raw)?;
        app.mail
            .deliver(folder, DEC_1 + 2 * DAY, unnamed.as_bytes())?;
    }
    app.check().await?;
    assert_eq!(app.count("SELECT count(*) FROM mails").await?, 2);
    app.mail.renumber("INBOX")?;
    app.check().await?;
    assert_eq!(app.count("SELECT count(*) FROM mails").await?, 2);
    let renumbered = "SELECT count(*) FROM mail_folders WHERE cursor = '8:42'";
    assert_eq!(app.count(renumbered).await?, 1);
    let application = app.application(&id).await?;
    assert_eq!(application["history"].as_array().map(Vec::len), Some(2));
    Ok(())
}

#[tokio::test]
async fn the_mark_on_a_card_goes_once_the_candidate_saw_the_mail() -> Outcome {
    let app = App::connected().await?;
    let id = app.queued(TIDELINE).await?;
    app.arrives("greenhouse-receipt", 1)?;
    app.check().await?;
    app.call("mail.seen", json!({ "id": id })).await?;
    let is_new = &app.application(&id).await?["card"]["has_new_mail"];
    assert_eq!(is_new, false);
    app.arrives("rejection", 4)?;
    app.check().await?;
    let is_new = &app.application(&id).await?["card"]["has_new_mail"];
    assert_eq!(is_new, true);
    Ok(())
}

const UNNAMED: &str = "We received your application and will read it soon.";

fn unnamed_receipt(id: &str) -> Vec<u8> {
    let from = "Tideline Systems <no-reply@us.greenhouse-mail.io>";
    written(id, from, "Your application to Tideline Systems", UNNAMED)
}

impl App {
    /// Where the form of an application stands, and the mails the candidate has to tell apart for it.
    async fn unclear(&self, id: &str) -> Outcome<(Value, Vec<Value>)> {
        let card = self.application(id).await?["card"]["form"].clone();
        let form = self.call("apply.get", json!({ "id": id })).await?;
        let receipts = form["receipts"].as_array().ok_or("no list of receipts")?;
        Ok((
            card,
            receipts.iter().map(|mail| mail["id"].clone()).collect(),
        ))
    }
}

#[tokio::test]
async fn r10_19_a_receipt_that_fits_2_forms_asks_once_and_none_of_these_stays() -> Outcome {
    let app = App::connected().await?;
    let backend = app.queued(TIDELINE).await?;
    let frontend = app.queued(FRONTEND).await?;
    let runs = [
        app.submits_unclearly(&backend, 1).await?,
        app.submits_unclearly(&frontend, 2).await?,
    ];
    app.check().await?;
    assert_eq!(app.unclear(&backend).await?, (json!("unconfirmed"), vec![]));

    app.receives(3, &unnamed_receipt("one"))?;
    app.check().await?;
    let mail = app.signals().await?[0]["id"].clone();
    for id in [&backend, &frontend] {
        let expected = (json!("which_mail"), vec![mail.clone()]);
        assert_eq!(app.unclear(id).await?, expected);
    }
    let detach = json!({ "mail_ids": [mail], "application_id": backend });
    app.call("mail.detach", detach.clone()).await?;
    assert_eq!(app.stage(&frontend).await?, "applied");
    assert_eq!(app.run_status(runs[1].clone()).await?, Status::Submitted);

    app.mail.renumber("INBOX")?;
    app.check().await?;
    assert_eq!(app.unclear(&backend).await?, (json!("unconfirmed"), vec![]));
    assert_eq!(app.run_status(runs[0].clone()).await?, Status::Unconfirmed);
    let again = app.call("mail.detach", detach).await;
    assert_eq!(code(again), Some(ErrorCode::MailMoved));
    Ok(())
}

#[tokio::test]
async fn r10_19_a_mailbox_connected_days_after_the_press_settles_2_forms_by_2_receipts() -> Outcome
{
    let app = App::new().await?;
    let backend = app.queued(TIDELINE).await?;
    let frontend = app.queued(FRONTEND).await?;
    app.submits_unclearly(&backend, 1).await?;
    app.submits_unclearly(&frontend, 1).await?;
    app.receives(4, &unnamed_receipt("one"))?;
    app.receives(5, &unnamed_receipt("two"))?;
    app.call("mail.enable", json!({})).await?;
    app.connect(PASSWORD, json!({ "folder": null })).await?;
    app.check().await?;
    for id in [&backend, &frontend] {
        assert_eq!(app.stage(id).await?, "applied");
        assert_eq!(app.unclear(id).await?, (Value::Null, vec![]));
    }
    Ok(())
}
