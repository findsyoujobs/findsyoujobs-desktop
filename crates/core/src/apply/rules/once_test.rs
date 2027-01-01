use super::super::form::{Control, Field};
use super::once::{Fact, once};
use super::tests::{answered, field, key_of, me, read_in_order, says, says_at};
use super::*;
use crate::applicant::{RightToWork, WorkRight};
use crate::prefs::PayFloor;

const INDIA: &str = "May you work in this country? (India)";
const AUSTRALIA: &str = "May you work in this country? (Australia)";
const AMERICA: &str = "May you work in this country? (United States)";
const NOTICE: &str = "How many days of notice must you give? Write 0 if you can start at once. If you gave notice already, write the date of your last working day, such as 2027-01-31.";
const EXPECTED: &str =
    "What is your expected pay a year in INR, before tax? Write the number alone.";
const CURRENT: &str = "What is your current pay a year in INR, before tax? Write the number alone.";
const IN_DOLLARS: &str =
    "What is your expected pay a year in AUD, before tax? Write the number alone.";
const NATIONALITY: &str = "What is your nationality?";
const RIGHTS: [&str; 3] = [
    "For any employer, with no visa from one",
    "Now, but I need a visa from the employer later",
    "Only with a visa from the employer",
];

/// A candidate who gave no fact, for a job in the country `job`.
fn new_in(job: &str) -> Me {
    let mut me = me(None, job);
    me.facts.work_rights.clear();
    me.facts.country = "IN".to_owned();
    me
}

fn kept(asked: &str, options: &[&str], answer: &str) -> Question {
    answered(once(asked, options), answer)
}

/// `me` once they answered each of the app's own questions.
fn with_own_answers(mut me: Me) -> Me {
    let mut facts = me.facts;
    for (asked, answer) in [
        (INDIA, RIGHTS[0]),
        (AUSTRALIA, RIGHTS[1]),
        (AMERICA, RIGHTS[2]),
        (NOTICE, "0"),
    ] {
        let asking = once(asked, if asked == NOTICE { &[] } else { &RIGHTS });
        let stated = Fact::stated(&asking, answer);
        assert!(matches!(stated, Ok(Some(_))), "{asked} says {stated:?}");
        facts = stated.into_iter().flatten().fold(facts, Facts::with);
    }
    me.facts = facts;
    me.learned = vec![
        kept(EXPECTED, &[], "50,00,000"),
        kept(CURRENT, &[], "25 LPA"),
        kept(IN_DOLLARS, &[], "150000"),
        kept(NATIONALITY, &[], "Indian"),
    ];
    me
}

type Case = (
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static str,
    &'static str,
);

const SNOWFLAKE: &str = "Will you require company sponsorship now or in the future to maintain or extend your current work authorization status? This includes, but is not limited to, initial work permits (e.g., H-1B in the US, Highly Skilled Migrant in the Netherlands, or Blue Card in Poland/Germany, etc.) and any necessary change in current sponsorship.";

