use std::error::Error;

use findsyoujobs_store::applicant::{self, Asking};
use findsyoujobs_store::applications::{self, Stage};
use findsyoujobs_store::apply::{
    self, Answer, AnswerState, ChangeState, End, EvidenceFrom, Refused, Source, Status, Step,
    StepKind,
};
use findsyoujobs_store::jobs::{self, ManualJob};
use findsyoujobs_store::mail::{self, Kind, New, Rule};
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{MIGRATIONS, StoreError, add_functions};
use rusqlite::{Connection, StatementStatus};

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

fn start(db: &Connection, application: &str, now: i64) -> Outcome<String> {
    start_at(db, application, true, now)
}

fn start_at(db: &Connection, application: &str, sends: bool, now: i64) -> Outcome<String> {
    db.execute(
        "INSERT OR IGNORE INTO documents (id, application_id, operation_id, markdown, model,
            resume_markdown, resume_version, created_at)
        VALUES ('paper', ?1, 'tailored', '# Asha', 'a-model', '# Asha', 1, 1)",
        [application],
    )?;
    let run = apply::start(db, application, "an-operation", "paper", FORM, sends, now)?;
    run.ok_or_else(|| "an earlier run has clicked".into())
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
        assert!(apply::submitting(&db, &first, 3, true)?);
        assert!(
            !apply::submitting(&db, &first, 4, true)?,
            "1 click passes once"
        );
        apply::end(&db, &first, &ended(status), 5)?;
        assert!(apply::is_sent(&db, &application)?, "{status}");
        let second = apply::start(&db, &application, "another", "paper", FORM, true, 6)?;
        assert_eq!(second, None, "{status}");
        assert_eq!(apply::of_application(&db, &application)?.len(), 1);
        let moved = status != Status::Unconfirmed;
        assert_eq!(stage(&db, &application)? == Stage::Applied, moved);
    }
    Ok(())
}

/// No run starts beside one that may have sent the form. The gate of each click asks for both all the same.
#[test]
fn r11_16_a_click_passes_only_if_no_run_of_the_application_may_have_sent_it() -> Outcome {
    let (db, application) = database()?;
    let first = start(&db, &application, 2)?;
    let second = start(&db, &application, 3)?;
    let pressed = "UPDATE apply_runs SET submitted_at = ?2 WHERE id = ?1";
    db.execute(pressed, (&first, 2))?;
    assert!(!apply::submitting(&db, &second, 4, true)?);
    assert_eq!(apply::get(&db, &second)?.ok_or("no run")?.clicks, 0);
    db.execute(pressed, (&first, None::<i64>))?;
    assert!(apply::submitting(&db, &second, 5, true)?);
    Ok(())
}

fn steps(db: &Connection, run: &str) -> Result<Vec<(StepKind, Option<u32>, i64)>, StoreError> {
    let steps = apply::steps(db, run)?.into_iter();
    Ok(steps
        .map(|Step { kind, page, at }| (kind, page, at))
        .collect())
}

#[test]
fn r11_25_a_run_keeps_what_it_did_and_when_in_the_order_it_did_it() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    apply::did(&db, &run, StepKind::Opened, 3)?;
    apply::turned(&db, &run, 1, 3)?;
    apply::did(&db, &run, StepKind::Taken, 9)?;
    apply::did(&db, &run, StepKind::HandedBack, 7)?;
    apply::turned(&db, &run, 2, 10)?;
    apply::turned(&db, &run, 2, 11)?;
    let did = [
        (StepKind::Opened, None, 3),
        (StepKind::Page, Some(1), 3),
        (StepKind::Taken, None, 9),
        (StepKind::HandedBack, None, 7),
        (StepKind::Page, Some(2), 10),
    ];
    assert_eq!(
        steps(&db, &run)?,
        did,
        "a clock that went back moves no step"
    );

    apply::end(&db, &run, &ended(Status::Interrupted), 11)?;
    let next = start(&db, &application, 12)?;
    assert_eq!(steps(&db, &next)?, [], "the next run has its own steps");
    db.execute("DELETE FROM apply_runs WHERE id = ?1", [&run])?;
    assert_eq!(steps(&db, &run)?, [], "they go with their run");
    Ok(())
}

#[test]
fn r11_25_the_press_on_submit_is_a_step_from_the_write_that_lets_it_through() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    assert!(apply::submitting(&db, &run, 3, true)?);
    assert_eq!(steps(&db, &run)?, [(StepKind::Pressed, None, 3)]);
    assert!(!apply::submitting(&db, &run, 4, true)?);
    assert_eq!(
        steps(&db, &run)?.len(),
        1,
        "a press that is refused is none"
    );

    apply::go_back(&db, &run, None)?;
    assert_eq!(
        steps(&db, &run)?.len(),
        1,
        "the form named what to put right"
    );
    assert!(apply::submitting(&db, &run, 5, true)?);
    apply::never_pressed(&db, &run)?;
    assert_eq!(
        steps(&db, &run)?,
        [(StepKind::Pressed, None, 3)],
        "only the last press goes"
    );

    assert!(apply::submitting(&db, &run, 6, false)?);
    assert_eq!(
        steps(&db, &run)?.len(),
        1,
        "the candidate has the page, and nobody pressed"
    );
    Ok(())
}

