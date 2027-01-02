//! The reader of a mailbox at Microsoft against a server that answers as Microsoft Graph does.

#[allow(dead_code, reason = "each test program uses its own part of it")]
mod web;

use std::error::Error;

use findsyoujobs_mail::graph::Mailbox;
use findsyoujobs_mail::mailbox::{Failure, Holds, Part};
use findsyoujobs_mail::trust::Trust;
use web::microsoft::{ADDRESS, FakeMicrosoft, refusal};

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const NOW: i64 = 1_797_336_000_000;
const SINCE: i64 = NOW - 30 * 24 * 60 * 60 * 1_000;

fn written(from: &str, subject: &str) -> Vec<u8> {
    format!("From: {from}\r\nTo: {ADDRESS}\r\nSubject: {subject}\r\nMessage-ID: <{subject}@mail.example>\r\n\r\nHi {subject}\r\n").into_bytes()
}

fn mailbox(fake: &FakeMicrosoft) -> Outcome<Mailbox> {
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
async fn r10_5_the_first_read_of_an_outlook_folder_takes_30_days_and_the_next_one_what_came_since()
-> Outcome {
    let fake = FakeMicrosoft::start().await?;
    let inbox = fake.id_of("Inbox");
    let old = written("old@b.example", "old");
    fake.deliver(&inbox, SINCE - 60_000, &old);
    fake.deliver(
        &inbox,
        NOW - 2_000,
        &written("Tide <No-Reply@tide.example>", "first"),
    );
    fake.deliver(&inbox, NOW - 1_000, &written("a@b.example", "next"));
    let elsewhere = written("a@b.example", "elsewhere");
    fake.deliver(&fake.id_of("Junk Email"), NOW, &elsewhere);
    let mut mailbox = mailbox(&fake)?;
    let first = part(&mut mailbox, "Inbox", None).await?;
    assert_eq!(subjects(&first), ["first", "next"]);
    let listed = &first.listed[0];
    assert_eq!(listed.received_at, NOW - 2_000);
    assert_eq!(listed.headers.sender, "no-reply@tide.example");
    assert_eq!(listed.headers.sender_name, "Tide");
    let message_id = listed.headers.message_id.as_deref();
    assert_eq!(message_id, Some("first@mail.example"));
    assert_eq!(first.next, None);

    let none = part(&mut mailbox, "Inbox", first.cursor.as_deref()).await?;
    assert_eq!(subjects(&none), [""; 0]);
    fake.deliver(&inbox, NOW, &written("a@b.example", "second"));
    let second = part(&mut mailbox, "Inbox", none.cursor.as_deref()).await?;
    assert_eq!(subjects(&second), ["second"]);
    Ok(())
}

#[tokio::test]
async fn r10_1_the_app_asks_microsoft_only_to_read_and_opens_no_text_before_it_wants_it() -> Outcome
{
    let fake = FakeMicrosoft::start().await?;
    let id = fake.deliver(&fake.id_of("Inbox"), NOW, &written("a@b.example", "hello"));
    let mut mailbox = mailbox(&fake)?;
    mailbox.has_inbox().await?;
    let read = part(&mut mailbox, "Inbox", None).await?;
    let again = part(&mut mailbox, "Inbox", read.cursor.as_deref()).await?;
    let asked = fake.asked();
    assert!(
        asked.iter().all(|asked| asked.starts_with("GET ")),
        "{asked:?}"
    );
    let text = ["$value", "body", "$expand", "uniqueBody"];
    let wants_text = |asked: &&String| text.iter().any(|name| asked.contains(name));
    assert_eq!(asked.iter().find(wants_text), None);
    let selects = |asked: &String| !asked.contains("/messages") || asked.contains("$select=");
    assert!(asked.iter().all(selects), "{asked:?}");
    let mail = mailbox.mail("Inbox", &read.listed[0].id).await?;
    let mail = mail.ok_or("no mail")?;
    assert_eq!(
        (mail.text.trim(), mail.headers.subject.as_str()),
        ("Hi hello", "hello")
    );
    fake.delete(&id);
    assert_eq!(mailbox.mail("Inbox", &id).await?, None);
    let after = part(&mut mailbox, "Inbox", again.cursor.as_deref()).await?;
    assert_eq!(subjects(&after), [""; 0]);
    Ok(())
}

#[tokio::test]
async fn r10_4b_the_folders_have_the_names_of_outlook_with_those_above_them() -> Outcome {
    let fake = FakeMicrosoft::start().await?;
    let inbox = fake.id_of("Inbox");
    let jobs = fake.add_folder(Some(&inbox), "Jobs");
    fake.add_folder(Some(&jobs), "R&D/2026");
    fake.add_folder(Some(&fake.id_of("Deleted Items")), "Thrown away");
    fake.add_search("Unread");
    let many: Vec<_> = (0..130).map(|at| format!("Many {at:03}")).collect();
    for name in &many {
        fake.add_folder(None, name);
    }
    let folders = mailbox(&fake)?.folders().await?;
    let of = |holds: Holds| -> Vec<_> {
        let folders = folders.iter().filter(|folder| folder.holds == holds);
        folders.map(|folder| folder.name.as_str()).collect()
    };
    let mut mail = vec!["Inbox", "Inbox/Jobs", "Inbox/Jobs/R&D\u{2215}2026"];
    mail.extend(many.iter().map(String::as_str));
    assert_eq!(of(Holds::Mail), mail);
    assert_eq!(of(Holds::Junk), ["Junk Email"]);
    let own = ["Deleted Items", "Drafts", "Outbox", "Sent Items"];
    assert_eq!(of(Holds::Own), own);
    Ok(())
}

/// Microsoft finds a mail by its id wherever it is, so the app asks for the folder first. The answer to that
/// question names no subject and holds no text.
#[tokio::test]
async fn r10_4b_a_mail_at_microsoft_is_fetched_only_while_its_folder_holds_it() -> Outcome {
    let fake = FakeMicrosoft::start().await?;
    let inbox = fake.id_of("Inbox");
    let jobs = fake.add_folder(Some(&inbox), "Jobs");
    let below = fake.add_folder(Some(&jobs), "Old");
    let mut mailbox = mailbox(&fake)?;
    for (folder, place, questions) in [
        ("Inbox/Jobs", &jobs, 2),
        ("Inbox/Jobs", &inbox, 1),
        ("Inbox/Jobs", &below, 1),
        ("Inbox/Jobs", &fake.id_of("Deleted Items"), 1),
        ("Inbox", &jobs, 1),
        ("Junk Email", &fake.id_of("Junk Email"), 2),
        ("No such folder", &inbox, 0),
    ] {
        let id = fake.deliver(place, NOW, &written("a@b.example", "hello"));
        fake.asked();
        let mail = mailbox.mail(folder, &id).await?;
        assert_eq!(mail.is_some(), questions == 2, "{folder} {place}");
        let asked = fake.asked();
        let asked = asked.iter().filter_map(|it| it.split_once("/messages/"));
        let asked: Vec<_> = asked.map(|(_, rest)| rest.to_owned()).collect();
        let expected = [
            format!("{id}?$select=parentFolderId"),
            format!("{id}/$value"),
        ];
        assert_eq!(asked, expected[..questions], "{folder} {place}");
    }
    Ok(())
}

#[tokio::test]
async fn r10_5_a_mail_that_was_read_moved_or_deleted_is_not_listed_as_new() -> Outcome {
    let fake = FakeMicrosoft::start().await?;
    let inbox = fake.id_of("Inbox");
    let jobs = fake.add_folder(Some(&inbox), "Jobs");
    let deliver = |subject| fake.deliver(&inbox, NOW, &written("a@b.example", subject));
    let (opened, moved, deleted) = (deliver("opened"), deliver("moved"), deliver("deleted"));
    let mut mailbox = mailbox(&fake)?;
    let first = part(&mut mailbox, "Inbox", None).await?;
    assert_eq!(first.listed.len(), 3);
    let below = part(&mut mailbox, "Inbox/Jobs", None).await?;
    fake.read(&opened);
    let moved_to = fake.move_to(&moved, &jobs)?;
    fake.delete(&deleted);
    let next = part(&mut mailbox, "Inbox", first.cursor.as_deref()).await?;
    assert_eq!(subjects(&next), [""; 0]);
    let below = part(&mut mailbox, "Inbox/Jobs", below.cursor.as_deref()).await?;
    assert_eq!(subjects(&below), ["moved"]);
    assert_eq!(below.listed[0].id, moved_to);
    assert_eq!(mailbox.mail("Inbox", &moved).await?, None);
    Ok(())
}

#[tokio::test]
async fn r10_5_a_full_outlook_folder_comes_in_parts_and_each_goes_on_where_the_last_one_ended()
-> Outcome {
    let fake = FakeMicrosoft::start().await?;
    let inbox = fake.id_of("Inbox");
    for at in 0..250 {
        let raw = written("a@b.example", &format!("mail-{at}"));
        fake.deliver(&inbox, NOW - 1_000_000 + at * 1_000, &raw);
    }
    let mut sizes = Vec::new();
    let mut read = Vec::new();
    let mut from = None;
    loop {
        let part = part(&mut mailbox(&fake)?, "Inbox", from.as_deref()).await?;
        assert!(part.listed.is_sorted_by_key(|mail| mail.received_at));
        read.extend(subjects(&part).into_iter().map(str::to_owned));
        sizes.push(part.listed.len());
        assert!(part.next.is_none() || part.next == part.cursor);
        from = part.cursor;
        if part.next.is_none() {
            break;
        }
    }
    assert_eq!(sizes, [100, 100, 50]);
    read.sort();
    let mut every: Vec<_> = (0..250).map(|at| format!("mail-{at}")).collect();
    every.sort();
    assert_eq!(read, every);
    fake.deliver(&inbox, NOW, &written("a@b.example", "last"));
    let last = part(&mut mailbox(&fake)?, "Inbox", from.as_deref()).await?;
    assert_eq!(subjects(&last), ["last"]);
    Ok(())
}

#[tokio::test]
async fn r10_5_a_place_that_microsoft_forgot_reads_the_last_30_days_again() -> Outcome {
    for status in [410, 400, 404] {
        let fake = FakeMicrosoft::start().await?;
        let inbox = fake.id_of("Inbox");
        fake.deliver(&inbox, NOW - 1_000, &written("a@b.example", "first"));
        let mut mailbox = mailbox(&fake)?;
        let first = part(&mut mailbox, "Inbox", None).await?;
        fake.deliver(&inbox, NOW, &written("a@b.example", "second"));
        fake.forget_places(status);
        let again = part(&mut mailbox, "Inbox", first.cursor.as_deref()).await?;
        assert_eq!(subjects(&again), ["first", "second"], "{status}");
        let none = part(&mut mailbox, "Inbox", again.cursor.as_deref()).await?;
        assert_eq!(subjects(&none), [""; 0], "{status}");
    }
    Ok(())
}

/// The name of a folder can go to another one. The app then reads that one from the start.
#[tokio::test]
async fn r10_4b_a_folder_that_took_the_name_of_another_is_read_from_its_start() -> Outcome {
    let fake = FakeMicrosoft::start().await?;
    let first = fake.add_folder(None, "Jobs");
    fake.deliver(&first, NOW - 2_000, &written("a@b.example", "first"));
    let read = part(&mut mailbox(&fake)?, "Jobs", None).await?;
    assert_eq!(subjects(&read), ["first"]);
    fake.rename(&first, "Old jobs");
    let second = fake.add_folder(None, "Jobs");
    fake.deliver(&first, NOW, &written("a@b.example", "not picked"));
    fake.deliver(&second, NOW - 1_000, &written("a@b.example", "second"));
    let read = part(&mut mailbox(&fake)?, "Jobs", read.cursor.as_deref()).await?;
    assert_eq!(subjects(&read), ["second"]);
    Ok(())
}

#[tokio::test]
async fn the_token_goes_to_no_other_server_than_the_one_of_the_mail() -> Outcome {
    let fake = FakeMicrosoft::start().await?;
    for _ in 0..101 {
        let hello = written("a@b.example", "hello");
        fake.deliver(&fake.id_of("Inbox"), NOW, &hello);
    }
    fake.sends_elsewhere("https://other.example/v1.0/me/messages/delta");
    let mut mailbox = mailbox(&fake)?;
    let first = part(&mut mailbox, "Inbox", None).await?;
    let next = mailbox.newer("Inbox", first.next.as_deref(), SINCE).await;
    let said = next.err().ok_or("it read")?.to_string();
    assert!(said.contains("another server"), "{said}");
    Ok(())
}

#[tokio::test]
async fn r10_4_an_account_without_a_mailbox_at_microsoft_says_so() -> Outcome {
    let fake = FakeMicrosoft::start().await?;
    let mailbox = mailbox(&fake)?;
    mailbox.has_inbox().await?;
    fake.break_with(Some((503, refusal("serviceNotAvailable"))));
    let busy = mailbox.has_inbox().await;
    assert!(matches!(busy, Err(Failure::Unreachable(_))));
    fake.break_with(Some((401, refusal("UnknownError"))));
    assert!(matches!(mailbox.has_inbox().await, Err(Failure::NoInbox)));
    fake.break_with(None);
    fake.has_no_mailbox();
    assert!(matches!(mailbox.has_inbox().await, Err(Failure::NoInbox)));
    Ok(())
}

#[tokio::test]
async fn r10_15_a_dead_token_a_busy_microsoft_and_a_broken_answer_each_say_so() -> Outcome {
    let fake = FakeMicrosoft::start().await?;
    let secret = written("a@b.example", "secret");
    fake.deliver(&fake.id_of("Inbox"), NOW, &secret);
    let mut mailbox = mailbox(&fake)?;
    let read = part(&mut mailbox, "Inbox", None).await?;
    let mail = |folder: serde_json::Value, at: &str| {
        let mail = serde_json::json!({
            "id": "1", "parentFolderId": folder, "receivedDateTime": at, "subject": "secret",
        });
        serde_json::json!({ "value": [mail], "@odata.deltaLink": "https://localhost/" })
    };
    let inbox = fake.id_of("Inbox");
    for (answer, expected) in [
        ((429, refusal("ApplicationThrottled")), "out of reach"),
        ((503, refusal("serviceNotAvailable")), "out of reach"),
        ((403, refusal("ErrorAccessDenied")), "No."),
        ((400, refusal("ErrorInvalidRequest")), "400"),
        (
            (200, serde_json::json!({ "value": "secret" })),
            "another form",
        ),
        (
            (200, serde_json::json!({ "value": [] })),
            "no place for the next question",
        ),
        (
            (200, mail("other".into(), "2026-12-15T10:00:00Z")),
            "another folder",
        ),
        ((200, mail(inbox.into(), "secret")), "no such date"),
    ] {
        fake.break_with(Some(answer));
        let failure = mailbox.newer("Inbox", read.cursor.as_deref(), SINCE).await;
        let said = failure.err().ok_or("it read")?.to_string();
        assert!(
            said.contains(expected) && !said.contains("secret"),
            "{said}"
        );
    }
    fake.break_with(None);
    fake.sign_out();
    let ended = mailbox.newer("Inbox", None, SINCE).await;
    assert!(matches!(ended, Err(Failure::Refused)));
    Ok(())
}
