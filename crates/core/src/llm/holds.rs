//! What stops the app's model calls now, for the screens (`coding-agent/specs/03-llm.md`, R3.17).

use findsyoujobs_store::holds::{self as rows, Hold as Row, Reason};
use findsyoujobs_store::llm::providers;
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::Serialize;

use super::Provider;
use super::gate::{is_used_up, pays_extra};
use super::settings::ProviderInput;
use crate::app::NoInput;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::settings::known;

/// Every hold that stops a call now, the oldest first. One whose wait is over lets the next call try.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Holds {
    pub holds: Vec<Hold>,
    /// The plans that are used up while the user allows paid extra usage, so each call now costs money.
    pub paid_extra: Vec<Provider>,
}

/// Why calls wait, and for how long.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Hold {
    pub reason: Reason,
    /// Null for a spend limit, which holds every provider that costs money.
    pub provider: Option<Provider>,
    /// The 1 model it holds, or null for all of the provider's.
    pub model: Option<String>,
    /// The provider's own words, for a screen's code line.
    pub detail: String,
    /// When the app tries again by itself, in milliseconds since 1970, UTC. Null waits for the user.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub until: Option<i64>,
    /// Whether it ends only when the user does something, or sooner if they do, or costs them a day when they do not.
    /// A used-up plan or a spend limit does not need them while it stops only the scores that the app started by itself.
    pub needs_user: bool,
    /// How many runs wait for its end.
    pub waiting: u32,
}

impl Hold {
    pub(crate) fn of(row: Row) -> Result<Self, CoreError> {
        let provider = row.provider.as_deref();
        Ok(Self {
            needs_user: row.until_at.is_none()
                || match row.reason {
                    Reason::SpendLimitDay | Reason::SpendLimitMonth | Reason::ExtraUsageOff => {
                        !row.holds_only_unasked
                    }
                    reason => reason == Reason::AuthFailed,
                },
            reason: row.reason,
            provider: provider.map(|name| known("provider", name)).transpose()?,
            model: row.model,
            detail: row.detail,
            until: row.until_at,
            waiting: row.waiting,
        })
    }
}

pub async fn list(ctx: Ctx, _input: NoInput) -> Result<Holds, CoreError> {
    let now_ms = ctx.clock.now();
    let read = ctx.store.read(|db| {
        let mut paid_extra = Vec::new();
        for connected in providers(db)? {
            if pays_extra(db, &connected.provider)? {
                paid_extra.push(connected.provider);
            }
        }
        Ok((rows::open(db)?, paid_extra))
    });
    let (open, paid_extra) = read.await?;
    let holds = open
        .into_iter()
        .filter(|hold| hold.waiting > 0 || !hold.is_due(now_ms))
        .map(Hold::of);
    Ok(Holds {
        holds: holds.collect::<Result<_, _>>()?,
        paid_extra: paid_extra
            .iter()
            .map(|name| known("provider", name))
            .collect::<Result<_, _>>()?,
    })
}

/// Lets 1 run try a held provider now. Its answer ends the hold for the rest. A plan that is known to be used
/// up is not tried, because each try can cost a part.
pub async fn retry(ctx: Ctx, input: ProviderInput) -> Result<Holds, CoreError> {
    let now_ms = ctx.clock.now();
    let end_waits = move |db: &_| {
        for hold in rows::open(db)? {
            let is_its = hold.provider.as_deref() == Some(input.provider.name());
            if is_its && !is_used_up(&hold, now_ms) {
                rows::end_wait(db, &hold.id, now_ms)?;
            }
        }
        Ok(((), Vec::new()))
    };
    ctx.runner.moving(end_waits).await?;
    list(ctx, NoInput {}).await
}

/// The error of a call that the user pressed while this hold stops it.
pub(super) fn code_of(reason: Reason) -> ErrorCode {
    match reason {
        Reason::AuthFailed => ErrorCode::AuthFailed,
        Reason::KeyLimit => ErrorCode::KeyLimit,
        Reason::CreditsOut => ErrorCode::CreditsOut,
        Reason::QuotaExceeded => ErrorCode::QuotaExceeded,
        Reason::ExtraUsageOff => ErrorCode::ExtraUsageOff,
        Reason::RateLimited => ErrorCode::RateLimited,
        Reason::Network => ErrorCode::Network,
        Reason::ModelUnavailable => ErrorCode::ModelUnavailable,
        Reason::Paused | Reason::SpendLimitDay | Reason::SpendLimitMonth => ErrorCode::Paused,
    }
}