#[test]
fn r11_25_an_answer_keeps_when_the_page_held_it() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    let answer = |state, filled_at| Answer {
        page: 1,
        position: 0,
        section: String::new(),
        label: "Email".to_owned(),
        required: true,
        source: Source::Applicant,
        answer: "asha@example.com".to_owned(),
        state,
        filled_at,
    };
    let held = |db: &Connection| -> Result<Vec<_>, StoreError> {
        let answers = apply::answers(db, &run)?.into_iter();
        Ok(answers.map(|one| (one.state, one.filled_at)).collect())
    };
    apply::write_answers(&db, &run, &[answer(AnswerState::Planned, None)])?;
    assert_eq!(held(&db)?, [(AnswerState::Planned, None)]);
    apply::write_answers(&db, &run, &[answer(AnswerState::Filled, Some(7))])?;
    assert_eq!(held(&db)?, [(AnswerState::Filled, Some(7))]);
    apply::write_answers(&db, &run, &[answer(AnswerState::Failed, None)])?;
    assert_eq!(
        held(&db)?,
        [(AnswerState::Failed, None)],
        "the page lost it"
    );
    Ok(())
}

#[test]
fn r11_25_a_page_keeps_the_fields_that_it_has_now_and_the_card_gets_the_decided_ones() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    let field = |page, position, label: &str, source| Answer {
        page,
        position,
        section: String::new(),
        label: label.to_owned(),
        required: true,
        source,
        answer: String::new(),
        state: AnswerState::Planned,
        filled_at: None,
    };
    let decided = Source::Applicant;
    apply::write_page(&db, &run, 1, &[field(1, 0, "Resume", decided)])?;
    let seen = ["Email", "Fax"].map(|label| (label, Source::LeftEmpty));
    let page = (0..)
        .zip(seen)
        .map(|(at, (label, source))| field(2, at, label, source));
    apply::write_page(&db, &run, 2, &page.collect::<Vec<_>>())?;
    apply::write_page(&db, &run, 2, &[field(2, 0, "Email", Source::LeftEmpty)])?;
    let labels =
        |answers: Vec<Answer>| answers.into_iter().map(|one| one.label).collect::<Vec<_>>();
    assert_eq!(labels(apply::fields(&db, &run)?), ["Resume", "Email"]);
    assert_eq!(labels(apply::answers(&db, &run)?), ["Resume"]);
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
        assert!(apply::submitting(&db, &second, 7, true)?, "{status}");
        assert_eq!(stage(&db, &application)?, Stage::Queued);
    }
    Ok(())
}

#[test]
fn an_application_that_was_removed_or_left_the_queue_never_passes_the_click() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    applications::remove(&db, &application, 3)?;
    assert!(!apply::submitting(&db, &run, 4, true)?);
    applications::restore(&db, &application)?;
    for stage in [Stage::Rejected, Stage::Interviewing, Stage::Applied] {
        applications::change_stage(&db, &application, stage, RequestedBy::User, 5)?;
        assert!(!apply::submitting(&db, &run, 6, true)?, "{stage}");
    }
    applications::change_stage(&db, &application, Stage::Queued, RequestedBy::User, 7)?;
    assert!(apply::submitting(&db, &run, 8, true)?);
    Ok(())
}

#[test]
fn a_new_run_takes_the_place_of_one_before_the_click_and_never_of_one_past_it() -> Outcome {
    let (db, application) = database()?;
    let first = start(&db, &application, 2)?;
    let second = start(&db, &application, 3)?;
    let left = apply::get(&db, &first)?.ok_or("no run")?;
    assert_eq!((left.status, left.ended_at), (Status::Interrupted, Some(3)));
    assert!(apply::submitting(&db, &second, 4, true)?);
    assert!(start(&db, &application, 5).is_err(), "2 runs at once");
    Ok(())
}

