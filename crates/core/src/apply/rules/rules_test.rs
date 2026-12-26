use super::gate::Proof;
use super::*;
use crate::applicant::WorkRight;
use crate::apply::ask::{Answer, Material, checked};
use crate::apply::legal_test::offer;
use crate::prefs::PayFloor;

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
        countries: vec![country],
        posted: String::new(),
        application: "1".to_owned(),
        floor: None,
        learned: Replies::default(),
        company: "Kelpie Pay".to_owned(),
        title: "Data engineer".to_owned(),
        words: Said::new(""),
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

/// The key and the words that `me` keeps a question with a yes and a no under.
fn kept(me: &Me, label: &str) -> (String, String) {
    let kept = me.question(&field(label, Control::Radio, true), &offer(&YES_NO));
    (kept.key, kept.label)
}

/// What `me` says to a field, as 1 word and the answer.
fn says(me: &Me, field: &Field, options: &[&str]) -> String {
    let key = FieldKey {
        section: String::new(),
        within: String::new(),
        label: field.label.clone(),
        nth: 0,
    };
    match me.decide(&key, field, &offer(options)) {
        Decision::Look(text) => format!("looks for {text}"),
        Decision::Fill(answer) => match answer.fill() {
            Fill::Pick(picked) => {
                let labels: Vec<&str> = picked.iter().map(Offered::label).collect();
                format!("picks {}", labels.join(", "))
            }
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
    let questions = [
        "Are you legally authorized to work in Germany?",
        "Are you authorized to work in Germany for any employer?",
        "Will you require visa sponsorship to work in Germany?",
        "Will you now or in the future require visa sponsorship to work in Germany?",
    ];
    let asks = "asks the candidate";
    for (right, answers) in [
        (
            Unrestricted,
            ["picks Yes", "picks Yes", "picks No", "picks No"],
        ),
        (SponsorshipLater, ["picks Yes", asks, asks, "picks Yes"]),
        (
            SponsorshipNow,
            ["picks No", "picks No", "picks Yes", "picks Yes"],
        ),
    ] {
        let me = me(Some(right), "DE");
        for (label, answer) in questions.into_iter().zip(answers) {
            let field = field(label, Control::Radio, true);
            assert_eq!(says(&me, &field, &YES_NO), answer, "{label} {right:?}");
        }
    }
    let me = me(Some(Unrestricted), "DE");
    let status = ["Citizen", "Permanent resident", "Visa holder"];
    let asked = field("What is your work authorization?", Control::Radio, true);
    assert_eq!(says(&me, &asked, &status), asks);
    for label in [
        "I am authorized to work in Germany",
        "I can work in Germany without sponsorship",
        "I agree that I am authorized to work in Germany",
        "I will require sponsorship",
    ] {
        for (required, says_it) in [(true, asks), (false, "leaves it")] {
            let field = field(label, Control::Checkbox, required);
            assert_eq!(says(&me, &field, &[]), says_it, "{label}");
        }
    }
}

#[test]
fn a_permit_answer_for_a_country_the_form_does_not_name_stays_in_that_country() {
    let label = "Are you authorized to work in the country of this job?";
    let mut german = me(None, "DE");
    let (key, asked) = kept(&german, label);
    assert_eq!(asked, format!("{label} (Germany)"));
    german.learned = Replies::new([(key, "Yes".to_owned())]);
    let radio = field(label, Control::Radio, true);
    let tick = field(label, Control::Checkbox, true);
    assert_eq!(says(&german, &radio, &YES_NO), "picks Yes");
    assert_eq!(says(&german, &tick, &[]), "asks the candidate");
    let key = german.question(&tick, &offer(&[])).key;
    german.learned = Replies::new([(key, "Yes".to_owned())]);
    assert_eq!(says(&german, &tick, &[]), "ticks true");
    let french = Me {
        learned: german.learned,
        ..me(None, "FR")
    };
    assert_eq!(says(&french, &tick, &[]), "asks the candidate");
    let (key, asked) = kept(&french, "Are you authorized to work in Germany?");
    let (same, _) = kept(&french, "Do you have the right to work in Germany?");
    assert_eq!(
        (&*key, &*same),
        ("may work | yes or no in de", "may work | yes or no in de")
    );
    assert_eq!(asked, "Are you authorized to work in Germany?");
    let known = french.question(&radio, &offer(&YES_NO));
    assert!(known.is_legal);
}

#[test]
fn a_reply_in_the_words_of_1_form_answers_the_same_question_of_another() {
    let mut me = me(None, "DE");
    let label = "Are you authorized to work in Germany?";
    let (key, _) = kept(&me, label);
    let reply = "Yes, I am authorized to work in Germany";
    me.learned = Replies::new([(key, reply.to_owned())]);
    for (label, options) in [
        (label, [reply, "No, I am not"]),
        ("Do you have the right to work in Germany?", YES_NO),
    ] {
        let asked = field(label, Control::Radio, true);
        let says_it = format!("picks {}", options[0]);
        assert_eq!(says(&me, &asked, &options), says_it, "{label}");
    }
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
fn a_notice_is_counted_in_the_unit_of_each_option() {
    let weeks = ["0-2 weeks", "3-5 weeks", "12+ weeks"];
    let mixed = ["2 weeks", "1 month", "2 months"];
    let asked = field("What is your notice period?", Control::Radio, true);
    for (days, options, says_it) in [
        (30, weeks, "picks 3-5 weeks"),
        (90, weeks, "picks 12+ weeks"),
        (45, weeks, "asks the candidate"),
        (14, mixed, "picks 2 weeks"),
        (31, mixed, "picks 1 month"),
        (60, mixed, "picks 2 months"),
        (15, ["15 days", "30 days", "60 days"], "picks 15 days"),
    ] {
        let mut me = me(None, "DE");
        me.facts.notice = Some(Notice::Working { days: Some(days) });
        assert_eq!(says(&me, &asked, &options), says_it, "{days} {options:?}");
    }
}

#[test]
fn a_question_that_only_sounds_like_a_permit_keeps_its_own_rule() {
    let me = Me {
        words: Said::new("Built the card payments of a bank"),
        ..me(None, "DE")
    };
    for (label, control, says_it) in [
        (
            "Do you have experience with card payments?",
            Control::Radio,
            "asks the candidate",
        ),
        (
            "Do you have experience with payments?",
            Control::Radio,
            "asks a model",
        ),
        (
            "I authorize Kelpie Pay to keep my data",
            Control::Checkbox,
            "asks the candidate",
        ),
        (
            "I authorize Kelpie Pay to store my data",
            Control::Checkbox,
            "ticks true",
        ),
    ] {
        let options = match control {
            Control::Radio => &YES_NO[..],
            _ => &[],
        };
        let field = field(label, control, true);
        assert_eq!(says(&me, &field, options), says_it, "{label}");
    }
}

#[test]
fn a_name_that_may_be_a_town_or_the_employer_is_no_country() -> Result<(), &'static str> {
    let find = |code| COUNTRIES.iter().find(|country| country.code == code);
    let (de, us) = (find("DE"), find("US"));
    let may = "Are you authorized to work in Germany?";
    let georgia = "Are you authorized to work in Georgia?";
    let here = "Are you authorized to work in this country?";
    let asks = "asks the candidate";
    for (label, posted, countries, company, says_it) in [
        (may, "Berlin", vec![de], "Kelpie Pay", "picks Yes"),
        (may, "Austin", vec![us], "Kelpie Pay", "picks Yes"),
        (may, "Germany, Texas", vec![None], "Kelpie Pay", asks),
        (may, "Berlin", vec![de], "Germany Trade", "picks Yes"),
        (may, "Austin", vec![us], "Germany Trade", asks),
        (
            may,
            "US or Germany",
            vec![us, de],
            "Kelpie Pay",
            "picks Yes",
        ),
        (here, "Berlin", vec![de], "Kelpie Pay", "picks Yes"),
        (
            here,
            "Berlin; Bonn",
            vec![de, de],
            "Kelpie Pay",
            "picks Yes",
        ),
        (here, "Berlin; Austin", vec![de, us], "Kelpie Pay", asks),
        (here, "Berlin; Nowhere", vec![de, None], "Kelpie Pay", asks),
        (here, "Remote", vec![], "Kelpie Pay", asks),
        (georgia, "Austin", vec![us], "Kelpie Pay", asks),
        (
            georgia,
            "Tbilisi",
            vec![find("GE")],
            "Kelpie Pay",
            "picks Yes",
        ),
    ] {
        let mut me = Me {
            countries,
            posted: posted.to_owned(),
            company: company.to_owned(),
            ..me(Some(RightToWork::Unrestricted), "DE")
        };
        let mut georgian = me.facts.work_rights.clone();
        georgian.first_mut().ok_or("no right")?.country = "GE".to_owned();
        me.facts.work_rights.extend(georgian);
        let asked = field(label, Control::Radio, true);
        assert_eq!(
            says(&me, &asked, &YES_NO),
            says_it,
            "{label} {posted} {company}"
        );
    }
    Ok(())
}

#[test]
fn a_reply_about_a_country_in_doubt_stays_with_its_application() {
    let label = "Do you hold a visa?";
    let asked = field(label, Control::Radio, true);
    let first = Me {
        countries: Vec::new(),
        ..me(None, "DE")
    };
    let (key, words) = kept(&first, label);
    assert_eq!(words, "Do you hold a visa? (Kelpie Pay)");
    let first = Me {
        learned: Replies::new([(key, "Yes".to_owned())]),
        ..first
    };
    assert_eq!(says(&first, &asked, &YES_NO), "picks Yes");
    let second = Me {
        application: "2".to_owned(),
        ..first
    };
    assert_eq!(says(&second, &asked, &YES_NO), "asks the candidate");
}

#[test]
fn a_question_that_says_the_candidate_may_work_in_a_town_waits_for_the_right_to() {
    let later = RightToWork::SponsorshipLater;
    for label in [
        "Are you able to work in our Berlin office 3 days a week?",
        "Are you willing and able to work in Berlin?",
    ] {
        let asked = field(label, Control::Radio, true);
        for (right, job, says_it) in [
            (None, "DE", "asks the candidate"),
            (Some(later), "DE", "asks the candidate"),
            (Some(RightToWork::Unrestricted), "DE", "picks Yes"),
            (Some(RightToWork::Unrestricted), "FR", "asks the candidate"),
        ] {
            let mut me = me(right, job);
            if let Some(place) = &mut me.place {
                place.city = Some("Berlin".to_owned());
            }
            assert_eq!(says(&me, &asked, &YES_NO), says_it, "{label} {job}");
        }
    }
}

#[test]
fn a_form_that_asks_to_agree_never_gets_that_the_candidate_does_not() {
    let me = me(None, "DE");
    let asked = field("Do you agree to our privacy policy?", Control::Radio, true);
    let options = ["I do not agree", "I agree"];
    assert_eq!(says(&me, &asked, &options), "picks I agree");
    let only = ["I do not agree"];
    assert_eq!(says(&me, &asked, &only), "asks the candidate");
}

#[test]
fn the_place_of_an_earlier_job_comes_from_the_resume() {
    let mut me = me(None, "DE");
    me.about.jobs = vec!["Engineer, Brightwater, Mar 2021 - Present".to_owned()];
    let asked = |section: &str, label: &str| {
        let mut field = field(label, Control::Text, true);
        field.section = section.to_owned();
        let key = FieldKey {
            section: section.to_owned(),
            within: String::new(),
            label: label.to_owned(),
            nth: 0,
        };
        me.decide(&key, &field, &offer(&[]))
    };
    let of_job = asked("Work experience 1", "Location");
    assert!(matches!(of_job, Decision::AskModel), "{of_job:?}");
    for (section, label) in [
        ("Work experience 1: your visa", "Location"),
        ("Work experience 2", "Location"),
        ("Work experience 1", "Current location"),
    ] {
        let other = asked(section, label);
        assert!(matches!(other, Decision::AskCandidate), "{section} {label}");
    }
}

#[test]
fn an_answer_names_its_proof_and_the_store_keeps_who_gave_it() {
    let mut me = me(Some(RightToWork::Unrestricted), "DE");
    me.facts.first_name = "Asha".to_owned();
    me.about.jobs = vec!["Engineer, Brightwater, Mar 2021 - Present".to_owned()];
    let (key, _) = kept(&me, "Do you know COBOL?");
    me.learned = Replies::new([(key, "No".to_owned())]);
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
            Control::Radio => &YES_NO[..],
            _ => &[],
        };
        let answer = match me.decide(&key, &field, &offer(options)) {
            Decision::Fill(answer) => Some((answer.proof, answer.source())),
            _ => None,
        };
        assert_eq!(answer, Some((proof, source)), "{label}");
    }
}

