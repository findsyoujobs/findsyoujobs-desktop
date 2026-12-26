use super::*;
use crate::apply::form::Choice;
use crate::apply::legal_test::{field, offer};
use crate::apply::words::Want;

fn shown(control: Control, value: &str, choices: &[(&str, bool)]) -> Field {
    let mut field = field(["", "", "Status", ""], control);
    value.clone_into(&mut field.value);
    let choices = choices.iter().map(|&(label, on)| Choice {
        label: label.to_owned(),
        on,
    });
    field.choices = choices.collect();
    field
}

/// Whether a field holds the option `label` of a list with `options`.
fn is_held(field: &Field, label: &str, options: &[&str]) -> bool {
    let options = offer(options).options;
    let option = Offered::by(&Want::Exactly(label.to_owned()), &options);
    let fill = Fill::Pick(option.into_iter().collect());
    holds(field, &fill, &options)
}

#[test]
fn a_list_holds_an_option_only_when_it_shows_that_option_or_a_part_of_its_own() {
    for (value, label, options, holds_it) in [
        ("India +91", "India +91", &["India +91"][..], true),
        ("+91", "India +91", &["India +91", "Nepal +977"], true),
        (
            "Nepal +977",
            "India +91",
            &["India +91", "Nepal +977"],
            false,
        ),
        ("", "India +91", &["India +91"], false),
        ("authorized", "Unauthorized", &["Unauthorized"], false),
        (
            "Yes",
            "Yes, with a visa",
            &["Yes", "Yes, with a visa"],
            false,
        ),
    ] {
        let field = shown(Control::Combobox, value, &[]);
        assert_eq!(is_held(&field, label, options), holds_it, "{value} {label}");
    }
}

#[test]
fn a_group_holds_an_option_only_when_the_option_is_there_and_alone_on() {
    for (choices, holds_it) in [
        (&[("Citizen", true), ("Other", false)][..], true),
        (&[("Citizen", false), ("Other", false)], false),
        (&[("Citizen", true), ("Other", true)], false),
        (&[("Permit", false), ("Other", false)], false),
        (&[("Permit", true), ("Other", false)], false),
    ] {
        for control in [Control::Radio, Control::Buttons, Control::Checkboxes] {
            let field = shown(control, "", choices);
            let found = is_held(&field, "Citizen", &["Citizen", "Other"]);
            assert_eq!(found, holds_it, "{choices:?} {control:?}");
        }
    }
}