/// Each question on such a fact that stopped a run in the installed app by 2027-01-01, and that a rule reads
/// whole.
const STOPPED: [Case; 19] = [
    (
        "IN",
        "Are you eligible to work in the country where this role is posted?",
        &YES_NO,
        INDIA,
        "picks Yes",
    ),
    (
        "IN",
        "Will you now or in the future require company sponsorship for a visa or work authorization to work in the country where this role is based?",
        &YES_NO,
        INDIA,
        "picks No",
    ),
    (
        "IN",
        "Are you legally authorized to work in the country where this position will be worked?",
        &YES_NO,
        INDIA,
        "picks Yes",
    ),
    (
        "IN",
        "Do you now, or will you in the future, require sponsorship?",
        &YES_NO,
        INDIA,
        "picks No",
    ),
    (
        "IN",
        "Please confirm your salary expectations",
        &[],
        EXPECTED,
        "writes INR 5,000,000",
    ),
    (
        "IN",
        "Are you authorized to work in India without visa sponsorship?",
        &[],
        INDIA,
        "writes Yes",
    ),
    (
        "AU",
        "Are you legally authorized to work in the country for which you are applying?",
        &YES_NO,
        AUSTRALIA,
        "picks Yes",
    ),
    (
        "AU",
        "Will you now or in the future require sponsorship for an employment visa status (e.g., H-1B, L-1, etc.)?",
        &YES_NO,
        AUSTRALIA,
        "picks Yes",
    ),
    (
        "AU",
        "What are your salary expectations for this role?",
        &[],
        IN_DOLLARS,
        "writes AUD 150,000",
    ),
    ("IN", "Nationality", &[], NATIONALITY, "writes Indian"),
    (
        "IN",
        "Are you legally authorized to work in the country (India) in which this role is located?",
        &YES_NO,
        INDIA,
        "picks Yes",
    ),
    (
        "IN",
        "Notice Period?",
        &[],
        NOTICE,
        "writes Available immediately",
    ),
    ("IN", "Notice Period (days)", &[], NOTICE, "writes 0"),
    (
        "IN",
        "Expected Compensation",
        &[],
        EXPECTED,
        "writes INR 5,000,000",
    ),
    (
        "IN",
        "Are you authorized to work lawfully in the United States for Handshake?",
        &YES_NO,
        AMERICA,
        "picks No",
    ),
    (
        "IN",
        "Will you now, or in the future, require sponsorship for employment visa status?",
        &YES_NO,
        INDIA,
        "picks No",
    ),
    (
        "IN",
        "What is your expected CTC (Expected Cost to Company)?",
        &[],
        EXPECTED,
        "writes INR 5,000,000",
    ),
    (
        "IN",
        "What is your notice period with your current employer?",
        &[
            "90 Days",
            "60 Days",
            "45 Days",
            "30 Days",
            "15 Days",
            "Immediate Joiner",
        ],
        NOTICE,
        "picks Immediate Joiner",
    ),
    (
        "IN",
        "How soon are you able to join if selected?",
        &[],
        NOTICE,
        "writes 25 December 2026",
    ),
];

/// The others that stopped such a run.
const STOPPED_BY_MORE_WORDS: [(&str, &[&str]); 8] = [
    (
        "For Snowflake to anticipate possible immigration timelines and obligations, could you confirm you are currently authorized to work in the country to which you are applying?",
        &["YES", "NO"],
    ),
    (SNOWFLAKE, &["YES", "NO"]),
    (
        "What is the minimum annual base compensation you would accept for this role",
        &[],
    ),
    (
        "If you were to receive an offer from us today, how soon can you start?",
        &[],
    ),
    (
        "Could you please let us know a rough idea of your salary expectations? Include type of currency.",
        &[],
    ),
    (
        "Do you now or in the future require Visa sponsorship for employment? Please note that visa sponsorship is not automatically provided for all positions and varies depending on the specific role and its requirements.",
        &YES_NO,
    ),
    ("Current CTC? (Fixed)", &[]),
    ("Expected CTC? (Fixed)", &[]),
];

fn of(label: &str, options: &[&str]) -> Field {
    let control = match options.is_empty() {
        true => Control::Text,
        false => Control::Radio,
    };
    field(label, control, true)
}

#[test]
fn r11_47_a_form_that_needs_a_fact_gets_the_apps_own_question_and_then_its_answer() {
    for (job, label, options, own, filled) in STOPPED {
        let asked = of(label, options);
        let me = Me {
            company: "Handshake".to_owned(),
            ..new_in(job)
        };
        let wanted = format!("asks once: {own}");
        assert_eq!(says(&me, &asked, options), wanted, "{label}");
        let optional = Field {
            required: false,
            ..asked.clone()
        };
        assert_eq!(says(&me, &optional, options), "leaves it", "{label}");
        let me = with_own_answers(me);
        assert_eq!(says(&me, &asked, options), filled, "{label}");
    }
}