/// What `me` says to a list that shows `options` once the app typed `typed` in it.
fn says_typed(me: &Me, field: &Field, typed: &str, options: &[&str]) -> Decision {
    let key = FieldKey {
        section: String::new(),
        within: String::new(),
        label: field.label.clone(),
        nth: 0,
    };
    let typed = typed.to_owned();
    let options = offer(options).options;
    me.decide(&key, field, &Offer { typed, options })
}

#[test]
fn a_reply_picks_the_option_that_is_the_reply_and_no_other() {
    let label = "What is your work authorization status in Germany?";
    let asked = field(label, Control::Radio, true);
    let asks = "asks the candidate";
    for (reply, options, says_it) in [
        ("Citizen", ["Citizen", "Other"], "picks Citizen"),
        ("citizen.", ["Citizen", "Other"], "picks Citizen"),
        ("Citizen", ["Citizen or national", "Other"], asks),
        ("Citizen", ["Non-citizen", "Other"], asks),
        ("Citizen", ["Citizen!", "Citizen?"], asks),
        ("Permit", ["Citizen", "Other"], asks),
    ] {
        let mut me = me(None, "DE");
        let key = me.question(&asked, &offer(&options)).key;
        me.learned = Replies::new([(key, reply.to_owned())]);
        assert_eq!(says(&me, &asked, &options), says_it, "{reply} {options:?}");
    }
}

