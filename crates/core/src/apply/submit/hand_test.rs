use super::super::form::Button;
use super::*;

const FORM: &str = "https://jobs.example/kelpie/1/apply";

/// A button of this name, which `submits` an HTML form or does not.
fn button(text: &str, submits: bool) -> Option<Button> {
    Some(Button {
        text: text.to_owned(),
        submits,
        link: false,
        outside: false,
        off: false,
        section: String::new(),
        over: String::new(),
    })
}

fn submit() -> Option<Button> {
    button("Submit application", false)
}

const RETURN: Option<Button> = None;

/// 1 frame of `fields` fields, in the document that came at `born`.
fn frame(born: u32, fields: usize, presses: &[Option<Button>]) -> Sight {
    Sight {
        mark: format!("{born} 77"),
        url: FORM.to_owned(),
        lines: vec!["Kelpie Pay".to_owned()],
        fields,
        presses: presses.to_vec(),
        top: true,
        ready: true,
        ..Sight::default()
    }
}

fn page(has_submit: bool, sights: Vec<Sight>) -> Shown {
    Shown {
        sights,
        errors: Vec::new(),
        marked: Vec::new(),
        fields: Vec::new(),
        has_next: false,
        has_submit,
        can_submit: has_submit,
        is_apps: true,
        wants_code: false,
        code_error: None,
        news: 0,
    }
}

#[test]
fn r11_16_another_page_of_the_form_leaves_out_a_question_of_the_page_before() {
    let asks = |labels: &[&str]| Shown {
        fields: labels.iter().map(|&label| key(label)).collect(),
        ..page(true, Vec::new())
    };
    for (before, now, is_next) in [
        (&["Email", "Phone"][..], &["Email", "Phone"][..], false),
        (&["Email", "Phone"], &["Email", "Phone", "Score"], false),
        (&["Email", "Phone"], &["Email", "Score"], true),
        (&["Email", "Phone"], &["Score"], true),
        (&["Email", "Phone"], &[], true),
        (&[], &["Email"], true),
        (&[], &[], false),
    ] {
        let is = asks(now).is_page_after(&asks(before));
        assert_eq!(is, is_next, "{before:?}, {now:?}");
    }
}

#[test]
fn r9_5_a_press_may_have_sent_the_form_unless_the_app_can_tell_that_it_did_not() {
    let yes = || button("Yes", false);
    let own = |presses: &[Option<Button>]| page(true, vec![frame(1, 9, presses)]);
    let first_page = page(false, vec![frame(1, 9, &[])]);
    let in_their_hands = Shown {
        is_apps: false,
        ..own(&[submit()])
    };
    for (before, now, may_be_sent, what) in [
        (own(&[]), vec![frame(1, 9, &[yes()])], false, "an answer"),
        (
            own(&[]),
            vec![frame(1, 9, &[button("Next", true)])],
            false,
            "the next page",
        ),
        (own(&[]), vec![frame(1, 9, &[submit()])], true, "the submit"),
        (own(&[]), vec![frame(1, 9, &[RETURN])], true, "Return"),
        (
            own(&[]),
            vec![frame(1, 9, &[button("", true)])],
            true,
            "a submit with no name",
        ),
        (
            own(&[submit()]),
            vec![frame(1, 9, &[submit(), yes()])],
            false,
            "the app's own submit",
        ),
        (
            own(&[submit()]),
            vec![frame(1, 9, &[submit(), submit()])],
            true,
            "1 more submit",
        ),
        (
            own(&[]),
            vec![frame(1, 0, &[])],
            true,
            "the fields went away",
        ),
        (
            own(&[submit()]),
            vec![frame(2, 9, &[])],
            true,
            "another document has the form",
        ),
        (
            first_page,
            vec![frame(2, 4, &[])],
            true,
            "a press brought the next page",
        ),
        (
            own(&[]),
            vec![frame(1, 9, &[]), frame(5, 0, &[])],
            false,
            "a puzzle came beside it",
        ),
        (
            own(&[]),
            vec![frame(1, 9, &[]), frame(5, 2, &[])],
            true,
            "a form came beside it",
        ),
        (
            in_their_hands,
            vec![frame(1, 9, &[submit()])],
            true,
            "nobody saw the page before",
        ),
        (
            Shown::default(),
            vec![frame(1, 9, &[])],
            true,
            "the app never read the page",
        ),
    ] {
        let now = page(true, now);
        assert_eq!(now.may_be_sent_since(&before), may_be_sent, "{what}");
    }
}

fn key(label: &str) -> FieldKey {
    FieldKey {
        section: String::new(),
        within: String::new(),
        label: label.to_owned(),
        nth: 0,
    }
}

fn resume() -> FieldKey {
    key("Resume/CV")
}

#[test]
fn r9_5_an_error_that_came_up_in_the_candidates_hands_blames_no_answer_until_they_press_submit() {
    let before = page(true, vec![frame(1, 9, &[])]);
    let mut touched = before.clone();
    touched.errors = vec![(resume(), "Resume/CV*".to_owned())];
    let mut sent = touched.clone();
    sent.sights[0].lines = vec!["Thank you for applying.".to_owned()];
    let thanks = Verdict::Sent("Thank you for applying.".to_owned());
    let wrong = Verdict::Wrong(touched.errors.clone());
    assert_eq!(
        judge_back(&before, &touched),
        Some(Verdict::Wrong(Vec::new()))
    );
    let by_hand = |before: &Shown, now: &Shown| judge_by_hand(Sign::Pressed, before, now);
    assert_eq!(by_hand(&before, &touched), Some(wrong));
    for judge in [judge_back, by_hand] {
        assert_eq!(judge(&before, &sent), Some(thanks.clone()));
    }
}

