//! When a row of the sidebar settles, and what brings it back (R8.23).

use std::env;
use std::error::Error;
use std::process::Command;

use findsyoujobs_store::applications::{self, Stage};
use findsyoujobs_store::apply::{self, End, Status};
use findsyoujobs_store::jobs::{self, ManualJob};
use findsyoujobs_store::mail;
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{MIGRATIONS, add_functions};
use rusqlite::Connection;
use uuid::{NoContext, Timestamp, Uuid};

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const DAY: i64 = 24 * 60 * 60 * 1_000;
const WEEK: i64 = 7 * DAY;
const STARTED: i64 = 100 * DAY;
const MARKED: i64 = STARTED + DAY;
const LATER: i64 = STARTED + 2 * DAY;

fn application(db: &Connection, company: &str) -> Outcome<String> {
    let job = ManualJob {
        canonical_url: Some(format!("https://jobs.example/{company}")),
        content_hash: None,
        fingerprint: None,
        title: "Engineer".to_owned(),
        company: company.to_owned(),
        description: String::new(),
        search_text: String::new(),
        role_key: None,
    };
    let job = jobs::find_or_insert(db, &job, 1)?;
    let id = applications::start(db, &job, RequestedBy::User, STARTED)?;
    Ok(id.ok_or("no application")?)
}

fn database() -> Outcome<(Connection, String)> {
    let db = Connection::open_in_memory()?;
    add_functions(&db)?;
    db.execute_batch(&MIGRATIONS.concat())?;
    db.execute_batch("PRAGMA foreign_keys = ON")?;
    let id = application(&db, "Kelpie Pay")?;
    Ok((db, id))
}

fn is_settled(db: &Connection, id: &str, now: i64) -> Outcome<bool> {
    let (application, _) = applications::get(db, id)?.ok_or("no application")?;
    Ok(application.is_settled(now, false))
}

/// A mail about `id` that arrived at `received` and that the app read at `read`.
fn mail(db: &Connection, id: &str, received: i64, read: i64) -> Outcome {
    let seconds = u64::try_from(read / 1_000)?;
    let mail = Uuid::new_v7(Timestamp::from_unix(NoContext, seconds, 0)).to_string();
    db.execute(
        "INSERT INTO mails (id, folder, server_id, sender, sender_name, subject, received_at, kind, sorted_by)
        VALUES (?1, 'inbox', '1', 'hr@kelpie.example', 'HR', 'Hello', ?2, 'unknown', 'rule')",
        (&mail, received),
    )?;
    db.execute(
        "INSERT INTO mail_applications (mail_id, application_id, rule) VALUES (?1, ?2, 'domain')",
        (mail, id),
    )?;
    Ok(())
}

/// An operation for `id` in `state`, made at `at`, and ended at `ended`.
fn operation(db: &Connection, id: &str, state: &str, at: i64, ended: Option<i64>) -> Outcome {
    db.execute(
        "INSERT INTO operations (id, kind, state, requested_by, application_id, created_at, finished_at)
        VALUES ('an-operation', 'tailor', ?2, 'user', ?1, ?3, ?4)",
        (id, state, at, ended),
    )?;
    Ok(())
}

/// A person whom the app asked for a referral at `asked`, and who got the ask at `sent`.
fn ask(db: &Connection, id: &str, asked: i64, sent: Option<i64>) -> Outcome {
    db.execute(
        "INSERT INTO referrals (application_id, wanted_at) VALUES (?1, 1)",
        [id],
    )?;
    db.execute_batch(
        "INSERT INTO contacts (id, handle, name, headline, place, found_at)
        VALUES ('mira', 'mira', 'Mira K.', '', '', 1)",
    )?;
    let state = if sent.is_some() { "sent" } else { "queued" };
    db.execute(
        "INSERT INTO referral_asks
            (id, application_id, contact_id, kind, text, state, created_at, due_at, sent_at)
        VALUES ('an-ask', ?1, 'mira', 'message', 'Hi', ?2, ?3, ?3, ?4)",
        (id, state, asked, sent),
    )?;
    Ok(())
}

/// The mailbox, connected for the first time at `first` and signed in to again at `again`.
fn mailbox(db: &Connection, first: i64, again: i64) -> Outcome {
    let server = ("imap.example.com".to_owned(), 993);
    for at in [first, again] {
        mail::connect(
            db,
            mail::Provider::Imap,
            "asha@example.com",
            Some(&server),
            at,
        )?;
    }
    Ok(())
}

