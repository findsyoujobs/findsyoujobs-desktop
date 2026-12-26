use super::*;
use crate::apply::legal_test::{field, offer};
use crate::countries::find;
use crate::error::CoreError;

const NAMES: Names = Names {
    company: "Kelpie Pay Ltd",
    title: "Data engineer",
    place: None,
};

fn radio(label: &str) -> Field {
    field(["", "", label, ""], Control::Radio)
}

#[test]
fn a_question_is_read_when_the_app_knows_every_word_that_a_form_says_around_it() {
    let label = "Are you willing to relocate for this role?";
    let read = |field: &Field, choices: &[&str]| {
        let choices = offer(choices);
        let question = Question::new(field, &choices, &NAMES);
        question.read(&["will"]).is_some()
    };
    let around = format!("{label} * Required Yes No");
    let plain = field(["Application", "", label, &around], Control::Radio);
    assert!(read(&plain, &["Yes", "No"]));
    for word in ["zorble", "visa", "permanently", "Germany", "German"] {
        let said = |text: &str| format!("{text} {word}");
        for (part, field, choices) in [
            ("label", radio(&said(label)), ["Yes", "No"]),
            (
                "heading",
                field([word, "", label, ""], Control::Radio),
                ["Yes", "No"],
            ),
            (
                "group",
                field(["", word, label, ""], Control::Radio),
                ["Yes", "No"],
            ),
            (
                "help",
                field(["", "", label, &said(&around)], Control::Radio),
                ["Yes", "No"],
            ),
            ("options", radio(label), [&*said("Yes"), "No"]),
        ] {
            assert!(!read(&field, &choices), "{word} in the {part}");
        }
    }
    let format = Field {
        format: "Visa type".to_owned(),
        ..radio(label)
    };
    assert!(!read(&format, &["Yes", "No"]), "the format");
    let long = field(["", "", label, &"to ".repeat(1_334)], Control::Radio);
    assert!(!read(&long, &["Yes", "No"]), "a help text with its end cut");
}

#[test]
fn a_question_for_the_right_to_work_says_what_it_asks_and_where() {
    let (may, any, needs, ever) = (
        "may work",
        "may work for any employer",
        "needs sponsorship",
        "needs sponsorship now or later",
    );
    let two: &[&str] = &["Yes", "No"];
    for (label, choices, asked) in [
        (
            "Are you authorized to work in the US?",
            two,
            Some((may, "US")),
        ),
        (
            "Are you authorized to work in this country?",
            two,
            Some((may, "")),
        ),
        ("Are you authorized to work for us?", two, None),
        ("Can you legally work here?", two, None),
        ("Are you able to work in Germany?", two, Some((may, "DE"))),
        ("Are you able to work here?", two, None),
        (
            "Are you eligible to work for any employer in South Sudan?",
            two,
            Some((any, "SS")),
        ),
        ("Do you require visa sponsorship?", two, Some((needs, ""))),
        (
            "Will you now or in the future require sponsorship from Kelpie Pay?",
            two,
            Some((ever, "")),
        ),
        ("Will you not require sponsorship?", two, None),
        (
            "Will you work in this country? Do you require sponsorship?",
            two,
            None,
        ),
        (
            "Are you and your spouse authorized to work in India?",
            two,
            None,
        ),
        ("Are you authorized to work in India and Nepal?", two, None),
        ("Are you authorized to work in India until 2027?", two, None),
        ("Are you authorized to work in New Jersey?", two, None),
        ("I am authorized to work in India", two, None),
        (
            "Do you require sponsorship for your right to work in your current location?",
            two,
            Some((needs, "")),
        ),
        (
            "Are you authorized to work in your country of residence?",
            two,
            Some((may, "")),
        ),
        (
            "Are you authorized to work in India in your current location?",
            two,
            None,
        ),
        (
            "Do you require sponsorship to work in your country?",
            two,
            None,
        ),
        (
            "Are you authorized to work in India?",
            &["Yes, I am authorized to work in India", "No, I am not"],
            Some((may, "IN")),
        ),
        (
            "Are you authorized to work in India?",
            &["Yes, as a citizen", "No"],
            None,
        ),
        (
            "Do you require sponsorship now or in the future?",
            &["Yes, now", "Yes, in the future", "No"],
            None,
        ),
    ] {
        let (field, choices) = (radio(label), offer(choices));
        let permit = Question::new(&field, &choices, &NAMES).permit();
        let found = permit.as_ref().map(|permit| {
            let named = permit.named.map_or("", |country| country.code);
            (permit.key(), named)
        });
        assert_eq!(found, asked, "{label} {choices:?}");
    }
}

#[test]
fn a_right_answers_only_what_it_settles() {
    use RightToWork::{SponsorshipLater, SponsorshipNow, Unrestricted};
    for (asks_need, is_wide, answers) in [
        (false, false, [Some(true), Some(true), Some(false)]),
        (false, true, [Some(true), None, Some(false)]),
        (true, false, [Some(false), None, Some(true)]),
        (true, true, [Some(false), Some(true), Some(true)]),
    ] {
        let permit = Permit {
            named: None,
            asks_need,
            is_wide,
        };
        let found = [Unrestricted, SponsorshipLater, SponsorshipNow];
        assert_eq!(found.map(|right| permit.answer(right)), answers);
    }
}

