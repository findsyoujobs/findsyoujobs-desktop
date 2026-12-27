use std::error::Error;

use findsyoujobs_store::applicant;
use findsyoujobs_store::applications::{self, Stage};
use findsyoujobs_store::apply::{self, End, EvidenceFrom, Refused, Status};
use findsyoujobs_store::jobs::{self, ManualJob};
use findsyoujobs_store::mail::{self, Kind, New, Rule};
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{MIGRATIONS, StoreError, add_functions};
use rusqlite::Connection;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const FORM: &str = "https://jobs.example/form";

fn database() -> Outcome<(Connection, String)> {
    let db = Connection::open_in_memory()?;
    add_functions(&db)?;
    db.execute_batch(&MIGRATIONS.concat())?;
    db.execute_batch("PRAGMA foreign_keys = ON")?;
    let job = ManualJob {
        canonical_url: Some(FORM.to_owned()),
        content_hash: None,
        fingerprint: None,
        title: "Engineer".to_owned(),
        company: "Kelpie Pay".to_owned(),
        description: String::new(),
        search_text: String::new(),
        role_key: None,
    };
    let job = jobs::find_or_insert(&db, &job, 1)?;
    let application =
        applications::start(&db, &job, RequestedBy::User, 1)?.ok_or("no application")?;
    Ok((db, application))
}

fn start(db: &Connection, application: &str, now: i64) -> Result<String, StoreError> {
    db.execute(
        "INSERT OR IGNORE INTO documents (id, application_id, operation_id, markdown, model,
            resume_markdown, resume_version, created_at)
        VALUES ('paper', ?1, 'tailored', '# Asha', 'a-model', '# Asha', 1, 1)",
        [application],
    )?;
    apply::start(db, application, "an-operation", "paper", FORM, now)
}

fn ended(status: Status) -> End {
    End {
        status,
        code: None,
        detail: String::new(),
        final_url: FORM.to_owned(),
        evidence_from: Some(EvidenceFrom::Page),
        evidence: "Thank you for applying".to_owned(),
    }
}

fn stage(db: &Connection, application: &str) -> Outcome<Stage> {
    let (application, _) = applications::get(db, application)?.ok_or("no application")?;
    Ok(application.stage)
}

#[test]
fn an_application_that_went_out_or_may_have_takes_no_second_submit() -> Outcome {
    for status in [
        Status::Submitted,
        Status::AlreadyApplied,
        Status::Unconfirmed,
    ] {
        let (db, application) = database()?;
        let first = start(&db, &application, 2)?;
        assert!(apply::submitting(&db, &first, 3)?);
        assert!(!apply::submitting(&db, &first, 4)?, "1 click passes once");
        apply::end(&db, &first, &ended(status), 5)?;
        assert!(apply::is_sent(&db, &application)?, "{status}");
        let second = start(&db, &application, 6)?;
        let refused = apply::submitting(&db, &second, 7);
        let moved = status != Status::Unconfirmed;
        if moved {
            assert!(!refused?, "{status}: it stands in Applied");
        } else {
            assert!(refused.is_err(), "{status}: the database let it through");
        }
        assert_eq!(stage(&db, &application)? == Stage::Applied, moved);
    }
    Ok(())
}

#[test]
fn an_application_that_did_not_go_out_can_be_sent_later() -> Outcome {
    for status in [
        Status::NotSubmitted,
        Status::WaitingForUser,
        Status::Blocked,
        Status::Failed,
        Status::Cancelled,
        Status::Interrupted,
    ] {
        let (db, application) = database()?;
        let first = start(&db, &application, 2)?;
        apply::end(&db, &first, &ended(status), 5)?;
        assert!(!apply::is_sent(&db, &application)?, "{status}");
        let second = start(&db, &application, 6)?;
        assert!(apply::submitting(&db, &second, 7)?, "{status}");
        assert_eq!(stage(&db, &application)?, Stage::Queued);
    }
    Ok(())
}