#[test]
fn a_run_that_breaks_off_past_the_click_is_unconfirmed() -> Outcome {
    for status in [Status::Failed, Status::Cancelled, Status::WaitingForUser] {
        let (db, application) = database()?;
        let run = start(&db, &application, 2)?;
        assert!(apply::submitting(&db, &run, 3, true)?);
        apply::cancelled(&db, "an-operation", 4)?;
        assert_eq!(apply::get(&db, &run)?.ok_or("no run")?.ended_at, None);
        match status {
            Status::Cancelled => apply::cut_off(&db, "an-operation", 5)?,
            _ => drop(apply::end(&db, &run, &ended(status), 5)?),
        }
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
    assert!(apply::submitting(&db, &run, 3, true)?);
    apply::go_back(&db, &run, None)?;
    let open = apply::get(&db, &run)?.ok_or("no run")?;
    assert_eq!((open.status, open.submitted_at), (Status::Filling, None));
    assert!(apply::submitting(&db, &run, 4, true)?);
    let open = apply::get(&db, &run)?.ok_or("no run")?;
    assert_eq!((open.clicks, open.submitted_at), (2, Some(4)));
    Ok(())
}

/// How the only run of `an-operation` ended.
fn how(db: &Connection, run: &str) -> Outcome<(Status, Option<String>, String)> {
    let run = apply::get(db, run)?.ok_or("no run")?;
    Ok((run.status, run.code, run.detail))
}

/// The form showed what is wrong with it, but nothing proves that it did not go out.
#[test]
fn r11_16_a_run_that_clicked_ends_unconfirmed_whatever_stops_it() -> Outcome {
    type Stop = fn(&Connection, &str) -> Result<(), StoreError>;
    let unclear = || Some("submit_unconfirmed".to_owned());
    let stops: [(Stop, &str); 4] = [
        (
            |db, run| {
                let end = End {
                    code: Some("field_not_filled".to_owned()),
                    detail: "Phone".to_owned(),
                    ..ended(Status::Failed)
                };
                apply::end(db, run, &end, 9).map(drop)
            },
            "the run stopped after the click with field_not_filled: Phone",
        ),
        (|db, _| apply::cancelled(db, "an-operation", 9), ""),
        (|db, _| apply::recover(db, 9), ""),
        (
            |db, _| apply::start(db, &only(db)?, "next", "paper", FORM, true, 9).map(drop),
            "",
        ),
    ];
    for (stop, detail) in stops {
        let (db, application) = database()?;
        let run = start(&db, &application, 2)?;
        assert!(apply::submitting(&db, &run, 3, true)?);
        apply::go_back(&db, &run, Some(3))?;
        stop(&db, &run)?;
        let ended = (Status::Unconfirmed, unclear(), detail.to_owned());
        assert_eq!(how(&db, &run)?, ended);
        assert!(apply::is_sent(&db, &application)?);
        assert!(apply::to_resume(&db)?.is_empty(), "it could go out twice");
        assert_eq!(apply::of_application(&db, &application)?.len(), 1);
    }
    Ok(())
}

fn only(db: &Connection) -> Result<String, StoreError> {
    Ok(db.query_row("SELECT id FROM applications", [], |row| row.get(0))?)
}

/// The words of the page prove that the form did not go out only once the app took its press back.
#[test]
fn r11_16_a_run_that_may_have_sent_the_form_never_ends_as_not_sent() -> Outcome {
    for status in [
        Status::NotSubmitted,
        Status::WaitingForUser,
        Status::Blocked,
    ] {
        for (pressed_at, kept) in [(Some(3), Status::Unconfirmed), (None, status)] {
            let (db, application) = database()?;
            let run = start(&db, &application, 2)?;
            assert!(apply::submitting(&db, &run, 3, true)?);
            apply::go_back(&db, &run, pressed_at)?;
            assert_eq!(apply::end(&db, &run, &ended(status), 5)?.status, kept);
            assert_eq!(how(&db, &run)?.0, kept);
            assert_eq!(apply::is_sent(&db, &application)?, pressed_at.is_some());
        }
    }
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
        assert!(apply::submitting(&db, &run, 3, true)?);
        apply::recover(&db, 9)?;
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
        assert_eq!(apply::is_sent(&db, &application)?, was_sent);
        assert_eq!(stage(&db, &application)?, applied);
    }
    Ok(())
}

#[test]
fn r11_16_a_run_that_waits_for_the_candidate_hears_only_that_the_form_did_not_go_out() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    assert!(!apply::tell(&db, &run, false, 3)?, "the form is not out");
    assert!(apply::submitting(&db, &run, 3, false)?);
    assert!(!apply::tell(&db, &run, false, 4)?, "they have the page");
    apply::go_back(&db, &run, Some(3))?;
    assert!(!apply::tell(&db, &run, true, 5)?, "the page says that");
    assert!(apply::tell(&db, &run, false, 6)?);
    let open = apply::get(&db, &run)?.ok_or("no run")?;
    assert_eq!((open.status, open.ended_at), (Status::Filling, None));
    assert_eq!(open.submitted_at, None);
    assert!(
        apply::submitting(&db, &run, 7, true)?,
        "the press is the app's"
    );
    Ok(())
}

