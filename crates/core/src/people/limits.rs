//! How much the account may still do on the site, and when it may do more
//! (`coding-agent/specs/12-linkedin-plugin.md`, R12.5 to R12.7).

use findsyoujobs_people::{Budget, Choices, Meter, Window};
use findsyoujobs_store::people::{Account, BackOff, Pause, Signal, Spend};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::CoreError;
use crate::settings::{known, stored};

const HOUR_MS: i64 = 60 * 60 * 1_000;
const DAY_MS: i64 = 24 * HOUR_MS;
const MONTH_MS: i64 = 30 * DAY_MS;
const WINDOWS: [Window; 4] = [Window::Hour, Window::Day, Window::Week, Window::Month];

/// How much the account did in a window when the site gave a signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Counted {
    meter: Meter,
    window: Window,
    count: u32,
}

/// What the site said, with the time it named.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Shown {
    pub signal: Signal,
    /// The kind of send a limit stops.
    pub meter: Option<Meter>,
    pub for_ms: Option<u64>,
    pub is_final: bool,
}

pub(super) fn choices(account: &Account) -> Result<Choices, CoreError> {
    Ok(Choices {
        membership: known("membership", &account.membership)?,
        risk_pct: account.risk_pct,
        overrides: stored("overrides", account.overrides.clone())?,
    })
}

/// The candidate's own limits, with `most` in the place of the one of this meter and window. `None`
/// brings the estimate back.
pub(super) fn with_own(
    account: &Account,
    (meter, window): (Meter, Window),
    most: Option<u32>,
) -> Result<Value, CoreError> {
    let mut own = choices(account)?.overrides;
    own.retain(|one| (one.meter, one.window) != (meter, window));
    own.extend(most.map(|most| Budget {
        meter,
        window,
        most,
    }));
    Ok(json!(own))
}

/// How often the account did it since `now` less the window.
pub(super) fn used(meter: Meter, window: Window, spends: &[Spend], now: i64) -> u32 {
    let since = now - window.ms();
    let of = spends
        .iter()
        .filter(|spend| spend.meter == meter.name() && spend.spent_at > since);
    u32::try_from(of.count()).unwrap_or(u32::MAX)
}

/// How many invite notes the account has for the month, and how many of them are left. `None` says that
/// nothing limits them.
pub(super) fn notes_left(budgets: &[Budget], spends: &[Spend], now: i64) -> Option<(u32, u32)> {
    let mut budgets = budgets.iter();
    let of = budgets.find(|budget| budget.meter == Meter::Notes)?;
    let used = used(Meter::Notes, of.window, spends, now);
    Some((of.most, of.most.saturating_sub(used)))
}

/// When the account may do it again, or `None` when a budget of 0 forbids it.
pub(super) fn free_at(meter: Meter, budgets: &[Budget], spends: &[Spend], now: i64) -> Option<i64> {
    let of_meter = budgets.iter().filter(|budget| budget.meter == meter);
    let mut free_at = now;
    for budget in of_meter {
        let since = now - budget.window.ms();
        let times: Vec<_> = spends
            .iter()
            .filter(|spend| spend.meter == meter.name() && spend.spent_at > since)
            .map(|spend| spend.spent_at)
            .collect();
        let most = budget.most as usize;
        if most == 0 {
            return None;
        }
        if let Some(last_too_many) = times.len().checked_sub(most) {
            free_at = free_at.max(times[last_too_many] + budget.window.ms());
        }
    }
    Some(free_at)
}

/// The first of these that the account may not do now.
pub(super) fn first_spent(
    meters: &[Meter],
    budgets: &[Budget],
    spends: &[Spend],
    now: i64,
) -> Option<Meter> {
    let mut meters = meters.iter().copied();
    meters.find(|meter| free_at(*meter, budgets, spends, now) != Some(now))
}

/// The budgets after what the site showed. A cap drops to a part of the count that drew a signal, and
/// each month after the pause gives back a tenth of the budget.
pub(super) fn lowered(
    mut budgets: Vec<Budget>,
    pauses: &[Pause],
    back_off: BackOff,
    now: i64,
) -> Result<Vec<Budget>, CoreError> {
    let keeps_pct = match back_off {
        BackOff::Safest => 80,
        BackOff::Moderate => 90,
        BackOff::MostAggressive => 100,
    };
    for pause in pauses {
        let ended = pause.until_at.unwrap_or(now).min(now);
        let months = u32::try_from((now - ended) / MONTH_MS).unwrap_or(u32::MAX);
        for counted in stored::<Vec<Counted>>("counted", pause.counted.clone())? {
            let of = |budget: &&mut Budget| {
                budget.meter == counted.meter && budget.window == counted.window
            };
            let Some(budget) = budgets.iter_mut().find(of) else {
                continue;
            };
            let dropped = (counted.count * keeps_pct + 50) / 100;
            let back = budget.most.saturating_mul(months.min(10)) / 10;
            budget.most = budget.most.min(dropped.max(1) + back);
        }
    }
    Ok(budgets)
}

