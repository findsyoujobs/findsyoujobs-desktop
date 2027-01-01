use std::error::Error;
use std::fs;
use std::path::Path;

use findsyoujobs_mail::message::Mail;
use findsyoujobs_mail::place::{Placed, Rule, Tracked, place};
use findsyoujobs_mail::sort::{Kind, Sorted, is_about_applying, sort};

type Outcome = Result<(), Box<dyn Error>>;

const DEC_11: i64 = 1_796_990_400_000;

fn fixture(name: &str) -> Result<Mail, Box<dyn Error>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/mail");
    Ok(Mail::read(&fs::read(folder.join(format!("{name}.eml")))?))
}

fn written(from: &str, subject: &str, text: &str) -> Mail {
    let head = "Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: 8bit";
    Mail::read(format!("From: {from}\r\nSubject: {subject}\r\n{head}\r\n\r\n{text}").as_bytes())
}

fn job(id: &str, company: &str, title: &str, url: &str) -> Tracked {
    Tracked {
        id: id.to_owned(),
        company: company.to_owned(),
        title: title.to_owned(),
        url: Some(url.to_owned()),
        ..Tracked::default()
    }
}

fn board() -> Vec<Tracked> {
    vec![
        job(
            "tideline",
            "Tideline Systems",
            "Backend Engineer",
            "https://job-boards.greenhouse.io/tideline/jobs/4410021",
        ),
        job(
            "northwind",
            "Northwind",
            "Platform Engineer",
            "https://jobs.lever.co/northwind/6d1f0c52-7f0e-4b8e-9d7b-3f3b5a6c0d11",
        ),
        job(
            "lumen",
            "Lumen Health",
            "Senior Data Engineer",
            "https://careers.lumenhealth.example/jobs/senior-data-engineer",
        ),
        job(
            "oakridge",
            "Oakridge",
            "Site Reliability Engineer",
            "https://oakridge.wd5.myworkdayjobs.com/en-US/Careers/job/Remote/Site-Reliability-Engineer_R-20417",
        ),
        job(
            "meruna",
            "株式会社メルナ",
            "バックエンドエンジニア",
            "https://meruna.example/recruit/12",
        ),
    ]
}

fn sure(id: &str, rule: Rule) -> Placed {
    Placed {
        beside: vec![(id.to_owned(), rule)],
        is_sure: true,
    }
}

fn beside(ids: &[&str]) -> Placed {
    Placed {
        beside: ids
            .iter()
            .map(|id| ((*id).to_owned(), Rule::Name))
            .collect(),
        is_sure: false,
    }
}

fn kind(kind: Kind) -> Sorted {
    Sorted {
        kind,
        code: None,
        link: None,
        due_on: None,
    }
}

#[test]
fn r10_12_each_fixture_mail_is_sorted_and_tied_to_its_own_application() -> Outcome {
    let cases = [
        (
            "greenhouse-receipt",
            Kind::Confirmation,
            sure("tideline", Rule::Name),
        ),
        (
            "lever-receipt",
            Kind::Confirmation,
            sure("northwind", Rule::Link),
        ),
        (
            "ashby-receipt",
            Kind::Confirmation,
            sure("lumen", Rule::Name),
        ),
        (
            "workday-receipt",
            Kind::Confirmation,
            sure("oakridge", Rule::Domain),
        ),
        ("rejection", Kind::Rejection, sure("tideline", Rule::Name)),
        ("interview", Kind::Interview, sure("lumen", Rule::Domain)),
        ("offer", Kind::Offer, sure("lumen", Rule::Domain)),
        (
            "german-rejection",
            Kind::Rejection,
            sure("lumen", Rule::Name),
        ),
        (
            "japanese-receipt",
            Kind::Confirmation,
            sure("meruna", Rule::Name),
        ),
        ("other-role-rejection", Kind::Rejection, Placed::default()),
        (
            "unnamed-role-rejection",
            Kind::Rejection,
            sure("tideline", Rule::Name),
        ),
        ("newsletter", Kind::Unknown, Placed::default()),
    ];
    for (name, expected, placed) in cases {
        let mail = fixture(name)?;
        assert_eq!(sort(&mail, DEC_11), kind(expected), "{name}");
        assert_eq!(place(&mail, &board()), placed, "{name}");
    }
    Ok(())
}

