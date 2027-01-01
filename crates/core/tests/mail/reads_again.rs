//! A mail that belongs to an application and that no model has sorted. Each check of the mailbox asks again.

use std::sync::atomic::{AtomicBool, Ordering};

use super::*;
use findsyoujobs_core::mail::watch;
use findsyoujobs_fake_llm::Reply;
use findsyoujobs_store::apply::{self, End, Status};
use findsyoujobs_store::mail::{Reads, pick};
use findsyoujobs_store::ops::Subject;
use model::{connect_to, streamed, streamed_after};

const FROM: &str = "Tideline Systems <no-reply@us.greenhouse-mail.io>";
const SUBJECT: &str = "News from Tideline Systems";
pub(super) const READS: &str = "SELECT count(*) FROM operations WHERE kind = 'mail'";
const CHECKS: &str =
    "SELECT count(*) FROM operations WHERE kind = 'mail_check' AND state = 'succeeded'";
const FAILED: &str = "SELECT count(*) FROM operations WHERE kind = 'mail' AND state = 'failed'";
/// The reads whose mail was no longer there.
pub(super) const GONE: &str = "SELECT count(*) FROM operations
    WHERE kind = 'mail' AND state = 'failed' AND error_code = 'mail_gone'";
pub(super) const IS_RECEIPT: &str = r#"{"kind": "confirmation"}"#;

/// A receipt whose words no rule of the app knows.
pub(super) fn receipt() -> Vec<u8> {
    let text = "Your papers reached our desk. A person looks at them this week.";
    written("receipt", FROM, SUBJECT, text)
}

/// The app with 1 application, a model that may read mail, and no mail yet.
async fn app() -> Outcome<(App, FakeLlm, String)> {
    let app = App::connected().await?;
    let fake = FakeLlm::start().await?;
    connect_to(&fake, &app.ctx).await?;
    app.lets_a_model_read(true).await?;
    let id = app.queued(TIDELINE).await?;
    Ok((app, fake, id))
}

impl App {
    pub(super) async fn lets_a_model_read(&self, may: bool) -> Outcome {
        let input = json!({ "uses_model": may });
        self.call("mail.settings.set", input).await?;
        Ok(())
    }

    /// Picks 1 folder, or all mail with `null`.
    pub(super) async fn picks(&self, folder: Value) -> Outcome {
        let input = json!({ "reads": { "folder": folder } });
        self.call("mail.settings.set", input).await?;
        Ok(())
    }

    /// The folders that the app opened since the test last forgot them.
    fn opened(&self) -> Vec<String> {
        let mut opened = self.mail.commands();
        opened.retain(|command| command.starts_with("EXAMINE"));
        opened
    }

    /// Lets 10 minutes pass, and waits until the check that the app then makes and its reads have ended.
    pub(super) async fn checks_by_itself(&self) -> Outcome {
        let checks = self.count(CHECKS).await?;
        let goes_on = tokio::spawn(watch(self.ctx.clone()));
        self.seam.run(Duration::from_mins(10));
        self.until(CHECKS, checks + 1).await?;
        goes_on.abort();
        self.settled().await?;
        Ok(())
    }

    /// Lets the next check ask the model, and turns mail off before the model answers.
    async fn cancels_a_read(&self, fake: &FakeLlm) -> Outcome {
        let (held, reached, _answer) = Reply::stream().hold();
        fake.script(held);
        self.call("mail.check_now", json!({})).await?;
        let limit = Deadline::lasting(Duration::from_secs(30));
        Clock::start(0).within(limit, reached).await??;
        self.call("mail.disable", json!({})).await?;
        self.settled().await?;
        self.call("mail.enable", json!({})).await?;
        Ok(())
    }

    /// Runs a read of the newest mail, as 1 that waited since before a change does.
    async fn reads_the_newest(&self) -> Outcome {
        let input = json!({ "id": self.signals().await?[0]["id"] });
        let (subject, runner) = (Subject::default(), &self.ctx.runner);
        runner
            .submit("mail", RequestedBy::App, subject, input)
            .await?;
        self.settled().await?;
        Ok(())
    }

