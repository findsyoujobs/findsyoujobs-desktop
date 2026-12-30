//! A rule ticks a box only when it knows every word of it as consent. All the other boxes are questions.

use std::collections::BTreeSet;

use super::tests::{field, me, says};
use super::*;

const TICKED: [&str; 74] = [
    "I agree to the privacy policy of this application",
    "I consent to the company keeping the answers I typed",
    "I acknowledge that I have read the candidate notice",
    "I certify that the details on this form are my own",
    "I confirm that I want to apply for this role",
    "I accept the terms of this application form",
    "I have read the job description in full",
    "I understand that a person will read this application",
    "I declare that I completed this form myself",
    "I attest that I chose to send this application",
    "I agree that the company may email me about this role",
    "I consent to a recruiter calling the phone number I gave",
    "I acknowledge the cookie notice on this careers site",
    "I certify that I attached the resume I meant to send",
    "I confirm that I have read the instructions above",
    "I accept that this form is the way to apply",
    "I have read the equal opportunity statement",
    "I understand that sending this form starts my application",
    "I declare that I am the person named on this form",
    "I agree to the processing of this application",
    "I consent to storage of this form until the role is filled",
    "I acknowledge that I can ask the company to delete this form",
    "I certify that I am applying of my own choice",
    "I confirm that I have reviewed every page of this form",
    "I accept the applicant privacy notice",
    "I have read how the company uses applicant data",
    "I understand that this application is for 1 job only",
    "I declare that the files I attached are mine",
    "I agree to be contacted about this application",
    "I consent to Kelpie Pay processing the answers I gave above",
    "I agree to the privacy policy",
    "I have read and accept the terms and conditions",
    "I certify that my answers are true and complete to the best of my knowledge",
    "I certify that my answers are true and complete. I agree",
    "I consent to Kelpie Pay processing my personal data",
    "I agree that Kelpie Pay may keep a record of my application for 2 years",
    "I acknowledge the candidate privacy notice",
    "I accept the code of conduct",
    "I agree to receive email about this application",
    "I declare that this application is my own work",
    "I authorize Kelpie Pay to keep my data",
    "I have read and understood the statements in the privacy policy and I agree to the usage of my personal data in accordance with KELPIE PAY privacy policy",
    "You declare that you have read and understand the privacy notice of Kelpie Pay.",
    "You declare that you have read and agree to the privacy notice of Kelpie Pay.",
    "Yes, I have read and consent to the terms and conditions",
    "Yes, I have read and consent to the Terms & Conditions above.",
    "Yes, I have read and I certify my agreement to the Applicant Terms",
    "Yes, I understand and acknowledge the terms and conditions.",
    "Terms and Conditions I consent to the Terms and Conditions.",
    "Kelpie Pay Privacy Policy I Agree",
    "Personal Information Policy Acknowledge/Confirm",
    "Point of Data Transfer Acknowledge",
    "Please review our Privacy Notice before submitting your application. Confirm",
    "By selecting the checkbox, you agree to our Terms and Conditions and Kelpie Pay\u{2019}s Privacy Policy.",
    "Except where consent is not required by applicable privacy law, I consent to the above terms.",
    "By checking this box, I consent to Kelpie Pay collecting, storing, and processing my responses to the demographic data surveys above.",
    "By checking this box, I consent to Kelpie Pay processing the answers I gave above.",
    "By clicking the \"Acknowledge\" button, you acknowledge that Kelpie Pay processes data in accordance with the Kelpie Pay Applicant Privacy Policy. Acknowledge",
    "By checking this box, I agree to allow Kelpie Pay to store and process my data for the purpose of considering my eligibility regarding my current application for employment.",
    "By checking this box, I agree to allow Kelpie Pay to retain my data for future opportunities for employment for up to 365 days after the conclusion of consideration of my current application for employment.",
    "By checking this box, I confirm that I have read and understood Kelpie Pay's Applicant Privacy Notice, and expressly consent to the collection, use, disclosure, transfer, and other processing of my personal data as described in that notice. I consent",
    "I acknowledge that I have reviewed and agree to Kelpie Pay's Recruiting Privacy Policy regarding the processing of my personal data for recruitment purposes. Note: The consent period lasts for 2 years I agree",
    "I acknowledge and agree to the processing of my personal data in accordance with Kelpie Pay's privacy policy and personnel privacy policy (see below). I acknowledge",
    "Kelpie Pay has my consent to collect, store, and process my data for the purpose of considering me for employment, and for up to 1825 days thereafter.",
    "Kelpie Pay has my consent to retain my data for the purpose of considering me for employment and for up to 2 years thereafter. I understand I may withdraw my consent at any time.",
    "Required. By connecting, I agree that I have read the Privacy Policy and that I may receive updates from Kelpie Pay about future job opportunities.",
    "Required. By submitting this application, I agree that I have read the Privacy Policy and confirm that Kelpie Pay store my personal details to be able to process my job application.",
    "Please be informed that your application to this job offer will trigger some processing of your personal data by the recruiting company, the data controller. SmartRecruiters, the data processor, has no control over such personal data processing. For more information on these personal data processing, please refer to the recruiting company\u{2019}s privacy notice.",
    "By checking this box, I confirm I have read, reviewed and understood the guidelines outlined in the Candidate AI Responsible Use Policy. I affirm that all the information and materials I submit throughout my application and candidacy will reflect my own work and experience. Acknowledge",
    "I certify that the information provided in this application is true and correct to the best of my knowledge.",
    "I confirm the information provided in this application, including but not limited to my resume and the above information, is true and correct.",
    "I hereby certify that the information I provided to Kelpie Pay in connection with my application for employment is accurate and truthful",
    "I agree to the terms of use and the terms of service of Kelpie Pay",
    "I have read and understood the privacy notice.",
];

