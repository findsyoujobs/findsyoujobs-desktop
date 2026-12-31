use findsyoujobs_people::{Budget, Choices, Membership, Meter, Window};

/// The estimated limits, from `coding-agent/specs/12-linkedin-plugin.md`, R12.5.
fn limits(membership: Membership) -> Vec<Budget> {
    let budget = |meter, window, most| Budget {
        meter,
        window,
        most,
    };
    let (day, week, profiles, searches) = match membership {
        Membership::Free => (17, 83, 42, 250),
        Membership::Premium => (25, 125, 83, 500),
        Membership::SalesNavigator => (33, 160, 125, 800),
        Membership::RecruiterLite => (42, 200, 165, 1_000),
    };
    let mut limits = vec![
        budget(Meter::Invites, Window::Day, 13),
        budget(Meter::Invites, Window::Week, 50),
        budget(Meter::Messages, Window::Day, day),
        budget(Meter::Messages, Window::Week, week),
        budget(Meter::Profiles, Window::Day, profiles),
        budget(Meter::Searches, Window::Month, searches),
        budget(Meter::JobPages, Window::Hour, 7),
    ];
    if membership == Membership::Free {
        limits.push(budget(Meter::Notes, Window::Month, 3));
    }
    limits
}

/// The most the account may do, by the candidate's choices.
pub(crate) fn budgets(choices: &Choices) -> Vec<Budget> {
    let risk = u32::from(choices.risk_pct.clamp(10, 100));
    let mut budgets = limits(choices.membership);
    for budget in &mut budgets {
        let own = choices
            .overrides
            .iter()
            .find(|own| own.meter == budget.meter && own.window == budget.window);
        budget.most = own.map_or((budget.most * risk / 100).max(1), |own| own.most);
    }
    budgets
}

#[cfg(test)]
mod tests {
    use super::*;

    fn most(choices: &Choices, meter: Meter, window: Window) -> Option<u32> {
        let mut budgets = budgets(choices).into_iter();
        budgets
            .find(|budget| budget.meter == meter && budget.window == window)
            .map(|budget| budget.most)
    }

    fn free(risk_pct: u8) -> Choices {
        Choices {
            membership: Membership::Free,
            risk_pct,
            overrides: Vec::new(),
        }
    }

    #[test]
    fn a_free_account_at_full_risk_has_the_limits_of_the_spec() {
        let expected = [
            (Meter::Invites, Window::Day, 13),
            (Meter::Invites, Window::Week, 50),
            (Meter::Messages, Window::Day, 17),
            (Meter::Messages, Window::Week, 83),
            (Meter::Notes, Window::Month, 3),
            (Meter::Profiles, Window::Day, 42),
            (Meter::Searches, Window::Month, 250),
            (Meter::JobPages, Window::Hour, 7),
        ];
        for (meter, window, limit) in expected {
            assert_eq!(most(&free(100), meter, window), Some(limit), "{meter:?}");
        }
        assert_eq!(budgets(&free(100)).len(), expected.len());
    }

    #[test]
    fn a_paid_account_has_no_limit_on_notes() {
        for membership in [
            Membership::Premium,
            Membership::SalesNavigator,
            Membership::RecruiterLite,
        ] {
            let choices = Choices {
                membership,
                ..free(100)
            };
            assert_eq!(most(&choices, Meter::Notes, Window::Month), None);
            assert_eq!(most(&choices, Meter::Invites, Window::Day), Some(13));
        }
    }

    #[test]
    fn less_risk_scales_each_limit_down_and_leaves_at_least_1() {
        assert_eq!(most(&free(60), Meter::Invites, Window::Week), Some(30));
        assert_eq!(most(&free(10), Meter::Notes, Window::Month), Some(1));
        assert_eq!(budgets(&free(0)), budgets(&free(10)));
    }

    #[test]
    fn a_number_of_the_candidates_own_takes_the_place_of_the_limit() {
        let own = Budget {
            meter: Meter::Invites,
            window: Window::Day,
            most: 0,
        };
        let choices = Choices {
            overrides: vec![own],
            ..free(60)
        };
        assert_eq!(most(&choices, Meter::Invites, Window::Day), Some(0));
        assert_eq!(most(&choices, Meter::Invites, Window::Week), Some(30));
    }
}