/// The pause that the site's signal starts, by the rule of
/// `coding-agent/docs/design/browser-and-safety.md`, section 7.8.
pub(super) fn pause(
    shown: Shown,
    before: &[Pause],
    spends: &[Spend],
    back_off: BackOff,
    now: i64,
) -> Pause {
    let named = shown.for_ms.map(|ms| i64::try_from(ms).unwrap_or(i64::MAX));
    let (usual, most, again_within) = match shown.signal {
        Signal::Throttled => (HOUR_MS, DAY_MS, DAY_MS),
        Signal::Limit => (7 * DAY_MS, 7 * DAY_MS, 0),
        Signal::Restricted => (7 * DAY_MS, 30 * DAY_MS, 30 * DAY_MS),
    };
    let same = before.iter().filter(|pause| pause.signal == shown.signal);
    let last = same.max_by_key(|pause| pause.started_at);
    let doubled = last
        .filter(|_| back_off != BackOff::MostAggressive)
        .filter(|last| {
            last.until_at
                .is_some_and(|until| now - until < again_within)
        })
        .map(|last| last.wait_ms.saturating_mul(2).min(most));
    let wait_ms = named.unwrap_or(usual).max(doubled.unwrap_or(0));
    let meters: &[Meter] = match (shown.signal, shown.meter) {
        (Signal::Limit, Some(Meter::Messages)) => &[Meter::Messages],
        (Signal::Limit | Signal::Restricted, _) => &[Meter::Invites],
        (Signal::Throttled, _) => &[],
    };
    let mut counted = Vec::new();
    for meter in meters {
        for window in WINDOWS {
            let count = used(*meter, window, spends, now);
            counted.push(Counted {
                meter: *meter,
                window,
                count,
            });
        }
    }
    Pause {
        signal: shown.signal,
        meter: shown.meter.map(|meter| meter.name().to_owned()),
        counted: json!(counted),
        wait_ms,
        started_at: now,
        until_at: (!shown.is_final).then(|| now.saturating_add(wait_ms)),
        cleared_at: None,
    }
}

/// The pause that stops everything now, and the one that lasts longest of those.
pub(super) fn stops_all(pauses: &[Pause]) -> Option<&Pause> {
    let open = pauses
        .iter()
        .filter(|pause| pause.cleared_at.is_none() && pause.signal != Signal::Limit);
    open.max_by_key(|pause| pause.until_at.unwrap_or(i64::MAX))
}

