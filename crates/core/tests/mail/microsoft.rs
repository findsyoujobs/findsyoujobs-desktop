use std::sync::mpsc::channel;

use super::google::{Opened, assert_shows, beside, goodbye, visit};
use super::reads_again::{IS_RECEIPT, READS, receipt};
use super::web::microsoft::{self, FakeMicrosoft};
use super::*;
use findsyoujobs_core::mail::watch;
use findsyoujobs_core::secrets::Secret;
use model::{connect_to, streamed};
use url::Url;

const DONE: &str =
    "SELECT count(*) FROM operations WHERE kind = 'mail_check' AND state = 'succeeded'";
const TOKEN: &str = "mail/microsoft";

/// What the candidate does with a mail in Outlook.
type Change = fn(&FakeMicrosoft, &str) -> Outcome;

/// 1 run of the app, beside a Microsoft that knows it.
struct AtMicrosoft {
    app: App,
    microsoft: FakeMicrosoft,
    opened: Opened,
}

impl AtMicrosoft {
    async fn new() -> Outcome<Self> {
        let microsoft = FakeMicrosoft::start().await?;
        let trust = Trust::only(microsoft.authority())?;
        let mail = Postbox::trusting(trust).at_microsoft(microsoft.app()?);
        let (_, opening) = channel();
        let (app, opened) = beside(mail, opening).await?;
        Ok(Self {
            app,
            microsoft,
            opened,
        })
    }

    /// Signs in as a candidate for whom Microsoft's page ends as `end` says. Returns the state of mail and what
    /// their browser showed.
    async fn signs_in_with(
        &self,
        end: impl AsyncFnOnce(&Url) -> Outcome<Url>,
    ) -> Outcome<(Result<Value, CoreError>, String)> {
        let input = json!({
            "provider": "microsoft", "goodbye": goodbye(), "reads": { "folder": null },
        });
        let answers = async { visit(&end(&self.opened.next().await?).await?).await };
        let (status, shown) = tokio::join!(self.app.call("mail.sign_in", input), answers);
        Ok((status, shown?))
    }

    async fn signs_in(&self) -> Outcome<(Value, String)> {
        let yes = async |page: &Url| self.microsoft.says_yes(page);
        let (status, shown) = self.signs_in_with(yes).await?;
        Ok((status?, shown))
    }

    async fn token(&self) -> Outcome<Option<String>> {
        let token = self.app.ctx.secrets.get(TOKEN.to_owned()).await?;
        Ok(token.map(|token| token.expose().to_owned()))
    }

    fn arrives(&self, folder: &str, day: i64, raw: &[u8]) -> String {
        let folder = self.microsoft.id_of(folder);
        self.microsoft.deliver(&folder, DEC_1 + day * DAY, raw)
    }
}

#[tokio::test]
async fn r10_4_a_yes_at_microsoft_connects_the_mailbox_and_the_app_reads_it() -> Outcome {
    let at = AtMicrosoft::new().await?;
    let id = at.app.queued(TIDELINE).await?;
    at.arrives("Inbox", 1, &fixture("greenhouse-receipt")?);
    let (status, shown) = at.signs_in().await?;
    assert_shows(
        &shown,
        &["Connected &lt;here&gt;", "Close this &amp; go back."],
    );
    assert_eq!(
        status["mailbox"],
        json!({
            "provider": "microsoft", "address": microsoft::ADDRESS, "host": null, "port": null,
            "reads": { "folder": null, "label": null }, "read_at": null, "error_code": null,
        })
    );
    tokio::spawn(watch(at.app.ctx.clone()));
    at.app.until(DONE, 1).await?;
    assert_eq!(at.app.stage(&id).await?, "applied");
    at.arrives("Junk Email", 5, &fixture("rejection")?);
    at.app.seam.run(Duration::from_mins(10));
    at.app.until(DONE, 2).await?;
    assert_eq!(at.app.stage(&id).await?, "rejected");
    let kept = at.app.rows().await?.join("\n");
    assert!(!kept.contains("access-") && !kept.contains("refresh-"));
    Ok(())
}

/// Each token of Microsoft ends 90 days after Microsoft gave it.
#[tokio::test]
async fn r10_4_each_check_keeps_the_newer_token_that_microsoft_gives() -> Outcome {
    let at = AtMicrosoft::new().await?;
    at.signs_in().await?;
    assert_eq!(at.token().await?.as_deref(), Some("refresh-0"));
    for newest in ["refresh-1", "refresh-2"] {
        let status = at.app.check().await?;
        assert_eq!(status["mailbox"]["error_code"], Value::Null);
        assert_eq!(at.token().await?.as_deref(), Some(newest));
        at.microsoft.ends_older_tokens();
    }
    Ok(())
}

