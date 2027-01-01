use super::*;

const FORM: &str = "https://jobs.example/kelpie/1/apply";

/// 1 frame of `fields` fields, in the document that came at `born`.
fn frame(born: u32, fields: usize, presses: &[&str]) -> Sight {
    Sight {
        mark: format!("{born} 77"),
        url: FORM.to_owned(),
        lines: vec!["Kelpie Pay".to_owned()],
        fields,
        presses: presses.iter().map(|&text| text.to_owned()).collect(),
        top: true,
        ready: true,
        ..Sight::default()
    }
}

fn page(has_submit: bool, sights: Vec<Sight>) -> Shown {
    Shown {
        sights,
        errors: Vec::new(),
        has_submit,
        has_next: false,
        can_submit: has_submit,
        wants_code: false,
        code_error: None,
    }
}

#[test]
fn r9_5_a_form_is_open_until_the_candidate_sent_it_or_it_went_away() {
    let send = "Submit application";
    let form = page(true, vec![frame(1, 9, &["Yes"])]);
    let first_page = page(false, vec![frame(1, 9, &[])]);
    for (before, now, is_open, what) in [
        (&form, form.clone(), true, "nothing changed"),
        (
            &form,
            page(true, vec![frame(1, 9, &["Yes", "Yes"])]),
            true,
            "another answer",
        ),
        (
            &form,
            page(true, vec![frame(1, 9, &["Yes", send])]),
            false,
            "the submit was pressed",
        ),
        (
            &form,
            page(false, vec![frame(1, 0, &[])]),
            false,
            "the fields went away",
        ),
        (
            &form,
            page(true, vec![frame(2, 9, &[])]),
            false,
            "a new document has the form",
        ),
        (
            &form,
            page(true, vec![frame(1, 9, &[]), frame(5, 0, &[])]),
            true,
            "a puzzle came beside it",
        ),
        (
            &first_page,
            page(true, vec![frame(2, 4, &[])]),
            true,
            "the next page of the form",
        ),
    ] {
        assert_eq!(now.is_open_since(before), is_open, "{what}");
    }
}

#[test]
fn r9_5_an_error_that_came_up_in_the_candidates_hands_blames_no_answer_until_they_press_submit() {
    let send = "Submit application";
    let key = FieldKey {
        section: String::new(),
        within: String::new(),
        label: "Resume/CV".to_owned(),
        nth: 0,
    };
    let before = page(true, vec![frame(1, 9, &[])]);
    let mut touched = before.clone();
    touched.errors = vec![(key, "Resume/CV*".to_owned())];
    let mut pressed = touched.clone();
    pressed.sights = vec![frame(1, 9, &[send])];
    let mut sent = touched.clone();
    sent.sights[0].lines = vec!["Thank you for applying.".to_owned()];
    let thanks = Verdict::Sent("Thank you for applying.".to_owned());
    for (now, wanted, what) in [
        (&touched, Verdict::Wrong(Vec::new()), "nobody pressed it"),
        (
            &pressed,
            Verdict::Wrong(pressed.errors.clone()),
            "they pressed it",
        ),
        (&sent, thanks, "the page says that it has the form"),
    ] {
        assert_eq!(judge_back(&before, now), Some(wanted), "{what}");
    }
}

#[test]
fn r9_5_a_form_that_comes_back_at_its_code_step_asks_for_the_code_until_it_can_be_sent() {
    let send = "Submit application";
    let form = page(true, vec![frame(1, 9, &[])]);
    let waits = Shown {
        can_submit: false,
        wants_code: true,
        ..page(true, vec![frame(1, 17, &[send])])
    };
    let typed = Shown {
        can_submit: true,
        ..waits.clone()
    };
    let words = "That code is not right.".to_owned();
    let refused = Shown {
        sights: vec![frame(1, 17, &[send, send])],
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