const ASKED: [&str; 78] = [
    "I swear that I have never been held in a jail or a prison",
    "I confirm that no police case is open against me",
    "I have never been taken into custody by the police",
    "I confirm that I have no FIR registered against me",
    "I have never been found guilty of a crime in any country",
    "I confirm that I hold a clean police clearance certificate",
    "I have never been charged with theft, fraud or assault",
    "I confirm that I am not on any government sanctions list",
    "I hold a valid H-1B visa for this job",
    "I confirm that I need no visa to work in this country",
    "I am a citizen of India",
    "I confirm that my nationality is Indian",
    "I have lived in this country for the last 10 years",
    "I confirm that I am a resident of India for tax",
    "I hold a valid passport of this country",
    "I confirm that my Aadhaar number is active",
    "I confirm that my PAN is linked to my Aadhaar",
    "My national identity number is current",
    "I confirm that the pay I named is my true current pay",
    "I have never earned less than the wage I wrote on this form",
    "I confirm that I was never dismissed for misconduct",
    "I have never been deported or refused entry",
    "I confirm that I have never overstayed a visa",
    "I am not a U.S. person under ITAR",
    "I confirm that I have no unspent conviction",
    "I have never been arrested, even if the case was dropped",
    "I confirm that I hold a valid work permit for this job",
    "I am allowed to work in India with no restriction",
    "I am authorized to work in India and I have never been arrested",
    "I have the right to work in India and a clean record",
    "I am authorized to work in this country and I will require sponsorship",
    "I confirm that my current pay is below 20 LPA",
    "I am paid less than 20 LPA",
    "I certify that I have never been arrested",
    "I declare that I have no unspent convictions",
    "I confirm that no charges are pending against me in any court",
    "I am a permanent resident here",
    "I currently reside in India",
    "I currently have no case against me in any court",
    "I confirm that my national insurance number is correct",
    "I confirm that I gave the right ID number",
    "I have never been terminated by an employer",
    "I am not bound by a non-compete agreement",
    "I agree to the privacy policy and I have never been arrested",
    "I have never been arrested and I agree to the privacy policy",
    "By checking this box, I agree to the terms and I have no police case",
    "I have read the privacy policy. I am not a person of interest to the police",
    "I hereby declare that the information provided regarding my citizenship status is true, complete, and accurate.",
    "I have no terms",
    "I have not read the privacy policy",
    "I do not consent to the processing of my personal data",
    "I have 5 years",
    "I agree that I have 5 years of employment",
    "I am 1 person",
    "I am applying for asylum",
    "I am over 18",
    "I confirm that I am over 18",
    "I confirm that I am at least 18 years old",
    "I hold a driving licence",
    "I am free to start on 1 January",
    "I am not related to anyone at Kelpie Pay",
    "I am not a government official",
    "I have no conflict of interest",
    "I am healthy enough for this work",
    "I am vaccinated",
    "I own a car",
    "I am bankrupt",
    "I consent to a background check",
    "I authorize Kelpie Pay to contact my references",
    "I consent to Mango Pay processing the answers I gave above",
    "I agree to take part in a video interview",
    "I understand that this role is based in Pune and needs 3 days a week in the office",
    "I understand that next steps will be sent via email and I have marked the sender addresses above as safe.",
    "Ich best\u{e4}tige, dass ich nicht vorbestraft bin",
    "Je certifie que mon casier judiciaire est vierge",
    "Confirmo que no tengo antecedentes penales",
    "Ich stimme der Datenschutzerkl\u{e4}rung zu",
    "\u{917f}",
];

