//! What stands between a request and a provider: the open holds and the user's spend limits before a
//! call, and what a failed call leads to (`coding-agent/specs/03-llm.md` sections 5.4 and 5.5). Each
//! function here runs inside 1 write, so no 2 calls pass a check together.

use std::time::Duration;

use findsyoujobs_store::holds::{self, Hold, Put, Reason};
use findsyoujobs_store::llm::{self as rows, LastWord, Sent};
use findsyoujobs_store::ops::{self, Moved, RequestedBy};
use findsyoujobs_store::usage::{self, Period};
use findsyoujobs_store::{Connection, DueAt, StoreError, settings};

use super::prices::Billing;
use super::{Failure, Kind, Provider};
use crate::error::ErrorCode;
use crate::settings::known;

pub(super) const MOST_ATTEMPTS: u8 = 3;
/// This many failed calls in a row open the circuit.
const CIRCUIT: u8 = 5;
const SECOND: i64 = 1_000;
const MINUTE: i64 = 60 * SECOND;
const FIRST_PAUSE: i64 = MINUTE;
const LONGEST_PAUSE: i64 = 60 * MINUTE;
const LONGEST_GAP: Duration = Duration::from_secs(30);
/// The longest the app waits because a provider said so. No plan resets later than a month on.
pub(super) const LONGEST_ASKED: Duration = Duration::from_hours(31 * 24);
/// The user, who pressed something, waits this long for a provider at most.
const LONGEST_PRESS: i64 = MINUTE;
/// Why no call on a plan leaves while the user does not allow paid extra usage.
pub(super) const USED_UP: &str = "the plan is used up, and paid extra usage is off in the app";

/// Who a call is for.
#[derive(Clone)]
pub(super) enum Asker {
    /// The test of a provider, tried once. No limit stops it, and no hold but that of a plan that is known
    /// to be used up.
    Test,
    /// An action that the user pressed and waits for.
    Press,
    /// The run of an operation, which can wait for days.
    Run(String),
}

/// Whether a call may leave.
pub(super) enum Gate {
    /// It may, and its row is kept. It tries these holds again.
    Open(Vec<Hold>),
    Held(Box<Hold>),
    /// The run could cost more than its press named.
    Spent,
}

/// What comes after a call that failed.
pub(super) enum Next {
    Fail,
    Retry(DueAt),
    Held(Box<Hold>),
}

/// The hold that stops a call before it leaves, or `None` for a call that may.
pub(super) fn stopped(
    db: &Connection,
    asker: &Asker,
    provider: Provider,
    kind: Kind,
    call: &Sent,
) -> Result<Option<Box<Hold>>, StoreError> {
    let now = call.created_at;
    let mut over = holds::over(db, &call.provider, &call.model)?.into_iter();
    let hold = match asker {
        Asker::Test => over.find(|hold| is_used_up(hold, now)),
        Asker::Press => over.find(|hold| stops_a_press(hold, now)),
        Asker::Run(id) => {
            let is_let = |hold: &Hold| {
                hold.probe_id.as_ref() == Some(id) || (hold.is_due(now) && !hold.is_probed)
            };
            let held = over.find(|hold| !is_let(hold));
            let billing = Billing::of(provider, pays_extra(db, &call.provider)?);
            let is_free_to_go =
                billing != Billing::PerCall || !is_limited(ops::requested_by(db, id)?, kind);
            match held.is_some() || is_free_to_go {
                true => held,
                false => reached_limit(db, now)?,
            }
        }
    };
    Ok(hold.map(Box::new))
}

