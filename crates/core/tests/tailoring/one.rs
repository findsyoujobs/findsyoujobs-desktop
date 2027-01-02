//! 1 job has 1 application at most, and an application started by mistake goes away again.

use std::error::Error;
use std::sync::mpsc;
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Deadline};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_fake_llm::Reply;
use findsyoujobs_store::ops::{RequestedBy, Subject};
use findsyoujobs_store::{Connection, StoreError, applications, jobs};
use serde_json::{Value, json};

use crate::model::{streamed, streamed_after};
use crate::{App, GOOD, NOW, Outcome, POSTING, RESUME, code};

const LIVE: &str = "SELECT count(*) FROM applications WHERE removed_at IS NULL";

impl App {
    async fn press(&self, job: &str) -> Result<Value, CoreError> {
        self.call("jobs.apply", json!({ "id": job })).await
    }

    /// The same role on 2 boards, which the app took for a pair.
    async fn twins(&self) -> Outcome<(String, String)> {
        let one = self.job("Data engineer", POSTING).await?;
        let other = self.job("Data engineer II", POSTING).await?;
        let (first, second) = (one.clone(), other.clone());
        let pair = move |db: &Connection| {
            Ok(db.execute(
                "INSERT INTO job_duplicates (id, job_id, other_job_id, detected_at)
                    VALUES ('pair', ?1, ?2, ?3)",
                (first, second, NOW),
            )?)
        };
        self.ctx.store.write(pair).await?;
        Ok((one, other))
    }

    async fn does(&self, action: &str, id: &str) -> Result<Value, CoreError> {
        self.call(action, json!({ "id": id })).await
    }

    async fn listed(&self) -> Outcome<usize> {
        let listed = self.call("applications.list", json!({})).await?;
        Ok(listed["applications"].as_array().ok_or("no list")?.len())
    }
}

#[tokio::test]
async fn sri_81_three_fast_presses_on_1_job_start_1_application() -> Outcome {
    let app = App::with(RESUME).await?;
    let job = app.job("Data engineer", POSTING).await?;
    app.fake.script(streamed(GOOD));
    let (one, two, three) = tokio::join!(app.press(&job), app.press(&job), app.press(&job));
    let id = one?["card"]["id"].clone();
    assert_eq!(two?["card"]["id"], id);
    assert_eq!(three?["card"]["id"], id);
    app.settled(id.as_str().ok_or("no id")?).await?;
    assert_eq!(app.count(LIVE).await?, 1);
    assert_eq!(app.fake.requests().len(), 1);
    Ok(())
}

#[tokio::test]
async fn sri_81_2_callers_that_race_for_the_same_role_on_2_boards_start_1_application() -> Outcome {
    let app = App::with(RESUME).await?;
    let (one, other) = app.twins().await?;
    app.fake.script(streamed(GOOD));
    let (first, second) = tokio::join!(app.press(&one), app.press(&other));
    let (won, lost) = match (first, second) {
        (Ok(won), lost) | (lost, Ok(won)) => (won, lost),
        (Err(first), Err(second)) => return Err(format!("{first} and {second}").into()),
    };
    assert_eq!(code(lost), Some(ErrorCode::AlreadyTracked));
    assert_eq!(app.count(LIVE).await?, 1);
    let id = won["card"]["id"].as_str().ok_or("no id")?;
    app.settled(id).await?;
    assert_eq!(app.fake.requests().len(), 1);
    Ok(())
}

#[tokio::test]
async fn sri_81_a_role_the_candidate_calls_different_gets_an_application_of_its_own() -> Outcome {
    let app = App::with(RESUME).await?;
    let (one, other) = app.twins().await?;
    app.fake.script(streamed(GOOD));
    app.fake.script(streamed(GOOD));
    app.press(&one).await?;
    assert_eq!(
        code(app.press(&other).await),
        Some(ErrorCode::AlreadyTracked)
    );
    let pair = json!({ "id": one, "other_id": other });
    app.call("jobs.dismiss_duplicate", pair).await?;
    app.press(&other).await?;
    assert_eq!(app.count(LIVE).await?, 2);
    Ok(())
}

