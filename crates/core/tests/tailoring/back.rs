//! The candidate takes a removed application back, and the app writes the resume again that it stopped writing.

use std::iter;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Deadline};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_store::ops::State;
use findsyoujobs_store::{Connection, StoreError, applications};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::model::streamed;
use crate::{App, GOOD, NOW, Outcome, POSTING, RESUME, code, messages};

const WRITINGS: &str = "SELECT count(*) FROM operations WHERE kind = 'tailor'";

impl App {
    async fn remove(&self, id: &str) -> Result<Value, CoreError> {
        self.call("applications.remove", json!({ "id": id })).await
    }

    /// The store has the removal, and the app has yet to stop the work.
    async fn remove_alone(&self, id: &str) -> Result<(), StoreError> {
        let id = id.to_owned();
        let remove = move |db: &_| applications::remove(db, &id, NOW);
        self.ctx.store.write(remove).await
    }

    async fn undo(&self, id: &str) -> Result<Value, CoreError> {
        let undo = self.call("applications.restore", json!({ "id": id }));
        let limit = Deadline::lasting(Duration::from_secs(20));
        let late = |_| CoreError::new(ErrorCode::Cancelled, "the undo waits for more than 20 s");
        Clock::start(0).within(limit, undo).await.map_err(late)?
    }
}

#[tokio::test]
async fn r8_10_a_second_removal_and_undo_start_the_writing_again_too() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, mut writing, let_go) = app.being_written().await?;
    let mut open = vec![let_go];
    for writings in [2, 3] {
        app.seam.run(Duration::from_millis(1));
        app.remove(&id).await?;
        app.until_it_is(&writing, "cancelled").await?;
        let (held, reached, let_go) = Reply::stream().hold();
        app.fake.script(held);
        open.push(let_go);
        app.undo(&id).await?;
        assert_eq!(app.count(WRITINGS).await?, writings);
        reached.await?;
        writing = app.resume(&id).await?["writing"]["operation_id"].take();
    }
    Ok(())
}

#[tokio::test]
async fn r8_10_an_undo_starts_a_stopped_rewrite_again_with_its_guidance() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, _) = app.written().await?;
    let (held, reached, _let_go) = Reply::stream().hold();
    app.fake.script(held);
    let rewrite = app.again(&id, "Lead with Kafka").await?["writing"]["operation_id"].take();
    reached.await?;
    app.remove(&id).await?;
    app.until_it_is(&rewrite, "cancelled").await?;
    app.fake.script(streamed(GOOD));
    app.undo(&id).await?;
    app.settled(&id).await?;
    let requests = app.fake.requests();
    assert_eq!(requests.len(), 3);
    let asked = messages(&requests[2]);
    assert!(
        asked
            .iter()
            .any(|(_, text)| text.contains("Lead with Kafka")),
        "{asked:#?}"
    );
    Ok(())
}

#[tokio::test]
async fn r8_10_an_undo_starts_a_writing_again_that_a_crash_ended_after_the_removal() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, writing, _let_go) = app.being_written().await?;
    app.remove_alone(&id).await?;
    let app = app.restarted().await?;
    app.until_it_is(&writing, "interrupted").await?;
    app.fake.script(streamed(GOOD));
    app.undo(&id).await?;
    let resume = app.settled(&id).await?;
    assert!(resume["document"]["markdown"].is_string(), "{resume:#}");
    Ok(())
}

