//! A mail moves an application. What the app does for it ends then, as it does when the candidate moves it.

use findsyoujobs_core::browser::Host;
use findsyoujobs_fake_llm::Reply;
use model::{connect_to, streamed, streamed_after};
use tokio::sync::oneshot::Sender;

use super::*;
use crate::doubt::FRONTEND;

const RESUME: &str = "\
# Asha Verma

## Experience

**Engineer, Harbour Bank, 2018 - 2021**

- Wrote the refunds service in Go
";
const WRITTEN: &str = r#"{"lines":[{"id":1}],"notes":[]}"#;

/// Counts the operations of this kind that are in this state.
macro_rules! work {
    ($kind:literal, $state:literal) => {
        concat!(
            "SELECT count(*) FROM operations WHERE kind = '",
            $kind,
            "' AND state = '",
            $state,
            "'"
        )
    };
}

/// An application whose resume a model writes until the sender speaks. Its form waits for that resume, and no
/// Chrome is there to open it.
async fn at_work() -> Outcome<(App, FakeLlm, String, Sender<()>)> {
    let app = App::with(|ctx| Ctx {
        browser: Arc::new(Host::new(Vec::new(), &ctx.data_dir, Arc::clone(&ctx.clock))),
        ..ctx
    });
    let app = app.await?.on_its_mailbox().await?;
    let fake = FakeLlm::start().await?;
    connect_to(&fake, &app.ctx).await?;
    app.call("llm.routes.set", json!({ "kind": "extract" }))
        .await?;
    let resume = json!({ "markdown": RESUME, "source_format": "typed", "source_filename": null });
    app.call("resume.save", resume).await?;
    let id = app.queued(TIDELINE).await?;
    let describe = |db: &Connection| {
        let sql = "UPDATE jobs SET description = 'We run payments on Postgres.'";
        Ok(db.execute(sql, [])?)
    };
    app.ctx.store.write(describe).await?;
    let (reply, reached, let_go) = Reply::stream().hold();
    fake.script(streamed_after(reply, WRITTEN));
    let writes = json!({ "application_id": id, "guidance": "" });
    app.call("documents.generate", writes).await?;
    reached.await?;
    app.call("apply.start", json!({ "id": id })).await?;
    app.until(work!("apply", "running"), 1).await?;
    Ok((app, fake, id, let_go))
}

async fn both_ended(app: &App) -> Outcome {
    app.until(work!("apply", "cancelled"), 1).await?;
    app.until(work!("tailor", "cancelled"), 1).await
}

#[tokio::test]
async fn r10_12_a_receipt_ends_the_form_run_and_lets_the_resume_be_written() -> Outcome {
    let (app, _fake, id, let_go) = at_work().await?;
    app.arrives("greenhouse-receipt", 1)?;
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "applied");
    app.until(work!("apply", "cancelled"), 1).await?;
    let_go.send(()).map_err(|()| "the call ended")?;
    app.until(work!("tailor", "succeeded"), 1).await
}

#[tokio::test]
async fn r10_12_a_rejection_ends_the_form_run_and_the_writing() -> Outcome {
    let (app, _fake, id, _let_go) = at_work().await?;
    app.arrives("rejection", 5)?;
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "rejected");
    both_ended(&app).await
}

#[tokio::test]
async fn r10_12_a_rejection_ends_the_work_once_the_candidate_says_which_application_it_is_about()
-> Outcome {
    let (app, _fake, id, _let_go) = at_work().await?;
    app.queued(FRONTEND).await?;
    app.arrives("unnamed-role-rejection", 5)?;
    app.check().await?;
    assert_eq!(app.count(work!("apply", "running")).await?, 1);
    let mail = app.signals().await?[0]["id"].take();
    let attach = json!({ "mail_id": mail, "application_id": id });
    app.call("mail.attach", attach).await?;
    both_ended(&app).await
}

#[tokio::test]
async fn r10_13_a_rejection_that_a_model_finds_ends_the_form_run_and_the_writing() -> Outcome {
    let (app, fake, id, _let_go) = at_work().await?;
    app.call("mail.settings.set", json!({ "uses_model": true }))
        .await?;
    let from = "Tideline Systems <no-reply@us.greenhouse-mail.io>";
    let text = "After much thought we chose another path.";
    app.receives(
        5,
        &written("vague", from, "News from Tideline Systems", text),
    )?;
    fake.script(streamed(r#"{"kind": "rejection"}"#));
    app.check().await?;
    assert_eq!(app.stage(&id).await?, "rejected");
    both_ended(&app).await
}