#[tokio::test]
async fn sri_81_a_removed_application_leaves_the_board_and_its_job_is_back_in_discover() -> Outcome
{
    let app = App::with(RESUME).await?;
    let (id, resume) = app.written().await?;
    let before = app.does("applications.get", &id).await?;
    assert_eq!(before["card"]["is_sent"], false);
    app.does("applications.remove", &id).await?;
    assert_eq!(app.listed().await?, 0);
    let jobs = app.call("jobs.list", json!({})).await?;
    assert_eq!(jobs["jobs"].as_array().map(Vec::len), Some(1));
    let gone = Some(ErrorCode::UnknownApplication);
    for action in [
        "applications.get",
        "applications.remove",
        "applications.archive",
        "documents.get",
        "apply.get",
        "apply.start",
    ] {
        assert_eq!(code(app.does(action, &id).await), gone, "{action}");
    }
    let note = json!({ "id": id, "notes": "x" });
    assert_eq!(code(app.call("applications.update", note).await), gone);
    let moved = json!({ "id": id, "stage": "applied" });
    assert_eq!(code(app.call("applications.move", moved).await), gone);
    assert_eq!(code(app.again(&id, "").await), gone);

    let app = app.restarted().await?;
    assert_eq!(app.listed().await?, 0);
    let undone = app.does("applications.restore", &id).await?;
    assert_eq!(undone, before);
    assert_eq!(app.resume(&id).await?, resume);
    assert_eq!(app.listed().await?, 1);
    assert_eq!(app.does("applications.restore", &id).await?, before);
    assert_eq!(app.fake.requests().len(), 1);
    Ok(())
}

#[tokio::test]
async fn sri_81_a_removal_stops_the_writing_and_an_undo_starts_it_again() -> Outcome {
    let app = App::with(RESUME).await?;
    let (reply, reached, _let_go) = Reply::stream().hold();
    app.fake.script(streamed_after(reply, GOOD));
    let id = app.applied().await?;
    reached.await?;
    let operation = app.resume(&id).await?["writing"]["operation_id"].clone();
    app.does("applications.remove", &id).await?;
    app.until_it_is(&operation, "cancelled").await?;
    app.fake.until_a_client_left().await?;
    app.fake.script(streamed(GOOD));
    app.does("applications.restore", &id).await?;
    let resume = app.settled(&id).await?;
    assert_eq!(resume["failed"], Value::Null);
    assert!(resume["document"]["markdown"].is_string());
    assert_eq!(app.fake.requests().len(), 2);
    Ok(())
}

/// Holds each write of the store before its commit until the answer drops.
pub(super) fn keeps_the_store_busy(app: &App) -> Result<mpsc::Sender<()>, StoreError> {
    let (release, released) = mpsc::channel::<()>();
    app.ctx
        .store
        .before_commit(move |_| while released.recv().is_ok() {})?;
    Ok(release)
}

#[tokio::test]
async fn r8_10_a_removal_ends_the_call_that_writes_the_resume_before_the_store_has_written_it()
-> Outcome {
    let app = App::with(RESUME).await?;
    let (reply, reached, _let_go) = Reply::stream().hold();
    app.fake.script(streamed_after(reply, GOOD));
    let id = app.applied().await?;
    reached.await?;
    let operation = app.resume(&id).await?["writing"]["operation_id"].clone();
    let release = keeps_the_store_busy(&app)?;
    let (removed, left) = tokio::join!(app.does("applications.remove", &id), async {
        let limit = Deadline::lasting(Duration::from_secs(30));
        let left = Clock::start(0)
            .within(limit, app.fake.until_a_client_left())
            .await;
        drop(release);
        left
    });
    left??;
    removed?;
    app.until_it_is(&operation, "cancelled").await?;
    assert_eq!(app.listed().await?, 0);
    app.fake.script(streamed(GOOD));
    app.does("applications.restore", &id).await?;
    assert_eq!(app.settled(&id).await?["failed"], Value::Null);
    assert_eq!(app.fake.requests().len(), 2);
    Ok(())
}