#[test]
fn r9_5_a_form_in_the_hands_of_the_candidate_may_be_out_until_the_app_has_read_it() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    assert!(apply::submitting(&db, &run, 3, false)?);
    let open = apply::get(&db, &run)?.ok_or("no run")?;
    assert_eq!((open.status, open.clicks), (Status::Submitting, 0));
    assert_eq!((open.submitted_at, open.ended_at), (Some(3), None));
    assert!(
        !apply::submitting(&db, &run, 4, true)?,
        "the app clicked too"
    );
    apply::go_back(&db, &run, None)?;
    assert!(apply::submitting(&db, &run, 5, true)?);
    apply::go_back(&db, &run, None)?;
    assert!(apply::submitting(&db, &run, 7, false)?);
    assert_eq!(apply::get(&db, &run)?.ok_or("no run")?.clicks, 1);
    apply::recover(&db, 9)?;
    let left = apply::get(&db, &run)?.ok_or("no run")?;
    assert_eq!(left.status, Status::Unconfirmed);
    assert!(apply::to_resume(&db)?.is_empty(), "it could go out twice");
    Ok(())
}

#[test]
fn r9_5_a_run_that_the_candidate_may_have_sent_takes_no_click_of_the_app() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    assert!(apply::submitting(&db, &run, 3, false)?);
    for again in 4..6 {
        apply::go_back(&db, &run, Some(3))?;
        assert!(!apply::submitting(&db, &run, again, true)?);
        assert!(apply::submitting(&db, &run, again, false)?);
    }
    apply::recover(&db, 9)?;
    let left = apply::get(&db, &run)?.ok_or("no run")?;
    assert_eq!((left.status, left.clicks), (Status::Unconfirmed, 0));
    assert!(apply::to_resume(&db)?.is_empty(), "it could go out twice");
    Ok(())
}

#[test]
fn a_run_cut_off_before_the_click_resumes_once() -> Outcome {
    let (db, application) = database()?;
    start(&db, &application, 2)?;
    apply::recover(&db, 3)?;
    applications::archive(&db, &application, 3)?;
    assert!(apply::to_resume(&db)?.is_empty(), "it is archived");
    applications::restore(&db, &application)?;
    apply::take_over(&db, &application, Some(3))?;
    assert!(apply::to_resume(&db)?.is_empty(), "the user has the form");
    apply::take_over(&db, &application, None)?;
    assert_eq!(resumed(&db)?, [(application.clone(), true)]);
    start(&db, &application, 4)?;
    apply::recover(&db, 5)?;
    assert!(apply::to_resume(&db)?.is_empty());
    Ok(())
}

/// The applications whose form the app fills again after a restart, and whether it sends each.
fn resumed(db: &Connection) -> Outcome<Vec<(String, bool)>> {
    let forms = apply::to_resume(db)?.into_iter();
    Ok(forms
        .map(|form| (form.application_id, form.sends))
        .collect())
}

fn asking(words: &str, options: &[&str]) -> Asking {
    Asking {
        words: words.to_owned(),
        label: format!("{words}?"),
        kind: if options.is_empty() {
            apply::Kind::Text
        } else {
            apply::Kind::Choice
        },
        options: options.iter().map(|&one| one.to_owned()).collect(),
        nth: 0,
    }
}

#[test]
fn r13_18_a_run_that_only_fills_never_passes_the_click_and_a_restart_keeps_it_so() -> Outcome {
    let (db, application) = database()?;
    let run = start_at(&db, &application, false, 2)?;
    assert!(!apply::submitting(&db, &run, 3, true)?);
    assert!(
        apply::submitting(&db, &run, 3, false)?,
        "the candidate's own press is theirs to settle"
    );
    apply::go_back(&db, &run, None)?;
    apply::recover(&db, 4)?;
    let left = resumed(&db)?;
    assert_eq!(
        left,
        [(application.clone(), false)],
        "it starts again as it was"
    );
    let own = start(&db, &application, 5)?;
    assert!(apply::submitting(&db, &own, 6, true)?, "the next one sends");
    Ok(())
}

#[test]
fn a_question_is_its_words_its_kind_its_list_and_its_place_and_no_ask_takes_its_answer_away()
-> Outcome {
    let (db, _) = database()?;
    let days = ["Day", "Night"];
    let key = applicant::ask(&db, &asking("shift", &days), 1)?;
    assert!(applicant::answer(&db, &key, "Night", 2)?);
    assert!(!applicant::answer(&db, "another", "Night", 2)?);
    let same = applicant::ask(&db, &asking("shift", &["Night", "Day"]), 3)?;
    assert_eq!(same, key, "the order of a list is no other question");
    let mut others = Vec::new();
    for options in [&["Day"][..], &["Day", "Night", "Any"], &["Mornings"], &[]] {
        others.push(applicant::ask(&db, &asking("shift", options), 4)?);
    }
    for (words, options, kind, nth) in [
        ("notice", &days[..], apply::Kind::Choice, 0),
        ("shift", &days, apply::Kind::Choices, 0),
        ("shift", &days, apply::Kind::Choice, 1),
        ("shift", &[], apply::Kind::Number, 0),
        ("shift", &[], apply::Kind::Date, 0),
    ] {
        let one = Asking {
            kind,
            nth,
            ..asking(words, options)
        };
        others.push(applicant::ask(&db, &one, 4)?);
    }
    let all = applicant::questions(&db)?;
    assert_eq!(all.len(), 10);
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
        server_id: format!("1:{received_at}"),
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
    assert!(apply::submitting(db, &run, CLICK, true)?);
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
    let found = all
        .find(|one| one.asking.words == words)
        .ok_or("no question")?;
    Ok(found.key)
}

