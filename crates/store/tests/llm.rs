use std::error::Error;

use findsyoujobs_store::llm::{self, LastWord};
use findsyoujobs_store::{Connection, MIGRATIONS, Store, StoreError};
use rusqlite::types::Value;
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

fn calls(db: &Connection) -> Result<Vec<Vec<Value>>, StoreError> {
    let mut query = db.prepare(
        "SELECT rowid, id, operation_id, kind, provider, model, provider_ref, tokens_in, tokens_out,
            tokens_cache_read, tokens_cache_write, cost_usd, cost_source, latency_ms, state,
            error_code, created_at, attempt, retry_at, request_hash, answer
        FROM llm_calls ORDER BY rowid",
    )?;
    let rows = query.query_map([], |row| (0..21).map(|at| row.get(at)).collect())?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn indexes(db: &Connection) -> Result<Vec<(String, String)>, StoreError> {
    let mut query = db.prepare(
        "SELECT name, sql FROM sqlite_schema
        WHERE type = 'index' AND tbl_name = 'llm_calls' AND sql IS NOT NULL ORDER BY name",
    )?;
    let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[tokio::test]
async fn r3_6_the_ledger_of_an_older_version_stays_as_it_was_and_takes_paid_extra_usage() -> Outcome
{
    let folder = TempDir::new()?;
    let old = Store::open_with(folder.path(), &MIGRATIONS[..19])?;
    old.write(|db| {
        Ok(db.execute_batch(
            "INSERT INTO llm_calls (rowid, id, operation_id, kind, provider, model, provider_ref,
                tokens_in, tokens_out, tokens_cache_read, tokens_cache_write, cost_usd, cost_source,
                latency_ms, state, error_code, created_at, attempt, retry_at, request_hash, answer)
            VALUES (3, 'a', 'op', 'score', 'openrouter', 'm', 'ref', 1, 2, 3, 4, 0.5, 'provider', 6,
                'failed', 'timeout', 7, 2, 8, 'hash', '{}');
            INSERT INTO llm_calls (rowid, id, kind, provider, model, state, created_at)
            VALUES (5, 'b', 'score', 'claude', 'm', 'sent', 9)",
        )?)
    })
    .await?;
    let (before, before_indexes) = (old.read(calls).await?, old.read(indexes).await?);
    assert_eq!((before.len(), before_indexes.len()), (2, 5));
    old.close()?;

    let store = Store::open(folder.path())?;
    assert_eq!(store.read(calls).await?, before);
    assert_eq!(store.read(indexes).await?, before_indexes);
    store
        .write(|db| {
            Ok(db.execute_batch(
                "UPDATE llm_calls SET state = 'ok', cost_source = 'extra_usage' WHERE id = 'b'",
            )?)
        })
        .await?;
    Ok(())
}

/// Each row is a call: its state, its error and who said what it cost.
#[tokio::test]
async fn r3_10_only_a_call_that_tells_something_of_the_key_or_the_plan_is_the_last_word() -> Outcome
{
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    store
        .write(|db| llm::connect(db, "claude", None, false, None, 10))
        .await?;
    for (at, state, error, source, expected) in [
        (9, "failed", "auth_failed", "plan", None),
        (10, "failed", "timeout", "plan", None),
        (11, "ok", "", "plan", Some(LastWord::Worked)),
        (
            12,
            "failed",
            "auth_failed",
            "plan",
            Some(LastWord::Refused("auth_failed".to_owned())),
        ),
        (
            13,
            "failed",
            "network",
            "plan",
            Some(LastWord::Refused("auth_failed".to_owned())),
        ),
        (
            14,
            "cancelled",
            "cancelled",
            "plan",
            Some(LastWord::Refused("auth_failed".to_owned())),
        ),
        (15, "ok", "", "extra_usage", Some(LastWord::PaidExtra)),
        (16, "failed", "timeout", "plan", Some(LastWord::PaidExtra)),
        (17, "ok", "", "plan", Some(LastWord::Worked)),
        (
            18,
            "failed",
            "cli_started_on_key",
            "unknown",
            Some(LastWord::Refused("cli_started_on_key".to_owned())),
        ),
        (
            19,
            "failed",
            "reply_cut",
            "extra_usage",
            Some(LastWord::PaidExtra),
        ),
    ] {
        let last = store.write(move |db| {
            db.execute(
                "INSERT INTO llm_calls (id, kind, provider, model, state, error_code, cost_source, created_at)
                VALUES (?1, 'score', 'claude', 'm', ?2, nullif(?3, ''), ?4, ?1)",
                (at, state, error, source),
            )?;
            llm::last_word(db, "claude")
        });
        assert_eq!(last.await?.map(|(word, _)| word), expected, "{at}");
    }
    Ok(())
}