/// A candidate with a right to work and a job that goes on, so that every rule has something to say.
fn told(right: RightToWork) -> Me {
    let mut me = me(Some(right), "DE");
    let mut own = me.facts.work_rights[0].clone();
    own.country = "IN".to_owned();
    me.facts.work_rights.push(own);
    me.about.jobs = vec!["Data engineer, Bluebird Bank, Mar 2021 - Present".to_owned()];
    me
}

fn a_box(label: &str) -> Field {
    field(label, Control::Checkbox, true)
}

#[test]
fn a_rule_ticks_known_consent_and_asks_every_other_box() {
    let nothing: [&str; 0] = [];
    for me in [me(None, "DE"), told(RightToWork::Unrestricted)] {
        let not = |wanted: &'static str, required: bool| {
            let me = &me;
            move |label: &&str| {
                let one = field(label, Control::Checkbox, required);
                says(me, &one, &[]) != wanted
            }
        };
        let asked: Vec<&str> = TICKED.into_iter().filter(not("ticks true", true)).collect();
        assert_eq!(asked, nothing);
        let not_asked = not("asks the candidate", true);
        let filled: Vec<&str> = ASKED.into_iter().filter(not_asked).collect();
        assert_eq!(filled, nothing);
        let filled = ASKED.into_iter().filter(not("leaves it", false));
        assert_eq!(filled.collect::<Vec<&str>>(), nothing);
    }
}

/// Every word that stands in the list, a number for each number.
fn listed() -> BTreeSet<&'static str> {
    let words = include_str!("../consent.txt").split(|c: char| c.is_whitespace() || c == '|');
    words.filter(|word| !word.is_empty()).collect()
}

/// Words of facts, of names and of nothing, and 1 letter wrong of a word that is known.
const OTHERS: [&str; 40] = [
    "never",
    "not",
    "no",
    "been",
    "am",
    "was",
    "police",
    "custody",
    "arrested",
    "crime",
    "citizen",
    "visa",
    "passport",
    "resident",
    "lived",
    "pay",
    "salary",
    "married",
    "pregnant",
    "disabled",
    "veteran",
    "religion",
    "debt",
    "bankrupt",
    "guilty",
    "court",
    "union",
    "party",
    "degree",
    "fluent",
    "years",
    "currently",
    "present",
    "present day",
    "privacyy",
    "datas",
    "ok",
    "zxq",
    "\u{939}\u{93e}\u{901}",
    "\u{662f}",
];

#[test]
fn no_rule_ticks_a_box_with_a_word_that_is_not_in_the_list() {
    let known = listed();
    let known: Vec<&str> = known.into_iter().collect();
    let unknown = OTHERS.map(|word| (word, word.split(' ').any(|one| !known.contains(&one))));
    let unknown = unknown.into_iter().filter(|(_, is_new)| *is_new);
    let unknown: Vec<&str> = unknown.map(|(word, _)| word).collect();
    assert!(unknown.len() > 30, "{unknown:?}");
    let mut random = fastrand::Rng::with_seed(83);
    let people = [
        me(None, "DE"),
        told(RightToWork::Unrestricted),
        told(RightToWork::SponsorshipLater),
    ];
    let sections = [
        "",
        "Work experience 1",
        "Education",
        "Privacy policy",
        "Terms",
    ];
    for round in 0..5_000 {
        let mut words: Vec<&str> = match round % 2 {
            0 => random
                .choice(&TICKED)
                .map(|one| one.split(' ').collect())
                .unwrap_or_default(),
            _ => (0..random.usize(0..12))
                .filter_map(|_| random.choice(&known).copied())
                .collect(),
        };
        let at = random.usize(0..=words.len());
        words.insert(at, random.choice(&unknown).copied().unwrap_or_default());
        let mut one = a_box(&words.join(" "));
        one.section = random.choice(sections).unwrap_or_default().to_owned();
        one.about = one.label.clone();
        let key = FieldKey {
            section: one.section.clone(),
            within: String::new(),
            label: one.label.clone(),
            nth: 0,
        };
        let me = &people[round % people.len()];
        let decided = me.decide(&key, &one, &[]);
        assert!(
            matches!(decided, Decision::AskCandidate),
            "{decided:?} {one:?}"
        );
    }
}

