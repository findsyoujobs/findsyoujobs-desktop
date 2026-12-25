use super::*;
use findsyoujobs_core::mail::{wait_for_verification, watch};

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