    /// Why the app stopped its tries to sort the newest mail.
    pub(super) async fn gave_up_by(&self, id: &str) -> Outcome<Value> {
        let kept = self.signals().await?[0]["gave_up_by"].clone();
        let application = self.application(id).await?;
        assert_eq!(application["mails"][0]["gave_up_by"], kept);
        Ok(kept)
    }

    /// Keeps a run that pressed Submit on December 1 and could not find out if the form arrived.
    async fn submits_unclearly(&self, id: &str) -> Outcome<String> {
        let id = id.to_owned();
        let submit = move |db: &Connection| {
            db.execute(
                "INSERT INTO documents (id, application_id, operation_id, markdown, model,
                    resume_markdown, resume_version, created_at)
                VALUES ('paper', ?1, 'tailored', '# Asha', 'a-model', '# Asha', 1, 1)",
                [&id],
            )?;
            let run = apply::start(db, &id, "an-operation", "paper", TIDELINE[2], true, DEC_1)?;
            let run = run.ok_or_else(|| {
                StoreError::Panicked("an earlier run has clicked Submit".to_owned())
            })?;
            apply::submitting(db, &run, DEC_1, true)?;
            let end = End {
                status: Status::Unconfirmed,
                code: Some("submit_unconfirmed".to_owned()),
                detail: String::new(),
                final_url: TIDELINE[2].to_owned(),
                evidence_from: None,
                evidence: String::new(),
            };
            apply::end(db, &run, &end, DEC_1)?;
            Ok(run)
        };
        Ok(self.ctx.store.write(submit).await?)
    }

    async fn run_status(&self, run: String) -> Outcome<Status> {
        let run = self.ctx.store.read(move |db| apply::get(db, &run)).await?;
        Ok(run.ok_or("no run")?.status)
    }
}

#[tokio::test]
async fn r10_11_a_receipt_whose_read_was_cancelled_confirms_its_application_after_the_next_check()
-> Outcome {
    let (app, fake, id) = app().await?;
    let run = app.submits_unclearly(&id).await?;
    app.receives(2, &receipt())?;
    app.cancels_a_read(&fake).await?;
    assert_eq!(app.run_status(run.clone()).await?, Status::Unconfirmed);

    fake.script(streamed(IS_RECEIPT));
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "applied");
    assert_eq!(app.run_status(run).await?, Status::Submitted);
    assert_eq!(fake.requests().len(), 2);
    app.check().await?;
    assert_eq!(app.count(READS).await?, 2, "a sorted mail gets no read");
    Ok(())
}

#[tokio::test]
async fn r10_13_a_mail_that_came_before_the_model_may_read_is_read_once_it_may() -> Outcome {
    let (app, fake, id) = app().await?;
    app.lets_a_model_read(false).await?;
    app.receives(2, &receipt())?;
    app.check().await?;
    assert_eq!(app.count(READS).await?, 0);
    fake.script(streamed(IS_RECEIPT));
    app.lets_a_model_read(true).await?;
    app.settled().await?;
    assert_eq!(app.stage(&id).await?, "applied");
    Ok(())
}

#[tokio::test]
async fn r10_13_after_3_answers_that_name_no_kind_the_app_asks_no_more_and_says_why() -> Outcome {
    let (app, fake, id) = app().await?;
    app.receives(2, &receipt())?;
    for (tries, why) in [(1, None), (2, None), (3, Some("mail_unparseable"))] {
        fake.script(streamed("no idea"));
        app.check().await?;
        assert_eq!(app.gave_up_by(&id).await?, json!(why), "after {tries}");
    }
    app.checks_by_itself().await?;
    app.lets_a_model_read(true).await?;
    app.settled().await?;
    assert_eq!(fake.requests().len(), 3);
    assert_eq!(app.stage(&id).await?, "queued");
    Ok(())
}