fn change(db: &Connection, id: &str, what: &str) -> Outcome {
    match what {
        "a stage" => {
            applications::change_stage(db, id, Stage::Applied, RequestedBy::User, LATER)?;
        }
        "a resume" => {
            db.execute(
                "INSERT INTO application_events (id, application_id, kind, made_by, created_at)
                VALUES ('an-event', ?1, 'resume_written', 'app', ?2)",
                (id, LATER),
            )?;
        }
        "new work" => operation(db, id, "queued", LATER, None)?,
        "a mail" => mail(db, id, LATER, LATER)?,
        "a mail that arrived before the mark" => mail(db, id, STARTED, LATER)?,
        "an ask" => ask(db, id, LATER, None)?,
        "a reply" => {
            ask(db, id, STARTED, Some(STARTED))?;
            db.execute(
                "INSERT INTO replies (id, contact_id, quote, answer, read_at)
                VALUES ('a-reply', 'mira', 'Yes, of course', 'yes', ?1)",
                [LATER],
            )?;
        }
        "the way back" => applications::set_settled(db, id, false, LATER)?,
        other => return Err(format!("no change is called {other}").into()),
    }
    Ok(())
}

#[test]
fn r8_23_a_row_settles_7_days_after_its_last_change_and_not_1_ms_earlier() -> Outcome {
    let (db, id) = database()?;
    assert!(!is_settled(&db, &id, STARTED)?);
    assert!(!is_settled(&db, &id, STARTED + WEEK - 1)?);
    assert!(is_settled(&db, &id, STARTED + WEEK)?);
    Ok(())
}

#[test]
fn r8_23_the_mark_settles_a_row_at_once_and_it_stays_so() -> Outcome {
    let (db, id) = database()?;
    applications::set_settled(&db, &id, true, STARTED)?;
    for now in [STARTED, STARTED + 1, STARTED + 10 * WEEK] {
        assert!(is_settled(&db, &id, now)?, "{now}");
    }
    Ok(())
}

#[test]
fn r8_23_each_later_change_brings_a_settled_row_back_for_7_days() -> Outcome {
    for what in [
        "a stage",
        "a resume",
        "new work",
        "a mail",
        "a mail that arrived before the mark",
        "an ask",
        "a reply",
        "the way back",
    ] {
        let (db, id) = database()?;
        applications::set_settled(&db, &id, true, MARKED)?;
        assert!(is_settled(&db, &id, MARKED)?, "{what}");
        change(&db, &id, what)?;
        assert!(!is_settled(&db, &id, LATER)?, "{what}");
        assert!(!is_settled(&db, &id, LATER + WEEK - 1)?, "{what}");
        let works = what == "new work";
        assert_eq!(is_settled(&db, &id, LATER + WEEK)?, !works, "{what}");
    }
    Ok(())
}

/// The mark stops the work on an application. What the work still did at that time is no news of it.
#[test]
fn r8_23_the_end_of_the_work_that_the_mark_stopped_brings_no_row_back() -> Outcome {
    for what in ["a form that went out", "a form that did not", "an ask"] {
        let (db, id) = database()?;
        operation(&db, &id, "running", STARTED, None)?;
        ask(&db, &id, STARTED, None)?;
        db.execute(
            "INSERT INTO apply_runs (id, application_id, operation_id, status, source_url, sends, started_at)
            VALUES ('a-run', ?1, 'an-operation', 'filling', 'https://jobs.example', 1, ?2)",
            (&id, STARTED),
        )?;
        applications::set_settled(&db, &id, true, MARKED)?;
        if what == "an ask" {
            let sent = "UPDATE referral_asks SET state = 'sent', sent_at = ?1";
            db.execute(sent, [LATER])?;
        } else {
            let status = match what {
                "a form that went out" => Status::Submitted,
                _ => Status::Unconfirmed,
            };
            let end = End {
                status,
                code: None,
                detail: String::new(),
                final_url: String::new(),
                evidence_from: None,
                evidence: String::new(),
            };
            apply::end(&db, "a-run", &end, LATER)?;
        }
        let ends = "UPDATE operations SET state = 'cancelled', finished_at = ?1";
        db.execute(ends, [LATER])?;
        let stage = applications::get(&db, &id)?.map(|(row, _)| row.stage);
        let is_out = what == "a form that went out";
        assert_eq!(stage == Some(Stage::Applied), is_out, "{what}: {stage:?}");
        for now in [LATER, LATER + 10 * WEEK] {
            assert!(is_settled(&db, &id, now)?, "{what}");
        }
        applications::set_settled(&db, &id, false, LATER + 1)?;
        assert!(!is_settled(&db, &id, LATER + 1)?, "{what}");
    }
    Ok(())
}

