//! The Gmail reader against a server that answers as the Gmail API does.

#[allow(dead_code, reason = "each test program uses its own part of it")]
mod web;

use std::error::Error;

use findsyoujobs_mail::gmail::Mailbox;
use findsyoujobs_mail::mailbox::{Failure, Holds, Part};
use findsyoujobs_mail::trust::Trust;
use serde_json::json;
use web::google::{ADDRESS, FakeGoogle, refusal};

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const ALL: &str = "All Mail";
const NOW: i64 = 1_797_336_000_000;
const SINCE: i64 = NOW - 30 * 24 * 60 * 60 * 1_000;

fn written(from: &str, subject: &str) -> Vec<u8> {
    format!("From: {from}\r\nTo: {ADDRESS}\r\nSubject: {subject}\r\nMessage-ID: <{subject}@mail.example>\r\n\r\nHi {subject}\r\n").into_bytes()
}

fn mailbox(fake: &FakeGoogle) -> Outcome<Mailbox> {
    let trust = Trust::only(fake.authority())?;
    Ok(Mailbox::new(&trust, fake.api()?, fake.access())?)
}

fn subjects(part: &Part) -> Vec<&str> {
    let listed = part.listed.iter();
    listed
        .map(|listed| listed.headers.subject.as_str())
        .collect()
}

async fn part(mailbox: &mut Mailbox, folder: &str, from: Option<&str>) -> Outcome<Part> {
    Ok(mailbox.newer(folder, from, SINCE).await?)
}

#[tokio::test]
async fn r10_5_the_first_read_takes_30_days_and_the_next_one_only_what_came_since() -> Outcome {
    let fake = FakeGoogle::start().await?;
    fake.deliver(&["INBOX"], SINCE - 60_000, &written("old@b.example", "old"));
    fake.deliver(
        &["INBOX"],
        NOW - 2_000,
        &written("Tide <No-Reply@tide.example>", "first"),
    );
    fake.deliver(&["SPAM"], NOW - 1_500, &written("s@b.example", "spam"));
    fake.deliver(&["SENT"], NOW - 1_000, &written(ADDRESS, "sent"));
    fake.deliver(&[], NOW - 500, &written("a@b.example", "archived"));
    let mut mailbox = mailbox(&fake)?;
    let first = part(&mut mailbox, ALL, None).await?;
    assert_eq!(subjects(&first), ["first", "archived"]);
    let listed = &first.listed[0];
    assert_eq!(listed.received_at, NOW - 2_000);
    assert_eq!(listed.headers.sender, "no-reply@tide.example");
    assert_eq!(listed.headers.sender_name, "Tide");
    assert_eq!(
        listed.headers.message_id.as_deref(),
        Some("first@mail.example")
    );
    assert_eq!(first.next, None);
    let spam = part(&mut mailbox, "SPAM", None).await?;
    assert_eq!(subjects(&spam), ["spam"]);

    let none = part(&mut mailbox, ALL, first.cursor.as_deref()).await?;
    assert_eq!((subjects(&none), &none.cursor), (vec![], &first.cursor));
    fake.deliver(&["SENT"], NOW, &written(ADDRESS, "sent again"));
    fake.deliver(&["SPAM"], NOW, &written("s@b.example", "spam again"));
    fake.deliver(&["INBOX"], NOW, &written("a@b.example", "second"));
    let second = part(&mut mailbox, ALL, none.cursor.as_deref()).await?;
    assert_eq!(subjects(&second), ["second"]);
    let again = part(&mut mailbox, "SPAM", spam.cursor.as_deref()).await?;
    assert_eq!(subjects(&again), ["spam again"]);
    Ok(())
}

#[tokio::test]
async fn r10_1_the_app_asks_only_to_read_and_opens_no_text_before_it_wants_it() -> Outcome {
    let fake = FakeGoogle::start().await?;
    let id = fake.deliver(&["INBOX"], NOW, &written("a@b.example", "hello"));
    let mut mailbox = mailbox(&fake)?;
    let read = part(&mut mailbox, ALL, None).await?;
    let asked = fake.asked();
    assert!(
        asked.iter().all(|asked| asked.starts_with("GET ")),
        "{asked:?}"
    );
    assert!(
        !asked
            .iter()
            .any(|asked| asked.contains("format=raw") || asked.contains("full"))
    );
    let mail = mailbox.mail(ALL, &read.listed[0].id).await?;
    let mail = mail.ok_or("no mail")?;
    assert_eq!(
        (mail.text.trim(), mail.headers.subject.as_str()),
        ("Hi hello", "hello")
    );
    fake.delete(&id);
    assert_eq!(mailbox.mail(ALL, &id).await?, None);
    Ok(())
}

