//! The mail that says what became of a form the app could not confirm, when that mail fits more than 1
//! application.

use std::error::Error;

use findsyoujobs_store::applications::{self, Stage};
use findsyoujobs_store::apply::{self, End, EvidenceFrom, Status};
use findsyoujobs_store::jobs::{self, ManualJob};
use findsyoujobs_store::mail::{self, Attached, Kind, New, Rule};
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{MIGRATIONS, add_functions};
use rusqlite::Connection;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const MINUTE: i64 = 60 * 1_000;
const PRESS: i64 = 100 * MINUTE;
const LATER: i64 = 900 * MINUTE;

fn database() -> Outcome<Connection> {
    let db = Connection::open_in_memory()?;
    add_functions(&db)?;
    db.execute_batch(&MIGRATIONS.concat())?;
    db.execute_batch("PRAGMA foreign_keys = ON")?;
    Ok(db)
}

/// An application for a job of 1 employer, which nobody sent yet.
fn queued(db: &Connection, title: &str) -> Outcome<String> {
    let url = format!("https://jobs.example/{title}");
    let job = ManualJob {
        canonical_url: Some(url.clone()),
        content_hash: None,
        fingerprint: None,
        title: title.to_owned(),
        company: "Kelpie Pay".to_owned(),
        description: String::new(),
        search_text: String::new(),
        role_key: None,
    };
    let job = jobs::find_or_insert(db, &job, 1)?;
    let id = applications::start(db, &job, RequestedBy::User, 1)?.ok_or("no application")?;
    db.execute(
        "INSERT INTO documents (id, application_id, operation_id, markdown, model,
            resume_markdown, resume_version, created_at)
        VALUES (?1, ?1, ?1, '# Asha', 'a-model', '# Asha', 1, 1)",
        [&id],
    )?;
    Ok(id)
}

/// An application whose form the app sent at `pressed_at`, with no word of the page on it.
fn pressed(db: &Connection, title: &str, pressed_at: i64) -> Outcome<String> {
    let id = queued(db, title)?;
    let run = press(db, &id, pressed_at)?;
    apply::end(db, &run, &end(Status::Unconfirmed), pressed_at + 1)?;
    Ok(id)
}

fn press(db: &Connection, id: &str, pressed_at: i64) -> Outcome<String> {
    let run = apply::start(db, id, "an-operation", id, "", true, pressed_at)?;
    let run = run.ok_or("an earlier run has clicked")?;
    assert!(apply::submitting(db, &run, pressed_at, true)?);
    Ok(run)
}

fn end(status: Status) -> End {
    End {
        status,
        code: None,
        detail: String::new(),
        final_url: String::new(),
        evidence_from: None,
        evidence: String::new(),
    }
}

/// A mail of the employer that names no job.
fn received(received_at: i64, beside: &[&String]) -> New {
    New {
        id: format!("mail-{received_at}"),
        message_id: None,
        folder: "INBOX".to_owned(),
        server_id: format!("1:{received_at}"),
        sender: "no-reply@kelpie.example".to_owned(),
        sender_name: "Kelpie Pay".to_owned(),
        subject: "We received your application".to_owned(),
        received_at,
        kind: Kind::Confirmation,
        code: None,
        link: None,
        due_on: None,
        beside: beside
            .iter()
            .map(|id| ((*id).clone(), Rule::Name))
            .collect(),
        is_sure: beside.len() == 1,
    }
}

fn take(db: &Connection, mail: &New) -> Outcome {
    assert!(mail::take(db, mail, LATER)?);
    Ok(())
}

/// How the last run of an application ended, and who said so.
fn told(db: &Connection, id: &str) -> Outcome<(Status, Option<EvidenceFrom>)> {
    let runs = apply::of_application(db, id)?;
    let run = runs.first().ok_or("no run")?;
    Ok((run.status, run.evidence_from))
}

const SENT: (Status, Option<EvidenceFrom>) = (Status::Submitted, Some(EvidenceFrom::Mail));
const OPEN: (Status, Option<EvidenceFrom>) = (Status::Unconfirmed, None);

