//! The connected AI providers, the model of each kind of work, and the ledger of every call.

use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Row};
use serde_json::Value;

use crate::{DueAt, StoreError};

const PROVIDERS: &str = "SELECT provider, base_url, has_key, key_hint, test_id FROM llm_providers";
const PROVIDER: &str = "SELECT provider, base_url, has_key, key_hint, test_id FROM llm_providers
    WHERE provider = ?1";
const LAST_WORD: &str =
    "SELECT iif(error_code IN ('auth_failed', 'cli_started_on_key'), error_code, NULL),
        pays_extra, created_at + ifnull(latency_ms, 0), plan_resets_at
    FROM llm_calls JOIN llm_providers USING (provider)
    WHERE provider = ?1 AND created_at >= added_at AND (state = 'ok'
        OR error_code IN ('auth_failed', 'cli_started_on_key') OR pays_extra)
    ORDER BY llm_calls.rowid DESC LIMIT 1";
const CONNECT: &str = "INSERT INTO llm_providers (provider, base_url, has_key, key_hint, added_at)
    VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (provider) DO UPDATE SET base_url = excluded.base_url,
    has_key = excluded.has_key, key_hint = excluded.key_hint, test_id = NULL,
    added_at = excluded.added_at";
const DISCONNECT: &str = "DELETE FROM llm_providers WHERE provider = ?1";
const SET_TEST: &str = "UPDATE llm_providers SET test_id = ?2 WHERE provider = ?1";
const ROUTES: &str = "SELECT kind, provider, model FROM llm_routes ORDER BY rowid";
const ROUTE: &str = "SELECT kind, provider, model FROM llm_routes WHERE kind = ?1";
const SET_ROUTE: &str = "UPDATE llm_routes SET provider = ?2, model = ?3 WHERE kind = ?1";
const FILL_MODELS: &str = "UPDATE llm_routes SET model = ?2 WHERE provider = ?1 AND model IS NULL";
const UNROUTE: &str = "UPDATE llm_routes SET provider = NULL, model = NULL WHERE provider = ?1";
const SENT: &str = "INSERT INTO llm_calls
    (id, operation_id, kind, provider, model, attempt, state, created_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'sent', ?7)";
const RETRIES_AT: &str = "UPDATE llm_calls SET retry_at = ?2 WHERE id = ?1";
const LAST_ERRORS: &str = "SELECT ifnull(error_code, '') FROM llm_calls
    WHERE provider = ?1 AND state IN ('ok', 'failed') ORDER BY rowid DESC LIMIT ?2";
const SET_REFERENCE: &str = "UPDATE llm_calls SET provider_ref = ?2 WHERE id = ?1";
const SET_PAYS_EXTRA: &str =
    "UPDATE llm_calls SET pays_extra = 1, plan_resets_at = ?2 WHERE id = ?1";
const SETTLE: &str = "UPDATE llm_calls SET state = ?2, error_code = ?3, tokens_in = ?4,
    tokens_out = ?5, tokens_cache_read = ?6, tokens_cache_write = ?7, cost_usd = ?8,
    cost_source = ?9, latency_ms = ?10 WHERE id = ?1 AND state = 'sent' RETURNING id";
const SAVE_ANSWER: &str = "UPDATE llm_calls SET request_hash = ?2, answer = ?3 WHERE id = ?1";
const ANSWER_TO: &str = "SELECT answer FROM llm_calls
    WHERE operation_id = ?1 AND request_hash = ?2 AND answer IS NOT NULL LIMIT 1";
const FORGET_ANSWERS: &str = "UPDATE llm_calls SET request_hash = NULL, answer = NULL
    WHERE answer IS NOT NULL
        AND operation_id IN (SELECT id FROM operations WHERE finished_at IS NOT NULL)";
const CALL_OF: &str = "SELECT model, cost_usd, cost_source FROM llm_calls WHERE operation_id = ?1
    ORDER BY created_at DESC, id DESC LIMIT 1";