/// The page may show the same words as before the press, so they are no news.
#[test]
fn r11_16_a_form_that_still_shows_an_error_after_their_press_is_theirs_to_correct() {
    let form = |lines: &[&str]| {
        let mut form = page(true, vec![frame(1, 9, &[])]);
        form.sights[0].lines = lines.iter().map(|&line| line.to_owned()).collect();
        form
    };
    let clean = form(&["Resume"]);
    let refusing = form(&["Resume", NEEDS]);
    let is_full = "We have reached the maximum number of applications.";
    let full = form(&["Resume", is_full]);
    let sending = Shown {
        can_submit: false,
        ..refusing.clone()
    };
    let goes_on = Shown {
        has_next: true,
        ..sending.clone()
    };
    let open = || Some(Verdict::Wrong(Vec::new()));
    for (before, now, wanted, what) in [
        (&clean, &refusing, open(), "a new error"),
        (&refusing, &refusing, open(), "the same error again"),
        (&refusing, &sending, None, "the page still sends it"),
        (&refusing, &goes_on, open(), "its last button is no Submit"),
        (&clean, &clean, None, "the page says nothing"),
        (
            &clean,
            &full,
            Some(Verdict::Refused(is_full.to_owned())),
            "the employer takes no more",
        ),
    ] {
        let pressed = judge_by_hand(Sign::Pressed, before, now);
        assert_eq!(pressed, wanted, "{what}");
    }
    let heard = |now: &Shown| judge_by_hand(Sign::Heard, &clean, now);
    assert_eq!(heard(&clean), open(), "no press, so they look at the form");
    assert_eq!(heard(&sending), None, "the page still sends it");
}

#[test]
fn r9_5_a_form_that_comes_back_at_its_code_step_asks_for_the_code_until_it_can_be_sent() {
    let form = page(true, vec![frame(1, 9, &[])]);
    let waits = Shown {
        can_submit: false,
        wants_code: true,
        ..page(true, vec![frame(1, 17, &[submit()])])
    };
    let typed = Shown {
        can_submit: true,
        ..waits.clone()
    };
    let words = "That code is not right.".to_owned();
    let refused = Shown {
        sights: vec![frame(1, 17, &[submit(), submit()])],
        code_error: Some(words.clone()),
        ..waits.clone()
    };
    for (before, now, wanted, what) in [
        (&form, &waits, Verdict::Code(None), "they pressed submit"),
        (&waits, &waits, Verdict::Code(None), "they typed no code"),
        (&waits, &typed, Verdict::Wrong(Vec::new()), "they typed it"),
        (
            &waits,
            &refused,
            Verdict::Code(Some(words)),
            "the page refused the code they sent",
        ),
    ] {
        assert_eq!(judge_back(before, now), Some(wanted), "{what}");
    }
}

#[test]
fn r9_5_only_the_page_itself_ends_the_wait_for_a_form_that_may_be_out() {
    let words = || "words".to_owned();
    for (verdict, is_told) in [
        (Verdict::Sent(words()), true),
        (Verdict::AlreadyApplied(words()), true),
        (Verdict::Refused(words()), true),
        (Verdict::Wrong(Vec::new()), true),
        (Verdict::Code(None), true),
        (Verdict::Unclear(words()), false),
        (Verdict::Wants(ErrorCode::CaptchaShown, words()), false),
        (Verdict::Wants(ErrorCode::EmailCodeNeeded, words()), false),
    ] {
        assert_eq!(verdict.is_told(), is_told, "{verdict:?}");
    }
}

#[test]
fn r9_5_a_click_that_the_candidate_forestalled_pressed_nothing() {
    assert!(proves_no_press(&PageError::TakenOver.into()));
    assert!(!proves_no_press(&PageError::ClickNotReceived.into()));
    let cause = "the page took it out".to_owned();
    assert!(!proves_no_press(&PageError::NodeGone { cause }.into()));
}

/// What Ashby's forms of UiPath and BJAK showed after a press in the lab on 2026-11-04.
const NEEDS: &str = "Your form needs corrections";
const AT_UIPATH: &str = "Missing entry for required field: Resume";
const AT_BJAK: &str = "Missing entry for required field:";

#[test]
fn r11_16_a_form_that_needs_corrections_did_not_go_out() {
    let form = |lines: &[&str]| {
        let mut form = page(true, vec![frame(1, 9, &[])]);
        form.sights[0].lines = lines.iter().map(|&line| line.to_owned()).collect();
        form
    };
    let before = form(&["Resume"]);
    let refusing = |line: &str| form(&["Resume", NEEDS, line]);
    let in_other_words = form(&["Resume", NEEDS]);
    let refused = Verdict::Refused(NEEDS.to_owned());
    assert_eq!(judge(&before, &in_other_words), Some(refused));
    for line in [AT_UIPATH, AT_BJAK] {
        let refused = Verdict::Refused(format!("{NEEDS} {line}"));
        assert_eq!(judge(&before, &refusing(line)), Some(refused));
    }
    let now = refusing(AT_UIPATH);
    let still_sending = Shown {
        can_submit: false,
        ..now.clone()
    };
    assert_eq!(judge(&before, &still_sending), None);
    let errors = vec![(key("Resume"), AT_UIPATH.to_owned())];
    let named = Shown {
        errors: errors.clone(),
        ..now
    };
    assert_eq!(judge(&before, &named), Some(Verdict::Wrong(errors)));
}

#[test]
fn a_page_with_submit_and_next_leads_to_submit() {
    for (has_submit, has_next, then) in [
        (true, true, Then::Submit),
        (true, false, Then::Submit),
        (false, true, Then::NextPage),
        (false, false, Then::Unknown),
    ] {
        let page = Shown {
            has_next,
            ..page(has_submit, Vec::new())
        };
        assert_eq!(page.then(), then);
    }
}