/// The mails that the candidate has to tell apart for an application.
fn choices(db: &Connection, id: &str) -> Outcome<Vec<String>> {
    let mails = mail::choices(db, id)?;
    let (application, _) = applications::get(db, id)?.ok_or("no application")?;
    let has_choice = application.last_run.is_some_and(|run| run.has_choice);
    assert_eq!(
        has_choice,
        !mails.is_empty(),
        "the card says what the list says"
    );
    Ok(mails.into_iter().map(|mail| mail.id).collect())
}

#[test]
fn r10_19_1_receipt_for_2_sent_forms_is_a_choice_and_moves_neither() -> Outcome {
    let db = database()?;
    let backend = pressed(&db, "Backend Engineer", PRESS)?;
    let frontend = pressed(&db, "Frontend Engineer", PRESS + MINUTE)?;
    let receipt = received(PRESS + 2 * MINUTE, &[&backend, &frontend]);
    take(&db, &receipt)?;
    for id in [&backend, &frontend] {
        assert_eq!(told(&db, id)?, OPEN);
        assert_eq!(choices(&db, id)?, std::slice::from_ref(&receipt.id));
    }
    Ok(())
}

#[test]
fn r10_19_2_like_receipts_settle_2_forms_and_ask_nothing() -> Outcome {
    let db = database()?;
    let backend = pressed(&db, "Backend Engineer", PRESS)?;
    let frontend = pressed(&db, "Frontend Engineer", PRESS + MINUTE)?;
    let first = received(PRESS + 2 * MINUTE, &[&backend, &frontend]);
    let second = received(PRESS + 3 * MINUTE, &[&backend, &frontend]);
    take(&db, &second)?;
    take(&db, &first)?;
    for (id, mail) in [(&backend, &first), (&frontend, &second)] {
        assert_eq!(told(&db, id)?, SENT);
        assert_eq!(mail::of(&db, id)?.len(), 1);
        assert_eq!(mail::of(&db, id)?[0].id, mail.id);
        assert!(choices(&db, id)?.is_empty());
        let (application, _) = applications::get(&db, id)?.ok_or("no application")?;
        assert_eq!(application.stage, Stage::Applied);
        assert_eq!(application.applied_at, Some(mail.received_at));
    }
    Ok(())
}

#[test]
fn r10_19_2_unlike_receipts_can_be_of_1_form_so_they_stay_a_choice() -> Outcome {
    for change in [
        |mail: &mut New| mail.subject = "Thanks from our team".to_owned(),
        |mail: &mut New| mail.sender = "jobs@ats.example".to_owned(),
        |mail: &mut New| mail.kind = Kind::Interview,
    ] {
        let db = database()?;
        let backend = pressed(&db, "Backend Engineer", PRESS)?;
        let frontend = pressed(&db, "Frontend Engineer", PRESS + MINUTE)?;
        let mut other = received(PRESS + 3 * MINUTE, &[&backend, &frontend]);
        change(&mut other);
        take(&db, &received(PRESS + 2 * MINUTE, &[&backend, &frontend]))?;
        take(&db, &other)?;
        for id in [&backend, &frontend] {
            assert_eq!(told(&db, id)?, OPEN);
            assert_eq!(choices(&db, id)?.len(), 2);
        }
    }
    Ok(())
}

#[test]
fn r10_19_the_order_of_the_presses_tells_2_forms_apart() -> Outcome {
    let db = database()?;
    let backend = pressed(&db, "Backend Engineer", PRESS)?;
    let frontend = queued(&db, "Frontend Engineer")?;
    let first = received(PRESS + MINUTE, &[&backend, &frontend]);
    take(&db, &first)?;
    assert_eq!(told(&db, &backend)?, SENT);
    assert!(mail::of(&db, &frontend)?.is_empty());

    let run = press(&db, &frontend, PRESS + 30 * MINUTE)?;
    take(&db, &received(PRESS + 31 * MINUTE, &[&backend, &frontend]))?;
    apply::end(&db, &run, &end(Status::Unconfirmed), LATER)?;
    assert_eq!(told(&db, &frontend)?, SENT);
    Ok(())
}