#[tokio::test]
async fn r10_13_a_read_that_the_candidate_or_the_network_ends_is_none_of_the_3_tries() -> Outcome {
    let (app, fake, id) = app().await?;
    app.receives(2, &receipt())?;
    for _ in 0..3 {
        app.cancels_a_read(&fake).await?;
    }
    app.mail.break_on(Some("BODY.PEEK[]"));
    for _ in 0..3 {
        app.check().await?;
    }
    let broken =
        "SELECT count(*) FROM operations WHERE kind = 'mail' AND error_code = 'mail_unreachable'";
    assert_eq!(app.count(broken).await?, 3);
    assert_eq!(app.gave_up_by(&id).await?, Value::Null);
    app.mail.break_on(None);
    fake.script(streamed(IS_RECEIPT));
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "applied");
    Ok(())
}

#[tokio::test]
async fn r10_13_a_read_that_the_switch_for_the_model_ends_is_none_of_the_3_tries() -> Outcome {
    let (app, fake, id) = app().await?;
    app.lets_a_model_read(false).await?;
    app.receives(2, &receipt())?;
    app.check().await?;
    for _ in 0..3 {
        let (held, reached, _answer) = Reply::stream().hold();
        fake.script(held);
        app.lets_a_model_read(true).await?;
        let limit = Deadline::lasting(Duration::from_secs(30));
        Clock::start(0).within(limit, reached).await??;
        app.lets_a_model_read(false).await?;
        app.settled().await?;
    }
    assert_eq!(app.count("SELECT sort_attempts FROM mails").await?, 0);
    fake.script(streamed(IS_RECEIPT));
    app.lets_a_model_read(true).await?;
    app.settled().await?;
    assert_eq!(app.stage(&id).await?, "applied");
    Ok(())
}

#[tokio::test]
async fn r10_13_a_check_that_breaks_off_before_the_end_still_has_an_unsorted_mail_read() -> Outcome
{
    let (app, fake, id) = app().await?;
    app.receives(2, &receipt())?;
    app.cancels_a_read(&fake).await?;
    app.mail.break_on(Some("LIST"));
    fake.script(streamed(IS_RECEIPT));
    let status = app.check().await?;
    assert_eq!(status["mailbox"]["error_code"], "mail_unreachable");
    assert_eq!(app.stage(&id).await?, "applied");
    Ok(())
}

