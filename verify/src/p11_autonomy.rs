//! P11: the dispatcher refuses to start when an irreversible action has no autonomy rule,
//! and the refusal names such an action.
//!
//! Domain: every action table of 0 to 4 actions, each with any of the 3 reversibilities and no
//! autonomy rule, the only value `AutonomyRule` has until step 11 adds the first switch.
//! Bound: 4 actions. The proof assumes `len <= MAX_ACTIONS` and `pick < 3`. Its 3rd assume,
//! `kani::assume(false)`, ends each path where `Dispatcher::start` builds the context.
//!
//! The proof calls the real `Dispatcher::start`. Kani can't build a `Ctx`: the event channel takes
//! a std mutex, and Kani 0.69.0 on macOS stops at `pthread_mutexattr_init`. `start` builds the
//! context only after its check passes, so the context closure asserts that the table holds no
//! unguarded action, then ends the path.
//!
//! Kani 0.69.0's compiler panics on `std::sync::mpsc`, which the store's threads use. So the proof's
//! actions have their own functions, which nothing calls, and the proof never drops a dispatcher.
//!
//! The per-call half of P11 needs the autopilot switches, which step 11 brings with the gate.

use std::mem::ManuallyDrop;

use findsyoujobs_core::dispatch::{ActionSpec, Cost, Dispatcher, NoAutonomyRule, Reversibility};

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
