use super::gate::Proof;
use super::*;
use crate::applicant::WorkRight;

const YES_NO: [&str; 2] = ["Yes", "No"];

/// A candidate who said `right` of Germany, for a job in the country `job`.
fn me(right: Option<RightToWork>, job: &str) -> Me {
    let facts = Facts {
        work_rights: vec![WorkRight {
            country: "DE".to_owned(),
            right,
        }],
        ..Facts::default()
    };
    let country = COUNTRIES.iter().find(|country| country.code == job);
    Me {
        facts,
        about: About::default(),
        place: country.map(|country| Located {
            city: None,
            region: None,
            country,
        }),
        floor: None,
        learned: HashMap::new(),
        company: "Kelpie Pay".to_owned(),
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
        multiple: control == Control::Checkboxes,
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

/// What `me` says to a field, as 1 word and the answer.
fn says(me: &Me, field: &Field, options: &[&str]) -> String {
    let key = FieldKey {
        section: String::new(),
        within: String::new(),
        label: field.label.clone(),
        nth: 0,
    };
    let options: Vec<String> = options.iter().map(|&option| option.to_owned()).collect();
    match me.decide(&key, field, &options) {
        Decision::Fill(answer) => match answer.fill() {
            Fill::Pick(labels) => format!("picks {}", labels.join(", ")),
            Fill::Text(text) => format!("writes {text}"),
            Fill::Tick(on) => format!("ticks {on}"),
            fill => format!("fills {fill:?}"),
        },
        Decision::Leave => "leaves it".to_owned(),
        Decision::AskModel => "asks a model".to_owned(),
        Decision::AskCandidate => "asks the candidate".to_owned(),
        Decision::NeedsFile => "needs a file".to_owned(),
    }
}

const PERMITS: [&str; 16] = [
    "Are you legally authorized to work in Germany?",
    "Are you able to legally work in Germany?",
    "Are you able to work in Germany?",
    "Do you have the legal right to work here?",
    "Do you have authorization to work in this country?",
    "Can you give proof of your eligibility to work?",
    "Do you hold a valid residence permit?",
    "Are you willing to sort out your own visa?",
    "Do you need a visa to work in Germany?",
    "Will you require visa support?",
    "Will you now or in the future require sponsorship?",
    "Which visa do you hold?",
    "What is your immigration status?",
    "Are you comfortable with a role that has no visa sponsorship?",
    "I confirm that I have a work permit",
    "I can work in Germany without sponsorship",
];

#[test]
fn no_rule_and_no_model_answers_a_permit_question_the_candidate_left_open() {
    for right in [None, Some(RightToWork::Unrestricted)] {
        let job = if right.is_none() { "DE" } else { "FR" };
        let me = me(right, job);
        for label in PERMITS {
            if right.is_some() && label.contains("Germany") {
                continue;
            }
            for (control, options) in [
                (Control::Radio, &YES_NO[..]),
                (Control::Text, &[]),
                (Control::Checkbox, &[]),
            ] {
                let asked = says(&me, &field(label, control, true), options);
                assert_eq!(asked, "asks the candidate", "{label} {control:?} {job}");
                let left = says(&me, &field(label, control, false), options);
                assert_eq!(left, "leaves it", "{label} {control:?} {job}");
            }
        }
    }
}

#[test]
fn a_permit_question_gets_what_the_candidate_said_and_nothing_more() {
    use RightToWork::{SponsorshipLater, SponsorshipNow, Unrestricted};
    let authorized = "Are you legally authorized to work in Germany?";
    let sponsored = "Will you require visa support to work in Germany?";
    let box_authorized = "I am authorized to work in Germany";
    let box_alone = "I can work in Germany without sponsorship";
    let box_sponsored = "I will require sponsorship";
    for (right, answers, ticks) in [
        (
            Unrestricted,
            ["picks Yes", "picks No"],
            ["ticks true", "ticks true", "leaves it"],
        ),
        (
            SponsorshipLater,
            ["picks Yes", "picks Yes"],
            ["ticks true", "leaves it", "ticks true"],
        ),
        (
            SponsorshipNow,
            ["picks No", "picks Yes"],
            ["leaves it", "leaves it", "ticks true"],
        ),
    ] {
        let me = me(Some(right), "DE");
        for (label, answer) in [authorized, sponsored].into_iter().zip(answers) {
            let field = field(label, Control::Radio, true);
            assert_eq!(says(&me, &field, &YES_NO), answer, "{label} {right:?}");
        }
        let boxes = [box_authorized, box_alone, box_sponsored];
        for (label, tick) in boxes.into_iter().zip(ticks) {
            let field = field(label, Control::Checkbox, false);
            assert_eq!(says(&me, &field, &[]), tick, "{label} {right:?}");
        }
    }
    let me = me(Some(Unrestricted), "DE");
    let status = ["Citizen", "Permanent resident", "Visa holder"];
    let asked = field("What is your work authorization?", Control::Radio, true);
    assert_eq!(says(&me, &asked, &status), "asks the candidate");
    let must = field(box_sponsored, Control::Checkbox, true);
    assert_eq!(says(&me, &must, &[]), "asks the candidate");
}

#[test]
fn a_permit_answer_for_a_country_the_form_does_not_name_stays_in_that_country() {
    let label = "Are you authorized to work in the country of this job?";
    let mut german = me(None, "DE");
    let (key, asked) = german.question(label);
    assert_eq!(asked, format!("{label} (Germany)"));
    german.learned = HashMap::from([(key, "Yes".to_owned())]);
    let radio = field(label, Control::Radio, true);
    let tick = field(label, Control::Checkbox, true);
    assert_eq!(says(&german, &radio, &YES_NO), "picks Yes");
    assert_eq!(says(&german, &tick, &[]), "ticks true");
    let french = Me {
        learned: german.learned,
        ..me(None, "FR")
    };
    assert_eq!(says(&french, &radio, &YES_NO), "asks the candidate");
    let (key, asked) = french.question("Are you authorized to work in Germany?");
    assert_eq!(key, "are you authorized to work in germany");
    assert_eq!(asked, "Are you authorized to work in Germany?");
}

#[test]
fn a_notice_with_no_days_and_no_last_day_goes_to_the_candidate() {
    let asked = "What is your notice period?";
    for (notice, answer) in [
        (Notice::Working { days: None }, "asks the candidate"),
        (Notice::Serving { last_day: None }, "asks the candidate"),
        (Notice::Working { days: Some(60) }, "writes 60 days"),
    ] {
        let mut me = me(None, "DE");
        me.facts.notice = Some(notice.clone());
        let field = field(asked, Control::Text, true);
        assert_eq!(says(&me, &field, &[]), answer, "{notice:?}");
    }
}

#[test]
fn a_question_that_only_sounds_like_a_permit_keeps_its_own_rule() {
    let me = me(None, "DE");
    for (label, control, says_it) in [
        (
            "Are you able to work in our Berlin office 3 days a week?",
            Control::Radio,
            "picks Yes",
        ),
        (
            "Do you have experience with Visa and Mastercard payments?",
            Control::Radio,
            "asks a model",
        ),
        (
            "I authorize Kelpie Pay to keep my data",
            Control::Checkbox,
            "ticks true",
        ),
    ] {
        let options = if control == Control::Radio {
            &YES_NO[..]
        } else {
            &[]
        };
        assert_eq!(
            says(&me, &field(label, control, true), options),
            says_it,
            "{label}"
        );
    }
}

#[test]
fn an_answer_names_its_proof_and_the_store_keeps_who_gave_it() {
    let mut me = me(Some(RightToWork::Unrestricted), "DE");
    me.facts.first_name = "Asha".to_owned();
    me.about.jobs = vec!["Engineer, Brightwater, Mar 2021 - Present".to_owned()];
    let (key, _) = me.question("Do you know COBOL?");
    me.learned = HashMap::from([(key, "No".to_owned())]);
    let yes_no = YES_NO.map(str::to_owned);
    for (section, label, control, proof, source) in [
        (
            "",
            "First name",
            Control::Text,
            Proof::Own(Source::Applicant),
            Source::Applicant,
        ),
        (
            "",
            "Are you authorized to work in Germany?",
            Control::Radio,
            Proof::Right,
            Source::Applicant,
        ),
        (
            "",
            "Do you know COBOL?",
            Control::Radio,
            Proof::Reply,
            Source::Candidate,
        ),
        (
            "",
            "Are you willing to relocate?",
            Control::Radio,
            Proof::Will,
            Source::Rule,
        ),
        (
            "",
            "Have you applied to Kelpie Pay before?",
            Control::Radio,
            Proof::App(Source::Rule),
            Source::Rule,
        ),
        (
            "Work experience 1",
            "Start year",
            Control::Text,
            Proof::Resume,
            Source::Resume,
        ),
    ] {
        let mut field = field(label, control, true);
        field.section = section.to_owned();
        let key = FieldKey {
            section: section.to_owned(),
            within: String::new(),
            label: label.to_owned(),
            nth: 0,
        };
        let options = match control {
            Control::Radio => &yes_no[..],
            _ => &[],
        };
        let answer = match me.decide(&key, &field, options) {
            Decision::Fill(answer) => Some((answer.proof, answer.source())),
            _ => None,
        };
        assert_eq!(answer, Some((proof, source)), "{label}");
    }
}
