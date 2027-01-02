//! What an application needs now, read from its newest try to send its form, and what the candidate's
//! answers do.

mod answers;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_store::applications::{self, Stage};
use findsyoujobs_store::apply::{self, AnswerState, End, Source, Status};
use findsyoujobs_store::jobs::{self, ManualJob};
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::people::{self, Answer, AskKind, Found, Role};
use findsyoujobs_store::{Connection, Store, StoreError};
use serde_json::{Value, json};
use tempfile::TempDir;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const FORM: &str = "https://jobs.example/form";
const PAPER: &str = "paper for Kelpie Pay";

struct Opened {
    dispatcher: Dispatcher,
    ctx: Ctx,
    store: Arc<Store>,
    id: String,
    _folder: TempDir,
}

fn ran(
    db: &Connection,
    id: &str,
    status: Status,
    code: Option<&str>,
    at: i64,
) -> Result<(), StoreError> {
    let run = started(db, id, at)?;
    if matches!(status, Status::Submitted | Status::Unconfirmed) {
        apply::submitting(db, &run, at, true)?;
    }
    ended(db, &run, status, code, at + 1)
}

fn started(db: &Connection, id: &str, at: i64) -> Result<String, StoreError> {
    let run = apply::start(db, id, "an-operation", PAPER, FORM, true, at)?;
    run.ok_or_else(|| StoreError::Panicked("an earlier run has clicked Submit".to_owned()))
}

fn ended(
    db: &Connection,
    run: &str,
    status: Status,
    code: Option<&str>,
    at: i64,
) -> Result<(), StoreError> {
    let end = End {
        status,
        code: code.map(str::to_owned),
        detail: String::new(),
        final_url: String::new(),
        evidence_from: None,
        evidence: String::new(),
    };
    apply::end(db, run, &end, at).map(drop)
}

/// An application to `company` whose tailored resume is written.
fn queued(db: &Connection, company: &str) -> Result<Option<String>, StoreError> {
    let job = ManualJob {
        canonical_url: Some(format!("{FORM}?for={company}")),
        content_hash: None,
        fingerprint: None,
        title: "Engineer".to_owned(),
        company: company.to_owned(),
        description: String::new(),
        search_text: String::new(),
        role_key: None,
    };
    let job = jobs::find_or_insert(db, &job, 1)?;
    let id = applications::start(db, &job, RequestedBy::User, 1)?;
    db.execute(
        "INSERT INTO documents (id, application_id, operation_id, markdown, model,
            resume_markdown, resume_version, created_at)
        VALUES ('paper for ' || ?1, ?2, 'tailored for ' || ?1, '# Asha', 'a-model', '# Asha', 1, 1)",
        (company, &id),
    )?;
    Ok(id)
}

impl Opened {
    async fn queued() -> Outcome<Self> {
        let folder = TempDir::new()?;
        let store = Arc::new(Store::open(folder.path())?);
        let ctx = Ctx::new(
            PathBuf::new(),
            Arc::clone(&store),
            Arc::new(Clock::start(0)),
        )?;
        let id = store.write(|db| queued(db, "Kelpie Pay")).await?;
        let id = id.ok_or("no application")?;
        Ok(Self {
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            ctx,
            store,
            id,
            _folder: folder,
        })
    }

    async fn write(
        &self,
        change: impl FnOnce(&Connection, &str) -> Result<(), StoreError> + Send + 'static,
    ) -> Outcome {
        let id = self.id.clone();
        Ok(self.store.write(move |db| change(db, &id)).await?)
    }

    async fn application(&self) -> Outcome<Value> {
        let input = json!({ "id": self.id });
        Ok(self.dispatcher.dispatch("applications.get", input).await?)
    }

    /// Nothing changed about it since 1970. So it is settled, unless it needs the candidate, who settles it by hand.
    async fn stands_after_years(&self, needs: bool) -> Outcome {
        let card = self.application().await?["card"].clone();
        assert_eq!(
            [&card["needs_user"], &card["is_settled"]],
            [&json!(needs), &json!(!needs)],
            "{card}"
        );
        let mark = json!({ "id": self.id, "is_settled": true });
        let marked = self.dispatcher.dispatch("applications.set_settled", mark);
        assert_eq!(marked.await?["card"]["is_settled"], true);
        Ok(())
    }

    async fn form(&self) -> Outcome<Value> {
        Ok(self.application().await?["card"]["form"].clone())
    }
}

