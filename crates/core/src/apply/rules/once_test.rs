use super::super::form::{Control, Field};
use super::once::once;
use super::tests::{answered, field, key_of, me, says};
use super::*;
use crate::applicant::{RightToWork, WorkRight};

const EXPECTED: &str =
    "What is your expected pay a year in INR, before tax? Write the number alone.";
const CURRENT: &str = "What is your current pay a year in INR, before tax? Write the number alone.";
const IN_DOLLARS: &str =
    "What is your expected pay a year in AUD, before tax? Write the number alone.";

/// A candidate who gave no fact, for a job in the country `job`.
fn new_in(job: &str) -> Me {
    let mut me = me(None, job);
    me.facts.work_rights.clear();
    me.facts.country = "IN".to_owned();
    me
}

/// `me` once they gave each fact.
fn with_own_answers(mut me: Me) -> Me {
    let rights = [
        ("IN", RightToWork::Unrestricted),
        ("AU", RightToWork::SponsorshipLater),
        ("US", RightToWork::SponsorshipNow),
    ];
    let rights = rights.map(|(country, right)| WorkRight {
        country: country.to_owned(),
        right: Some(right),
    });
    me.facts.work_rights = rights.to_vec();
    me.facts.notice = Some(Notice::Available);
    me.learned = [
        (EXPECTED, "46,00,000"),
        (CURRENT, "2300000"),
        (IN_DOLLARS, "150000"),
    ]
    .map(|(asked, answer)| answered(once(asked, &[]), answer))
    .to_vec();
    me
}

const SNOWFLAKE: &str = "Will you require company sponsorship now or in the future to maintain or extend your current work authorization status? This includes, but is not limited to, initial work permits (e.g., H-1B in the US, Highly Skilled Migrant in the Netherlands, or Blue Card in Poland/Germany, etc.) and any necessary change in current sponsorship.";

/// Questions on such a fact that stopped a run in the installed app by 2027-01-01, and that no rule reads whole.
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
        let asked = Field {
            section: heading.to_owned(),
            ..of("Current CTC", &[])
        };
        assert_eq!(says(&me, &asked, &[]), "writes INR 2,300,000", "{heading}");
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
            "asks the candidate",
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

#[test]
fn r11_47_a_model_gets_every_saved_fact_and_reads_which_ones_are_not_known() {
    let mut known = with_own_answers(new_in("IN"));
    known.facts.city = "Pune".to_owned();
    assert_eq!(
        known.sheet(),
        "Name:  \n\
         Lives now in: Pune, India\n\
         Right to work in Australia: yes now, with no sponsorship. Will need a visa from the employer, which is sponsorship, later\n\
         Right to work in India: yes, for any employer. Needs no visa and no sponsorship from an employer, now or later\n\
         Right to work in United States: only with a visa from the employer. Needs sponsorship now and later\n\
         Right to work in any other country or region: not known\n\
         Notice: none, 0 days. Can start at once, on 25 December 2026\n\
         Current pay a year, before tax: INR 2,300,000 (2300000), or INR 191,666 (191666) a month, or 23 lakhs a year (23 LPA)\n\
         Expected pay a year, before tax: AUD 150,000 (150000), or AUD 12,500 (12500) a month\n\
         Expected pay a year, before tax: INR 4,600,000 (4600000), or INR 383,333 (383333) a month, or 46 lakhs a year (46 LPA)\n\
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
        assert!(!sheet.contains("INR 4,600,000"), "{sheet}");
    }
}