#[test]
fn r11_47_a_question_that_no_rule_reads_whole_goes_to_a_model_with_or_without_the_facts() {
    let status = ["Citizen", "Permanent resident", "Visa holder"];
    let seasats = [
        "I am authorized to work in the U.S. without sponsorship now and in the future.",
        "I am authorized to work in the U.S. without sponsorship now, but I will need sponsorship in the future.",
        "I need sponsorship now to be authorized to work in the U.S.",
    ];
    let others = [
        ("What is your work authorization?", &status[..]),
        (
            "Are you authorized to work in the U.S. without sponsorship?",
            &seasats,
        ),
        (
            "If so, what type of visa are you currently on and when does it expire?",
            &[],
        ),
        (
            "If \"yes\" to the previous questions, what is the basis of your current work authorization and when does it expire?",
            &[],
        ),
        (
            "What's your citizenship / employment eligibility to work in Ireland?",
            &[],
        ),
        ("Are you a citizen of the United States?", &["YES", "NO"]),
    ];
    for (label, options) in STOPPED_BY_MORE_WORDS.into_iter().chain(others) {
        let asked = of(label, options);
        for me in [new_in("IN"), with_own_answers(new_in("IN"))] {
            assert_eq!(says(&me, &asked, options), "asks a model", "{label}");
            assert!(!me.topics(&key_of(&asked), &asked).is_empty(), "{label}");
        }
    }
}

/// Lyft, Euromonitor and Infosys put a Yes and No list under these labels. A text field with the same
/// label asks for the status itself.
#[test]
fn r11_47_a_label_that_is_no_question_gets_a_yes_only_from_a_list() {
    for label in [
        "Work Authorization",
        "Right to Work",
        "Sponsorship Required?",
    ] {
        let me = with_own_answers(new_in("IN"));
        assert_eq!(says(&me, &of(label, &[]), &[]), "asks a model", "{label}");
        let answer = says(&me, &of(label, &YES_NO), &YES_NO);
        assert!(answer.starts_with("picks "), "{label}: {answer}");
    }
}

/// Jotform 91694358314161 asks for the years of an earlier employer, and Jotform 232334932996163 for the
/// pay there.
#[test]
fn r11_47_the_dates_of_an_earlier_job_are_no_question_on_the_start_of_this_one() {
    let me = with_own_answers(new_in("IN"));
    let of = |section: &str, within: &str, label: &str| Field {
        section: section.to_owned(),
        within: within.to_owned(),
        ..field(label, Control::Text, true)
    };
    let years = "Dates of Employment Start Date";
    let years = of("Employment History", "Dates of Employment", years);
    assert_eq!(me.topics(&key_of(&years), &years), []);
    let pay = of("Previous Employment:", "", "Salary");
    assert_eq!(me.topics(&key_of(&pay), &pay), [Topic::Pay]);
}

/// The headings of the check of 2027-01-01, for a candidate who gave every fact.
#[test]
fn r11_47_no_fact_of_the_candidate_answers_a_question_about_another_person() {
    let me = with_own_answers(new_in("IN"));
    for heading in [
        "Spouse",
        "Spouse's employment",
        "Father",
        "Father's details",
        "Mother",
        "Dependents",
        "Dependent 1",
        "Family details",
        "Second applicant",
        "Emergency contact",
        "Referee",
        "Your manager",
    ] {
        let under = |asked: Field| Field {
            section: heading.to_owned(),
            ..asked
        };
        for (label, options) in [
            ("Nationality", &[][..]),
            ("Nationality", &["Indian", "American"]),
            ("Are you authorized to work in India?", &YES_NO),
            ("Current CTC", &[]),
            ("Expected salary", &[]),
            ("Notice period", &[]),
        ] {
            let asked = under(of(label, options));
            let answer = says(&me, &asked, options);
            assert_eq!(answer, "asks the candidate", "{heading}: {label}");
            let optional = Field {
                required: false,
                ..asked
            };
            assert_eq!(
                says(&me, &optional, options),
                "leaves it",
                "{heading}: {label}"
            );
        }
        for label in ["Full name", "Phone"] {
            let answer = says(&me, &under(of(label, &[])), &[]);
            assert_eq!(answer, "asks a model", "{heading}: {label}");
        }
    }
    for (label, options) in [
        ("Nationality of your spouse", &[][..]),
        ("Father nationality", &[]),
        (
            "Does your spouse require visa sponsorship to work in India?",
            &YES_NO,
        ),
        ("Do any of your dependents require a visa?", &YES_NO),
    ] {
        let answer = says(&me, &of(label, options), options);
        assert_eq!(answer, "asks the candidate", "{label}");
    }
}