#[test]
fn a_reply_is_a_yes_only_when_it_says_nothing_more_than_the_question() {
    let label = "Are you authorized to work in Germany?";
    let asked = field(label, Control::Radio, true);
    let asks = "asks the candidate";
    for (reply, says_it) in [
        ("Yes", "picks Yes"),
        ("Yes, I have the right to work in Germany", "picks Yes"),
        ("Yes, but only until 2027", asks),
        ("Yes, in Nepal", asks),
        ("Yes, not for any employer", asks),
        ("No, I am not", "picks No"),
        ("I am", asks),
    ] {
        let mut me = me(None, "DE");
        let (key, _) = kept(&me, label);
        me.learned = Replies::new([(key, reply.to_owned())]);
        assert_eq!(says(&me, &asked, &YES_NO), says_it, "{reply}");
    }
}

#[test]
fn a_list_that_shows_its_options_late_is_read_before_the_app_chooses() {
    let me = me(Some(RightToWork::Unrestricted), "DE");
    let asked = field(
        "Are you authorized to work in Germany?",
        Control::Combobox,
        true,
    );
    assert_eq!(says(&me, &asked, &[]), "looks for Yes");
    let plain = says_typed(&me, &asked, "Yes", &["Yes"]);
    assert!(matches!(&plain, Decision::Fill(answer) if answer.proof == Proof::Right));
    for options in [
        &["Yes, with sponsorship from the employer"][..],
        &["No"],
        &[],
    ] {
        let late = says_typed(&me, &asked, "Yes", options);
        assert!(
            matches!(late, Decision::AskCandidate),
            "{options:?} {late:?}"
        );
    }
}

