use findsyoujobs_core::dispatch::{ACTIONS, Ctx, call};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use findsyoujobs_store::chats::{self, New, Role};
use findsyoujobs_store::jobs;
use findsyoujobs_store::{Connection, StoreError};
use serde_json::{Value, json};

use super::{Outcome, context, job, on};

async fn run(ctx: &Ctx, action: &str, input: Value) -> Result<Value, CoreError> {
    call(ACTIONS, ctx.clone(), action, input).await
}

fn code(outcome: Result<Value, CoreError>) -> Option<ErrorCode> {
    outcome.err().map(|error| error.code())
}

/// Opens a chat with 1 question and its answer, and returns its id.
async fn chat(ctx: &Ctx, question: &'static str, now: i64) -> Outcome<String> {
    let chat = run(ctx, "chats.new", json!({})).await?;
    let id = chat["id"].as_str().ok_or("no id")?.to_owned();
    let to = id.clone();
    let write = move |db: &Connection| {
        let asked = New {
            body: question,
            ..New::in_chat(&to)
        };
        chats::add(db, &asked, now)?;
        let answered = New {
            role: Role::Casey,
            operation_id: Some("a-turn"),
            body: "Yes.",
            ..New::in_chat(&to)
        };
        chats::add(db, &answered, now)
    };
    ctx.store.write(write).await?;
    Ok(id)
}

#[tokio::test]
async fn r13_12_30_chats_page_in_after_a_restart_with_their_mood_and_unread_state() -> Outcome {
    let (ctx, folder) = context()?;
    let mut opened = Vec::new();
    for now in 1..=30 {
        opened.push(chat(&ctx, "Is it fair?", now).await?);
    }
    run(&ctx, "chats.read", json!({ "id": opened[29] })).await?;
    ctx.store.close()?;
    let ctx = on(&folder)?;
    let page = |offset| json!({ "offset": offset, "limit": 20 });
    let first = run(&ctx, "chats.list", page(0)).await?;
    assert_eq!(first["total"], 30);
    assert_eq!(first["unread"], 29);
    let second = run(&ctx, "chats.list", page(20)).await?;
    let cards = |list: &Value| list["chats"].as_array().cloned().unwrap_or_default();
    let all = [cards(&first), cards(&second)].concat();
    let ids: Vec<Value> = all.iter().rev().map(|chat| chat["id"].clone()).collect();
    assert_eq!(
        json!(ids),
        json!(opened),
        "the one that changed last comes first"
    );
    let newest = &all[0];
    assert_eq!(newest["last_text"], "Yes.");
    assert_eq!(newest["mood"], "happy");
    assert_eq!(newest["is_unread"], false);
    assert_eq!(all[1]["is_unread"], true);
    let faces = all.iter().rev().take(13).map(|chat| chat["face"].clone());
    assert_eq!(
        json!(faces.collect::<Vec<_>>()),
        json!([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 0])
    );
    let last = run(&ctx, "chats.get", json!({ "id": opened[29] })).await?;
    let said: Vec<_> = last["messages"]
        .as_array()
        .ok_or("no messages")?
        .iter()
        .map(|message| json!([message["role"], message["text"], message["turn_id"]]))
        .collect();
    assert_eq!(
        json!(said),
        json!([["user", "Is it fair?", null], ["casey", "Yes.", "a-turn"]])
    );
    Ok(())
}

#[tokio::test]
async fn a_chat_takes_a_name_and_a_level_and_the_window_hears_of_each() -> Outcome {
    let (ctx, _folder) = context()?;
    let id = chat(&ctx, "Hello", 1).await?;
    let mut events = ctx.events.subscribe();
    let name = json!({ "id": id, "title": " Berlin " });
    assert_eq!(run(&ctx, "chats.rename", name).await?["title"], "Berlin");
    let level = json!({ "id": id, "level": "no_sending" });
    let chat = run(&ctx, "chats.set_level", level).await?;
    assert_eq!(chat["level"], "no_sending");
    for _ in 0..2 {
        let heard = events.try_recv()?;
        assert!(
            matches!(&heard, Event::ChatChanged { id: changed } if *changed == id),
            "{heard:?}"
        );
    }
    let long = "n".repeat(61);
    for title in ["  ", &long] {
        let refused = run(&ctx, "chats.rename", json!({ "id": id, "title": title })).await;
        assert_eq!(code(refused), Some(ErrorCode::InvalidInput), "{title:?}");
    }
    Ok(())
}

#[tokio::test]
async fn a_job_has_1_chat_and_an_empty_chat_is_as_good_as_a_new_1() -> Outcome {
    let (ctx, _folder) = context()?;
    let empty = run(&ctx, "chats.new", json!({})).await?;
    assert_eq!(empty["mood"], "calm");
    let again = run(&ctx, "chats.new", json!({ "job_id": null })).await?;
    assert_eq!(again["id"], empty["id"]);
    let keep = |db: &Connection| -> Result<String, StoreError> {
        jobs::insert(db, &job("Data engineer"), 0)
    };
    let job = ctx.store.write(keep).await?;
    let about = run(&ctx, "chats.new", json!({ "job_id": job })).await?;
    let named = json!({ "id": job, "title": "Data engineer", "company": "Kelpie Pay" });
    assert_eq!(about["job"], named);
    let again = run(&ctx, "chats.new", json!({ "job_id": job })).await?;
    assert_eq!(again["id"], about["id"]);
    let gone = run(&ctx, "chats.new", json!({ "job_id": "gone" })).await;
    assert_eq!(code(gone), Some(ErrorCode::UnknownJob));
    Ok(())
}

#[tokio::test]
async fn a_deleted_chat_is_gone_with_its_messages() -> Outcome {
    let (ctx, _folder) = context()?;
    let id = chat(&ctx, "Hello", 1).await?;
    run(&ctx, "chats.delete", json!({ "id": id })).await?;
    assert_eq!(run(&ctx, "chats.list", json!({})).await?["total"], 0);
    let left = |db: &Connection| {
        let count = "SELECT count(*) FROM chat_messages";
        Ok(db.query_row(count, [], |row| row.get::<_, i64>(0))?)
    };
    assert_eq!(ctx.store.read(left).await?, 0);
    for action in ["chats.get", "chats.delete", "chats.read"] {
        let refused = run(&ctx, action, json!({ "id": id })).await;
        assert_eq!(code(refused), Some(ErrorCode::UnknownChat), "{action}");
    }
    Ok(())
}