#[tokio::test]
async fn r10_13_a_mail_that_the_model_calls_unknown_is_sorted() -> Outcome {
    let (app, fake, id) = app().await?;
    app.receives(2, &receipt())?;
    fake.script(streamed(r#"{"kind": "unknown"}"#));
    app.check().await?;
    app.check().await?;
    assert_eq!(app.count(READS).await?, 1);
    let signal = &app.signals().await?[0];
    assert_eq!(
        (&signal["kind"], &signal["sorted_by"]),
        (&json!("unknown"), &json!("model"))
    );
    assert_eq!(app.gave_up_by(&id).await?, Value::Null);
    Ok(())
}

#[tokio::test]
async fn r10_13_a_mail_that_a_model_reads_now_gets_no_second_read() -> Outcome {
    let (app, fake, id) = app().await?;
    app.receives(2, &receipt())?;
    let (held, reached, answer) = Reply::stream().hold();
    fake.script(streamed_after(held, IS_RECEIPT));
    app.call("mail.check_now", json!({})).await?;
    let limit = Deadline::lasting(Duration::from_secs(30));
    Clock::start(0).within(limit, reached).await??;
    app.until(
        "SELECT count(*) FROM operations WHERE kind = 'mail_check' AND state = 'succeeded'",
        1,
    )
    .await?;
    app.call("mail.check_now", json!({})).await?;
    app.until(
        "SELECT count(*) FROM operations WHERE kind = 'mail_check' AND state = 'succeeded'",
        2,
    )
    .await?;
    app.lets_a_model_read(true).await?;
    answer.send(()).map_err(|()| "the call ended")?;
    app.settled().await?;
    assert_eq!(app.count(READS).await?, 1);
    assert_eq!(app.stage(&id).await?, "applied");
    Ok(())
}

#[tokio::test]
async fn r10_17_a_mail_that_fits_no_application_is_read_once_it_has_1() -> Outcome {
    let (app, fake, id) = app().await?;
    let from = "Oakmoor <no-reply@us.greenhouse-mail.io>";
    app.receives(
        2,
        &written("loose", from, "News from Oakmoor", "We keep your papers."),
    )?;
    app.check().await?;
    assert_eq!(app.count(READS).await?, 0);
    let mail = app.signals().await?[0]["id"].clone();
    let attach = json!({ "mail_id": mail, "application_id": id });
    app.call("mail.attach", attach).await?;
    fake.script(streamed(IS_RECEIPT));
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "applied");
    Ok(())
}

#[tokio::test]
async fn r10_13_a_mail_of_a_removed_application_is_not_read() -> Outcome {
    let (app, fake, id) = app().await?;
    app.receives(2, &receipt())?;
    app.cancels_a_read(&fake).await?;
    app.call("applications.remove", json!({ "id": id })).await?;
    app.check().await?;
    assert_eq!(app.count(READS).await?, 1);
    Ok(())
}

#[tokio::test]
async fn r10_5_a_mail_that_the_candidate_put_in_another_folder_or_the_server_numbered_anew_is_read_there()
-> Outcome {
    for is_moved in [true, false] {
        let (app, fake, id) = app().await?;
        app.mail.add_folder("Archive", "");
        app.receives(2, &receipt())?;
        app.cancels_a_read(&fake).await?;
        if is_moved {
            app.mail.move_mails("INBOX", "Archive")?;
        } else {
            app.mail.renumber("INBOX")?;
        }
        fake.script(streamed(IS_RECEIPT));
        app.check().await?;
        assert_eq!(app.stage(&id).await?, "applied", "moved: {is_moved}");
        assert_eq!(app.count("SELECT count(*) FROM mails").await?, 1);
    }
    Ok(())
}

#[tokio::test]
async fn r10_13_a_mail_that_the_candidate_deleted_is_read_once_it_is_back() -> Outcome {
    let (app, fake, id) = app().await?;
    app.mail.add_folder("Trash", "\\Trash");
    app.receives(2, &receipt())?;
    app.cancels_a_read(&fake).await?;
    app.mail.move_mails("INBOX", "Trash")?;
    for _ in 0..3 {
        app.checks_by_itself().await?;
    }
    assert_eq!(app.count(READS).await?, 1 + 1);
    app.check().await?;
    app.checks_by_itself().await?;
    assert_eq!(app.count(READS).await?, 1 + 2, "a press looks 1 time");
    assert_eq!(app.gave_up_by(&id).await?, "mail_gone");
    assert_eq!(fake.requests().len(), 1);

    app.mail.move_mails("Trash", "INBOX")?;
    fake.script(streamed(IS_RECEIPT));
    app.checks_by_itself().await?;
    assert_eq!(app.stage(&id).await?, "applied");
    Ok(())
}

#[tokio::test]
async fn r10_13_check_now_gives_a_mail_that_the_app_gave_up_on_1_more_try() -> Outcome {
    let (app, fake, id) = app().await?;
    app.receives(2, &receipt())?;
    for tries in 1..=5 {
        fake.script(streamed("no idea"));
        app.check().await?;
        assert_eq!(fake.requests().len(), tries);
    }
    assert_eq!(app.gave_up_by(&id).await?, "mail_unparseable");
    app.checks_by_itself().await?;
    assert_eq!(fake.requests().len(), 5);

    app.mail.add_folder("Work", "");
    app.picks(json!("Work")).await?;
    app.check().await?;
    assert_eq!(app.gave_up_by(&id).await?, "mail_unparseable");
    app.picks(Value::Null).await?;
    app.checks_by_itself().await?;
    assert_eq!(fake.requests().len(), 5);
    fake.script(streamed(IS_RECEIPT));
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "applied");
    assert_eq!(app.gave_up_by(&id).await?, Value::Null);
    Ok(())
}

/// The app with 1 mail that 3 answers of a model did not sort.
async fn gave_up() -> Outcome<(App, FakeLlm, String)> {
    let (app, fake, id) = app().await?;
    app.receives(2, &receipt())?;
    fake.otherwise(|_| streamed("no idea"));
    for _ in 0..3 {
        app.check().await?;
    }
    Ok((app, fake, id))
}