#[test]
fn an_application_that_was_removed_or_left_the_queue_never_passes_the_click() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    applications::remove(&db, &application, 3)?;
    assert!(!apply::submitting(&db, &run, 4)?);
    applications::restore(&db, &application)?;
    for stage in [Stage::Rejected, Stage::Interviewing, Stage::Applied] {
        applications::change_stage(&db, &application, stage, RequestedBy::User, 5)?;
        assert!(!apply::submitting(&db, &run, 6)?, "{stage}");
    }
    applications::change_stage(&db, &application, Stage::Queued, RequestedBy::User, 7)?;
    assert!(apply::submitting(&db, &run, 8)?);
    Ok(())
}

#[test]
fn a_new_run_takes_the_place_of_one_before_the_click_and_never_of_one_past_it() -> Outcome {
    let (db, application) = database()?;
    let first = start(&db, &application, 2)?;
    let second = start(&db, &application, 3)?;
    let left = apply::get(&db, &first)?.ok_or("no run")?;
    assert_eq!((left.status, left.ended_at), (Status::Interrupted, Some(3)));
    assert!(apply::submitting(&db, &second, 4)?);
    assert!(start(&db, &application, 5).is_err(), "2 runs at once");
    Ok(())
}

#[test]
fn a_run_that_breaks_off_past_the_click_is_unconfirmed() -> Outcome {
    for status in [Status::Failed, Status::Cancelled, Status::WaitingForUser] {
        let (db, application) = database()?;
        let run = start(&db, &application, 2)?;
        assert!(apply::submitting(&db, &run, 3)?);
        apply::cancelled(&db, "an-operation", 4)?;
        assert_eq!(apply::get(&db, &run)?.ok_or("no run")?.ended_at, None);
        apply::end(&db, &run, &ended(status), 5)?;
        let left = apply::get(&db, &run)?.ok_or("no run")?;
        assert_eq!(left.status, Status::Unconfirmed, "{status}");
        assert!(apply::is_sent(&db, &application)?);
    }
    Ok(())
}

#[test]
fn a_refusal_the_form_showed_gives_the_run_1_more_click() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    assert!(apply::submitting(&db, &run, 3)?);
    apply::not_sent(&db, &run)?;
    let open = apply::get(&db, &run)?.ok_or("no run")?;
    assert_eq!((open.status, open.submitted_at), (Status::Filling, None));
    assert!(apply::submitting(&db, &run, 4)?);
    let open = apply::get(&db, &run)?.ok_or("no run")?;
    assert_eq!((open.clicks, open.submitted_at), (2, Some(4)));
    Ok(())
}

#[test]
fn a_restart_leaves_a_run_past_the_click_unconfirmed_until_the_candidate_tells() -> Outcome {
    for (was_sent, status, applied) in [
        (true, Status::Submitted, Stage::Applied),
        (false, Status::NotSubmitted, Stage::Queued),
    ] {
        let (db, application) = database()?;
        let run = start(&db, &application, 2)?;
        assert!(apply::submitting(&db, &run, 3)?);
        apply::recover(&db, "submit_unconfirmed", 9)?;
        let left = apply::get(&db, &run)?.ok_or("no run")?;
        assert_eq!(left.status, Status::Unconfirmed);
        assert_eq!(left.code.as_deref(), Some("submit_unconfirmed"));
        assert!(apply::to_resume(&db)?.is_empty());
        assert!(apply::tell(&db, &run, was_sent, 10)?);
        assert!(!apply::tell(&db, &run, !was_sent, 11)?, "told twice");
        let told = apply::get(&db, &run)?.ok_or("no run")?;
        assert_eq!(told.status, status);
        assert_eq!(told.evidence_from, Some(EvidenceFrom::User));
        assert_eq!(
            told.code, None,
            "the candidate knows, so nothing is unclear"
        );
        assert_eq!(stage(&db, &application)?, applied);
    }
    Ok(())
}

#[test]
fn a_run_cut_off_before_the_click_resumes_once() -> Outcome {
    let (db, application) = database()?;
    start(&db, &application, 2)?;
    apply::recover(&db, "submit_unconfirmed", 3)?;
    let resumed: Vec<String> = apply::to_resume(&db)?
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(resumed, [application.as_str()]);
    start(&db, &application, 4)?;
    apply::recover(&db, "submit_unconfirmed", 5)?;
    assert!(apply::to_resume(&db)?.is_empty());
    Ok(())
}

