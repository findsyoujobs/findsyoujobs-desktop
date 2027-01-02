use findsyoujobs_store::apply::{Status, Step as Did, StepKind as DidKind};
use findsyoujobs_store::new_id;

use super::*;

fn run(status: Status) -> Run {
    let is_over = !matches!(status, Status::Filling | Status::Submitting);
    Run {
        id: new_id(),
        application_id: "kelpie".to_owned(),
        operation_id: "an-operation".to_owned(),
        document_id: None,
        status,
        code: None,
        detail: String::new(),
        source_url: String::new(),
        final_url: String::new(),
        evidence_from: None,
        evidence: String::new(),
        clicks: 0,
        screenshots: 0,
        sends: true,
        started_at: 1,
        submitted_at: None,
        ended_at: is_over.then_some(99),
    }
}

/// Each thing that a run did, 1 after the other from the time 2 on. A page has its number.
fn did(kinds: &[(DidKind, u32)]) -> Vec<Did> {
    let times = 2..;
    let did = times.zip(kinds).map(|(at, (kind, page))| Did {
        kind: *kind,
        page: (*page > 0).then_some(*page),
        at,
    });
    did.collect()
}

fn answer(page: u32, label: &str, state: AnswerState) -> Answer {
    Answer {
        page,
        position: 0,
        section: String::new(),
        label: label.to_owned(),
        required: true,
        source: Source::Applicant,
        answer: "Asha".to_owned(),
        state,
        filled_at: (state == AnswerState::Filled).then_some(3),
    }
}

fn field(label: &str, state: FieldState) -> StepField {
    StepField {
        section: String::new(),
        label: label.to_owned(),
        answer: String::new(),
        source: None,
        state,
        filled_at: None,
    }
}

fn page(page: u32, then: Then) -> Ahead {
    Ahead {
        page,
        fields: vec![
            field("Email", FieldState::Filled),
            field("Phone", FieldState::Typing),
            field("Why us?", FieldState::Writing),
            field("Notice", FieldState::Planned),
        ],
        then,
    }
}

type Row = (StepKind, RunStepState);

fn rows(steps: &[RunStep]) -> Vec<Row> {
    steps.iter().map(|step| (step.kind, step.state)).collect()
}

fn listed(
    status: Status,
    kinds: &[(DidKind, u32)],
    ahead: Option<&Ahead>,
    stops: bool,
) -> Vec<RunStep> {
    list(&run(status), &did(kinds), &[], ahead.cloned(), stops)
}

const OPENED: (DidKind, u32) = (DidKind::Opened, 0);
const PAGE_1: (DidKind, u32) = (DidKind::Page, 1);

#[test]
fn a_run_that_opens_its_form_knows_no_page_yet_and_ends_at_submit() {
    let steps = listed(Status::Filling, &[], None, false);
    assert_eq!(
        rows(&steps),
        [
            (StepKind::Opening, RunStepState::Now),
            (StepKind::NextPage, RunStepState::Planned),
            (StepKind::Submit, RunStepState::Planned),
        ]
    );
    assert_eq!(steps[0].at, Some(1), "it began as the run did");
}

#[test]
fn the_last_planned_step_is_submit_and_the_page_says_what_comes_before_it() {
    let planned = RunStepState::Planned;
    for (then, rest) in [
        (Then::Unknown, vec![(StepKind::NextPageOrSubmit, planned)]),
        (
            Then::NextPage,
            vec![(StepKind::NextPage, planned), (StepKind::Submit, planned)],
        ),
        (Then::Submit, vec![(StepKind::Submit, planned)]),
    ] {
        let steps = listed(
            Status::Filling,
            &[OPENED, PAGE_1],
            Some(&page(1, then)),
            false,
        );
        let mut wanted = vec![
            (StepKind::Opened, RunStepState::Done),
            (StepKind::Page, RunStepState::Now),
        ];
        wanted.extend(rest);
        assert_eq!(rows(&steps), wanted, "{then:?}");
        assert!(steps.iter().skip(2).all(|step| step.at.is_none()));
    }
}

