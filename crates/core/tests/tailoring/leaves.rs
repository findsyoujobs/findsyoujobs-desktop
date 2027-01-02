//! An application leaves the work when the candidate archives it, settles it or moves it past the queue. What the app does for
//! it ends then.

use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Deadline};
use findsyoujobs_core::error::CoreError;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_store::ops::{RequestedBy, Subject};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::oneshot::Sender;

use crate::model::{streamed, streamed_after};
use crate::one::keeps_the_store_busy;
use crate::{App, GOOD, Outcome, RESUME};

/// What takes all work off an application.
const AWAY: [Away; 3] = [Away::Archive, Away::Settled(true), Away::To("rejected")];

#[derive(Clone, Copy, Debug)]
enum Away {
    Archive,
    Settled(bool),
    To(&'static str),
}

impl App {
    async fn puts(&self, id: &str, away: Away) -> Result<Value, CoreError> {
        match away {
            Away::Archive => self.call("applications.archive", json!({ "id": id })).await,
            Away::Settled(is_settled) => {
                let mark = json!({ "id": id, "is_settled": is_settled });
                self.call("applications.set_settled", mark).await
            }
            Away::To(stage) => {
                let to = json!({ "id": id, "stage": stage });
                self.call("applications.move", to).await
            }
        }
    }

    /// An application, the operation that writes its resume, and what lets the model go on.
    pub async fn being_written(&self) -> Outcome<(String, Value, Sender<()>)> {
        let (reply, reached, let_go) = Reply::stream().hold();
        self.fake.script(streamed_after(reply, GOOD));
        let id = self.applied().await?;
        reached.await?;
        let writing = self.resume(&id).await?["writing"]["operation_id"].clone();
        Ok((id, writing, let_go))
    }
}

#[tokio::test]
async fn r8_7_the_call_that_writes_a_resume_ends_before_the_store_has_written_that_its_application_left()
-> Outcome {
    for away in AWAY {
        let app = App::with(RESUME).await?;
        let (id, writing, _let_go) = app.being_written().await?;
        let release = keeps_the_store_busy(&app)?;
        let (left, call_ended) = tokio::join!(app.puts(&id, away), async {
            let limit = Deadline::lasting(Duration::from_secs(30));
            let call_ended = Clock::start(0)
                .within(limit, app.fake.until_a_client_left())
                .await;
            drop(release);
            call_ended
        });
        call_ended??;
        left?;
        app.until_it_is(&writing, "cancelled").await?;
    }
    Ok(())
}

#[tokio::test]
async fn r8_7_a_writing_that_the_store_queues_just_before_its_application_leaves_ends_too()
-> Outcome {
    for away in AWAY {
        let app = App::with(RESUME).await?;
        let (id, _) = app.written().await?;
        let subject = Subject {
            application_id: Some(id.clone()),
            ..Subject::default()
        };
        let input = json!({ "application_id": id, "guidance": "" });
        let (held, _reached, _let_go) = Reply::stream().hold();
        app.fake.script(held);
        let release = keeps_the_store_busy(&app)?;
        let (queued, left, read) = tokio::join!(
            app.ctx
                .runner
                .submit("tailor", RequestedBy::User, subject, input),
            app.puts(&id, away),
            async {
                for _ in 0..3 {
                    app.call("applications.get", json!({ "id": id })).await?;
                }
                drop(release);
                Ok::<_, CoreError>(())
            }
        );
        read?;
        left?;
        app.until_it_is(&json!(queued?), "cancelled").await?;
    }
    Ok(())
}

#[tokio::test]
async fn r8_7_an_application_that_comes_back_from_the_archive_has_its_resume_written() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, writing, _let_go) = app.being_written().await?;
    app.puts(&id, Away::Archive).await?;
    app.until_it_is(&writing, "cancelled").await?;
    app.fake.script(streamed(GOOD));
    app.call("applications.restore", json!({ "id": id }))
        .await?;
    let resume = app.settled(&id).await?;
    assert_eq!(resume["failed"], Value::Null);
    assert!(resume["document"]["markdown"].is_string());
    assert_eq!(app.fake.requests().len(), 2);
    Ok(())
}

/// The candidate finds the card under "Show archived" and has its resume written there.
#[tokio::test]
async fn r8_7_a_writing_that_began_in_the_archive_is_the_candidates_own() -> Outcome {
    for is_stopped in [false, true] {
        let app = App::with(RESUME).await?;
        let (id, writing, _let_go) = app.being_written().await?;
        app.puts(&id, Away::Archive).await?;
        app.until_it_is(&writing, "cancelled").await?;
        app.seam.run(Duration::from_millis(1));
        let (held, reached, _let_go) = Reply::stream().hold();
        app.fake.script(held);
        let own = app.again(&id, "").await?["writing"]["operation_id"].take();
        reached.await?;
        if is_stopped {
            app.call("operations.cancel", json!({ "id": own })).await?;
            app.until_it_is(&own, "cancelled").await?;
        }
        let limit = Deadline::lasting(Duration::from_secs(5));
        let back = app.call("applications.restore", json!({ "id": id }));
        Clock::start(0).within(limit, back).await??;
        let writings = "SELECT count(*) FROM operations WHERE kind = 'tailor'";
        assert_eq!(app.count(writings).await?, 2);
        assert_eq!(app.resume(&id).await?["writing"].is_null(), is_stopped);
    }
    Ok(())
}

#[tokio::test]
async fn r8_23_an_application_taken_out_of_settled_starts_no_writing_by_itself() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, writing, _let_go) = app.being_written().await?;
    app.puts(&id, Away::Settled(true)).await?;
    app.until_it_is(&writing, "cancelled").await?;
    let settled = app.call("applications.get", json!({ "id": id })).await?;
    assert_eq!(settled["card"]["is_settled"], true);
    let back = app.puts(&id, Away::Settled(false)).await?;
    let stands = ["is_settled", "needs_user", "resume"].map(|name| back["card"][name].clone());
    assert_eq!(stands, [json!(false), json!(true), json!("not_written")]);
    assert_eq!(app.resume(&id).await?["writing"], Value::Null);
    app.fake.script(streamed(GOOD));
    app.again(&id, "").await?;
    assert!(app.settled(&id).await?["document"]["markdown"].is_string());
    Ok(())
}

/// The form waits for its resume here, and no Chrome is there to open it.
#[tokio::test]
async fn r8_4_a_stage_ends_the_work_that_it_leaves_no_use_for() -> Outcome {
    for (stage, form_ends, writing_ends) in [
        ("seeking_referral", "failed", "succeeded"),
        ("applied", "cancelled", "succeeded"),
        ("interviewing", "cancelled", "succeeded"),
        ("offer", "cancelled", "succeeded"),
        ("rejected", "cancelled", "cancelled"),
    ] {
        let (folder, fake) = (TempDir::new()?, FakeLlm::start().await?);
        let app = App::on(folder, fake, Secrets::in_memory()?, Vec::new()).await?;
        let app = app.ready_with(RESUME).await?;
        let (id, writing, let_go) = app.being_written().await?;
        let form = app.call("apply.start", json!({ "id": id })).await?["going"].take();
        app.until_it_is(&form["operation_id"], "running").await?;
        app.puts(&id, Away::To(stage)).await?;
        if writing_ends == "succeeded" {
            let_go.send(()).map_err(|()| "the call ended")?;
        }
        app.until_it_is(&writing, writing_ends).await?;
        app.until_it_is(&form["operation_id"], form_ends).await?;
    }
    Ok(())
}