#[test]
fn r10_7_a_code_and_a_link_are_read_and_a_number_far_from_them_is_neither() -> Outcome {
    let code = sort(&fixture("greenhouse-code")?, DEC_11);
    assert_eq!(code.kind, Kind::Verification);
    assert_eq!(code.code.as_deref(), Some("hQ7rTz2M"));
    let link = sort(&fixture("workday-verify")?, DEC_11);
    assert_eq!((link.kind, &link.code), (Kind::Verification, &None));
    assert_eq!(
        link.link.map(String::from).as_deref(),
        Some(
            "https://oakridge.wd5.myworkdayjobs.com/en-US/Careers/activate/8yq0v2k6h3/?redirect=%2Fen-US%2FCareers"
        )
    );
    let codes = [
        ("Your verification code is 482913.", Some("482913")),
        ("482913 is your one-time code", Some("482913")),
        ("Use this security code: 77120456", Some("77120456")),
        (
            "The verification code comes in another mail. Call +1-555-010-2000.",
            None,
        ),
        (
            "Your verification code arrives by post, see https://acme.example/a/123456",
            None,
        ),
        ("Your security code is Available now", None),
    ];
    for (text, expected) in codes {
        let sorted = sort(&written("a@ashbyhq.com", "Hello", text), DEC_11);
        assert_eq!(sorted.code.as_deref(), expected, "{text}");
    }
    let order = written("a@ashbyhq.com", "Order", "Your order 482913 has shipped.");
    assert_eq!(sort(&order, DEC_11), kind(Kind::Unknown));
    Ok(())
}

#[test]
fn r10_18_an_assessment_carries_the_last_day_the_mail_names() -> Outcome {
    let mail = fixture("assessment")?;
    let sorted = sort(&mail, DEC_11);
    assert_eq!(sorted.kind, Kind::Assessment);
    assert_eq!(sorted.due_on.as_deref(), Some("2026-12-23"));
    assert_eq!(place(&mail, &board()), sure("northwind", Rule::Name));
    let days = [
        ("Complete the coding test by 3 January.", Some("2027-01-03")),
        (
            "Complete the coding test within 5 days.",
            Some("2026-12-16"),
        ),
        (
            "Complete the coding test. It is due 2026-12-30.",
            Some("2026-12-30"),
        ),
        ("Complete the coding test by Feb 30.", None),
        ("Complete the coding test. We met on November 2.", None),
        ("Complete the coding test when you like.", None),
    ];
    for (text, expected) in days {
        let sorted = sort(&written("a@codility.com", "Test", text), DEC_11);
        assert_eq!(sorted.due_on.as_deref(), expected, "{text}");
        assert_eq!(sorted.kind, Kind::Assessment, "{text}");
    }
    Ok(())
}

#[test]
fn a_sentence_about_what_may_happen_decides_nothing() {
    let cases = [
        (
            "If you are not selected, we regret to inform you by mail.",
            Kind::Unknown,
        ),
        (
            "Our team will review it and reach out to schedule a call.",
            Kind::Unknown,
        ),
        (
            "Our process typically includes a coding challenge to complete at home.",
            Kind::Unknown,
        ),
        (
            "We cannot proceed until you confirm the address.",
            Kind::Unknown,
        ),
        ("We do not proceed without your documents.", Kind::Unknown),
        (
            "Your interview has been cancelled. We will not schedule a call.",
            Kind::Unknown,
        ),
        ("We are pleased to offer you a 20% discount.", Kind::Unknown),
        (
            "We are pleased to offer you an interview for the role.",
            Kind::Interview,
        ),
        (
            "Thank you for applying. We would like to schedule a call.",
            Kind::Interview,
        ),
        (
            "We would like to schedule a call. Unfortunately, we are not moving forward.",
            Kind::Unknown,
        ),
        (
            "We’re not moving forward with your application.",
            Kind::Rejection,
        ),
        (
            "No, thanks.\n\nOn Tue, Dec 1, 2026 at 9:00 AM Mira <m@acme.example> wrote:\n> We regret to inform you",
            Kind::Unknown,
        ),
        ("Fine.\n> We regret to inform you", Kind::Unknown),
    ];
    for (text, expected) in cases {
        let sorted = sort(&written("a@ashbyhq.com", "Hello", text), DEC_11);
        assert_eq!(sorted.kind, expected, "{text}");
    }
}