#[test]
fn r10_19_a_mail_may_be_dated_5_minutes_before_the_press_and_no_more() -> Outcome {
    for (before, expected) in [(5 * MINUTE, SENT), (5 * MINUTE + 1, OPEN)] {
        let db = database()?;
        let only = pressed(&db, "Backend Engineer", PRESS)?;
        take(&db, &received(PRESS - before, &[&only]))?;
        assert_eq!(told(&db, &only)?, expected, "{before}");

        let db = database()?;
        let backend = pressed(&db, "Backend Engineer", PRESS)?;
        let frontend = pressed(&db, "Frontend Engineer", PRESS - 20 * MINUTE)?;
        take(&db, &received(PRESS - before, &[&backend, &frontend]))?;
        let is_choice = expected == SENT;
        assert_eq!(
            choices(&db, &backend)?.len(),
            usize::from(is_choice),
            "{before}"
        );
        assert_eq!(told(&db, &frontend)?, if is_choice { OPEN } else { SENT });
    }
    Ok(())
}

#[test]
fn r10_19_a_form_that_proved_it_did_not_go_out_gets_no_receipt() -> Outcome {
    let db = database()?;
    let backend = pressed(&db, "Backend Engineer", PRESS)?;
    let frontend = queued(&db, "Frontend Engineer")?;
    let run = press(&db, &frontend, PRESS)?;
    apply::end(&db, &run, &end(Status::NotSubmitted), PRESS + 1)?;
    take(&db, &received(PRESS + MINUTE, &[&backend, &frontend]))?;
    assert_eq!(told(&db, &backend)?, SENT);
    Ok(())
}

#[test]
fn r10_19_an_application_the_candidate_sent_by_hand_can_have_the_mail() -> Outcome {
    let db = database()?;
    let backend = pressed(&db, "Backend Engineer", PRESS)?;
    let by_hand = queued(&db, "Frontend Engineer")?;
    applications::change_stage(&db, &by_hand, Stage::Applied, RequestedBy::User, LATER)?;
    take(&db, &received(PRESS + MINUTE, &[&backend, &by_hand]))?;
    assert_eq!(told(&db, &backend)?, OPEN);
    assert_eq!(choices(&db, &backend)?.len(), 1);
    Ok(())
}

#[test]
fn r10_19_the_candidate_picks_the_mail_or_says_that_none_fits() -> Outcome {
    let db = database()?;
    let backend = pressed(&db, "Backend Engineer", PRESS)?;
    let frontend = pressed(&db, "Frontend Engineer", PRESS + MINUTE)?;
    let receipt = received(PRESS + 2 * MINUTE, &[&backend, &frontend]);
    take(&db, &receipt)?;
    assert_eq!(
        mail::attach(&db, &receipt.id, &backend, LATER)?,
        Attached::Done
    );
    assert_eq!(told(&db, &backend)?, SENT);
    assert_eq!(told(&db, &frontend)?, OPEN);
    assert!(choices(&db, &frontend)?.is_empty());

    take(&db, &received(PRESS + 4 * MINUTE, &[&backend, &frontend]))?;
    assert_eq!(
        told(&db, &frontend)?,
        SENT,
        "the other form has its own receipt"
    );
    Ok(())
}

#[test]
fn r10_19_none_of_these_gives_the_mail_to_the_other_form_and_never_asks_again() -> Outcome {
    let db = database()?;
    let backend = pressed(&db, "Backend Engineer", PRESS)?;
    let frontend = pressed(&db, "Frontend Engineer", PRESS + MINUTE)?;
    let receipt = received(PRESS + 2 * MINUTE, &[&backend, &frontend]);
    take(&db, &receipt)?;
    let ids = [receipt.id.clone()];
    assert_eq!(mail::detach(&db, &ids, &backend, LATER)?, Attached::Done);
    assert_eq!(told(&db, &backend)?, OPEN);
    assert_eq!(told(&db, &frontend)?, SENT);
    assert!(!mail::take(&db, &receipt, LATER)?, "the app reads it again");
    assert!(choices(&db, &backend)?.is_empty());
    assert!(mail::of(&db, &backend)?.is_empty());
    let missing = ["none".to_owned()];
    assert_eq!(
        mail::detach(&db, &missing, &backend, LATER)?,
        Attached::NoMail
    );
    assert_eq!(
        mail::detach(&db, &ids, "none", LATER)?,
        Attached::NoApplication
    );
    assert_eq!(mail::detach(&db, &ids, &frontend, LATER)?, Attached::Moved);
    assert_eq!(mail::of(&db, &frontend)?.len(), 1);
    Ok(())
}

