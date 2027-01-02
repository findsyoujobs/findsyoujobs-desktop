use super::*;
use findsyoujobs_core::apply::{CodeStep, wait_for_code};
use findsyoujobs_core::mail::{wait_for_verification, watch};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio::task::JoinHandle;

/// The wait of a run whose form wants a code of 8 characters, after a click at `NOW`. The channel
/// hears each question that it opens.
struct Waiting {
    id: String,
    code: JoinHandle<Result<String, CoreError>>,
    opened: UnboundedReceiver<()>,
}

impl Waiting {
    async fn start(app: &App, refused: Option<&str>) -> Outcome<Self> {
        let id = app.queued(TIDELINE).await?;
        let step = CodeStep {
            application_id: id.clone(),
            sent_to: ADDRESS.to_owned(),
            length: 8,
            refused: refused.map(str::to_owned),
            pressed_at: NOW,
        };
        let (tell, opened) = unbounded_channel();
        let ctx = app.ctx.clone();
        let told = move || tell.send(()).unwrap_or_default();
        let code = tokio::spawn(async move { wait_for_code(&ctx, step, told).await });
        Ok(Self { id, code, opened })
    }

    /// What the app says of the code, once it opens its next question.
    async fn says(&mut self, app: &App) -> Outcome<Value> {
        self.opened.recv().await.ok_or("the wait ended")?;
        let form = app.call("apply.get", json!({ "id": self.id })).await?;
        Ok(form["code"].clone())
    }

    async fn needs_user(&self, app: &App) -> Outcome<Value> {
        let application = app.call("applications.get", json!({ "id": self.id }));
        Ok(application.await?["card"]["needs_user"].clone())
    }
}

const DONE: &str = "SELECT count(*) FROM operations WHERE state = 'succeeded'";
const FAILED: &str = "SELECT count(*) FROM operations WHERE state = 'failed'";

#[tokio::test]
async fn a_form_gets_its_code_from_the_mailbox_with_no_word_to_the_candidate() -> Outcome {
    let app = App::connected().await?;
    let mut form = Waiting::start(&app, None).await?;
    let code = form.says(&app).await?;
    assert_eq!(
        (&code["mailbox"], &code["mail_error"], &code["gives_up_at"]),
        (&json!("reading"), &Value::Null, &json!(NOW + 3 * 60_000))
    );
    assert_eq!(form.needs_user(&app).await?, false);
    app.until(DONE, 1).await?;
    app.receives(14, &fixture("greenhouse-code")?)?;
    app.seam.run(Duration::from_secs(10));
    app.until(DONE, 2).await?;
    app.seam.run(Duration::from_secs(10));
    assert_eq!(form.code.await??, "hQ7rTz2M");
    assert!(form.opened.recv().await.is_none(), "it asked the candidate");
    Ok(())
}

#[tokio::test]
async fn a_form_whose_code_comes_by_no_mail_asks_the_candidate_and_says_why() -> Outcome {
    let app = App::connected().await?;
    app.arrives("greenhouse-code", 13)?;
    let mut form = Waiting::start(&app, None).await?;
    assert_eq!(form.says(&app).await?["mailbox"], "reading");
    app.until(DONE, 1).await?;
    app.seam.run(Duration::from_secs(10));
    app.until(DONE, 2).await?;
    app.seam.run(Duration::from_mins(3));
    let code = form.says(&app).await?;
    assert_eq!(
        (&code["mailbox"], &code["mail_error"]),
        (&json!("passed"), &json!("mail_timeout"))
    );
    assert_eq!(form.needs_user(&app).await?, true);
    app.call("apply.code", json!({ "id": form.id, "code": "aB3dE5gH" }))
        .await?;
    assert_eq!(form.code.await??, "aB3dE5gH");
    Ok(())
}

#[tokio::test]
async fn a_mail_with_a_code_that_does_not_fit_the_form_leaves_the_code_to_the_candidate() -> Outcome
{
    let app = App::connected().await?;
    let mail = String::from_utf8(fixture("greenhouse-code")?)?.replace("hQ7rTz2M", "481902");
    app.receives(14, mail.as_bytes())?;
    let mut form = Waiting::start(&app, None).await?;
    form.says(&app).await?;
    app.until(DONE, 1).await?;
    app.seam.run(Duration::from_secs(10));
    assert_eq!(form.says(&app).await?["mail_error"], "mail_unreadable");
    Ok(())
}

#[tokio::test]
async fn a_mailbox_that_locks_the_app_out_during_the_wait_is_the_reason_that_it_gives() -> Outcome {
    let app = App::connected().await?;
    let mut form = Waiting::start(&app, None).await?;
    form.says(&app).await?;
    app.until(DONE, 1).await?;
    app.mail.refuse(Some("Invalid credentials"));
    app.seam.run(Duration::from_secs(10));
    app.until(FAILED, 1).await?;
    app.seam.run(Duration::from_mins(3));
    assert_eq!(form.says(&app).await?["mail_error"], "mail_refused");
    Ok(())
}