fn list(options: &[&str]) -> Vec<String> {
    options.iter().map(|&one| one.to_owned()).collect()
}

#[test]
fn a_question_is_its_words_and_its_list_and_no_ask_takes_its_answer_away() -> Outcome {
    let (db, _) = database()?;
    let days = list(&["Day", "Night"]);
    let key = applicant::ask(&db, ("shift", "Shift?", &days), 1)?;
    assert!(applicant::answer(&db, &key, "Night", 2)?);
    assert!(!applicant::answer(&db, "another", "Night", 2)?);
    let same = applicant::ask(&db, ("shift", "Shift ?", &list(&["Night", "Day"])), 3)?;
    assert_eq!(same, key, "the order of a list is no other question");
    let mut others = Vec::new();
    for options in [&["Day"][..], &["Day", "Night", "Any"], &["Mornings"], &[]] {
        others.push(applicant::ask(&db, ("shift", "Shift?", &list(options)), 4)?);
    }
    others.push(applicant::ask(&db, ("notice", "Notice?", &days), 4)?);
    let all = applicant::questions(&db)?;
    assert_eq!(all.len(), 6);
    for one in all {
        let answer = (one.key == key).then_some("Night");
        assert_eq!(one.answer.as_deref(), answer, "{one:?}");
        assert_eq!(others.contains(&one.key), one.key != key);
    }
    Ok(())
}

fn mail(application: &str, received_at: i64, is_sure: bool) -> New {
    New {
        id: format!("mail-{received_at}"),
        message_id: None,
        folder: "INBOX".to_owned(),
        uid_validity: 1,
        uid: u32::try_from(received_at).unwrap_or(1),
        sender: "no-reply@kelpie.example".to_owned(),
        sender_name: "Kelpie Pay".to_owned(),
        subject: "We received your application".to_owned(),
        received_at,
        kind: Kind::Confirmation,
        code: None,
        link: None,
        due_on: None,
        beside: vec![(application.to_owned(), Rule::Name)],
        is_sure,
    }
}

const CLICK: i64 = 1_000_000;

fn clicked(db: &Connection, application: &str) -> Outcome<String> {
    let run = start(db, application, CLICK - 1)?;
    assert!(apply::submitting(db, &run, CLICK)?);
    Ok(run)
}

fn unconfirmed() -> End {
    End {
        code: Some("submit_unconfirmed".to_owned()),
        evidence_from: None,
        evidence: String::new(),
        ..ended(Status::Unconfirmed)
    }
}

#[test]
fn r10_11_a_receipt_confirms_a_run_the_app_could_not_whichever_comes_first() -> Outcome {
    for is_mail_first in [true, false] {
        let (db, application) = database()?;
        let run = clicked(&db, &application)?;
        let receipt = mail(&application, CLICK + 5, true);
        if is_mail_first {
            mail::take(&db, &receipt, CLICK + 6)?;
            apply::end(&db, &run, &unconfirmed(), CLICK + 7)?;
        } else {
            apply::end(&db, &run, &unconfirmed(), CLICK + 7)?;
            mail::take(&db, &receipt, CLICK + 8)?;
        }
        let told = apply::get(&db, &run)?.ok_or("no run")?;
        assert_eq!(told.status, Status::Submitted, "{is_mail_first}");
        assert_eq!(told.evidence_from, Some(EvidenceFrom::Mail));
        assert_eq!(told.evidence, "We received your application");
        assert_eq!(told.code, None);
        assert_eq!(stage(&db, &application)?, Stage::Applied);
        assert!(apply::is_sent(&db, &application)?);
    }
    Ok(())
}