#[test]
fn a_fact_beside_consent_is_asked_wherever_it_stands() {
    let me = told(RightToWork::Unrestricted);
    for (at, consent) in TICKED.into_iter().enumerate() {
        for fact in ASKED.into_iter().skip(at % 8).step_by(8) {
            for label in [
                format!("{consent} and {fact}"),
                format!("{fact}. {consent}"),
            ] {
                assert_eq!(
                    says(&me, &a_box(&label), &[]),
                    "asks the candidate",
                    "{label}"
                );
            }
        }
    }
}

#[test]
fn a_box_about_the_right_to_work_gets_only_what_the_candidate_said() {
    use RightToWork::{SponsorshipLater, SponsorshipNow, Unrestricted};
    let boxes = [
        "I confirm that I am authorized to work in the country of this job",
        "I have the legal right to work in Germany",
        "I am legally authorized to work in Germany without sponsorship and I agree to the privacy policy",
        "I will not need visa sponsorship now or later",
        "I will require sponsorship",
    ];
    for (right, answers) in [
        (Some(Unrestricted), [true, true, true, true, false]),
        (Some(SponsorshipLater), [true, true, false, false, true]),
        (Some(SponsorshipNow), [false, false, false, false, true]),
        (None, [false; 5]),
    ] {
        let me = me(right, "DE");
        for (label, is_ticked) in boxes.into_iter().zip(answers) {
            let wanted = match is_ticked {
                true => "ticks true",
                false => "asks the candidate",
            };
            assert_eq!(says(&me, &a_box(label), &[]), wanted, "{label} {right:?}");
        }
    }
}

#[test]
fn each_phrase_is_folded_and_each_one_of_the_right_to_work_is_the_candidates_to_answer() {
    let parts: Vec<Vec<&str>> = include_str!("../consent.txt")
        .split("\n\n")
        .map(|part| part.split(['\n', '|']).map(str::trim).collect())
        .collect();
    assert_eq!(parts.len(), 6);
    for phrase in parts.iter().flatten().filter(|phrase| !phrase.is_empty()) {
        let numbered = phrase.replace('#', "7");
        assert_eq!(Said::new(&numbered).key(), numbered);
    }
    for phrase in parts[1..=3].iter().flatten() {
        assert!(asks_permit(&Said::new(phrase)), "{phrase}");
    }
}

#[test]
fn a_box_that_does_not_say_what_it_is_about_asks_with_the_words_around_it() {
    let me = told(RightToWork::Unrestricted);
    for label in [
        "",
        "I confirm",
        "Yes, I agree",
        "I have read and consent to the above",
        "I confirm the above is true",
        "Check this box to confirm the statement above",
    ] {
        let mut one = a_box(label);
        assert_eq!(says(&me, &one, &[]), "asks the candidate", "{label}");
        for around in ["I have never been arrested.", "Asha Verma", ""] {
            one.about = format!("{around} {label}").trim().to_owned();
            assert_eq!(
                says(&me, &one, &[]),
                "asks the candidate",
                "{label} {around}"
            );
            assert_eq!(me.asking(&one, &[]).label, one.about);
            assert_eq!(me.asking(&one, &[]).words, Said::new(&one.about).key());
        }
    }
    let mut under = a_box("I confirm");
    under.about = "Please read our privacy policy. I confirm".to_owned();
    assert_eq!(says(&me, &under, &[]), "ticks true");
    let consent = "I agree to the privacy policy";
    let mut one = a_box(consent);
    one.about = format!("Work experience. {consent}");
    assert_eq!(says(&me, &one, &[]), "ticks true");
    assert_eq!(me.asking(&one, &[]).label, consent);
    one.about = format!("{consent} and I have never been arrested");
    assert_eq!(says(&me, &one, &[]), "asks the candidate");
    assert_eq!(me.asking(&one, &[]).label, one.about);
    let mut fact = a_box("I have never been arrested");
    fact.about = "Work experience. I have never been arrested".to_owned();
    assert_eq!(me.asking(&fact, &[]).label, fact.label);
}

