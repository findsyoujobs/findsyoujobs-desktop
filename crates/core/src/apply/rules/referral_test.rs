use findsyoujobs_store::apply::Source;
use findsyoujobs_store::people::Referrer;

use super::super::form::{Control, Field};
use super::tests::{field, key_of, me, says};
use super::{Decision, Me};

const YES_NO: &[&str] = &["Yes", "No"];

fn referred_by(contact: &str) -> Me {
    Me {
        referrer: Some(Referrer {
            name: "Mira K.".to_owned(),
            contact: contact.to_owned(),
            may_name: true,
        }),
        ..me(None, "IN")
    }
}

#[test]
fn r11_38_a_form_gets_no_without_a_record_and_yes_or_the_name_with_one() {
    let nobody = me(None, "IN");
    let mira = referred_by("mira@example.com");
    for (label, control, options, without, with) in [
        (
            "Did you hear about this job posting from a current EA Team Member? If so, who referred you?",
            Control::Text,
            &[][..],
            "writes No",
            "writes Mira K.",
        ),
        (
            "Were you referred by an employee?",
            Control::Radio,
            YES_NO,
            "picks No",
            "picks Yes",
        ),
        (
            "Were you referred by an employee?",
            Control::Text,
            &[],
            "writes No",
            "writes Yes, Mira K.",
        ),
        (
            "Were you referred by an employee or an agency?",
            Control::Radio,
            YES_NO,
            "picks No",
            "picks Yes",
        ),
        (
            "Which recruiter or agency referred you?",
            Control::Text,
            &[],
            "writes N/A",
            "writes N/A",
        ),
        (
            "Name and email of the employee who referred you",
            Control::Text,
            &[],
            "writes N/A",
            "writes Mira K., mira@example.com",
        ),
        (
            "Referrer's phone",
            Control::Text,
            &[],
            "asks a model",
            "asks a model",
        ),
        (
            "Employee referral",
            Control::Radio,
            &["Ada W.", "Mira K."],
            "asks a model",
            "picks Mira K.",
        ),
    ] {
        let field = field(label, control, true);
        assert_eq!(says(&nobody, &field, options), without, "{label}");
        assert_eq!(says(&mira, &field, options), with, "{label}");
    }
}

#[test]
fn a_field_for_an_email_gets_no_word_that_is_no_email() {
    let email = |required| Field {
        kind: "email".to_owned(),
        ..field("Referrer's email", Control::Text, required)
    };
    let gets = |me: &Me, required| says(me, &email(required), &[]);
    assert_eq!(gets(&me(None, "IN"), false), "leaves it");
    assert_eq!(gets(&me(None, "IN"), true), "asks a model");
    assert_eq!(gets(&referred_by("+91 98765 43210"), false), "leaves it");
    let mail = referred_by("mira@example.com");
    assert_eq!(gets(&mail, false), "writes mira@example.com");
}

#[test]
fn an_answer_about_the_referrer_says_that_it_comes_from_the_record_of_the_job() {
    let asked = field("Were you referred by an employee?", Control::Radio, true);
    let options: Vec<String> = YES_NO.iter().map(|&one| one.to_owned()).collect();
    for me in [me(None, "IN"), referred_by("")] {
        let decision = me.decide(&key_of(&asked), &asked, &options);
        assert!(matches!(decision, Decision::Fill(_, Source::Referral)));
    }
}

#[test]
fn how_the_candidate_heard_of_the_job_is_no_question_about_a_referrer() {
    let mira = referred_by("");
    let asked = field(
        "How did you hear about this job? If from an employee, who referred you?",
        Control::Text,
        true,
    );
    let alone = me(None, "IN");
    assert_eq!(says(&mira, &asked, &[]), says(&alone, &asked, &[]));
    let name = field("Preferred name to be referred to as", Control::Text, false);
    assert_ne!(says(&mira, &name, &[]), "writes Mira K.");
}

#[test]
fn a_model_reads_who_referred_the_candidate_and_never_how_to_reach_them() {
    let sheet = referred_by("mira@example.com").sheet();
    assert!(
        sheet.contains("Referred to this job by: Mira K."),
        "{sheet}"
    );
    assert!(!sheet.contains("mira@example.com"), "{sheet}");
    let alone = me(None, "IN").sheet();
    assert!(alone.contains("Referred to this job by: nobody"), "{alone}");
}

/// The headings and the labels are of live forms of The Athletic, Culligan, Giving Home and Cook's, and the last
/// question is ours.
#[test]
fn r11_47_a_consent_and_a_referral_keep_their_rules_under_a_heading_that_names_somebody() {
    let certifies = "I hereby certify that the answers given by me are true and correct to the best of my knowledge.";
    let by_culligan = "If you were referred by a Culligan Quench employee, a Culligan Global employee, or a Culligan business unit employee, please provide their full name and department, if available. If not, enter 'N/A.'";
    let by_giving_home =
        "Were you referred to Giving Home by a current Giving Home employee or contractor?";
    let by_the_athletic = "Did someone from The Athletic refer you?";
    for (section, label, control, options, required, left) in [
        (
            "Referrals",
            by_the_athletic,
            Control::Radio,
            YES_NO,
            "picks No",
            "picks No",
        ),
        (
            "Referral Name",
            by_culligan,
            Control::Text,
            &[][..],
            "writes N/A",
            "leaves it",
        ),
        (
            "Referred to Giving Home?",
            by_giving_home,
            Control::Radio,
            YES_NO,
            "picks No",
            "picks No",
        ),
        (
            "Reference 2",
            certifies,
            Control::Radio,
            YES_NO,
            "picks Yes",
            "leaves it",
        ),
        (
            "Reference 2",
            certifies,
            Control::Checkbox,
            &[],
            "ticks true",
            "leaves it",
        ),
        (
            "Referral Name",
            "Referrer's email",
            Control::Text,
            &[],
            "asks the candidate",
            "leaves it",
        ),
    ] {
        for (is_required, expected) in [(true, required), (false, left)] {
            let asked = Field {
                section: section.to_owned(),
                is_of_another: Some(true),
                ..field(label, control, is_required)
            };
            let says = says(&me(None, "IN"), &asked, options);
            assert_eq!(says, expected, "{section}: {label} {is_required}");
        }
    }
}
