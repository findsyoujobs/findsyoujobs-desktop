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
        can_submit: has_submit,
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
fn r9_5_only_the_page_itself_ends_the_wait_for_a_form_that_may_be_out() {
    let words = || "words".to_owned();
    for (verdict, is_told) in [
        (Verdict::Sent(words()), true),
        (Verdict::AlreadyApplied(words()), true),
        (Verdict::Refused(words()), true),
        (Verdict::Wrong(Vec::new()), true),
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