#[test]
fn r10_12_a_mail_that_fits_2_applications_at_1_employer_stands_beside_both() -> Outcome {
    let mut board = board();
    board.push(job(
        "frontend",
        "Tideline Systems, Inc.",
        "Frontend Engineer",
        "https://boards.greenhouse.io/tideline/jobs/4410099",
    ));
    let unnamed = fixture("unnamed-role-rejection")?;
    assert_eq!(place(&unnamed, &board), beside(&["tideline", "frontend"]));
    let named = fixture("rejection")?;
    assert_eq!(place(&named, &board), sure("tideline", Rule::Name));
    let other = fixture("other-role-rejection")?;
    assert_eq!(place(&other, &board), Placed::default());
    board.push(job(
        "twin",
        "Tideline Systems",
        "Backend Engineer",
        "https://boards.greenhouse.io/tideline/jobs/4410100",
    ));
    assert_eq!(place(&named, &board), beside(&["tideline", "twin"]));
    let linked = written(
        "Tideline Systems <no-reply@greenhouse.io>",
        "Your application",
        "Not moving forward: https://boards.greenhouse.io/tideline/jobs/4410100?gh_jid=4410100",
    );
    let placed = place(&linked, &board);
    assert_eq!(placed, sure("twin", Rule::Link));
    Ok(())
}

#[test]
fn a_mail_never_reaches_an_application_it_does_not_name() {
    let remote = job(
        "remote",
        "Remote",
        "Engineer",
        "https://jobs.lever.co/remote/1",
    );
    let acme = job(
        "acme",
        "Acme",
        "Backend Engineer",
        "https://www.linkedin.com/jobs/view/42",
    );
    let labs = job(
        "labs",
        "Acme Labs",
        "Backend Engineer",
        "https://jobs.lever.co/acmelabs/2",
    );
    let board = [remote, acme, labs];
    let cases = [
        (
            "Globex <no-reply@ashbyhq.com>",
            "Your remote application",
            "We are not moving forward.",
            Placed::default(),
        ),
        (
            "Globex <no-reply@ashbyhq.com>",
            "Remote Engineer at Globex",
            "We are not moving forward.",
            Placed::default(),
        ),
        (
            "Acme Labs <no-reply@ashbyhq.com>",
            "Your application",
            "Hello",
            sure("labs", Rule::Name),
        ),
        (
            "no-reply@ashbyhq.com",
            "Thank you for applying to Acme Labs",
            "Hello",
            sure("labs", Rule::Name),
        ),
        (
            "no-reply@ashbyhq.com",
            "Thank you for applying to Acme",
            "Hello",
            sure("acme", Rule::Name),
        ),
        (
            "no-reply@ashbyhq.com",
            "Thank you for applying to Acme Foods",
            "Hello",
            Placed::default(),
        ),
        (
            "no-reply@ashbyhq.com",
            "Thank you for applying to Acme-Foods",
            "Hello",
            Placed::default(),
        ),
        (
            "Jane at Acme <jane@gmail.com>",
            "Hello",
            "Hello",
            sure("acme", Rule::Name),
        ),
        (
            "LinkedIn <jobs@linkedin.com>",
            "Your application",
            "https://www.linkedin.com/jobs/view/99",
            Placed::default(),
        ),
        (
            "no-reply@ashbyhq.com",
            "Your Acme application",
            "Thank you for applying for the Senior Backend Engineer role.",
            Placed::default(),
        ),
        (
            "no-reply@ashbyhq.com",
            "Acme | Data Analyst",
            "Hello",
            Placed::default(),
        ),
        (
            "no-reply@ashbyhq.com",
            "Your application",
            "Backend Engineer at Acme: we are not moving forward.",
            sure("acme", Rule::Name),
        ),
        (
            "no-reply@ashbyhq.com",
            "Your application",
            "We are not moving forward. Acme is mentioned here.",
            Placed::default(),
        ),
        ("", "", "", Placed::default()),
    ];
    for (from, subject, text, expected) in cases {
        let placed = place(&written(from, subject, text), &board);
        assert_eq!(placed, expected, "{from} {subject} {text}");
    }
}