#[test]
fn only_the_question_where_a_job_was_found_takes_an_option_called_other() {
    let me = me(None, "DE");
    let options = ["LinkedIn", "Other"];
    let heard = field("How did you hear about this job?", Control::Radio, true);
    assert_eq!(says(&me, &heard, &options), "picks Other");
    let status = field("Which source of income do you have?", Control::Radio, true);
    assert_eq!(says(&me, &status, &options), "asks the candidate");
}

/// The key of a radio question under a heading, with a help text, in the form that `me` fills.
fn key_of(me: &Me, [section, label, help]: [&str; 3], options: &[&str]) -> String {
    let mut field = field(label, Control::Radio, true);
    field.section = section.to_owned();
    field.about = help.to_owned();
    me.question(&field, &offer(options)).key
}

#[test]
fn a_question_keeps_its_reply_under_all_that_the_form_says_of_it() {
    let me = me(None, "DE");
    let label = "Do you hold 1?";
    let plain = key_of(&me, ["", label, ""], &YES_NO);
    for (words, options) in [
        (["Your details", label, ""], YES_NO),
        (["Data engineer at Kelpie Pay", label, ""], YES_NO),
        (["Application questions", label, "* required"], YES_NO),
        (["", "Do you hold 1", ""], YES_NO),
        (["", label, ""], ["yes", "NO"]),
    ] {
        assert_eq!(key_of(&me, words, &options), plain, "{words:?} {options:?}");
    }
    let mut keys = vec![plain];
    let of_employer = [
        ["", "Did you work here?", ""],
        ["Working with us", label, ""],
    ];
    for words in of_employer {
        let own = key_of(&me, words, &YES_NO);
        let company = "Another".to_owned();
        let another = Me {
            company,
            ..self::me(None, "DE")
        };
        assert_ne!(key_of(&another, words, &YES_NO), own, "{words:?}");
    }
    for (words, options) in [
        (["Criminal history", label, ""], YES_NO),
        (["Conflict of interest", label, ""], YES_NO),
        (["Employment history", label, ""], YES_NO),
        (["", label, "A German passport"], YES_NO),
        (["", label, "This is not a requirement"], YES_NO),
        (["", label, ""], ["Yes, 1", "No"]),
        (["", label, ""], ["Citizen", "Other"]),
        (["", label, ""], ["Student", "Other"]),
    ] {
        let key = key_of(&me, words, &options);
        assert!(!keys.contains(&key), "{words:?} {options:?}: {key}");
        keys.push(key);
    }
    for control in [Control::Text, Control::Checkbox, Control::Combobox] {
        let key = me.question(&field(label, control, true), &offer(&[])).key;
        assert!(!keys.contains(&key), "{control:?}: {key}");
        keys.push(key);
    }
}

