//! The run that follows an answer given while a form was on its way.

use findsyoujobs_store::Store;
use findsyoujobs_store::applicant::{self, Asking};
use findsyoujobs_store::apply::{End, Kind, Status};
use findsyoujobs_store::ops::State;
use tempfile::TempDir;

use super::*;

const STARTED: &str = "
    INSERT INTO jobs (id, content_hash, title, company, canonical_url, source, origin, ingested_at, feed_since)
    VALUES ('j', 'h', 'AI Engineer', 'Kelpie Pay', 'https://jobs.example/1', 'lever', 'scan', 0, 0);
    INSERT INTO applications (id, job_id, stage, origin) VALUES ('a', 'j', 'queued', 'discovered');
    INSERT INTO application_events (id, application_id, kind, to_stage, made_by, created_at)
    VALUES ('e', 'a', 'started', 'queued', 'app', 0);
    INSERT INTO documents (id, application_id, operation_id, markdown, model, resume_markdown, resume_version,
        created_at) VALUES ('paper', 'a', 'tailored', '# Asha', 'a-model', '# Asha', 1, 1);";

#[tokio::test]
async fn the_run_after_an_answer_keeps_who_asked_for_the_first_one()
-> Result<(), Box<dyn std::error::Error>> {
    for by in ["user", "agent", "app"] {
        let folder = TempDir::new()?;
        let store = Store::open(folder.path())?;
        let follows = store.write(move |db| {
            db.execute_batch(STARTED)?;
            db.execute(
                "INSERT INTO operations (id, kind, state, requested_by, application_id, created_at, finished_at)
                VALUES ('first', 'apply', 'failed', ?1, 'a', 1, 4)",
                [by],
            )?;
            let asking = Asking {
                label: "May we write to you?".to_owned(),
                words: "may we write to you?".to_owned(),
                kind: Kind::Text,
                options: Vec::new(),
                nth: 0,
            };
            let key = applicant::ask(db, &asking, 2)?;
            let run = apply::start(db, "a", "first", "paper", "u", true, 2)?;
            if let Some(run) = &run {
                apply::asks(db, run, &[(key.clone(), None)])?;
                let end = End {
                    status: Status::WaitingForUser,
                    code: None,
                    detail: String::new(),
                    final_url: String::new(),
                    evidence_from: None,
                    evidence: String::new(),
                };
                apply::end(db, run, &end, 3)?;
            }
            applicant::answer(db, &key, "Yes", 3)?;
            let ended = Moved {
                id: "first".to_owned(),
                kind: KIND.to_owned(),
                state: State::Failed,
            };
            next(db, &ended, 4)
        });
        let follows = follows.await?.ok_or("no run follows")?;
        assert_eq!(follows.requested_by.to_string(), by);
    }
    Ok(())
}