#[test]
fn a_run_that_sends_nothing_stops_before_submit_and_says_so() {
    let ahead = page(1, Then::Submit);
    let only_fills = Run {
        sends: false,
        ..run(Status::Filling)
    };
    for (run, stops) in [(run(Status::Filling), true), (only_fills, false)] {
        let steps = list(
            &run,
            &did(&[OPENED, PAGE_1]),
            &[],
            Some(ahead.clone()),
            stops,
        );
        let last = rows(&steps).pop();
        assert_eq!(
            last,
            Some((StepKind::StopBeforeSubmit, RunStepState::Planned))
        );
    }
    let steps = listed(
        Status::Filling,
        &[OPENED, PAGE_1],
        Some(&page(1, Then::Unknown)),
        true,
    );
    let last = rows(&steps).pop();
    assert_eq!(
        last,
        Some((StepKind::NextPageOrStop, RunStepState::Planned))
    );
}

#[test]
fn the_page_on_the_screen_comes_from_the_run_and_the_pages_before_it_from_the_record() {
    let kinds = [OPENED, PAGE_1, (DidKind::Page, 2)];
    let answers = vec![
        answer(1, "First name", AnswerState::Filled),
        answer(1, "Fax", AnswerState::Empty),
        answer(2, "Email", AnswerState::Planned),
    ];
    let live = Some(page(2, Then::Submit));
    let steps = list(&run(Status::Filling), &did(&kinds), &answers, live, false);
    assert_eq!((steps[1].page, steps[2].page), (Some(1), Some(2)));
    assert_eq!(
        (steps[1].state, steps[2].state),
        (RunStepState::Done, RunStepState::Now)
    );
    let states = |step: &RunStep| {
        let fields = step.fields.iter();
        fields
            .map(|one| (one.label.clone(), one.state))
            .collect::<Vec<_>>()
    };
    let first = [
        ("First name", FieldState::Filled),
        ("Fax", FieldState::Empty),
    ];
    assert_eq!(
        states(&steps[1]),
        first.map(|(label, state)| (label.to_owned(), state))
    );
    assert_eq!(steps[1].fields[0].filled_at, Some(3));
    assert_eq!(steps[1].fields[0].source, Some(Source::Applicant));
    assert_eq!(steps[2].fields.len(), 4);
    assert_eq!(steps[2].fields[1].state, FieldState::Typing);
}

#[test]
fn a_run_that_waits_marks_what_it_waits_for() {
    for kind in [DidKind::Taken, DidKind::Puzzle] {
        let kinds = [OPENED, PAGE_1, (kind, 0)];
        let steps = listed(Status::Filling, &kinds, Some(&page(1, Then::Submit)), false);
        assert_eq!(steps[1].state, RunStepState::Waiting, "{kind:?}");
        assert_eq!(steps[2].state, RunStepState::Waiting, "{kind:?}");
        assert_eq!(rows(&steps)[3], (StepKind::Submit, RunStepState::Planned));
    }
}

#[test]
fn a_mailed_code_comes_before_a_second_press_on_submit() {
    let asked = [
        OPENED,
        PAGE_1,
        (DidKind::Pressed, 0),
        (DidKind::CodeAsked, 0),
    ];
    let steps = listed(Status::Filling, &asked, Some(&page(1, Then::Submit)), false);
    assert_eq!(
        rows(&steps)[1..],
        [
            (StepKind::Page, RunStepState::Done),
            (StepKind::Pressed, RunStepState::Done),
            (StepKind::CodeAsked, RunStepState::Waiting),
            (StepKind::Submit, RunStepState::Planned),
        ]
    );
}

#[test]
fn a_puzzle_after_the_press_plans_no_second_press() {
    let puzzle = [OPENED, PAGE_1, (DidKind::Pressed, 0), (DidKind::Puzzle, 0)];
    let solved = [
        &puzzle[..],
        &[(DidKind::Taken, 0), (DidKind::HandedBack, 0)],
    ]
    .concat();
    for kinds in [&puzzle[..], &solved] {
        let steps = listed(
            Status::Submitting,
            kinds,
            Some(&page(1, Then::Submit)),
            false,
        );
        assert_eq!(steps.len(), kinds.len(), "the form may be out");
        assert_eq!(steps[1].state, RunStepState::Done);
    }
}

