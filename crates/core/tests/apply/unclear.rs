//! The point of no return. Once the app clicked submit, nothing makes it click again on its own.

use std::time::Duration;

use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_fake_llm::Reply;
use serde_json::{Value, json};

use super::{App, Outcome, soon};

/// Every system whose form the app has a copy of.
const SYSTEMS: [&str; 4] = ["greenhouse", "lever", "ashby", "workday"];
const PAST_THE_DEADLINE: Duration = Duration::from_secs(61);

/// The app may have sent the form, so it says that, and refuses to send it again.
async fn is_unconfirmed_for_good(app: &App, id: &str) -> Outcome {
    let form = app.ended(id).await?;
    assert_eq!(form["runs"][0]["status"], "unconfirmed", "{form:#}");
    assert_eq!(form["runs"][0]["code"], "submit_unconfirmed");
    assert_eq!(form["refused"], "already_sent");
    let again = app.call("apply.start", json!({ "id": id })).await;
    assert_eq!(
        again.map_err(|error| error.code()),
        Err(ErrorCode::AlreadySent)
    );
    let application = app.call("applications.get", json!({ "id": id })).await?;
    assert_eq!(application["card"]["stage"], "queued");
    Ok(())
}

#[tokio::test]
async fn a_server_that_never_answers_the_form_leaves_it_unconfirmed() -> Outcome {
    for system in SYSTEMS {
        let app = App::ready().await?;
        let id = app.application(system, "held").await?;
        app.sending(&id).await?;
        soon(&app.seam, async { Ok(app.ats.until_sent(1).await?) }).await??;
        app.seam.run(PAST_THE_DEADLINE);
        is_unconfirmed_for_good(&app, &id).await?;
        app.sent()?;
        app.close_chrome().await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_form_that_went_out_with_no_word_on_the_page_is_unconfirmed() -> Outcome {
    for system in SYSTEMS {
        let app = App::ready().await?;
        let id = app.application(system, "silent").await?;
        app.sending(&id).await?;
        soon(&app.seam, async { Ok(app.ats.until_sent(1).await?) }).await??;
        app.seam.run(PAST_THE_DEADLINE);
        is_unconfirmed_for_good(&app, &id).await?;
        app.sent()?;
        app.close_chrome().await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_server_error_after_the_click_is_unconfirmed() -> Outcome {
    for system in SYSTEMS {
        let app = App::ready().await?;
        let id = app.application(system, "broken").await?;
        app.call("apply.start", json!({ "id": id })).await?;
        is_unconfirmed_for_good(&app, &id).await?;
        app.sent()?;
        app.close_chrome().await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_crash_between_the_click_and_the_read_is_unconfirmed_after_the_restart() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "held").await?;
    app.sending(&id).await?;
    soon(&app.seam, async { Ok(app.ats.until_sent(1).await?) }).await??;
    let app = app.restarted().await?;
    is_unconfirmed_for_good(&app, &id).await?;
    app.sent()?;
    let app = app.restarted().await?;
    is_unconfirmed_for_good(&app, &id).await?;
    app.sent()?;
    app.close_chrome().await
}

#[tokio::test]
async fn a_cancel_after_the_click_still_ends_with_what_the_page_said() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "held").await?;
    app.sending(&id).await?;
    soon(&app.seam, async { Ok(app.ats.until_sent(1).await?) }).await??;
    let form = app.form(&id).await?;
    let operation = &form["going"]["operation_id"];
    app.call("operations.cancel", json!({ "id": operation }))
        .await?;
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitting", "{form:#}");
    assert_eq!(form["refused"], "already_sent");
    app.seam.run(PAST_THE_DEADLINE);
    let settled = async {
        while app.form(&id).await?["runs"][0]["status"] == "submitting" {
            tokio::task::yield_now().await;
        }
        Ok(())
    };
    soon(&app.seam, settled).await??;
    is_unconfirmed_for_good(&app, &id).await?;
    app.sent()?;
    app.close_chrome().await
}

#[tokio::test]
async fn a_cancel_before_the_click_sends_nothing_and_the_form_can_go_out_later() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "open").await?;
    app.call("apply.start", json!({ "id": id })).await?;
    let form = app
        .until(&id, |form| !form["runs"][0]["id"].is_null())
        .await?;
    let operation = &form["going"]["operation_id"];
    app.call("operations.cancel", json!({ "id": operation }))
        .await?;
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "cancelled", "{form:#}");
    assert_eq!(app.ats.sent().len(), 0);
    let form = app.applied(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    app.sent()?;
    app.close_chrome().await
}

#[tokio::test]
async fn a_removal_while_the_app_fills_the_form_sends_nothing() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "open").await?;
    let (never, asked, _go_on) = Reply::stream().hold();
    app.llm.script(never);
    app.call("apply.start", json!({ "id": id })).await?;
    soon(&app.seam, async { Ok(asked.await?) }).await??;
    app.call("applications.remove", json!({ "id": id })).await?;
    let gone = app.form(&id).await.map_err(|error| error.code());
    assert_eq!(gone, Err(ErrorCode::UnknownApplication));
    app.call("applications.restore", json!({ "id": id }))
        .await?;
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "cancelled", "{form:#}");
    assert_eq!(app.ats.sent().len(), 0);
    app.close_chrome().await
}