#[test]
fn r8_23_a_row_that_settled_by_itself_comes_back_by_hand() -> Outcome {
    let (db, id) = database()?;
    let now = STARTED + 3 * WEEK;
    assert!(is_settled(&db, &id, now)?);
    applications::set_settled(&db, &id, false, now)?;
    assert!(!is_settled(&db, &id, now + WEEK - 1)?);
    assert!(is_settled(&db, &id, now + WEEK)?);
    Ok(())
}

#[test]
fn r8_23_a_note_does_not_bring_a_settled_row_back() -> Outcome {
    let (db, id) = database()?;
    applications::set_settled(&db, &id, true, MARKED)?;
    applications::write_notes(&db, &id, "Call Rahul", RequestedBy::User, LATER)?;
    assert!(is_settled(&db, &id, LATER)?);
    Ok(())
}

#[test]
fn r8_23_work_on_its_way_holds_a_row_that_nobody_marked() -> Outcome {
    for state in ["queued", "running", "waiting"] {
        let (db, id) = database()?;
        operation(&db, &id, state, STARTED, None)?;
        assert!(!is_settled(&db, &id, STARTED + 10 * WEEK)?, "{state}");
        applications::set_settled(&db, &id, true, MARKED)?;
        assert!(is_settled(&db, &id, MARKED)?, "{state}");
    }
    Ok(())
}

#[test]
fn r8_23_a_mail_that_the_app_read_before_the_mark_does_not_bring_the_row_back() -> Outcome {
    let (db, id) = database()?;
    mail(&db, &id, STARTED, STARTED)?;
    applications::set_settled(&db, &id, true, MARKED)?;
    assert!(is_settled(&db, &id, MARKED)?);
    Ok(())
}

#[test]
fn r8_23_a_row_that_needs_the_candidate_settles_by_the_mark_alone() -> Outcome {
    let (db, id) = database()?;
    let settles = |now| {
        let (application, _) = applications::get(&db, &id)?.ok_or("no application")?;
        Ok::<_, Box<dyn Error>>(application.is_settled(now, true))
    };
    assert!(!settles(STARTED + 8 * DAY)?);
    applications::set_settled(&db, &id, true, MARKED)?;
    assert!(settles(MARKED)?);
    change(&db, &id, "a mail")?;
    assert!(!settles(LATER + 10 * WEEK)?);
    Ok(())
}

#[test]
fn r8_23_a_mail_from_over_7_days_before_the_first_connection_brings_no_row_back() -> Outcome {
    let first = LATER + 3 * WEEK;
    for (received, is_news) in [(first - WEEK - 1, false), (first - WEEK, true)] {
        let (db, id) = database()?;
        mailbox(&db, first, first + 4 * WEEK)?;
        applications::change_stage(&db, &id, Stage::Applied, RequestedBy::User, STARTED + 1)?;
        let new = mail::New {
            id: Uuid::new_v7(Timestamp::from_unix(
                NoContext,
                u64::try_from(first / 1_000)?,
                0,
            ))
            .to_string(),
            message_id: None,
            folder: "inbox".to_owned(),
            server_id: "1".to_owned(),
            sender: "hr@kelpie.example".to_owned(),
            sender_name: "HR".to_owned(),
            subject: "An interview".to_owned(),
            received_at: received,
            kind: mail::Kind::Interview,
            code: None,
            link: None,
            due_on: None,
            beside: vec![(id.clone(), mail::Rule::Domain)],
            is_sure: true,
        };
        mail::take(&db, &new, first)?;
        let (application, _) = applications::get(&db, &id)?.ok_or("no application")?;
        assert_eq!(application.stage, Stage::Interviewing);
        assert_eq!(application.mail_to_answer.is_some(), is_news, "{received}");
        assert_eq!(application.is_settled(first, false), !is_news, "{received}");
    }
    Ok(())
}

