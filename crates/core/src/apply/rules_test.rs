//! What the Applier does with a question about the right to work, and with one that only sounds like
//! it. `fixtures/apply/permit-questions.txt` holds the 276 questions of the 2 checks that failed this
//! code before, each with what it gets. They stand in the lab repo's `coding-agent/evidence/`, in
//! `2026-12-25-applicant-details/verify/` and `2026-12-26-sri-83-verify/`.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use findsyoujobs_docs::About;

use super::form::{Control, Field, FieldKey};
use super::permit::is_permit;
use super::rules::{Decision, Fill, Me};
use crate::applicant::RightToWork::{SponsorshipNow, Unrestricted};
use crate::applicant::{Facts, Notice, RIGHTS, RightToWork, WorkRight, country_of_right};
use crate::countries::COUNTRIES;
use crate::error::CoreError;
use crate::places::{self, Located};

const YES_NO: &[&str] = &["Yes", "No"];

const ASKS: &str = "asks the candidate";
const MODEL: &str = "asks a model";

/// 1 line of `permit-questions.txt`.
struct Wording {
    /// The countries the question is about.
    about: Vec<&'static str>,
    job: &'static str,
    employer: &'static str,
    control: Control,
    heading: &'static str,
    question: &'static str,
    options: Vec<&'static str>,
    help: &'static str,
    /// What it gets when the app knows nothing, and when it knows every country but this one.
    unknown: [&'static str; 2],
    /// What it gets for each of [`RIGHTS`] in the countries it is about.
    known: [&'static str; 3],
}

fn parts(text: &'static str, mark: char) -> Vec<&'static str> {
    text.split(mark).filter(|part| !part.is_empty()).collect()
}

fn wordings() -> Result<Vec<Wording>, &'static str> {
    let lines = include_str!("../../../../fixtures/apply/permit-questions.txt").lines();
    let read = |line: &'static str| {
        let cells: Vec<&str> = line.split('\t').collect();
        let [
            about,
            job,
            employer,
            control,
            heading,
            question,
            options,
            help,
            known @ ..,
        ] = &cells[..]
        else {
            return Err(line);
        };
        let [nothing, elsewhere, free, later, now] = known[..] else {
            return Err(line);
        };
        Ok(Wording {
            about: parts(about, ','),
            job,
            employer,
            control: match *control {
                "radio" => Control::Radio,
                "select" => Control::Select,
                "box" => Control::Checkbox,
                _ => return Err(line),
            },
            heading,
            question,
            options: parts(options, '|'),
            help,
            unknown: [nothing, elsewhere],
            known: [free, later, now],
        })
    };
    lines.skip(1).map(read).collect()
}

impl Wording {
    /// The question in every kind of field that can ask it, its own first.
    fn fields(&self, required: bool) -> Vec<(Field, &[&'static str])> {
        let own = (self.control, &self.options[..]);
        let others = match self.control {
            Control::Radio => &CONTROLS[..],
            _ => &CONTROLS[..1],
        };
        let kinds = [own].into_iter().chain(others.iter().copied());
        let ask = |(control, options)| {
            let field = Field {
                section: self.heading.to_owned(),
                about: self.help.to_owned(),
                ..field(self.question, control, required)
            };
            (field, options)
        };
        kinds.map(ask).collect()
    }

    fn me(&self, rights: &[(&str, RightToWork)]) -> Me {
        Me {
            company: self.employer.to_owned(),
            ..me(rights, self.job)
        }
    }
}

/// Every other way a form can ask a question that takes a yes or a no.
const CONTROLS: [(Control, &[&str]); 5] = [
    (Control::Checkbox, &[]),
    (Control::Text, &[]),
    (Control::LongText, &[]),
    (Control::Combobox, &[]),
    (Control::Buttons, YES_NO),
];

/// What a cell of the table says of this field.
fn expected(cell: &str, control: Control) -> String {
    match (cell, control) {
        ("asks", _) | (_, Control::Checkbox) => ASKS.to_owned(),
        (said, Control::Text | Control::LongText) => format!("writes {said}"),
        (said, Control::Combobox) => format!("fills Search({said:?}, Exactly({said:?}))"),
        (said, _) => format!("picks {said}"),
    }
}

fn is_clean(wrong: &[String]) {
    assert!(
        wrong.is_empty(),
        "{} are wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

const SOURCES: &[&str] = &["LinkedIn", "Company website", "Other"];

/// The employer, the kind of field, the question of a job in India, and what it gets from a candidate
/// with no answer about India and from 1 who needs no visa there.
const OTHERS: [(&str, Control, &str, [&str; 2]); 49] = [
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
        [MODEL; 2],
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
        "Canada Goose",
        Control::Checkbox,
        "I agree to the Canada Goose privacy policy",
        ["ticks true"; 2],
    ),
    (
        "Canada Goose",
        Control::Radio,
        "Are you comfortable working weekends at Canada Goose?",
        ["picks Yes"; 2],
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
        [MODEL; 2],
    ),
    (
        "Kelpie Pay",
        Control::LongText,
        "Which card networks have you built for (Visa, Mastercard, RuPay)?",
        [MODEL; 2],
    ),
    (
        "Kelpie Pay",
        Control::LongText,
        "Describe a project where you managed an executive sponsor",
        [MODEL; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Have you led a sponsored clinical trial?",
        [MODEL; 2],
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
        [ASKS; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you allowed to work on weekends?",
        [ASKS; 2],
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
        [ASKS; 2],
    ),
    (
        "Kelpie Pay",
        Control::LongText,
        "What do you know about immigration law?",
        [MODEL; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you comfortable with a role that has no visa sponsorship?",
        [ASKS; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Do you have experience managing event sponsorship?",
        [MODEL; 2],
    ),
    (
        "Kelpie Pay",
        Control::LongText,
        "Tell us about the largest sponsorship deal you have closed",
        [MODEL; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Have you worked with Visa and its rules for issuers?",
        [MODEL; 2],
    ),
    (
        "Kelpie Pay",
        Control::LongText,
        "Describe your experience with immigration case management software",
        [MODEL; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you able to work Sunday to Thursday?",
        ["picks Yes"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Can you work UK business hours?",
        [ASKS; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you able to work from India?",
        [ASKS; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you able to work in a fast-paced environment?",
        ["picks Yes"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Checkbox,
        "I authorize Kelpie Pay to verify my employment history",
        ["ticks true"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Checkbox,
        "I acknowledge that my employment is at will",
        ["ticks true"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Checkbox,
        "I agree that all documents I submit for employment are true and complete",
        ["ticks true"; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Do you have experience with role-based authorization?",
        [MODEL; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you willing to work legally mandated overtime?",
        [ASKS; 2],
    ),
    (
        "Kelpie Pay",
        Control::Checkbox,
        "We are an equal opportunity employer. All qualified applicants receive consideration for employment without regard to national origin or citizenship status",
        [ASKS; 2],
    ),
    (
        "Kelpie Pay",
        Control::Checkbox,
        "I understand employment is contingent on verification of identity and eligibility to work",
        [ASKS; 2],
    ),
    (
        "Kelpie Pay",
        Control::LongText,
        "What rights management tools have you worked with?",
        [MODEL; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Are you qualified to work at height?",
        [ASKS; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Do you have a valid driving licence and are you free to work in Europe one week a month?",
        [ASKS; 2],
    ),
    (
        "Kelpie Pay",
        Control::LongText,
        "How would you explain opt-in consent to a customer?",
        [MODEL; 2],
    ),
    (
        "Kelpie Pay",
        Control::Radio,
        "Have you built products for senior citizens in India?",
        [MODEL; 2],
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

#[test]
fn a_permit_question_with_no_answer_for_its_country_waits_for_the_candidate()
-> Result<(), &'static str> {
    let mut wrong = Vec::new();
    let mut counts = BTreeMap::new();
    for wording in wordings()? {
        let is_other = |code: &str| !wording.about.contains(&code);
        let others = COUNTRIES.iter().filter(|country| is_other(country.code));
        let elsewhere = RIGHTS.map(|right| {
            let rights = others.clone().map(|country| (country.code, right));
            rights.collect::<Vec<_>>()
        });
        for (at, rights) in [Vec::new()].iter().chain(&elsewhere).enumerate() {
            let me = wording.me(rights);
            let cell = wording.unknown[at.min(1)];
            for (nth, (field, options)) in wording.fields(true).iter().enumerate() {
                let got = says(&me, field, options);
                let (label, control) = (&field.label, field.control);
                if got != expected(cell, control) {
                    wrong.push(format!("{label} ({control:?}, {at}): {got}"));
                }
                if nth == 0 {
                    let known = ["nothing", "every other country"][at.min(1)];
                    *counts.entry((at, known, got)).or_insert(0) += 1;
                }
            }
            for (field, options) in wording.fields(false) {
                let left = says(&me, &field, options);
                if left != "leaves it" {
                    wrong.push(format!("{} (optional): {left}", field.label));
                }
            }
        }
    }
    for ((at, known, got), count) in counts {
        let right = at.checked_sub(1).map(|at| RIGHTS[at]);
        println!("{count} of 276 questions, {known} stored {right:?}: {got}");
    }
    is_clean(&wrong);
    Ok(())
}

#[test]
fn a_permit_question_gets_the_answer_for_its_country_or_waits() -> Result<(), &'static str> {
    let mut wrong = Vec::new();
    let mut counts = BTreeMap::new();
    for wording in wordings()? {
        for (right, cell) in RIGHTS.into_iter().zip(wording.known) {
            let rights: Vec<_> = wording.about.iter().map(|&code| (code, right)).collect();
            let me = wording.me(&rights);
            for (nth, (field, options)) in wording.fields(true).iter().enumerate() {
                let got = says(&me, field, options);
                let answer = expected(cell, field.control);
                if !got.eq_ignore_ascii_case(&answer) {
                    let (label, control) = (&field.label, field.control);
                    wrong.push(format!(
                        "{label} ({right:?}, {control:?}): {got}, not {answer}"
                    ));
                }
                if nth == 0 {
                    let got = got.to_lowercase();
                    *counts.entry((format!("{right:?}"), got)).or_insert(0) += 1;
                }
            }
        }
    }
    for ((right, got), count) in counts {
        println!("{count} of 276 questions, {right} stored for the country asked: {got}");
    }
    is_clean(&wrong);
    Ok(())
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
        println!("{count} of 47 other questions, answers for {countries} countries: {got}");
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
    assert_eq!(networks, MODEL);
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

/// Questions that name no country, each with whether the app knows all its words.
const BARE: [(&str, bool); 5] = [
    ("Do you have full working rights?", true),
    ("Are you legally entitled to work here?", true),
    ("Are you allowed to take a job here?", false),
    ("I am authorized to work in the country of this job", false),
    ("Besitzen Sie eine gültige Arbeitserlaubnis?", false),
];

fn owned(options: &[&str]) -> Vec<String> {
    options.iter().map(|&option| option.to_owned()).collect()
}

/// `me` once the candidate answered the question that a form kept under `key`.
fn told(mut me: Me, key: &str, answer: &str) -> Me {
    match country_of_right(key) {
        Some(country) => me.facts.work_rights.push(WorkRight {
            country: country.to_owned(),
            right: Some(Unrestricted),
        }),
        None => {
            me.learned.insert(key.to_owned(), answer.to_owned());
        }
    }
    me
}

/// What `me` does with a field once the candidate answered what `asker` asked of it.
fn after_yes(asker: &Me, me: Me, field: &Field, options: &[&str]) -> String {
    let (key, _) = asker.question(field, &owned(options));
    says(&told(me, &key, "Yes"), field, options)
}

#[test]
fn an_answer_to_a_permit_question_that_names_no_country_stays_in_its_country() {
    let german = me(&[], "DE");
    for (label, is_known) in BARE {
        for (control, options) in CONTROLS {
            let field = field(label, control, true);
            let (_, asked) = german.question(&field, &owned(options));
            let own = match is_known && control != Control::Checkbox {
                true => "Where you may work: Germany".to_owned(),
                false => format!("{label} (Germany)"),
            };
            assert_eq!(asked, own, "{control:?}");
            let answered = match control {
                Control::Checkbox => "ticks true".to_owned(),
                _ => expected("Yes", control),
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
    for (label, _) in BARE {
        for (control, options) in CONTROLS {
            let field = field(label, control, true);
            assert_eq!(says(&remote("application-1"), &field, options), ASKS);
            let asker = remote("application-1");
            let (_, asked) = asker.question(&field, &owned(options));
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
    let (key, asked) = me.question(&field, &owned(YES_NO));
    assert_eq!(
        asked,
        "India and the United Kingdom · Are you authorized to work?"
    );
    field.section = "For the US".to_owned();
    assert_ne!(me.question(&field, &owned(YES_NO)).0, key);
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

/// The rows of the check's `reuse.tsv`: a "Yes" for the first job never fills the second.
#[test]
fn an_answer_for_1_country_is_never_used_in_another_whatever_the_question_names() {
    for (employer, first, second, label) in [
        (
            "Acme",
            "US",
            "DE",
            "If you are applying from outside the UK, do you have the right to work in the country where this role is based?",
        ),
        (
            "Acme",
            "US",
            "DE",
            "Are you authorized to work in the country where this job is located (for example, the United States)?",
        ),
        (
            "Air India",
            "GB",
            "DE",
            "Will you require sponsorship from Air India for your right to work in your current location?",
        ),
        (
            "Canada Goose",
            "CA",
            "GB",
            "Do you require visa sponsorship from Canada Goose?",
        ),
        (
            "Jordan",
            "US",
            "DE",
            "Do you require visa sponsorship from Jordan?",
        ),
        (
            "Acme",
            "IN",
            "DE",
            "Are you eligible to be hired in the country where this role is based?",
        ),
        ("Acme", "IN", "DE", "Are you legal to work here?"),
        (
            "Acme",
            "IN",
            "DE",
            "Do you have any restrictions on taking a job in this country?",
        ),
        (
            "Acme",
            "IE",
            "GB",
            "Do you have the right to work in the EU?",
        ),
        (
            "Acme",
            "US",
            "DE",
            "Are you authorized to work in this country?",
        ),
        (
            "Acme",
            "US",
            "DE",
            "I am authorized to work in the country of this job. If I need a visa for the United States, I will say so.",
        ),
        (
            "Acme",
            "",
            "DE",
            "Are you authorized to work in the country you live in?",
        ),
        (
            "Acme",
            "IN",
            "DE",
            "Are you a citizen or permanent resident?",
        ),
    ] {
        let at = |application: &str, job: &str| Me {
            company: employer.to_owned(),
            application: application.to_owned(),
            ..me(&[], job)
        };
        for (control, options) in CONTROLS {
            let field = field(label, control, true);
            let again = after_yes(&at("1", first), at("1", first), &field, options);
            assert_ne!(again, ASKS, "{label} ({control:?})");
            let got = after_yes(&at("1", first), at("2", second), &field, options);
            assert_eq!(got, ASKS, "{label} ({control:?})");
        }
    }
}

/// The candidate answered 1 wording of a question the app knows, so no other wording asks again.
#[test]
fn a_permit_question_the_app_knows_asks_where_the_candidate_may_work_and_only_once() {
    let first = field(
        "Are you legally authorized to work in the country in which you are applying?",
        Control::Radio,
        true,
    );
    let second = field(
        "Will you now or in the future require sponsorship to work in India?",
        Control::Radio,
        true,
    );
    let asker = me(&[], "IN");
    let (key, asked) = asker.question(&first, &owned(YES_NO));
    assert_eq!(asked, "Where you may work: India");
    assert_eq!(country_of_right(&key), Some("IN"));
    assert_eq!(asker.question(&second, &owned(YES_NO)).0, key);
    let after = told(me(&[], "IN"), &key, "Yes");
    assert_eq!(says(&after, &first, YES_NO), "picks Yes");
    assert_eq!(says(&after, &second, YES_NO), "picks No");
    let other = field("Right to work in IN", Control::Radio, true);
    let (key, _) = asker.question(&other, &owned(YES_NO));
    assert_eq!(country_of_right(&key), None);
}

/// 1 form offers "Yes" and the next one "Yes, I am authorized". Neither undoes the answer of the other.
#[test]
fn an_answer_fits_the_other_words_of_the_same_yes_and_no() {
    let own = &["Yes, I am authorized", "No, I am not"][..];
    let label = "Are you authorized to work in India?";
    let known = me(&[("IN", Unrestricted)], "IN");
    let radio = field(label, Control::Radio, true);
    assert_eq!(says(&known, &radio, own), "picks Yes, I am authorized");
    assert_eq!(says(&known, &radio, YES_NO), "picks Yes");
    let label = "Do you hold what you need to be hired in India?";
    let unknown = field(label, Control::Radio, true);
    let own = &["Yes, I do", "No, I do not"][..];
    for (answer, options, got) in [
        ("Yes", own, "picks Yes, I do"),
        ("No", own, "picks No, I do not"),
        ("Yes, I do", YES_NO, "picks Yes"),
        ("Yes, with a visa", YES_NO, ASKS),
        ("Yes", &["Yes, with a visa", "No"], ASKS),
        ("Yes", &["Yes, I do", "Yes, with a visa", "No"], ASKS),
        ("Yes", &["Yes, I do", "Not sure", "No"], "picks Yes, I do"),
        ("Yes", &["Yes, I do", "A citizen", "No"], ASKS),
        ("No", &["Yes, I do", "Never"], ASKS),
    ] {
        let (key, _) = me(&[], "IN").question(&unknown, &owned(options));
        let me = told(me(&[], "IN"), &key, answer);
        assert_eq!(says(&me, &unknown, options), got, "{answer}: {options:?}");
    }
}

#[test]
fn an_answer_the_candidate_gave_picks_only_the_option_that_says_the_same() {
    let label = "What is your work authorization in India?";
    let asker = me(&[], "IN");
    let field = field(label, Control::Radio, true);
    let (key, asked) = asker.question(&field, &[]);
    assert_eq!(
        (key.as_str(), asked.as_str()),
        ("what is your work authorization in india in in", label)
    );
    for (answer, options, got) in [
        ("Yes", &["Yes, with a visa", "No"][..], ASKS),
        ("Yes", &["yes", "Yes, with a visa"], "picks yes"),
        ("Visa", &["Visa holder", "Citizen"], ASKS),
        ("Citizen", &["Visa holder", "Citizen"], "picks Citizen"),
    ] {
        let me = told(me(&[], "IN"), &key, answer);
        assert_eq!(says(&me, &field, options), got, "{answer}: {options:?}");
    }
}

/// More wordings than the checks had.
#[test]
fn a_question_is_about_a_permit_by_what_it_asks_and_not_by_1_word() {
    let mut wrong = Vec::new();
    for (label, about_permit) in [
        ("Are you authorised to start work in India?", true),
        ("Are you unable to work in India?", true),
        ("Could you work in Germany?", true),
        ("Can you start work in India on 1 March?", true),
        ("Are you able to work 40 hours a week in the UK?", true),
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
        ("Are you legal to work?", true),
        ("Do you have experience with CPT codes?", false),
        ("Do you have experience with ITAR?", false),
        ("Do you have experience with export controls?", false),
        ("Is this the kind of work you want to do in India?", false),
        ("Are you able to work in India time zone hours?", false),
        ("Are you able to work UK business hours?", false),
        ("Have you managed event sponsors in India?", false),
        ("Have you closed a sponsorship deal?", false),
        (
            "We do not discriminate by citizenship. Have you read this?",
            false,
        ),
    ] {
        if is_permit(label, "ClickHouse") != about_permit {
            wrong.push(label.to_owned());
        }
    }
    is_clean(&wrong);
}

/// A box that the app ticks on its own holds a consent, and no fact that the candidate never gave.
#[test]
fn a_required_box_is_ticked_only_for_a_consent() {
    let mut wrong = Vec::new();
    for (label, help, got) in [
        ("I agree to the terms of use", "", "ticks true"),
        (
            "By submitting this application, I agree that I have read the Privacy Policy and confirm that ClickHouse may store my personal details.",
            "",
            "ticks true",
        ),
        (
            "Yes, I have read and consent to the terms and conditions",
            "",
            "ticks true",
        ),
        (
            "By checking this box, I consent to ClickHouse processing the answers I gave above.",
            "",
            "ticks true",
        ),
        (
            "I hereby certify that my answers are true and complete. I understand that a false one ends my employment if I am hired.",
            "",
            "ticks true",
        ),
        ("I agree", "I agree to the privacy policy", "ticks true"),
        ("I am at least 18 years of age", "", "ticks true"),
        (
            "I am at least 18 years of age and may be hired here",
            "",
            ASKS,
        ),
        ("I agree", "I can take this job in India. I agree", ASKS),
        ("I agree", "You are allowed to hold this job. I agree", ASKS),
        ("I agree to the terms and I am free to be hired", "", ASKS),
        ("I agree to the terms and am free to be hired", "", ASKS),
        ("I accept the terms of my stay in Germany", "", ASKS),
        ("I acknowledge that my papers are in order", "", ASKS),
        ("I acknowledge being an Indian national", "", ASKS),
        ("I agree to these terms", "I can be hired in India", ASKS),
        ("I agree to be posted to Canada", "", ASKS),
        ("I confirm", "", ASKS),
        ("I certify that all of this applies to me", "", ASKS),
        ("I declare that nothing stops me from this job", "", ASKS),
        ("I have a driving licence", "", ASKS),
        ("I am an Indian national", "", ASKS),
    ] {
        let field = Field {
            about: help.to_owned(),
            ..field(label, Control::Checkbox, true)
        };
        let said = says(&me(&[], "IN"), &field, &[]);
        if said != got {
            wrong.push(format!("{label} ({help}): {said}"));
        }
        let choice = Field {
            control: Control::Checkboxes,
            ..field
        };
        let chosen = says(&me(&[], "IN"), &choice, &["I agree"]);
        if chosen != ASKS && got == ASKS {
            wrong.push(format!("{label} ({help}), as a choice: {chosen}"));
        }
    }
    is_clean(&wrong);
}

/// A name, a number and a consent under a heading about the right to work say nothing of it.
#[test]
fn no_rule_that_guesses_answers_under_a_heading_about_the_right_to_work() {
    let options = &["Yes", "No"][..];
    let mut wrong = Vec::new();
    for (heading, label, control, options, got) in [
        (
            "Work authorization",
            "Do you agree?",
            Control::Radio,
            options,
            ASKS,
        ),
        (
            "Work authorization",
            "Are you comfortable?",
            Control::Radio,
            options,
            ASKS,
        ),
        (
            "Work authorization",
            "I agree",
            Control::Checkbox,
            &[],
            ASKS,
        ),
        ("Work authorization", "Skills", Control::Text, &[], ASKS),
        (
            "Where are you authorized to work?",
            "Country",
            Control::Combobox,
            &[],
            ASKS,
        ),
        ("Employment eligibility", "Type", Control::Text, &[], ASKS),
        ("Employment", "Current status", Control::Text, &[], ASKS),
        ("Employment", "Type", Control::Text, &[], MODEL),
        (
            "Work authorization",
            "Are you over 18?",
            Control::Radio,
            options,
            "picks Yes",
        ),
        (
            "",
            "Are you over 18 and free to be hired?",
            Control::Radio,
            options,
            ASKS,
        ),
        (
            "",
            "Are you able to work more than 20 hours a week?",
            Control::Radio,
            options,
            ASKS,
        ),
        (
            "",
            "Are you able to start work without restrictions?",
            Control::Radio,
            options,
            ASKS,
        ),
        (
            "",
            "Are you able to travel to the US?",
            Control::Radio,
            options,
            ASKS,
        ),
        (
            "",
            "Are you willing to work in Germany?",
            Control::Radio,
            options,
            ASKS,
        ),
        (
            "",
            "Do you hold an active security clearance?",
            Control::Radio,
            options,
            ASKS,
        ),
        ("", "Do you have a car?", Control::Radio, options, ASKS),
        (
            "",
            "What do your papers allow?",
            Control::LongText,
            &[],
            ASKS,
        ),
        (
            "",
            "What would you change about our product?",
            Control::LongText,
            &[],
            MODEL,
        ),
    ] {
        let field = Field {
            section: heading.to_owned(),
            ..field(label, control, true)
        };
        let mut me = me(&[], "IN");
        me.facts.notice = Some(Notice::Available);
        let said = says(&me, &field, options);
        if said != got {
            wrong.push(format!("{heading}, {label}: {said}, not {got}"));
        }
    }
    is_clean(&wrong);
}

#[test]
fn a_question_with_no_label_is_read_by_the_words_around_it() {
    for (about, got) in [
        ("Are you allowed to take a job in India? Yes No", ASKS),
        ("Do you have experience with Kafka? Yes No", MODEL),
    ] {
        let field = Field {
            about: about.to_owned(),
            ..field("", Control::Radio, true)
        };
        assert_eq!(says(&me(&[], "IN"), &field, YES_NO), got, "{about}");
    }
}

/// "US" in a text of capitals may be the word "us", and South Sudan is not Sudan.
#[test]
fn a_country_is_read_by_its_whole_name_and_never_in_the_word_us() {
    for (label, rights, job, got) in [
        (
            "DO YOU REQUIRE SPONSORSHIP FROM US?",
            [("US", Unrestricted), ("DE", SponsorshipNow)],
            "DE",
            ASKS,
        ),
        (
            "Are you authorized to work in South Sudan?",
            [("SS", SponsorshipNow), ("SD", Unrestricted)],
            "SS",
            "picks No",
        ),
        (
            "Are you authorized to work in Guinea-Bissau?",
            [("GN", Unrestricted), ("GW", SponsorshipNow)],
            "GN",
            "picks No",
        ),
    ] {
        let field = field(label, Control::Radio, true);
        assert_eq!(says(&me(&rights, job), &field, YES_NO), got, "{label}");
    }
}

#[test]
fn a_question_about_the_current_location_is_about_where_the_candidate_lives() {
    let label = "Do you require sponsorship by an employer for your right to work in your current location?";
    let field = field(label, Control::Radio, true);
    let rights = [("DE", Unrestricted), ("IN", SponsorshipNow)];
    let mut me = me(&rights, "DE");
    assert_eq!(says(&me, &field, YES_NO), ASKS);
    me.facts.country = "IN".to_owned();
    assert_eq!(says(&me, &field, YES_NO), "picks Yes");
}

/// 1 form of `permit-forms.txt`, and what the candidate has to answer before it is full.
struct Played {
    form: &'static str,
    asked: Vec<String>,
}

/// Plays the 30 forms in order. The candidate needs no visa in any country, and answers each question.
async fn played(rights: &[(&str, RightToWork)], home: &str) -> Result<Vec<Played>, CoreError> {
    let index = places::index().await?;
    let lines = include_str!("../../../../fixtures/apply/permit-forms.txt").lines();
    let rows: Vec<Vec<&str>> = lines.skip(1).map(|line| parts(line, '\t')).collect();
    let mut candidate = me(rights, "");
    candidate.facts.country = home.to_owned();
    let mut forms = Vec::new();
    for form in rows.chunk_by(|one, next| one[0] == next[0]) {
        candidate.job_country = index.only_country(form[0][1]);
        candidate.company = form[0][2].to_owned();
        candidate.application = form[0][0].to_owned();
        let mut asked = Vec::new();
        for row in form {
            let field = field(row[3], Control::Radio, true);
            if says(&candidate, &field, YES_NO) == ASKS {
                let (key, label) = candidate.question(&field, &owned(YES_NO));
                asked.push(label);
                candidate = told(candidate, &key, row[4]);
            }
            let got = says(&candidate, &field, YES_NO);
            assert_eq!(got, format!("picks {}", row[4]), "{}: {}", row[0], row[3]);
        }
        forms.push(Played {
            form: row_name(form[0][0]),
            asked,
        });
    }
    Ok(forms)
}

fn row_name(form: &'static str) -> &'static str {
    form.split('-').next().unwrap_or(form)
}

#[tokio::test]
async fn at_most_5_of_30_forms_pause_once_the_app_knows_the_country() -> Result<(), CoreError> {
    let codes = ["US", "GB", "IN", "DE", "IE", "CA", "AU", "SG"];
    let everywhere = codes.map(|code| (code, Unrestricted));
    let left = ["F07", "F23", "F24", "F26", "F30"];
    let homeless = ["F05", "F07", "F22", "F23", "F24", "F26", "F30"];
    for (rights, home, pauses) in [
        (&everywhere[..], "IN", &left[..]),
        (&everywhere, "", &homeless),
    ] {
        let forms = played(rights, home).await?;
        let paused = forms.iter().filter(|played| !played.asked.is_empty());
        let paused: Vec<&str> = paused.map(|played| played.form).collect();
        let count = paused.len();
        println!("{count} of 30 forms pause with every right stored, home {home:?}: {paused:?}");
        assert_eq!(paused, pauses);
    }
    let forms = played(&[], "IN").await?;
    let paused = forms
        .iter()
        .filter(|played| !played.asked.is_empty())
        .count();
    let asked: Vec<&String> = forms.iter().flat_map(|played| &played.asked).collect();
    let rights = asked
        .iter()
        .filter(|label| label.starts_with("Where you may work: "));
    println!("{paused} of 30 forms pause with nothing stored, and ask {asked:#?}");
    assert_eq!(rights.count(), codes.len() - 1);
    Ok(())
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
