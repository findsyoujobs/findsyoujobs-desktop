//! What the rules say to fields of real forms, as the app read them
//! (`fixtures/apply/PROVENANCE.md`).

use std::error::Error;

use serde::Deserialize;

use super::contact_test::at_home;
use super::contact_test::{read, read_in_order};
use super::facts_test::known_well;
use super::tests::{me, says, says_at};
use super::*;

type Outcome = Result<(), Box<dyn Error>>;

#[derive(Deserialize)]
struct Form {
    source: String,
    company: String,
    fields: Vec<Read>,
}

/// A field and the options that its list showed.
#[derive(Deserialize)]
struct Read {
    field: Field,
    options: Vec<String>,
}

fn forms() -> Result<Vec<Form>, serde_json::Error> {
    serde_json::from_str(include_str!("../../../../../fixtures/apply/captured.json"))
}

/// The question that starts with the given words on the form of `source`.
fn asked<'a>(
    forms: &'a [Form],
    source: &str,
    starts: &str,
) -> Result<(&'a Form, &'a Read), String> {
    let mut reads = forms
        .iter()
        .filter(|form| form.source.contains(source))
        .flat_map(|form| form.fields.iter().map(move |read| (form, read)))
        .filter(|(_, read)| read.field.label.starts_with(starts));
    reads
        .next()
        .ok_or_else(|| format!("{source} asks no {starts}"))
}

/// Checks what the app says to each question.
fn each_gets(questions: &[(&str, &str, &str)]) -> Outcome {
    let forms = forms()?;
    let mut given = Vec::new();
    for (source, starts, _) in questions {
        let (form, asked) = asked(&forms, source, starts)?;
        let me = Me {
            company: form.company.clone(),
            facts: Facts {
                notice: Some(Notice::Working { days: Some(30) }),
                ..Facts::default()
            },
            ..me(None, "IN")
        };
        let options: Vec<&str> = asked.options.iter().map(String::as_str).collect();
        let field = read(asked.field.clone());
        given.push((*source, *starts, says(&me, &field, &options)));
    }
    let wanted = questions.iter();
    let wanted: Vec<_> = wanted
        .map(|(source, starts, answer)| (*source, *starts, (*answer).to_owned()))
        .collect();
    assert_eq!(given, wanted);
    Ok(())
}

#[test]
fn r11_4_a_form_that_wants_no_email_of_a_school_gets_the_candidates_own() -> Outcome {
    let form = forms()?.into_iter().find(|form| form.company == "HCVT");
    let read = form.ok_or("no form of HCVT")?.fields.into_iter();
    let read = read_in_order(read.map(|read| read.field).collect());
    let mut me = at_home();
    let mut given = Vec::new();
    for email in ["asha@example.com", "asha@pune.example.edu"] {
        me.facts.email = email.to_owned();
        let says = read
            .iter()
            .map(|(key, field)| says_at(&me, key, field, &[]));
        given.push(says.collect::<Vec<_>>());
    }
    let address = "writes 7 Palm Road, Pune, Maharashtra 411001, India";
    let expected = [
        [
            "writes asha@example.com",
            address,
            "writes asha@example.com",
        ],
        [
            "writes asha@pune.example.edu",
            address,
            "asks the candidate",
        ],
    ];
    assert_eq!(given, expected);
    Ok(())
}

#[test]
fn a_required_box_is_ticked_whatever_it_certifies() -> Outcome {
    each_gets(&[
        (
            "jobs/5453088008",
            "By clicking “accept,” you agree that any disputes",
            "ticks true",
        ),
        (
            "NielsenIQ",
            "I hereby declare that the information provided regarding my citizenship",
            "ticks true",
        ),
        (
            "jobs/5453088008",
            "By checking this box, I consent",
            "ticks true",
        ),
        (
            "openai",
            "I hereby certify that I have not knowingly withheld",
            "ticks true",
        ),
        (
            "snowflake",
            "Snowflake will process your personal information",
            "ticks true",
        ),
        (
            "quberesearch",
            "Privacy Policy Acknowledge & Confirm",
            "ticks true",
        ),
        (
            "airbnb",
            "U.S. Equal Opportunity Employment Information",
            "leaves it",
        ),
    ])
}

