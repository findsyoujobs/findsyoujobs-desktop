use std::collections::HashMap;

use super::super::form::Control;
use super::super::words::Said;
use super::Me;
use super::facts_test::known_well;
use super::tests::{field, says};

const FUTURE: &str = "May employers keep your details and contact you about their future jobs?";
const ALERTS: &str = "Do you want job alerts from employers?";
const MAIL: &str = "Do you want newsletters and marketing mail from employers?";
const TEXTS: &str = "May employers send you text messages, such as SMS or WhatsApp?";
const YES_NO: &[&str] = &["Yes", "No"];

#[test]
fn r11_44_an_offer_goes_to_the_candidate_once_for_its_kind() {
    let consents = [
        "Yes - I consent to receiving text messages",
        "No - I do not consent to receiving text messages",
    ];
    for (kind, label, control, options) in [
        (
            FUTURE,
            "Please email me about future job openings",
            Control::Combobox,
            YES_NO,
        ),
        (
            FUTURE,
            "Please email me about future job openings",
            Control::Combobox,
            &[],
        ),
        (
            FUTURE,
            "Can Loopio contact you about future job opportunities for up to 1 year?",
            Control::Buttons,
            YES_NO,
        ),
        (
            FUTURE,
            "Can we retain your data for up to 12 months to consider you for future opportunities at Wiz?",
            Control::Combobox,
            YES_NO,
        ),
        (
            FUTURE,
            "Yes, Keyloop can contact me about future job opportunities for up to 1 year Privacy policy",
            Control::Checkbox,
            &[],
        ),
        (
            FUTURE,
            "Yes, Veeva Systems can contact me about future job opportunities for up to 2 years Privacy policy",
            Control::Checkbox,
            &[],
        ),
        (
            FUTURE,
            "By checking this box, I agree to allow Braze to retain my data for future opportunities for employment for up to 1460 days",
            Control::Checkbox,
            &[],
        ),
        (
            FUTURE,
            "Select ‘Yes’ to join Braze’s Talent Community and receive newsletters",
            Control::Combobox,
            YES_NO,
        ),
        (
            ALERTS,
            "Send me job alerts for similar roles",
            Control::Checkbox,
            &[],
        ),
        (
            MAIL,
            "Interested in learning more about exciting careers at 1Password? Check this box to sign up. You can unsubscribe at any time.",
            Control::Checkbox,
            &[],
        ),
        (
            MAIL,
            "I consent to receive marketing communications",
            Control::Radio,
            YES_NO,
        ),
        (
            TEXTS,
            "Check Yes or No to indicate your agreement to receive text message updates from Plaid regarding your job application.",
            Control::Radio,
            &consents,
        ),
        (
            TEXTS,
            "Do you opt-in to receive WhatsApp messages from Stripe Recruiting?",
            Control::Combobox,
            YES_NO,
        ),
        (
            TEXTS,
            "I agree that Visa may reach out to me via SMS regarding my application and candidate experience. Message and data rates may apply. I can opt-out at any time.",
            Control::Combobox,
            YES_NO,
        ),
        (TEXTS, "WhatsApp", Control::Radio, &consents),
    ] {
        let offer = field(label, control, false);
        let asked = says(&known_well(), &offer, options);
        assert_eq!(asked, format!("asks once: {kind}"), "{label}");
        for (at, answer) in ["Yes", "No"].into_iter().enumerate() {
            let me = Me {
                learned: HashMap::from([(Said::new(kind).key().to_owned(), answer.to_owned())]),
                ..known_well()
            };
            let wanted = match (options.get(at), control) {
                (Some(option), _) => format!("picks {option}"),
                (None, Control::Checkbox) => format!("ticks {}", at == 0),
                (None, _) => format!("fills Search({answer:?}, {answer})"),
            };
            assert_eq!(says(&me, &offer, options), wanted, "{label}");
        }
    }
}

#[test]
fn r11_44_a_question_that_only_sounds_like_an_offer_is_none() {
    let me = known_well();
    for (label, control, is_required, options, answer) in [
        (
            "By connecting, I agree that I have read the Privacy Policy and that I may receive updates about future job opportunities.",
            Control::Checkbox,
            true,
            &[][..],
            "ticks true",
        ),
        (
            "Do you have experience in product marketing?",
            Control::Radio,
            true,
            YES_NO,
            "asks a model",
        ),
        (
            "Do you have experience with tools that send marketing mail?",
            Control::Radio,
            true,
            YES_NO,
            "asks a model",
        ),
        (
            "Have you built an SMS gateway?",
            Control::Radio,
            true,
            YES_NO,
            "asks a model",
        ),
        (
            "Can you join our marketing team in Pune by March?",
            Control::Radio,
            true,
            YES_NO,
            "asks a model",
        ),
        (
            "Do you use SMS gateways or marketing tools?",
            Control::Radio,
            true,
            YES_NO,
            "asks a model",
        ),
        (
            "What is your WhatsApp contact number?",
            Control::Text,
            false,
            &[],
            "asks a model",
        ),
        (
            "I do not want to receive marketing mail",
            Control::Checkbox,
            false,
            &[],
            "asks the candidate",
        ),
    ] {
        let asked = field(label, control, is_required);
        assert_eq!(says(&me, &asked, options), answer, "{label}");
    }
}