/// The calls of the run of operation `?1` and the next one, at the price `?4`, and then the price of its press.
/// With no price, each paid call counts as 1. A call that the app ended because the plan was used up does not count.
const SPENT_WITH: &str = "WITH run AS (
        SELECT id, input ->> '$.price.each_usd' AS each_usd FROM operations
        WHERE batch_id = (SELECT batch_id FROM operations WHERE id = ?1)
            AND input ->> '$.price.provider' = ?2 AND input ->> '$.price.model' = ?3)
    SELECT ifnull(?4, 1) + total(iif(?4 IS NULL, ifnull(cost_usd > 0, 1), ifnull(cost_usd, max(each_usd, ?4)))),
        (SELECT total(iif(?4 IS NULL, 1, each_usd)) FROM run)
    FROM run JOIN llm_calls ON operation_id = run.id AND error_code IS NOT 'extra_usage_off'";
const DEAREST_SCORE: &str = "SELECT ifnull(max(cost_usd), 0) FROM llm_calls
    WHERE provider = ?1 AND model = ?2 AND kind IN ('score', 'llm_test')";
const IS_AWAITED: &str =
    "SELECT EXISTS (SELECT 1 FROM llm_calls AS c LEFT JOIN operations AS o ON o.id = operation_id
    WHERE c.state = 'sent' AND ifnull(requested_by IN ('user', 'agent'), 1))";
const UNSETTLED: &str = "SELECT id, provider FROM llm_calls WHERE state = 'sent'";

pub(crate) const STATEMENTS: &[&str] = &[
    PROVIDERS,
    PROVIDER,
    LAST_WORD,
    CONNECT,
    DISCONNECT,
    SET_TEST,
    ROUTES,
    ROUTE,
    SET_ROUTE,
    FILL_MODELS,
    UNROUTE,
    SENT,
    RETRIES_AT,
    LAST_ERRORS,
    SET_REFERENCE,
    SET_PAYS_EXTRA,
    SETTLE,
    SAVE_ANSWER,
    ANSWER_TO,
    FORGET_ANSWERS,
    CALL_OF,
    SPENT_WITH,
    DEAREST_SCORE,
    IS_AWAITED,
    UNSETTLED,
];

/// A provider that the candidate connected. Its key is in the keychain and never here, only its hint. The core owns
/// the words that `provider` can hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provider {
    pub provider: String,
    /// The candidate's own address, or `None` for the one the app knows.
    pub base_url: Option<String>,
    pub has_key: bool,
    /// The part of the key that the screen shows, or `None` when that would leave too little hidden.
    pub key_hint: Option<String>,
    /// The operation that tested this connection last.
    pub test_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LastWord {
    Worked,
    /// The provider refused the key or the sign-in, or the tool of a plan started on a key. With the code.
    Refused(String),
    /// The call went beyond the plan, for money. With the time when the plan resets, if the provider said it.
    PaidExtra(Option<i64>),
}

/// The model that does 1 kind of work. With no provider, the work is off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub kind: String,
    pub provider: Option<String>,
    pub model: Option<String>,
}

/// A call that is about to leave.
pub struct Sent {
    pub id: String,
    pub operation_id: Option<String>,
    pub kind: String,
    pub provider: String,
    pub model: String,
    /// From 1 to 3.
    pub attempt: u8,
    pub created_at: i64,
}

/// How a call ended, and what it used and cost.
pub struct Settled {
    pub state: String,
    pub error_code: Option<String>,
    pub tokens_in: Option<i64>,
    pub tokens_out: Option<i64>,
    pub tokens_cache_read: Option<i64>,
    pub tokens_cache_write: Option<i64>,
    pub cost_usd: Option<f64>,
    pub cost_source: String,
    pub latency_ms: Option<i64>,
}

/// The model that an operation asked, and what that cost.
#[derive(Clone, Debug, PartialEq)]
pub struct CallOf {
    pub model: String,
    pub cost_usd: Option<f64>,
    /// `None` until the call ends.
    pub cost_source: Option<String>,
}