fn say(db: &Connection, words: &str, answer: &str, now: i64) -> Outcome {
    assert!(applicant::answer(db, &key(db, words)?, answer, now)?);
    Ok(())
}

fn asked(db: &Connection, run: &str, words: &[&str], now: i64) -> Outcome {
    let mut asks = Vec::new();
    for one in words {
        let key = applicant::ask(db, &asking(one, &[]), now)?;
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
        Ok(questions
            .map(|one| (one.asking.words, one.answer))
            .collect())
    };
    let mut wanted = ["notice", "licence", "pay", "team"].map(|key| (key.to_owned(), None));
    assert_eq!(shown(&db)?, wanted);
    for (at, now) in [(2, 4), (0, 5), (3, 6), (1, 7)] {
        say(&db, &wanted[at].0.clone(), "said", now)?;
        wanted[at].1 = Some("said".to_owned());
        assert_eq!(shown(&db)?, wanted);
    }
    let details = applicant::questions(&db)?.into_iter();
    let details: Vec<_> = details.map(|one| one.asking.words).collect();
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
        assert_eq!(is_answered(&db, &application)?, open == 0);
    }
    Ok(())
}

fn sent_by(db: &Connection, words: &str) -> Outcome<Vec<String>> {
    let sent = apply::sent_by(db, &key(db, words)?)?.into_iter();
    Ok(sent.map(|form| form.application_id).collect())
}

fn is_answered(db: &Connection, application: &str) -> Result<bool, StoreError> {
    Ok(apply::answered(db, application)?.is_some())
}

#[test]
fn r13_18_an_answer_finds_a_form_that_was_only_filled_as_1_that_sends_nothing() -> Outcome {
    for sends in [true, false] {
        let (db, application) = database()?;
        let run = start_at(&db, &application, sends, 2)?;
        asked(&db, &run, &["notice"], 3)?;
        let [before] = &apply::sent_by(&db, &key(&db, "notice")?)?[..] else {
            return Err("1 form waits".into());
        };
        assert_eq!(before.sends, sends);
        say(&db, "notice", "30 days", 4)?;
        let after = apply::answered(&db, &application)?;
        assert_eq!(after.as_ref(), Some(before));
    }
    Ok(())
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
    assert!(!is_answered(&db, &application)?);
    say(&db, "licence", "MH12", 5)?;
    assert!(is_answered(&db, &application)?);
    assert_eq!(sent_by(&db, "notice")?, [application.as_str()]);
    applicant::ask(&db, &asking("another", &[]), 5)?;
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
        let goes_on = is_answered(&db, &application)?;
        assert_eq!(goes_on, state != "cancelled");
        assert!(!apply::is_taken_over(&db, &application)?);
        apply::take_over(&db, &application, Some(6))?;
        assert!(apply::is_taken_over(&db, &application)?);
        assert!(!is_answered(&db, &application)?);
        assert!(sent_by(&db, "licence")?.is_empty());
        assert_eq!(resumes(&db)?, 0);
        apply::take_over(&db, &application, None)?;
        assert_eq!(is_answered(&db, &application)?, goes_on);
    }
    Ok(())
}

/// The version before the questions of a run had a table of their own.
const NO_ASKS: usize = 38;

fn old_run(db: &Connection, run: &str, id: &str, status: &str, detail: &str) -> Outcome {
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
    let job = jobs::find_or_insert(db, &job, 1)?;
    db.execute(
        "INSERT OR IGNORE INTO applications (id, job_id, stage, origin)
        VALUES (?1, ?2, 'queued', 'discovered')",
        (id, job),
    )?;
    db.execute(
        "INSERT INTO apply_runs (id, application_id, operation_id, status, detail, source_url,
            started_at, ended_at) VALUES (?1, ?2, 'an-operation', ?3, ?4, 'x', 1, 1)",
        (run, id, status, detail),
    )?;
    Ok(())
}