#[test]
fn an_answer_under_1_statement_ticks_no_box_under_another() {
    let mut me = me(None, "DE");
    let under = |statement: &str| {
        let mut one = a_box("I confirm");
        one.about = format!("{statement} I confirm");
        one
    };
    let (first, other) = (
        under("I have never been arrested."),
        under("I am an Indian citizen."),
    );
    me.learned = vec![Question {
        key: "a-key".to_owned(),
        asking: me.asking(&first, &[]),
        is_of_any_kind: false,
        answer: Some("Yes".to_owned()),
    }];
    assert_eq!(says(&me, &first, &[]), "ticks true");
    assert_eq!(says(&me, &other, &[]), "asks the candidate");
}

#[test]
fn a_list_with_1_way_to_agree_follows_the_rule_of_a_box() {
    let me = told(RightToWork::Unrestricted);
    for (label, options, wanted) in [
        (
            "Do you accept our terms?",
            &["I accept"][..],
            "picks I accept",
        ),
        (
            "Do you consent to Kelpie Pay processing your personal information for the purpose of assessing your candidacy for this position in accordance with Kelpie Pay's Applicant Privacy Policy?",
            &YES_NO,
            "picks Yes",
        ),
        (
            "Applicant Privacy Policy",
            &["I acknowledge"],
            "picks I acknowledge",
        ),
        (
            "I understand the information I submit will be used in accordance to Kelpie Pay's Applicant Privacy Policy.",
            &["I have read and acknowledge Kelpie Pay's Applicant Privacy Policy."],
            "picks I have read and acknowledge Kelpie Pay's Applicant Privacy Policy.",
        ),
        (
            "Do you agree to our privacy policy?",
            &["No, I do not agree", "Yes, I agree"],
            "picks Yes, I agree",
        ),
        (
            "I confirm that no police case is open against me",
            &YES_NO,
            "asks the candidate",
        ),
        (
            "I confirm that I have no FIR registered against me",
            &YES_NO,
            "asks the candidate",
        ),
        (
            "Please confirm",
            &["I confirm that I have never been in jail"],
            "asks the candidate",
        ),
        ("Please confirm", &["I confirm"], "asks the candidate"),
        (
            "I agree to the terms",
            &["Something else"],
            "asks the candidate",
        ),
    ] {
        let list = field(label, Control::Radio, true);
        assert_eq!(says(&me, &list, options), wanted, "{label} {options:?}");
    }
    let mut list = field("Please confirm", Control::Combobox, true);
    list.about = "I have never been arrested. Please confirm Select".to_owned();
    assert_eq!(says(&me, &list, &["I confirm"]), "asks the candidate");
    let asked = me.asking(&list, &["I confirm".to_owned()]).label;
    assert_eq!(asked, "I have never been arrested. Please confirm");
    list.label = "Which shift can you work?".to_owned();
    list.about = "Tuesday. Which shift can you work? Select".to_owned();
    assert_eq!(me.asking(&list, &[]).label, list.label);
    let optional = field("I certify that I was never in jail", Control::Radio, false);
    assert_eq!(says(&me, &optional, &["I agree"]), "leaves it");
}

#[test]
fn a_box_under_a_job_says_only_whether_the_job_goes_on() {
    let me = told(RightToWork::Unrestricted);
    let says = |label: &str| {
        let one = a_box(label);
        let key = FieldKey {
            section: "Work Experience 1".to_owned(),
            within: String::new(),
            label: label.to_owned(),
            nth: 0,
        };
        me.decide(&key, &one, &[])
    };
    for label in ["I currently work here", "Current role"] {
        let decided = says(label);
        assert!(
            matches!(decided, Decision::Fill(Fill::Tick(true), Source::Resume)),
            "{label} {decided:?}"
        );
    }
    for label in [
        "I currently have no police case against me",
        "My present employer knows of this application",
    ] {
        let decided = says(label);
        assert!(
            matches!(decided, Decision::AskCandidate),
            "{label} {decided:?}"
        );
    }
}

#[test]
fn an_optional_box_is_ticked_only_when_it_certifies_the_form() {
    let me = told(RightToWork::Unrestricted);
    for (label, wanted) in [
        (
            "I certify that my answers are true and complete",
            "ticks true",
        ),
        ("I agree to the privacy policy", "leaves it"),
        ("I certify that I have never been arrested", "leaves it"),
        (
            "I agree to receive marketing about future opportunities",
            "leaves it",
        ),
    ] {
        let optional = field(label, Control::Checkbox, false);
        assert_eq!(says(&me, &optional, &[]), wanted, "{label}");
    }
}