#[test]
fn r11_47_a_heading_that_names_a_job_or_an_employer_leaves_the_facts_the_candidates_own() {
    let me = with_own_answers(new_in("IN"));
    for heading in [
        "Manager",
        "Registered Nurse, Mother and Baby Unit",
        "Current employer",
    ] {
        for (label, answer) in [
            ("Nationality", "writes Indian"),
            ("Current CTC", "writes INR 2,500,000"),
        ] {
            let asked = Field {
                section: heading.to_owned(),
                ..of(label, &[])
            };
            assert_eq!(says(&me, &asked, &[]), answer, "{heading}: {label}");
        }
    }
}

#[test]
fn r11_47_a_nationality_picks_no_option_that_says_more_than_it() {
    let me = with_own_answers(new_in("IN"));
    for (options, answer) in [
        (&["Indian", "American", "Other"][..], "picks Indian"),
        (&["Indian citizen", "Other"], "picks Indian citizen"),
        (&["Indian citizen residing abroad", "Other"], "asks a model"),
        (
            &["Indian citizen residing abroad", "Indian national"],
            "picks Indian national",
        ),
    ] {
        let asked = of("Nationality", options);
        assert_eq!(says(&me, &asked, options), answer, "{options:?}");
    }
}

#[test]
fn r11_47_a_question_that_no_fact_and_no_model_answers_goes_to_the_candidate() {
    let known = with_own_answers(new_in("IN"));
    let nowhere = Me {
        job_in: None,
        ..new_in("IN")
    };
    let of_another = Field {
        section: "Emergency Contact".to_owned(),
        ..of("Nationality", &[])
    };
    let listed = ["India", "Ireland"];
    let box_alone = |label| field(label, Control::Checkbox, true);
    for (me, asked, options) in [
        (
            &nowhere,
            of(
                "Will you now or in the future require sponsorship?",
                &YES_NO,
            ),
            &YES_NO[..],
        ),
        (&known, of_another, &[]),
        (
            &new_in("IN"),
            of("Please indicate your nationality", &listed),
            &listed,
        ),
        (&known, box_alone("I am authorized to work in India"), &[]),
        (
            &known,
            box_alone("Requires a notice period of 15 days or less."),
            &[],
        ),
    ] {
        let answer = says(me, &asked, options);
        assert_eq!(answer, "asks the candidate", "{}", asked.label);
        let optional = Field {
            required: false,
            ..asked
        };
        assert_eq!(says(me, &optional, options), "leaves it");
    }
}

/// A candidate who may work in India, and in the United States only with a visa. Georgia is a country and a
/// state.
#[test]
fn r11_47_a_right_counts_for_the_1_country_that_a_question_names_or_for_the_jobs() {
    let right = |country: &str, right| WorkRight {
        country: country.to_owned(),
        right: Some(right),
    };
    let rights = vec![
        right("IN", RightToWork::Unrestricted),
        right("US", RightToWork::SponsorshipNow),
    ];
    let in_ireland = "asks once: May you work in this country? (Ireland)";
    for (job, label, answer) in [
        (
            "IN",
            "Are you legally authorized to work in the country for which you are applying?",
            "picks Yes",
        ),
        (
            "US",
            "Are you legally authorized to work in the country for which you are applying?",
            "picks No",
        ),
        (
            "US",
            "Are you legally authorized to work in the country (India) in which this role is located?",
            "picks Yes",
        ),
        (
            "IN",
            "Are you currently authorized to work in the U.S.?",
            "picks No",
        ),
        (
            "IN",
            "Will you now or in the future require sponsorship to work in the US?",
            "picks Yes",
        ),
        (
            "IE",
            "Do you now, or will you in the future, require sponsorship?",
            in_ireland,
        ),
        (
            "US",
            "Are you legally authorized to work in the country you reside?",
            "asks a model",
        ),
        (
            "IN",
            "Are you authorized to work in the United States or Canada?",
            "asks a model",
        ),
        (
            "US",
            "Are you authorized to work in Georgia?",
            "asks a model",
        ),
    ] {
        let mut me = new_in(job);
        me.facts.work_rights.clone_from(&rights);
        assert_eq!(says(&me, &of(label, &YES_NO), &YES_NO), answer, "{label}");
    }
}