#[tokio::test]
async fn an_application_that_went_out_or_may_have_is_never_removed() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "held").await?;
    app.sending(&id).await?;
    soon(&app.seam, async { Ok(app.ats.until_sent(1).await?) }).await??;
    let removal = json!({ "id": id });
    let refused = app.call("applications.remove", removal.clone()).await;
    assert_eq!(
        refused.map_err(|error| error.code()),
        Err(ErrorCode::AlreadySent)
    );
    app.seam.run(PAST_THE_DEADLINE);
    is_unconfirmed_for_good(&app, &id).await?;
    let refused = app.call("applications.remove", removal).await;
    assert_eq!(
        refused.map_err(|error| error.code()),
        Err(ErrorCode::AlreadySent)
    );
    app.close_chrome().await
}

#[tokio::test]
async fn a_crash_before_the_click_starts_the_form_again_and_sends_it_once() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "open").await?;
    let (never, asked, _go_on) = Reply::stream().hold();
    app.llm.script(never);
    app.call("apply.start", json!({ "id": id })).await?;
    soon(&app.seam, async { Ok(asked.await?) }).await??;
    assert_eq!(app.ats.sent().len(), 0);
    let app = app.restarted().await?;
    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    assert_eq!(form["runs"][1]["status"], "interrupted");
    app.sent()?;
    app.close_chrome().await
}

#[tokio::test]
async fn the_candidate_settles_an_unconfirmed_form_and_a_no_lets_it_go_out_again() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "broken").await?;
    app.call("apply.start", json!({ "id": id })).await?;
    is_unconfirmed_for_good(&app, &id).await?;
    let run = app.form(&id).await?["runs"][0]["id"].clone();
    let tell = |sent: bool| app.call("apply.settle", json!({ "run_id": run, "sent": sent }));
    let form = tell(false).await?;
    assert_eq!(form["runs"][0]["status"], "not_submitted");
    assert_eq!(form["runs"][0]["evidence_from"], "user");
    assert_eq!(form["refused"], Value::Null);
    let twice = tell(true).await.map_err(|error| error.code());
    assert_eq!(twice, Err(ErrorCode::InvalidInput));
    app.call("apply.start", json!({ "id": id })).await?;
    is_unconfirmed_for_good(&app, &id).await?;
    assert_eq!(app.ats.sent().len(), 2);
    let run = app.form(&id).await?["runs"][0]["id"].clone();
    let form = app
        .call("apply.settle", json!({ "run_id": run, "sent": true }))
        .await?;
    assert_eq!(form["runs"][0]["status"], "submitted");
    let application = app.call("applications.get", json!({ "id": id })).await?;
    assert_eq!(application["card"]["stage"], "applied");
    app.close_chrome().await
}