#[test]
fn r10_11_a_mail_from_before_the_click_or_one_the_app_is_not_sure_of_confirms_no_run() -> Outcome {
    for (received_at, is_sure) in [(CLICK - 60_001, true), (CLICK + 5, false)] {
        let (db, application) = database()?;
        let run = clicked(&db, &application)?;
        apply::end(&db, &run, &unconfirmed(), CLICK + 7)?;
        mail::take(&db, &mail(&application, received_at, is_sure), CLICK + 8)?;
        let told = apply::get(&db, &run)?.ok_or("no run")?;
        assert_eq!(told.status, Status::Unconfirmed, "{received_at}");
    }
    Ok(())
}

fn key(db: &Connection, words: &str) -> Outcome<String> {
    let mut all = applicant::questions(db)?.into_iter();
    let found = all.find(|one| one.words == words).ok_or("no question")?;
    Ok(found.key)
}

fn say(db: &Connection, words: &str, answer: &str, now: i64) -> Outcome {
    assert!(applicant::answer(db, &key(db, words)?, answer, now)?);
    Ok(())
}

fn asked(db: &Connection, run: &str, words: &[&str], now: i64) -> Outcome {
    let mut asks = Vec::new();
    for one in words {
        let key = applicant::ask(db, (one, &format!("{one}?"), &[]), now)?;
        asks.push((key, None));
    }
    apply::asks(db, run, &asks)?;
    apply::end(db, run, &ended(Status::WaitingForUser), now)?;
    Ok(())
}

fn open_questions(db: &Connection, application: &str) -> Outcome<u32> {
    let (application, _) = applications::get(db, application)?.ok_or("no application")?;
    Ok(application.last_run.ok_or("no run")?.open_questions)
}

#[test]
fn a_form_waits_for_each_question_it_asked_until_the_candidate_answers_it() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    asked(&db, &run, &["notice", "licence", "notice"], 3)?;
    assert_eq!(open_questions(&db, &application)?, 2);
    say(&db, "notice", "30 days", 4)?;
    assert_eq!(open_questions(&db, &application)?, 1);
    say(&db, "licence", "MH12", 5)?;
    assert_eq!(open_questions(&db, &application)?, 0);
    let second = start(&db, &application, 6)?;
    asked(&db, &second, &["pay"], 7)?;
    assert_eq!(open_questions(&db, &application)?, 1);
    Ok(())
}

#[test]
fn a_question_that_2_forms_asked_is_open_for_both_and_1_answer_closes_it_for_both() -> Outcome {
    let (db, first) = database()?;
    let job = ManualJob {
        canonical_url: Some("https://jobs.example/another".to_owned()),
        content_hash: None,
        fingerprint: None,
        title: "Another engineer".to_owned(),
        company: "Harbour Bank".to_owned(),
        description: String::new(),
        search_text: String::new(),
        role_key: None,
    };
    let job = jobs::find_or_insert(&db, &job, 1)?;
    let second = applications::start(&db, &job, RequestedBy::User, 1)?.ok_or("no application")?;
    for (application, now) in [(&first, 2), (&second, 4)] {
        let run = start(&db, application, now)?;
        asked(&db, &run, &["notice"], now + 1)?;
    }
    assert_eq!(open_questions(&db, &first)?, 1);
    assert_eq!(open_questions(&db, &second)?, 1);
    say(&db, "notice", "30 days", 6)?;
    assert_eq!(open_questions(&db, &first)?, 0);
    assert_eq!(open_questions(&db, &second)?, 0);
    Ok(())
}

#[test]
fn the_questions_of_a_run_keep_the_order_of_its_form_whatever_is_answered_first() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    asked(&db, &run, &["notice", "licence", "pay", "team"], 3)?;
    let shown = |db: &Connection| -> Outcome<Vec<(String, Option<String>)>> {
        let questions = apply::questions(db, &run)?.into_iter();
        let questions = questions.map(|one| one.question);
        Ok(questions.map(|one| (one.words, one.answer)).collect())
    };
    let mut wanted = ["notice", "licence", "pay", "team"].map(|key| (key.to_owned(), None));
    assert_eq!(shown(&db)?, wanted);
    for (at, now) in [(2, 4), (0, 5), (3, 6), (1, 7)] {
        say(&db, &wanted[at].0.clone(), "said", now)?;
        wanted[at].1 = Some("said".to_owned());
        assert_eq!(shown(&db)?, wanted);
    }
    let details = applicant::questions(&db)?.into_iter();
    let details: Vec<_> = details.map(|one| one.words).collect();
    assert_eq!(details, ["notice", "licence", "pay", "team"]);
    Ok(())
}