/// Snowflake's own question names 4 countries as examples of visas.
#[test]
fn r11_47_an_answer_counts_for_the_country_of_the_job_unless_a_rule_reads_1_in_the_question() {
    let me = new_in("AU");
    assert_eq!(me.question(SNOWFLAKE).1, format!("{SNOWFLAKE} (Australia)"));
    let named = "Are you authorized to work in Germany?";
    assert_eq!(me.question(named).1, named);
    assert!(!is_threshold(&Said::new(SNOWFLAKE)));
}

/// The question and the answer that an employer got, then what another employer asks.
#[test]
fn r11_47_an_answer_to_an_employers_own_question_fills_that_question_and_states_no_fact() {
    let works = "Are you legally authorized to work in India?";
    let notice = "What is your notice period?";
    for (given, options, answer, asked, asked_options, own) in [
        (
            "Do you, now or in the future, require a work permit, visa, or additional right to work support for the country where you are applying to work?",
            &YES_NO[..],
            "No",
            works,
            &YES_NO[..],
            INDIA,
        ),
        (
            "Will you require work authorization of any kind?",
            &YES_NO,
            "No",
            works,
            &YES_NO,
            INDIA,
        ),
        (
            "Are you eligible to work in Department of Defense (DoD) Impact Level 4 or above cloud service environments?",
            &YES_NO,
            "No",
            works,
            &YES_NO,
            INDIA,
        ),
        (
            "Do you have the right to work in the EU?",
            &YES_NO,
            "No",
            works,
            &YES_NO,
            INDIA,
        ),
        (
            "How many days of your notice period can you buy out?",
            &[],
            "30",
            notice,
            &[],
            NOTICE,
        ),
        (
            "How many days of your notice period have you served?",
            &[],
            "0",
            notice,
            &[],
            NOTICE,
        ),
        (
            "What is your current variable pay?",
            &[],
            "INR 5 LPA",
            "Current CTC",
            &[],
            CURRENT,
        ),
        (
            "Expected CTC? (Fixed)",
            &[],
            "INR 50 LPA",
            "Expected CTC",
            &[],
            EXPECTED,
        ),
        (
            "Please indicate your nationality",
            &[],
            "Indian",
            "Nationality",
            &[],
            NATIONALITY,
        ),
    ] {
        let mut me = new_in("IN");
        let first = of(given, options);
        me.learned = vec![super::tests::told(&me, &first, options, answer)];
        let filled = match options.is_empty() {
            true => format!("writes {answer}"),
            false => format!("picks {answer}"),
        };
        assert_eq!(says(&me, &first, options), filled, "{given}");
        let next = says(&me, &of(asked, asked_options), asked_options);
        assert_eq!(next, format!("asks once: {own}"), "after {given}");
    }
}

/// Point72's own question on Greenhouse, with a part of its list.
#[test]
fn r11_47_a_saved_language_fills_the_same_question_again() {
    let label = "In which language(s) are you fluent (written) other than English?";
    let languages = ["Bengali", "French", "Hindi", "Other", "None"];
    let asked = of(label, &languages);
    let me = Me {
        learned: vec![Question {
            key: "written".to_owned(),
            is_of_any_kind: false,
            asking: Asking {
                words: "in which language s are you fluent written other than english".to_owned(),
                kind: Kind::Choice,
                nth: 0,
                label: label.to_owned(),
                options: languages.map(str::to_owned).to_vec(),
            },
            answer: Some("Hindi".to_owned()),
        }],
        ..new_in("IN")
    };
    assert_eq!(says(&me, &asked, &languages), "picks Hindi");
}