#[tokio::test]
async fn r8_10_a_removal_stops_a_writing_that_the_store_queues_just_before_it() -> Outcome {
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
    let (queued, removed, read) = tokio::join!(
        app.ctx
            .runner
            .submit("tailor", RequestedBy::User, subject, input),
        app.does("applications.remove", &id),
        async {
            for _ in 0..3 {
                app.does("applications.get", &id).await?;
            }
            drop(release);
            Ok::<_, CoreError>(())
        }
    );
    read?;
    removed?;
    app.until_it_is(&json!(queued?), "cancelled").await?;
    Ok(())
}

#[tokio::test]
async fn r8_10_an_undo_starts_a_writing_that_the_removal_stopped_before_it_began() -> Outcome {
    let app = App::with(RESUME).await?;
    app.queue.abort();
    let id = app.applied().await?;
    let stopped = app.resume(&id).await?["writing"]["operation_id"].clone();
    let release = keeps_the_store_busy(&app)?;
    let (removed, read) = tokio::join!(app.does("applications.remove", &id), async {
        for _ in 0..3 {
            app.does("applications.get", &id).await?;
        }
        app.seam.move_wall(1000);
        drop(release);
        Ok::<_, CoreError>(())
    });
    read?;
    removed?;
    app.until_it_is(&stopped, "cancelled").await?;
    app.does("applications.restore", &id).await?;
    let writing = app.resume(&id).await?["writing"].clone();
    assert_eq!(writing["state"], "queued");
    assert_ne!(writing["operation_id"], stopped);
    Ok(())
}

/// The store is busy, so the stopped writing has not ended when "Undo" comes.
#[tokio::test]
async fn r8_10_an_undo_at_once_starts_the_writing_again() -> Outcome {
    for away in ["applications.remove", "applications.archive"] {
        let app = App::with(RESUME).await?;
        let (reply, reached, _let_go) = Reply::stream().hold();
        app.fake.script(streamed_after(reply, GOOD));
        let id = app.applied().await?;
        reached.await?;
        let stopped = app.resume(&id).await?["writing"]["operation_id"].clone();
        app.fake.script(streamed(GOOD));
        let release = keeps_the_store_busy(&app)?;
        let reads = async || {
            for _ in 0..3 {
                app.does("applications.get", &id).await?;
            }
            Ok::<_, CoreError>(())
        };
        let (left, undone, read) = tokio::join!(
            app.does(away, &id),
            async {
                reads().await?;
                let limit = Deadline::lasting(Duration::from_secs(30));
                let undone = app.does("applications.restore", &id);
                let late =
                    |_| CoreError::new(ErrorCode::Cancelled, "the undo waits for more than 30 s");
                Clock::start(0).within(limit, undone).await.map_err(late)?
            },
            async {
                reads().await?;
                reads().await?;
                drop(release);
                Ok::<_, CoreError>(())
            }
        );
        read?;
        left?;
        undone?;
        let resume = app.settled(&id).await?;
        assert!(resume["document"]["markdown"].is_string(), "{resume:#}");
        app.until_it_is(&stopped, "cancelled").await?;
        assert_eq!(app.fake.requests().len(), 2);
    }
    Ok(())
}

/// The store has the removal before the end of the writing that it stops.
#[tokio::test]
async fn r8_10_a_job_that_starts_again_at_once_gets_its_resume() -> Outcome {
    let app = App::with(RESUME).await?;
    let (reply, reached, _let_go) = Reply::stream().hold();
    app.fake.script(streamed_after(reply, GOOD));
    let job = app.job("Data engineer", POSTING).await?;
    let application = app.press(&job).await?;
    let id = application["card"]["id"].as_str().ok_or("no id")?;
    reached.await?;
    let writing = app.resume(id).await?["writing"]["operation_id"].clone();
    app.fake.script(streamed(GOOD));
    let removed = id.to_owned();
    let remove = move |db: &_| applications::remove(db, &removed, NOW);
    app.ctx.store.write(remove).await?;
    let (started, stopped) = tokio::join!(app.press(&job), async {
        for _ in 0..3 {
            app.listed().await?;
        }
        let writing = writing.as_str().ok_or("no writing")?;
        Ok::<_, Box<dyn Error>>(app.ctx.runner.cancel(writing).await?)
    });
    stopped?;
    assert_eq!(started?["card"]["id"], id);
    let resume = app.settled(id).await?;
    assert!(resume["document"]["markdown"].is_string(), "{resume:#}");
    assert_eq!(app.fake.requests().len(), 2);
    Ok(())
}