#[test]
fn a_reply_counts_in_the_country_of_its_job_alone() {
    let label = "What is your shirt size?";
    let asked = field(label, Control::Text, true);
    let german = me(None, "DE");
    let kept = german.question(&asked, &offer(&[]));
    assert_eq!(kept.country.as_deref(), Some("DE"));
    assert_eq!(kept.label, format!("{label} (Germany)"));
    assert!(!kept.is_legal);
    let told = |me: Me| Me {
        learned: Replies::new([(kept.key.clone(), "M".to_owned())]),
        application: "2".to_owned(),
        ..me
    };
    assert_eq!(says(&told(me(None, "DE")), &asked, &[]), "writes M");
    assert_eq!(
        says(&told(me(None, "FR")), &asked, &[]),
        "asks the candidate"
    );
    let unsure = Me {
        countries: vec![None],
        ..me(None, "DE")
    };
    let kept = unsure.question(&asked, &offer(&[]));
    assert_eq!((kept.country, kept.key.ends_with(" in 1")), (None, true));
    assert_eq!(says(&told(unsure), &asked, &[]), "asks the candidate");
}

#[test]
fn a_question_shows_the_heading_and_the_help_text_that_turn_it() {
    let me = me(None, "DE");
    let shown = |section: &str, label: &str, about: &str| {
        let mut field = field(label, Control::Text, true);
        field.section = section.to_owned();
        field.about = about.to_owned();
        me.question(&field, &offer(&[])).label
    };
    let explain = "If yes, please explain";
    assert_eq!(
        shown("Criminal history", explain, ""),
        "Criminal history: If yes, please explain (Germany)"
    );
    assert_eq!(
        shown("Your details", explain, ""),
        "If yes, please explain (Germany)"
    );
    assert_eq!(
        shown("", "Do you agree?", "Do you agree? We sponsor no visa."),
        "Do you agree? We sponsor no visa. (Germany)"
    );
}

#[test]
fn pay_goes_out_in_its_own_currency_alone() {
    let asks = "asks the candidate";
    let wanted = "What is your desired salary?";
    let rupees = [
        ("IN", [wanted, "", "number"], "writes 3000000"),
        ("IN", [wanted, "", "text"], "writes INR 3,000,000"),
        ("IN", ["Current salary", "", "number"], "writes 2400000"),
        ("US", [wanted, "", "number"], asks),
        ("US", [wanted, "", "text"], asks),
        ("US", ["Current salary", "", "number"], asks),
        ("US", ["Desired salary (USD)", "", "number"], asks),
        (
            "US",
            ["Salary expected in INR", "", "number"],
            "writes 3000000",
        ),
        ("IN", ["Expected CTC in LPA", "", "number"], "writes 30"),
        ("PK", ["Expected CTC in LPA", "", "number"], asks),
        ("IN", ["Desired salary (USD)", "", "number"], asks),
        ("IN", [wanted, "e.g. $120,000", "text"], asks),
        ("IN", ["Desired salary in the US", "", "number"], asks),
        ("", [wanted, "", "number"], asks),
    ];
    let dollars = [
        ("US", [wanted, "", "number"], "writes 120000"),
        ("US", ["Desired salary ($)", "", "number"], "writes 120000"),
        ("AU", ["Desired salary ($)", "", "number"], asks),
        ("AU", ["Desired salary", "$", "number"], asks),
        ("AU", ["Desired salary", "USD", "number"], "writes 120000"),
        ("IN", [wanted, "", "number"], asks),
        ("US", [wanted, "\u{20b9} a year", "text"], asks),
    ];
    let rupees = rupees.map(|asked| (3_000_000, "INR", asked));
    let dollars = dollars.map(|asked| (120_000, "USD", asked));
    for (amount, currency, (job, [label, format, kind], says_it)) in
        rupees.into_iter().chain(dollars)
    {
        let mut me = me(None, job);
        me.floor = Some((amount, currency.to_owned()));
        me.facts.current_pay = Some(PayFloor {
            amount: 2_400_000,
            currency: currency.to_owned(),
        });
        let mut asked = field(label, Control::Text, true);
        asked.format = format.to_owned();
        asked.kind = kind.to_owned();
        assert_eq!(
            says(&me, &asked, &[]),
            says_it,
            "{job:?} {currency} {label} {format}"
        );
    }
}

#[test]
fn a_model_reads_no_pay_and_no_right_to_work() {
    let mut me = me(Some(RightToWork::SponsorshipNow), "DE");
    me.floor = Some((3_000_000, "INR".to_owned()));
    let sheet = me.sheet();
    assert!(
        !sheet.contains("3,000,000") && !sheet.contains("visa"),
        "{sheet}"
    );
}