#[test]
fn r11_47_the_own_pay_answer_wins_over_what_an_employer_got() {
    let variable = kept("What is your current variable pay?", &[], "INR 5 LPA");
    let own = kept(CURRENT, &[], "2500000");
    for learned in [
        vec![variable.clone(), own.clone()],
        vec![own.clone(), variable.clone()],
    ] {
        let me = Me {
            learned,
            ..new_in("IN")
        };
        let filled = says(&me, &of("Current CTC", &[]), &[]);
        assert_eq!(filled, "writes INR 2,500,000");
    }
}

#[test]
fn r11_47_a_new_answer_on_1_country_replaces_the_old_right_and_no_other() {
    let german = WorkRight {
        country: "DE".to_owned(),
        right: Some(RightToWork::SponsorshipLater),
    };
    let mut facts = Facts {
        work_rights: vec![german.clone()],
        ..Facts::default()
    };
    for answer in [RIGHTS[2], RIGHTS[0]] {
        let stated = Fact::stated(&once(INDIA, &RIGHTS), answer);
        facts = stated.into_iter().flatten().fold(facts, Facts::with);
    }
    let indian = WorkRight {
        country: "IN".to_owned(),
        right: Some(RightToWork::Unrestricted),
    };
    assert_eq!(facts.work_rights, [german, indian]);
}

/// What the app keeps, or the code of its refusal.
fn stated(asking: &Asking, answer: &str) -> String {
    match Fact::stated(asking, answer) {
        Ok(Some(Fact::Right(right))) => format!("{} {:?}", right.country, right.right),
        Ok(Some(Fact::Notice(notice))) => format!("{notice:?}"),
        Ok(None) => "keeps the answer".to_owned(),
        Err(error) => error.code().to_string(),
    }
}

#[test]
fn r11_47_the_apps_own_question_takes_a_right_a_notice_or_a_day_and_nothing_else() {
    let right = once(INDIA, &RIGHTS);
    for (answer, kept) in [
        (RIGHTS[0], "IN Some(Unrestricted)"),
        (RIGHTS[1], "IN Some(SponsorshipLater)"),
        (RIGHTS[2], "IN Some(SponsorshipNow)"),
        ("Yes", "invalid_input"),
    ] {
        assert_eq!(stated(&right, answer), kept);
    }
    let notice = once(NOTICE, &[]);
    for (answer, kept) in [
        ("0", "Available"),
        ("Immediately", "Available"),
        ("30", "Working { days: Some(30) }"),
        ("60 days", "Working { days: Some(60) }"),
        ("2 Months", "Working { days: Some(60) }"),
        ("2027-01-31", "Serving { last_day: Some(\"2027-01-31\") }"),
        ("731", "notice_unclear"),
        ("99999999999", "notice_unclear"),
        ("70000 weeks", "notice_unclear"),
        ("soon", "notice_unclear"),
        ("30 or 60", "notice_unclear"),
        ("2 months, or 1 with a buyout", "notice_unclear"),
    ] {
        assert_eq!(stated(&notice, answer), kept, "{answer}");
    }
}