#[tokio::test]
async fn r10_13_the_reason_stays_until_the_1_more_try_has_a_result() -> Outcome {
    let (app, fake, id) = gave_up().await?;
    app.mail.break_on(Some("LOGIN"));
    app.check().await?;
    assert_eq!(app.gave_up_by(&id).await?, "mail_unparseable");
    app.mail.break_on(None);
    app.cancels_a_read(&fake).await?;
    assert_eq!(app.gave_up_by(&id).await?, "mail_unparseable");
    assert_eq!(fake.requests().len(), 3 + 1);
    for _ in 0..2 {
        app.checks_by_itself().await?;
        assert_eq!(app.gave_up_by(&id).await?, "mail_unparseable");
        assert_eq!(fake.requests().len(), 3 + 1 + 1);
    }
    Ok(())
}

#[tokio::test]
async fn r10_13_check_now_gives_a_mail_of_a_removed_application_no_try() -> Outcome {
    let (app, fake, id) = gave_up().await?;
    app.call("applications.remove", json!({ "id": id })).await?;
    app.check().await?;
    assert_eq!(app.signals().await?[0]["gave_up_by"], "mail_unparseable");
    app.call("applications.restore", json!({ "id": id }))
        .await?;
    app.checks_by_itself().await?;
    assert_eq!(app.gave_up_by(&id).await?, "mail_unparseable");
    assert_eq!(fake.requests().len(), 3);
    app.check().await?;
    assert_eq!(fake.requests().len(), 3 + 1);
    Ok(())
}

#[tokio::test]
async fn r10_13_a_press_of_check_now_while_no_model_may_read_mail_keeps_the_reason() -> Outcome {
    let (app, _fake, id) = gave_up().await?;
    app.lets_a_model_read(false).await?;
    app.check().await?;
    assert_eq!(app.gave_up_by(&id).await?, "mail_unparseable");
    Ok(())
}

#[tokio::test]
async fn r10_13_a_read_that_failed_starts_again_from_check_now_and_from_no_other_place() -> Outcome
{
    let (app, fake, _) = app().await?;
    app.receives(2, &receipt())?;
    fake.script(streamed("no idea"));
    app.check().await?;
    let reads = app.call("operations.list", json!({ "kind": "mail" }));
    let failed = reads.await?["operations"][0]["id"].clone();
    let refused = app.call("operations.retry", json!({ "id": failed })).await;
    let refused = refused.err().ok_or("it read the mail again")?;
    assert_eq!(
        (refused.code(), refused.detail()),
        (ErrorCode::RetryFromSurface, "settings.mailbox")
    );
    assert_eq!(app.count(READS).await?, 1);
    Ok(())
}

#[tokio::test]
async fn r10_13_a_refused_key_and_a_rate_limit_are_none_of_the_3_tries() -> Outcome {
    for status in [401, 429] {
        let (app, fake, id) = app().await?;
        app.receives(2, &receipt())?;
        let refusal = json!({ "error": { "code": status, "message": "no" } });
        fake.otherwise(move |_| Reply::new(status, &[]).chunk(refusal.to_string()));
        for checks in 1..=3 {
            let asked = fake.requests().len();
            app.call("mail.check_now", json!({})).await?;
            app.until(CHECKS, checks).await?;
            while app.count(FAILED).await? < checks {
                if fake.requests().len() > asked {
                    app.seam.run(Duration::from_secs(1));
                }
            }
        }
        assert_eq!(app.count("SELECT sort_attempts FROM mails").await?, 0);
        fake.otherwise(|_| streamed(IS_RECEIPT));
        app.check().await?;
        assert_eq!(app.stage(&id).await?, "applied", "{status}");
    }
    Ok(())
}

/// The app with a mail in its `INBOX` that no rule can sort, and with a second folder. A model may not read
/// mail yet.
async fn beside_a_folder() -> Outcome<(App, FakeLlm, String)> {
    let (app, fake, id) = app().await?;
    app.mail.add_folder("Work", "");
    app.lets_a_model_read(false).await?;
    app.receives(2, &receipt())?;
    app.check().await?;
    app.mail.forget_commands();
    Ok((app, fake, id))
}

