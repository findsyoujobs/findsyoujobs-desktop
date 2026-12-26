use std::error::Error;

use findsyoujobs_store::applicant::{self, Question};
use findsyoujobs_store::applications::{self, Stage};
use findsyoujobs_store::apply::{self, End, EvidenceFrom, Refused, Status};
use findsyoujobs_store::jobs::{self, ManualJob};
use findsyoujobs_store::mail::{self, Kind, New, Rule};
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{MIGRATIONS, StoreError, add_functions};
use rusqlite::Connection;
use serde_json::json;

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
        apply::cancelled(&db, &run, 4)?;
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

#[test]
fn a_question_keeps_its_answer_until_a_form_asks_it_again() -> Outcome {
    let (db, _) = database()?;
    let question = Question {
        key: "notice".to_owned(),
        label: "Notice?".to_owned(),
        options: json!([]),
        answer: None,
    };
    applicant::ask(&db, &question, 1)?;
    assert!(applicant::answer(&db, "notice", "30 days", 2)?);
    assert!(!applicant::answer(&db, "another", "30 days", 2)?);
    let kept = applicant::questions(&db)?;
    assert_eq!(kept[0].answer.as_deref(), Some("30 days"));
    applicant::ask(&db, &question, 3)?;
    assert_eq!(applicant::questions(&db)?[0].answer, None);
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

fn asked(db: &Connection, run: &str, keys: &[&str], now: i64) -> Outcome {
    for key in keys {
        let question = Question {
            key: (*key).to_owned(),
            label: format!("{key}?"),
            options: json!([]),
            answer: None,
        };
        applicant::ask(db, &question, now)?;
    }
    let keys: Vec<_> = keys.iter().map(|&key| (key.to_owned(), None)).collect();
    apply::asks(db, run, &keys)?;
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
    applicant::answer(&db, "notice", "30 days", 4)?;
    assert_eq!(open_questions(&db, &application)?, 1);
    applicant::answer(&db, "licence", "MH12", 5)?;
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
    applicant::answer(&db, "notice", "30 days", 6)?;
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
        Ok(questions.map(|(one, _)| (one.key, one.answer)).collect())
    };
    let mut wanted = ["notice", "licence", "pay", "team"].map(|key| (key.to_owned(), None));
    assert_eq!(shown(&db)?, wanted);
    for (at, now) in [(2, 4), (0, 5), (3, 6), (1, 7)] {
        applicant::answer(&db, &wanted[at].0.clone(), "said", now)?;
        wanted[at].1 = Some("said".to_owned());
        assert_eq!(shown(&db)?, wanted);
    }
    let details = applicant::questions(&db)?.into_iter();
    let details: Vec<_> = details.map(|one| one.key).collect();
    assert_eq!(details, ["notice", "licence", "pay", "team"]);
    Ok(())
}

#[test]
fn a_question_whose_answer_the_form_refused_holds_that_answer_and_the_words_of_the_form() -> Outcome
{
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    asked(&db, &run, &["licence", "team"], 3)?;
    applicant::answer(&db, "licence", "MH12", 4)?;
    applicant::answer(&db, "team", "Data", 4)?;
    let second = start(&db, &application, 5)?;
    let refused = Refused {
        answer: "MH12".to_owned(),
        error: "Enter all 11 letters.".to_owned(),
    };
    apply::asks(
        &db,
        &second,
        &[("licence".to_owned(), Some(refused.clone()))],
    )?;
    let shown = apply::questions(&db, &second)?;
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].1, Some(refused));
    assert_eq!(apply::questions(&db, &run)?[0].1, None);
    Ok(())
}

#[test]
fn only_an_application_whose_newest_run_waits_for_nothing_more_can_go_on() -> Outcome {
    let (db, application) = database()?;
    let ready = |db: &Connection, key: &str| -> Outcome<Vec<String>> {
        let ready = apply::answered(db, key)?.into_iter();
        Ok(ready.map(|(application, _)| application).collect())
    };
    let run = start(&db, &application, 2)?;
    asked(&db, &run, &["notice", "licence"], 3)?;
    applicant::answer(&db, "notice", "30 days", 4)?;
    assert!(ready(&db, "notice")?.is_empty(), "1 question is open");
    applicant::answer(&db, "licence", "MH12", 5)?;
    assert_eq!(ready(&db, "licence")?, [application.as_str()]);
    assert_eq!(ready(&db, "notice")?, [application.as_str()]);
    assert!(ready(&db, "another")?.is_empty());
    let second = start(&db, &application, 6)?;
    assert!(ready(&db, "licence")?.is_empty(), "a run fills the form");
    apply::end(&db, &second, &ended(Status::Cancelled), 7)?;
    assert!(
        ready(&db, "licence")?.is_empty(),
        "the candidate stopped it"
    );
    Ok(())
}
