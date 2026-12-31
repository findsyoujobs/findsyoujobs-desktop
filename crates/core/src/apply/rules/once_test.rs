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

/// What Ema's form on Ashby and Point72's on Greenhouse ask in India, after the candidate told other
/// employers the same.
#[test]
fn r11_46_answers_to_other_employers_fill_the_next_form_and_ask_nothing() {
    let sponsors = format!("{NEEDS_VISA} (India)");
    let works = format!("{MAY_WORK} (India)");
    let me = Me {
        learned: vec![
            kept(&works, &YES_NO, "Yes"),
            kept(&sponsors, &YES_NO, "No"),
            kept(STOPPED[22].1, &YES_NO, "No"),
            kept("Notice Period (days)", &[], "0"),
            kept(
                "What is your notice period with your current employer?",
                &["Immediate Joiner"],
                "Immediate Joiner",
            ),
        ],
        ..new_in("IN")
    };
    let facts = me.facts.clone().or_from_answers(&me.learned);
    let me = Me { facts, ..me };
    let days = Field {
        kind: "number".to_owned(),
        ..of("Current Notice period (in days)", &[])
    };
    assert_eq!(says(&me, &days, &[]), "writes 0");
    for label in [
        "Are you legally authorized to work in the United States?",
        "Will you now or in the future require sponsorship for employment visa status (e.g. H1B visa status)?",
    ] {
        assert_eq!(
            says(&me, &of(label, &YES_NO), &YES_NO),
            "picks No",
            "{label}"
        );
    }
}