#[test]
fn a_required_list_that_asks_for_consent_gets_it() -> Outcome {
    let agrees = "picks I understand and provide consent.";
    each_gets(&[
        (
            "convera",
            "Convera requires background checks",
            "picks I Acknowledge",
        ),
        ("earnin", "The interview may be recorded", agrees),
        ("earnin", "A Note on AI in the Hiring Process", agrees),
        (
            "canonical",
            "During this application process I agree",
            "picks Yes",
        ),
        ("block", "With your permission, we may use AI", "picks Yes"),
        ("airbnb", "Candidate AI Usage Attestation", "picks I agree"),
        (
            "anthropic",
            "Please read the arbitration agreement",
            "picks I will read the arbitration agreement below.",
        ),
        (
            "anthropic",
            "Agreement to Arbitrate",
            "picks I understand and agree to the terms of the Agreement to Arbitrate set forth above.",
        ),
        (
            "airbnb",
            "Are you currently subject to any non-compete",
            "asks the candidate",
        ),
    ])
}

#[test]
fn only_a_question_about_a_notice_period_gets_the_days_of_notice() -> Outcome {
    each_gets(&[
        ("onetrust", "Data Protection Notice", "asks a model"),
        (
            "convera",
            "I have read and understand the Convera Privacy Notice",
            "picks Yes",
        ),
        (
            "canonical",
            "Please confirm that you have read",
            "picks Acknowledge/Confirm",
        ),
        (
            "capco",
            "Capco Job Candidate Privacy Notice",
            "picks Acknowledge",
        ),
        (
            "capco",
            "What is your official Notice Period",
            "picks ≤30 Days - Non Negotiable",
        ),
        ("pwc", "How much notice must you provide", "asks a model"),
        (
            "yipitdata",
            "When is the earliest you can start",
            "asks a model",
        ),
        ("opengov", "Notice period in days", "picks 30 days"),
    ])
}

#[test]
fn a_question_on_other_uses_of_ai_is_not_about_the_candidates_own_use() -> Outcome {
    each_gets(&[
        (
            "motorola",
            "Would you like Motorola Solutions to retain your application",
            "asks once: May employers keep your details and contact you about their future jobs?",
        ),
        ("zocdoc", "Have you used AI-powered tools", "asks a model"),
        (
            "jobs/5391016008",
            "Have you built or deployed an application using LLMs",
            "asks a model",
        ),
    ])
}

#[test]
fn a_question_with_a_threshold_gets_yes_and_a_fact_an_employer_verifies_does_not() -> Outcome {
    each_gets(&[
        (
            "jobs/5391016008",
            "Do you have 8+ years of experience",
            "picks Yes",
        ),
        ("Pear-VC", "Do you have at least 5+ years", "picks Yes"),
        ("bjakcareer", "Do you have at least 3 years", "picks Yes"),
        (
            "bjakcareer",
            "Have you used Python professionally?",
            "picks Yes",
        ),
        ("instacart", "Do you have at least five years", "picks Yes"),
        (
            "jobs/8131333",
            "Do you have at least 6 months of experience",
            "picks Yes",
        ),
        (
            "instacart",
            "Do you have a degree in a technology discipline",
            "asks a model",
        ),
        (
            "NielsenIQ",
            "Have you worked with Nielsen in the past",
            "asks a model",
        ),
        (
            "convera",
            "Are you ServiceNow Certified System",
            "asks a model",
        ),
    ])
}