#[tokio::test]
async fn r8_10_an_undo_of_no_removal_starts_no_second_writing() -> Outcome {
    let app = App::with(RESUME).await?;
    let (reply, reached, let_go) = Reply::stream().hold();
    app.fake.script(streamed_after(reply, GOOD));
    let id = app.applied().await?;
    reached.await?;
    let limit = Deadline::lasting(Duration::from_secs(5));
    let undone = app.does("applications.restore", &id);
    Clock::start(0).within(limit, undone).await??;
    let_go.send(()).map_err(|()| "the call ended")?;
    assert_eq!(app.settled(&id).await?["failed"], Value::Null);
    let writings = "SELECT count(*) FROM operations WHERE kind = 'tailor'";
    assert_eq!(app.count(writings).await?, 1);
    Ok(())
}

#[tokio::test]
async fn r8_10_a_removal_that_is_refused_stops_no_work() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, _) = app.written().await?;
    let (reply, reached, let_go) = Reply::stream().hold();
    app.fake.script(streamed_after(reply, GOOD));
    app.again(&id, "").await?;
    reached.await?;
    let applied = json!({ "id": id, "stage": "applied" });
    app.call("applications.move", applied).await?;
    let refused = app.does("applications.remove", &id).await;
    assert_eq!(code(refused), Some(ErrorCode::AlreadySent));
    let_go.send(()).map_err(|()| "the call ended")?;
    assert_eq!(app.settled(&id).await?["failed"], Value::Null);
    Ok(())
}

#[tokio::test]
async fn sri_81_an_undo_starts_no_writing_that_the_candidate_had_stopped() -> Outcome {
    let app = App::with(RESUME).await?;
    let (reply, reached, _let_go) = Reply::stream().hold();
    app.fake.script(streamed_after(reply, GOOD));
    let id = app.applied().await?;
    reached.await?;
    let operation = app.resume(&id).await?["writing"]["operation_id"].clone();
    app.call("operations.cancel", json!({ "id": operation }))
        .await?;
    app.settled(&id).await?;
    app.seam.move_wall(1_000);
    app.does("applications.remove", &id).await?;
    let undone = app.does("applications.restore", &id).await?;
    assert_eq!(undone["card"]["resume"], "not_written");
    assert_eq!(app.fake.requests().len(), 1);
    Ok(())
}

#[tokio::test]
async fn sri_81_a_job_started_again_after_a_removal_has_the_same_application_and_resume() -> Outcome
{
    let app = App::with(RESUME).await?;
    let (id, resume) = app.written().await?;
    app.does("applications.remove", &id).await?;
    let jobs = app.call("jobs.list", json!({})).await?;
    let job = jobs["jobs"][0]["id"].as_str().ok_or("no job")?.to_owned();
    let started = app.press(&job).await?;
    assert_eq!(started["card"]["id"], id.as_str());
    assert_eq!(started["card"]["stage"], "queued");
    assert_eq!(app.resume(&id).await?, resume);
    assert_eq!(app.count("SELECT count(*) FROM applications").await?, 1);
    assert_eq!(app.fake.requests().len(), 1);
    Ok(())
}

#[tokio::test]
async fn sri_81_an_undo_never_makes_a_second_application_of_1_role() -> Outcome {
    let app = App::with(RESUME).await?;
    let (one, other) = app.twins().await?;
    app.fake.script(streamed(GOOD));
    app.fake.script(streamed(GOOD));
    let first = app.press(&one).await?["card"]["id"].clone();
    let first = first.as_str().ok_or("no id")?;
    app.settled(first).await?;
    app.does("applications.remove", first).await?;
    app.press(&other).await?;
    let undone = app.does("applications.restore", first).await;
    assert_eq!(code(undone), Some(ErrorCode::AlreadyTracked));
    assert_eq!(app.count(LIVE).await?, 1);
    Ok(())
}

