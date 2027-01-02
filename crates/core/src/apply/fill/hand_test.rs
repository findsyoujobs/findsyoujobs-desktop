use findsyoujobs_store::apply::Kind;
use serde_json::{Value, json};

use crate::places::Names;

use super::super::words::Want;
use super::*;

type Outcome = Result<(), serde_json::Error>;

fn field(control: &str, value: &str, choices: &Value) -> Result<Field, serde_json::Error> {
    serde_json::from_value(json!({
        "section": "", "within": "", "label": "Notice period", "control": control, "kind": "text",
        "required": true, "multiple": false, "value": value, "on": value == "on", "limit": null,
        "format": "", "signs": false, "trap": false, "error": null, "refusal": null, "about": "",
        "choices": choices,
    }))
}

fn planned(fill: Option<Fill>, state: AnswerState) -> Planned {
    Planned {
        position: 0,
        section: String::new(),
        label: "Notice period".to_owned(),
        asking: Asking {
            words: "notice period".to_owned(),
            label: "Notice period".to_owned(),
            kind: Kind::Text,
            options: Vec::new(),
            nth: 0,
        },
        is_of_another: None,
        contact: None,
        required: true,
        source: Source::Applicant,
        fill,
        state,
        filled_at: None,
        is_not_offered: false,
    }
}

#[test]
fn r9_5_what_a_field_holds_reads_back_as_an_answer_that_it_holds() -> Outcome {
    let choices = json!([{ "label": "Yes", "on": true }, { "label": "No", "on": false }]);
    for (control, value, said_as) in [
        ("text", "30 days", "30 days"),
        ("long_text", "-", "-"),
        ("typeahead", "Pune, India", "Pune, India"),
        ("select", "India", "India"),
        ("combobox", "Go\nRust", "Go, Rust"),
        ("file", "resume.pdf", "resume.pdf"),
        ("checkbox", "on", "Yes"),
        ("checkbox", "", "No"),
        ("radio", "", "Yes"),
        ("buttons", "", "Yes"),
        ("checkboxes", "", "Yes"),
    ] {
        let field = field(control, value, &choices)?;
        let fill = held(&field);
        assert_eq!(
            fill.as_ref().map(said).as_deref(),
            Some(said_as),
            "{control}"
        );
        assert!(fill.is_some_and(|fill| holds(&field, &fill)), "{control}");
    }
    for control in ["text", "select", "file", "radio"] {
        let blank = field(control, "", &json!([{ "label": "Yes", "on": false }]))?;
        assert!(held(&blank).is_none(), "{control}");
    }
    Ok(())
}

#[test]
fn r11_47_what_the_candidate_put_in_stays_when_the_heading_over_it_changes() -> Outcome {
    let under_another = Field {
        is_of_another: Some(true),
        ..field("text", "30 days", &json!([]))?
    };
    let by_the_candidate = planned(Some(Fill::Text("30 days".to_owned())), AnswerState::Filled);
    assert!(!by_the_candidate.has_moved(&under_another));
    let by_the_app = Planned {
        filled_at: Some(1),
        ..by_the_candidate
    };
    assert!(by_the_app.has_moved(&under_another));
    Ok(())
}

#[test]
fn r9_5_a_field_that_the_candidate_changed_is_theirs_and_a_half_typed_one_is_the_apps() -> Outcome {
    let days = || Some(Fill::Text("30 days".to_owned()));
    let filled = planned(days(), AnswerState::Filled);
    let waits = planned(days(), AnswerState::Planned);
    let left = planned(None, AnswerState::Empty);
    let blank = String::new();
    for (planned, first, value, is_theirs, what) in [
        (
            Some(&filled),
            Some(&blank),
            "30 days",
            false,
            "as the app left it",
        ),
        (Some(&filled), Some(&blank), "15 days", true, "put right"),
        (Some(&filled), Some(&blank), "", true, "emptied"),
        (Some(&waits), Some(&blank), "", false, "still to fill"),
        (
            Some(&waits),
            Some(&blank),
            "30 d",
            false,
            "half typed by the app",
        ),
        (Some(&waits), Some(&blank), "60 days", true, "filled first"),
        (Some(&left), Some(&blank), "", false, "left empty"),
        (
            Some(&left),
            Some(&blank),
            "60 days",
            true,
            "filled where the app would not",
        ),
        (
            None,
            Some(&blank),
            "60 days",
            true,
            "filled before the app had an answer",
        ),
        (None, Some(&blank), "", false, "not answered yet"),
        (
            None,
            None,
            "60 days",
            true,
            "came up under the candidate's hand",
        ),
        (None, None, "", false, "came up empty"),
    ] {
        let field = field("text", value, &json!([]))?;
        assert_eq!(is_by_hand(planned, first, &field), is_theirs, "{what}");
    }
    Ok(())
}

#[test]
fn r11_32_a_file_that_the_page_lost_in_their_hands_is_still_the_apps() -> Outcome {
    let resume = Fill::File("/runs/1/Asha Verma resume.pdf".into());
    let filled = planned(Some(resume), AnswerState::Filled);
    for (value, is_theirs) in [
        ("Asha Verma resume.pdf", false),
        ("", false),
        ("my own.pdf", true),
    ] {
        let field = field("file", value, &json!([]))?;
        let theirs = is_by_hand(Some(&filled), Some(&String::new()), &field);
        assert_eq!(theirs, is_theirs, "{value}");
    }
    Ok(())
}