#[test]
fn a_form_that_comes_back_after_the_press_is_read_as_the_press_goes_on() {
    let kinds = [
        OPENED,
        PAGE_1,
        (DidKind::Pressed, 0),
        (DidKind::Puzzle, 0),
        (DidKind::Taken, 0),
        (DidKind::HandedBack, 0),
    ];
    let ahead = page(1, Then::Submit);
    let steps = listed(Status::Submitting, &kinds, Some(&ahead), false);
    let now = steps.iter().filter(|step| step.state != RunStepState::Done);
    let now: Vec<_> = now.map(|step| (step.kind, step.state)).collect();
    assert_eq!(now, [(StepKind::Pressed, RunStepState::Now)]);
}

#[test]
fn a_page_that_the_app_turns_keeps_its_plan_while_the_form_may_be_out() {
    let turning = Run {
        submitted_at: Some(4),
        ..run(Status::Submitting)
    };
    let ahead = Some(page(1, Then::NextPage));
    let steps = list(&turning, &did(&[OPENED, PAGE_1]), &[], ahead, false);
    assert_eq!(
        rows(&steps)[1..],
        [
            (StepKind::Page, RunStepState::Now),
            (StepKind::NextPage, RunStepState::Planned),
            (StepKind::Submit, RunStepState::Planned),
        ]
    );
}

#[test]
fn a_run_that_let_its_page_go_plans_nothing_more() {
    let steps = listed(Status::Filling, &[OPENED, PAGE_1], None, false);
    assert_eq!(
        rows(&steps),
        [
            (StepKind::Opened, RunStepState::Done),
            (StepKind::Page, RunStepState::Now),
        ]
    );
}

#[test]
fn a_page_that_was_handed_back_goes_on_above_the_hand_back() {
    let kinds = [
        OPENED,
        PAGE_1,
        (DidKind::Taken, 0),
        (DidKind::HandedBack, 0),
    ];
    let steps = listed(Status::Filling, &kinds, Some(&page(1, Then::Submit)), false);
    assert_eq!(steps[1].state, RunStepState::Now);
    assert_eq!(
        (steps[2].state, steps[3].state),
        (RunStepState::Done, RunStepState::Done)
    );
}

#[test]
fn past_the_press_nothing_is_planned_until_the_form_wants_more() {
    let pressed = [OPENED, PAGE_1, (DidKind::Pressed, 0)];
    let ahead = page(1, Then::Submit);
    let steps = listed(Status::Submitting, &pressed, Some(&ahead), false);
    assert_eq!(
        rows(&steps)[1..],
        [
            (StepKind::Page, RunStepState::Done),
            (StepKind::Pressed, RunStepState::Now)
        ]
    );

    let refused = [&pressed[..], &[(DidKind::Refused, 0)]].concat();
    let steps = listed(Status::Filling, &refused, Some(&ahead), false);
    assert_eq!(
        rows(&steps)[1..],
        [
            (StepKind::Page, RunStepState::Now),
            (StepKind::Pressed, RunStepState::Done),
            (StepKind::Refused, RunStepState::Done),
            (StepKind::Submit, RunStepState::Planned),
        ]
    );
}

#[test]
fn a_page_that_the_candidate_has_plans_the_press_until_they_press_themselves() {
    let taken = [OPENED, PAGE_1, (DidKind::Taken, 0)];
    for (submitted_at, status, planned) in [
        (None, Status::Filling, &[StepKind::Submit][..]),
        (Some(9), Status::Submitting, &[]),
        (Some(9), Status::Filling, &[]),
    ] {
        let run = Run {
            submitted_at,
            ..run(status)
        };
        let live = Some(page(1, Then::Submit));
        let steps = list(&run, &did(&taken), &[], live, false);
        let waits = [StepKind::Page, StepKind::Taken].map(|kind| (kind, RunStepState::Waiting));
        let planned = planned.iter().map(|&kind| (kind, RunStepState::Planned));
        let wanted: Vec<_> = waits.into_iter().chain(planned).collect();
        assert_eq!(rows(&steps)[1..], wanted);
    }
}