#[test]
fn a_question_whose_answer_the_form_refused_holds_that_answer_and_the_words_of_the_form() -> Outcome
{
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    asked(&db, &run, &["licence", "team"], 3)?;
    say(&db, "licence", "MH12", 4)?;
    say(&db, "team", "Data", 4)?;
    let second = start(&db, &application, 5)?;
    let refused = Refused {
        answer: "MH12".to_owned(),
        error: "Enter all 11 letters.".to_owned(),
    };
    let ask = (key(&db, "licence")?, Some(refused.clone()));
    apply::asks(&db, &second, &[ask])?;
    apply::end(&db, &second, &ended(Status::WaitingForUser), 6)?;
    let shown = apply::questions(&db, &second)?;
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].refused, Some(refused));
    assert_eq!(shown[0].question.answer.as_deref(), Some("MH12"));
    assert_eq!(apply::questions(&db, &run)?[0].refused, None);
    for (answer, open, now) in [("MH12", 1, 7), ("MH12 0001", 0, 8)] {
        say(&db, "licence", answer, now)?;
        assert_eq!(open_questions(&db, &application)?, open, "{answer}");
        assert_eq!(apply::questions(&db, &second)?[0].is_open, open == 1);
        assert_eq!(apply::is_answered(&db, &application)?, open == 0);
    }
    Ok(())
}

fn sent_by(db: &Connection, words: &str) -> Outcome<Vec<String>> {
    let sent = apply::sent_by(db, &key(db, words)?)?.into_iter();
    Ok(sent.map(|(application, _)| application).collect())
}

#[test]
fn only_an_application_whose_newest_run_waits_for_nothing_more_can_go_on() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    asked(&db, &run, &["notice", "licence"], 3)?;
    assert!(sent_by(&db, "notice")?.is_empty(), "2 questions are open");
    say(&db, "notice", "30 days", 4)?;
    assert!(sent_by(&db, "notice")?.is_empty(), "1 question is open");
    assert_eq!(sent_by(&db, "licence")?, [application.as_str()]);
    assert!(!apply::is_answered(&db, &application)?);
    say(&db, "licence", "MH12", 5)?;
    assert!(apply::is_answered(&db, &application)?);
    assert_eq!(sent_by(&db, "notice")?, [application.as_str()]);
    applicant::ask(&db, ("another", "Another?", &[]), 5)?;
    assert!(sent_by(&db, "another")?.is_empty());
    let second = start(&db, &application, 6)?;
    assert!(sent_by(&db, "licence")?.is_empty(), "a run fills the form");
    apply::end(&db, &second, &ended(Status::Cancelled), 7)?;
    assert!(sent_by(&db, "licence")?.is_empty(), "the user stopped it");
    Ok(())
}

fn operation(db: &Connection, id: &str, application: &str, state: &str) -> Outcome {
    db.execute(
        "INSERT INTO operations (id, kind, state, requested_by, application_id, created_at)
        VALUES (?1, 'apply', ?3, 'user', ?2, 4)",
        (id, application, state),
    )?;
    Ok(())
}

#[test]
fn a_form_the_candidate_took_over_or_stopped_goes_on_by_no_answer_and_no_restart() -> Outcome {
    let resumes = |db: &Connection| -> Outcome<usize> { Ok(apply::to_resume(db)?.len()) };
    for (state, is_resumed) in [
        ("interrupted", true),
        ("cancelled", false),
        ("failed", false),
    ] {
        let (db, application) = database()?;
        let run = start(&db, &application, 2)?;
        asked(&db, &run, &["licence"], 3)?;
        operation(&db, "after-the-answer", &application, state)?;
        assert_eq!(resumes(&db)?, 0, "the question is open");
        say(&db, "licence", "MH12", 5)?;
        assert_eq!(resumes(&db)?, usize::from(is_resumed), "{state}");
        let is_answered = apply::is_answered(&db, &application)?;
        assert_eq!(is_answered, state != "cancelled");
        assert!(!apply::is_taken_over(&db, &application)?);
        apply::take_over(&db, &application, Some(6))?;
        assert!(apply::is_taken_over(&db, &application)?);
        assert!(!apply::is_answered(&db, &application)?);
        assert!(sent_by(&db, "licence")?.is_empty());
        assert_eq!(resumes(&db)?, 0);
        apply::take_over(&db, &application, None)?;
        assert_eq!(apply::is_answered(&db, &application)?, is_answered);
    }
    Ok(())
}

