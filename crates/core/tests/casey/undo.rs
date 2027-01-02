use std::future::Future;
use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::task::{Context, Waker};

use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_store::Connection;
use futures_util::future::join;
use serde_json::{Value, json};

use super::change::{changed, holds, undo};
use super::{App, Outcome, code};

/// 1 action of Casey's whose change has an undo, and what the app shows of it.
struct Case {
    tool: &'static str,
    args: Value,
    reads: (&'static str, Value),
    part: fn(&Value) -> Value,
}

impl Case {
    fn new(tool: &'static str, args: Value, reads: (&'static str, Value)) -> Self {
        let part = Value::clone;
        Self {
            tool,
            args,
            reads,
            part,
        }
    }

    /// Only this part of what the app shows goes back. The history of an application keeps each change.
    fn part(self, part: fn(&Value) -> Value) -> Self {
        Self { part, ..self }
    }

    async fn now(&self, app: &App) -> Outcome<Value> {
        let (action, input) = &self.reads;
        Ok((self.part)(&app.call(action, input.clone()).await?))
    }
}

fn every_model() -> Case {
    let to = json!({ "provider": "openrouter", "model": "another-model" });
    let reads = ("llm.routes.get", json!({}));
    Case::new("llm.routes.set_all", to, reads).part(|read| read["routes"].clone())
}

/// A change of the plan takes away the limit that the user set by hand, so its undo is 2 calls.
async fn plan_and_limit(app: &App) -> Outcome<Case> {
    let by_hand = json!({ "limit": { "meter": "invites", "span": "day", "most": 5 } });
    app.call("people.set", by_hand).await?;
    let to = json!({ "membership": "premium" });
    Ok(Case::new("people.set", to, ("people.get", json!({}))))
}

async fn cases(app: &App) -> Outcome<Vec<Case>> {
    let job = json!({ "id": app.job("Data-engineer").await? });
    let sent = json!({ "id": app.application("Analyst").await? });
    let with = |one: &Value, name: &str, value: Value| {
        let mut one = one.clone();
        one[name] = value;
        one
    };
    let board = |read: &Value| {
        let card = &read["card"];
        let marks = [&card["is_archived"], &card["is_settled"]];
        json!([card["stage"], marks, read["notes"]])
    };
    let of_sent =
        |tool, args| Case::new(tool, args, ("applications.get", sent.clone())).part(board);
    let of_job = |tool, args| {
        let shown = |read: &Value| json!([read["trashed_at"].is_null(), read["referrer"]]);
        Case::new(tool, args, ("jobs.get", job.clone())).part(shown)
    };
    let mira = json!({ "name": "Mira K.", "contact": "", "may_name": false });
    Ok(vec![
        Case::new(
            "settings.update",
            json!({ "theme": "dark", "spend_limit_day_usd": 5.0 }),
            ("settings.get", json!({})),
        ),
        Case::new(
            "prefs.save",
            json!({ "titles": ["Analyst"], "freshness_days": 30 }),
            ("prefs.get", json!({})),
        ),
        plan_and_limit(app).await?,
        Case::new(
            "llm.routes.set",
            json!({ "kind": "mail", "provider": null }),
            ("llm.routes.get", json!({})),
        ),
        every_model(),
        Case::new(
            "applications.remove",
            sent.clone(),
            ("applications.list", json!({})),
        )
        .part(|read| json!(read["applications"].as_array().map(Vec::len))),
        of_sent(
            "applications.move",
            with(&sent, "stage", json!("interviewing")),
        ),
        of_sent(
            "applications.update",
            with(&sent, "notes", json!("Call Asha.")),
        ),
        of_sent("applications.archive", sent.clone()),
        of_sent(
            "applications.set_settled",
            with(&sent, "is_settled", json!(true)),
        ),
        of_job("jobs.set_referrer", with(&job, "referrer", mira)),
        of_job("jobs.trash", job.clone()),
    ])
}

/// Whether the card of the change still offers "Undo".
async fn offers_undo(app: &App, chat: &str, message: &Value) -> Outcome<bool> {
    let chat = app.call("chats.get", json!({ "id": chat })).await?;
    let mut messages = chat["messages"].as_array().into_iter().flatten();
    let step = messages.find(|one| one["id"] == message["id"]);
    Ok(step.ok_or("no step")?["change"]["can_undo"] == true)
}

/// The store takes in the first `writes` from now on, and refuses each one after them.
fn take_in(app: &App, writes: usize) -> Outcome {
    let taken = AtomicUsize::new(0);
    app.ctx.store.before_commit(move |_| {
        let is_taken = taken.fetch_add(1, Ordering::Relaxed) < writes;
        assert!(is_taken, "the app stops before this write");
    })?;
    Ok(())
}