#[test]
fn r11_47_the_apps_own_pay_question_takes_1_amount_in_its_own_currency() {
    let in_us_dollars = EXPECTED.replace("INR", "USD");
    let in_euros = EXPECTED.replace("INR", "EUR");
    for (asked, answers, filled) in [
        (
            EXPECTED,
            &["2450000", "24,50,000", "INR 24,50,000", "\u{20b9}2,450,000"][..],
            "writes INR 2,450,000",
        ),
        (
            EXPECTED,
            &[
                "24.5 LPA",
                "INR 24.5 LPA",
                "24.5 lakhs per annum",
                "24.50 lakh",
            ],
            "writes INR 2,450,000",
        ),
        (EXPECTED, &["48 lakhs", "48LPA"], "writes INR 4,800,000"),
        (EXPECTED, &["1 crore", "1.0 Cr"], "writes INR 10,000,000"),
        (
            IN_DOLLARS,
            &[
                "150000",
                "$150,000",
                "AUD 150 000",
                "150,000 dollars a year",
            ],
            "writes AUD 150,000",
        ),
    ] {
        let job = if asked == EXPECTED { "IN" } else { "AU" };
        for answer in answers {
            let own = once(asked, &[]);
            assert_eq!(stated(&own, answer), "keeps the answer", "{answer}");
            let me = Me {
                learned: vec![answered(own, answer)],
                ..new_in(job)
            };
            let pay = says(&me, &of("Expected CTC", &[]), &[]);
            assert_eq!(pay, filled, "{answer}");
        }
    }
    for (asked, answers) in [
        (
            EXPECTED,
            &[
                "$60000",
                "USD 60000",
                "AUD 60,000",
                "50",
                "24.5",
                "24,5 LPA",
                "24 or 26 LPA",
                "About 24 lakhs",
                "200000 a month",
                "24.1234567 LPA",
                "99999999999",
                "500 crore",
                "0",
                "negotiable",
            ][..],
        ),
        (
            &in_us_dollars,
            &[
                "\u{20b9}60,00,000",
                "INR 5000000",
                "24.5 LPA",
                "60k",
                "60.000",
            ],
        ),
        (&in_euros, &["85.000", "$85,000", "85,00"]),
    ] {
        for answer in answers {
            let own = once(asked, &[]);
            assert_eq!(stated(&own, answer), "pay_unclear", "{asked} {answer}");
        }
    }
    let of_an_employer = once("Expected CTC", &[]);
    assert_eq!(stated(&of_an_employer, "$60000"), "keeps the answer");
}

#[test]
fn r11_47_a_model_gets_every_saved_fact_and_reads_which_ones_are_not_known() {
    let mut known = with_own_answers(new_in("IN"));
    known.facts.city = "Pune".to_owned();
    assert_eq!(
        known.sheet(),
        "Name:  \n\
         Lives now in: Pune, India\n\
         Nationality: Indian\n\
         Right to work in Australia: yes now, with no sponsorship. Will need a visa from the employer, which is sponsorship, later\n\
         Right to work in India: yes, for any employer. Needs no visa and no sponsorship from an employer, now or later\n\
         Right to work in United States: only with a visa from the employer. Needs sponsorship now and later\n\
         Right to work in any other country or region: not known\n\
         Notice: none, 0 days. Can start at once, on 25 December 2026\n\
         Current pay a year, before tax: INR 2,500,000 (2500000), or INR 208,333 (208333) a month, or 25 lakhs a year (25 LPA)\n\
         Expected pay a year, before tax: AUD 150,000 (150000), or AUD 12,500 (12500) a month\n\
         Expected pay a year, before tax: INR 5,000,000 (5000000), or INR 416,666 (416666) a month, or 50 lakhs a year (50 LPA)\n\
         Country of this job: India\n\
         Location: India\n\
         Today: 25 December 2026\n\
         Referred to this job by: nobody"
    );
    let new = Me {
        job_in: None,
        place: None,
        ..me(None, "IN")
    };
    assert_eq!(
        new.sheet(),
        "Name:  \n\
         Lives now in: not known\n\
         Nationality: not known\n\
         Right to work in any other country or region: not known\n\
         Notice: not known\n\
         Current pay a year, before tax: not known\n\
         Expected pay a year, before tax: not known\n\
         Country of this job: not known\n\
         Location: not known\n\
         Today: 25 December 2026\n\
         Referred to this job by: nobody"
    );
}

#[test]
fn r11_47_the_sheet_says_how_long_the_notice_runs_and_the_pay_floor_wins_over_an_answer() {
    let mut me = with_own_answers(new_in("IN"));
    me.floor = Some((6_000_000, "INR".to_owned()));
    for (notice, line) in [
        (
            Notice::Working { days: Some(60) },
            "Notice: 60 days, and has not given notice yet. Earliest start date 23 February 2027",
        ),
        (
            Notice::Serving {
                last_day: Some("2027-01-15".to_owned()),
            },
            "Notice: gave notice, 21 days are left. Last working day 15 January 2027",
        ),
    ] {
        me.facts.notice = Some(notice);
        let sheet = me.sheet();
        assert!(sheet.lines().any(|one| one == line), "{sheet}");
        assert!(sheet.contains("Expected pay a year, before tax: INR 6,000,000"));
        assert!(!sheet.contains("INR 5,000,000"), "{sheet}");
    }
}