#[tokio::test]
async fn r10_3_a_newer_token_replaces_only_the_one_that_it_came_for() -> Outcome {
    let secrets = Secrets::in_memory()?;
    let secret = |value: &str| Secret::new(value.to_owned());
    for (kept, after) in [
        (None, None),
        (Some("old"), Some("new")),
        (Some("of another sign-in"), Some("of another sign-in")),
    ] {
        secrets.delete(TOKEN.to_owned()).await?;
        if let Some(kept) = kept {
            secrets.set(TOKEN.to_owned(), secret(kept)).await?;
        }
        let renewed = secrets.renew(TOKEN.to_owned(), secret("old"), secret("new"));
        renewed.await?;
        let now = secrets.get(TOKEN.to_owned()).await?;
        assert_eq!(now.as_ref().map(Secret::expose), after);
    }
    Ok(())
}

#[tokio::test]
async fn r10_4_a_sign_in_that_fails_at_microsoft_connects_nothing_and_says_why() -> Outcome {
    type Case = (
        fn(&FakeMicrosoft, &Url) -> Outcome<Url>,
        ErrorCode,
        &'static [&'static str],
    );
    let cases: [Case; 5] = [
        (
            FakeMicrosoft::says_no,
            ErrorCode::MailDenied,
            &["You said no."],
        ),
        (
            FakeMicrosoft::asks_an_administrator,
            ErrorCode::MailAppRefused,
            &[
                "It refused the app.",
                "access_denied: AADSTS90094: Administrator consent is required.",
            ],
        ),
        (
            |microsoft, page| {
                microsoft.refuse_app();
                microsoft.says_yes(page)
            },
            ErrorCode::MailAppRefused,
            &[
                "It refused the app.",
                "unauthorized_client: AADSTS700016: The application was not found in the directory.",
            ],
        ),
        (
            |microsoft, page| {
                microsoft.has_no_mailbox();
                microsoft.says_yes(page)
            },
            ErrorCode::MailNoInbox,
            &["It has no mailbox."],
        ),
        (
            |microsoft, page| {
                microsoft.names_no_address();
                microsoft.says_yes(page)
            },
            ErrorCode::MailUnreadable,
            &[],
        ),
    ];
    for (end, expected, words) in cases {
        let at = AtMicrosoft::new().await?;
        let end = async |page: &Url| end(&at.microsoft, page);
        let (refused, shown) = at.signs_in_with(end).await?;
        assert_eq!(code(refused), Some(expected));
        let (first, last) = ("Not connected", "Close this &amp; go back.");
        assert_shows(&shown, &[&[first], words, &[last]].concat());
        assert_eq!(at.token().await?, None, "{expected}");
        let status = at.app.call("mail.status", json!({})).await?;
        assert_eq!(status["mailbox"], Value::Null, "{expected}");
    }
    Ok(())
}

#[tokio::test]
async fn r10_15_a_sign_in_that_microsoft_ended_stops_the_checks_until_the_next_one() -> Outcome {
    let at = AtMicrosoft::new().await?;
    at.signs_in().await?;
    at.microsoft.sign_out();
    tokio::spawn(watch(at.app.ctx.clone()));
    let failed = "SELECT count(*) FROM operations WHERE state = 'failed'";
    at.app.until(failed, 1).await?;
    for _ in 0..3 {
        at.app.seam.run(Duration::from_mins(10));
    }
    let status = at.app.settled().await?;
    assert_eq!(status["mailbox"]["error_code"], "mail_refused");
    assert_eq!(at.app.count(failed).await?, 1);
    at.signs_in().await?;
    at.app.until(DONE, 1).await?;
    let status = at.app.settled().await?;
    assert_eq!(status["mailbox"]["error_code"], Value::Null);
    Ok(())
}

#[tokio::test]
async fn r10_3_a_sign_out_forgets_the_token_of_microsoft_and_the_mail() -> Outcome {
    let at = AtMicrosoft::new().await?;
    at.app.queued(TIDELINE).await?;
    at.arrives("Inbox", 1, &fixture("greenhouse-receipt")?);
    at.signs_in().await?;
    at.app.check().await?;
    assert_eq!(at.app.count("SELECT count(*) FROM mails").await?, 1);
    let status = at.app.call("mail.disconnect", json!({})).await?;
    assert_eq!(status["mailbox"], Value::Null);
    assert_eq!(at.token().await?, None);
    assert_eq!(at.app.count("SELECT count(*) FROM mails").await?, 0);
    Ok(())
}