/// The list points at the press, also if it was the candidate's, or if "Continue" or the last character of a
/// mailed code may have sent the form.
#[test]
fn a_form_that_may_be_out_is_at_the_press_and_plans_no_other() {
    let back = [(DidKind::Taken, 0), (DidKind::HandedBack, 0)];
    let refused = [(DidKind::Pressed, 0), (DidKind::Refused, 0)];
    let by_hand = [&[OPENED, PAGE_1][..], &back].concat();
    let after_a_refusal = [&[OPENED, PAGE_1][..], &refused, &back].concat();
    let at_continue = [&by_hand[..], &[(DidKind::Page, 2)]].concat();
    let by_app = [&[OPENED, PAGE_1, (DidKind::Pressed, 0)][..], &back].concat();
    let code = [
        (DidKind::Pressed, 0),
        (DidKind::CodeAsked, 0),
        (DidKind::CodeTyped, 0),
    ];
    let code = [&[OPENED, PAGE_1][..], &code].concat();
    for (kinds, press) in [
        (by_hand, StepKind::HandedBack),
        (after_a_refusal, StepKind::HandedBack),
        (at_continue, StepKind::Page),
        (by_app, StepKind::Pressed),
        (code, StepKind::CodeTyped),
    ] {
        for (status, state) in [
            (Status::Submitting, RunStepState::Now),
            (Status::Filling, RunStepState::Waiting),
            (Status::Unconfirmed, RunStepState::Waiting),
        ] {
            let pressed = Run {
                submitted_at: Some(9),
                ..run(status)
            };
            let ahead = Some(page(2, Then::Submit));
            let steps = list(&pressed, &did(&kinds), &[], ahead, false);
            assert_eq!(steps.len(), kinds.len(), "{kinds:?} plans nothing");
            let open = steps.iter().filter(|step| step.state != RunStepState::Done);
            let open: Vec<_> = open.map(|step| (step.kind, step.state)).collect();
            assert_eq!(open, [(press, state)], "{kinds:?}");
        }
    }
}

#[test]
fn a_form_that_no_press_of_the_app_sent_still_says_that_it_went_out() {
    let pressed = [OPENED, PAGE_1, (DidKind::Pressed, 0)];
    let after = |kinds: &[DidKind]| {
        let kinds: Vec<_> = kinds.iter().map(|&kind| (kind, 0)).collect();
        [&pressed[..], &kinds].concat()
    };
    let back = [
        OPENED,
        PAGE_1,
        (DidKind::Taken, 0),
        (DidKind::HandedBack, 0),
    ];
    let again = [DidKind::Refused, DidKind::Taken, DidKind::HandedBack];
    let solved = [DidKind::Puzzle, DidKind::Taken, DidKind::HandedBack];
    for (kinds, is_by_app) in [
        (back.to_vec(), false),
        (pressed[..2].to_vec(), false),
        (after(&again), false),
        (after(&[DidKind::CodeAsked, DidKind::CodeTyped]), false),
        (after(&[]), true),
        (after(&solved), true),
    ] {
        for (status, has_it) in [
            (Status::Submitted, true),
            (Status::AlreadyApplied, true),
            (Status::Unconfirmed, false),
        ] {
            let run = Run {
                submitted_at: Some(9),
                ..run(status)
            };
            let steps = list(&run, &did(&kinds), &[], None, false);
            let sent = steps[kinds.len()..].iter();
            let sent: Vec<_> = sent.map(|one| (one.kind, one.state, one.at)).collect();
            let wanted = (StepKind::Sent, RunStepState::Done, Some(9));
            let wanted = (has_it && !is_by_app).then_some(wanted);
            assert_eq!(sent, Vec::from_iter(wanted), "{status}: {kinds:?}");
        }
    }
}