#[tokio::test]
async fn r10_4b_a_mail_outside_the_picked_folder_goes_to_no_model() -> Outcome {
    let (app, fake, id) = beside_a_folder().await?;
    app.picks(json!("Work")).await?;
    app.lets_a_model_read(true).await?;
    app.settled().await?;
    app.check().await?;
    assert_eq!(app.count(READS).await?, 0);
    assert_eq!(app.opened(), ["EXAMINE \"Work\""]);

    app.picks(Value::Null).await?;
    fake.script(streamed(IS_RECEIPT));
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "applied");
    Ok(())
}

/// A server that numbers a folder anew can give the old number of a mail to another mail.
#[tokio::test]
async fn r10_4b_a_mail_is_not_fetched_by_an_old_number_or_from_a_folder_that_is_gone() -> Outcome {
    for is_gone in [true, false] {
        let (app, fake, id) = beside_a_folder().await?;
        if is_gone {
            app.mail.close_folders(Some("[NONEXISTENT] no such folder"));
        } else {
            app.mail.renumber("INBOX")?;
        }
        app.lets_a_model_read(true).await?;
        app.settled().await?;
        let asked = app.mail.commands().join("\n");
        assert!(!asked.contains("UID FETCH"), "gone: {is_gone}, {asked}");
        assert_eq!(app.count(GONE).await?, 1, "gone: {is_gone}");
        assert_eq!(app.gave_up_by(&id).await?, "mail_gone");

        app.mail.close_folders(None);
        fake.script(streamed(IS_RECEIPT));
        app.check().await?;
        assert_eq!(app.stage(&id).await?, "applied", "gone: {is_gone}");
        assert_eq!(fake.requests().len(), 1, "gone: {is_gone}");
    }
    Ok(())
}

#[tokio::test]
async fn r10_4b_a_read_that_asks_a_model_ends_when_the_candidate_picks_another_folder() -> Outcome {
    let (app, fake, id) = beside_a_folder().await?;
    let (held, reached, _answer) = Reply::stream().hold();
    fake.script(held);
    app.lets_a_model_read(true).await?;
    let limit = Deadline::lasting(Duration::from_secs(30));
    Clock::start(0).within(limit, reached).await??;
    app.picks(json!("Work")).await?;
    app.settled().await?;
    app.mail.forget_commands();
    app.check().await?;
    assert_eq!(app.opened(), ["EXAMINE \"Work\""]);
    assert_eq!(fake.requests().len(), 1);
    assert_eq!(app.stage(&id).await?, "queued");
    Ok(())
}

#[tokio::test]
async fn r10_4b_a_read_that_signs_in_while_the_candidate_picks_another_folder_fetches_no_mail()
-> Outcome {
    let (app, fake, _) = beside_a_folder().await?;
    let (signs_in, go) = app.mail.hold("LOGIN");
    app.lets_a_model_read(true).await?;
    let limit = Deadline::lasting(Duration::from_secs(30));
    Clock::start(0).within(limit, signs_in).await??;
    app.picks(json!("Work")).await?;
    go.send(()).map_err(|()| "the server is gone")?;
    app.settled().await?;
    assert_eq!(app.opened(), [""; 0]);
    assert_eq!(fake.requests().len(), 0);
    Ok(())
}

/// The app can end between the write of the new folder and the end of the reads that wait.
#[tokio::test]
async fn r10_4b_a_read_that_waits_from_before_the_new_folder_fetches_no_mail() -> Outcome {
    let (app, fake, _) = beside_a_folder().await?;
    app.picks(json!("Work")).await?;
    app.lets_a_model_read(true).await?;
    app.reads_the_newest().await?;
    assert_eq!(app.count(READS).await?, 1);
    assert_eq!(app.opened(), [""; 0]);
    assert_eq!(fake.requests().len(), 0);
    Ok(())
}