#[tokio::test]
async fn r8_10_an_undo_fails_when_the_store_keeps_no_end_of_the_stopped_writing() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, _writing, _let_go) = app.being_written().await?;
    let refuse = "CREATE TRIGGER refuses BEFORE UPDATE OF state ON operations
        WHEN NEW.state IN ('cancelled', 'failed')
        BEGIN SELECT RAISE(ABORT, 'the disk is full'); END";
    let refuse = move |db: &Connection| Ok(db.execute_batch(refuse)?);
    app.ctx.store.write(refuse).await?;
    app.remove(&id).await?;
    let (limit, mut waits) = (Duration::from_secs(15), app.seam.waits());
    let passes = async {
        let begins = waits.wait_for(|waits| waits.contains(&limit));
        let patience = Deadline::lasting(Duration::from_secs(10));
        let begun = Clock::start(0).within(patience, begins).await;
        app.seam.run(limit);
        begun.is_ok()
    };
    let (undone, has_an_end) = tokio::join!(app.undo(&id), passes);
    assert!(has_an_end);
    assert_eq!(code(undone), Some(ErrorCode::StoreFailed));
    let listed = app.call("applications.list", json!({})).await?;
    assert_eq!(listed["applications"], json!([]));
    Ok(())
}

/// The app reads that the writing goes on, and the writing ends before the app has that answer. The event of
/// the end comes then too, and with many events behind it, the app misses it.
#[tokio::test]
async fn r8_10_an_undo_sees_an_end_that_comes_while_it_looks() -> Outcome {
    for later in [0, 2_000] {
        let app = App::with(RESUME).await?;
        let (id, writing, _let_go) = app.being_written().await?;
        let writing = writing.as_str().ok_or("no writing")?.to_owned();
        app.remove_alone(&id).await?;
        let (events, is_over) = (app.ctx.events.clone(), AtomicBool::new(false));
        app.ctx.store.before_commit(move |db| {
            if is_over.swap(true, Ordering::Relaxed) {
                return;
            }
            let end = "UPDATE operations SET state = 'cancelled', finished_at = ?2 WHERE id = ?1";
            let ended = Event::OperationChanged {
                id: writing.clone(),
                kind: "tailor".to_owned(),
                state: State::Cancelled,
                progress: None,
                progress_note: None,
                error_code: None,
            };
            let others = iter::repeat_n(Event::SettingsChanged, later);
            let mut all = iter::once(ended).chain(others);
            let is_told = all.all(|event| events.send(event).is_ok());
            eprintln!("{:?}, {is_told}", db.execute(end, (&writing, NOW)));
        })?;
        app.undo(&id).await?;
        assert_eq!(app.count(WRITINGS).await?, 2, "{later} events later");
    }
    Ok(())
}

#[tokio::test]
async fn r8_10_an_undo_waits_for_the_end_of_a_writing_on_hold() -> Outcome {
    let app = App::with(RESUME).await?;
    app.fake
        .script(Reply::new(429, &[("retry-after", "600")]).chunk("{}"));
    let id = app.applied().await?;
    let writing = app.until_it_waits(&id).await?["writing"]["operation_id"].take();
    let writing = writing.as_str().ok_or("no writing")?;
    app.remove_alone(&id).await?;
    let (undone, stopped) = tokio::join!(app.undo(&id), async {
        for _ in 0..3 {
            app.call("applications.list", json!({})).await?;
        }
        app.ctx.runner.cancel(writing).await
    });
    stopped?;
    undone?;
    assert_eq!(app.count(WRITINGS).await?, 2);
    Ok(())
}

/// The form of another application is first, and it waits for its resume. No Chrome is there to open a form.
#[tokio::test]
async fn r8_10_an_undo_does_not_wait_for_a_form_run() -> Outcome {
    let (folder, fake) = (TempDir::new()?, FakeLlm::start().await?);
    let app = App::on(folder, fake, Secrets::in_memory()?, Vec::new()).await?;
    let app = app.ready_with(RESUME).await?;
    let (id, _) = app.written().await?;
    let (held, reached, _let_go) = Reply::stream().hold();
    app.fake.script(held);
    let job = app.job("Platform engineer", POSTING).await?;
    let first = app.call("jobs.apply", json!({ "id": job })).await?["card"]["id"].take();
    reached.await?;
    app.call("apply.start", json!({ "id": first })).await?;
    let form = app.call("apply.start", json!({ "id": id })).await?["going"].take();
    assert_eq!(form["state"], "queued");
    app.remove_alone(&id).await?;
    app.undo(&id).await?;
    assert_eq!(app.count(WRITINGS).await?, 2);
    Ok(())
}
