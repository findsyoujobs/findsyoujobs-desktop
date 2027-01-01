use std::error::Error;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_store::Store;
use serde_json::{Value, json};
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

async fn with_a_run(
    window: impl Fn(&Path) -> io::Result<()> + Send + Sync + 'static,
) -> Result<(TempDir, Dispatcher), Box<dyn Error>> {
    let folder = TempDir::new()?;
    let store = Arc::new(Store::open(folder.path())?);
    store
        .write(|db| {
            db.execute_batch(
                "INSERT INTO jobs (id, content_hash, title, source, origin, ingested_at, feed_since)
                VALUES ('job-1', 'hash', 'Engineer', 'manual', 'manual', 0, 0);
                INSERT INTO applications (id, job_id, stage, origin)
                VALUES ('application-1', 'job-1', 'queued', 'discovered');
                INSERT INTO apply_runs (id, application_id, operation_id, status, code, source_url,
                    started_at, ended_at)
                VALUES ('run-1', 'application-1', 'operation-0', 'unconfirmed', 'submit_unconfirmed',
                    'https://a.b/c', 0, 0);",
            )?;
            Ok(())
        })
        .await?;
    let mut ctx = Ctx::new(PathBuf::from("data"), store, Arc::new(Clock::start(0)))?;
    ctx.open_folder = Arc::new(window);
    Ok((folder, Dispatcher::start(ACTIONS, || ctx)?))
}

async fn show(dispatcher: &Dispatcher, input: Value) -> Result<Value, Value> {
    dispatcher
        .dispatch("apply.show_pictures", input)
        .await
        .map_err(|error| json!(error)["code"].clone())
}

#[tokio::test]
async fn the_pictures_of_a_run_open_by_its_id_and_no_other_folder_opens() -> Outcome {
    let (opened, opening) = mpsc::channel();
    let window = move |folder: &Path| opened.send(folder.to_owned()).map_err(io::Error::other);
    let (_folder, dispatcher) = with_a_run(window).await?;
    assert_eq!(
        show(&dispatcher, json!({ "run_id": "run-1" })).await,
        Ok(json!({}))
    );
    let folder = Path::new("data").join("apply_runs").join("run-1");
    assert_eq!(opening.try_recv(), Ok(folder));

    for input in [
        json!({ "run_id": "run-2" }),
        json!({ "run_id": ".." }),
        json!({ "run_id": "run-1/../.." }),
        json!({ "run_id": "/" }),
        json!({ "run_id": "" }),
        json!({ "run_id": "run-1", "folder": "/" }),
        json!({ "folder": "/" }),
        json!({}),
    ] {
        let refused = show(&dispatcher, input.clone()).await;
        assert_eq!(refused, Err(json!("invalid_input")), "{input}");
    }
    assert_eq!(opening.try_recv(), Err(mpsc::TryRecvError::Empty));
    Ok(())
}

#[tokio::test]
async fn a_folder_that_does_not_open_is_said() -> Outcome {
    let (_folder, dispatcher) = with_a_run(|_folder| Err(io::ErrorKind::NotFound.into())).await?;
    let answer = show(&dispatcher, json!({ "run_id": "run-1" })).await;
    assert_eq!(answer, Err(json!("folder_not_opened")));
    Ok(())
}
