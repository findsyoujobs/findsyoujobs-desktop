use std::error::Error;

use findsyoujobs_store::applications::{self, EventKind, Origin, Stage};
use findsyoujobs_store::documents::{self, Written};
use findsyoujobs_store::jobs::ManualJob;
use findsyoujobs_store::ops::{self, New, RequestedBy, State, Subject};
use findsyoujobs_store::{MIGRATIONS, Store};
use rusqlite::Connection;
use serde_json::json;
use tempfile::TempDir;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

fn job(title: &str) -> ManualJob {
    ManualJob {
        canonical_url: Some(format!("https://jobs.example/{title}")),
        content_hash: None,
        fingerprint: None,
        title: title.to_owned(),
        company: "Kelpie Pay".to_owned(),
        description: "Run Kafka.".to_owned(),
        search_text: String::new(),
        role_key: None,
    }
}

fn written(application_id: &str, operation_id: &str) -> Written {
    Written {
        application_id: application_id.to_owned(),
        operation_id: operation_id.to_owned(),
        markdown: format!("# Asha by {operation_id}"),
        notes: json!(["Kafka leads"]),
        guidance: String::new(),
        model: "a-model".to_owned(),
        resume_markdown: "# Asha".to_owned(),
        resume_version: 3,
    }
}

fn tailor(id: &str, application_id: &str) -> New {
    New {
        id: id.to_owned(),
        kind: "tailor".to_owned(),
        requested_by: RequestedBy::User,
        parent_id: None,
        subject: Subject {
            application_id: Some(application_id.to_owned()),
            ..Subject::default()
        },
        input: json!({}),
        retry_of: None,
        batch_id: None,
        created_at: 1,
    }
}

async fn started() -> Outcome<(TempDir, Store, String)> {
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    let start = |db: &_| {
        let job = findsyoujobs_store::jobs::find_or_insert(db, &job("engineer"), 1)?;
        applications::start(db, &job, RequestedBy::User, 2)
    };
    let id = store.write(start).await?.ok_or("no application")?;
    Ok((folder, store, id))
}

#[tokio::test]
async fn a_started_application_is_queued_and_a_job_has_only_1() -> Outcome {
    let (_folder, store, id) = started().await?;
    let wanted = id.clone();
    let found = store.read(move |db| applications::get(db, &wanted)).await?;
    let (application, history) = found.ok_or("the application is gone")?;
    assert_eq!(application.stage, Stage::Queued);
    assert_eq!(application.origin, Origin::Discovered);
    assert_eq!(application.applied_at, None);
    assert!(!application.has_resume);
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].kind, EventKind::Started);
    let job_id = application.job_id;
    let of = job_id.clone();
    let same = store.read(move |db| applications::of_job(db, &of));
    assert_eq!(same.await?, Some(id));
    let again = move |db: &_| applications::start(db, &job_id, RequestedBy::User, 3);
    assert_eq!(store.write(again).await?, None);
    Ok(())
}

