//! P11: the dispatcher refuses to start when an irreversible action has no autonomy rule,
//! and the refusal names such an action. When Casey calls, an irreversible action whose switch is off
//! is refused, and a chat's level only narrows what the switches allow.
//!
//! The start's domain: every action table of 0 to 4 actions, each with any of the 3 reversibilities
//! and no autonomy rule.
//! Bound: 4 actions. The proof assumes `len <= MAX_ACTIONS` and `pick < 3`. Its 3rd assume,
//! `kani::assume(false)`, ends each path where `Dispatcher::start` builds the context.
//!
//! The call's domain: 1 action with any reversibility, any rule or none, and any flag for Casey, in a
//! chat at any level, with each switch on or off. It has no bound. The user's own call asks no switch,
//! so `dispatch::refusal` never sees it.
//!
//! The first proof calls the real `Dispatcher::start`. Kani can't build a `Ctx`: the event channel takes
//! a std mutex, and Kani 0.69.0 on macOS stops at `pthread_mutexattr_init`. `start` builds the
//! context only after its check passes, so the context closure asserts that the table holds no
//! unguarded action, then ends the path.
//!
//! Kani 0.69.0's compiler panics on `std::sync::mpsc`, which the store's threads use. So the proof's
//! actions have their own functions, which nothing calls, and the proof never drops a dispatcher.

use std::mem::ManuallyDrop;

use findsyoujobs_core::dispatch::{
    ActionSpec, Agent, AutonomyRule, Cost, Dispatcher, NoAutonomyRule, Reversibility, refusal,
};
use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_store::chats::Level;

const MAX_ACTIONS: usize = 4;
const NAMES: [&str; MAX_ACTIONS] = ["a.0", "a.1", "a.2", "a.3"];

fn any_reversibility() -> Reversibility {
    let pick: u8 = kani::any();
    kani::assume(pick < 3);
    match pick {
        0 => Reversibility::Read,
        1 => Reversibility::ReversibleWrite,
        _ => Reversibility::Irreversible,
    }
}

fn action(name: &'static str, reversibility: Reversibility) -> ActionSpec {
    ActionSpec {
        name,
        description: "",
        cost: Cost::Free,
        reversibility,
        autonomy: None,
        agent: Agent::AtEveryLevel,
        call: |_, _| unreachable!(),
    }
}

fn unguarded(action: &ActionSpec) -> bool {
    action.reversibility == Reversibility::Irreversible && action.autonomy.is_none()
}

#[kani::proof]
#[kani::unwind(6)]
fn p11_the_start_refuses_exactly_the_tables_with_an_unguarded_irreversible_action() {
    let table: &'static [ActionSpec; MAX_ACTIONS] = Box::leak(Box::new(
        NAMES.map(|name| action(name, any_reversibility())),
    ));
    let len: usize = kani::any();
    kani::assume(len <= MAX_ACTIONS);
    let actions: &'static [ActionSpec] = &table[..len];

    let verdict = ManuallyDrop::new(Dispatcher::start(actions, || {
        assert!(
            !actions.iter().any(unguarded),
            "P11: the start goes on only when every irreversible action has an autonomy rule"
        );
        kani::assume(false);
        unreachable!()
    }));

    let Err(NoAutonomyRule { action }) = &*verdict else {
        unreachable!()
    };
    assert!(
        actions
            .iter()
            .any(|named| named.name == *action && unguarded(named)),
        "P11: the refusal names an irreversible action with no autonomy rule"
    );
}

fn any_agent() -> Agent {
    let pick: u8 = kani::any();
    kani::assume(pick < 5);
    match pick {
        0 => Agent::AtEveryLevel,
        1 => Agent::UnlessReadOnly,
        2 => Agent::StopsBeforeSending,
        3 => Agent::Excluded("a reason"),
        _ => Agent::Withheld(ErrorCode::NoClick, "a reason"),
    }
}

fn any_level() -> Level {
    let pick: u8 = kani::any();
    kani::assume(pick < 3);
    match pick {
        0 => Level::Autopilot,
        1 => Level::NoSending,
        _ => Level::ReadOnly,
    }
}

#[kani::proof]
fn p11_casey_sends_nothing_that_a_switch_or_a_level_stops() {
    let called = ActionSpec {
        autonomy: kani::any::<bool>().then_some(AutonomyRule::ApplyOnItsOwn),
        agent: any_agent(),
        ..action("a", any_reversibility())
    };
    let (level, is_on) = (any_level(), kani::any());
    let runs = refusal(&called, level, |_| is_on).is_none();
    let sends = called.reversibility == Reversibility::Irreversible;
    assert!(
        !(runs && called.autonomy.is_some() && !is_on),
        "P11: an action whose switch is off is refused"
    );
    let stops_by_itself = called.agent == Agent::StopsBeforeSending && level == Level::NoSending;
    assert!(
        !(runs && sends && level != Level::Autopilot && !stops_by_itself),
        "P11: a chat below Autopilot sends nothing"
    );
    assert!(
        !(runs && matches!(called.agent, Agent::Excluded(_) | Agent::Withheld(..))),
        "P11: an excluded or a withheld action is refused"
    );
    assert!(
        !runs || refusal(&called, Level::Autopilot, |_| is_on).is_none(),
        "P11: a level only narrows what the switches allow"
    );
}
