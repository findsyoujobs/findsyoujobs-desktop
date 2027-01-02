use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Deadline};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::event::Event;
use findsyoujobs_store::{Store, StoreError};
use serde_json::{Value, json};
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

const SENT: i64 = 1_795_800_000_000;
const NOBODY: &str = "0190c7a2-0000-7000-8000-000000000000";

struct Opened {
    dispatcher: Dispatcher,
    store: Arc<Store>,
}

impl Opened {
    fn at(folder: &TempDir) -> Result<Self, Box<dyn Error>> {
        let store = Arc::new(Store::open(folder.path())?);
        let ctx = Ctx::new(
            PathBuf::new(),
            Arc::clone(&store),
            Arc::new(Clock::start(0)),
        )?;
        Self::with(ctx, store)
    }

    fn with(ctx: Ctx, store: Arc<Store>) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            dispatcher: Dispatcher::start(ACTIONS, || ctx)?,
            store,
        })
    }

    async fn run(&self, name: &str, input: Value) -> Result<Value, ErrorCode> {
        self.dispatcher
            .dispatch(name, input)
            .await
            .map_err(|error| error.code())
    }

    async fn log(&self, input: Value) -> Result<String, Box<dyn Error>> {
        let logged = self.dispatcher.dispatch("applications.add_manual", input);
        Ok(id(&logged.await?)?.to_owned())
    }

    async fn sql(&self, sql: &'static str) -> Result<(), StoreError> {
        self.store.write(move |db| Ok(db.execute_batch(sql)?)).await
    }

    async fn count(&self, sql: &'static str) -> Result<i64, StoreError> {
        self.store
            .read(move |db| Ok(db.query_row(sql, [], |row| row.get(0))?))
            .await
    }
}

fn id(application: &Value) -> Result<&str, &'static str> {
    application["card"]["id"].as_str().ok_or("no id")
}

fn tideline() -> Value {
    json!({
        "title": "Backend Engineer",
        "company": "Tideline Systems",
        "stage": "applied",
        "applied_at": SENT,
        "url": "https://careers.tideline.example/jobs/42?utm_source=mail#apply",
        "notes": "Rahul said the team is 4 people.",
    })
}

fn with(mut input: Value, field: &str, value: Value) -> Value {
    input[field] = value;
    input
}

fn without(mut input: Value, field: &str) -> Value {
    if let Some(fields) = input.as_object_mut() {
        fields.remove(field);
    }
    input
}