#[test]
fn a_wish_takes_a_yes_for_a_time_or_a_share_and_never_for_a_price() {
    let me = me(None, "DE");
    let asks = "asks the candidate";
    for (label, says_it) in [
        (
            "Are you willing to travel up to 50% of the time?",
            "picks Yes",
        ),
        (
            "Are you comfortable with 2 to 3 days per week on site?",
            "picks Yes",
        ),
        ("Are you open to a 6 month contract?", "picks Yes"),
        (
            "Are you able to work 5 days a week in the office?",
            "picks Yes",
        ),
        ("Are you okay with 500 per day?", asks),
        ("Are you okay with 90 a month?", asks),
        ("Are you okay with 500 day?", asks),
        ("Are you open to work for 20?", asks),
        ("Are you able to work for 100 per day?", asks),
    ] {
        let asked = field(label, Control::Radio, true);
        assert_eq!(says(&me, &asked, &YES_NO), says_it, "{label}");
    }
}

#[test]
fn a_question_with_the_word_preferred_is_about_a_channel_only_when_it_offers_one() {
    let mut me = me(None, "DE");
    me.facts.first_name = "Ashadevi".to_owned();
    me.facts.preferred_name = "Asha".to_owned();
    let name = field("Preferred First Name", Control::Text, true);
    assert_eq!(says(&me, &name, &[]), "writes Asha");
    let channel = field("Preferred contact method", Control::Radio, true);
    assert_eq!(says(&me, &channel, &["Phone", "Email"]), "picks Email");
}

#[test]
fn an_employer_that_is_called_like_a_country_or_a_visa_hides_neither() {
    for (company, label) in [
        ("Jersey", "Are you authorized to work in Jersey?"),
        ("Visa", "Do you agree that you have a visa?"),
    ] {
        let me = Me {
            company: company.to_owned(),
            ..me(Some(RightToWork::Unrestricted), "DE")
        };
        let asked = field(label, Control::Radio, true);
        assert_eq!(says(&me, &asked, &YES_NO), "asks the candidate", "{label}");
    }
}

#[test]
fn a_text_whose_end_the_app_cut_gets_no_answer() {
    let me = Me {
        words: Said::new("Built Kafka pipelines"),
        ..me(Some(RightToWork::Unrestricted), "DE")
    };
    let long = "to ".repeat(1_334);
    for (label, control, options, says_it) in [
        (
            "Are you authorized to work in Germany?",
            Control::Radio,
            &YES_NO[..],
            "picks Yes",
        ),
        (
            "What interests you about this role?",
            Control::LongText,
            &[],
            "asks a model",
        ),
    ] {
        let mut asked = field(label, control, true);
        assert_eq!(says(&me, &asked, options), says_it, "{label}");
        asked.about = long.clone();
        assert_eq!(says(&me, &asked, options), "asks the candidate", "{label}");
    }
}

#[test]
fn a_model_gets_no_box_and_no_question_with_a_visa_in_its_placeholder() {
    let me = Me {
        words: Said::new("Built pipelines in Python"),
        ..me(None, "US")
    };
    let label = "Describe your experience with Python";
    let mut story = field(label, Control::LongText, true);
    assert_eq!(says(&me, &story, &[]), "asks a model");
    story.format = "Tell us of your visa and citizenship".to_owned();
    assert_eq!(says(&me, &story, &[]), "asks the candidate");
    let label = "I have experience with Python";
    let radio = field(label, Control::Radio, true);
    assert_eq!(says(&me, &radio, &YES_NO), "asks a model");
    let tick = field(label, Control::Checkbox, true);
    assert_eq!(says(&me, &tick, &[]), "asks the candidate");
}

#[test]
fn an_answer_of_a_model_is_kept_as_an_answer_of_a_model() -> Result<(), String> {
    let answer = Answer {
        id: 1,
        answer: json!("I like data."),
        evidence: String::new(),
    };
    let material = Material {
        facts: String::new(),
        resume: String::new(),
        posting: String::new(),
    };
    let story = field("Why do you want this job?", Control::LongText, true);
    let answer = checked(&answer, &story, &[], None, &material)?.ok_or("no answer")?;
    let letter = Gated::letter(&answer, PathBuf::from("letter.pdf"));
    for kept in [letter, Gated::model(answer)] {
        assert_eq!((kept.source(), kept.proof), (Source::Model, Proof::Model));
    }
    Ok(())
}