#[test]
fn r11_47_a_pay_of_0_is_an_answer_for_the_current_pay_only() {
    let in_india = new_in("IN");
    let own = once(CURRENT, &[]);
    assert_eq!(stated(&own, "0"), "keeps the answer");
    let me = Me {
        learned: vec![answered(own, "0")],
        ..in_india
    };
    for (label, answer) in [
        ("Current CTC", "writes INR 0"),
        ("Current CTC in LPA", "writes 0"),
        ("Expected CTC", &*format!("asks once: {EXPECTED}")),
    ] {
        assert_eq!(says(&me, &of(label, &[]), &[]), answer);
    }
    assert!(
        me.sheet()
            .contains("Current pay a year, before tax: INR 0 (0)")
    );
    for asked in [EXPECTED, CURRENT] {
        let refused = Fact::stated(&once(asked, &[]), "50");
        let detail = refused.err().map(|error| error.detail().to_owned());
        let wanted = format!("the answer is not 1 amount in INR: {asked}");
        assert_eq!(detail, Some(wanted));
    }
}

#[test]
fn r11_47_a_pay_says_whether_it_came_from_the_details_the_search_or_an_answer() {
    let told = with_own_answers(new_in("IN"));
    let mut saved = with_own_answers(new_in("IN"));
    saved.facts.current_pay = Some(PayFloor {
        amount: 2_400_000,
        currency: "INR".to_owned(),
    });
    saved.floor = Some((4_800_000, "INR".to_owned()));
    let source = |me: &Me, label: &str| {
        let asked = of(label, &[]);
        match me.decide(&key_of(&asked), &asked, &[]) {
            Decision::Fill(_, source) => Some(source),
            _ => None,
        }
    };
    for (label, of_details) in [
        ("Current CTC", Source::Applicant),
        ("Expected CTC", Source::Search),
    ] {
        assert_eq!(source(&told, label), Some(Source::Candidate), "{label}");
        assert_eq!(source(&saved, label), Some(of_details), "{label}");
    }
}

/// A candidate who lives in India and works for an employer there, for a job in Australia.
#[test]
fn r11_47_current_pay_is_in_the_currency_of_the_candidates_own_country() {
    let label = "What is your current salary?";
    let mut me = new_in("AU");
    let asked = says(&me, &of(label, &[]), &[]);
    assert_eq!(asked, format!("asks once: {CURRENT}"));
    me.facts.current_pay = Some(PayFloor {
        amount: 2_500_000,
        currency: "INR".to_owned(),
    });
    assert_eq!(says(&me, &of(label, &[]), &[]), "writes INR 2,500,000");
}

/// A field with its own words for the second line, on forms that mark the whole address as required.
#[test]
fn r11_5_a_second_line_of_an_address_that_a_form_marks_as_required_stays_empty()
-> Result<(), serde_json::Error> {
    #[derive(serde::Deserialize)]
    struct Reading {
        fields: Vec<Field>,
    }
    let readings = include_str!("../../../../../fixtures/apply/jotform-readings.json");
    let readings: Vec<Reading> = serde_json::from_str(readings)?;
    let mut me = me(None, "US");
    me.facts.street = "7 Palm Road".to_owned();
    let mut required = 0;
    for Reading { fields } in readings {
        let marked = fields.clone();
        for (mut one, (key, field)) in marked.into_iter().zip(read_in_order(fields)) {
            let is_second = one.label == "Street Address Line 2";
            assert_eq!(field.required, one.required && !is_second, "{}", one.label);
            if one.required && is_second {
                required += 1;
                assert_eq!(says_at(&me, &key, &field, &[]), "leaves it", "{key:?}");
                one.required = true;
                assert_eq!(says_at(&me, &key, &one, &[]), "asks the candidate");
            }
        }
    }
    assert_eq!(required, 3);
    Ok(())
}