#[test]
fn r10_19_none_of_these_for_1_of_3_forms_leaves_the_choice_to_the_other_2() -> Outcome {
    let db = database()?;
    let forms = ["Backend Engineer", "Frontend Engineer", "Data Engineer"];
    let forms = forms.map(|title| pressed(&db, title, PRESS));
    let [backend, frontend, data] = forms;
    let (backend, frontend, data) = (backend?, frontend?, data?);
    let receipt = received(PRESS + MINUTE, &[&backend, &frontend, &data]);
    take(&db, &receipt)?;
    mail::detach(&db, &[receipt.id], &backend, LATER)?;
    assert!(choices(&db, &backend)?.is_empty());
    for id in [&frontend, &data] {
        assert_eq!(choices(&db, id)?.len(), 1);
        assert_eq!(told(&db, id)?, OPEN);
    }
    Ok(())
}

#[test]
fn r10_19_a_rejection_that_names_no_job_is_a_choice_and_moves_the_one_it_is_about() -> Outcome {
    let db = database()?;
    let backend = pressed(&db, "Backend Engineer", PRESS)?;
    let frontend = pressed(&db, "Frontend Engineer", PRESS + MINUTE)?;
    let mut rejection = received(PRESS + 9 * MINUTE, &[&backend, &frontend]);
    rejection.kind = Kind::Rejection;
    take(&db, &rejection)?;
    assert_eq!(choices(&db, &backend)?.len(), 1);
    mail::attach(&db, &rejection.id, &backend, LATER)?;
    let (application, _) = applications::get(&db, &backend)?.ok_or("no application")?;
    assert_eq!(application.stage, Stage::Rejected);
    assert_eq!(
        told(&db, &backend)?,
        SENT,
        "a rejection shows that the form arrived"
    );
    assert_eq!(told(&db, &frontend)?, OPEN);
    Ok(())
}

#[test]
fn r10_19_a_mail_that_a_model_sorts_later_is_told_apart_then() -> Outcome {
    let db = database()?;
    let backend = pressed(&db, "Backend Engineer", PRESS)?;
    let frontend = queued(&db, "Frontend Engineer")?;
    let mut unsorted = received(PRESS + MINUTE, &[&backend, &frontend]);
    unsorted.kind = Kind::Unknown;
    take(&db, &unsorted)?;
    assert!(
        choices(&db, &backend)?.is_empty(),
        "nobody knows what it says"
    );
    mail::resort(&db, &unsorted.id, Kind::Confirmation, None, LATER)?;
    assert_eq!(told(&db, &backend)?, SENT);
    Ok(())
}

#[test]
fn r10_19_the_word_of_the_candidate_ends_the_choice() -> Outcome {
    let db = database()?;
    let backend = pressed(&db, "Backend Engineer", PRESS)?;
    let frontend = pressed(&db, "Frontend Engineer", PRESS + MINUTE)?;
    take(&db, &received(PRESS + 2 * MINUTE, &[&backend, &frontend]))?;
    let run = apply::of_application(&db, &backend)?[0].id.clone();
    assert!(apply::tell(&db, &run, false, LATER)?);
    assert_eq!(
        told(&db, &backend)?,
        (Status::NotSubmitted, Some(EvidenceFrom::User))
    );
    assert!(choices(&db, &backend)?.is_empty());
    assert_eq!(
        told(&db, &frontend)?,
        SENT,
        "only 1 form is left that it can be of"
    );
    Ok(())
}