#[test]
fn a_run_that_ended_says_how_it_left_the_step_that_it_was_at() {
    let pressed = [OPENED, PAGE_1, (DidKind::Page, 2), (DidKind::Pressed, 0)];
    let asked = [&pressed[..], &[(DidKind::CodeAsked, 0)]].concat();
    let solves = [OPENED, PAGE_1, (DidKind::Puzzle, 0)];
    for (status, left) in [
        (Status::Submitted, RunStepState::Done),
        (Status::AlreadyApplied, RunStepState::Done),
        (Status::Cancelled, RunStepState::Stopped),
        (Status::Interrupted, RunStepState::Stopped),
        (Status::WaitingForUser, RunStepState::Waiting),
        (Status::Unconfirmed, RunStepState::Waiting),
        (Status::Failed, RunStepState::Failed),
        (Status::Blocked, RunStepState::Failed),
        (Status::NotSubmitted, RunStepState::Failed),
    ] {
        for (kinds, its_own) in [
            (&[][..], &[StepKind::Opening][..]),
            (&pressed[..3], &[StepKind::Page]),
            (&pressed, &[StepKind::Pressed]),
            (&asked, &[StepKind::CodeAsked]),
            (&solves, &[StepKind::Page, StepKind::Puzzle]),
        ] {
            let late = page(2, Then::Submit);
            let steps = listed(status, kinds, Some(&late), false);
            assert_eq!(steps.len(), kinds.len().max(1), "{status} plans nothing");
            let (before, last) = steps.split_at(steps.len() - its_own.len());
            assert!(
                before.iter().all(|step| step.state == RunStepState::Done),
                "{status}"
            );
            let wanted: Vec<_> = its_own.iter().map(|kind| (*kind, left)).collect();
            assert_eq!(rows(last), wanted, "{status}");
        }
    }
}

#[test]
fn a_run_that_was_to_send_nothing_did_all_that_it_was_to_do() {
    for (status, code) in [
        (Status::Cancelled, ErrorCode::NoSending),
        (Status::Failed, ErrorCode::StoppedBeforeSubmit),
    ] {
        let over = Run {
            code: Some(code.to_string()),
            ..run(status)
        };
        let steps = list(&over, &did(&[OPENED, PAGE_1]), &[], None, true);
        let done = [StepKind::Opened, StepKind::Page].map(|kind| (kind, RunStepState::Done));
        assert_eq!(rows(&steps), done, "{code}");
    }
}

#[test]
fn a_form_that_is_open_is_at_page_1_before_the_app_read_it() {
    let given_back = [OPENED, (DidKind::Taken, 0), (DidKind::HandedBack, 0)];
    for kinds in [&[OPENED][..], &given_back] {
        for (status, state) in [
            (Status::Filling, RunStepState::Now),
            (Status::Cancelled, RunStepState::Stopped),
            (Status::Blocked, RunStepState::Failed),
        ] {
            let steps = listed(status, kinds, None, false);
            let (before, own) = steps.split_at(kinds.len());
            assert!(before.iter().all(|step| step.state == RunStepState::Done));
            let mut wanted = vec![(StepKind::Page, state)];
            if state == RunStepState::Now {
                wanted.push((StepKind::NextPageOrSubmit, RunStepState::Planned));
            }
            assert_eq!(rows(own), wanted, "{status}");
            assert_eq!(
                (own[0].page, own[0].at),
                (Some(1), before[kinds.len() - 1].at)
            );
        }
    }
    for (kinds, status) in [
        (&given_back[..2], Status::Filling),
        (&given_back[..1], Status::AlreadyApplied),
    ] {
        let steps = listed(status, kinds, None, false);
        assert!(steps.iter().all(|step| step.kind != StepKind::Page));
    }
}

#[test]
fn the_record_keeps_each_field_that_the_run_saw_and_no_source_for_one_that_it_had_not_decided() {
    let undecided = Answer {
        source: Source::LeftEmpty,
        answer: String::new(),
        ..answer(1, "Why us?", AnswerState::Planned)
    };
    let answers = [
        answer(1, "Email", AnswerState::Filled),
        answer(1, "Phone", AnswerState::Planned),
        answer(1, "Notice", AnswerState::Failed),
        undecided,
    ];
    let kinds = did(&[OPENED, PAGE_1]);
    let steps = list(&run(Status::WaitingForUser), &kinds, &answers, None, false);
    let fields = steps[1].fields.iter();
    let held: Vec<_> = fields.map(|one| (one.state, one.source)).collect();
    let source = Some(Source::Applicant);
    assert_eq!(
        held,
        [
            (FieldState::Filled, source),
            (FieldState::Planned, source),
            (FieldState::Failed, source),
            (FieldState::Planned, None),
        ]
    );
}