#[tokio::test]
async fn each_end_of_a_run_says_what_the_application_needs() -> Outcome {
    for (status, code, form) in [
        (Status::Blocked, Some("captcha_shown"), json!("captcha")),
        (
            Status::Blocked,
            Some("email_code_needed"),
            json!("email_code"),
        ),
        (Status::Blocked, Some("account_needed"), json!("account")),
        (Status::Blocked, Some("file_needed"), json!("file")),
        (Status::Failed, Some("posting_closed"), json!("closed")),
        (Status::Failed, Some("form_stuck"), json!("not_sent")),
        (
            Status::Failed,
            Some("stopped_before_submit"),
            json!("tested"),
        ),
        (
            Status::NotSubmitted,
            Some("submit_refused"),
            json!("not_sent"),
        ),
        (Status::Interrupted, None, json!("not_sent")),
        (Status::Cancelled, Some("cancelled"), json!("stopped")),
        (
            Status::Unconfirmed,
            Some("submit_unconfirmed"),
            json!("unconfirmed"),
        ),
        (
            Status::WaitingForUser,
            Some("needs_answer"),
            json!("not_sent"),
        ),
        (Status::Submitted, None, Value::Null),
        (Status::AlreadyApplied, None, Value::Null),
    ] {
        let app = Opened::queued().await?;
        assert_eq!(app.form().await?, Value::Null, "before any run");
        app.write(move |db, id| ran(db, id, status, code, 2))
            .await?;
        assert_eq!(app.form().await?, form, "{status} {code:?}");
        let needs = !form.is_null() && form != "stopped" && form != "tested";
        app.stands_after_years(needs).await?;
    }
    Ok(())
}

#[tokio::test]
async fn r8_23_a_resume_that_nobody_wrote_needs_the_candidate_until_they_put_the_card_away()
-> Outcome {
    let app = Opened::queued().await?;
    app.stands_after_years(false).await?;
    let app = Opened::queued().await?;
    app.write(|db, id| {
        db.execute("DELETE FROM documents", [])?;
        db.execute(
            "INSERT INTO operations (id, kind, state, requested_by, application_id, created_at, finished_at)
            VALUES ('a-tailoring', 'tailor', 'failed', 'user', ?1, 1, 2)",
            [id],
        )?;
        Ok(())
    })
    .await?;
    app.stands_after_years(true).await?;
    app.write(|db, id| {
        Ok(db
            .execute(
                "UPDATE applications SET archived_at = 3 WHERE id = ?1",
                [id],
            )
            .map(drop)?)
    })
    .await?;
    assert_eq!(app.application().await?["card"]["needs_user"], false);
    Ok(())
}

#[tokio::test]
async fn r8_23_a_form_or_a_resume_that_waits_for_a_model_needs_the_candidate_only_if_no_time_ends_the_wait()
-> Outcome {
    let in_2100 = Some(4_102_444_800_000_i64);
    let reasons = [
        ("rate_limited", in_2100, false),
        ("auth_failed", in_2100, true),
        ("spend_limit_day", in_2100, true),
        ("spend_limit_month", in_2100, true),
        ("extra_usage_off", in_2100, true),
        ("credits_out", None, true),
    ];
    let waits = ["apply", "tailor"].map(|kind| reasons.map(|reason| (kind, reason)));
    for (kind, (reason, until, needs)) in waits.into_iter().flatten() {
        let app = Opened::queued().await?;
        app.write(move |db, id| {
            db.execute(
                "INSERT INTO llm_holds (id, provider, reason, detail, until_at, wait_ms, created_at)
                VALUES ('a-hold', iif(?1 LIKE 'spend%', NULL, 'openrouter'), ?1, '', ?2, ?2, 1)",
                (reason, until),
            )?;
            db.execute(
                "INSERT INTO operations (id, kind, state, requested_by, application_id, created_at, hold_id)
                VALUES ('an-operation', ?2, 'waiting', 'user', ?1, 1, 'a-hold')",
                (id, kind),
            )?;
            Ok(())
        })
        .await?;
        let card = app.application().await?["card"].clone();
        assert_eq!(card["needs_user"], needs, "{kind} {reason}");
        assert_eq!(card["waits_for"]["needs_user"], needs, "{kind} {reason}");
        assert_eq!(card["is_settled"], false, "{kind} {reason}");
    }
    Ok(())
}