#[test]
fn r10_19_a_form_that_the_candidate_removed_can_still_have_the_mail() -> Outcome {
    let db = database()?;
    let backend = pressed(&db, "Backend Engineer", PRESS)?;
    let removed = pressed(&db, "Frontend Engineer", PRESS + MINUTE)?;
    let receipt = received(PRESS + 2 * MINUTE, &[&backend, &removed]);
    applications::remove(&db, &removed, LATER)?;
    take(&db, &receipt)?;
    assert_eq!(told(&db, &backend)?, OPEN);
    assert_eq!(choices(&db, &backend)?, [receipt.id]);
    Ok(())
}

#[test]
fn r10_19_a_form_that_proves_later_that_it_did_not_go_out_leaves_the_mail_to_the_other() -> Outcome
{
    let db = database()?;
    let backend = pressed(&db, "Backend Engineer", PRESS)?;
    let frontend = queued(&db, "Frontend Engineer")?;
    let run = press(&db, &frontend, PRESS)?;
    take(&db, &received(PRESS + MINUTE, &[&backend, &frontend]))?;
    assert_eq!(told(&db, &backend)?, OPEN);
    apply::end(&db, &run, &end(Status::NotSubmitted), PRESS + 2 * MINUTE)?;
    assert_eq!(told(&db, &backend)?, SENT);
    Ok(())
}

#[test]
fn r10_19_2_interview_mails_can_be_of_1_form() -> Outcome {
    let db = database()?;
    let backend = pressed(&db, "Backend Engineer", PRESS)?;
    let frontend = pressed(&db, "Frontend Engineer", PRESS)?;
    for minute in [1, 2] {
        let mut mail = received(PRESS + minute * MINUTE, &[&backend, &frontend]);
        mail.kind = Kind::Interview;
        take(&db, &mail)?;
    }
    assert_eq!(choices(&db, &backend)?.len(), 2);
    assert_eq!(told(&db, &backend)?, OPEN);
    Ok(())
}

#[test]
fn r10_19_a_second_mail_in_other_words_does_not_go_to_the_other_form() -> Outcome {
    let db = database()?;
    let backend = pressed(&db, "Backend Engineer", PRESS)?;
    let frontend = pressed(&db, "Frontend Engineer", PRESS)?;
    let mut named = received(PRESS + MINUTE, &[&backend]);
    named.subject = "Your application for Backend Engineer".to_owned();
    take(&db, &named)?;
    assert_eq!(told(&db, &backend)?, SENT);
    take(&db, &received(PRESS + 2 * MINUTE, &[&backend, &frontend]))?;
    assert_eq!(
        told(&db, &frontend)?,
        OPEN,
        "it can be the second mail for the first form"
    );
    assert_eq!(choices(&db, &frontend)?.len(), 1);
    Ok(())
}

#[test]
fn r10_19_each_choice_of_the_candidate_can_tell_the_other_mails_apart() -> Outcome {
    for picks in [true, false] {
        let db = database()?;
        let backend = pressed(&db, "Backend Engineer", PRESS)?;
        let frontend = pressed(&db, "Frontend Engineer", PRESS + MINUTE)?;
        let data = pressed(&db, "Data Engineer", PRESS + 20 * MINUTE)?;
        let all = [&backend, &frontend, &data];
        let first = received(PRESS + 2 * MINUTE, &all);
        let later = [21, 22].map(|minute| received(PRESS + minute * MINUTE, &all));
        if picks {
            take(&db, &first)?;
        }
        for mail in &later {
            take(&db, mail)?;
        }
        assert_eq!(told(&db, &data)?, OPEN);
        if picks {
            mail::attach(&db, &first.id, &backend, LATER)?;
        } else {
            let ids = later.map(|mail| mail.id);
            mail::detach(&db, &ids, &backend, LATER)?;
        }
        for id in [&frontend, &data] {
            assert_eq!(told(&db, id)?, SENT, "{picks}");
        }
    }
    Ok(())
}