fn old_question(
    db: &Connection,
    key: &str,
    label: &str,
    answer: Option<&str>,
    application: &str,
) -> Outcome {
    db.execute(
        "INSERT INTO questions (key, label, options, answer, application_id, asked_at, answered_at)
        VALUES (?1, ?2, '[]', ?3, ?4, 1, iif(?3 IS NULL, NULL, 2))",
        (key, label, answer, application),
    )?;
    Ok(())
}

#[test]
fn the_update_keeps_an_ask_whose_words_hold_a_semicolon() -> Outcome {
    let db = Connection::open_in_memory()?;
    add_functions(&db)?;
    db.execute_batch(&MIGRATIONS[..NO_ASKS].concat())?;
    let badge = "Name your badge; then its colour";
    let permit = "May you work; and live here?";
    let all = format!("Pay?; {badge}; {permit}; Notice?");
    old_run(&db, "run-1", "first", "waiting_for_user", &all)?;
    old_run(
        &db,
        "run-2",
        "second",
        "waiting_for_user",
        "Name your badge",
    )?;
    old_run(&db, "run-3", "third", "waiting_for_user", badge)?;
    for (key, label) in [
        ("pay", "Pay?"),
        ("name your badge then its colour", badge),
        ("may you work", &format!("{permit} (India)")),
        ("notice", "Notice?"),
        ("then its colour", "then its colour"),
    ] {
        old_question(&db, key, label, None, "first")?;
    }
    old_question(&db, "name your badge", "Name your badge", None, "second")?;
    db.execute_batch(&MIGRATIONS[NO_ASKS..].concat())?;
    for (run, wanted) in [
        (
            "run-1",
            &[
                "pay",
                "name your badge then its colour",
                "may you work",
                "notice",
            ][..],
        ),
        ("run-2", &["name your badge"]),
        ("run-3", &["name your badge then its colour"]),
    ] {
        let asks = apply::questions(&db, run)?.into_iter();
        let words: Vec<String> = asks.map(|one| one.question.asking.words).collect();
        assert_eq!(words, wanted, "{run}");
    }
    Ok(())
}

/// The version before the time in `submitted_at` became the 1 fact that the form may be out.
const BEFORE_THE_GATE: usize = 45;

/// What an older version left of the runs of an application, and what the update makes of each. `user` is the word of
/// the candidate that the form was not sent.
#[test]
fn r11_16_the_update_keeps_a_form_closed_that_an_older_version_called_not_sent() -> Outcome {
    let (app, user) = (None, Some("user"));
    for (runs, left) in [
        (
            &[("waiting_for_user", Some(2), app)][..],
            &[("unconfirmed", Some(2))][..],
        ),
        (&[("failed", Some(2), app)], &[("unconfirmed", Some(2))]),
        (&[("failed", None, app)], &[("failed", None)]),
        (
            &[("not_submitted", Some(2), user)],
            &[("not_submitted", None)],
        ),
        (&[("submitted", None, app)], &[("submitted", Some(1))]),
        (
            &[("waiting_for_user", Some(2), app), ("submitted", None, app)],
            &[("waiting_for_user", None), ("submitted", Some(1))],
        ),
        (
            &[("waiting_for_user", Some(2), app), ("failed", None, app)],
            &[("waiting_for_user", None), ("unconfirmed", Some(2))],
        ),
        (
            &[("blocked", Some(2), app), ("blocked", Some(3), app)],
            &[("blocked", None), ("unconfirmed", Some(3))],
        ),
        (
            &[("blocked", Some(2), app), ("not_submitted", Some(3), user)],
            &[("blocked", None), ("not_submitted", None)],
        ),
        (
            &[
                ("not_submitted", Some(2), user),
                ("blocked", Some(3), app),
                ("failed", None, app),
            ],
            &[
                ("not_submitted", None),
                ("blocked", None),
                ("unconfirmed", Some(3)),
            ],
        ),
    ] {
        let db = Connection::open_in_memory()?;
        add_functions(&db)?;
        db.execute_batch(&MIGRATIONS[..BEFORE_THE_GATE].concat())?;
        for (at, (status, submitted_at, from)) in runs.iter().enumerate() {
            let run = format!("run-{at}");
            old_run(&db, &run, "first", status, "Phone")?;
            db.execute(
                "UPDATE apply_runs SET submitted_at = ?2, evidence_from = ?3 WHERE id = ?1",
                (run, submitted_at, from),
            )?;
        }
        db.execute_batch(&MIGRATIONS[BEFORE_THE_GATE..].concat())?;
        for (at, (status, submitted_at)) in left.iter().enumerate() {
            let run = apply::get(&db, &format!("run-{at}"))?.ok_or("no run")?;
            let now = (run.status.to_string(), run.submitted_at);
            assert_eq!(now, ((*status).to_owned(), *submitted_at), "{at} {runs:?}");
            let code = (*status == "unconfirmed").then_some("submit_unconfirmed");
            assert_eq!(run.code.as_deref(), code, "{at} {runs:?}");
        }
    }
    Ok(())
}