/// Keeps the row of a call that may leave, or names what stops it. `next_usd` is the most that the call can cost.
pub(super) fn enter(
    db: &Connection,
    asker: &Asker,
    provider: Provider,
    kind: Kind,
    call: &Sent,
    next_usd: Option<f64>,
) -> Result<Gate, StoreError> {
    if let Asker::Run(id) = asker
        && kind == Kind::Score
        && Billing::of(provider, pays_extra(db, &call.provider)?) == Billing::PerCall
    {
        let dearest = rows::dearest_score(db, &call.provider, &call.model)?;
        let next_usd = next_usd.map(|usd| usd.max(dearest));
        let (spent, most) = rows::spent_with(db, id, call, next_usd)?;
        if millionths(spent) > millionths(most) {
            return Ok(Gate::Spent);
        }
    }
    if let Some(hold) = stopped(db, asker, provider, kind, call)? {
        return Ok(Gate::Held(hold));
    }
    rows::sent(db, call)?;
    let tried = holds::over(db, &call.provider, &call.model)?;
    let probe = match asker {
        Asker::Test => None,
        Asker::Press => Some(&call.id),
        Asker::Run(id) => Some(id),
    };
    if let Some(probe) = probe {
        tried
            .iter()
            .try_for_each(|hold| holds::set_probe(db, &hold.id, probe))?;
    }
    Ok(Gate::Open(tried))
}

/// Whether the next call costs money although the provider sells a plan: the last call went past the end of
/// the plan, and the user allows that.
pub(super) fn pays_extra(db: &Connection, provider: &str) -> Result<bool, StoreError> {
    let went_past = matches!(
        rows::last_word(db, provider)?,
        Some((LastWord::PaidExtra(_), _))
    );
    Ok(went_past && settings::get(db)?.extra_usage_allowed)
}

/// Whether a call can only find out again that the plan is used up, and cost a part, because the plan has
/// not reset yet.
pub(super) fn is_used_up(hold: &Hold, now: i64) -> bool {
    hold.reason == Reason::ExtraUsageOff && hold.until_at.is_some_and(|resets| resets > now)
}

/// The user allows no more paid extra usage, so the work on each plan that is used up waits for its reset.
pub(crate) fn forbid_extra(db: &Connection, now: i64) -> Result<(), StoreError> {
    for connected in rows::providers(db)? {
        let last = rows::last_word(db, &connected.provider)?;
        if let Some((LastWord::PaidExtra(Some(resets_at)), _)) = last
            && resets_at > now
        {
            let hold = Put {
                provider: Some(&connected.provider),
                model: None,
                reason: Reason::ExtraUsageOff,
                detail: USED_UP,
                wait_ms: Some(resets_at.saturating_sub(now)),
            };
            holds::put(db, &hold, false, now)?;
        }
    }
    Ok(())
}

/// A press is a try, so a hold with no wait of the provider's own lets it through, unless the try can cost
/// money that the user did not allow.
fn stops_a_press(hold: &Hold, now: i64) -> bool {
    !hold.is_due(now)
        && match hold.reason {
            Reason::RateLimited | Reason::Paused | Reason::ExtraUsageOff => true,
            Reason::QuotaExceeded => hold.until_at.is_some(),
            _ => false,
        }
}

/// Whether the user, who pressed something, waits this hold out.
pub(super) fn is_short(hold: &Hold, now: i64) -> bool {
    hold.until_at
        .is_some_and(|until| until.saturating_sub(now) <= LONGEST_PRESS)
}

/// What the user pressed goes on at a limit, and so does Casey's own answer. A run that Casey queued
/// stops, because 1 turn of theirs can queue hundreds.
fn is_limited(requested_by: RequestedBy, kind: Kind) -> bool {
    match requested_by {
        RequestedBy::User => false,
        RequestedBy::Agent => kind != Kind::Chat,
        RequestedBy::Schedule | RequestedBy::App => true,
    }
}

/// The hold of the limit that the ledger has reached, opened if it is not open yet. The month comes
/// first, because it lasts longer.
fn reached_limit(db: &Connection, now: i64) -> Result<Option<Hold>, StoreError> {
    let limits = settings::get(db)?;
    for (limit, period, reason) in [
        (
            limits.spend_limit_month_usd,
            Period::Month,
            Reason::SpendLimitMonth,
        ),
        (
            limits.spend_limit_day_usd,
            Period::Day,
            Reason::SpendLimitDay,
        ),
    ] {
        let Some(limit) = limit else { continue };
        let (start, end) = usage::calendar(db, period, now)?;
        let spent = usage::total(db, start)?.spend_usd;
        if millionths(spent) < millionths(limit) {
            continue;
        }
        let hold = Put {
            provider: None,
            model: None,
            reason,
            detail: &format!("${spent:.2} of ${limit:.2}"),
            wait_ms: Some(end.saturating_sub(now)),
        };
        let id = holds::put(db, &hold, false, now)?;
        return holds::get(db, &id);
    }
    Ok(None)
}