#[test]
fn r11_32_a_required_field_with_nothing_in_it_is_missing() -> Outcome {
    let none = json!([{ "label": "Yes", "on": false }, { "label": "No", "on": false }]);
    let no = json!([{ "label": "Yes", "on": false }, { "label": "No", "on": true }]);
    for (control, value, choices, is_blank) in [
        ("text", "", &none, true),
        ("text", "0", &none, false),
        ("select", "", &none, true),
        ("file", "", &none, true),
        ("radio", "", &none, true),
        ("radio", "", &no, false),
        ("checkbox", "", &none, false),
    ] {
        let mut field = field(control, value, choices)?;
        assert_eq!(is_missing(&field), is_blank, "{control} {value}");
        field.required = false;
        assert!(!is_missing(&field), "an optional {control}");
        (field.required, field.trap) = (true, true);
        assert!(!is_missing(&field), "a trap in a {control}");
    }
    Ok(())
}

#[test]
fn r11_32_a_menu_holds_an_answer_only_when_it_shows_that_and_nothing_more() -> Outcome {
    let picked = |labels: &[&str]| Fill::Pick(labels.iter().map(|&one| one.to_owned()).collect());
    let searched = |text: &str| Fill::Search(text.to_owned(), Want::Named(text.to_owned()));
    for (shown, fill, is_held) in [
        ("Go", picked(&["Go"]), true),
        ("+91", picked(&["India +91"]), true),
        ("Rust\nGo", picked(&["Go", "Rust"]), true),
        ("Go\nRust", picked(&["Go"]), false),
        ("Go", picked(&["Go", "Rust"]), false),
        ("", picked(&["Go"]), false),
        ("No", searched("No"), true),
        ("No", searched("Yes"), false),
        ("Go\nRust", searched("Go"), false),
        ("", searched("Yes"), false),
    ] {
        let menu = field("combobox", shown, &json!([]))?;
        assert_eq!(holds(&menu, &fill), is_held, "{shown:?} {fill:?}");
    }
    Ok(())
}

#[test]
fn r11_9_a_part_of_an_option_is_not_that_option() -> Outcome {
    for (control, shown, option) in [
        ("typeahead", "Pune", "Pune, Maharashtra, IND"),
        ("select", "1", "10+"),
        ("combobox", "+9", "India +91"),
    ] {
        let field = field(control, shown, &json!([]))?;
        let picked = Fill::Pick(vec![option.to_owned()]);
        assert!(!holds(&field, &picked), "{shown:?} passes for {option:?}");
    }
    Ok(())
}

#[test]
fn r11_3_the_words_typed_in_a_list_are_no_answer_until_the_list_offers_them() -> Outcome {
    let town = || "Brooklyn".to_owned();
    let typed = || Fill::Search(town(), Want::Named(town()));
    for (control, fill, state, is_shown) in [
        ("combobox", typed(), AnswerState::Planned, true),
        ("combobox", typed(), AnswerState::Failed, false),
        ("typeahead", typed(), AnswerState::Planned, false),
        (
            "combobox",
            Fill::Pick(vec![town()]),
            AnswerState::Failed,
            true,
        ),
    ] {
        let field = field(control, "Brooklyn", &json!([]))?;
        let planned = planned(Some(fill), state);
        assert_eq!(planned.is_shown(&field), is_shown, "{control} {state:?}");
    }
    Ok(())
}

#[test]
fn r11_36_an_answer_that_the_list_lacks_is_asked_again_on_an_optional_field_too() {
    let missed = |source, required, want| Planned {
        source,
        required,
        is_not_offered: true,
        ..planned(
            Some(Fill::Search("Autsin".to_owned(), want)),
            AnswerState::Failed,
        )
    };
    let named = || Want::Named("Autsin".to_owned());
    let place = || Want::Place(Names::default());
    for (source, want, required, asks) in [
        (Source::Candidate, named(), true, true),
        (Source::Candidate, named(), false, true),
        (Source::Candidate, place(), false, true),
        (Source::Posting, place(), true, true),
        (Source::Posting, place(), false, false),
        (Source::Resume, named(), true, false),
    ] {
        let planned = missed(source, required, want);
        assert_eq!(planned.needs_another(), asks, "{source:?} {required}");
        let offered = Planned {
            is_not_offered: false,
            ..planned
        };
        assert!(!offered.needs_another(), "{source:?} {required}");
    }
}

#[test]
fn r11_36_an_answer_that_a_late_list_took_is_not_asked_again() {
    for required in [true, false] {
        let picked = Want::Picked("Pune, India".to_owned());
        let planned = Planned {
            source: Source::Candidate,
            required,
            is_not_offered: true,
            ..planned(
                Some(Fill::Search("Pune".to_owned(), picked)),
                AnswerState::Filled,
            )
        };
        assert!(!planned.needs_another(), "{required}");
    }
}
