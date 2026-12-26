use std::error::Error;
use std::time::Duration;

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
    let old = Store::open_with(folder.path(), &MIGRATIONS[..22])?;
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

fn holds(db: &Connection) -> Result<Vec<Vec<Value>>, StoreError> {
    let mut query = db.prepare(
        "SELECT llm_holds.rowid, llm_holds.id, provider, model, reason, detail, until_at, wait_ms, probe_id,
            llm_holds.created_at, cleared_at, operations.id, state
        FROM llm_holds LEFT JOIN operations ON hold_id = llm_holds.id ORDER BY 1, 12",
    )?;
    let rows = query.query_map([], |row| (0..13).map(|at| row.get(at)).collect())?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn hold_indexes(db: &Connection) -> Result<Vec<(String, String)>, StoreError> {
    let mut query = db.prepare(
        "SELECT name, sql FROM sqlite_schema
        WHERE type = 'index' AND sql LIKE '%hold%' ORDER BY name",
    )?;
    let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[tokio::test]
async fn r3_9_the_holds_of_an_older_version_keep_their_runs_and_the_new_version_takes_a_new_reason()
-> Outcome {
    let folder = TempDir::new()?;
    let old = Store::open_with(folder.path(), &MIGRATIONS[..23])?;
    old.write(|db| {
        Ok(db.execute_batch(
            "INSERT INTO llm_holds (rowid, id, provider, model, reason, detail, until_at, wait_ms,
                probe_id, created_at, cleared_at)
            VALUES (3, 'a', 'claude', 'm', 'model_unavailable', 'gone', 7, 5, 'p', 2, NULL),
                (5, 'b', NULL, NULL, 'spend_limit_day', '$3 of $3', NULL, NULL, NULL, 3, NULL),
                (8, 'c', 'claude', NULL, 'network', 'lost', 9, 6, NULL, 3, 4);
            INSERT INTO operations (id, kind, state, requested_by, created_at, hold_id)
            VALUES ('x', 'score', 'waiting', 'app', 1, 'a'),
                ('y', 'score', 'waiting', 'app', 1, 'b'),
                ('z', 'score', 'waiting', 'app', 1, 'b');
            INSERT INTO llm_calls (id, kind, provider, model, state, cost_source, created_at)
            VALUES ('paid', 'score', 'claude', 'm', 'ok', 'extra_usage', 1),
                ('covered', 'score', 'claude', 'm', 'ok', 'plan', 1)",
        )?)
    })
    .await?;
    let (before, before_indexes) = (old.read(holds).await?, old.read(hold_indexes).await?);
    assert_eq!((before.len(), before_indexes.len()), (4, 2));
    old.close()?;

    let store = Store::open(folder.path())?;
    assert_eq!(store.read(holds).await?, before);
    assert_eq!(store.read(hold_indexes).await?, before_indexes);
    let paid = |db: &Connection| {
        let paid = "SELECT id FROM llm_calls WHERE pays_extra";
        Ok(db.query_row(paid, [], |row| row.get::<_, String>(0))?)
    };
    assert_eq!(store.read(paid).await?, "paid");
    let is_allowed = |db: &Connection| {
        let allowed = "SELECT extra_usage_allowed FROM settings";
        Ok(db.query_row(allowed, [], |row| row.get::<_, bool>(0))?)
    };
    assert!(!store.read(is_allowed).await?);
    store
        .write(|db| {
            Ok(db.execute_batch(
                "INSERT INTO llm_holds (id, provider, reason, detail, created_at)
                VALUES ('d', 'claude', 'extra_usage_off', 'used up', 5)",
            )?)
        })
        .await?;
    let forget = |db: &Connection| Ok(db.execute("DELETE FROM llm_holds WHERE id = 'a'", [])?);
    let kept = store.write(forget).await;
    assert!(kept.is_err(), "a run waits for a hold that is gone");
    Ok(())
}

/// Each row is a call: its state, its error and whether it cost money beyond the plan.
#[tokio::test]
async fn r3_10_only_a_call_that_tells_something_of_the_key_or_the_plan_is_the_last_word() -> Outcome
{
    let folder = TempDir::new()?;
    let store = Store::open(folder.path())?;
    store
        .write(|db| llm::connect(db, "claude", None, false, None, 10))
        .await?;
    for (at, state, error, pays_extra, expected) in [
        (9, "failed", "auth_failed", false, None),
        (10, "failed", "timeout", false, None),
        (11, "ok", "", false, Some(LastWord::Worked)),
        (
            12,
            "failed",
            "auth_failed",
            false,
            Some(LastWord::Refused("auth_failed".to_owned())),
        ),
        (
            13,
            "failed",
            "network",
            false,
            Some(LastWord::Refused("auth_failed".to_owned())),
        ),
        (
            14,
            "cancelled",
            "cancelled",
            false,
            Some(LastWord::Refused("auth_failed".to_owned())),
        ),
        (15, "ok", "", true, Some(LastWord::PaidExtra(None))),
        (
            16,
            "failed",
            "timeout",
            false,
            Some(LastWord::PaidExtra(None)),
        ),
        (17, "ok", "", false, Some(LastWord::Worked)),
        (
            18,
            "failed",
            "cli_started_on_key",
            false,
            Some(LastWord::Refused("cli_started_on_key".to_owned())),
        ),
        (
            19,
            "failed",
            "reply_cut",
            true,
            Some(LastWord::PaidExtra(None)),
        ),
        (20, "ok", "", false, Some(LastWord::Worked)),
        (21, "sent", "", false, Some(LastWord::Worked)),
        (22, "sent", "", true, Some(LastWord::PaidExtra(None))),
    ] {
        let last = store.write(move |db| {
            db.execute(
                "INSERT INTO llm_calls (id, kind, provider, model, state, error_code, pays_extra,
                    cost_source, created_at)
                VALUES (?1, 'score', 'claude', 'm', ?2, nullif(?3, ''), ?4,
                    iif(?2 = 'sent', NULL, 'plan'), ?1)",
                (at, state, error, pays_extra),
            )?;
            llm::last_word(db, "claude")
        });
        assert_eq!(last.await?.map(|(word, _)| word), expected, "{at}");
    }
    let resets = store.write(|db| {
        llm::set_pays_extra(db, "22", 50, Some(Duration::from_millis(20)))?;
        llm::last_word(db, "claude")
    });
    let word = resets.await?.map(|(word, _)| word);
    assert_eq!(word, Some(LastWord::PaidExtra(Some(70))));
    Ok(())
}
