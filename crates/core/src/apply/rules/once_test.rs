use super::super::form::{Control, Field};
use super::once::{Fact, once};
use super::tests::{answered, field, me, read_in_order, says, says_at};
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

/// Each question on such a fact that stopped a run in the installed app by 2027-01-01.
const STOPPED: [Case; 27] = [
    (
        "AU",
        "For Snowflake to anticipate possible immigration timelines and obligations, could you confirm you are currently authorized to work in the country to which you are applying?",
        &["YES", "NO"],
        AUSTRALIA,
        "picks YES",
    ),
    (
        "AU",
        "Will you require company sponsorship now or in the future to maintain or extend your current work authorization status? This includes, but is not limited to, initial work permits (e.g., H-1B in the US, Highly Skilled Migrant in the Netherlands, or Blue Card in Poland/Germany, etc.) and any necessary change in current sponsorship.",
        &["YES", "NO"],
        AUSTRALIA,
        "picks YES",
    ),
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
        "IN",
        "What is the minimum annual base compensation you would accept for this role",
        &[],
        EXPECTED,
        "writes INR 5,000,000",
    ),
    (
        "IN",
        "If you were to receive an offer from us today, how soon can you start?",
        &[],
        NOTICE,
        "writes 25 December 2026",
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
        "Could you please let us know a rough idea of your salary expectations? Include type of currency.",
        &[],
        EXPECTED,
        "writes INR 5,000,000",
    ),
    (
        "IN",
        "Are you legally authorized to work in the country (India) in which this role is located?",
        &YES_NO,
        INDIA,
        "picks Yes",
    ),
    (
        "IN",
        "Do you now or in the future require Visa sponsorship for employment? Please note that visa sponsorship is not automatically provided for all positions and varies depending on the specific role and its requirements.",
        &YES_NO,
        INDIA,
        "picks No",
    ),
    (
        "IN",
        "Current CTC? (Fixed)",
        &[],
        CURRENT,
        "writes INR 2,500,000",
    ),
    (
        "IN",
        "Expected CTC? (Fixed)",
        &[],
        EXPECTED,
        "writes INR 5,000,000",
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

fn of(label: &str, options: &[&str]) -> Field {
    let control = match options.is_empty() {
        true => Control::Text,
        false => Control::Radio,
    };
    field(label, control, true)
}

#[test]
fn r11_46_a_form_that_needs_a_fact_gets_the_apps_own_question_and_then_its_answer() {
    for (job, label, options, own, filled) in STOPPED {
        let asked = of(label, options);
        let me = new_in(job);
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
fn r11_46_a_field_that_no_answer_of_the_apps_own_fits_keeps_the_forms_words() {
    let known = with_own_answers(new_in("IN"));
    let status = ["Citizen", "Permanent resident", "Visa holder"];
    let seasats = [
        "I am authorized to work in the U.S. without sponsorship now and in the future.",
        "I am authorized to work in the U.S. without sponsorship now, but I will need sponsorship in the future.",
        "I need sponsorship now to be authorized to work in the U.S.",
    ];
    for (label, options) in [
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
        ("Please indicate your nationality", &["India", "Ireland"]),
        ("Are you a citizen of the United States?", &["YES", "NO"]),
    ] {
        for me in [&new_in("IN"), &known] {
            let asked = says(me, &of(label, options), options);
            assert_eq!(asked, "asks the candidate", "{label}");
        }
    }
    let nowhere = Me {
        job_in: None,
        ..new_in("IN")
    };
    let bare = "Will you now or in the future require sponsorship?";
    let asked = says(&nowhere, &of(bare, &YES_NO), &YES_NO);
    assert_eq!(asked, "asks the candidate");
    let of_another = Field {
        section: "Emergency Contact".to_owned(),
        ..of("Nationality", &[])
    };
    assert_eq!(says(&known, &of_another, &[]), "asks the candidate");
}

type Reading = (
    &'static str,
    &'static [(&'static str, RightToWork)],
    &'static str,
    &'static str,
);

const HOME: &[(&str, RightToWork)] = &[("IN", RightToWork::Unrestricted)];
const BY_A_US_EMPLOYER: &[(&str, RightToWork)] = &[("US", RightToWork::SponsorshipNow)];
const FOR_NOW: &[(&str, RightToWork)] = &[("IN", RightToWork::SponsorshipLater)];
const IN_THE_US: &[(&str, RightToWork)] = &[("US", RightToWork::Unrestricted)];

/// No live form in the lab asks these in 1 question. The last 2 join the words of 2 recorded ones.
const NOT_RECORDED: [Reading; 5] = [
    (
        "IN",
        HOME,
        "Do you need a work permit or sponsorship to work in India?",
        "asks a model",
    ),
    (
        "IN",
        HOME,
        "Are you authorized to work in the United States or Canada?",
        "asks the candidate",
    ),
    (
        "IN",
        HOME,
        "Do you require sponsorship, or are you authorized to work for any employer?",
        "asks a model",
    ),
    (
        "IN",
        FOR_NOW,
        "Loopio does not offer sponsorship. Are you legally authorized to work in India?",
        "asks a model",
    ),
    (
        "IN",
        HOME,
        "Will you now or in the future require sponsorship for employment visa status? Applicants should not require employment sponsorship.",
        "picks No",
    ),
];

/// What live forms asked.
const PERMITS: [Reading; 18] = [
    (
        "IN",
        HOME,
        "Will you now or in the future require work authorization sponsorship?",
        "picks No",
    ),
    (
        "US",
        BY_A_US_EMPLOYER,
        "Will you now or in the future require work authorization sponsorship?",
        "picks Yes",
    ),
    (
        "US",
        IN_THE_US,
        "Applicants must be legally authorized to work fulltime in the U.S. and should not require employment sponsorship now or in the future. Are you legally authorized to work in the United States?",
        "picks Yes",
    ),
    (
        "IN",
        HOME,
        "Are you authorised to work in the country in which this role is located? (Fin sponsors immigration for some roles so we encourage you to still apply if you require sponsorship.)",
        "asks a model",
    ),
    (
        "US",
        IN_THE_US,
        "Are you authorized to work in the United States? We are unable to offer sponsorship at this time.",
        "asks a model",
    ),
    (
        "IN",
        HOME,
        "Do you, now or in the future, require a work permit, visa, or additional right to work support for the country where you are applying to work?",
        "asks a model",
    ),
    (
        "IN",
        HOME,
        "Will you require work authorization of any kind?",
        "asks a model",
    ),
    (
        "IN",
        HOME,
        "Do you hold a valid work permit for the country where the job is located?",
        "asks a model",
    ),
    (
        "IN",
        HOME,
        "Are you currently authorised to work in the country of the job without any restrictions?",
        "asks a model",
    ),
    (
        "IN",
        HOME,
        "Loopio does not offer sponsorship. Candidates must be legally authorized to work in India without requiring employer sponsorship. Please confirm you meet this requirement.",
        "picks Yes",
    ),
    (
        "US",
        BY_A_US_EMPLOYER,
        "Please read the following question carefully and answer accurately: Are you legally authorized to work in the United States without company-provided visa sponsorship? Note: Candidates who DO require current or future visa sponsorship from the company should answer \u{201c}NO\".",
        "picks No",
    ),
    (
        "IN",
        HOME,
        "Will you now or in the future require the company to provide visa sponsorship (or a work permit) to work in this country of employment?",
        "picks No",
    ),
    (
        "US",
        HOME,
        "Are you legally authorized to work in the country you reside?",
        "picks Yes",
    ),
    (
        "US",
        HOME,
        "Are you authorized to work in the country you currently reside in?",
        "picks Yes",
    ),
    (
        "US",
        HOME,
        "Are you legally authorized to work in the country you are based in?",
        "picks Yes",
    ),
    (
        "US",
        HOME,
        "Do you now or in the future require visa sponsorship to continue working in your country of residence?",
        "picks No",
    ),
    (
        "US",
        HOME,
        "Do you require sponsorship by an employer for your right to work in your current location?",
        "picks No",
    ),
    (
        "IN",
        HOME,
        "Are you legally authorized to work in the country (India) in which this role is located?",
        "picks Yes",
    ),
];

fn with_rights(job: &str, rights: &[(&str, RightToWork)]) -> Me {
    let mut me = new_in(job);
    let right = |(country, right): &(&str, RightToWork)| WorkRight {
        country: (*country).to_owned(),
        right: Some(*right),
    };
    me.facts.work_rights = rights.iter().map(right).collect();
    me
}

#[test]
fn r11_46_a_rule_answers_a_question_on_a_permit_only_when_it_reads_the_whole_question() {
    for (job, rights, label, wanted) in PERMITS.into_iter().chain(NOT_RECORDED) {
        let asked = of(label, &YES_NO);
        let me = with_rights(job, rights);
        assert_eq!(says(&me, &asked, &YES_NO), wanted, "{label}");
    }
}

#[test]
fn r11_46_a_model_reads_a_question_on_a_permit_only_once_the_candidate_told_every_right() {
    let two = "Are you authorized to work in the United States or Canada?";
    let permit = "Do you need a work permit or sponsorship to work in India?";
    let both = [
        ("US", RightToWork::SponsorshipNow),
        ("CA", RightToWork::SponsorshipNow),
    ];
    for (rights, label, wanted) in [
        (&both[..], two, "asks a model"),
        (&both[..1], two, "asks the candidate"),
        (HOME, permit, "asks a model"),
    ] {
        let me = with_rights("IN", rights);
        assert_eq!(says(&me, &of(label, &YES_NO), &YES_NO), wanted, "{label}");
    }
    let new = says(&new_in("IN"), &of(permit, &YES_NO), &YES_NO);
    assert_eq!(new, format!("asks once: {INDIA}"));
    let ticked = field(permit, Control::Checkbox, true);
    let me = with_rights("IN", HOME);
    assert_eq!(says(&me, &ticked, &[]), "asks the candidate");
}

/// Snowflake's own question names 4 countries as examples of visas.
#[test]
fn r11_46_an_answer_counts_for_the_countries_that_the_question_names_or_for_the_jobs() {
    let me = new_in("AU");
    let snowflake = STOPPED[1].1;
    assert_eq!(me.question(snowflake).1, format!("{snowflake} (Australia)"));
    let two = "Are you authorized to work in the United States or Canada?";
    assert_eq!(me.question(two).1, two);
    assert!(!is_threshold(&Said::new(snowflake)));
}

/// The question and the answer that an employer got, then what another employer asks.
#[test]
fn r11_46_an_answer_to_an_employers_own_question_fills_that_question_and_states_no_fact() {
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
fn r11_46_a_saved_language_fills_the_same_question_again() {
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
fn r11_46_the_own_pay_answer_wins_over_what_an_employer_got() {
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
fn r11_46_a_new_answer_on_1_country_replaces_the_old_right_and_no_other() {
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
fn r11_46_the_apps_own_question_takes_a_right_a_notice_or_a_day_and_nothing_else() {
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
fn r11_46_the_apps_own_pay_question_takes_1_amount_in_its_own_currency() {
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
fn r11_46_a_question_for_pay_and_notice_asks_for_each_fact_that_is_missing() {
    let label = "What is your current and expected salary? Please provide a specific amount. What is your notice period?";
    let me = new_in("IN");
    let asked = says(&me, &of(label, &[]), &[]);
    let wanted = format!("asks once: {CURRENT} | {EXPECTED} | {NOTICE}");
    assert_eq!(asked, wanted);
    let filled = says(&with_own_answers(me), &of(label, &[]), &[]);
    let wanted = "writes Current: INR 2,500,000. Expected: INR 5,000,000. Notice period: Available immediately";
    assert_eq!(filled, wanted);
}

#[test]
fn r11_46_a_model_reads_each_fact_but_the_nationality() {
    let sheet = with_own_answers(new_in("IN")).sheet();
    for line in [
        "Right to work in IN: may work there with no visa from an employer",
        "Right to work in US: needs a visa from the employer to start",
        "Notice: 0 days",
        "Expected pay a year: INR 5,000,000",
    ] {
        assert!(sheet.lines().any(|one| one == line), "{line} in {sheet}");
    }
    assert!(!sheet.contains("Indian"), "{sheet}");
    let mut found = with_own_answers(new_in("IN"));
    found.floor = Some((6_000_000, "INR".to_owned()));
    assert!(found.sheet().contains("INR 6,000,000"));
}

/// A candidate who lives in India and works for an employer there, for a job in Australia.
#[test]
fn r11_46_current_pay_is_in_the_currency_of_the_candidates_own_country() {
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