#[tokio::test]
async fn a_code_typed_while_the_app_reads_the_mailbox_ends_the_wait() -> Outcome {
    let app = App::connected().await?;
    let mut form = Waiting::start(&app, None).await?;
    form.says(&app).await?;
    app.call("apply.code", json!({ "id": form.id, "code": "aB3dE5gH" }))
        .await?;
    assert_eq!(form.code.await??, "aB3dE5gH");
    Ok(())
}

#[tokio::test]
async fn the_candidate_is_asked_at_once_when_the_mailbox_cannot_help() -> Outcome {
    let off = App::new().await?;
    let code = Waiting::start(&off, None).await?.says(&off).await?;
    assert_eq!(
        (&code["mailbox"], &code["mail_error"]),
        (&json!("off"), &Value::Null)
    );
    let read = App::connected().await?;
    let mut form = Waiting::start(&read, Some("This code is not right.")).await?;
    let code = form.says(&read).await?;
    assert_eq!(
        (&code["mailbox"], &code["refused"]),
        (&json!("passed"), &json!("This code is not right."))
    );
    let locked = App::connected().await?;
    locked.mail.refuse(Some("Invalid credentials"));
    locked.check().await?;
    let code = Waiting::start(&locked, None).await?.says(&locked).await?;
    assert_eq!(
        (&code["mailbox"], &code["mail_error"]),
        (&json!("passed"), &json!("mail_refused"))
    );
    Ok(())
}

#[tokio::test]
async fn r10_10_a_run_gets_the_code_that_comes_while_it_waits_and_nobody_gets_it_again() -> Outcome
{
    let app = App::connected().await?;
    let id = app.queued(TIDELINE).await?;
    let (ctx, waiting) = (app.ctx.clone(), id.clone());
    let wait = tokio::spawn(async move {
        wait_for_verification(&ctx, &waiting, NOW, Deadline::MAIL_CODE).await
    });
    let done = "SELECT count(*) FROM operations WHERE state = 'succeeded'";
    app.until(done, 1).await?;
    app.receives(14, &fixture("greenhouse-code")?)?;
    app.seam.run(Duration::from_secs(10));
    app.until(done, 2).await?;
    app.seam.run(Duration::from_secs(10));
    let found = wait.await??;
    assert_eq!(found.code.as_deref(), Some("hQ7rTz2M"));
    let signal = &app.signals().await?[0];
    assert_eq!(
        (&signal["kind"], &signal["code"]),
        (&json!("verification"), &Value::Null)
    );
    assert_eq!(app.stage(&id).await?, "queued");
    app.seam.run(Duration::from_mins(3));
    Ok(())
}

#[tokio::test]
async fn r10_10_a_wait_with_no_mail_ends_at_its_deadline() -> Outcome {
    let app = App::connected().await?;
    let id = app.queued(TIDELINE).await?;
    app.arrives("greenhouse-code", 3)?;
    app.check().await?;
    let limit = Deadline::MAIL_CODE;
    let (waited, ()) = tokio::join!(wait_for_verification(&app.ctx, &id, NOW, limit), async {
        tokio::task::yield_now().await;
        app.seam.run(Duration::from_mins(3));
    });
    assert_eq!(code(waited), Some(ErrorCode::MailTimeout));
    Ok(())
}

#[tokio::test]
async fn r10_8_a_code_that_nobody_used_goes_after_7_days_and_the_mail_stays() -> Outcome {
    let app = App::connected().await?;
    app.queued(TIDELINE).await?;
    app.queued(OAKRIDGE).await?;
    app.arrives("greenhouse-code", 8)?;
    app.arrives("workday-verify", 14)?;
    app.check().await?;
    app.call("mail.disable", json!({})).await?;
    let open = "SELECT count(*) FROM mails WHERE code IS NOT NULL OR link IS NOT NULL";
    assert_eq!(app.count(open).await?, 2);
    tokio::spawn(watch(app.ctx.clone()));
    let gone = async |left: i64| -> Outcome {
        let wait = async {
            while app.count(open).await? != left {
                tokio::task::yield_now().await;
            }
            Ok::<_, StoreError>(())
        };
        let limit = Deadline::lasting(Duration::from_secs(30));
        Ok(Clock::start(0).within(limit, wait).await??)
    };
    app.seam.run(Duration::from_hours(24));
    gone(1).await?;
    app.seam.run(Duration::from_hours(6 * 24));
    gone(0).await?;
    assert_eq!(app.count("SELECT count(*) FROM mails").await?, 2);
    Ok(())
}