/// The version before the questions of a run had a table of their own.
const NO_ASKS: usize = 28;

#[test]
fn the_update_carries_over_what_each_waiting_form_asked() -> Outcome {
    let db = Connection::open_in_memory()?;
    add_functions(&db)?;
    db.execute_batch(&MIGRATIONS[..NO_ASKS].concat())?;
    db.execute_batch("PRAGMA foreign_keys = ON")?;
    let mut run = 0;
    let mut waits = |id: &str, status: &str, detail: &str| -> Outcome {
        run += 1;
        let job = ManualJob {
            canonical_url: Some(format!("https://jobs.example/{id}")),
            content_hash: None,
            fingerprint: None,
            title: "Engineer".to_owned(),
            company: "Kelpie Pay".to_owned(),
            description: String::new(),
            search_text: String::new(),
            role_key: None,
        };
        let job = jobs::find_or_insert(&db, &job, 1)?;
        db.execute(
            "INSERT OR IGNORE INTO applications (id, job_id, stage, origin)
            VALUES (?1, ?2, 'queued', 'discovered')",
            (id, job),
        )?;
        db.execute(
            "INSERT INTO apply_runs (id, application_id, operation_id, status, detail, source_url,
                started_at, ended_at) VALUES (?1, ?2, 'an-operation', ?3, ?4, 'x', 1, 1)",
            (format!("run-{run}"), id, status, detail),
        )?;
        Ok(())
    };
    let both = "Licence?; May you work here?";
    waits("first", "waiting_for_user", "Pay?")?;
    waits("first", "waiting_for_user", both)?;
    waits("second", "waiting_for_user", "Licence?; Notice?")?;
    waits("third", "waiting_for_user", "Nobody knows it")?;
    waits("fourth", "blocked", "Licence?")?;
    for (key, label, answer, application) in [
        ("notice", "Notice?", Some("30 days"), "second"),
        (
            "may you work here in in",
            "May you work here? (India)",
            None,
            "first",
        ),
        (
            "may you work here in de",
            "May you work here? (Germany)",
            None,
            "second",
        ),
        ("licence", "Licence?", None, "second"),
        ("pay", "Pay?", None, "first"),
    ] {
        db.execute(
            "INSERT INTO questions (key, label, options, answer, application_id, asked_at,
                answered_at) VALUES (?1, ?2, '[]', ?3, ?4, 1, iif(?3 IS NULL, NULL, 2))",
            (key, label, answer, application),
        )?;
    }
    db.execute_batch(&MIGRATIONS[NO_ASKS..].concat())?;
    let shown = |run: &str| -> Outcome<Vec<(String, bool)>> {
        let asks = apply::questions(&db, run)?.into_iter();
        Ok(asks.map(|one| (one.question.words, one.is_open)).collect())
    };
    let words = |words: &str, is_open: bool| (words.to_owned(), is_open);
    assert_eq!(shown("run-1")?, [], "an old run asks nothing any more");
    let first = [
        words("licence", true),
        words("may you work here in in", true),
    ];
    assert_eq!(shown("run-2")?, first);
    let second = [words("licence", true), words("notice", false)];
    assert_eq!(shown("run-3")?, second);
    for run in ["run-4", "run-5"] {
        assert_eq!(shown(run)?, [], "{run}");
    }
    say(&db, "licence", "MH12", 3)?;
    assert!(apply::is_answered(&db, "second")?);
    assert!(!apply::is_answered(&db, "first")?);
    Ok(())
}