/// What the app asks to read 1 mail.
const QUESTIONS: [&str; 2] = [
    "format=minimal&fields=labelIds",
    "format=raw&fields=labelIds%2Craw",
];

/// What the app asked about this mail since the test last looked.
fn asked_about(fake: &FakeGoogle, id: &str) -> Vec<String> {
    let before = format!("/messages/{id}?");
    let asked = fake.asked().into_iter();
    asked
        .filter_map(|asked| asked.split_once(&before).map(|(_, query)| query.to_owned()))
        .collect()
}

/// Gmail finds a mail by its id wherever it is, so the app asks for the labels first. The answer to that
/// question names no subject and holds no text.
#[tokio::test]
async fn r10_4b_a_mail_is_fetched_only_while_its_folder_holds_it() -> Outcome {
    let fake = FakeGoogle::start().await?;
    fake.add_label("Label_7", "Jobs");
    fake.add_label("Label_8", "Jobs/Old");
    let mut mailbox = mailbox(&fake)?;
    let cases: [(&str, &[&str], usize); 14] = [
        ("Jobs", &["Label_7", "INBOX"], 2),
        ("Jobs", &["Label_7"], 2),
        ("Jobs", &["INBOX"], 1),
        ("Jobs", &["Label_8"], 1),
        ("Jobs", &["Label_7", "TRASH"], 1),
        ("Jobs", &["Label_7", "SPAM"], 1),
        ("SPAM", &["SPAM"], 2),
        ("SPAM", &["SPAM", "TRASH"], 1),
        ("SPAM", &["INBOX"], 1),
        (ALL, &["INBOX"], 2),
        (ALL, &[], 2),
        (ALL, &["INBOX", "TRASH"], 1),
        (ALL, &["SPAM"], 1),
        ("No such label", &["INBOX"], 0),
    ];
    for (folder, labels, questions) in cases {
        let id = fake.deliver(labels, NOW, &written("a@b.example", "hello"));
        fake.asked();
        let mail = mailbox.mail(folder, &id).await?;
        assert_eq!(mail.is_some(), questions == 2, "{folder} {labels:?}");
        let asked = asked_about(&fake, &id);
        assert_eq!(asked, QUESTIONS[..questions], "{folder} {labels:?}");
    }
    Ok(())
}