/// Asha of Brightwater, who worked for Kelp Bank and Tata Consultancy Services before.
fn with_jobs() -> Me {
    let jobs = [
        "Senior engineer, Brightwater, Pune, 2020 - Present",
        "Engineer, Harbour Bank Ltd, New York, 2016 - 2020",
        "Engineer | Tata Consultancy Services | 2014 - 2016",
    ];
    let mut me = me(None, "DE");
    me.about.jobs = jobs.map(str::to_owned).to_vec();
    me.words = Said::new(&format!("{} Built a block store for Acme.", jobs.join(" ")));
    me
}

#[test]
fn the_jobs_of_the_resume_say_who_the_candidate_worked_for() {
    let mut me = with_jobs();
    let (yes, no, asks) = ("picks Yes", "picks No", "asks the candidate");
    for (company, label) in [
        ("Roblox", "Have You Ever Worked At Roblox Before?"),
        (
            "PayPal",
            "Are you a previous Employee of PayPal or any of its subsidiaries?",
        ),
        (
            "Roblox",
            "Have you ever worked for or provided services to Roblox, Inc. or any of its subsidiaries as a full-time employee, part-time employee, contractor, intern, or agency worker?",
        ),
        (
            "Citi",
            "Have you ever been employed by Citi or any of its predecessor companies (including but not limited to Citibank, Citicorp, Banamex, Salomon Brothers, or Smith Barney) whether as an employee or via an agency or as a contractor, temporary worker or consultant?",
        ),
        (
            "extremenetworks",
            "Have you ever worked for Extreme Networks?",
        ),
        (
            "Stripe",
            "Have you ever been employed by Stripe or a Stripe affiliate?",
        ),
        (
            "Micron",
            "Have you previously been employed by any Micron company?",
        ),
        (
            "Port of Riga",
            "Have you worked for Port of Riga in the last 5 years?",
        ),
        (
            "Roblox",
            "Have you ever worked for Roblox as an employee (not a contractor)? If so, please provide details below.",
        ),
    ] {
        me.company = company.to_owned();
        let asked = field(label, Control::Radio, true);
        assert_eq!(says(&me, &asked, &YES_NO), no, "{label}");
    }
    for company in ["TCS", "Tata", "Brightwaters", "Acme"] {
        me.company = company.to_owned();
        let label = format!("Have you ever worked for {company}?");
        let asked = field(&label, Control::Radio, true);
        assert_eq!(says(&me, &asked, &YES_NO), asks, "{label}");
    }
    me.company = "Kelpie Pay".to_owned();
    for (label, says_it) in [
        ("Have you ever worked for Kelpie Pay?", no),
        ("Have you worked here before?", no),
        ("Have you previously been employed by Harbour Bank?", yes),
        ("HAVE YOU EVER WORKED FOR HARBOUR BANK?", yes),
        ("Have you ever worked for Roblox?", asks),
        ("Have you ever worked for a Sanctioned Entity?", asks),
        ("Have you ever worked for Banned Entities?", asks),
        (
            "Have you ever worked for Kelpie Pay or a Banned Firm?",
            asks,
        ),
        (
            "Have you ever worked for Kelpie Pay or Banned Entities?",
            asks,
        ),
        ("Are you currently employed by Brightwater?", yes),
        ("Are you currently employed by Harbour Bank?", no),
        (
            "Are you currently or have you ever been employed by Harbour Bank or contracted to provide services to Harbour Bank?",
            yes,
        ),
        ("Have you worked for Kelpie Pay Software before?", no),
        ("Did you work at Harbour Bank before?", yes),
        (
            "Have you ever worked for Harbour Bank as an employee (not a contractor)?",
            asks,
        ),
        (
            "Have you previously worked for Fin (formerly Intercom) or Harbour Bank?",
            yes,
        ),
        (
            "Have you worked for Harbour Bank in the last 5 years?",
            asks,
        ),
        ("Have you ever worked for TCS?", asks),
        ("Have you ever worked for Tata?", asks),
        ("Have you ever worked for Brightwaters?", asks),
        ("Have you ever worked for Acme?", asks),
        ("Have you ever worked for Block?", asks),
        ("Have you ever worked for roblox?", asks),
        ("Have you ever worked with Roblox?", asks),
        ("Have you ever been employed as a DevOps engineer?", asks),
        ("Have you ever been employed by the Government?", asks),
        ("Have you ever worked for the Iranian Navy?", asks),
        ("Have you ever worked for Kelpie Pay in Cuba?", asks),
        ("Have you ever worked for a Competitor?", asks),
        ("Do you know anyone employed at Kelpie Pay before?", asks),
        ("Has your spouse ever been employed by Kelpie Pay?", asks),
        ("Can you currently work for Kelpie Pay?", asks),
        ("Will you currently work for Kelpie Pay?", "asks a model"),
        ("Have you ever been employed by Kelpie Pay on a visa?", asks),
        (
            "Have you ever been dismissed when you worked for Kelpie Pay?",
            asks,
        ),
    ] {
        let asked = field(label, Control::Radio, true);
        assert_eq!(says(&me, &asked, &YES_NO), says_it, "{label}");
    }
    let label = "Have you ever worked for Roblox?";
    let asked = field(label, Control::Radio, true);
    me.company = "Roblox".to_owned();
    let long = ["YES, I am currently employed by Roblox", "NO, I have not"];
    assert_eq!(says(&me, &asked, &long), "picks NO, I have not");
    for options in [
        ["Yes", "No, I am a citizen"],
        ["Yes", "Never, and I left with a visa"],
    ] {
        assert_eq!(says(&me, &asked, &options), asks, "{options:?}");
    }
    let mut unsaid = self::me(None, "DE");
    unsaid.company = "Roblox".to_owned();
    assert_eq!(
        says(&unsaid, &asked, &YES_NO),
        asks,
        "a resume with no jobs"
    );
}