/// Point72's own 2 questions on Greenhouse, with a part of their list.
#[test]
fn r11_46_the_languages_that_the_candidate_writes_and_speaks_are_1_question() {
    let languages = ["Bengali", "French", "Hindustani", "Other", "None"];
    let asks = |how: &str| {
        of(
            &format!("In which language(s) are you fluent ({how}) other than English?"),
            &languages,
        )
    };
    let [written, spoken] = [asks("written"), asks("spoken")];
    let me = new_in("IN");
    let given = super::tests::told(&me, &written, &languages, "Hindustani");
    assert_eq!(
        given.asking.label,
        "In which language(s) are you fluent other than English?"
    );
    let me = Me {
        learned: vec![given],
        ..me
    };
    for asked in [written, spoken] {
        assert_eq!(says(&me, &asked, &languages), "picks Hindustani");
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

/// Fin's own question on Greenhouse.
#[test]
fn r11_46_a_note_on_sponsorship_does_not_turn_a_question_on_the_right_to_work_round() {
    let label = "Are you authorised to work in the country in which this role is located? (Fin sponsors immigration for some roles so we encourage you to still apply if you require sponsorship.)";
    let me = with_own_answers(new_in("IN"));
    assert_eq!(says(&me, &of(label, &YES_NO), &YES_NO), "picks Yes");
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
fn r11_46_the_apps_own_question_takes_a_right_a_notice_or_a_day_and_nothing_else() {
    let right = once(INDIA, &RIGHTS);
    let notice = once(NOTICE, &[]);
    let says = |asking: &Asking, answer: &str| match Fact::stated(asking, answer) {
        Ok(fact) => format!("{fact:?}"),
        Err(why) => why,
    };
    for (answer, stated) in [
        (
            RIGHTS[0],
            "Some(Right(WorkRight { country: \"IN\", right: Some(Unrestricted) }))",
        ),
        (
            RIGHTS[1],
            "Some(Right(WorkRight { country: \"IN\", right: Some(SponsorshipLater) }))",
        ),
        (
            RIGHTS[2],
            "Some(Right(WorkRight { country: \"IN\", right: Some(SponsorshipNow) }))",
        ),
        ("Yes", "the answer is none that the question offers"),
    ] {
        assert_eq!(says(&right, answer), stated);
    }
    let unread = "the answer is neither 0 to 730 days nor a date such as 2027-01-31";
    for (answer, stated) in [
        ("0", "Some(Notice(Available))"),
        ("Immediately", "Some(Notice(Available))"),
        ("30", "Some(Notice(Working { days: Some(30) }))"),
        ("60 days", "Some(Notice(Working { days: Some(60) }))"),
        ("2 Months", "Some(Notice(Working { days: Some(60) }))"),
        (
            "2027-01-31",
            "Some(Notice(Serving { last_day: Some(\"2027-01-31\") }))",
        ),
        ("731", unread),
        ("99999999999", unread),
        ("70000 weeks", unread),
        ("soon", unread),
        ("30 or 60", unread),
        ("2 months, or 1 with a buyout", unread),
    ] {
        assert_eq!(says(&notice, answer), stated, "{answer}");
    }
    assert_eq!(says(&once(EXPECTED, &[]), "50"), "None");
}

const MAY_WORK: &str =
    "Are you legally authorized to work in the country where this position will be worked?";
const NEEDS_VISA: &str = "Do you now, or will you in the future, require sponsorship?";
const ALONE: &str = "Are you authorized to work in India without visa sponsorship?";

#[test]
fn r11_46_yes_and_no_to_an_employer_state_a_right_only_when_they_leave_nothing_open() {
    use RightToWork::{SponsorshipLater, SponsorshipNow, Unrestricted};
    let may = |country| format!("{MAY_WORK} ({country})");
    let needs = |country| format!("{NEEDS_VISA} ({country})");
    let now_only = "Do you need a visa to work in India?".to_owned();
    let both = "Are you authorized to work in India or in Australia?".to_owned();
    let either =
        "Are you a person who needs sponsorship to work in India in the future?".to_owned();
    let alone = ALONE.to_owned();
    let handshake = STOPPED[22].1.to_owned();
    for (said, rights) in [
        (
            vec![(may("India"), "Yes"), (needs("India"), "No")],
            vec![("IN", Unrestricted)],
        ),
        (vec![(alone.clone(), "yes")], vec![("IN", Unrestricted)]),
        (
            vec![(may("Australia"), "Yes"), (needs("Australia"), "Yes")],
            vec![("AU", SponsorshipLater)],
        ),
        (vec![(handshake, "No")], vec![("US", SponsorshipNow)]),
        (
            vec![(may("India"), "No"), (needs("India"), "Yes")],
            vec![("IN", SponsorshipNow)],
        ),
        (
            vec![
                (may("Australia"), "Yes"),
                (needs("Australia"), "No"),
                (alone.clone(), "Yes"),
            ],
            vec![("AU", Unrestricted), ("IN", Unrestricted)],
        ),
        (vec![(may("India"), "Yes")], vec![]),
        (vec![(needs("India"), "No")], vec![]),
        (vec![(alone.clone(), "No")], vec![]),
        (vec![(may("India"), "Yes"), (now_only, "No")], vec![]),
        (vec![(may("India"), "Yes"), (either, "No")], vec![]),
        (vec![(both, "No")], vec![]),
        (vec![(MAY_WORK.to_owned() + " (Kelpie Pay)", "No")], vec![]),
        (vec![(alone.clone(), "Yes, I am a citizen")], vec![]),
        (vec![(may("India"), "No"), (alone.clone(), "Yes")], vec![]),
        (
            vec![(alone.clone(), "Yes"), (needs("India"), "Yes")],
            vec![],
        ),
        (
            vec![
                (alone, "Yes"),
                (STOPPED[15].1.to_owned(), "Yes"),
                (may("India"), "No"),
            ],
            vec![],
        ),
    ] {
        let learned: Vec<_> = said
            .iter()
            .map(|(asked, answer)| kept(asked, &YES_NO, answer))
            .collect();
        let found = Facts::default().or_from_answers(&learned).work_rights;
        let found: Vec<_> = found
            .iter()
            .map(|one| (one.country.as_str(), one.right))
            .collect();
        let rights: Vec<_> = rights
            .into_iter()
            .map(|(country, right)| (country, Some(right)))
            .collect();
        assert_eq!(found, rights, "{said:?}");
    }
}

#[test]
fn r11_46_an_exact_answer_to_an_employer_gives_the_notice() {
    let period = "What is your notice period with your current employer?";
    let both = "What is your expected salary and your notice period in days?";
    for (said, notice) in [
        (vec![("Notice Period (days)", "0")], Some(Notice::Available)),
        (
            vec![(period, "Immediate Joiner"), ("Notice Period (days)", "0")],
            Some(Notice::Available),
        ),
        (
            vec![(period, "30 Days")],
            Some(Notice::Working { days: Some(30) }),
        ),
        (
            vec![("Notice period in months", "2")],
            Some(Notice::Working { days: Some(60) }),
        ),
        (
            vec![("Notice Period?", "Immediate. I can join right away.")],
            None,
        ),
        (vec![(period, "30")], None),
        (
            vec![(period, "30 Days"), ("Notice Period (days)", "60")],
            None,
        ),
        (vec![(both, "30")], None),
        (vec![("Total relevant experience (in days)", "30")], None),
    ] {
        let learned: Vec<_> = said
            .iter()
            .map(|(asked, answer)| kept(asked, &[], answer))
            .collect();
        assert_eq!(
            Facts::default().or_from_answers(&learned).notice,
            notice,
            "{said:?}"
        );
    }
}

#[test]
fn r11_46_a_fact_in_applicant_details_wins_over_an_answer_to_an_employer() {
    let learned = [
        kept(ALONE, &[], "Yes"),
        kept("Notice Period (days)", &[], "0"),
    ];
    let german = WorkRight {
        country: "DE".to_owned(),
        right: None,
    };
    let saved = Facts {
        work_rights: vec![german.clone()],
        notice: Some(Notice::Working { days: None }),
        ..Facts::default()
    };
    let facts = saved.or_from_answers(&learned);
    assert_eq!(facts.work_rights, [german]);
    assert_eq!(facts.notice, Some(Notice::Working { days: None }));
}

#[test]
fn r11_46_pay_and_nationality_that_an_employer_got_fill_another_employers_form() {
    let pay = of("Expected Compensation", &[]);
    let asked = format!("asks once: {EXPECTED}");
    for (said, answer) in [
        (
            vec![("Expected CTC? (Fixed)", "INR 50 LPA")],
            "writes INR 5,000,000",
        ),
        (
            vec![
                ("Expected CTC? (Fixed)", "INR 50 LPA"),
                ("Please confirm your salary expectations", "INR 50 LPA"),
            ],
            "writes INR 5,000,000",
        ),
        (
            vec![
                ("Expected CTC? (Fixed)", "INR 50 LPA"),
                ("Please confirm your salary expectations", "INR 60 LPA"),
            ],
            &asked,
        ),
        (vec![("Current CTC? (Fixed)", "INR 25 LPA")], &asked),
        (
            vec![("What is your current and expected CTC?", "INR 50 LPA")],
            &asked,
        ),
        (vec![("Expected CTC? (Fixed)", "50 LPA")], &asked),
        (vec![("Expected CTC? (Fixed)", "INR 50")], &asked),
        (
            vec![("Expected CTC? (Fixed)", "INR 50 LPA, open to talk")],
            &asked,
        ),
        (vec![("Which award did you win?", "INR 50 LPA")], &asked),
    ] {
        let learned = said
            .iter()
            .map(|(asked, answer)| kept(asked, &[], answer))
            .collect();
        let me = Me {
            learned,
            ..new_in("IN")
        };
        assert_eq!(says(&me, &pay, &[]), answer, "{said:?}");
        let abroad = Me {
            learned: me.learned,
            ..new_in("AU")
        };
        let asked = format!("asks once: {IN_DOLLARS}");
        assert_eq!(says(&abroad, &pay, &[]), asked, "{said:?}");
    }
    let asked = format!("asks once: {NATIONALITY}");
    for (said, answer) in [
        (vec![("Nationality", "Indian")], "writes Indian"),
        (
            vec![
                ("Nationality", "Indian"),
                ("Please indicate your nationality", "Irish"),
            ],
            &asked,
        ),
        (
            vec![("Which nationality do your clients have?", "Irish")],
            &asked,
        ),
    ] {
        let learned = said
            .iter()
            .map(|(asked, answer)| kept(asked, &[], answer))
            .collect();
        let me = Me {
            learned,
            ..new_in("IN")
        };
        assert_eq!(
            says(&me, &of("What is your nationality?", &[]), &[]),
            answer,
            "{said:?}"
        );
    }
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