#[test]
fn r10_17_a_sender_the_candidate_attached_stays_tied_to_that_employer() {
    let mut acme = job(
        "acme",
        "Acme",
        "Backend Engineer",
        "https://jobs.lever.co/acme/1",
    );
    acme.senders = vec![("jane@agency.example".to_owned(), "Jane Doe".to_owned())];
    let jane = written("Jane Doe <Jane@Agency.example>", "Hello", "Hello");
    assert_eq!(
        place(&jane, std::slice::from_ref(&acme)),
        sure("acme", Rule::Sender)
    );
    let john = written("John Doe <john@agency.example>", "Hello", "Hello");
    assert_eq!(place(&john, &[acme]), Placed::default());
}

#[test]
fn a_mail_with_broken_headers_is_read_and_ties_to_nothing() -> Outcome {
    let mail = fixture("broken-headers")?;
    assert_eq!(mail.headers.message_id, None);
    assert!(!mail.headers.is_from_hiring(), "{:?}", mail.headers);
    for raw in [
        &b""[..],
        b"\r\n\r\n",
        b"From:\r\nSubject:\r\n\r\n",
        &[0xff; 64],
    ] {
        assert_eq!(Mail::read(raw).headers.domain(), "");
        assert_eq!(place(&Mail::read(raw), &board()), Placed::default());
    }
    Ok(())
}

#[test]
fn r10_6_only_a_subject_about_an_application_opens_the_mail_of_a_stranger() {
    for subject in [
        "Your application to Acme",
        "Einladung zum Vorstellungsgespräch: Bewerbung",
        "Interview on Friday",
    ] {
        assert!(is_about_applying(subject), "{subject}");
    }
    for subject in ["Your verification code", "Your invoice", "Lunch?", ""] {
        assert!(!is_about_applying(subject), "{subject}");
    }
}

#[test]
fn a_link_inside_another_link_is_read_too() {
    let text = "Go to https://click.example/t?u=https%3A%2F%2Fjobs.lever.co%2Facme%2F1. Bye <https://a.example/x>, https://a.example/x";
    let links: Vec<String> = written("a@b.example", "x", text)
        .links
        .into_iter()
        .map(String::from)
        .collect();
    assert_eq!(
        links,
        [
            "https://jobs.lever.co/acme/1",
            "https://click.example/t?u=https%3A%2F%2Fjobs.lever.co%2Facme%2F1",
            "https://a.example/x",
        ]
    );
}

#[test]
fn r10_19_the_job_in_the_subject_or_first_lines_comes_before_one_further_down() {
    let board = [
        job(
            "backend",
            "Tideline Systems",
            "Backend Engineer",
            "https://boards.greenhouse.io/tideline/jobs/4410021",
        ),
        job(
            "frontend",
            "Tideline Systems",
            "Frontend Engineer",
            "https://boards.greenhouse.io/tideline/jobs/4410099",
        ),
    ];
    let from = "Tideline Systems <no-reply@greenhouse.io>";
    let more = "We review it now.\n\nOther open jobs at our company:\nFrontend Engineer\nhttps://boards.greenhouse.io/tideline/jobs/4410099";
    let role = "We review it now. We also look for people for the Frontend Engineer role.";
    for (subject, text) in [
        ("Thank you for applying for Backend Engineer", more),
        ("Your application: Backend Engineer", role),
        ("Backend Engineer at Tideline Systems", more),
        (
            "Your application",
            "Hi Asha,\nThank you for applying for the Backend Engineer role.\n\nYou may also like the Frontend Engineer role.",
        ),
    ] {
        let placed = place(&written(from, subject, text), &board);
        assert_eq!(placed.is_sure, true, "{subject} {text} {placed:?}");
        assert_eq!(placed.beside[0].0, "backend", "{subject} {text}");
    }
    let twin = job(
        "twin",
        "Tideline Systems",
        "Backend Engineer",
        "https://boards.greenhouse.io/tideline/jobs/4410100",
    );
    let twins = [board[0].clone(), twin];
    let link = "See https://boards.greenhouse.io/tideline/jobs/4410100";
    let subject = "Your application for Backend Engineer";
    let placed = place(&written(from, subject, link), &twins);
    assert_eq!(placed.beside.len(), 1, "{placed:?}");
    assert_eq!(placed.beside[0].0, "twin");
    assert_eq!(place(&written(from, subject, "Hi"), &twins).beside.len(), 2);
    let both = "Thank you for applying for the Backend Engineer and the Frontend Engineer roles.";
    let placed = place(&written(from, "Your applications", both), &board);
    assert_eq!(placed.beside.len(), 2, "{placed:?}");
}