/// An answer of an older version, which kept no kind of field, for a question with `options`.
fn told_before(options: &[&str], answer: &str) -> Outcome<Connection> {
    let db = Connection::open_in_memory()?;
    add_functions(&db)?;
    db.execute_batch(&MIGRATIONS[..NO_ASKS].concat())?;
    old_run(&db, "run-1", "first", "waiting_for_user", "Skill?")?;
    old_question(&db, "skill", "Skill?", Some(answer), "first")?;
    db.execute(
        "UPDATE questions SET options = ?1",
        [serde_json::json!(options)],
    )?;
    db.execute_batch(&MIGRATIONS[NO_ASKS..].concat())?;
    Ok(db)
}

#[test]
fn an_answer_of_an_older_version_serves_the_kind_of_field_that_asks_it() -> Outcome {
    use apply::Kind::{Choice, Choices, Date, Month, Number, Text};
    let list = ["Kafka", "PostgreSQL"];
    for (options, answer, kinds) in [
        (&list[..], "Kafka", &[Choice, Choices][..]),
        (&[], "21", &[Text, Number, Date, Month]),
    ] {
        for kind in kinds {
            let db = told_before(options, answer)?;
            let mut asked = asking("skill", options);
            asked.kind = *kind;
            let [old] = &applicant::questions(&db)?[..] else {
                return Err("1 question was kept".into());
            };
            assert_eq!(old.asking.kind, kinds[0]);
            assert!(old.is_asked_by(&asked), "{kind}");
            assert_eq!(old.answer.as_deref(), Some(answer));
            let mut another = asked.clone();
            another.options = vec!["Kafka".to_owned()];
            assert!(!old.is_asked_by(&another), "{kind}");
            assert_eq!(applicant::ask(&db, &asked, 5)?, "skill", "{kind}");
            let [now] = &applicant::questions(&db)?[..] else {
                return Err("the question was asked twice".into());
            };
            assert_eq!(now.asking.kind, *kind);
            assert_eq!(now.answer.as_deref(), Some(answer));
            for other in kinds.iter().filter(|other| *other != kind) {
                asked.kind = *other;
                assert!(!now.is_asked_by(&asked), "{kind} is no {other}");
            }
        }
    }
    Ok(())
}

/// How many steps of its machine SQLite takes to carry over the asks of `count` applications.
fn steps_to_carry(count: u32) -> Outcome<i32> {
    let db = Connection::open_in_memory()?;
    add_functions(&db)?;
    db.execute_batch(&MIGRATIONS[..NO_ASKS].concat())?;
    for at in 0..count {
        let id = format!("application-{at}");
        let detail = format!("Badge {at}?; Permit {at}?; Notice?");
        old_run(&db, &format!("run-{at}"), &id, "waiting_for_user", &detail)?;
        old_question(
            &db,
            &format!("badge {at}"),
            &format!("Badge {at}?"),
            None,
            &id,
        )?;
        let label = format!("Permit {at}? (India)");
        old_question(&db, &format!("permit {at}"), &label, None, &id)?;
    }
    old_question(&db, "notice", "Notice?", None, "application-0")?;
    let update = MIGRATIONS[NO_ASKS..].concat();
    let (before, carry) = update.split_once("WITH RECURSIVE").ok_or("no carry")?;
    let (carry, after) = carry.split_once(";\n").ok_or("no end")?;
    db.execute_batch(before)?;
    let mut carry = db.prepare(&format!("WITH RECURSIVE{carry}"))?;
    let asks = carry.execute([])?;
    assert_eq!(asks, usize::try_from(3 * count)?);
    let steps = carry.get_status(StatementStatus::VmStep);
    drop(carry);
    db.execute_batch(after)?;
    Ok(steps)
}

#[test]
fn the_update_takes_4_times_the_steps_for_4_times_the_applications() -> Outcome {
    let (few, many) = (steps_to_carry(100)?, steps_to_carry(400)?);
    assert!(many < 5 * few, "{few} steps for 100, {many} for 400");
    Ok(())
}

