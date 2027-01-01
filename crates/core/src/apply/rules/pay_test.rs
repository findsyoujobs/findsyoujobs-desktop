use super::super::form::{Control, Field};
use super::Me;
use super::facts_test::known_well;
use super::once::once;
use super::tests::{answered, field, me, says};
use crate::applicant::Notice;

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
    let kept = |(asked, answer): &(&str, &str)| answered(once(asked, &[]), answer);
    Me {
        learned: answers.iter().map(kept).collect(),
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
        (&indian, text("Current salary (USD)"), &[], CURRENT_IN_USD),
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
    for label in [
        "Salary expectations in euros",
        "What is your expected hourly rate of pay in USD?",
        "Expected day rate (USD)",
        "Would you accept a salary of 90,000 USD?",
        "What is your salary in USD?",
        "What is your current salary in INR and your expected salary in USD?",
    ] {
        assert_eq!(says(&indian, &text(label), &[]), "asks a model", "{label}");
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
            (text("Expected salary in USD"), &[], "writes USD 60,000"),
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
fn r11_4_pay_that_is_not_on_file_is_asked_once_in_the_currency_of_the_field() {
    let mut me = known_well();
    me.facts.current_pay = None;
    let in_rupees = CURRENT_IN_USD.replace("USD", "INR");
    let ranges = ["₹10,00,000 - ₹20,00,000", "₹20,00,000 - ₹30,00,000"];
    for (asked, options, question) in [
        (text("Current CTC (USD)"), &[][..], CURRENT_IN_USD),
        (text("Current CTC (in LPA)"), &[], &in_rupees),
        (
            field("Current CTC", Control::Select, true),
            &ranges,
            &in_rupees,
        ),
    ] {
        let wanted = format!("asks once: {question}");
        assert_eq!(says(&me, &asked, options), wanted, "{}", asked.label);
    }
    let asked = says(&me, &text("Current CTC"), &[]);
    assert_eq!(asked, format!("asks once: {in_rupees}"));
}

#[test]
fn r11_4_an_amount_keeps_its_own_currency_where_the_field_asks_for_none() {
    let me = known_well();
    for (label, answer) in [
        ("What are your salary expectations?", "writes INR 5,000,000"),
        (
            "What is the beginning of your desired annual base salary range? (please format with no commas, i.e. $50000, £50000)",
            "asks a model",
        ),
        ("Current Annual CTC in INR", "writes INR 2,500,000"),
        ("Expected CTC (In Lakhs - INR)", "writes 50"),
        (
            "PLEASE TRY TO STATE YOUR EXPECTED PAY, ALL PARTS OF IT",
            "asks a model",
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

/// The last 2 are no questions of live forms.
#[test]
fn r11_4_a_question_for_several_facts_goes_to_a_model() {
    let mut serving = known_well();
    serving.facts.notice = Some(Notice::Serving {
        last_day: Some("2027-01-15".to_owned()),
    });
    for label in [
        "What is your current and expected salary? Please provide a specific amount. What is your notice period?",
        "What is your current, expected and notice period? Please provide a specific number",
        "What is your current compensation? Would be great if you can highlight your expected compensation as well.",
        "How much is your salary expectations and Notice period?",
        "Outline your notice period and current compensation",
        "What is your official notice period? If you are currently serving notice, please mention your last working day.",
        "What is your notice period? When would you be available to join if hired?",
        "What is your official notice period and earliest DOJ?",
        "What is your current and your expected salary in USD?",
        "What is your expected salary, and your notice period in weeks?",
    ] {
        for me in [&known_well(), &serving, &me(None, "IN")] {
            for asked in [text(label), number(label)] {
                assert_eq!(says(me, &asked, &[]), "asks a model", "{label}");
            }
        }
    }
}

/// The first 2 labels are SupportYourApp's own on Workable. The third is what an old reader of the lab took
/// for the label of a radio on Pearl Talent's form, and the app's own reader gives no such label.
#[test]
fn r11_4_a_choice_of_yes_or_no_gets_no_question_about_an_amount() {
    let block = "Details Clear What is your current English proficiency level? What is your expected monthly salary in USD? What is your earliest possible start date? Have you been previously employed or contracted by Pearl Talent? YES NO";
    for label in [
        "Would you be comfortable with a compensation up to 1000 USD?",
        "Would you be comfortable with a monthly gross compensation of up to 1100 to 1300 USD?",
        block,
        "The expected salary for this role is up to 40,000 USD a year. Does that work for you?",
        "The expected salary for this role is up to INR 40 lakhs. Does that work for you?",
    ] {
        for control in [Control::Radio, Control::Buttons, Control::Menu] {
            let asked = field(label, control, true);
            let answer = says(&known_well(), &asked, &["YES", "NO"]);
            assert!(!answer.starts_with("asks once"), "{answer} for {label}");
        }
    }
    let ranges = field("What is your expected salary in USD?", Control::Radio, true);
    let asked = format!("asks once: {EXPECTED_IN_USD}");
    assert_eq!(says(&known_well(), &ranges, &RANGES), asked);
}

/// "Expected Salary (Monthly/Annually)" is YouTrip's own field on Workable.
#[test]
fn r11_4_an_amount_goes_in_by_the_month_or_by_the_year_and_a_model_reads_a_question_with_both() {
    for (label, answer) in [
        ("Expected Salary (Monthly/Annually)", "asks a model"),
        ("Expected monthly salary", "writes INR 416,666"),
        ("Expected annual salary", "writes INR 5,000,000"),
    ] {
        assert_eq!(says(&known_well(), &text(label), &[]), answer, "{label}");
    }
}
