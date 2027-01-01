use super::super::form::{Control, Field};
use super::once::once;
use super::tests::{answered, field, key_of, me, says, says_at, told};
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
        (EXPECTED, "50,00,000"),
        (CURRENT, "2500000"),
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

/// The headings of the checks of 2027-01-01, and "Work contact". Some name another person and some a job, and no
/// list of words tells them apart.
const OF_ANYBODY: [&str; 103] = [
    "About you and your family",
    "Accompanying dependants",
    "Accompanying family members",
    "Angaben zum Ehepartner",
    "Applicant 2",
    "Beneficiary",
    "Brother",
    "Brother / Sister",
    "Child 1",
    "Child Care Assistant",
    "Child and Family",
    "Child and Family Social Worker",
    "Children and Family",
    "Children's Nurse",
    "Children's details",
    "Co-applicant",
    "Coapplicant",
    "Current manager",
    "Daughter",
    "De facto partner details",
    "Dependent Details (if any)",
    "Details of dependants",
    "Details of your family members living with you",
    "Direct Manager",
    "Direct supervisor",
    "Domestic Child Care",
    "Ehepartner",
    "Emergency Contact 1",
    "Emergency contact details",
    "Employee referral",
    "Family",
    "Family Background",
    "Family Law Partner",
    "Family Member 1",
    "Family Members",
    "Family Particulars",
    "Family Partner",
    "Family Support Worker",
    "Family office analyst",
    "Father / Husband details",
    "Father and Child",
    "Father's / Husband's Name and Details",
    "Fiancé(e)",
    "Guarantor",
    "Guardian",
    "Hiring manager",
    "Household members",
    "In-laws",
    "Information about your spouse",
    "Joint applicant",
    "Kids",
    "Legal Guardian",
    "Line manager",
    "Manager",
    "Manager Details",
    "Manager details",
    "Manager's details",
    "Manager, Family Office",
    "Most Recent Manager",
    "Mother and Baby Unit",
    "Next of kin",
    "Nominee details",
    "Other applicant",
    "Parent / Guardian Information",
    "Parent Partner",
    "Parent company",
    "Parent/Guardian 1",
    "Parental leave cover",
    "Parents' details",
    "Particulars of spouse",
    "Partner",
    "Personal and Family Information",
    "Personal details / Family details",
    "Please tell us about your spouse",
    "Previous manager",
    "Product Manager",
    "Professional References",
    "Recruiter",
    "Referee 2",
    "Reference 1",
    "Referral",
    "Relative working with us",
    "Relatives",
    "Reporting Manager Details",
    "Reporting manager",
    "Second applicant",
    "Secondary applicant",
    "Sister",
    "Son",
    "Son / Daughter",
    "Spouse (if married)",
    "Spouse / Partner",
    "Spouse Particulars",
    "Spouse details (only if applicable)",
    "Spouse or de facto partner",
    "Spouse/Partner Information",
    "Supervisor Information",
    "The Guardian",
    "Work Manager",
    "Work Supervisor",
    "Work and Family",
    "Work contact",
    "Your supervisor",
];
/// Questions on a fact, each with the answer that the candidate gave or the rule takes from their facts.
const OF_THE_FACTS: [(&str, &[&str], &str); 12] = [
    ("Nationality", &[], "writes Indian"),
    ("Nationality", &["Indian", "American"], "picks Indian"),
    ("Are you authorized to work in India?", &YES_NO, "picks Yes"),
    ("Current CTC", &[], "writes INR 2,500,000"),
    ("Expected salary", &[], "writes INR 5,000,000"),
    ("Notice period", &[], "writes Available immediately"),
    ("Date of birth", &[], "writes 1995-04-12"),
    ("Gender", &["Female", "Male"], "picks Female"),
    ("Marital status", &["Single", "Married"], "picks Single"),
    (
        "LinkedIn profile",
        &[],
        "writes https://linkedin.com/in/asha-verma",
    ),
    ("Years of experience", &[], "writes 7"),
    ("Email", &[], "writes asha@example.com"),
];

/// A field under headings that no model has read yet.
fn under(section: &str, within: &str, asked: Field) -> (FieldKey, Field) {
    let asked = Field {
        section: section.to_owned(),
        within: within.to_owned(),
        ..asked
    };
    (key_of(&asked), asked)
}

fn with_every_fact() -> Me {
    let mut me = with_own_answers(new_in("IN"));
    me.facts.linkedin = "https://linkedin.com/in/asha-verma".to_owned();
    me.facts.email = "asha@example.com".to_owned();
    for (label, options, answer) in [
        ("Nationality", &[][..], "Indian"),
        ("Nationality", &["Indian", "American"], "Indian"),
        ("Date of birth", &[], "1995-04-12"),
        ("Gender", &["Female", "Male"], "Female"),
        ("Marital status", &["Single", "Married"], "Single"),
        ("Years of experience", &[], "7"),
    ] {
        let asked = told(&me, &of(label, options), options, answer);
        me.learned.push(asked);
    }
    me
}