#[tokio::test]
async fn r8_23_a_hold_that_begins_after_the_mark_brings_the_row_back_and_one_from_before_it_does_not()
-> Outcome {
    for needed_before in [false, true] {
        let app = Opened::queued().await?;
        app.write(move |db, id| {
            db.execute_batch(
                "INSERT INTO llm_holds (id, provider, reason, detail, created_at)
                VALUES ('a-hold', 'openrouter', 'credits_out', '', 1)",
            )?;
            db.execute(
                "INSERT INTO operations (id, kind, state, requested_by, application_id, created_at)
                VALUES ('an-operation', 'apply', 'running', 'user', ?1, 1)",
                [id],
            )?;
            Ok(())
        })
        .await?;
        let stops = async || {
            app.write(|db, _| {
                Ok(db.execute_batch(
                    "UPDATE operations SET state = 'waiting', hold_id = 'a-hold'
                    WHERE id = 'an-operation'",
                )?)
            })
            .await
        };
        if needed_before {
            stops().await?;
        }
        let mark = json!({ "id": app.id, "is_settled": true });
        let marked = app.dispatcher.dispatch("applications.set_settled", mark);
        assert_eq!(marked.await?["card"]["is_settled"], true);
        stops().await?;
        let card = app.application().await?["card"].clone();
        assert_eq!(card["needs_user"], true);
        assert_eq!(card["is_settled"], needed_before);
    }
    Ok(())
}

#[tokio::test]
async fn r8_23_a_mark_settles_a_row_whose_last_change_has_a_date_in_the_future() -> Outcome {
    let app = Opened::queued().await?;
    let in_2100 = 4_102_444_800_000_i64;
    app.write(move |db, id| {
        applications::change_stage(db, id, Stage::Applied, RequestedBy::User, in_2100)
    })
    .await?;
    let mark = json!({ "id": app.id, "is_settled": true });
    let marked = app.dispatcher.dispatch("applications.set_settled", mark);
    assert_eq!(marked.await?["card"]["is_settled"], true);
    Ok(())
}

