//! What the rules say to fields of real forms, as the app read them
//! (`fixtures/apply/PROVENANCE.md`).

use std::error::Error;

use serde::Deserialize;

use super::tests::{me, says};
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

/// Checks what the app says to each question, which starts with the given words, on the form of
/// `source`.
fn each_gets(questions: &[(&str, &str, &str)]) -> Outcome {
    let forms = forms()?;
    let mut given = Vec::new();
    for (source, starts, _) in questions {
        let mut reads = forms
            .iter()
            .filter(|form| form.source.contains(source))
            .flat_map(|form| form.fields.iter().map(move |read| (form, read)))
            .filter(|(_, read)| read.field.label.starts_with(starts));
        let (form, read) = reads.next().ok_or(format!("{source} asks no {starts}"))?;
        let me = Me {
            company: form.company.clone(),
            facts: Facts {
                notice: Some(Notice::Working { days: Some(30) }),
                ..Facts::default()
            },
            ..me(None, "IN")
        };
        let options: Vec<&str> = read.options.iter().map(String::as_str).collect();
        given.push((*source, *starts, says(&me, &read.field, &options)));
    }
    let wanted = questions.iter();
    let wanted: Vec<_> = wanted
        .map(|(source, starts, answer)| (*source, *starts, (*answer).to_owned()))
        .collect();
    assert_eq!(given, wanted);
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
        ("pwc", "How much notice must you provide", "writes 30 days"),
        (
            "yipitdata",
            "When is the earliest you can start",
            "writes 30 days",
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
            "asks a model",
        ),
        ("zocdoc", "Have you used AI-powered tools", "asks a model"),
        (
            "jobs/5391016008",
            "Have you built or deployed an application using LLMs",
            "asks a model",
        ),
    ])
}
