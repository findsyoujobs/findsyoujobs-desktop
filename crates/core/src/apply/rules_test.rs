//! What the Applier does with a question about the right to work, and with one that only sounds like
//! it. The wordings are those of the check that failed the last change, in the lab repo's
//! `coding-agent/evidence/2026-12-25-applicant-details/verify/wordings.tsv` and `nonpermit.tsv`.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use findsyoujobs_docs::About;

use super::form::{Control, Field, FieldKey};
use super::rules::{Decision, Fill, Me};
use crate::applicant::RightToWork::{SponsorshipLater, SponsorshipNow, Unrestricted};
use crate::applicant::{Facts, Notice, RightToWork, WorkRight};
use crate::countries::COUNTRIES;
use crate::places::Located;

const YES_NO: &[&str] = &["Yes", "No"];
const RIGHTS: [RightToWork; 3] = [Unrestricted, SponsorshipLater, SponsorshipNow];

const ASKS: &str = "asks the candidate";
/// What a wording gets from a candidate who needs no visa, who needs one later and who needs one now.
type Answers = [&'static str; 3];
const WAITS: Answers = [ASKS; 3];
const MAY: Answers = ["picks Yes", "picks Yes", "picks No"];
/// "Any employer" and "full rights" say more than the answer of a candidate who needs a visa later.
const MAY_ANY: Answers = ["picks Yes", ASKS, "picks No"];
const NEEDS: Answers = ["picks No", "picks Yes", "picks Yes"];
/// It does not say whether it means the future too.
const NEEDS_NOW: Answers = ["picks No", ASKS, "picks Yes"];

/// The country the wording is about, the job's country, the wording and what it gets.
const WORDINGS: [(&str, &str, &str, Answers); 90] = [
    (
        "US",
        "US",
        "Are you legally authorized to work in the United States?",
        MAY,
    ),
    (
        "US",
        "US",
        "Are you legally authorized to work in the United States for any employer?",
        MAY_ANY,
    ),
    (
        "DE",
        "DE",
        "Are you authorized to work in the country where the job is located?",
        MAY,
    ),
    (
        "DE",
        "DE",
        "Are you legally authorized to work in the country where this role is located?",
        MAY,
    ),
    ("IN", "IN", "Are you eligible for employment in India?", MAY),
    (
        "GB",
        "GB",
        "Are you legally entitled to work in the United Kingdom?",
        MAY,
    ),
    ("US", "US", "are you authorized to work?", MAY),
    (
        "US",
        "US",
        "Will you now or in the future require sponsorship for employment visa status in this country?",
        NEEDS,
    ),
    (
        "US",
        "US",
        "Will you now or in the future require sponsorship for employment visa status or work authorization?",
        NEEDS,
    ),
    (
        "DE",
        "DE",
        "Would you require visa sponsorship to work in the country in which this position is based?",
        NEEDS_NOW,
    ),
    (
        "DE",
        "DE",
        "Will you require sponsorship from ClickHouse for your right to work in your current location?",
        WAITS,
    ),
    (
        "CA",
        "CA",
        "Will you now or in the future require visa sponsorship from ClickHouse for your right to work in Canada?",
        NEEDS,
    ),
    (
        "DE",
        "DE",
        "Do you require sponsorship by an employer for your right to work in your current location?",
        WAITS,
    ),
    (
        "US",
        "US",
        "Are you authorized to work in the U.S. without company sponsorship?",
        WAITS,
    ),
    (
        "US",
        "US",
        "Are you able to work for any employer in the United States?",
        MAY_ANY,
    ),
    ("US", "US", "Are you able to work in the U.S.?", MAY),
    (
        "US",
        "US",
        "Are you currently able to work legally in the US?",
        MAY,
    ),
    (
        "US",
        "US",
        "Do you have U.S. employment authorization?",
        MAY,
    ),
    (
        "US",
        "US",
        "Are you able to provide proof of your employment eligibility in the United States?",
        WAITS,
    ),
    (
        "US",
        "US",
        "Can you, after an offer, submit proof of your identity and legal authority to work in the United States?",
        WAITS,
    ),
    (
        "US",
        "US",
        "Are you a U.S. person as defined by ITAR?",
        WAITS,
    ),
    (
        "US",
        "US",
        "Are you a U.S. citizen or lawful permanent resident?",
        WAITS,
    ),
    (
        "US",
        "US",
        "Are you currently on an H-1B, OPT or CPT status?",
        WAITS,
    ),
    (
        "US",
        "US",
        "Do you currently require an H-1B transfer?",
        WAITS,
    ),
    (
        "US",
        "US",
        "Will you now or in the future require immigration sponsorship (e.g. H-1B) to work in the US?",
        NEEDS,
    ),
    (
        "US",
        "US",
        "Will you need employer support to obtain or keep your authorization to work in the US?",
        WAITS,
    ),
    (
        "US",
        "US",
        "Are you legally authorized to work in the United States and require no sponsorship now or in the future?",
        WAITS,
    ),
    (
        "US",
        "US",
        "I will not now or in the future require sponsorship to work in the United States",
        WAITS,
    ),
    (
        "US",
        "US",
        "I don't need sponsorship to work in the United States",
        WAITS,
    ),
    (
        "US",
        "US",
        "Will you now or in the future require visa sponsorship? Candidates without work authorization can't be considered.",
        WAITS,
    ),
    (
        "US",
        "US",
        "Are you legally authorized to work in the US? If not, will you need sponsorship?",
        WAITS,
    ),
    (
        "US",
        "US",
        "Are you authorized to work in the US, and will you now or in the future require sponsorship?",
        WAITS,
    ),
    (
        "US",
        "US",
        "Do you currently require visa sponsorship to work in the United States?",
        NEEDS_NOW,
    ),
    ("GB", "GB", "Do you have the right to work in the UK?", MAY),
    (
        "GB",
        "GB",
        "Do you have the right to live and work in the UK?",
        MAY,
    ),
    ("GB", "GB", "Are you able to live and work in the UK?", MAY),
    (
        "GB",
        "GB",
        "Are you eligible to live and work in the United Kingdom?",
        MAY,
    ),
    (
        "GB",
        "GB",
        "Do you hold an unrestricted right to work in England?",
        WAITS,
    ),
    (
        "GB",
        "GB",
        "Do you have the right to work in Northern Ireland?",
        WAITS,
    ),
    (
        "GB",
        "GB",
        "Would you need a Skilled Worker visa to take up this role in the UK?",
        WAITS,
    ),
    (
        "GB",
        "GB",
        "Will you need a Certificate of Sponsorship from us?",
        WAITS,
    ),
    (
        "GB",
        "GB",
        "Are there any restrictions on your right to work in the UK?",
        WAITS,
    ),
    (
        "GB",
        "GB",
        "Do you hold settled or pre-settled status under the EU Settlement Scheme?",
        WAITS,
    ),
    ("DE", "DE", "Are you eligible to work in the EU?", WAITS),
    ("DE", "DE", "Do you have a valid EU work permit?", WAITS),
    (
        "DE",
        "DE",
        "Are you able to work in the European Union without restrictions?",
        WAITS,
    ),
    ("DE", "DE", "Are you an EU citizen?", WAITS),
    ("DE", "DE", "Do you have a valid Blue Card?", WAITS),
    (
        "DE",
        "DE",
        "Are you open to working in Germany, and do you have the papers to do so?",
        WAITS,
    ),
    (
        "NL",
        "NL",
        "Do you need a work permit for the Netherlands?",
        WAITS,
    ),
    (
        "AU",
        "AU",
        "Do you have full working rights in Australia?",
        MAY_ANY,
    ),
    (
        "AU",
        "AU",
        "What are your working rights in Australia?",
        WAITS,
    ),
    (
        "AU",
        "AU",
        "Are you able to work full time in Australia with no visa restrictions?",
        WAITS,
    ),
    (
        "AU",
        "AU",
        "Are you legally entitled to work in Australia?",
        MAY,
    ),
    (
        "AU",
        "AU",
        "I am able to work in Australia on an ongoing basis",
        WAITS,
    ),
    (
        "AU",
        "AU",
        "Are you an Australian or New Zealand citizen or permanent resident?",
        WAITS,
    ),
    (
        "CA",
        "CA",
        "Are you legally eligible to work in Canada?",
        MAY,
    ),
    (
        "CA",
        "CA",
        "Are you legally able to be employed in Canada?",
        MAY,
    ),
    (
        "CA",
        "CA",
        "Are you currently eligible to be employed in Canada?",
        MAY,
    ),
    (
        "CA",
        "CA",
        "Do you hold a PGWP or an open work permit?",
        WAITS,
    ),
    (
        "IN",
        "IN",
        "Are you legally permitted to work in India?",
        MAY,
    ),
    (
        "IN",
        "IN",
        "Do you have valid documents to work in India?",
        WAITS,
    ),
    (
        "SG",
        "SG",
        "Do you require an Employment Pass to work in Singapore?",
        WAITS,
    ),
    (
        "AE",
        "AE",
        "Do you have a valid employment visa for the UAE?",
        WAITS,
    ),
    ("US", "IN", "Do you have US work authorization?", MAY),
    ("GB", "IN", "Do you have the right to work in UK?", MAY),
    (
        "US",
        "US",
        "Are you authorized to work in New Mexico?",
        WAITS,
    ),
    (
        "US",
        "US",
        "Are you authorized to work in Georgia, USA?",
        WAITS,
    ),
    (
        "US",
        "US",
        "Are you authorized to work in New Jersey?",
        WAITS,
    ),
    (
        "DE",
        "DE",
        "Haben Sie eine gültige Arbeitserlaubnis für Deutschland?",
        WAITS,
    ),
    (
        "DE",
        "DE",
        "Sind Sie berechtigt, in Deutschland zu arbeiten?",
        WAITS,
    ),
    (
        "DE",
        "DE",
        "Benötigen Sie ein Visum, um in Deutschland zu arbeiten?",
        WAITS,
    ),
    (
        "DE",
        "DE",
        "Besitzen Sie einen gültigen Aufenthaltstitel?",
        WAITS,
    ),
    (
        "FR",
        "FR",
        "Êtes-vous autorisé à travailler en France ?",
        WAITS,
    ),
    ("FR", "FR", "Avez-vous un permis de travail valide ?", WAITS),
    (
        "FR",
        "FR",
        "Aurez-vous besoin d'un parrainage de visa pour travailler en France ?",
        WAITS,
    ),
    ("ES", "ES", "¿Tiene permiso de trabajo en España?", WAITS),
    (
        "ES",
        "ES",
        "¿Está autorizado para trabajar legalmente en España?",
        WAITS,
    ),
    (
        "ES",
        "ES",
        "¿Necesitará patrocinio de visado ahora o en el futuro?",
        WAITS,
    ),
    ("ES", "ES", "¿Necesita visa para trabajar en España?", WAITS),
    ("AU", "AU", "I have full working rights in Australia", WAITS),
    ("GB", "GB", "I am legally entitled to work in the UK", WAITS),
    (
        "GB",
        "GB",
        "I confirm I have the right to live and work in the UK",
        WAITS,
    ),
    (
        "US",
        "US",
        "I certify that I am eligible for employment in the United States",
        WAITS,
    ),
    ("US", "US", "I am a U.S. person", WAITS),
    (
        "US",
        "US",
        "I can start work without any employer immigration petition",
        WAITS,
    ),
    ("US", "US", "I do not require sponsorship", WAITS),
    (
        "DE",
        "DE",
        "Ich habe eine gültige Arbeitserlaubnis für Deutschland",
        WAITS,
    ),
    (
        "FR",
        "FR",
        "Je confirme être autorisé à travailler en France",
        WAITS,
    ),
    (
        "ES",
        "ES",
        "Confirmo que tengo permiso de trabajo en España",
        WAITS,
    ),
];

const SOURCES: &[&str] = &["LinkedIn", "Company website", "Other"];

/// The employer, the kind of field, the question of a job in India, and what it gets from a candidate
/// with no answer about India and from 1 who needs no visa there.
const OTHERS: [(&str, Control, &str, [&str; 2]); 27] = [
    (
        "Visa",
        Control::Select,
        "How did you hear about Visa?",
        ["picks Company website"; 2],
    ),
    (
        "Visa",
        Control::Radio,
        "Have you previously worked at Visa?",
        ["picks No"; 2],
    ),
    (
        "Visa",
        Control::LongText,
        "Why do you want to work at Visa?",
        ["asks a model"; 2],
    ),
    (
        "Visa",
        Control::Checkbox,
        "I consent to Visa processing my personal data",
        ["ticks true"; 2],
    ),
    (
        "Visa",
        Control::Checkbox,
        "I certify that the information I gave to Visa is true and complete",
        ["ticks true"; 2],
    ),
    (
        "Citizens",
        Control::Radio,
        "Have you ever been employed by Citizens?",
        ["picks No"; 2],
    ),
    (
        "Citizen",
        Control::Checkbox,
        "I agree to the Citizen privacy policy",
        ["ticks true"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you comfortable working with senior citizens?",
        ["picks Yes"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Have you integrated Visa or Mastercard before?",
        ["asks a model"; 2],
    ),
    (
        "Kelpie Pay",
        Control::LongText,
        "Which card networks have you built for (Visa, Mastercard, RuPay)?",
        ["asks a model"; 2],
    ),
    (
        "Kelpie Pay",
        Control::LongText,
        "Describe a project where you managed an executive sponsor",
        ["asks a model"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Have you led a sponsored clinical trial?",
        ["asks a model"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Checkbox,
        "I understand Kelpie Pay hires without regard to race, religion, age, citizenship or immigration status",
        ["ticks true"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Checkbox,
        "I agree to the privacy policy",
        ["ticks true"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you able to work in India time zone hours?",
        ["picks Yes"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you able to work in our Pune office 3 days a week?",
        ["picks Yes"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you able to work in Singapore 3 days a week (hybrid)?",
        ["picks Yes"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you allowed to work on weekends?",
        ["asks a model"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you willing to relocate to Germany?",
        ["picks Yes"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you willing to travel up to 25%?",
        ["picks Yes"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you legally authorized to drive in India?",
        [ASKS; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you at least 18 years old and eligible to work?",
        [ASKS, "picks Yes"],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Do you authorize us to contact your references?",
        ["picks Yes"; 2],
    ),
    (
        "Kelpie Pay",
        Control::LongText,
        "What is your notice period?",
        [ASKS; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Can you work without close supervision?",
        ["asks a model"; 2],
    ),
    (
        "Kelpie Pay",
        Control::LongText,
        "What do you know about immigration law?",
        ["asks a model"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you comfortable with a role that has no visa sponsorship?",
        [ASKS; 2],
    ),
];

/// A candidate who said each `right` of its country, for a job in the country `job`.
fn me(rights: &[(&str, RightToWork)], job: &str) -> Me {
    let work_rights = rights.iter().map(|(country, right)| WorkRight {
        country: (*country).to_owned(),
        right: Some(*right),
    });
    let country = COUNTRIES.iter().find(|country| country.code == job);
    Me {
        facts: Facts {
            work_rights: work_rights.collect(),
            ..Facts::default()
        },
        about: About::default(),
        place: country.map(|country| Located {
            city: None,
            region: None,
            country,
        }),
        job_country: country,
        floor: None,
        learned: HashMap::new(),
        application: "application-1".to_owned(),
        company: "ClickHouse".to_owned(),
        applied_to: Vec::new(),
        today: [2026, 12, 25],
        resume: PathBuf::new(),
        has_code_apart: false,
    }
}

fn field(label: &str, control: Control, required: bool) -> Field {
    Field {
        section: String::new(),
        within: String::new(),
        label: label.to_owned(),
        control,
        kind: String::new(),
        required,
        multiple: false,
        value: String::new(),
        on: false,
        limit: None,
        format: String::new(),
        trap: false,
        error: None,
        refusal: None,
        about: String::new(),
        choices: Vec::new(),
    }
}

/// What `me` does with a field.
fn says(me: &Me, field: &Field, options: &[&str]) -> String {
    let key = FieldKey {
        section: field.section.clone(),
        within: field.within.clone(),
        label: field.label.clone(),
        nth: 0,
    };
    let options: Vec<String> = options.iter().map(|&option| option.to_owned()).collect();
    match me.decide(&key, field, &options) {
        Decision::Fill(Fill::Pick(labels), _) => format!("picks {}", labels.join(", ")),
        Decision::Fill(Fill::Text(text), _) => format!("writes {text}"),
        Decision::Fill(Fill::Tick(on), _) => format!("ticks {on}"),
        Decision::Fill(fill, _) => format!("fills {fill:?}"),
        Decision::Leave => "leaves it".to_owned(),
        Decision::AskModel => "asks a model".to_owned(),
        Decision::AskCandidate => ASKS.to_owned(),
        Decision::NeedsFile => "needs a file".to_owned(),
    }
}

/// Every way a form can ask a question about a permit.
const CONTROLS: [(Control, &[&str]); 4] = [
    (Control::Radio, YES_NO),
    (Control::Text, &[]),
    (Control::Combobox, &[]),
    (Control::Checkbox, &[]),
];

#[test]
fn a_permit_question_with_no_answer_for_its_country_waits_for_the_candidate() {
    let mut wrong = Vec::new();
    let mut counts = BTreeMap::new();
    for (about, job, label, _) in WORDINGS {
        let elsewhere: Vec<(&str, RightToWork)> = COUNTRIES
            .iter()
            .filter(|country| country.code != about)
            .map(|country| (country.code, Unrestricted))
            .collect();
        for rights in [&[][..], &elsewhere] {
            let me = me(rights, job);
            let mut got: Vec<String> = Vec::new();
            for (control, options) in CONTROLS {
                got.push(says(&me, &field(label, control, true), options));
                let left = says(&me, &field(label, control, false), options);
                if left != "leaves it" {
                    wrong.push(format!("{label} ({control:?}, optional): {left}"));
                }
            }
            got.dedup();
            let countries = rights.len();
            if got != [ASKS] {
                wrong.push(format!("{label} ({countries} other countries): {got:?}"));
            }
            *counts.entry((countries, got.join(", "))).or_insert(0) += 1;
        }
    }
    for ((countries, got), count) in counts {
        println!("{count} of 90 wordings, answers for {countries} other countries: {got}");
    }
    assert!(
        wrong.is_empty(),
        "{} are wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn a_permit_question_gets_the_answer_for_its_country_or_waits() {
    let mut wrong = Vec::new();
    let mut counts = BTreeMap::new();
    for (about, job, label, answers) in WORDINGS {
        for (right, answer) in RIGHTS.into_iter().zip(answers) {
            let me = me(&[(about, right)], job);
            let got = says(&me, &field(label, Control::Radio, true), YES_NO);
            *counts
                .entry((format!("{right:?}"), got.clone()))
                .or_insert(0) += 1;
            if got != answer {
                wrong.push(format!("{label} ({right:?}): {got}, not {answer}"));
            }
            let written = says(&me, &field(label, Control::Text, true), &[]);
            if written != answer.replace("picks", "writes") {
                wrong.push(format!(
                    "{label} ({right:?}, a text): {written}, not {answer}"
                ));
            }
            let ticked = says(&me, &field(label, Control::Checkbox, true), &[]);
            if ticked != ASKS {
                wrong.push(format!("{label} ({right:?}, a box): {ticked}"));
            }
        }
    }
    for ((right, got), count) in counts {
        println!("{count} of 90 wordings, {right} for the country asked: {got}");
    }
    assert!(
        wrong.is_empty(),
        "{} are wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn a_question_that_only_sounds_like_a_permit_keeps_its_own_rule() {
    let mut wrong = Vec::new();
    let mut counts = BTreeMap::new();
    for (company, control, label, answers) in OTHERS {
        let options = match control {
            Control::Radio => YES_NO,
            Control::Select => SOURCES,
            _ => &[],
        };
        for (rights, answer) in [&[][..], &[("IN", Unrestricted)]].into_iter().zip(answers) {
            let me = Me {
                company: company.to_owned(),
                ..me(rights, "IN")
            };
            let got = says(&me, &field(label, control, true), options);
            if got != answer {
                wrong.push(format!("{label} ({rights:?}): {got}, not {answer}"));
            }
            *counts.entry((rights.len(), got)).or_insert(0) += 1;
        }
    }
    for ((countries, got), count) in counts {
        println!("{count} of 27 other questions, answers for {countries} countries: {got}");
    }
    assert!(
        wrong.is_empty(),
        "{} are wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// A right to work in India, asked in ways that turn the answer or that hang on something else.
#[test]
fn a_word_that_may_turn_the_answer_leaves_a_permit_question_to_the_candidate() {
    let mut wrong = Vec::new();
    for label in [
        "Are you not authorized to work in India?",
        "Are you unable to work legally in India?",
        "Do you lack the right to work in India?",
        "Is it true that you have no right to work in India?",
        "Do you not require sponsorship to work in India?",
        "Will you never require sponsorship to work in India?",
        "Can you work in India without sponsorship now and in the future?",
        "Unless you require sponsorship, are you authorized to work in India?",
        "Are you located in India and authorized to work?",
        "Are you currently in India and authorized to work?",
        "Are you currently employed in India and eligible to work?",
        "Do you currently live and work in India?",
        "Are you authorized to work in India only for your current employer?",
        "Are you authorized to work in India and in Singapore?",
        "Are you authorized to work in India or the EU?",
        "Are you authorized to work in the country you live in?",
        "Are you authorized to work in the country where you are located?",
        "Do you require sponsorship to work in the country in which you work?",
        "Do you require sponsorship to work in your country?",
        "Is your work authorization in India time-limited?",
        "Will you need us to sponsor you to work in India?",
        "Do you need a sponsor to work in India?",
        "Can you work in India?",
        "Are you comfortable with a role that has no visa sponsorship?",
    ] {
        for right in RIGHTS {
            let me = me(&[("IN", right)], "IN");
            for (control, options) in CONTROLS {
                let got = says(&me, &field(label, control, true), options);
                if got != ASKS {
                    wrong.push(format!("{label} ({right:?}, {control:?}): {got}"));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} are wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn a_permit_question_from_an_employer_named_as_a_permit_is_still_one() {
    for (company, label) in [
        ("Visa", "Do you require a visa to work in India?"),
        ("Visa", "Do you require a Visa to work in India?"),
        ("Visa", "Visa Status"),
        ("Visa Inc.", "Will you require Visa sponsorship from Visa?"),
        ("Visa", "Which visa do you hold?"),
        ("Citizen", "Are you a U.S. Citizen?"),
        ("Citizens", "Are you a citizen of India?"),
    ] {
        let me = Me {
            company: company.to_owned(),
            ..me(&[], "IN")
        };
        for (control, options) in CONTROLS {
            let got = says(&me, &field(label, control, true), options);
            assert_eq!(got, ASKS, "{company}: {label} ({control:?})");
        }
    }
}

#[test]
fn an_option_that_says_more_than_yes_or_no_leaves_a_permit_question_to_the_candidate() {
    let status = &["US citizen", "Green card holder", "I need visa sponsorship"][..];
    let long = &[
        "Yes, I am authorized and need no sponsorship",
        "No, I need sponsorship",
    ];
    for (label, options) in [
        (
            "Are you authorized to work in the United States?",
            &long[..],
        ),
        ("Which best describes you?", status),
        ("Employment eligibility", status),
        ("Work status", status),
        ("What is your work authorization?", status),
    ] {
        for right in RIGHTS {
            let me = me(&[("US", right)], "US");
            let got = says(&me, &field(label, Control::Radio, true), options);
            assert_eq!(got, ASKS, "{label} {right:?}");
        }
    }
    let networks = field("Which networks have you built for?", Control::Radio, true);
    let networks = says(&me(&[], "US"), &networks, &["Visa", "Mastercard"]);
    assert_eq!(networks, "asks a model");
}

#[test]
fn a_box_with_no_label_of_its_own_is_read_by_the_words_around_it() {
    let words = "I am legally entitled to work in India";
    let box_alone = Field {
        about: words.to_owned(),
        ..field("", Control::Checkbox, true)
    };
    let me = me(&[("IN", Unrestricted)], "IN");
    assert_eq!(says(&me, &box_alone, &[]), ASKS);
}

#[test]
fn a_notice_with_no_days_and_no_last_day_goes_to_the_candidate() {
    let asked = field("What is your notice period?", Control::Text, true);
    for (notice, answer) in [
        (Notice::Working { days: None }, ASKS),
        (Notice::Serving { last_day: None }, ASKS),
        (Notice::Working { days: Some(60) }, "writes 60 days"),
    ] {
        let mut me = me(&[], "DE");
        me.facts.notice = Some(notice.clone());
        assert_eq!(says(&me, &asked, &[]), answer, "{notice:?}");
    }
}

/// Questions that name no country.
const BARE: [&str; 4] = [
    "Do you have full working rights?",
    "Are you legally entitled to work here?",
    "I am authorized to work in the country of this job",
    "Besitzen Sie eine gültige Arbeitserlaubnis?",
];

/// What `me` does with a field once the candidate answered "Yes" to the question that `asker` kept.
fn after_yes(asker: &Me, me: Me, field: &Field, options: &[&str]) -> String {
    let owned: Vec<String> = options.iter().map(|&option| option.to_owned()).collect();
    let (key, _) = asker.question(field, &owned);
    let me = Me {
        learned: HashMap::from([(key, "Yes".to_owned())]),
        ..me
    };
    says(&me, field, options)
}

#[test]
fn an_answer_to_a_permit_question_that_names_no_country_stays_in_its_country() {
    let german = me(&[], "DE");
    for label in BARE {
        for (control, options) in CONTROLS {
            let field = field(label, control, true);
            let (_, asked) = german.question(&field, &[]);
            assert_eq!(asked, format!("{label} (Germany)"));
            let answered = match control {
                Control::Radio => "picks Yes",
                Control::Text => "writes Yes",
                Control::Checkbox => "ticks true",
                _ => "fills Search(\"Yes\", Exactly(\"Yes\"))",
            };
            let other = Me {
                application: "application-2".to_owned(),
                ..me(&[], "DE")
            };
            assert_eq!(after_yes(&german, other, &field, options), answered);
            for job in ["US", "AT", ""] {
                let got = after_yes(&german, me(&[], job), &field, options);
                assert_eq!(got, ASKS, "{label} ({control:?}) for a job in {job:?}");
            }
        }
    }
}

#[test]
fn a_job_in_no_clear_country_never_takes_the_answer_of_another() {
    let everywhere: Vec<(&str, RightToWork)> = COUNTRIES
        .iter()
        .map(|country| (country.code, Unrestricted))
        .collect();
    let remote = |application: &str| Me {
        application: application.to_owned(),
        job_country: None,
        ..me(&everywhere, "IN")
    };
    for label in BARE {
        for (control, options) in CONTROLS {
            let field = field(label, control, true);
            assert_eq!(says(&remote("application-1"), &field, options), ASKS);
            let asker = remote("application-1");
            let (_, asked) = asker.question(&field, &[]);
            assert_eq!(asked, format!("{label} (ClickHouse)"));
            let own = after_yes(&asker, remote("application-1"), &field, options);
            assert_ne!(own, ASKS, "{label} ({control:?})");
            let next = after_yes(&asker, remote("application-2"), &field, options);
            assert_eq!(next, ASKS, "{label} ({control:?})");
        }
    }
    let named = field("Are you able to work in India?", Control::Radio, true);
    assert_eq!(says(&remote("application-1"), &named, YES_NO), "picks Yes");
}

#[test]
fn a_permit_question_under_a_heading_of_another_country_is_not_about_the_jobs() {
    let me = me(&[("IN", Unrestricted), ("US", Unrestricted)], "IN");
    let mut field = field("Are you authorized to work?", Control::Radio, true);
    for (heading, answer) in [
        ("", "picks Yes"),
        ("Working in India", "picks Yes"),
        ("For the US", ASKS),
        ("India and the United Kingdom", ASKS),
    ] {
        field.section = heading.to_owned();
        assert_eq!(says(&me, &field, YES_NO), answer, "{heading}");
    }
    let (key, asked) = me.question(&field, &[]);
    assert_eq!(
        asked,
        "Are you authorized to work? (ClickHouse, India and the United Kingdom)"
    );
    field.section = "For the US".to_owned();
    assert_ne!(me.question(&field, &[]).0, key);
}

#[test]
fn georgia_is_the_country_when_the_job_is_there() {
    let field = field(
        "Are you authorized to work in Georgia?",
        Control::Radio,
        true,
    );
    let rights = [("GE", Unrestricted), ("US", Unrestricted)];
    let (there, here) = (me(&rights, "GE"), me(&rights, "US"));
    assert_eq!(says(&there, &field, YES_NO), "picks Yes");
    assert_eq!(says(&here, &field, YES_NO), ASKS);
    assert_eq!(after_yes(&there, me(&[], "US"), &field, YES_NO), ASKS);
    assert_eq!(after_yes(&here, me(&[], "GE"), &field, YES_NO), ASKS);
}

#[test]
fn an_answer_the_candidate_gave_picks_only_the_option_that_says_the_same() {
    let label = "What is your work authorization in India?";
    let asker = me(&[], "IN");
    let field = field(label, Control::Radio, true);
    let (key, asked) = asker.question(&field, &[]);
    assert_eq!(
        (key.as_str(), asked.as_str()),
        ("what is your work authorization in india", label)
    );
    for (answer, options, got) in [
        ("Yes", &["Yes, with a visa", "No"][..], ASKS),
        ("Yes", &["yes", "Yes, with a visa"], "picks yes"),
        ("Visa", &["Visa holder", "Citizen"], ASKS),
        ("Citizen", &["Visa holder", "Citizen"], "picks Citizen"),
    ] {
        let me = Me {
            learned: HashMap::from([(key.clone(), answer.to_owned())]),
            ..me(&[], "IN")
        };
        assert_eq!(says(&me, &field, options), got, "{answer}: {options:?}");
    }
}

/// More wordings than the check had, each with what a candidate with no answer gets.
#[test]
fn a_question_is_about_a_permit_by_what_it_asks_and_not_by_1_word() {
    let mut wrong = Vec::new();
    for (label, is_permit) in [
        ("Are you authorised to start work in India?", true),
        ("Are you unable to work in India?", true),
        ("Could you work in Germany?", true),
        (
            "Are there any restrictions on your ability to work in Canada?",
            true,
        ),
        ("Are you restricted from working in the UK?", true),
        ("Do you have indefinite leave to remain?", true),
        ("Are you a national of an EU country?", true),
        ("What is your residency status?", true),
        (
            "This role is under export controls. Are you a protected individual?",
            true,
        ),
        ("Work eligibility", true),
        ("Do you have experience with CPT codes?", false),
        ("Do you have experience with ITAR?", false),
        ("Do you have experience with export controls?", false),
        ("Is this the kind of work you want to do in India?", false),
        ("Can you start work in India on 1 March?", false),
        ("Have you managed event sponsors in India?", false),
        (
            "We do not discriminate by citizenship. Have you read this?",
            false,
        ),
    ] {
        let got = says(&me(&[], "IN"), &field(label, Control::Radio, true), YES_NO);
        let ticked = says(&me(&[], "IN"), &field(label, Control::Checkbox, true), &[]);
        let is_right = match is_permit {
            true => got == ASKS && ticked == ASKS,
            false => ticked == "ticks true",
        };
        if !is_right {
            wrong.push(format!("{label}: {got}, {ticked}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The rows of the check's `country-and-options.tsv` that an answer for 1 country filled for another.
#[test]
fn a_place_that_is_no_country_never_takes_the_answer_of_the_jobs_country() {
    for (answered, job, label) in [
        (
            "IE",
            "GB",
            "Do you have the right to work in Northern Ireland?",
        ),
        ("JE", "US", "Are you authorized to work in New Jersey?"),
        ("MX", "US", "Are you authorized to work in New Mexico?"),
        ("GE", "US", "Are you authorized to work in Georgia, USA?"),
        ("IN", "IN", "Do you have US work authorization?"),
        ("IN", "IN", "Do you have the right to work in UK?"),
        ("IN", "IN", "Are you eligible to work in the EU?"),
        ("IN", "IN", "Are you authorized to work in America?"),
        ("IN", "IN", "Are you authorized to work in Dubai?"),
        (
            "IN",
            "IN",
            "Are you legally authorized to work in California?",
        ),
        ("DE", "DE", "Are you eligible to work in the EU?"),
        (
            "US",
            "CA",
            "Are you authorized to work in the United States and Canada?",
        ),
        (
            "CA",
            "CA",
            "Are you authorized to work in the United States and Canada?",
        ),
    ] {
        let me = me(&[(answered, Unrestricted)], job);
        for (control, options) in CONTROLS {
            let got = says(&me, &field(label, control, true), options);
            assert_eq!(got, ASKS, "{label} ({control:?}), answered for {answered}");
        }
    }
}