fn moves(application: &Value) -> Vec<(&str, Option<&str>, Option<&str>)> {
    application["history"]
        .as_array()
        .map(|events| {
            events
                .iter()
                .filter_map(|event| {
                    Some((
                        event["kind"].as_str()?,
                        event["from_stage"].as_str(),
                        event["to_stage"].as_str(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn r8_8_a_logged_application_is_listed_opens_whole_and_survives_a_restart() -> Outcome {
    let folder = TempDir::new()?;
    let app = Opened::at(&folder)?;
    assert_eq!(
        app.run("applications.list", json!({})).await,
        Ok(json!({ "applications": [] }))
    );
    let logged = app
        .dispatcher
        .dispatch("applications.add_manual", tideline());
    let logged = logged.await?;
    let id = id(&logged)?.to_owned();
    let at = logged["card"]["stage_since"].as_i64().ok_or("no time")?;
    assert!(at > 0);
    assert_eq!(
        logged,
        json!({
            "card": {
                "id": id,
                "job_id": logged["card"]["job_id"],
                "title": "Backend Engineer",
                "company": "Tideline Systems",
                "stage": "applied",
                "origin": "manual",
                "applied_at": SENT,
                "is_sent": true,
                "is_archived": false,
                "needs_user": false,
                "run_wants": null,
                "is_settled": false,
                "settled_at": null,
                "stage_since": at,
                "score": null,
                "resume": null,
                "form": null,
                "waits_for": null,
                "open_questions": 0,
                "news": null,
                "has_new_mail": false,
                "mail_to_answer": null,
            },
            "url": "https://careers.tideline.example/jobs/42",
            "location": "",
            "notes": "Rahul said the team is 4 people.",
            "history": [{
                "kind": "logged",
                "from_stage": null,
                "to_stage": "applied",
                "made_by": "user",
                "at": at,
                "mail": null,
                "form": null,
                "reply": null,
                "answer": null,
            }],
            "mails": [],
        })
    );
    app.run("applications.move", json!({ "id": id, "stage": "offer" }))
        .await
        .map_err(|code| code.to_string())?;
    let noted = app
        .run(
            "applications.update",
            json!({ "id": id, "notes": "Call Rahul." }),
        )
        .await
        .map_err(|code| code.to_string())?;
    drop(app);

    let again = Opened::at(&folder)?;
    assert_eq!(
        again.run("applications.get", json!({ "id": id })).await,
        Ok(noted.clone())
    );
    assert_eq!(
        again.run("applications.list", json!({})).await,
        Ok(json!({ "applications": [noted["card"]] }))
    );
    Ok(())
}

/// 1 row settles at the end of the 7 days of its last change, and the window hears of it at that moment.
#[tokio::test]
async fn r8_23_the_window_hears_of_each_row_that_settles_by_itself() -> Outcome {
    let folder = TempDir::new()?;
    let store = Arc::new(Store::open(folder.path())?);
    let (clock, seam) = Clock::seam(SENT, 0);
    let ctx = Ctx::new(PathBuf::new(), Arc::clone(&store), Arc::new(clock))?;
    let mut events = ctx.events.subscribe();
    let app = Opened::with(ctx, store)?;
    let settled = async || {
        let list = app.run("applications.list", json!({})).await;
        let list = list.map_err(|code| code.to_string())?;
        let cards = list["applications"].as_array().into_iter().flatten();
        let settled = cards.filter(|card| card["is_settled"] == true);
        let mut since: Vec<_> = settled
            .filter_map(|card| card["settled_at"].as_i64())
            .collect();
        since.sort_unstable();
        Ok::<_, Box<dyn Error>>(since)
    };
    let posting = |number: u8| {
        let url = format!("https://careers.tideline.example/jobs/{number}");
        let title = format!("Engineer {number}");
        with(with(tideline(), "url", json!(url)), "title", json!(title))
    };
    let day = Duration::from_hours(24);
    let id = app.log(posting(1)).await?;
    assert_eq!(settled().await?, [0_i64; 0]);
    seam.run(day);
    app.log(posting(2)).await?;
    let moved = json!({ "id": id, "stage": "interviewing" });
    app.run("applications.move", moved)
        .await
        .map_err(|code| code.to_string())?;
    seam.run(day);
    app.log(posting(3)).await?;
    assert_eq!(settled().await?, [0_i64; 0]);
    let day_8 = SENT + 8 * 86_400_000;

    for (wait, since) in [
        (day * 6, vec![day_8, day_8]),
        (day, vec![day_8, day_8, day_8 + 86_400_000]),
    ] {
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        seam.run(wait - Duration::from_millis(1));
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        assert!(events.try_recv().is_err(), "a row settled too early");
        seam.run(Duration::from_millis(1));
        let clock = Clock::start(0);
        let word = clock.within(Deadline::CANCEL_ABORT, events.recv()).await;
        assert!(matches!(word, Ok(Ok(Event::ApplicationsChanged))));
        assert_eq!(settled().await?, since);
    }
    Ok(())
}

#[tokio::test]
async fn a_logged_application_with_a_missing_or_impossible_field_is_refused_and_keeps_nothing()
-> Outcome {
    let folder = TempDir::new()?;
    let app = Opened::at(&folder)?;
    let tomorrow = Clock::start(0).now() + 86_400_000;
    for (input, code) in [
        (without(tideline(), "title"), ErrorCode::InvalidInput),
        (without(tideline(), "company"), ErrorCode::InvalidInput),
        (without(tideline(), "stage"), ErrorCode::InvalidInput),
        (without(tideline(), "applied_at"), ErrorCode::InvalidInput),
        (
            with(tideline(), "title", json!(" \n")),
            ErrorCode::InvalidInput,
        ),
        (
            with(tideline(), "company", json!("")),
            ErrorCode::InvalidInput,
        ),
        (
            with(tideline(), "stage", json!("ghosted")),
            ErrorCode::InvalidInput,
        ),
        (
            with(tideline(), "stage", json!("queued")),
            ErrorCode::InvalidInput,
        ),
        (
            with(tideline(), "stage", json!("seeking_referral")),
            ErrorCode::InvalidInput,
        ),
        (
            with(tideline(), "applied_at", json!(tomorrow)),
            ErrorCode::InvalidInput,
        ),
        (without(tideline(), "url"), ErrorCode::NoIdentity),
        (
            with(with(tideline(), "url", json!(" ")), "text", json!(" \n")),
            ErrorCode::NoIdentity,
        ),
        (
            with(tideline(), "url", json!("tideline careers")),
            ErrorCode::NotAWebLink,
        ),
        (
            with(tideline(), "url", json!("javascript:alert(1)")),
            ErrorCode::NotAWebLink,
        ),
    ] {
        assert_eq!(
            app.run("applications.add_manual", input.clone()).await,
            Err(code),
            "{input}"
        );
    }
    for table in [
        "SELECT count(*) FROM jobs",
        "SELECT count(*) FROM applications",
        "SELECT count(*) FROM application_events",
    ] {
        assert_eq!(app.count(table).await?, 0, "{table}");
    }
    Ok(())
}

#[tokio::test]
async fn r8_8_the_same_link_or_the_same_text_is_1_application() -> Outcome {
    let folder = TempDir::new()?;
    let app = Opened::at(&folder)?;
    app.log(tideline()).await?;
    let same_link = with(
        tideline(),
        "url",
        json!("https://careers.tideline.example/jobs/42/?ref=friend"),
    );
    assert_eq!(
        app.run("applications.add_manual", same_link).await,
        Err(ErrorCode::AlreadyTracked)
    );

    let pasted = with(
        without(tideline(), "url"),
        "text",
        json!("Backend Engineer. You own the ledger."),
    );
    app.log(pasted.clone()).await?;
    let same_words = with(
        pasted,
        "text",
        json!("backend engineer\n\nYou own the ledger"),
    );
    assert_eq!(
        app.run("applications.add_manual", same_words).await,
        Err(ErrorCode::AlreadyTracked)
    );
    assert_eq!(app.count("SELECT count(*) FROM applications").await?, 2);
    Ok(())
}

#[tokio::test]
async fn an_application_for_a_job_a_scan_found_links_to_it_and_shows_the_jobs_own_words() -> Outcome
{
    let folder = TempDir::new()?;
    let app = Opened::at(&folder)?;
    app.sql(
        "INSERT INTO jobs (id, canonical_url, title, company, location_text, source, origin, ingested_at, feed_since)
        VALUES ('job-1', 'https://careers.tideline.example/jobs/42', 'Backend Engineer II', 'Tideline', 'Pune', 'lever', 'scan', 0, 0)",
    )
    .await?;
    let logged = app
        .run("applications.add_manual", tideline())
        .await
        .map_err(|code| code.to_string())?;
    assert_eq!(logged["card"]["title"], "Backend Engineer II");
    assert_eq!(logged["card"]["company"], "Tideline");
    assert_eq!(logged["location"], "Pune");
    assert_eq!(
        app.count("SELECT count(*) FROM applications WHERE job_id = 'job-1'")
            .await?,
        1
    );
    assert_eq!(app.count("SELECT count(*) FROM jobs").await?, 1);
    Ok(())
}

#[tokio::test]
async fn r8_4_a_move_writes_1_event_and_only_the_first_into_applied_stamps_the_date() -> Outcome {
    let folder = TempDir::new()?;
    let store = Arc::new(Store::open(folder.path())?);
    let (clock, time) = Clock::seam(1_000_000, 0);
    let ctx = Ctx::new(PathBuf::new(), Arc::clone(&store), Arc::new(clock))?;
    let app = Opened::with(ctx, store)?;
    app.sql(
        "INSERT INTO jobs (id, content_hash, title, source, origin, ingested_at, feed_since)
        VALUES ('job-1', 'hash', 'Engineer', 'lever', 'scan', 0, 0);
        INSERT INTO applications (id, job_id, stage, origin) VALUES ('app-1', 'job-1', 'queued', 'discovered');
        INSERT INTO application_events (id, application_id, kind, to_stage, made_by, created_at)
        VALUES ('event-1', 'app-1', 'stage_change', 'queued', 'app', 0);",
    )
    .await?;
    let mut stamps = Vec::new();
    for stage in [
        "seeking_referral",
        "applied",
        "applied",
        "interviewing",
        "applied",
    ] {
        let moved = app
            .run(
                "applications.move",
                json!({ "id": "app-1", "stage": stage }),
            )
            .await
            .map_err(|code| code.to_string())?;
        stamps.push(moved["card"]["applied_at"].as_i64());
        time.run(Duration::from_secs(60));
    }
    let first = Some(1_060_000);
    assert_eq!(stamps, [None, first, first, first, first]);
    let kept = app
        .run("applications.get", json!({ "id": "app-1" }))
        .await
        .map_err(|code| code.to_string())?;
    assert_eq!(
        moves(&kept),
        [
            ("stage_change", Some("interviewing"), Some("applied")),
            ("stage_change", Some("applied"), Some("interviewing")),
            ("stage_change", Some("seeking_referral"), Some("applied")),
            ("stage_change", Some("queued"), Some("seeking_referral")),
            ("stage_change", None, Some("queued")),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_change_made_after_the_clock_was_set_back_still_comes_first_in_the_history() -> Outcome {
    let folder = TempDir::new()?;
    let store = Arc::new(Store::open(folder.path())?);
    let (clock, time) = Clock::seam(SENT + 1_000, 0);
    let ctx = Ctx::new(PathBuf::new(), Arc::clone(&store), Arc::new(clock))?;
    let app = Opened::with(ctx, store)?;
    let id = app.log(tideline()).await?;
    for stage in ["interviewing", "rejected"] {
        time.move_wall(-86_400_000);
        app.run("applications.move", json!({ "id": id, "stage": stage }))
            .await
            .map_err(|code| code.to_string())?;
    }
    let kept = app
        .run("applications.get", json!({ "id": id }))
        .await
        .map_err(|code| code.to_string())?;
    assert_eq!(kept["card"]["stage"], "rejected");
    assert_eq!(
        moves(&kept),
        [
            ("stage_change", Some("interviewing"), Some("rejected")),
            ("stage_change", Some("applied"), Some("interviewing")),
            ("logged", None, Some("applied")),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_stage_that_does_not_exist_and_an_application_that_is_gone_change_nothing() -> Outcome {
    let folder = TempDir::new()?;
    let app = Opened::at(&folder)?;
    let id = app.log(tideline()).await?;
    let before = app.run("applications.get", json!({ "id": id })).await;
    for stage in [json!("ghosted"), json!(""), json!("Offer"), json!(null)] {
        assert_eq!(
            app.run("applications.move", json!({ "id": id, "stage": stage }))
                .await,
            Err(ErrorCode::InvalidInput),
            "{stage}"
        );
    }
    assert_eq!(
        app.run("applications.get", json!({ "id": id })).await,
        before
    );

    app.sql("DELETE FROM applications").await?;
    for (action, input) in [
        ("applications.get", json!({ "id": id })),
        ("applications.move", json!({ "id": id, "stage": "offer" })),
        (
            "applications.update",
            json!({ "id": id, "notes": "Call Rahul." }),
        ),
        (
            "applications.update",
            json!({ "id": NOBODY, "notes": "Call Rahul." }),
        ),
    ] {
        assert_eq!(
            app.run(action, input).await,
            Err(ErrorCode::UnknownApplication),
            "{action}"
        );
    }
    assert_eq!(
        app.count("SELECT count(*) FROM application_events").await?,
        0
    );
    Ok(())
}

#[tokio::test]
async fn r8_5_notes_typed_in_a_row_are_1_event_and_a_note_after_a_move_is_another() -> Outcome {
    let folder = TempDir::new()?;
    let app = Opened::at(&folder)?;
    let id = app.log(tideline()).await?;
    let note = |notes: &str| app.run("applications.update", json!({ "id": id, "notes": notes }));
    for typed in ["C", "Ca", "Call Rahul.", "Call Rahul."] {
        note(typed).await.map_err(|code| code.to_string())?;
    }
    app.run(
        "applications.move",
        json!({ "id": id, "stage": "interviewing" }),
    )
    .await
    .map_err(|code| code.to_string())?;
    let same = note("Call Rahul.").await.map_err(|code| code.to_string())?;
    assert_eq!(moves(&same).len(), 3);
    let kept = note("").await.map_err(|code| code.to_string())?;
    assert_eq!(kept["notes"], "");
    assert_eq!(
        moves(&kept),
        [
            ("notes", None, None),
            ("stage_change", Some("applied"), Some("interviewing")),
            ("notes", None, None),
            ("logged", None, Some("applied")),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_move_whose_history_row_can_not_be_written_leaves_the_stage_as_it_was() -> Outcome {
    let folder = TempDir::new()?;
    let app = Opened::at(&folder)?;
    let id = app.log(tideline()).await?;
    let before = app.run("applications.get", json!({ "id": id })).await;
    app.sql(
        "CREATE TRIGGER broken BEFORE INSERT ON application_events
        BEGIN SELECT RAISE(ABORT, 'the disk is full'); END",
    )
    .await?;
    for (action, input) in [
        ("applications.move", json!({ "id": id, "stage": "offer" })),
        (
            "applications.update",
            json!({ "id": id, "notes": "Call Rahul." }),
        ),
        (
            "applications.add_manual",
            with(tideline(), "url", json!("https://northwind.example/7")),
        ),
    ] {
        assert_eq!(
            app.run(action, input).await,
            Err(ErrorCode::StoreFailed),
            "{action}"
        );
    }
    drop(app);
    let again = Opened::at(&folder)?;
    assert_eq!(
        again.run("applications.get", json!({ "id": id })).await,
        before
    );
    assert_eq!(again.count("SELECT count(*) FROM jobs").await?, 1);
    Ok(())
}

#[expect(
    clippy::panic,
    reason = "the test stops the store between a change and its commit"
)]
fn stop() {
    panic!("the app died before the commit")
}

#[tokio::test]
async fn a_core_that_stops_between_the_change_and_its_commit_keeps_neither() -> Outcome {
    let folder = TempDir::new()?;
    let app = Opened::at(&folder)?;
    let id = app.log(tideline()).await?;
    let before = app.run("applications.get", json!({ "id": id })).await;
    app.store.before_commit(|_| stop())?;
    assert_eq!(
        app.run("applications.move", json!({ "id": id, "stage": "offer" }))
            .await,
        Err(ErrorCode::StorePanicked)
    );
    drop(app);
    let again = Opened::at(&folder)?;
    assert_eq!(
        again.run("applications.get", json!({ "id": id })).await,
        before
    );
    Ok(())
}

#[tokio::test]
async fn the_list_puts_the_application_that_moved_last_first() -> Outcome {
    let folder = TempDir::new()?;
    let app = Opened::at(&folder)?;
    let first = app.log(tideline()).await?;
    let second = app
        .log(with(
            tideline(),
            "url",
            json!("https://northwind.example/7"),
        ))
        .await?;
    let order = async || {
        let list = app.run("applications.list", json!({})).await;
        let list = list.map_err(|code| code.to_string())?;
        let ids = list["applications"].as_array().ok_or("no list")?.iter();
        Ok::<_, Box<dyn Error>>(
            ids.filter_map(|card| card["id"].as_str().map(str::to_owned))
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(order().await?, [second.clone(), first.clone()]);
    app.run(
        "applications.move",
        json!({ "id": first, "stage": "offer" }),
    )
    .await
    .map_err(|code| code.to_string())?;
    app.run("applications.update", json!({ "id": second, "notes": "x" }))
        .await
        .map_err(|code| code.to_string())?;
    assert_eq!(order().await?, [first, second]);
    Ok(())
}

#[tokio::test]
async fn a_link_with_no_scheme_is_the_same_posting_as_the_whole_link() -> Outcome {
    let folder = TempDir::new()?;
    let app = Opened::at(&folder)?;
    let bare = with(
        tideline(),
        "url",
        json!("careers.tideline.example/jobs/42?utm_source=mail"),
    );
    let logged = app.dispatcher.dispatch("applications.add_manual", bare);
    let logged = logged.await?;
    assert_eq!(logged["url"], "https://careers.tideline.example/jobs/42");
    assert_eq!(
        app.run("applications.add_manual", tideline()).await,
        Err(ErrorCode::AlreadyTracked)
    );
    Ok(())
}

#[tokio::test]
async fn an_application_the_candidate_sent_and_logged_is_archived_and_never_removed() -> Outcome {
    let folder = TempDir::new()?;
    let app = Opened::at(&folder)?;
    let id = app.log(tideline()).await?;
    let refused = app.run("applications.remove", json!({ "id": id })).await;
    assert_eq!(refused, Err(ErrorCode::AlreadySent));
    let archive = json!({ "id": id });
    let archived = app.dispatcher.dispatch("applications.archive", archive);
    let archived = archived.await?;
    assert_eq!(archived["card"]["is_archived"], true);
    let nobody = json!({ "id": NOBODY });
    for action in [
        "applications.remove",
        "applications.archive",
        "applications.restore",
    ] {
        assert_eq!(
            app.run(action, nobody.clone()).await,
            Err(ErrorCode::UnknownApplication),
            "{action}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn r8_23_the_mark_settles_a_row_in_the_list_and_a_later_change_brings_it_back() -> Outcome {
    let folder = TempDir::new()?;
    let app = Opened::at(&folder)?;
    let id = app.log(tideline()).await?;
    let listed = async || {
        let list = app.run("applications.list", json!({})).await?;
        let card = &list["applications"][0];
        assert_eq!(card["settled_at"].is_i64(), card["is_settled"] == true);
        Ok::<_, ErrorCode>(card["is_settled"].clone())
    };
    let mark = |is_settled: bool| json!({ "id": id, "is_settled": is_settled });
    assert_eq!(listed().await, Ok(json!(false)));
    let marked = app.run("applications.set_settled", mark(true)).await;
    let card = marked.map_err(|code| format!("{code:?}"))?["card"].clone();
    assert_eq!(
        (&card["is_settled"], &card["stage"]),
        (&json!(true), &json!("applied"))
    );
    assert_eq!(listed().await, Ok(json!(true)));
    app.sql("UPDATE applications SET settled_at = settled_at - 1")
        .await?;
    let moved = json!({ "id": id, "stage": "interviewing" });
    let moved = app.dispatcher.dispatch("applications.move", moved).await?;
    assert_eq!(moved["card"]["is_settled"], false);
    app.sql("UPDATE application_events SET created_at = created_at - 7 * 86400000")
        .await?;
    assert_eq!(listed().await, Ok(json!(true)));
    let back = app
        .dispatcher
        .dispatch("applications.set_settled", mark(false));
    assert_eq!(back.await?["card"]["is_settled"], false);
    let nobody = json!({ "id": NOBODY, "is_settled": true });
    let refused = app.run("applications.set_settled", nobody).await;
    assert_eq!(refused, Err(ErrorCode::UnknownApplication));
    Ok(())
}
