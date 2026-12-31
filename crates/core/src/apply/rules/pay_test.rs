use std::collections::HashMap;

use super::super::form::{Control, Field};
use super::super::words::Said;
use super::Me;
use super::tests::{field, known_well, me, says};

const EXPECTED_IN_USD: &str =
    "What is your expected pay a year in USD, before tax? Write the number alone.";
const CURRENT_IN_USD: &str =
    "What is your current pay a year in USD, before tax? Write the number alone.";

fn text(label: &str) -> Field {
    field(label, Control::Text, true)
}

fn number(label: &str) -> Field {
    Field {
        kind: "number".to_owned(),
        ..text(label)
    }
}

/// A candidate with pay in INR, who gave `answers` to the app's own questions.
fn said(answers: &[(&str, &str)]) -> Me {
    let kept = |(asked, answer): &(&str, &str)| {
        let key = Said::new(asked).key().to_owned();
        (key, (*answer).to_owned())
    };
    Me {
        learned: answers.iter().map(kept).collect::<HashMap<_, _>>(),
        ..known_well()
    }
}

const RANGES: [&str; 3] = ["$20,000 - $40,000", "$40,000 - $60,000", "$180,000 or more"];

#[test]
fn r11_4_an_amount_in_1_currency_goes_in_no_field_that_asks_for_another() {
    let indian = known_well();
    let us = Me {
        place: me(None, "US").place,
        ..known_well()
    };
    let euros = EXPECTED_IN_USD.replace("USD", "EUR");
    for (me, asked, options, question) in [
        (
            &indian,
            text("What is your expected monthly salary in USD?"),
            &[][..],
            EXPECTED_IN_USD,
        ),
        (
            &indian,
            text("Please indicate your desired gross compensation per month (in USD)."),
            &[],
            EXPECTED_IN_USD,
        ),
        (
            &indian,
            number("What is your expected monthly salary in USD?"),
            &[],
            EXPECTED_IN_USD,
        ),
        (
            &indian,
            text("What are your salary expectations (EUR gross/annually)?"),
            &[],
            &euros,
        ),
        (&indian, text("Salary expectations in euros"), &[], &euros),
        (&indian, text("Current salary (US$)"), &[], CURRENT_IN_USD),
        (
            &indian,
            field("Expected salary", Control::Select, true),
            &RANGES,
            EXPECTED_IN_USD,
        ),
        (&us, number("Desired Salary"), &[], EXPECTED_IN_USD),
        (
            &us,
            text("What are your salary expectations (in local currency)?"),
            &[],
            EXPECTED_IN_USD,
        ),
    ] {
        let wanted = format!("asks once: {question}");
        assert_eq!(says(me, &asked, options), wanted, "{}", asked.label);
        let optional = Field {
            required: false,
            ..asked
        };
        assert_eq!(says(me, &optional, options), "leaves it");
    }
    let both = text("What is your current and your expected salary in USD?");
    let wanted = format!("asks once: {CURRENT_IN_USD} | {EXPECTED_IN_USD}");
    assert_eq!(says(&indian, &both, &[]), wanted);
    for label in [
        "What is your expected hourly rate of pay in USD?",
        "Expected day rate (USD)",
        "Would you accept a salary of 90,000 USD?",
        "What is your salary in USD?",
    ] {
        let asked = says(&indian, &text(label), &[]);
        assert_eq!(asked, "asks the candidate", "{label}");
    }
}

#[test]
fn r11_4_an_amount_that_the_candidate_gave_in_a_currency_fills_every_later_form() {
    let monthly = "What is your expected monthly salary in USD?";
    for given in ["60000", "60,000", "USD 60,000", "$60,000"] {
        let me = said(&[(EXPECTED_IN_USD, given)]);
        for (asked, options, answer) in [
            (text(monthly), &[][..], "writes USD 5,000"),
            (number(monthly), &[], "writes 5000"),
            (
                text("Expected salary in US dollars"),
                &[],
                "writes USD 60,000",
            ),
            (
                field("Expected salary", Control::Select, true),
                &RANGES,
                "picks $40,000 - $60,000",
            ),
            (text("Expected salary"), &[], "writes INR 5,000,000"),
        ] {
            assert_eq!(
                says(&me, &asked, options),
                answer,
                "{given}: {}",
                asked.label
            );
        }
    }
    for given in ["About 60 thousand", "60k to 70k", "INR 5,000,000"] {
        let me = said(&[(EXPECTED_IN_USD, given)]);
        let wanted = format!("asks once: {EXPECTED_IN_USD}");
        assert_eq!(says(&me, &text(monthly), &[]), wanted, "{given}");
    }
}

#[test]
fn r11_4_an_amount_keeps_its_own_currency_where_the_field_asks_for_none() {
    let me = known_well();
    for (label, answer) in [
        ("What are your salary expectations?", "writes INR 5,000,000"),
        (
            "What is your expected minimum annual salary (before tax)? Please confirm currency (ie: USD, GBP, EUR, RON, LKR, MYR …)",
            "writes INR 5,000,000",
        ),
        (
            "What is the beginning of your desired annual base salary range? (please format with no commas, i.e. $50000, £50000)",
            "writes INR 5,000,000",
        ),
        ("Current Annual CTC in INR", "writes INR 2,500,000"),
        ("Expected CTC (In Lakhs - INR)", "writes 50"),
        (
            "PLEASE TRY TO STATE YOUR EXPECTED PAY, ALL PARTS OF IT",
            "writes INR 5,000,000",
        ),
    ] {
        assert_eq!(says(&me, &text(label), &[]), answer, "{label}");
    }
}

#[test]
fn r11_4_the_candidates_own_pay_and_notice_go_in_under_a_heading_of_jobs_too() {
    let job = "Engineer, Brightwater, 2021 - Present".to_owned();
    for jobs in [vec![], vec![job]] {
        let mut me = known_well();
        me.about.jobs = jobs;
        for (section, label, answer) in [
            (
                "CURRENT EMPLOYMENT INFORMATION",
                "Current Compensation",
                "writes INR 2,500,000",
            ),
            ("Employment details", "Expected CTC in LPA", "writes 50"),
            (
                "Employment details",
                "What is your notice period?",
                "writes 30 days",
            ),
            (
                "Work Experience",
                "Reason for leaving",
                "asks the candidate",
            ),
            ("Work Experience", "Annual salary", "asks a model"),
            ("Work Experience", "Location", "asks a model"),
        ] {
            let asked = Field {
                section: section.to_owned(),
                ..text(label)
            };
            assert_eq!(says(&me, &asked, &[]), answer, "{section}: {label}");
        }
    }
}
