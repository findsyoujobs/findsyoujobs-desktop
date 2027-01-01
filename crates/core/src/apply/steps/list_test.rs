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
    let live = ahead.map(|ahead| (ahead.clone(), false));
    list(&run(status), did(kinds), Vec::new(), live, stops)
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
    let ahead = (page(1, Then::Submit), false);
    let only_fills = Run {
        sends: false,
        ..run(Status::Filling)
    };
    for (run, stops) in [(run(Status::Filling), true), (only_fills, false)] {
        let steps = list(
            &run,
            did(&[OPENED, PAGE_1]),
            Vec::new(),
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
    let live = Some((page(2, Then::Submit), false));
    let steps = list(&run(Status::Filling), did(&kinds), answers, live, false);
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
fn a_run_that_waits_marks_what_it_waits_for_and_types_nothing() {
    for kind in [DidKind::Taken, DidKind::Puzzle] {
        let kinds = [OPENED, PAGE_1, (kind, 0)];
        let live = Some((page(1, Then::Submit), true));
        let steps = list(&run(Status::Filling), did(&kinds), Vec::new(), live, false);
        assert_eq!(steps[1].state, RunStepState::Waiting, "{kind:?}");
        assert_eq!(steps[2].state, RunStepState::Waiting, "{kind:?}");
        assert_eq!(rows(&steps)[3], (StepKind::Submit, RunStepState::Planned));
        let typing = [FieldState::Typing, FieldState::Writing];
        let fields = &steps[1].fields;
        assert!(
            fields.iter().all(|one| !typing.contains(&one.state)),
            "{kind:?}"
        );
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
fn a_run_that_ended_plans_nothing_and_shows_what_the_record_holds() {
    for status in [
        Status::Submitted,
        Status::Cancelled,
        Status::Failed,
        Status::Interrupted,
    ] {
        let answers = vec![
            answer(1, "Email", AnswerState::Filled),
            answer(1, "Phone", AnswerState::Planned),
            answer(1, "Notice", AnswerState::Failed),
        ];
        let late = Some((page(1, Then::Submit), false));
        let kinds = [OPENED, PAGE_1, (DidKind::Taken, 0)];
        let steps = list(&run(status), did(&kinds), answers, late, false);
        assert!(
            steps.iter().all(|step| step.state == RunStepState::Done),
            "{status}"
        );
        let states: Vec<_> = steps[1].fields.iter().map(|one| one.state).collect();
        let held = [FieldState::Filled, FieldState::Planned, FieldState::Failed];
        assert_eq!(states, held, "{status}");
    }
    assert_eq!(
        rows(&listed(Status::Failed, &[], None, false)),
        [],
        "it opened no form"
    );
}