#[tokio::test]
async fn r13_2_an_undo_that_the_app_did_not_end_went_back_whole_or_not_at_all() -> Outcome {
    let app = App::new().await?;
    let mut broken = Vec::new();
    for case in cases(&app).await? {
        let was = case.now(&app).await?;
        for writes in 0.. {
            let (chat, message) = changed(&app, case.tool, case.args.clone()).await?;
            let changed = case.now(&app).await?;
            assert_ne!(changed, was, "{} changed nothing", case.tool);
            take_in(&app, writes)?;
            let ended = undo(&app, &chat, &message).await;
            app.ctx.store.before_commit(|_| ())?;
            let (now, offers) = (
                case.now(&app).await?,
                offers_undo(&app, &chat, &message).await?,
            );
            if (now != was || offers) && (now != changed || !offers) {
                let tool = case.tool;
                broken.push(format!(
                    "{tool}, {writes} writes: {now}, was {was}, offers Undo: {offers}"
                ));
            }
            if offers {
                undo(&app, &chat, &message).await?;
            }
            assert_eq!(case.now(&app).await?, was, "{}", case.tool);
            if ended.is_ok() {
                break;
            }
        }
    }
    assert!(broken.is_empty(), "{broken:#?}");
    Ok(())
}

#[tokio::test]
async fn r13_2_of_2_presses_on_undo_at_once_1_puts_the_change_back() -> Outcome {
    let app = App::new().await?;
    let mut twice = Vec::new();
    for case in cases(&app).await? {
        let was = case.now(&app).await?;
        let (chat, message) = changed(&app, case.tool, case.args.clone()).await?;
        let (release, released) = mpsc::channel::<()>();
        let until_released = move |_: &_| while released.recv().is_ok() {};
        app.ctx.store.before_commit(until_released)?;
        let press = || {
            app.call(
                "chats.undo",
                json!({ "id": chat, "message_id": message["id"] }),
            )
        };
        let mut presses = pin!(join(press(), press()));
        let pressed = presses
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()));
        assert!(pressed.is_pending(), "the undo waits for the store");
        drop(release);
        let (first, second) = presses.await;
        let ended = [code(first), code(second)];
        if !ended.contains(&None) || !ended.contains(&Some(ErrorCode::InvalidInput)) {
            twice.push(format!("{}: {ended:?}", case.tool));
        }
        assert_eq!(case.now(&app).await?, was, "{}", case.tool);
    }
    assert!(twice.is_empty(), "{twice:#?}");
    Ok(())
}

#[tokio::test]
async fn r13_2_a_change_whose_card_the_store_did_not_take_in_is_not_there_either() -> Outcome {
    let mut lost = Vec::new();
    for which in 0.. {
        let app = App::new().await?;
        let Some(case) = cases(&app).await?.into_iter().nth(which) else {
            break;
        };
        let was = case.now(&app).await?;
        app.ctx.store.before_commit(|db: &Connection| {
            let card = "SELECT 1 FROM chat_messages WHERE role = 'tool' AND card IS NOT NULL";
            assert!(
                !holds(db, card),
                "the store stops before it commits the card"
            );
        })?;
        let step = changed(&app, case.tool, case.args.clone()).await;
        app.ctx.store.before_commit(|_| ())?;
        let (_, message) = step?;
        assert!(message["change"].is_null(), "{}: {message}", case.tool);
        let now = case.now(&app).await?;
        if now != was {
            lost.push(format!("{} has no card: {now}, was {was}", case.tool));
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
    Ok(())
}

/// The user removes the application after Casey's first change, and sends it after the second one.
#[tokio::test]
async fn r13_2_an_undo_that_the_app_refuses_leaves_its_card_as_it_was() -> Outcome {
    let app = App::new().await?;
    let id = app.application("Analyst").await?;
    let resume =
        "# Asha\n\n## Experience\n\n### Engineer, Tideline\n\n- Ran Kafka for 4M transfers.\n";
    let keep = move |db: &Connection| Ok(db.execute("UPDATE resume SET markdown = ?1", [resume])?);
    app.ctx.store.write(keep).await?;
    let board = app.call("applications.list", json!({})).await?;
    let job = json!({ "id": board["applications"][0]["job_id"] });

    let notes = json!({ "id": id, "notes": "Call Asha." });
    let (chat, message) = changed(&app, "applications.update", notes).await?;
    app.call("applications.remove", json!({ "id": id })).await?;
    let input = json!({ "id": chat, "message_id": message["id"] });
    let refused = app.call("chats.undo", input).await;
    assert_eq!(code(refused), Some(ErrorCode::UnknownApplication));
    assert!(offers_undo(&app, &chat, &message).await?);

    let (chat, message) = changed(&app, "jobs.apply", job.clone()).await?;
    assert_eq!(message["change"]["can_undo"], true, "{message}");
    let sent = json!({ "id": id, "stage": "applied" });
    app.call("applications.move", sent).await?;
    let input = json!({ "id": chat, "message_id": message["id"] });
    let refused = app.call("chats.undo", input).await;
    assert_eq!(code(refused), Some(ErrorCode::AlreadySent));
    assert!(offers_undo(&app, &chat, &message).await?);
    let job = app.call("jobs.get", job).await?;
    assert_eq!(job["is_tracked"], true);
    Ok(())
}