/// The pause that stops this kind of send.
pub(super) fn stops_send(pauses: &[Pause], meter: Meter) -> Option<&Pause> {
    let of_kind = pauses
        .iter()
        .filter(|pause| pause.cleared_at.is_none() && pause.meter.as_deref() == Some(meter.name()));
    of_kind.max_by_key(|pause| pause.until_at.unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use findsyoujobs_people::Membership;

    use super::*;

    type Test = Result<(), CoreError>;

    const NOW: i64 = 1_000 * DAY_MS;

    fn budget(meter: Meter, window: Window, most: u32) -> Budget {
        Budget {
            meter,
            window,
            most,
        }
    }

    fn invites(times: &[i64]) -> Vec<Spend> {
        let spend = |at: &i64| Spend {
            meter: "invites".to_owned(),
            spent_at: *at,
        };
        times.iter().map(spend).collect()
    }

    fn shown(signal: Signal, for_ms: Option<u64>) -> Shown {
        Shown {
            signal,
            meter: (signal == Signal::Limit).then_some(Meter::Invites),
            for_ms,
            is_final: false,
        }
    }

    fn most(budgets: &[Budget], window: Window) -> Option<u32> {
        let mut of = budgets.iter().filter(|budget| budget.window == window);
        of.next().map(|budget| budget.most)
    }

    #[test]
    fn the_account_may_do_more_when_the_oldest_leaves_the_window() {
        let budgets = [
            budget(Meter::Invites, Window::Day, 2),
            budget(Meter::Invites, Window::Week, 3),
        ];
        let free = |times: &[i64]| free_at(Meter::Invites, &budgets, &invites(times), NOW);
        assert_eq!(free(&[]), Some(NOW));
        assert_eq!(free(&[NOW - HOUR_MS]), Some(NOW));
        let today = [NOW - 3 * HOUR_MS, NOW - HOUR_MS];
        assert_eq!(free(&today), Some(NOW + 21 * HOUR_MS));
        let week = [NOW - 5 * DAY_MS, NOW - 4 * DAY_MS, NOW - 3 * DAY_MS];
        assert_eq!(free(&week), Some(NOW + 2 * DAY_MS));
        assert_eq!(free(&[NOW - DAY_MS, NOW - DAY_MS]), Some(NOW));
        assert_eq!(free_at(Meter::Messages, &budgets, &[], NOW), Some(NOW));
        let none = [budget(Meter::Invites, Window::Day, 0)];
        assert_eq!(free_at(Meter::Invites, &none, &[], NOW), None);
    }

    #[test]
    fn a_cap_drops_to_80_percent_of_the_count_that_drew_the_signal_and_climbs_back() -> Test {
        let budgets = vec![
            budget(Meter::Invites, Window::Day, 13),
            budget(Meter::Invites, Window::Week, 50),
        ];
        let spends = invites(&[NOW - HOUR_MS; 13]);
        let pause = pause(
            shown(Signal::Limit, None),
            &[],
            &spends,
            BackOff::Safest,
            NOW,
        );
        let until = NOW + 7 * DAY_MS;
        assert_eq!(pause.until_at, Some(until));
        let pauses = [pause];
        let at = |back_off, now| lowered(budgets.clone(), &pauses, back_off, now);
        let safest = at(BackOff::Safest, until)?;
        assert_eq!(most(&safest, Window::Day), Some(10));
        assert_eq!(most(&safest, Window::Week), Some(10));
        assert_eq!(most(&at(BackOff::Moderate, until)?, Window::Day), Some(12));
        let aggressive = at(BackOff::MostAggressive, until)?;
        assert_eq!(most(&aggressive, Window::Day), Some(13));
        let later = at(BackOff::Safest, until + 2 * MONTH_MS)?;
        assert_eq!(most(&later, Window::Week), Some(20));
        assert_eq!(most(&later, Window::Day), Some(12));
        Ok(())
    }

    #[test]
    fn a_throttle_pauses_for_1_hour_and_doubles_up_to_24() {
        let mut pauses: Vec<Pause> = Vec::new();
        let mut now = NOW;
        for hours in [1, 2, 4, 8, 16, 24, 24] {
            let signal = shown(Signal::Throttled, None);
            let next = pause(signal, &pauses, &[], BackOff::Safest, now);
            assert_eq!(next.wait_ms, hours * HOUR_MS);
            now += next.wait_ms;
            pauses.push(next);
        }
        let later = now + DAY_MS;
        let signal = shown(Signal::Throttled, None);
        assert_eq!(
            pause(signal, &pauses, &[], BackOff::Safest, later).wait_ms,
            HOUR_MS
        );
        let bold = pause(signal, &pauses, &[], BackOff::MostAggressive, now);
        assert_eq!(bold.wait_ms, HOUR_MS);
    }

    #[test]
    fn a_restriction_that_comes_back_within_30_days_pauses_twice_as_long() {
        let signal = shown(Signal::Restricted, None);
        let first = pause(signal, &[], &[], BackOff::Safest, NOW);
        assert_eq!(first.wait_ms, 7 * DAY_MS);
        let again = NOW + 10 * DAY_MS;
        let second = pause(
            signal,
            std::slice::from_ref(&first),
            &[],
            BackOff::Safest,
            again,
        );
        assert_eq!(second.wait_ms, 14 * DAY_MS);
        let third_at = again + 15 * DAY_MS;
        let third = pause(signal, &[first, second], &[], BackOff::Safest, third_at);
        assert_eq!(third.wait_ms, 28 * DAY_MS);
        let named = shown(Signal::Restricted, Some(40 * DAY_MS.unsigned_abs()));
        let fourth = pause(
            named,
            &[third],
            &[],
            BackOff::Safest,
            third_at + 29 * DAY_MS,
        );
        assert_eq!(fourth.wait_ms, 40 * DAY_MS);
    }

    #[test]
    fn a_restriction_for_good_has_no_end_and_a_limit_stops_1_kind_of_send() {
        let for_good = Shown {
            is_final: true,
            ..shown(Signal::Restricted, None)
        };
        let for_good = pause(for_good, &[], &[], BackOff::Safest, NOW);
        assert_eq!(for_good.until_at, None);
        let limit = pause(shown(Signal::Limit, None), &[], &[], BackOff::Safest, NOW);
        assert_eq!(stops_all(std::slice::from_ref(&limit)), None);
        assert!(stops_send(std::slice::from_ref(&limit), Meter::Messages).is_none());
        let both = [limit, for_good.clone()];
        assert_eq!(stops_all(&both), Some(&for_good));
        assert!(stops_send(&both, Meter::Invites).is_some());
    }

    #[test]
    fn the_candidates_choices_come_out_of_the_account() -> Test {
        let account = Account {
            state: findsyoujobs_store::people::AccountState::Connected,
            state_since: 0,
            name: String::new(),
            checked_at: None,
            read_at: None,
            next_send_at: 0,
            membership: "sales_navigator".to_owned(),
            risk_pct: 60,
            overrides: json!([{ "meter": "invites", "window": "day", "most": 5 }]),
            back_off: BackOff::Safest,
            asks_first: true,
            note_asks: true,
            people_per_job: 2,
            wait_days: 2,
        };
        let choices = choices(&account)?;
        assert_eq!(choices.membership, Membership::SalesNavigator);
        assert_eq!(choices.overrides, [budget(Meter::Invites, Window::Day, 5)]);
        Ok(())
    }
}