#[test]
fn r8_23_a_test_holds_its_row_until_its_last_day_ends_unless_the_employer_said_no() -> Outcome {
    let (db, id) = database()?;
    mail(&db, &id, STARTED, STARTED)?;
    db.execute_batch("UPDATE mails SET kind = 'assessment', due_on = '1970-05-01'")?;
    let may_1 = 120 * DAY;
    assert!(!is_settled(&db, &id, may_1 - DAY)?);
    assert!(is_settled(&db, &id, may_1 + 3 * DAY)?);
    applications::set_settled(&db, &id, true, MARKED)?;
    assert!(is_settled(&db, &id, MARKED)?);
    applications::change_stage(&db, &id, Stage::Rejected, RequestedBy::User, LATER)?;
    assert!(is_settled(&db, &id, LATER + WEEK)?);
    Ok(())
}

/// The end of May 1, 1970 in the time zone of this process, in milliseconds since 1970, UTC.
const MAY_1_ENDS: &str = "MAY_1_ENDS";

#[test]
fn r8_23_the_last_day_of_a_test_ends_at_midnight_where_the_candidate_is() -> Outcome {
    if let Ok(ends) = env::var(MAY_1_ENDS) {
        let ends: i64 = ends.parse()?;
        let (db, id) = database()?;
        mail(&db, &id, STARTED, STARTED)?;
        db.execute_batch("UPDATE mails SET kind = 'assessment', due_on = '1970-05-01'")?;
        assert!(!is_settled(&db, &id, ends - 1)?);
        assert!(is_settled(&db, &id, ends)?);
        return Ok(());
    }
    let midnight = 121 * DAY;
    for (zone, ends) in [
        ("IST-5:30", midnight - 11 * DAY / 48),
        ("EST5", midnight + 5 * DAY / 24),
    ] {
        let there = Command::new(env::current_exe()?)
            .args([
                "--exact",
                "r8_23_the_last_day_of_a_test_ends_at_midnight_where_the_candidate_is",
            ])
            .envs([("TZ", zone), (MAY_1_ENDS, &ends.to_string())])
            .output()?;
        let said = String::from_utf8_lossy(&there.stdout);
        assert!(there.status.success(), "{zone}: {said}");
        assert!(said.contains("1 passed"), "{zone}: {said}");
    }
    Ok(())
}

#[test]
fn r8_23_the_mark_settles_a_row_that_came_back_by_hand_also_when_the_clock_went_back() -> Outcome {
    let (db, id) = database()?;
    applications::set_settled(&db, &id, false, LATER)?;
    assert!(!is_settled(&db, &id, LATER)?);
    applications::set_settled(&db, &id, true, MARKED)?;
    assert!(is_settled(&db, &id, MARKED)?);
    Ok(())
}

#[test]
fn r8_23_a_reply_to_the_ask_of_another_application_brings_no_row_back() -> Outcome {
    let (db, id) = database()?;
    let other = application(&db, "Harbour")?;
    for one in [&id, &other] {
        applications::set_settled(&db, one, true, MARKED)?;
    }
    change(&db, &other, "a reply")?;
    assert!(is_settled(&db, &id, LATER)?);
    assert!(!is_settled(&db, &other, LATER)?);
    Ok(())
}

#[test]
fn r8_23_1_row_settles_alone() -> Outcome {
    let (db, id) = database()?;
    let other = application(&db, "Harbour")?;
    applications::set_settled(&db, &id, true, MARKED)?;
    assert!(!is_settled(&db, &other, MARKED)?);
    change(&db, &other, "a mail")?;
    assert!(is_settled(&db, &id, LATER)?);
    Ok(())
}

#[test]
fn r8_23_a_removed_application_takes_no_mark_and_starts_again_unsettled() -> Outcome {
    let (db, id) = database()?;
    applications::set_settled(&db, &id, true, MARKED)?;
    applications::remove(&db, &id, MARKED)?;
    applications::set_settled(&db, &id, true, LATER + DAY)?;
    let job: String = db.query_row("SELECT job_id FROM applications", [], |row| row.get(0))?;
    let again = applications::start(&db, &job, RequestedBy::User, LATER)?;
    assert_eq!(again, Some(id.clone()));
    assert!(!is_settled(&db, &id, LATER)?);
    Ok(())
}
