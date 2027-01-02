use findsyoujobs_people::{Budget, Choices, Meter, Window};
use findsyoujobs_store::people::{Account, BackOff, Pause, Signal, Spend};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::LimitOn;
use crate::error::CoreError;
use crate::settings::{known, stored};

const HOUR_MS: i64 = 60 * 60 * 1_000;
const DAY_MS: i64 = 24 * HOUR_MS;
const MONTH_MS: i64 = 30 * DAY_MS;
const WINDOWS: [Window; 4] = [Window::Hour, Window::Day, Window::Week, Window::Month];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Counted {
    meter: Meter,
    window: Window,
    count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Shown {
    pub signal: Signal,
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

fn counts(
    meter: Meter,
    window: Window,
    spends: &[Spend],
    now: i64,
) -> impl Iterator<Item = &Spend> {
    let since = now - window.ms();
    spends
        .iter()
        .filter(move |spend| spend.meter == meter.name() && spend.spent_at > since)
}

pub(super) fn used(meter: Meter, window: Window, spends: &[Spend], now: i64) -> u32 {
    u32::try_from(counts(meter, window, spends, now).count()).unwrap_or(u32::MAX)
}

pub(super) fn notes_left(budgets: &[Budget], spends: &[Spend], now: i64) -> Option<(u32, u32)> {
    let mut budgets = budgets.iter();
    let of = budgets.find(|budget| budget.meter == Meter::Notes)?;
    let used = used(Meter::Notes, of.window, spends, now);
    Some((of.most, of.most.saturating_sub(used)))
}

pub(super) fn free_at(meter: Meter, budgets: &[Budget], spends: &[Spend], now: i64) -> Option<i64> {
    let of_meter = budgets.iter().filter(|budget| budget.meter == meter);
    let mut free_at = now;
    for budget in of_meter {
        let counts = counts(meter, budget.window, spends, now);
        let times: Vec<_> = counts.map(|spend| spend.spent_at).collect();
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
    let meters = match shown.signal {
        Signal::Limit => shown.meter.as_slice(),
        Signal::Restricted => &[Meter::Invites],
        Signal::Throttled => &[],
    };
    let met_before = shown.meter.and_then(|meter| stops_meter(before, meter));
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
        counted: met_before.map_or_else(|| json!(counted), |pause| pause.counted.clone()),
        wait_ms,
        started_at: now,
        until_at: (!shown.is_final).then(|| now.saturating_add(wait_ms)),
        cleared_at: None,
    }
}

pub(super) fn stops_all(pauses: &[Pause]) -> Option<&Pause> {
    let open = pauses
        .iter()
        .filter(|pause| pause.cleared_at.is_none() && pause.signal != Signal::Limit);
    open.max_by_key(|pause| pause.until_at.unwrap_or(i64::MAX))
}

pub(super) fn stops_meter(pauses: &[Pause], meter: Meter) -> Option<&Pause> {
    let of_kind = pauses
        .iter()
        .filter(|pause| pause.cleared_at.is_none() && pause.meter.as_deref() == Some(meter.name()));
    of_kind.max_by_key(|pause| pause.until_at.unwrap_or(i64::MAX))
}

pub(super) fn limits(pauses: &[Pause]) -> impl Iterator<Item = (LimitOn, &Pause)> {
    let all = LimitOn::ALL.into_iter();
    all.filter_map(|on| stops_meter(pauses, on.meter()).map(|pause| (on, pause)))
}

pub(super) fn is_over(pause: &Pause, now: i64) -> bool {
    pause.until_at.is_some_and(|until| until <= now)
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
        let of_day = |at| used(Meter::Invites, Window::Day, &invites(&[at]), NOW);
        assert_eq!([of_day(NOW - DAY_MS), of_day(NOW - DAY_MS + 1)], [0, 1]);
        assert_eq!(of_day(NOW + HOUR_MS), 1, "the clock went back");
        assert_eq!(free(&[NOW + HOUR_MS; 2]), Some(NOW + 25 * HOUR_MS));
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
    fn a_limit_that_the_read_after_it_meets_again_lowers_no_cap_again() -> Test {
        let limit = shown(Signal::Limit, None);
        let drew = invites(&[NOW - HOUR_MS; 13]);
        let first = pause(limit, &[], &drew, BackOff::Safest, NOW);
        let week = NOW + 7 * DAY_MS;
        let before = std::slice::from_ref(&first);
        let second = pause(limit, before, &[], BackOff::Safest, week);
        assert_eq!(second.until_at, Some(week + 7 * DAY_MS));
        let budgets = vec![budget(Meter::Invites, Window::Day, 13)];
        let caps = lowered(budgets, &[second, first], BackOff::Safest, week)?;
        assert_eq!(most(&caps, Window::Day), Some(10));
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
    fn a_restriction_for_good_has_no_end_and_a_limit_stops_what_met_it_alone() {
        let for_good = Shown {
            is_final: true,
            ..shown(Signal::Restricted, None)
        };
        let for_good = pause(for_good, &[], &[], BackOff::Safest, NOW);
        assert_eq!(for_good.until_at, None);
        let kinds = [Meter::Invites, Meter::Messages, Meter::Searches];
        for met in kinds {
            let limit = Shown {
                meter: Some(met),
                ..shown(Signal::Limit, None)
            };
            let limit = pause(limit, &[], &[], BackOff::Safest, NOW);
            let counted = limit.counted.as_array().into_iter().flatten();
            let counted: Vec<_> = counted.map(|one| &one["meter"]).collect();
            assert_eq!(counted, [met.name(); 4]);
            let limits = std::slice::from_ref(&limit);
            assert_eq!(stops_all(limits), None);
            for other in kinds {
                assert_eq!(stops_meter(limits, other).is_some(), other == met);
            }
            assert_eq!(stops_all(&[limit, for_good.clone()]), Some(&for_good));
        }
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