/// A sum of many small costs can end a hair under the limit it reached.
fn millionths(dollars: f64) -> f64 {
    (dollars * 1_000_000.0).round()
}

/// The provider answered, so each hold this call tried again is over.
pub(super) fn answered(
    db: &Connection,
    tried: &[Hold],
    now: i64,
) -> Result<Vec<Moved>, StoreError> {
    let mut freed = Vec::new();
    for hold in tried {
        freed.extend(holds::clear(db, &hold.id, now)?);
    }
    Ok(freed)
}

/// Decides what a failed call leads to, after the ledger has its end.
pub(super) fn failed(
    db: &Connection,
    asker: &Asker,
    call: &Sent,
    tried: &[Hold],
    failure: &Failure,
    now: i64,
) -> Result<(Next, Vec<Moved>), StoreError> {
    let code = failure.error.code();
    let Some(sort) = Sort::of(code) else {
        let is_over = code != ErrorCode::Cancelled;
        let freed = answered(db, if is_over { tried } else { &[] }, now)?;
        return Ok((Next::Fail, freed));
    };
    let mut freed = Vec::new();
    if code == ErrorCode::ModelUnavailable {
        let of_provider: Vec<Hold> = tried
            .iter()
            .filter(|hold| hold.model.is_none())
            .cloned()
            .collect();
        freed = answered(db, &of_provider, now)?;
    }
    if let Some((reason, wait_ms)) = opens(db, call, tried, failure, &sort)? {
        let hold = Put {
            provider: Some(&call.provider),
            model: (reason == Reason::ModelUnavailable).then_some(&call.model),
            reason,
            detail: failure.error.detail(),
            wait_ms,
        };
        holds::put(db, &hold, !tried.is_empty(), now)?;
    }
    let stops = |hold: &Hold| !matches!(asker, Asker::Press) || stops_a_press(hold, now);
    let over = holds::over(db, &call.provider, &call.model)?;
    if let Some(hold) = over.into_iter().find(stops) {
        return Ok((Next::Held(Box::new(hold)), freed));
    }
    if sort.is_retried && call.attempt < MOST_ATTEMPTS {
        let due = rows::retries_at(db, &call.id, now, gap(call.attempt))?;
        return Ok((Next::Retry(due), freed));
    }
    Ok((Next::Fail, freed))
}

/// The hold that this failure opens, with how long it waits. `None` as the wait is for the user. The user can
/// allow paid extra usage while a call runs that may not use it, so that call holds nothing and goes again.
fn opens(
    db: &Connection,
    call: &Sent,
    tried: &[Hold],
    failure: &Failure,
    sort: &Sort,
) -> Result<Option<(Reason, Option<i64>)>, StoreError> {
    if sort.reason == Reason::ExtraUsageOff && settings::get(db)?.extra_usage_allowed {
        return Ok(None);
    }
    let asked = failure
        .retry_after
        .filter(|wait| *wait >= Duration::from_secs(1))
        .and_then(|wait| i64::try_from(wait.min(LONGEST_ASKED).as_millis()).ok());
    if sort.holds_at_once {
        return Ok(Some((sort.reason, asked)));
    }
    if sort.is_retried && asked.is_some() {
        return Ok(Some((sort.reason, asked)));
    }
    if let Some(last) = tried.iter().map(|hold| hold.wait_ms.unwrap_or(0)).max() {
        return Ok(Some((sort.reason, Some(longer(sort.reason, last)))));
    }
    if sort.counts {
        let last = rows::last_errors(db, &call.provider, CIRCUIT)?;
        let sorts: Vec<_> = last
            .iter()
            .filter_map(|code| Sort::named(code))
            .filter(|sort| sort.counts)
            .collect();
        if sorts.len() == usize::from(CIRCUIT) {
            let all_refused = sorts.iter().all(|sort| sort.reason == Reason::AuthFailed);
            let reason = match all_refused {
                true => Reason::AuthFailed,
                false => Reason::Paused,
            };
            return Ok(Some((reason, Some(FIRST_PAUSE))));
        }
    }
    let is_lost = sort.reason == Reason::Network && call.attempt == MOST_ATTEMPTS;
    Ok(is_lost.then_some((Reason::Network, Some(longer(Reason::Network, 0)))))
}