#[test]
fn r11_47_no_fact_goes_in_under_a_heading_that_names_somebody_or_that_nobody_read() {
    let me = with_every_fact();
    for heading in OF_ANYBODY {
        for (label, options, own) in OF_THE_FACTS {
            for (section, within) in [(heading, ""), ("", heading), ("Personal details", heading)] {
                for required in [true, false] {
                    let (key, field) = under(section, within, of(label, options));
                    let says = |is_of_another| {
                        let field = Field {
                            required,
                            is_of_another,
                            ..field.clone()
                        };
                        says_at(&me, &key, &field, options)
                    };
                    let nothing = ["leaves it", "asks the candidate"][usize::from(required)];
                    let place = format!("{section} {within}: {label}");
                    assert_eq!(says(None), nothing, "{place}");
                    assert_eq!(says(Some(true)), nothing, "{place}");
                    assert_eq!(says(Some(false)), own, "{place}");
                }
            }
        }
    }
}

/// The headings are of live forms on Ashby, Greenhouse, Lever and Workable.
#[test]
fn r11_47_a_fact_under_the_candidates_own_heading_is_theirs() {
    let me = with_own_answers(new_in("IN"));
    for heading in [
        "",
        "Phone",
        "Autofill from resume",
        "Autofill completed!",
        "Details",
        "Preliminary questions",
        "Application Questions",
        "Apply for this Job",
        "SCREENING QUESTIONS",
        "GENERAL SCREENING QUESTION",
        "Personal information",
        "About You",
        "COMPENSATION DETAILS",
        "CURRENT/EXPECTED CTC",
        "NOTICE PERIOD",
        "Work history",
        "Right to Work",
        "Eligibility and Availability",
        "Available Positions & Job Descriptions",
        "Current CTC*",
        "Contact Info",
    ] {
        let (key, field) = under(heading, "", of("Current CTC", &[]));
        let answer = says_at(&me, &key, &field, &[]);
        assert_eq!(answer, "writes INR 2,500,000", "{heading}");
    }
    let repeated = "What is your notice period?*";
    let (key, field) = under(repeated, "", of(repeated, &[]));
    let answer = says_at(&me, &key, &field, &[]);
    assert_eq!(answer, "writes Available immediately");
}

/// The heading and the label are of a live form on Jotform (232334932996163).
#[test]
fn r11_47_pay_in_a_job_of_the_resume_asks_nobody_whose_it_is() {
    let me = with_own_answers(new_in("IN"));
    let (key, field) = under("Work Experience:", "", of("Salary", &[]));
    assert_eq!(says_at(&me, &key, &field, &[]), "asks a model");
}

#[test]
fn r11_47_a_month_of_a_start_date_is_a_fact_under_the_heading_over_its_group() {
    let me = with_own_answers(new_in("IN"));
    let whose = |section: &str| {
        let (key, field) = under(section, "Earliest start date", of("Month", &[]));
        says_at(&me, &key, &field, &[])
    };
    assert_eq!(whose("Partner"), "asks the candidate");
    assert_ne!(whose("Availability"), "asks the candidate");
}

/// The label in the last row is a notice period in German, which no rule reads.
#[test]
fn r11_47_an_answer_about_somebody_else_is_no_fact_of_the_candidate_and_no_fact_fills_it() {
    let asks = "asks the candidate";
    for (heading, label, options, own, theirs) in [
        ("Partner", "Nationality", &[][..], "Indian", "American"),
        (
            "Spouse details",
            "Date of birth",
            &[],
            "1995-04-12",
            "1990-01-02",
        ),
        (
            "Conjoint(e)",
            "Gender",
            &["Female", "Male"],
            "Female",
            "Male",
        ),
        (
            "B\u{fc}rge",
            "K\u{fc}ndigungsfrist",
            &[],
            "sofort",
            "3 Monate",
        ),
    ] {
        let new = with_own_answers(new_in("IN"));
        let asked = of(label, options);
        let (key, of_them) = under(heading, "", of(label, options));
        let gave = |question: Question, company: &str| Me {
            learned: [new.learned.clone(), vec![question]].concat(),
            company: company.to_owned(),
            ..new_in("IN")
        };
        let given = told(&new, &of_them, options, theirs);
        let label_there = format!("{heading}: {label} (Kelpie Pay)");
        assert_eq!(given.asking.label, label_there);
        let here = gave(given.clone(), "Kelpie Pay");
        assert!(says_at(&here, &key, &of_them, options).ends_with(theirs));
        assert!(!says(&here, &asked, options).ends_with(theirs), "{label}");
        let elsewhere = gave(given, "Brightwater");
        assert_eq!(says_at(&elsewhere, &key, &of_them, options), asks);
        assert!(!says(&elsewhere, &asked, options).ends_with(theirs));
        let told = gave(told(&new, &asked, options, own), "Kelpie Pay");
        assert!(says(&told, &asked, options).ends_with(own), "{label}");
        assert_eq!(says_at(&told, &key, &of_them, options), asks);
    }
}

#[test]
fn r11_47_a_question_that_no_fact_and_no_model_answers_goes_to_the_candidate() {
    let known = with_own_answers(new_in("IN"));
    let nowhere = Me {
        job_in: None,
        ..new_in("IN")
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