/// A mail can leave its folder after the app asked for its labels, and before its text comes.
#[tokio::test]
async fn r10_4b_a_mail_that_leaves_its_folder_between_the_2_questions_is_not_read() -> Outcome {
    let fake = FakeGoogle::start().await?;
    fake.add_label("Label_7", "Jobs");
    let mut mailbox = mailbox(&fake)?;
    let here = ["Label_7", "INBOX"];
    let cases: [(&str, &[&str], bool); 6] = [
        ("Jobs", &["INBOX"], false),
        ("Jobs", &["Label_7", "TRASH"], false),
        ("Jobs", &["Label_7", "SPAM"], false),
        ("Jobs", &["Label_7"], true),
        (ALL, &["TRASH"], false),
        (ALL, &[], true),
    ];
    for (folder, labels, is_read) in cases {
        let id = fake.deliver(&here, NOW, &written("a@b.example", "hello"));
        fake.labels_after_the_next_answer(labels);
        fake.asked();
        let mail = mailbox.mail(folder, &id).await?;
        assert_eq!(mail.is_some(), is_read, "{folder} {labels:?}");
        assert_eq!(asked_about(&fake, &id), QUESTIONS, "{folder} {labels:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r10_4b_a_mail_whose_labels_gmail_does_not_tell_is_not_fetched() -> Outcome {
    let fake = FakeGoogle::start().await?;
    fake.add_label("Label_7", "Jobs");
    let mut mailbox = mailbox(&fake)?;
    mailbox.folders().await?;
    let id = fake.deliver(&["Label_7"], NOW, &written("a@b.example", "hello"));
    for (status, answer) in [
        (200, json!({ "labelIds": "Label_7" })),
        (200, json!("a page")),
        (401, refusal(401, "authError")),
        (403, refusal(403, "userRateLimitExceeded")),
        (404, refusal(404, "notFound")),
        (500, json!({})),
    ] {
        fake.break_with(Some((status, answer.clone())));
        for folder in ["Jobs", ALL] {
            fake.asked();
            let mail = mailbox.mail(folder, &id).await;
            assert!(!matches!(mail, Ok(Some(_))), "{folder} {status} {answer}");
            assert_eq!(asked_about(&fake, &id), QUESTIONS[..1], "{status} {answer}");
        }
    }
    fake.break_with(None);
    assert!(mailbox.mail("Jobs", &id).await?.is_some());
    Ok(())
}

#[tokio::test]
async fn r10_4b_a_mail_that_left_the_folder_before_the_check_is_not_listed() -> Outcome {
    let fake = FakeGoogle::start().await?;
    fake.add_label("Label_7", "Jobs");
    let mut mailbox = mailbox(&fake)?;
    let jobs = part(&mut mailbox, "Jobs", None).await?;
    let all = part(&mut mailbox, ALL, None).await?;
    let deliver = |subject: &str| {
        let raw = written("a@b.example", subject);
        fake.deliver(&["INBOX", "Label_7"], NOW, &raw)
    };
    deliver("stays");
    fake.unlabel(&deliver("unlabelled"), "Label_7");
    fake.label(&deliver("trashed"), "TRASH");
    let jobs = part(&mut mailbox, "Jobs", jobs.cursor.as_deref()).await?;
    assert_eq!(subjects(&jobs), ["stays"]);
    let all = part(&mut mailbox, ALL, all.cursor.as_deref()).await?;
    assert_eq!(subjects(&all), ["stays", "unlabelled"]);
    Ok(())
}

#[tokio::test]
async fn r10_5_a_mail_that_comes_back_from_spam_or_the_trash_is_listed_again() -> Outcome {
    let fake = FakeGoogle::start().await?;
    fake.add_label("Label_7", "Jobs");
    let mut mailbox = mailbox(&fake)?;
    for folder in [ALL, "Jobs"] {
        for place in ["SPAM", "TRASH"] {
            let subject = format!("{place} of {folder}");
            let raw = written("a@b.example", &subject);
            let id = fake.deliver(&["Label_7", place], NOW, &raw);
            let before = part(&mut mailbox, folder, None).await?;
            assert!(!subjects(&before).contains(&subject.as_str()));
            fake.unlabel(&id, place);
            fake.label(&id, "INBOX");
            let after = part(&mut mailbox, folder, before.cursor.as_deref()).await?;
            assert_eq!(subjects(&after), [subject]);
        }
    }
    Ok(())
}

#[tokio::test]
async fn r10_4b_a_label_holds_its_own_mail_and_what_the_candidate_puts_in_it() -> Outcome {
    let fake = FakeGoogle::start().await?;
    fake.add_label("Label_7", "Jobs/R&D-team");
    let other = fake.deliver(&["INBOX"], NOW - 9_000, &written("a@b.example", "other"));
    fake.deliver(
        &["Label_7"],
        NOW - 8_000,
        &written("a@b.example", "labelled"),
    );
    let mut mailbox = mailbox(&fake)?;
    let folders = mailbox.folders().await?;
    let folders: Vec<_> = folders
        .iter()
        .map(|one| (one.name.as_str(), one.holds))
        .collect();
    let expected = [
        (ALL, Holds::All),
        ("INBOX", Holds::Mail),
        ("SPAM", Holds::Junk),
        ("Jobs/R&D-team", Holds::Mail),
    ];
    assert_eq!(folders, expected);
    let read = part(&mut mailbox, "Jobs/R&D-team", None).await?;
    assert_eq!(subjects(&read), ["labelled"]);
    fake.label(&other, "Label_7");
    fake.deliver(&["INBOX"], NOW, &written("a@b.example", "elsewhere"));
    let read = part(&mut mailbox, "Jobs/R&D-team", read.cursor.as_deref()).await?;
    assert_eq!(subjects(&read), ["other"]);
    let gone = mailbox.newer("No such label", None, SINCE).await;
    assert!(matches!(gone, Err(Failure::Unreadable(_))));
    Ok(())
}

#[tokio::test]
async fn r10_5_a_full_mailbox_comes_in_parts_the_oldest_first_with_a_rest_between_them() -> Outcome
{
    let fake = FakeGoogle::start().await?;
    for at in 0..250 {
        let raw = written("a@b.example", &format!("mail-{at}"));
        fake.deliver(&["INBOX"], NOW - 1_000_000 + at * 1_000, &raw);
    }
    let mut mailbox = mailbox(&fake)?;
    let mut read = Vec::new();
    let mut from = None;
    loop {
        let part = part(&mut mailbox, ALL, from.as_deref()).await?;
        read.extend(subjects(&part).into_iter().map(str::to_owned));
        assert!(part.listed.len() <= 100);
        assert!(part.next.is_none() || (part.next == part.cursor && !part.rest.is_zero()));
        from = part.cursor;
        if part.next.is_none() {
            break;
        }
    }
    read.dedup();
    let every: Vec<_> = (0..250).map(|at| format!("mail-{at}")).collect();
    assert!(every.iter().all(|mail| read.contains(mail)), "{read:?}");

    for at in 250..401 {
        let raw = written("a@b.example", &format!("mail-{at}"));
        fake.deliver(&["INBOX"], NOW, &raw);
    }
    let first = part(&mut mailbox, ALL, from.as_deref()).await?;
    assert_eq!((first.listed.len(), &first.next), (100, &first.cursor));
    let second = part(&mut mailbox, ALL, first.next.as_deref()).await?;
    assert_eq!((second.listed.len(), &second.next), (51, &None));
    assert_eq!(subjects(&second)[50], "mail-400");
    Ok(())
}

#[tokio::test]
async fn r10_5_a_place_that_gmail_forgot_reads_the_last_30_days_again() -> Outcome {
    let fake = FakeGoogle::start().await?;
    fake.deliver(&["INBOX"], NOW - 1_000, &written("a@b.example", "first"));
    let mut mailbox = mailbox(&fake)?;
    let first = part(&mut mailbox, ALL, None).await?;
    fake.deliver(&["INBOX"], NOW, &written("a@b.example", "second"));
    fake.forget_history();
    let again = part(&mut mailbox, ALL, first.cursor.as_deref()).await?;
    assert_eq!(subjects(&again), ["first", "second"]);
    assert_ne!(again.cursor, first.cursor);
    Ok(())
}

#[tokio::test]
async fn r10_15_a_dead_token_a_busy_server_and_a_broken_answer_each_say_so() -> Outcome {
    let fake = FakeGoogle::start().await?;
    fake.deliver(&["INBOX"], NOW, &written("a@b.example", "secret"));
    let mut mailbox = mailbox(&fake)?;
    let busy = (403, refusal(403, "userRateLimitExceeded"));
    for (answer, expected) in [
        (busy, "out of reach"),
        ((429, refusal(429, "rateLimitExceeded")), "out of reach"),
        ((503, refusal(503, "backendError")), "out of reach"),
        (
            (403, refusal(403, "insufficientPermissions")),
            "refused the sign-in",
        ),
        (
            (403, refusal(403, "accessNotConfigured")),
            "accessNotConfigured: No.",
        ),
        ((200, json!({ "messages": "secret" })), "another form"),
        ((400, refusal(400, "invalidArgument")), "400"),
    ] {
        fake.break_with(Some(answer));
        let failure = mailbox.newer(ALL, Some("1000"), SINCE).await;
        let said = failure.err().ok_or("it read")?.to_string();
        assert!(
            said.contains(expected) && !said.contains("secret"),
            "{said}"
        );
    }
    fake.break_with(None);
    assert_eq!(mailbox.address().await?, ADDRESS);
    fake.sign_out();
    assert!(matches!(mailbox.address().await, Err(Failure::Refused)));
    Ok(())
}