#[tokio::test]
async fn r10_4b_the_app_opens_only_the_outlook_folder_that_the_candidate_picked() -> Outcome {
    let at = AtMicrosoft::new().await?;
    let id = at.app.queued(TIDELINE).await?;
    let inbox = at.microsoft.id_of("Inbox");
    let jobs = at.microsoft.add_folder(Some(&inbox), "Jobs");
    at.arrives("Inbox", 5, &fixture("rejection")?);
    at.arrives("Jobs", 1, &fixture("greenhouse-receipt")?);
    at.signs_in().await?;
    let folders = at.app.call("mail.folders", json!({})).await?;
    let names = ["Inbox", "Inbox/Jobs", "Junk Email"];
    let expected = names.map(|name| json!({ "name": name, "label": name }));
    assert_eq!(folders["folders"], json!(expected));
    at.app.picks(json!("Inbox/Jobs")).await?;
    at.microsoft.asked();
    at.app.check().await?;
    assert_eq!(at.app.stage(&id).await?, "applied");
    let asked = at.microsoft.asked();
    let read = asked
        .iter()
        .filter(|asked| asked.contains("/messages/delta"));
    let read: Vec<_> = read.collect();
    assert_eq!(read.len(), 1);
    assert!(read[0].contains(&jobs), "{read:?}");
    Ok(())
}

/// The app at a Microsoft with the folder `Jobs`, 1 application and a mail of it that no rule can sort. The
/// app may read `folder`, and no model may read mail yet.
async fn with_a_mail_in(folder: Value) -> Outcome<(AtMicrosoft, FakeLlm, String, String)> {
    let at = AtMicrosoft::new().await?;
    let fake = FakeLlm::start().await?;
    connect_to(&fake, &at.app.ctx).await?;
    let id = at.app.queued(TIDELINE).await?;
    at.microsoft.add_folder(None, "Jobs");
    let mail = at.arrives("Jobs", 1, &receipt());
    at.signs_in().await?;
    at.app.picks(folder).await?;
    at.app.check().await?;
    assert_eq!(at.app.signals().await?.len(), 1);
    at.microsoft.asked();
    Ok((at, fake, id, mail))
}

#[tokio::test]
async fn r10_4b_a_mail_that_left_its_outlook_folder_goes_to_no_model() -> Outcome {
    let cases: [(&str, Change); 5] = [
        ("moved", |microsoft, mail| {
            microsoft.move_to(mail, &microsoft.id_of("Inbox"))?;
            Ok(())
        }),
        ("moved with its id", |microsoft, mail| {
            microsoft.slide_to(mail, &microsoft.id_of("Inbox"))
        }),
        ("thrown away", |microsoft, mail| {
            microsoft.move_to(mail, &microsoft.id_of("Deleted Items"))?;
            Ok(())
        }),
        ("deleted", |microsoft, mail| {
            microsoft.delete(mail);
            Ok(())
        }),
        ("folder renamed", |microsoft, _| {
            microsoft.rename(&microsoft.id_of("Jobs"), "Old jobs");
            Ok(())
        }),
    ];
    for (how, leaves) in cases {
        let (at, fake, id, mail) = with_a_mail_in(json!("Jobs")).await?;
        leaves(&at.microsoft, &mail)?;
        at.app.lets_a_model_read(true).await?;
        at.app.settled().await?;
        assert_eq!(at.app.count(READS).await?, 1, "{how}");
        at.app.check().await?;
        assert_eq!(fake.requests().len(), 0, "{how}");
        assert_eq!(at.app.gave_up_by(&id).await?, "mail_gone", "{how}");
        let asked = at.microsoft.asked().join("\n");
        assert!(!asked.contains("$value"), "{how}: {asked}");
    }
    Ok(())
}

/// Microsoft gives a mail a new id when it moves, so the app finds it again by its message id.
#[tokio::test]
async fn r10_5_a_mail_that_moved_is_read_in_its_new_folder_if_the_candidate_picked_all_mail()
-> Outcome {
    let (at, fake, id, mail) = with_a_mail_in(Value::Null).await?;
    let inbox = at.microsoft.id_of("Inbox");
    at.microsoft.move_to(&mail, &inbox)?;
    fake.script(streamed(IS_RECEIPT));
    at.app.lets_a_model_read(true).await?;
    at.app.settled().await?;
    at.app.check().await?;
    assert_eq!(at.app.stage(&id).await?, "applied");
    assert_eq!(at.app.count("SELECT count(*) FROM mails").await?, 1);
    Ok(())
}

#[tokio::test]
async fn r10_5_a_place_that_microsoft_forgot_adds_no_mail_twice() -> Outcome {
    let at = AtMicrosoft::new().await?;
    let id = at.app.queued(TIDELINE).await?;
    at.arrives("Inbox", 1, &fixture("greenhouse-receipt")?);
    at.signs_in().await?;
    at.app.check().await?;
    at.microsoft.forget_places(410);
    at.arrives("Inbox", 5, &fixture("rejection")?);
    let status = at.app.check().await?;
    assert_eq!(status["mailbox"]["error_code"], Value::Null);
    assert_eq!(at.app.count("SELECT count(*) FROM mails").await?, 2);
    assert_eq!(at.app.stage(&id).await?, "rejected");
    Ok(())
}