#[tokio::test]
async fn sri_81_an_application_that_went_out_is_archived_and_never_removed() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, _) = app.written().await?;
    let applied = json!({ "id": id, "stage": "applied" });
    let moved = app.call("applications.move", applied).await?;
    assert_eq!(moved["card"]["is_sent"], true);
    let refused = app.does("applications.remove", &id).await;
    assert_eq!(code(refused), Some(ErrorCode::AlreadySent));
    let archived = app.does("applications.archive", &id).await?;
    assert_eq!(archived["card"]["is_archived"], true);
    let listed = app.call("applications.list", json!({})).await?;
    assert_eq!(listed["applications"][0]["is_archived"], true);
    let jobs = app.call("jobs.list", json!({})).await?;
    assert_eq!(jobs["jobs"], json!([]));
    let back = app.does("applications.restore", &id).await?;
    assert_eq!(back["card"]["is_archived"], false);
    app.does("applications.archive", &id).await?;
    let interview = json!({ "id": id, "stage": "interviewing" });
    let moved = app.call("applications.move", interview).await?;
    assert_eq!(moved["card"]["is_archived"], false);
    Ok(())
}

#[tokio::test]
async fn sri_88_an_application_says_that_its_resume_is_older_than_my_resume() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, _) = app.written().await?;
    app.save(&RESUME.replace("40 services", "41 services"))
        .await?;
    let card = |application: Value| application["card"]["resume"].clone();
    assert_eq!(
        card(app.does("applications.get", &id).await?),
        "out_of_date"
    );
    let listed = app.call("applications.list", json!({})).await?;
    assert_eq!(listed["applications"][0]["resume"], "out_of_date");
    app.fake.script(streamed(GOOD));
    app.again(&id, "").await?;
    app.settled(&id).await?;
    assert_eq!(card(app.does("applications.get", &id).await?), "ready");
    app.save(RESUME).await?;
    let applied = json!({ "id": id, "stage": "applied" });
    let sent = app.call("applications.move", applied).await?;
    assert_eq!(card(sent), "ready", "the employer has that one");
    Ok(())
}

#[tokio::test]
async fn sri_82_a_rejected_application_keeps_its_state_and_sends_nothing() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, _) = app.written().await?;
    let rejected = json!({ "id": id, "stage": "rejected" });
    let card = app.call("applications.move", rejected).await?["card"].clone();
    assert_eq!(card["stage"], "rejected");
    assert_eq!(card["is_sent"], false);
    let form = app.does("apply.get", &id).await?;
    assert_eq!(form["refused"], "application_rejected");
    let refused = app.does("apply.start", &id).await;
    assert_eq!(code(refused), Some(ErrorCode::ApplicationRejected));
    let interview = json!({ "id": id, "stage": "interviewing" });
    app.call("applications.move", interview).await?;
    let form = app.does("apply.get", &id).await?;
    assert_eq!(form["refused"], "already_sent");
    Ok(())
}

#[tokio::test]
async fn the_history_says_that_the_app_wrote_the_resume_the_candidate_asked_for() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, _) = app.written().await?;
    let application = app.does("applications.get", &id).await?;
    let made = |at: usize| application["history"][at]["made_by"].clone();
    assert_eq!((made(0), made(1)), (json!("app"), json!("user")));
    Ok(())
}

#[tokio::test]
async fn a_closed_posting_still_lets_the_candidate_remove_its_application() -> Outcome {
    let app = App::with(RESUME).await?;
    let (id, _) = app.written().await?;
    let close = |db: &_| jobs::close_unlisted(db, crate::BOARD, NOW + 1, &[]);
    app.ctx.store.write(close).await?;
    app.does("applications.remove", &id).await?;
    assert_eq!(app.listed().await?, 0);
    Ok(())
}