#[test]
fn the_update_carries_over_what_each_waiting_form_asked() -> Outcome {
    let db = Connection::open_in_memory()?;
    add_functions(&db)?;
    db.execute_batch(&MIGRATIONS[..NO_ASKS].concat())?;
    db.execute_batch("PRAGMA foreign_keys = ON")?;
    let mut run = 0;
    let mut waits = |id: &str, status: &str, detail: &str| -> Outcome {
        run += 1;
        old_run(&db, &format!("run-{run}"), id, status, detail)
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
        old_question(&db, key, label, answer, application)?;
    }
    db.execute_batch(&MIGRATIONS[NO_ASKS..].concat())?;
    let shown = |run: &str| -> Outcome<Vec<(String, bool)>> {
        let asks = apply::questions(&db, run)?.into_iter();
        Ok(asks
            .map(|one| (one.question.asking.words, one.is_open))
            .collect())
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
    assert!(is_answered(&db, "second")?);
    assert!(!is_answered(&db, "first")?);
    Ok(())
}

fn asks_to_change(db: &Connection, run: &str, answer: &str, now: i64) -> Result<bool, StoreError> {
    apply::change(db, run, ("Your notice", "Notice period"), answer, now)
}

fn open_changes(db: &Connection, run: &str) -> Result<Vec<String>, StoreError> {
    let changes = apply::open_changes(db, run)?;
    Ok(changes.into_iter().map(|one| one.answer).collect())
}

#[test]
fn r11_48_the_app_presses_nothing_while_a_change_waits_to_go_in_the_form() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    assert!(asks_to_change(&db, &run, "60 days", 3)?);
    assert!(!apply::submitting(&db, &run, 4, true)?);
    let kept = apply::get(&db, &run)?.ok_or("no run")?;
    assert_eq!((kept.clicks, kept.submitted_at), (0, None));
    assert!(steps(&db, &run)?.is_empty(), "no press is on the list");
    let change = apply::open_changes(&db, &run)?.remove(0);
    apply::changed(&db, &run, &change, ChangeState::InForm)?;
    assert!(open_changes(&db, &run)?.is_empty());
    assert!(apply::submitting(&db, &run, 5, true)?);
    Ok(())
}

#[test]
fn r11_48_a_change_after_the_press_or_the_end_of_a_run_is_refused() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    assert!(apply::submitting(&db, &run, 3, true)?);
    assert!(!asks_to_change(&db, &run, "60 days", 4)?, "pressed");
    apply::never_pressed(&db, &run)?;
    assert!(asks_to_change(&db, &run, "60 days", 5)?, "it is not out");
    let change = apply::open_changes(&db, &run)?.remove(0);
    apply::changed(&db, &run, &change, ChangeState::InForm)?;
    assert!(apply::submitting(&db, &run, 6, true)?);
    apply::go_back(&db, &run, Some(6))?;
    assert!(!asks_to_change(&db, &run, "90 days", 7)?, "it may be out");
    assert!(open_changes(&db, &run)?.is_empty());

    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    apply::end(&db, &run, &ended(Status::Failed), 3)?;
    assert!(!asks_to_change(&db, &run, "90 days", 4)?, "ended");
    assert!(!asks_to_change(&db, "no such run", "60 days", 9)?);
    Ok(())
}

#[test]
fn r11_48_a_form_that_waits_for_its_mailed_code_takes_no_change() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    for (kind, takes) in [
        (StepKind::Opened, true),
        (StepKind::CodeAsked, false),
        (StepKind::Refused, true),
    ] {
        apply::did(&db, &run, kind, 3)?;
        assert_eq!(asks_to_change(&db, &run, "60 days", 4)?, takes, "{kind}");
    }
    Ok(())
}

#[test]
fn r11_48_the_last_change_of_a_field_wins_also_while_the_one_before_goes_in() -> Outcome {
    let (db, application) = database()?;
    let run = start(&db, &application, 2)?;
    assert!(asks_to_change(&db, &run, "60 days", 3)?);
    let taken = apply::open_changes(&db, &run)?.remove(0);
    assert!(asks_to_change(&db, &run, "90 days", 4)?);
    apply::changed(&db, &run, &taken, ChangeState::InForm)?;
    assert_eq!(open_changes(&db, &run)?, ["90 days"]);
    Ok(())
}

#[test]
fn r11_48_the_next_run_of_an_application_knows_each_change_but_one_that_the_form_does_not_offer()
-> Outcome {
    let (db, application) = database()?;
    let first = start(&db, &application, 2)?;
    assert!(asks_to_change(&db, &first, "60 days", 3)?);
    assert!(apply::change(&db, &first, ("", "City"), "Pune", 4)?);
    assert!(apply::change(&db, &first, ("", "Shift"), "Night", 5)?);
    for change in apply::open_changes(&db, &first)? {
        if change.label == "Shift" {
            apply::changed(&db, &first, &change, ChangeState::NotOffered)?;
        }
    }
    apply::end(&db, &first, &ended(Status::Interrupted), 6)?;
    let second = start(&db, &application, 7)?;
    assert!(asks_to_change(&db, &second, "90 days", 8)?);
    let known = apply::changes_of_application(&db, &application)?;
    let known: Vec<_> = known.iter().map(|one| one.answer.as_str()).collect();
    assert_eq!(known, ["90 days", "Pune", "60 days"], "the newest first");
    assert_eq!(open_changes(&db, &second)?, ["90 days"]);
    Ok(())
}