#[tokio::test]
async fn r10_3_a_read_that_waits_from_before_mail_went_off_opens_no_mailbox() -> Outcome {
    let (app, fake, _) = beside_a_folder().await?;
    app.call("mail.disable", json!({})).await?;
    app.lets_a_model_read(true).await?;
    app.reads_the_newest().await?;
    assert_eq!(app.count(READS).await?, 1);
    assert_eq!(app.mail.commands(), [""; 0]);
    assert_eq!(fake.requests().len(), 0);
    Ok(())
}

#[tokio::test]
async fn r10_4b_a_mail_in_a_folder_inside_the_picked_one_goes_to_no_model() -> Outcome {
    let (app, fake, _) = app().await?;
    app.lets_a_model_read(false).await?;
    app.mail.add_folder("Work", "");
    app.mail.add_folder("Work/Old", "");
    let received_at = DEC_1 + 2 * DAY;
    app.mail.deliver("Work/Old", received_at, &receipt())?;
    app.check().await?;
    app.picks(json!("Work")).await?;
    app.lets_a_model_read(true).await?;
    app.settled().await?;
    app.check().await?;
    assert_eq!(app.count(READS).await?, 0);
    app.mail.forget_commands();
    app.reads_the_newest().await?;
    assert_eq!(app.opened(), [""; 0]);
    assert_eq!(fake.requests().len(), 0);
    Ok(())
}

#[tokio::test]
async fn r10_13_a_read_of_a_mail_that_was_sorted_meanwhile_asks_no_model() -> Outcome {
    let (app, fake, _) = app().await?;
    app.receives(2, &receipt())?;
    fake.script(streamed(IS_RECEIPT));
    app.check().await?;
    app.reads_the_newest().await?;
    assert_eq!(app.count(READS).await?, 2);
    assert_eq!(fake.requests().len(), 1);
    Ok(())
}

/// The answer of a model can come between the write of the new folder and the end of its read.
#[tokio::test]
async fn r10_4b_an_answer_about_a_mail_outside_the_new_folder_moves_no_application() -> Outcome {
    let (app, fake, id) = app().await?;
    app.receives(2, &receipt())?;
    let (held, reached, answer) = Reply::stream().hold();
    fake.script(streamed_after(held, IS_RECEIPT));
    app.call("mail.check_now", json!({})).await?;
    let limit = Deadline::lasting(Duration::from_secs(30));
    Clock::start(0).within(limit, reached).await??;
    let store = &app.ctx.store;
    store
        .write(|db| pick(db, &Reads::Folder("Work".to_owned())))
        .await?;
    answer.send(()).map_err(|()| "the call ended")?;
    app.settled().await?;
    assert_eq!(app.stage(&id).await?, "queued");
    assert_eq!(app.signals().await?[0]["sorted_by"], "rule");
    Ok(())
}

/// A mail with a label is in "All Mail" too. The app keeps the place where it last saw the mail.
#[tokio::test]
async fn r10_4b_a_mail_with_the_label_that_the_candidate_picks_a_second_time_is_read() -> Outcome {
    let (app, fake, id) = app().await?;
    app.lets_a_model_read(false).await?;
    app.mail.add_folder("All Mail", "\\All");
    app.mail.add_folder("Work", "");
    for folder in ["All Mail", "Work"] {
        app.mail.deliver(folder, DEC_1 + 2 * DAY, &receipt())?;
    }
    for folder in [json!("Work"), Value::Null, json!("Work")] {
        app.picks(folder).await?;
        app.check().await?;
    }
    fake.script(streamed(IS_RECEIPT));
    app.lets_a_model_read(true).await?;
    app.settled().await?;
    assert_eq!(app.stage(&id).await?, "applied");
    Ok(())
}