#[tokio::test]
async fn a_new_resume_takes_the_place_of_the_old_one_and_the_old_one_stays() -> Outcome {
    let (_folder, store, id) = started().await?;
    let of = id.clone();
    let (first, second) = store
        .write(move |db| {
            let first = documents::write(db, &written(&of, "op 1"), RequestedBy::User, 10)?;
            documents::edit(db, &first, "# Asha, edited", RequestedBy::User, 11)?;
            documents::edit(db, &first, "# Asha, edited again", RequestedBy::User, 12)?;
            documents::edit(db, &first, "# Asha, edited again", RequestedBy::User, 13)?;
            let second = documents::write(db, &written(&of, "op 2"), RequestedBy::App, 20)?;
            Ok((first, second))
        })
        .await?;
    let read = move |db: &_| {
        Ok((
            documents::get(db, &first)?,
            documents::newest(db, &id)?,
            applications::get(db, &id)?,
        ))
    };
    let (old, newest, application) = store.read(read).await?;
    let old = old.ok_or("the old resume is gone")?;
    assert!(old.is_superseded);
    assert_eq!(old.written.markdown, "# Asha, edited again");
    assert_eq!((old.created_at, old.edited_at), (10, Some(12)));
    let newest = newest.ok_or("no newest resume")?;
    assert_eq!(newest.id, second);
    assert_eq!(newest.written.notes, json!(["Kafka leads"]));
    assert_eq!((newest.is_superseded, newest.edited_at), (false, None));
    let (application, history) = application.ok_or("the application is gone")?;
    assert!(application.has_resume);
    assert_eq!(history[0].made_by, RequestedBy::App);
    let kinds: Vec<_> = history
        .iter()
        .map(|event| (event.kind, event.created_at))
        .collect();
    assert_eq!(
        kinds,
        [
            (EventKind::ResumeWritten, 20),
            (EventKind::ResumeEdited, 12),
            (EventKind::ResumeWritten, 10),
            (EventKind::Started, 2),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn an_application_has_1_writing_at_a_time_and_its_last_run_says_why_it_failed() -> Outcome {
    let (_folder, store, id) = started().await?;
    let of = id.clone();
    store
        .write(move |db| ops::enqueue(db, &tailor("op 1", &of)))
        .await?;
    let of = id.clone();
    let second = store.write(move |db| ops::enqueue(db, &tailor("op 2", &of)));
    assert!(second.await.is_err());
    let of = id.clone();
    let last = store
        .write(move |db| {
            documents::hold_back(db, "op 1", &json!([{ "code": "missing" }]))?;
            let end = ops::End::Failed {
                code: "gate_failed".to_owned(),
                detail: String::new(),
            };
            ops::end(db, "op 1", State::Queued, &end, 5, 5)?;
            documents::last_run(db, &of, "tailor")
        })
        .await?;
    let last = last.ok_or("no run")?;
    assert_eq!(last.state, State::Failed);
    assert_eq!(last.error_code.as_deref(), Some("gate_failed"));
    assert_eq!(last.findings, Some(json!([{ "code": "missing" }])));
    store
        .write(move |db| ops::enqueue(db, &tailor("op 3", &id)))
        .await?;
    Ok(())
}

#[tokio::test]
async fn the_history_of_an_older_version_stays_as_it_was() -> Outcome {
    let folder = TempDir::new()?;
    let old = Store::open_with(folder.path(), &MIGRATIONS[..9])?;
    old.write(|db| {
        findsyoujobs_store::jobs::find_or_insert(db, &job("old"), 1)?;
        Ok(db.execute_batch(
            "INSERT INTO applications (id, job_id, stage, origin, notes, applied_at)
                SELECT 'old', id, 'offer', 'manual', 'Call', 1 FROM jobs;
            INSERT INTO application_events
                (id, application_id, kind, from_stage, to_stage, made_by, created_at)
            VALUES ('1', 'old', 'logged', NULL, 'applied', 'user', 1),
                ('2', 'old', 'stage_change', 'applied', 'offer', 'user', 2),
                ('3', 'old', 'notes', NULL, NULL, 'user', 3)",
        )?)
    })
    .await?;
    let events = |db: &Connection| {
        let mut query = db.prepare("SELECT rowid, * FROM application_events ORDER BY rowid")?;
        let rows = query.query_map([], |row| {
            (0..8)
                .map(|at| row.get::<_, rusqlite::types::Value>(at))
                .collect()
        })?;
        Ok(rows.collect::<Result<Vec<Vec<_>>, _>>()?)
    };
    let before = old.read(events).await?;
    old.close()?;
    let store = Store::open(folder.path())?;
    assert_eq!(before.len(), 3);
    assert_eq!(store.read(events).await?, before);
    let found = store.read(|db| applications::get(db, "old")).await?;
    let (application, _) = found.ok_or("the application is gone")?;
    assert_eq!(
        (application.stage, application.stage_since),
        (Stage::Offer, 2)
    );
    Ok(())
}