/// How the app treats an error that is not about the request.
struct Sort {
    reason: Reason,
    /// Every call after it fails too, until something changes at the provider.
    holds_at_once: bool,
    is_retried: bool,
    /// It counts toward the circuit.
    counts: bool,
}

impl Sort {
    fn of(code: ErrorCode) -> Option<Self> {
        let (reason, holds_at_once, is_retried, counts) = match code {
            ErrorCode::KeyLimit => (Reason::KeyLimit, true, false, false),
            ErrorCode::CreditsOut => (Reason::CreditsOut, true, false, false),
            ErrorCode::QuotaExceeded => (Reason::QuotaExceeded, true, false, false),
            ErrorCode::ExtraUsageOff => (Reason::ExtraUsageOff, true, true, false),
            ErrorCode::ModelUnavailable => (Reason::ModelUnavailable, true, false, false),
            ErrorCode::AuthFailed => (Reason::AuthFailed, false, false, true),
            ErrorCode::RateLimited => (Reason::RateLimited, false, true, false),
            ErrorCode::Network => (Reason::Network, false, true, false),
            ErrorCode::ProviderError | ErrorCode::Timeout | ErrorCode::EmptyReply => {
                (Reason::Paused, false, true, true)
            }
            _ => return None,
        };
        Some(Self {
            reason,
            holds_at_once,
            is_retried,
            counts,
        })
    }

    fn named(code: &str) -> Option<Self> {
        known("error_code", code).ok().and_then(Self::of)
    }
}

/// The wait after a wait of `last_ms` that did not help.
fn longer(reason: Reason, last_ms: i64) -> i64 {
    if reason != Reason::Network {
        return last_ms.saturating_mul(2).clamp(FIRST_PAUSE, LONGEST_PAUSE);
    }
    let steps = [15 * SECOND, 30 * SECOND, MINUTE];
    let next = steps.into_iter().find(|step| *step > last_ms);
    next.unwrap_or(5 * MINUTE)
}

/// A random part of a span that doubles, so the calls that failed together don't come back together.
fn gap(attempt: u8) -> Duration {
    let span = Duration::from_secs(2 << attempt).min(LONGEST_GAP);
    span.mul_f64(fastrand::f64())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r3_9_a_pause_doubles_up_to_1_hour_and_a_lost_network_is_tried_every_5_minutes() {
        let waits = |reason, mut last: i64| {
            let mut waits = Vec::new();
            for _ in 0..8 {
                last = longer(reason, last);
                waits.push(last / SECOND);
            }
            waits
        };
        assert_eq!(
            waits(Reason::Paused, 0),
            [60, 120, 240, 480, 960, 1920, 3600, 3600]
        );
        assert_eq!(
            waits(Reason::Network, 0),
            [15, 30, 60, 300, 300, 300, 300, 300]
        );
    }

    #[test]
    fn r3_8_a_gap_is_random_and_never_longer_than_its_step() {
        for (attempt, most) in [(1, 4), (2, 8)] {
            let gaps: Vec<_> = (0..200).map(|_| gap(attempt)).collect();
            assert!(gaps.iter().all(|gap| *gap <= Duration::from_secs(most)));
            assert!(gaps.iter().any(|gap| *gap > Duration::from_secs(most / 2)));
            assert!(gaps.iter().any(|gap| *gap < Duration::from_secs(most / 2)));
        }
    }
}