#[test]
fn a_country_under_a_question_about_past_work_is_the_place_of_the_job() {
    let me = with_jobs();
    let asks = "asks the candidate";
    for (section, label, says_it) in [
        (
            "Have you ever been employed by Citi or any of its predecessor companies (including but not limited to Citibank)?*",
            "Country*",
            "writes Germany",
        ),
        ("Have you worked here before?", "Country", "writes Germany"),
        (
            "Have you ever been employed by Citi?",
            "Country of birth",
            asks,
        ),
        (
            "Have you ever been employed by the Government?",
            "Country",
            asks,
        ),
        ("Have you ever been employed in Cuba?", "Country", asks),
        ("Have you ever worked for Cuba?", "Country", asks),
        ("Have you ever been a citizen of Citi?", "Country", asks),
        ("Which passport do you hold?", "Country", asks),
        ("Where were you born?", "Country", asks),
    ] {
        let mut asked = field(label, Control::Text, true);
        asked.section = section.to_owned();
        assert_eq!(says(&me, &asked, &[]), says_it, "{section} {label}");
    }
}

#[test]
fn a_question_for_a_skill_goes_to_a_model_and_one_with_a_word_of_the_law_does_not() {
    let me = with_jobs();
    let (model, asks) = ("asks a model", "asks the candidate");
    for (label, says_it) in [
        (
            "How many years of experience do you have with Postman?",
            model,
        ),
        ("Do you have experience in Cucumber?", model),
        ("Are you proficient in COBOL?", model),
        ("Have you worked with Zorble tools?", model),
        (
            "Do you have hands-on experience in creating CI/CD pipelines?",
            model,
        ),
        (
            "Please respond truthfully. How many years of hands-on experience do you have with AI-assisted test automation (e.g. Playwright)?",
            model,
        ),
        (
            "Do you have a Bachelor's, Master's, or Ph.D. degree in Computer Science, Engineering, Mathematics, or related field?",
            model,
        ),
        (
            "How many years of experience do you have in the role you're applying for, such as QA?",
            model,
        ),
        ("How was your experience on this website?", asks),
        ("Do you have experience with visa sponsorship?", asks),
        ("Do you have experience working in Germany?", asks),
        ("Do you have experience as a German national?", asks),
        ("Do you have experience with a salary of 90 Zorble?", asks),
        ("Degree of kinship with an employee", asks),
        ("Do you have experience of being deported?", asks),
        ("Do you have experience of being arrested?", asks),
        (
            "Do you have experience with Postman and are you free to join?",
            asks,
        ),
        (
            "Do you have experience with Postman? Will Zorble let you go?",
            asks,
        ),
        ("How many years have you been here?", asks),
        ("How many years do you zorble?", asks),
        ("Zorble until 2030, with experience?", asks),
        ("Do you zorble?", asks),
    ] {
        let asked = field(label, Control::Radio, true);
        assert_eq!(says(&me, &asked, &YES_NO), says_it, "{label}");
    }
    for (label, says_it) in [
        ("Do you have experience in Cucumber?", model),
        ("Do you have experience with visa sponsorship?", asks),
    ] {
        let asked = field(label, Control::Text, true);
        assert_eq!(says(&me, &asked, &[]), says_it, "a text: {label}");
    }
    let mut asked = field("Do you have experience in Cucumber?", Control::Radio, true);
    let of_visa = ["Yes", "No, I need a visa"];
    assert_eq!(says(&me, &asked, &of_visa), asks);
    asked.about = "Zorble".to_owned();
    assert_eq!(says(&me, &asked, &YES_NO), asks);
}
