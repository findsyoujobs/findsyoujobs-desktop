//! Gmail finds a mail by its id wherever it is. A mail that left the part of the mailbox that the app may
//! read goes to no model.

use super::google::AtGoogle;
use super::reads_again::{GONE, IS_RECEIPT, READS, receipt};
use super::web::google::FakeGoogle;
use super::*;
use model::{connect_to, streamed};

/// What the candidate does to a mail in Gmail.
type Change = fn(&FakeGoogle, &str);

/// The app at a Gmail with the label `Jobs`, 1 application and a mail of it that no rule can sort. The
/// app may read `folder`, and no model may read mail yet.
async fn at_gmail(folder: Value) -> Outcome<(AtGoogle, FakeLlm, String, String)> {
    let at = AtGoogle::new().await?;
    let fake = FakeLlm::start().await?;
    connect_to(&fake, &at.app.ctx).await?;
    let id = at.app.queued(TIDELINE).await?;
    at.google.add_label("Label_7", "Jobs");
    let labels = ["INBOX", "Label_7"];
    let mail = at.google.deliver(&labels, DEC_1 + DAY, &receipt());
    at.signs_in().await?;
    at.app.picks(folder).await?;
    at.app.check().await?;
    assert_eq!(at.app.signals().await?.len(), 1);
    at.google.asked();
    Ok((at, fake, id, mail))
}

#[tokio::test]
async fn r10_4b_a_mail_that_left_its_gmail_folder_goes_to_no_model() -> Outcome {
    let (jobs, all) = (json!("Jobs"), Value::Null);
    let cases: [(&str, &Value, Change); 6] = [
        ("unlabelled", &jobs, |google, mail| {
            google.unlabel(mail, "Label_7");
        }),
        ("trashed", &jobs, |google, mail| google.label(mail, "TRASH")),
        ("spam", &jobs, |google, mail| google.label(mail, "SPAM")),
        ("no label", &jobs, |google, _| google.drop_label("Label_7")),
        ("deleted", &jobs, |google, mail| google.delete(mail)),
        ("trashed", &all, |google, mail| google.label(mail, "TRASH")),
    ];
    for (how, folder, leaves) in cases {
        let (at, fake, id, mail) = at_gmail(folder.clone()).await?;
        leaves(&at.google, &mail);
        at.app.lets_a_model_read(true).await?;
        at.app.settled().await?;
        assert_eq!(at.app.count(READS).await?, 1, "{how} {folder}");
        assert_eq!(at.app.count(GONE).await?, 1, "{how} {folder}");
        at.app.check().await?;
        assert_eq!(fake.requests().len(), 0, "{how} {folder}");
        assert_eq!(at.app.gave_up_by(&id).await?, "mail_gone");
        let asked = at.google.asked().join("\n");
        assert!(!asked.contains("format=raw"), "{how} {folder}: {asked}");
    }
    Ok(())
}

/// All mail includes Spam, which is a folder of its own.
#[tokio::test]
async fn r10_5_a_mail_that_went_to_spam_is_read_there_if_the_candidate_picked_all_mail() -> Outcome
{
    let (at, fake, id, mail) = at_gmail(Value::Null).await?;
    at.google.label(&mail, "SPAM");
    at.app.lets_a_model_read(true).await?;
    at.app.settled().await?;
    assert_eq!(fake.requests().len(), 0);
    fake.script(streamed(IS_RECEIPT));
    at.app.check().await?;
    assert_eq!(at.app.stage(&id).await?, "applied");
    Ok(())
}

#[tokio::test]
async fn r10_13_a_gmail_mail_is_read_again_only_once_its_folder_holds_it_again() -> Outcome {
    let cases: [(Value, Change, Change); 2] = [
        (
            json!("Jobs"),
            |google, mail| google.unlabel(mail, "Label_7"),
            |google, mail| google.label(mail, "Label_7"),
        ),
        (
            Value::Null,
            |google, mail| google.label(mail, "TRASH"),
            |google, mail| {
                google.unlabel(mail, "TRASH");
                google.label(mail, "INBOX");
            },
        ),
    ];
    for (folder, leaves, comes_back) in cases {
        let (at, fake, id, mail) = at_gmail(folder).await?;
        fake.script(streamed("no idea"));
        at.app.lets_a_model_read(true).await?;
        at.app.settled().await?;
        leaves(&at.google, &mail);
        for _ in 0..3 {
            at.app.checks_by_itself().await?;
        }
        assert_eq!(at.app.count(READS).await?, 1 + 1);
        assert_eq!(at.app.gave_up_by(&id).await?, "mail_gone");
        assert_eq!(fake.requests().len(), 1);

        comes_back(&at.google, &mail);
        fake.script(streamed(IS_RECEIPT));
        at.app.checks_by_itself().await?;
        assert_eq!(at.app.stage(&id).await?, "applied");
    }
    Ok(())
}