pub fn providers(db: &Connection) -> Result<Vec<Provider>, StoreError> {
    let mut providers = db.prepare(PROVIDERS)?;
    let rows = providers.query_map([], provider_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn provider(db: &Connection, provider: &str) -> Result<Option<Provider>, StoreError> {
    Ok(db
        .query_row(PROVIDER, [provider], provider_row)
        .optional()?)
}

/// What the last call that tells it says about a provider since its key or its plan was connected. A call
/// that failed for another reason, such as a lost network, tells nothing. `None` when no call tells. With the
/// time when that call ended.
pub fn last_word(db: &Connection, provider: &str) -> Result<Option<(LastWord, i64)>, StoreError> {
    let last = db.query_row(LAST_WORD, [provider], |row| {
        let word = match (row.get(0)?, row.get(1)?) {
            (Some(code), _) => LastWord::Refused(code),
            (None, true) => LastWord::PaidExtra(row.get(3)?),
            (None, false) => LastWord::Worked,
        };
        Ok((word, row.get(2)?))
    });
    Ok(last.optional()?)
}

/// Keeps a provider, or its new key and address.
pub fn connect(
    db: &Connection,
    provider: &str,
    base_url: Option<&str>,
    has_key: bool,
    key_hint: Option<&str>,
    now_ms: i64,
) -> Result<(), StoreError> {
    db.execute(CONNECT, (provider, base_url, has_key, key_hint, now_ms))?;
    Ok(())
}

/// Forgets a provider, and turns the work it did off.
pub fn disconnect(db: &Connection, provider: &str) -> Result<(), StoreError> {
    db.execute(UNROUTE, [provider])?;
    db.execute(DISCONNECT, [provider])?;
    Ok(())
}

pub fn set_test(db: &Connection, provider: &str, operation_id: &str) -> Result<(), StoreError> {
    db.execute(SET_TEST, (provider, operation_id))?;
    Ok(())
}

/// The route of each kind of work, in the order the app lists them.
pub fn routes(db: &Connection) -> Result<Vec<Route>, StoreError> {
    let mut routes = db.prepare(ROUTES)?;
    let rows = routes.query_map([], route_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn route(db: &Connection, kind: &str) -> Result<Route, StoreError> {
    Ok(db.query_row(ROUTE, [kind], route_row)?)
}

pub fn set_route(db: &Connection, route: &Route) -> Result<(), StoreError> {
    db.execute(SET_ROUTE, (&route.kind, &route.provider, &route.model))?;
    Ok(())
}

/// Names the model of each kind of work that a provider has and no model does. True when there was one.
pub fn fill_models(db: &Connection, provider: &str, model: &str) -> Result<bool, StoreError> {
    Ok(db.execute(FILL_MODELS, (provider, model))? > 0)
}

/// Adds the call's row in the state `sent`. The call leaves only after this commits.
pub fn sent(db: &Connection, call: &Sent) -> Result<(), StoreError> {
    db.execute(
        SENT,
        (
            &call.id,
            &call.operation_id,
            &call.kind,
            &call.provider,
            &call.model,
            call.attempt,
            call.created_at,
        ),
    )?;
    Ok(())
}

/// Keeps the provider's own id for a call.
pub fn set_reference(db: &Connection, id: &str, reference: &str) -> Result<(), StoreError> {
    db.execute(SET_REFERENCE, (id, reference))?;
    Ok(())
}

/// Keeps that the plan does not cover a call, as soon as the provider says so, and when the plan resets.
pub fn set_pays_extra(
    db: &Connection,
    id: &str,
    now_ms: i64,
    resets_in: Option<Duration>,
) -> Result<(), StoreError> {
    let resets_at = resets_in.map(|wait| DueAt::after(now_ms, wait).at_ms());
    db.execute(SET_PAYS_EXTRA, (id, resets_at))?;
    Ok(())
}

/// Ends a call that is still `sent`. A call in any other state is an error, so no end is written over
/// another.
pub fn settle(db: &Connection, id: &str, end: &Settled) -> Result<(), StoreError> {
    db.query_row(
        SETTLE,
        (
            id,
            &end.state,
            &end.error_code,
            end.tokens_in,
            end.tokens_out,
            end.tokens_cache_read,
            end.tokens_cache_write,
            end.cost_usd,
            &end.cost_source,
            end.latency_ms,
        ),
        |_| Ok(()),
    )?;
    Ok(())
}

/// Keeps the answer to a request of an operation, so a run that starts again does not pay for it again.
pub fn save_answer(
    db: &Connection,
    id: &str,
    request_hash: &str,
    answer: &Value,
) -> Result<(), StoreError> {
    db.execute(SAVE_ANSWER, (id, request_hash, answer))?;
    Ok(())
}

/// The answer that an unfinished operation already has to this request.
pub fn answer_to(
    db: &Connection,
    operation_id: &str,
    request_hash: &str,
) -> Result<Option<Value>, StoreError> {
    let answer = db.query_row(ANSWER_TO, (operation_id, request_hash), |row| row.get(0));
    Ok(answer.optional()?)
}

/// Drops the answers of the operations that ended. They hold the user's words, and no run needs them.
pub(crate) fn forget_answers(db: &Connection) -> Result<(), StoreError> {
    db.execute(FORGET_ANSWERS, [])?;
    Ok(())
}

/// Keeps when the next attempt after this one starts, and returns that time to wait for.
pub fn retries_at(
    db: &Connection,
    id: &str,
    now_ms: i64,
    gap: Duration,
) -> Result<DueAt, StoreError> {
    let due = DueAt::after(now_ms, gap);
    db.execute(RETRIES_AT, (id, due.at_ms()))?;
    Ok(due)
}

/// How the provider's last calls ended, the newest first: each one's error code, or an empty text
/// for a call that worked.
pub fn last_errors(db: &Connection, provider: &str, most: u8) -> Result<Vec<String>, StoreError> {
    let mut last = db.prepare(LAST_ERRORS)?;
    let rows = last.query_map((provider, most), |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The last call of an operation, or `None` when it made none.
pub fn call_of(db: &Connection, operation_id: &str) -> Result<Option<CallOf>, StoreError> {
    let row = db.query_row(CALL_OF, [operation_id], |row| {
        Ok(CallOf {
            model: row.get(0)?,
            cost_usd: row.get(1)?,
            cost_source: row.get(2)?,
        })
    });
    Ok(row.optional()?)
}

/// What the run of a call would cost after it, and the price that the press named. `next_usd` is the price of the
/// call, or `None` when no price list has its model. Both numbers then count calls.
pub fn spent_with(
    db: &Connection,
    operation_id: &str,
    call: &Sent,
    next_usd: Option<f64>,
) -> Result<(f64, f64), StoreError> {
    let input = (operation_id, &call.provider, &call.model, next_usd);
    Ok(db.query_row(SPENT_WITH, input, |row| Ok((row.get(0)?, row.get(1)?)))?)
}

/// The most that a score, or a test, which is shorter, cost on this model so far.
pub fn dearest_score(db: &Connection, provider: &str, model: &str) -> Result<f64, StoreError> {
    Ok(db.query_row(DEAREST_SCORE, (provider, model), |row| row.get(0))?)
}

/// Whether a call is on its way that the candidate waits for: theirs, Casey's, or 1 that no operation holds.
pub fn is_awaited(db: &Connection) -> Result<bool, StoreError> {
    Ok(db.query_row(IS_AWAITED, [], |row| row.get(0))?)
}

/// Ends each call that is still `sent` with the end that `end_of` gives for its provider.
pub fn settle_the_rest(
    db: &Connection,
    end_of: impl Fn(&str) -> Settled,
) -> Result<(), StoreError> {
    let mut unsettled = db.prepare(UNSETTLED)?;
    let rows = unsettled.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let calls: Vec<(String, String)> = rows.collect::<rusqlite::Result<_>>()?;
    for (id, provider) in calls {
        settle(db, &id, &end_of(&provider))?;
    }
    Ok(())
}

fn provider_row(row: &Row<'_>) -> rusqlite::Result<Provider> {
    Ok(Provider {
        provider: row.get(0)?,
        base_url: row.get(1)?,
        has_key: row.get(2)?,
        key_hint: row.get(3)?,
        test_id: row.get(4)?,
    })
}

fn route_row(row: &Row<'_>) -> rusqlite::Result<Route> {
    Ok(Route {
        kind: row.get(0)?,
        provider: row.get(1)?,
        model: row.get(2)?,
    })
}
