use std::error::Error;

use findsyoujobs_store::{Store, llm};
use tempfile::TempDir;

/// Each row is a call: its state and its error.
#[tokio::test]
async fn r3_10_only_a_call_that_worked_or_was_refused_says_if_the_key_is_refused()
-> Result<(), Box<dyn Error>> {
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    store
        .write(|db| llm::connect(db, "openrouter", None, true, None, 10))
        .await?;
    for (at, state, error, expected) in [
        (9, "failed", "auth_failed", false),
        (10, "failed", "timeout", false),
        (11, "ok", "", false),
        (12, "failed", "auth_failed", true),
        (13, "failed", "network", true),
        (14, "cancelled", "cancelled", true),
        (15, "ok", "", false),
    ] {
        let refused = store.write(move |db| {
            db.execute(
                "INSERT INTO llm_calls (id, kind, provider, model, state, error_code, cost_source, created_at)
                VALUES (?1, 'score', 'openrouter', 'm', ?2, nullif(?3, ''), 'provider', ?1)",
                (at, state, error),
            )?;
            llm::is_refused(db, "openrouter")
        });
        assert_eq!(refused.await?, expected, "{at}");
    }
    Ok(())
}