#[test]
fn a_question_on_a_level_of_skill_or_on_years_of_experience_is_a_threshold() -> Outcome {
    let forms = forms()?;
    for (source, starts, is_one) in [
        ("BoschGroup", "How many years of hands-on experience", true),
        ("fortanix", "On a scale of 1 to 10, how proficient", true),
        ("palantir", "How many years of relevant, post college", true),
        ("convera", "How many years of experience do you have", true),
        ("hpe", "I have United States government", false),
        ("turing", "How was your experience on this website", false),
        ("instacart", "Do you have a degree", false),
    ] {
        let (_, read) = asked(&forms, source, starts)?;
        let label = Said::new(&read.field.label);
        assert_eq!(is_threshold(&label), is_one, "{source}: {starts}");
    }
    Ok(())
}

#[derive(Deserialize)]
struct Reading {
    source: String,
    fields: Vec<Field>,
}

#[test]
fn r11_30_on_7_recorded_forms_each_date_gets_what_its_group_asks_for() -> Outcome {
    let readings = include_str!("../../../../../fixtures/apply/jotform-readings.json");
    let readings: Vec<Reading> = serde_json::from_str(readings)?;
    let mut forms = Vec::new();
    for Reading { source, fields } in readings {
        let id = source.rsplit('/').next().unwrap_or_default().to_owned();
        let read = read_in_order(fields).into_iter();
        let texts =
            read.filter(|(_, one)| matches!(one.control, Control::Text | Control::LongText));
        forms.extend(texts.map(|(_, field)| (id.clone(), field)));
    }
    let me = known_well();
    let unsaid_on = |day| {
        let mut me = known_well();
        me.facts.notice = None;
        me.today = [2026, 12, day];
        me
    };
    let [unsaid, tomorrow] = [25, 26].map(unsaid_on);
    let dated = forms
        .iter()
        .filter(|(_, field)| says(&unsaid, field, &[]) != says(&tomorrow, field, &[]));
    let dated: Vec<_> = dated
        .map(|(id, one)| [id, &one.section, &one.within, &one.label].map(String::as_str))
        .collect();
    let named = [
        "261665564731059",
        "CDL Driver Application",
        "Today's Date",
        "Date",
    ];
    assert_eq!(dated, [named]);

    let start = ["writes 24 January 2027", "asks the candidate"];
    let in_us = ["writes 01/24/2027", "asks the candidate"];
    let private = ["asks the candidate"; 2];
    let unknown = ["asks a model"; 2];
    for (id, section, within, expected) in [
        ("240984503967165", "", "Available start date:", start),
        ("240984503967165", "Experience 1", "Date started", unknown),
        ("240984503967165", "Experience 1", "Date ended", unknown),
        ("252054690935158", "", "Earliest Possible Start Date", start),
        (
            "262155971495063",
            "Applicant Information",
            "Date of Birth",
            private,
        ),
        (
            "262155971495063",
            "Eligibility and Availability",
            "Available start date",
            start,
        ),
        (
            "230987663193064",
            "Available Positions & Job Descriptions",
            "Available Start Date",
            in_us,
        ),
        (
            "261665564731059",
            "Driver Information",
            "Date of Birth",
            private,
        ),
        (
            "261665564731059",
            "Driver Information",
            "License Expiration",
            unknown,
        ),
        (
            "91694358314161",
            "Driver's License Request Form",
            "Date of Birth",
            private,
        ),
        (
            "91694358314161",
            "Driver's License Request Form",
            "Date of Expiration",
            unknown,
        ),
        (
            "242356519912056",
            "General Information",
            "On what date are you available to begin work?",
            start,
        ),
        ("242356519912056", "Military Service", "From:", unknown),
        ("242356519912056", "Military Service", "To:", unknown),
    ] {
        let mut fields = forms.iter().filter(|(of, one)| {
            [of, &one.section, &one.within, &one.label] == [id, section, within, "Date"]
        });
        let (_, field) = fields.next().ok_or(within)?;
        let must = Field {
            required: true,
            ..field.clone()
        };
        let given = [&me, &unsaid].map(|me| says(me, &must, &[]));
        assert_eq!(given, expected, "{id} {section} {within}");
    }
    Ok(())
}