#[test]
fn a_model_reads_only_a_question_about_work_with_no_word_of_the_law() {
    let resume = Said::new(
        "Built Kafka pipelines. Moved 40M visa payments. Settled refunds. An engineer for Indian banks.",
    );
    for (label, control, choices, is_read) in [
        (
            "Do you know Kafka?",
            Control::Radio,
            &["Yes", "No"][..],
            true,
        ),
        ("Do you know COBOL?", Control::Radio, &["Yes", "No"], false),
        (
            "Years of Kafka experience",
            Control::Select,
            &["0-2", "3+"],
            true,
        ),
        (
            "Have you managed visa payments?",
            Control::Radio,
            &["Yes", "No"],
            false,
        ),
        (
            "Which role do you have?",
            Control::Select,
            &["Citizen", "Engineer"],
            false,
        ),
        (
            "Highest level of education",
            Control::Select,
            &["Degree from Germany", "Other"],
            false,
        ),
        (
            "What excites you about this role?",
            Control::LongText,
            &[],
            true,
        ),
        (
            "What excites you about Nepal?",
            Control::LongText,
            &[],
            false,
        ),
        ("What is home to you?", Control::LongText, &[], false),
        (
            "Are you an engineer with experience?",
            Control::Radio,
            &["Yes", "No"],
            true,
        ),
        (
            "Are you an Indian engineer with experience?",
            Control::Radio,
            &["Yes", "No"],
            false,
        ),
        ("Where do you work from?", Control::LongText, &[], false),
        (
            "Are you in a large team?",
            Control::Radio,
            &["Yes", "No"],
            false,
        ),
    ] {
        let (field, choices) = (field(["", "", label, ""], control), offer(choices));
        let question = Question::new(&field, &choices, &NAMES);
        assert_eq!(question.is_about_work(&resume), is_read, "{label}");
    }
}

#[test]
fn a_text_that_says_what_the_candidate_is_or_did_is_more_than_a_wish() {
    for (label, says_so) in [
        ("I agree to be contacted about this job in India", false),
        ("I agree that I am in India", true),
        ("I confirm that I have lived in India", true),
    ] {
        let (field, none) = (radio(label), offer(&[]));
        let question = Question::new(&field, &none, &NAMES);
        assert_eq!(question.says_of_self(), says_so, "{label}");
    }
}

#[test]
fn a_heading_that_repeats_the_job_or_the_page_changes_no_question() -> Result<(), CoreError> {
    let place = Located {
        city: Some("Berlin".to_owned()),
        region: None,
        country: find("DE")?,
    };
    let names = Names {
        place: Some(&place),
        ..NAMES
    };
    let label = "Are you willing to relocate for this role?";
    let choices = offer(&["Yes", "No"]);
    let read = |heading: &str, names: &Names| {
        let field = field([heading, "", label, ""], Control::Radio);
        let question = Question::new(&field, &choices, names);
        let is_read = question.read(&["will"]).is_some();
        (is_read, question.wording().0, question.lands.len())
    };
    let under = |heading: &str| read(heading, &names);
    let (is_read, bare, _) = under("");
    assert!(is_read);
    for (heading, lands) in [
        ("DATA ENGINEER II APPLICATION QUESTIONS (REQUIRED)", 0),
        ("Backend - Senior Technical Lead", 0),
        ("Kelpie Pay application form", 0),
        ("Relocate for this role", 0),
        ("BERLIN", 0),
        ("[GERMANY] Data questions", 1),
        ("Errors found", 0),
        ("Your form needs corrections", 0),
        ("Autofill completed!", 0),
    ] {
        assert_eq!(under(heading), (true, bare.clone(), lands), "{heading}");
    }
    for heading in [
        "France",
        "Engineer in France",
        "Munich",
        "Visa",
        "Visa required",
        "Citizenship",
        "Relatives",
        "Criminal record",
        "Salary",
        "Zorble",
    ] {
        let (is_read, key, _) = under(heading);
        assert!(!is_read && key != bare, "{heading} {key}");
    }
    let title = "Visa sponsorship specialist";
    let (is_read, key, _) = read("Visa sponsorship", &Names { title, ..names });
    assert!(!is_read && key != bare, "a part of the title: {key}");
    Ok(())
}

#[test]
fn a_class_of_plain_words_holds_no_word_of_the_law() {
    let lines = WORDS.lines().map(|line| line.split_once('|'));
    let lines: Option<Vec<(&str, &str)>> = lines.collect();
    let lines = lines.unwrap_or_default();
    assert!(!lines.is_empty(), "a line names no class");
    let of_the_law = [
        "legal", "two", "people", "right", "may", "needs", "money", "crime", "pay", "wanted",
        "earned", "office",
    ];
    let mut shared = Vec::new();
    for (class, words) in lines {
        let is_phrase = ["same", "say"].contains(&class);
        assert_eq!(words.contains('='), is_phrase, "{class}|{words}");
        if !is_phrase && !of_the_law.contains(&class) {
            let words = words.split(' ').filter(|word| is_loaded(word));
            shared.extend(words.map(|word| (class, word)));
        }
    }
    assert_eq!(shared, [("place", "country")]);
}