#[tokio::test]
async fn r8_23_a_mail_to_answer_needs_the_candidate_until_they_see_it() -> Outcome {
    for (kind, needs) in [
        ("interview", true),
        ("assessment", true),
        ("offer", true),
        ("confirmation", false),
        ("rejection", false),
        ("verification", false),
        ("unknown", false),
    ] {
        let app = Opened::queued().await?;
        app.write(move |db, id| {
            let mail = "00000000-0001-7000-8000-000000000001";
            db.execute(
                "INSERT INTO mails (id, folder, server_id, sender, sender_name, subject, received_at, kind, sorted_by)
                VALUES (?1, 'inbox', '1', 'hr@kelpie.example', 'HR', 'Hello', 1, ?2, 'rule')",
                (mail, kind),
            )?;
            db.execute(
                "INSERT INTO mail_applications (mail_id, application_id, rule) VALUES (?1, ?2, 'domain')",
                (mail, id),
            )?;
            applications::change_stage(db, id, Stage::Applied, RequestedBy::User, 5)
        })
        .await?;
        app.stands_after_years(needs).await?;
        let card = app.application().await?["card"].clone();
        let to_answer = if needs { json!(kind) } else { Value::Null };
        assert_eq!(card["mail_to_answer"], to_answer);
        app.write(|db, id| {
            applications::change_stage(db, id, Stage::Rejected, RequestedBy::User, 6)
        })
        .await?;
        assert_eq!(
            app.application().await?["card"]["needs_user"],
            false,
            "{kind}"
        );
        app.write(|db, id| {
            applications::change_stage(db, id, Stage::Applied, RequestedBy::User, 7)
        })
        .await?;
        let input = json!({ "id": app.id });
        app.dispatcher.dispatch("mail.seen", input).await?;
        assert_eq!(
            app.application().await?["card"]["needs_user"],
            false,
            "{kind}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_form_that_went_out_by_hand_needs_nothing_wherever_its_card_stands() -> Outcome {
    let app = Opened::queued().await?;
    app.write(|db, id| {
        ran(db, id, Status::Blocked, Some("captcha_shown"), 2)?;
        applications::change_stage(db, id, Stage::Applied, RequestedBy::User, 5)?;
        applications::change_stage(db, id, Stage::Queued, RequestedBy::User, 6)
    })
    .await?;
    let application = app.application().await?;
    assert_eq!(application["card"]["is_sent"], true);
    assert_eq!(application["card"]["form"], Value::Null);
    Ok(())
}

#[tokio::test]
async fn the_newest_of_2_stops_is_what_the_application_needs_and_the_history_keeps_both() -> Outcome
{
    let app = Opened::queued().await?;
    app.write(|db, id| {
        ran(db, id, Status::Blocked, Some("captcha_shown"), 2)?;
        applications::write_notes(db, id, "Try again", RequestedBy::User, 5)?;
        ran(db, id, Status::Blocked, Some("email_code_needed"), 6)
    })
    .await?;
    let application = app.application().await?;
    assert_eq!(application["card"]["form"], "email_code");
    let history = application["history"].as_array().ok_or("no history")?;
    let rows: Vec<_> = history
        .iter()
        .map(|event| (&event["kind"], &event["form"]["code"], &event["at"]))
        .collect();
    let none = Value::Null;
    assert_eq!(
        rows,
        [
            (&json!("form_tried"), &json!("email_code_needed"), &json!(7)),
            (&json!("notes"), &none, &json!(5)),
            (&json!("form_tried"), &json!("captcha_shown"), &json!(3)),
            (&json!("started"), &none, &json!(1)),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn r12_23_a_reply_to_an_ask_is_1_row_of_the_history_at_the_time_the_app_read_it() -> Outcome {
    let app = Opened::queued().await?;
    app.write(|db, id| {
        ran(db, id, Status::Blocked, Some("captcha_shown"), 2)?;
        let rhea = Found {
            handle: "rhea".to_owned(),
            name: "Rhea N.".to_owned(),
            headline: String::new(),
            place: String::new(),
            degree: Some(1),
            role: Role::Peer,
            is_invited: true,
        };
        people::want(db, id, 1)?;
        people::found(db, id, &[rhea], 1)?;
        for person in people::people(db)? {
            people::queue(db, id, &person.contact_id, AskKind::Message, "Hi Rhea", 1)?;
            people::reply(db, &person.contact_id, "Happy to refer you.", 4)?;
        }
        for ask in people::asks(db)? {
            people::sending(db, &ask.id, &["messages"], 2)?;
            people::sent(db, &ask.id, 2)?;
        }
        for reply in people::replies(db)? {
            people::answer(db, &reply.id, Answer::Yes)?;
        }
        applications::write_notes(db, id, "Write back to Rhea", RequestedBy::User, 5)
    })
    .await?;
    let application = app.application().await?;
    let history = application["history"].as_array().ok_or("no history")?;
    let rows: Vec<_> = history
        .iter()
        .map(|event| (event["kind"].as_str(), event["at"].as_i64()))
        .collect();
    assert_eq!(
        rows,
        [
            (Some("notes"), Some(5)),
            (Some("person_replied"), Some(4)),
            (Some("form_tried"), Some(3)),
            (Some("started"), Some(1)),
        ]
    );
    assert_eq!(
        history[1]["reply"],
        json!({ "name": "Rhea N.", "quote": "Happy to refer you.", "answer": "yes" })
    );
    assert_eq!(history[0]["reply"], Value::Null);
    Ok(())
}

#[tokio::test]
async fn r11_38_the_history_says_what_the_form_that_went_out_said_of_a_referral() -> Outcome {
    let app = Opened::queued().await?;
    app.write(|db, id| {
        for (at, status) in [(2, Status::Failed), (12, Status::Submitted)] {
            let run = started(db, id, at)?;
            let labels = [
                ("Email", Source::Applicant, "asha@example.com"),
                ("Were you referred?", Source::Referral, "Yes"),
                ("By whom?", Source::Referral, "Mira K."),
            ];
            let answers = (0..)
                .zip(labels)
                .map(|(position, (label, source, answer))| apply::Answer {
                    page: 1,
                    position,
                    section: String::new(),
                    label: label.to_owned(),
                    required: true,
                    source,
                    answer: answer.to_owned(),
                    state: AnswerState::Filled,
                    filled_at: Some(at),
                });
            apply::write_answers(db, &run, &answers.collect::<Vec<_>>())?;
            if status == Status::Submitted {
                apply::submitting(db, &run, at + 1, true)?;
            }
            ended(db, &run, status, None, at + 2)?;
        }
        Ok(())
    })
    .await?;
    let application = app.application().await?;
    let history = application["history"].as_array().ok_or("no history")?;
    let rows: Vec<_> = history
        .iter()
        .map(|event| {
            let answer = &event["answer"];
            (
                &event["kind"],
                &event["at"],
                &answer["question"],
                &answer["answer"],
            )
        })
        .collect();
    let none = Value::Null;
    assert_eq!(
        rows,
        [
            (&json!("stage_change"), &json!(14), &none, &none),
            (&json!("form_tried"), &json!(14), &none, &none),
            (
                &json!("referral_answered"),
                &json!(13),
                &json!("By whom?"),
                &json!("Mira K.")
            ),
            (
                &json!("referral_answered"),
                &json!(13),
                &json!("Were you referred?"),
                &json!("Yes")
            ),
            (&json!("form_tried"), &json!(4), &none, &none),
            (&json!("started"), &json!(1), &none, &none),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_form_on_its_way_needs_nothing_and_its_open_try_is_no_history_yet() -> Outcome {
    let app = Opened::queued().await?;
    app.write(|db, id| {
        ran(db, id, Status::Blocked, Some("captcha_shown"), 2)?;
        apply::start(db, id, "another-operation", PAPER, FORM, true, 4)?;
        db.execute(
            "INSERT INTO operations (id, kind, state, requested_by, application_id, created_at)
            VALUES ('another-operation', 'apply', 'running', 'user', ?1, 4)",
            [id],
        )?;
        Ok(())
    })
    .await?;
    let application = app.application().await?;
    assert_eq!(application["card"]["form"], "filling");
    assert_eq!(application["history"].as_array().map(Vec::len), Some(2));
    Ok(())
}

#[tokio::test]
async fn a_form_that_waits_for_a_model_provider_says_what_it_waits_for() -> Outcome {
    let app = Opened::queued().await?;
    app.write(|db, id| {
        apply::start(db, id, "an-operation", PAPER, FORM, true, 4)?;
        db.execute_batch(
            "INSERT INTO llm_holds (id, provider, reason, detail, until_at, wait_ms, created_at)
            VALUES ('a-hold', 'openrouter', 'rate_limited', '429 Too many requests.', 9, 5, 4)",
        )?;
        db.execute(
            "INSERT INTO operations (id, kind, state, requested_by, application_id, created_at,
                hold_id) VALUES ('an-operation', 'apply', 'waiting', 'user', ?1, 4, 'a-hold')",
            [id],
        )?;
        Ok(())
    })
    .await?;
    let card = app.application().await?["card"].clone();
    assert_eq!(card["form"], "filling");
    assert_eq!(card["waits_for"]["reason"], "rate_limited");
    assert_eq!(card["waits_for"]["until"], 9);
    let listed = app.dispatcher.dispatch("applications.list", json!({}));
    assert_eq!(
        listed.await?["applications"][0]["waits_for"],
        card["waits_for"]
    );
    Ok(())
}

#[tokio::test]
async fn an_application_the_candidate_moved_on_needs_nothing_for_its_form() -> Outcome {
    for (stage, form) in [
        (Stage::SeekingReferral, json!("captcha")),
        (Stage::Applied, Value::Null),
        (Stage::Interviewing, Value::Null),
        (Stage::Rejected, Value::Null),
    ] {
        let app = Opened::queued().await?;
        app.write(move |db, id| {
            ran(db, id, Status::Blocked, Some("captcha_shown"), 2)?;
            applications::change_stage(db, id, stage, RequestedBy::User, 5)
        })
        .await?;
        assert_eq!(app.form().await?, form, "{stage}");
    }
    Ok(())
}

#[tokio::test]
async fn a_posting_the_board_closed_says_so_before_any_try_and_after_a_stop() -> Outcome {
    for is_tried in [false, true] {
        let app = Opened::queued().await?;
        app.write(move |db, id| {
            if is_tried {
                ran(db, id, Status::Blocked, Some("captcha_shown"), 2)?;
            }
            db.execute_batch("UPDATE jobs SET closed_at = 9")?;
            Ok(())
        })
        .await?;
        assert_eq!(app.form().await?, "closed", "{is_tried}");
    }
    let app = Opened::queued().await?;
    app.write(|db, id| {
        ran(db, id, Status::Unconfirmed, Some("submit_unconfirmed"), 2)?;
        db.execute_batch("UPDATE jobs SET closed_at = 9")?;
        Ok(())
    })
    .await?;
    assert_eq!(app.form().await?, "unconfirmed", "it may have gone out");
    Ok(())
}