#[tokio::test]
async fn r10_5_a_mail_with_no_message_id_keeps_its_place_when_one_like_it_moves() -> Outcome {
    let (app, fake, _) = beside_a_folder().await?;
    app.mail.add_folder("Archive", "");
    let unnamed = |text: &str| {
        let head = format!("From: {FROM}\r\nSubject: {SUBJECT}, again\r\n");
        format!("{head}Content-Type: text/plain\r\n\r\n{text}\r\n").into_bytes()
    };
    let texts = ["Papers of June.", "Papers of July."];
    for (folder, (day, text)) in ["INBOX", "Work"].iter().zip((3..).zip(texts)) {
        let received_at = DEC_1 + day * DAY;
        app.mail.deliver(folder, received_at, &unnamed(text))?;
    }
    app.check().await?;
    app.mail.move_mails("INBOX", "Archive")?;
    app.check().await?;
    fake.otherwise(|_| streamed(r#"{"kind": "unknown"}"#));
    app.lets_a_model_read(true).await?;
    app.settled().await?;
    let asked = fake.requests().into_iter().map(|asked| asked.body);
    let asked = String::from_utf8(asked.collect::<Vec<_>>().concat())?;
    for text in texts {
        assert_eq!(asked.matches(text).count(), 1, "{text}");
    }
    Ok(())
}

/// A model reads 4 mails and a 5th waits while the candidate presses `off` and then `on`.
async fn no_mail_stays_unsorted(off: (&str, Value), on: (&str, Value)) -> Outcome {
    let (app, fake, id) = app().await?;
    let mut held = Vec::new();
    for _ in 0..4 {
        let (answer, reached, goes_on) = Reply::stream().hold();
        fake.script(streamed_after(answer, IS_RECEIPT));
        held.push((reached, goes_on));
    }
    fake.otherwise(|_| streamed(IS_RECEIPT));
    for day in 2..7 {
        let subject = format!("{SUBJECT}, day {day}");
        app.receives(
            day,
            &written(&subject, FROM, &subject, "It is on our desk."),
        )?;
    }
    app.call("mail.check_now", json!({})).await?;
    let limit = Deadline::lasting(Duration::from_secs(30));
    for (reached, _) in &mut held {
        Clock::start(0).within(limit, reached).await??;
    }
    app.until(
        "SELECT count(*) FROM operations WHERE kind = 'mail' AND state = 'queued'",
        1,
    )
    .await?;
    app.call(off.0, off.1).await?;
    app.settled().await?;
    app.call(on.0, on.1).await?;
    app.check().await?;
    let sorted = "SELECT count(*) FROM mails WHERE kind = 'confirmation' AND sorted_by = 'model'";
    assert_eq!(app.count(sorted).await?, 5);
    assert_eq!(app.stage(&id).await?, "applied");
    Ok(())
}

#[tokio::test]
async fn r10_13_the_switch_for_the_model_off_and_on_leaves_no_mail_unsorted() -> Outcome {
    let switch = |on: bool| ("mail.settings.set", json!({ "uses_model": on }));
    no_mail_stays_unsorted(switch(false), switch(true)).await
}

#[tokio::test]
async fn r10_3_mail_off_and_on_leaves_no_mail_unsorted() -> Outcome {
    no_mail_stays_unsorted(("mail.disable", json!({})), ("mail.enable", json!({}))).await
}

#[tokio::test]
async fn r10_5_another_part_of_the_mailbox_and_back_leaves_no_mail_unsorted() -> Outcome {
    let part = |folder| {
        (
            "mail.settings.set",
            json!({ "reads": { "folder": folder } }),
        )
    };
    no_mail_stays_unsorted(part(json!("INBOX")), part(Value::Null)).await
}

#[tokio::test]
async fn r10_3_mail_off_that_the_store_refuses_loses_no_mail() -> Outcome {
    let (app, fake, id) = app().await?;
    app.receives(2, &receipt())?;
    let (held, reached, _answer) = Reply::stream().hold();
    fake.script(held);
    app.call("mail.check_now", json!({})).await?;
    let limit = Deadline::lasting(Duration::from_secs(30));
    Clock::start(0).within(limit, reached).await??;
    let was_refused = AtomicBool::new(false);
    app.ctx.store.before_commit(move |db| {
        let is_on = db.query_row("SELECT mail_is_on FROM settings", [], |row| row.get(0));
        assert!(is_on == Ok(true) || was_refused.swap(true, Ordering::Relaxed));
    })?;
    let refused = app.call("mail.disable", json!({})).await;
    assert_eq!(code(refused), Some(ErrorCode::StorePanicked));
    app.settled().await?;
    fake.script(streamed(IS_RECEIPT));
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "applied");
    Ok(())
}
