use std::pin::pin;
use std::sync::{Mutex, PoisonError, mpsc};
use std::task::{Context, Waker};
use std::{iter, mem};

use findsyoujobs_core::dispatch::{ACTIONS, call};
use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_core::event::Event;
use findsyoujobs_store::Connection;
use serde_json::{Value, json};

use super::turn::told;
use super::{App, Outcome, calls, code, says};

/// Casey calls 1 tool in a new chat. Returns the chat and the message of that call.
async fn changed(app: &App, tool: &str, args: Value) -> Outcome<(String, Value)> {
    let replies = [calls("I change it.", tool, args), says("Done.")];
    let chat = app.asked("Change it", &replies).await?;
    let id = chat["card"]["id"].as_str().ok_or("no id")?.to_owned();
    let mut messages = chat["messages"].as_array().into_iter().flatten();
    let call = messages.find(|message| message["role"] == "tool");
    Ok((id, call.ok_or("no call")?.clone()))
}

async fn undo(app: &App, chat: &str, message: &Value) -> Outcome<Value> {
    let input = json!({ "id": chat, "message_id": message["id"] });
    Ok(app.call("chats.undo", input).await?)
}

#[tokio::test]
async fn r13_2_a_changed_setting_names_its_old_value_and_the_user_puts_it_back() -> Outcome {
    let app = App::new().await?;
    for (tool, read, old, new, fields) in [
        (
            "settings.update",
            "settings.get",
            json!({ "spend_limit_day_usd": null, "theme": "system" }),
            json!({ "spend_limit_day_usd": 5.0, "theme": "dark" }),
            json!([
                { "name": "spend_limit_day_usd", "from": [], "to": ["5.0"] },
                { "name": "theme", "from": ["system"], "to": ["dark"] },
            ]),
        ),
        (
            "prefs.save",
            "prefs.get",
            json!({ "titles": ["Data engineer"], "pay_floor": null }),
            json!({
                "titles": ["Data engineer", "Analyst"],
                "pay_floor": { "amount": 2_500_000, "currency": "INR" },
                "freshness_days": 30,
            }),
            json!([
                { "name": "pay_floor", "from": [], "to": ["2500000 INR"] },
                { "name": "titles", "from": ["Data engineer"], "to": ["Data engineer", "Analyst"] },
            ]),
        ),
    ] {
        app.call(tool, old.clone()).await?;
        if tool == "prefs.save" {
            app.call(tool, json!({ "freshness_days": 30 })).await?;
        }
        let (chat, call) = changed(&app, tool, new).await?;
        assert_eq!(call["change"]["fields"], fields, "{tool}");
        assert_eq!(call["change"]["can_undo"], true);
        undo(&app, &chat, &call).await?;
        let kept = app.call(read, json!({})).await?;
        for (name, value) in old.as_object().ok_or("no fields")? {
            assert_eq!(&kept[name], value, "{name}");
        }
    }
    Ok(())
}

#[tokio::test]
async fn r13_2_casey_changes_how_long_an_application_waits_and_the_user_puts_it_back() -> Outcome {
    let app = App::new().await?;
    let to = json!({ "wait_days": 3, "people_per_job": 2 });
    let (chat, call) = changed(&app, "people.set", to).await?;
    let fields = json!([{ "name": "wait_days", "from": ["2"], "to": ["3"] }]);
    assert_eq!(call["change"]["fields"], fields);
    let settings = async || {
        let account = app.call("people.get", json!({})).await?;
        Ok::<_, Box<dyn std::error::Error>>(account["settings"].clone())
    };
    assert_eq!(settings().await?["wait_days"], 3);
    undo(&app, &chat, &call).await?;
    assert_eq!(settings().await?["wait_days"], 2);
    Ok(())
}

#[tokio::test]
async fn r12_5_casey_changes_a_limit_set_by_hand_and_the_user_puts_the_old_number_back() -> Outcome
{
    let app = App::new().await?;
    let own = async || {
        let account = app.call("people.get", json!({})).await?;
        let of = |all: &Value, part: &str, name: &str| {
            let mut all = all.as_array().into_iter().flatten();
            all.find(|one| one[part] == name).cloned()
        };
        let invites = of(&account["meters"], "meter", "invites").ok_or("no invites")?;
        let day = of(&invites["windows"], "span", "day").ok_or("no day")?;
        Ok::<_, Box<dyn std::error::Error>>(day["own"].clone())
    };
    let by_hand =
        |most: u32| json!({ "limit": { "meter": "invites", "span": "day", "most": most } });
    let (chat, call) = changed(&app, "people.set", by_hand(5)).await?;
    let fields = json!([{ "name": "invites_day", "from": [], "to": ["5"] }]);
    assert_eq!(call["change"]["fields"], fields);
    assert_eq!(own().await?, 5);
    undo(&app, &chat, &call).await?;
    assert_eq!(own().await?, json!(null));

    app.call("people.set", by_hand(5)).await?;
    let plan = json!({ "membership": "premium" });
    let (chat, call) = changed(&app, "people.set", plan).await?;
    let fields = json!([
        { "name": "membership", "from": ["free"], "to": ["premium"] },
        { "name": "invites_day", "from": ["5"], "to": [] },
    ]);
    assert_eq!(call["change"]["fields"], fields);
    undo(&app, &chat, &call).await?;
    assert_eq!(own().await?, 5);
    Ok(())
}

#[tokio::test]
async fn r12_26_casey_keeps_who_refers_the_user_and_the_user_puts_it_back() -> Outcome {
    let app = App::new().await?;
    let job = app.job("Data-engineer").await?;
    let referrer = async || {
        let job = app.call("jobs.get", json!({ "id": job })).await?;
        Ok::<_, Box<dyn std::error::Error>>(job["referrer"].clone())
    };
    let mira = |may_name: bool| json!({ "name": "Mira K.", "contact": "", "may_name": may_name });
    let to = json!({ "id": job, "referrer": mira(false) });
    let (chat, call) = changed(&app, "jobs.set_referrer", to).await?;
    let fields = json!([
        { "name": "referrer_name", "from": [], "to": ["Mira K."] },
        { "name": "referrer_contact", "from": [], "to": [""] },
        { "name": "may_name_referrer", "from": [], "to": ["false"] },
    ]);
    assert_eq!(call["change"]["fields"], fields);
    undo(&app, &chat, &call).await?;
    assert_eq!(referrer().await?, json!(null));

    let to = json!({ "id": job, "referrer": mira(false) });
    app.call("jobs.set_referrer", to).await?;
    let to = json!({ "id": job, "referrer": mira(true) });
    let (chat, call) = changed(&app, "jobs.set_referrer", to).await?;
    let fields = json!([{ "name": "may_name_referrer", "from": ["false"], "to": ["true"] }]);
    assert_eq!(call["change"]["fields"], fields);
    undo(&app, &chat, &call).await?;
    assert_eq!(referrer().await?, mira(false));
    Ok(())
}

#[tokio::test]
async fn r11_48_a_fact_that_the_user_keeps_for_later_forms_can_be_put_back() -> Outcome {
    let app = App::new().await?;
    let days = |days: u16| json!({ "notice": { "type": "working", "days": days } });
    let kept = async || {
        let applicant = app.call("applicant.get", json!({})).await?;
        Ok::<_, Box<dyn std::error::Error>>(applicant["facts"].clone())
    };
    let facts = json!({ "facts": { "city": "Pune", "notice": days(30)["notice"] } });
    app.call("applicant.change", facts).await?;
    let before = kept().await?;
    let to = json!({ "facts": days(60) });
    let (chat, call) = changed(&app, "applicant.change", to).await?;
    let fields = json!([{ "name": "notice", "from": ["30 working"], "to": ["60 working"] }]);
    assert_eq!(call["change"]["fields"], fields);
    assert_eq!(kept().await?["notice"], days(60)["notice"]);
    undo(&app, &chat, &call).await?;
    assert_eq!(kept().await?, before);
    Ok(())
}

#[tokio::test]
async fn an_undone_change_is_undone_once_and_casey_knows() -> Outcome {
    let app = App::new().await?;
    let job = app.job("Data-engineer").await?;
    let (chat, call) = changed(&app, "jobs.trash", json!({ "id": job })).await?;
    assert_eq!(
        call["change"]["about"],
        json!(["Data-engineer", "Kelpie Pay"])
    );
    assert_eq!(call["change"]["fields"], json!([]));
    assert_eq!(call["change"]["source"], Value::Null);
    let chat_after = undo(&app, &chat, &call).await?;
    assert_eq!(chat_after["messages"][1]["change"]["can_undo"], false);
    let kept = app.call("jobs.get", json!({ "id": job })).await?;
    assert!(kept["trashed_at"].is_null(), "{kept}");
    let again = json!({ "id": chat, "message_id": call["id"] });
    assert_eq!(
        code(app.call("chats.undo", again).await),
        Some(ErrorCode::InvalidInput)
    );
    app.fake
        .script(super::model::streamed(&says("You put it back.")));
    app.send(&chat, "What now?").await?;
    app.rested(&chat).await?;
    let last = told(&app.fake.requests().pop().ok_or("no request")?)?;
    assert!(last[2].1.contains("The user undid this"), "{last:?}");
    Ok(())
}

#[tokio::test]
async fn each_change_that_another_action_takes_back_has_its_undo() -> Outcome {
    let app = App::new().await?;
    let sent = app.application("Data-engineer").await?;
    let sent = json!({ "id": sent });
    let stage = async || {
        Ok::<_, Box<dyn std::error::Error>>(app.call("applications.get", sent.clone()).await?)
    };

    let (chat, call) = changed(&app, "applications.archive", sent.clone()).await?;
    assert_eq!(
        call["change"]["about"],
        json!(["Data-engineer", "Kelpie Pay"])
    );
    assert_eq!(stage().await?["card"]["is_archived"], true);
    undo(&app, &chat, &call).await?;
    assert_eq!(stage().await?["card"]["is_archived"], false);

    let settled = json!({ "id": sent["id"], "is_settled": true });
    let (chat, call) = changed(&app, "applications.set_settled", settled).await?;
    let fields = json!([{ "name": "is_settled", "from": ["false"], "to": ["true"] }]);
    assert_eq!(call["change"]["fields"], fields);
    assert_eq!(stage().await?["card"]["is_settled"], true);
    undo(&app, &chat, &call).await?;
    assert_eq!(stage().await?["card"]["is_settled"], false);

    let to = json!({ "id": sent["id"], "stage": "interviewing" });
    let (chat, call) = changed(&app, "applications.move", to).await?;
    let fields = json!([{ "name": "stage", "from": ["queued"], "to": ["interviewing"] }]);
    assert_eq!(call["change"]["fields"], fields);
    undo(&app, &chat, &call).await?;
    assert_eq!(stage().await?["card"]["stage"], "queued");

    let board = json!({ "company": "https://boards.greenhouse.io/kelpie" });
    let (chat, call) = changed(&app, "sources.follow", board).await?;
    let followed = async || {
        app.call("sources.list", json!({}))
            .await
            .map(|list| list.to_string().contains("kelpie"))
    };
    assert!(followed().await?);
    undo(&app, &chat, &call).await?;
    assert!(!followed().await?);
    Ok(())
}

#[tokio::test]
async fn r5_40_a_job_board_that_casey_turned_off_goes_on_again() -> Outcome {
    let app = App::new().await?;
    let is_on = async || {
        let list = app.call("sources.list", json!({})).await?;
        let mut boards = list["job_boards"].as_array().into_iter().flatten();
        let board = boards.find(|board| board["source"] == "hackernews");
        Ok::<_, Box<dyn std::error::Error>>(board.ok_or("no Hacker News")?["is_enabled"].clone())
    };
    let off = json!({ "source": "hackernews", "is_enabled": false });
    let (chat, call) = changed(&app, "sources.set_enabled", off.clone()).await?;
    assert_eq!(call["change"]["about"], json!(["hackernews"]), "{call}");
    let fields = json!([{ "name": "is_enabled", "from": ["true"], "to": ["false"] }]);
    assert_eq!(call["change"]["fields"], fields);
    assert_eq!(is_on().await?, false);
    undo(&app, &chat, &call).await?;
    assert_eq!(is_on().await?, true);

    app.call("sources.set_enabled", off.clone()).await?;
    let (_, call) = changed(&app, "sources.set_enabled", off).await?;
    assert!(call["change"].is_null(), "it was off before: {call}");
    Ok(())
}

async fn look_in(app: &App, id: u32, label: &str) -> Outcome {
    let place = json!({ "geonames_id": id, "label": label, "kind": "city" });
    app.call("prefs.save", json!({ "places": [place] })).await?;
    Ok(())
}

#[tokio::test]
async fn r5_40_the_undo_turns_on_a_job_board_that_serves_none_of_the_wanted_countries() -> Outcome {
    let app = App::new().await?;
    let reed = async || {
        look_in(&app, 2_643_743, "London").await?;
        let list = app.call("sources.list", json!({})).await?;
        let mut boards = list["job_boards"].as_array().into_iter().flatten();
        let reed = boards.find(|board| board["source"] == "reed");
        let is_on = reed.ok_or("no Reed in London")?["is_enabled"].clone();
        look_in(&app, 1_259_229, "Pune").await?;
        Ok::<_, Box<dyn std::error::Error>>(is_on)
    };
    assert_eq!(reed().await?, true);
    let off = json!({ "source": "reed", "is_enabled": false });
    let (chat, call) = changed(&app, "sources.set_enabled", off.clone()).await?;
    let fields = json!([{ "name": "is_enabled", "from": ["true"], "to": ["false"] }]);
    assert_eq!(call["change"]["fields"], fields, "{call}");
    assert_eq!(reed().await?, false);
    undo(&app, &chat, &call).await?;
    assert_eq!(reed().await?, true);

    app.call("sources.set_enabled", off.clone()).await?;
    let (_, call) = changed(&app, "sources.set_enabled", off).await?;
    assert!(call["change"].is_null(), "it was off before: {call}");
    Ok(())
}

/// Whether the user follows Remotive, and whether its switch is on.
async fn remotive(app: &App) -> Outcome<[bool; 2]> {
    let list = app.call("sources.list", json!({})).await?;
    let of = |name: &str| {
        let mut boards = list[name].as_array().into_iter().flatten();
        boards.find(|board| board["source"] == "remotive").cloned()
    };
    let is_on = of("job_boards").ok_or("no Remotive")?["is_enabled"] == true;
    Ok([of("sources").is_some(), is_on])
}

/// The user follows Remotive or not, and turns its switch.
async fn start_at(app: &App, [is_followed, is_on]: [bool; 2]) -> Outcome {
    let (tool, link) = if is_followed { FOLLOW } else { UNFOLLOW };
    app.call(tool, json!({ link: REMOTIVE })).await?;
    app.call("sources.set_enabled", turned("remotive", is_on))
        .await?;
    assert_eq!(remotive(app).await?, [is_followed, is_on]);
    Ok(())
}

fn turned(source: &str, is_enabled: bool) -> Value {
    json!({ "source": source, "is_enabled": is_enabled })
}

const REMOTIVE: &str = "https://remotive.com";
const FOLLOW: (&str, &str) = ("sources.follow", "company");
const UNFOLLOW: (&str, &str) = ("sources.unfollow", "url");

#[tokio::test]
async fn r5_40_the_undo_of_a_follow_or_an_unfollow_puts_the_switch_back_too() -> Outcome {
    let app = App::new().await?;
    let other = json!({ "source": "hackernews", "is_enabled": false });
    app.call("sources.set_enabled", other).await?;
    for ((tool, link), before, after) in [
        (FOLLOW, [false, true], [true, true]),
        (FOLLOW, [false, false], [true, true]),
        (FOLLOW, [true, false], [true, true]),
        (UNFOLLOW, [true, true], [false, true]),
        (UNFOLLOW, [true, false], [false, false]),
    ] {
        start_at(&app, before).await?;
        let (chat, call) = changed(&app, tool, json!({ link: REMOTIVE })).await?;
        assert_eq!(remotive(&app).await?, after, "{tool} at {before:?}");
        let switched = json!([{ "name": "is_enabled", "from": ["false"], "to": ["true"] }]);
        let fields = if after[1] == before[1] {
            json!([])
        } else {
            switched
        };
        assert_eq!(call["change"]["fields"], fields, "{tool} at {before:?}");
        assert_eq!(call["change"]["about"], json!(["remotive"]), "{tool}");
        undo(&app, &chat, &call).await?;
        assert_eq!(remotive(&app).await?, before, "the undo of {tool}");
    }
    Ok(())
}

#[tokio::test]
async fn r5_40_the_undo_of_a_follow_or_an_unfollow_leaves_the_switch_that_the_user_turned_since()
-> Outcome {
    let app = App::new().await?;
    let turn = |source, is_on| ("sources.set_enabled", turned(source, is_on));
    let [on, off] = [true, false].map(|is_on| turn("remotive", is_on));
    let followed = ("sources.follow", json!({ "company": REMOTIVE }));
    for ((tool, link), before, by_hand, after) in [
        (FOLLOW, [false, false], vec![&off, &on], [false, true]),
        (FOLLOW, [false, false], vec![&off], [false, false]),
        (FOLLOW, [false, false], vec![&followed], [false, true]),
        (FOLLOW, [true, false], vec![&off, &on], [true, true]),
        (FOLLOW, [false, true], vec![&off], [false, false]),
        (UNFOLLOW, [true, true], vec![&off], [true, false]),
        (UNFOLLOW, [true, true], vec![&off, &on], [true, true]),
        (UNFOLLOW, [true, false], vec![&on], [true, true]),
    ] {
        start_at(&app, before).await?;
        let (chat, call) = changed(&app, tool, json!({ link: REMOTIVE })).await?;
        for (action, input) in &by_hand {
            app.call(action, input.clone()).await?;
        }
        undo(&app, &chat, &call).await?;
        let now = remotive(&app).await?;
        assert_eq!(now, after, "{tool} at {before:?}, then {by_hand:?}");
    }
    Ok(())
}

/// Turns the switch of Remotive as the user, 1 time for each of `turns`, in the first writes that the store takes in
/// after the write that is at the `moment`.
fn turn_after(
    app: &App,
    moment: impl Fn(&Connection) -> bool + Send + 'static,
    turns: Vec<bool>,
) -> Outcome {
    let (ctx, turns) = (app.ctx.clone(), Mutex::new(turns));
    app.ctx.store.before_commit(move |db| {
        if !moment(db) {
            return;
        }
        for is_on in mem::take(&mut *turns.lock().unwrap_or_else(PoisonError::into_inner)) {
            let turn = call(
                ACTIONS,
                ctx.clone(),
                "sources.set_enabled",
                turned("remotive", is_on),
            );
            let asked = pin!(turn).poll(&mut Context::from_waker(Waker::noop()));
            assert!(asked.is_pending(), "the store runs 1 write at a time");
        }
    })?;
    Ok(())
}

fn holds(db: &Connection, question: &str) -> bool {
    let sql = format!("SELECT EXISTS ({question})");
    matches!(db.query_row(&sql, [], |row| row.get(0)), Ok(true))
}

#[tokio::test]
async fn r5_40_a_turn_of_the_switch_while_caseys_step_runs_stays_after_the_undo() -> Outcome {
    let app = App::new().await?;
    let mut lost = Vec::new();
    for ((tool, link), before, by_hand, after) in [
        (FOLLOW, [false, false], vec![false, true], [false, true]),
        (UNFOLLOW, [true, true], vec![false], [true, false]),
        (UNFOLLOW, [true, false], vec![true], [true, true]),
    ] {
        for has_changed in [false, true] {
            start_at(&app, before).await?;
            let was_followed = before[0];
            let moment = move |db: &Connection| {
                let runs = "SELECT 1 FROM chat_messages WHERE role = 'tool' AND body LIKE '%\"outcome\":null%'";
                holds(db, runs) && (holds(db, FOLLOWS) != was_followed) == has_changed
            };
            turn_after(&app, moment, by_hand.clone())?;
            let (chat, message) = changed(&app, tool, json!({ link: REMOTIVE })).await?;
            app.ctx.store.before_commit(|_| ())?;
            undo(&app, &chat, &message).await?;
            let now = remotive(&app).await?;
            if now != after {
                let when = if has_changed { "after" } else { "before" };
                lost.push(format!(
                    "{by_hand:?} right {when} {tool} at {before:?}: {now:?}, not {after:?}"
                ));
            }
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
    Ok(())
}

const FOLLOWS: &str = "SELECT 1 FROM sources WHERE source = 'remotive' AND followed_at IS NOT NULL";
const IS_OFF: &str = "SELECT 1 FROM boards_off WHERE source = 'remotive'";

#[tokio::test]
async fn r5_40_a_turn_of_the_switch_after_the_press_on_undo_stays() -> Outcome {
    let app = App::new().await?;
    let mut lost = Vec::new();
    let off = ("sources.set_enabled", turned("remotive", false));
    let follow = (FOLLOW.0, json!({ FOLLOW.1: REMOTIVE }));
    let unfollow = (UNFOLLOW.0, json!({ UNFOLLOW.1: REMOTIVE }));
    for ((tool, args), before, by_hand, after) in [
        (&follow, [false, false], vec![true], [false, true]),
        (&follow, [false, false], vec![false, true], [false, true]),
        (&unfollow, [true, true], vec![false], [true, false]),
        (&unfollow, [true, false], vec![true], [true, true]),
        (&off, [false, true], vec![false], [false, false]),
    ] {
        for is_between_its_steps in [false, true] {
            start_at(&app, before).await?;
            let (chat, message) = changed(&app, tool, args.clone()).await?;
            let mut undone = pin!(undo(&app, &chat, &message));
            if is_between_its_steps {
                let kept = remotive(&app).await?;
                let moment =
                    move |db: &Connection| [holds(db, FOLLOWS), !holds(db, IS_OFF)] != kept;
                turn_after(&app, moment, by_hand.clone())?;
            } else {
                let (release, released) = mpsc::channel::<()>();
                let until_released = move |_: &_| while released.recv().is_ok() {};
                app.ctx.store.before_commit(until_released)?;
                let pressed = undone
                    .as_mut()
                    .poll(&mut Context::from_waker(Waker::noop()));
                assert!(pressed.is_pending(), "the undo waits for the store");
                drop(release);
                for is_on in &by_hand {
                    app.call("sources.set_enabled", turned("remotive", *is_on))
                        .await?;
                }
            }
            undone.await?;
            app.ctx.store.before_commit(|_| ())?;
            app.ctx.store.write(|_| Ok(())).await?;
            let now = remotive(&app).await?;
            if now != after {
                let when = if is_between_its_steps {
                    "a step of"
                } else {
                    "the press on"
                };
                lost.push(format!(
                    "{by_hand:?} after {when} the undo of {tool} at {before:?}: {now:?}, not {after:?}"
                ));
            }
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
    Ok(())
}

#[tokio::test]
async fn r5_40_changes_undone_from_the_newest_to_the_oldest_leave_the_board_as_it_was() -> Outcome {
    let app = App::new().await?;
    start_at(&app, [false, false]).await?;
    let mut cards = Vec::new();
    for (tool, args) in [
        (FOLLOW.0, json!({ FOLLOW.1: REMOTIVE })),
        (UNFOLLOW.0, json!({ UNFOLLOW.1: REMOTIVE })),
        ("sources.set_enabled", turned("remotive", false)),
    ] {
        cards.push((remotive(&app).await?, changed(&app, tool, args).await?));
    }
    for (before, (chat, message)) in cards.iter().rev() {
        undo(&app, chat, message).await?;
        assert_eq!(remotive(&app).await?, *before, "{message}");
    }
    Ok(())
}

#[tokio::test]
async fn r13_2_an_undo_that_the_store_did_not_take_in_changed_no_job_board() -> Outcome {
    let app = App::new().await?;
    start_at(&app, [false, false]).await?;
    let (chat, message) = changed(&app, FOLLOW.0, json!({ FOLLOW.1: REMOTIVE })).await?;
    app.ctx.store.before_commit(|db| {
        let is_undone = holds(db, "SELECT 1 FROM chat_messages WHERE card_state = 'done'");
        assert!(!is_undone, "the store stops before it commits the card");
    })?;
    let stopped = undo(&app, &chat, &message).await;
    assert!(stopped.is_err(), "the store took the undo in");
    app.ctx.store.before_commit(|_| ())?;
    assert_eq!(remotive(&app).await?, [true, true]);
    let mut events = app.ctx.events.subscribe();
    undo(&app, &chat, &message).await?;
    assert_eq!(remotive(&app).await?, [false, false]);
    let is_told = |event: Event| matches!(event, Event::ChatChanged { id } if id == chat);
    let mut heard = iter::from_fn(|| events.try_recv().ok());
    assert!(heard.any(is_told), "no window heard that the chat changed");
    Ok(())
}

#[tokio::test]
async fn r5_40_only_the_users_own_turn_of_that_switch_stays() -> Outcome {
    let app = App::new().await?;
    let follow = json!({ "company": REMOTIVE });
    start_at(&app, [false, false]).await?;
    let (chat, call) = changed(&app, "sources.follow", follow.clone()).await?;
    for is_on in [false, true] {
        app.call("sources.set_enabled", turned("hackernews", is_on))
            .await?;
        changed(&app, "sources.set_enabled", turned("remotive", is_on)).await?;
    }
    assert_eq!(remotive(&app).await?, [true, true]);
    undo(&app, &chat, &call).await?;
    assert_eq!(remotive(&app).await?, [false, false]);

    start_at(&app, [false, true]).await?;
    let off = turned("remotive", false);
    let (chat, call) = changed(&app, "sources.set_enabled", off.clone()).await?;
    for by_hand in [turned("remotive", true), off] {
        app.call("sources.set_enabled", by_hand).await?;
    }
    undo(&app, &chat, &call).await?;
    let now = remotive(&app).await?;
    assert_eq!(now, [false, true], "the undo of a turn is a turn");
    Ok(())
}

#[tokio::test]
async fn r5_40_an_undo_puts_back_what_its_card_names_after_the_user_changed_it() -> Outcome {
    let app = App::new().await?;
    let [on, off] = [true, false].map(|is_on| ("sources.set_enabled", turned("remotive", is_on)));
    let follow = (FOLLOW.0, json!({ FOLLOW.1: REMOTIVE }));
    let unfollow = (UNFOLLOW.0, json!({ UNFOLLOW.1: REMOTIVE }));
    for (by_casey, before, by_hand, after) in [
        (&off, [false, true], vec![&on], [false, true]),
        (&on, [false, false], vec![&off], [false, false]),
        (&on, [false, false], vec![&off, &on], [false, false]),
        (&follow, [false, false], vec![&unfollow], [false, false]),
        (&follow, [false, true], vec![&unfollow], [false, true]),
        (
            &follow,
            [false, true],
            vec![&unfollow, &follow],
            [false, true],
        ),
        (&unfollow, [true, true], vec![&follow], [true, true]),
        (
            &unfollow,
            [true, true],
            vec![&follow, &unfollow],
            [true, true],
        ),
    ] {
        start_at(&app, before).await?;
        let (chat, call) = changed(&app, by_casey.0, by_casey.1.clone()).await?;
        for (action, input) in &by_hand {
            app.call(action, input.clone()).await?;
        }
        undo(&app, &chat, &call).await?;
        let now = remotive(&app).await?;
        assert_eq!(now, after, "{by_casey:?} at {before:?}, then {by_hand:?}");
    }
    Ok(())
}

#[tokio::test]
async fn r13_2_each_step_of_a_turn_keeps_its_own_change_of_a_job_board() -> Outcome {
    let app = App::new().await?;
    start_at(&app, [false, false]).await?;
    let kelpie = "https://boards.greenhouse.io/kelpie";
    let feed = "https://jobicy.com/?feed=job_feed";
    let off = turned("hackernews", false);
    let replies = [
        calls("Off.", "sources.set_enabled", off),
        calls("Follow.", "sources.follow", json!({ "company": REMOTIVE })),
        calls("Follow.", "sources.follow", json!({ "company": kelpie })),
        calls("Follow.", "sources.follow", json!({ "company": feed })),
        calls("Unfollow.", "sources.unfollow", json!({ "url": feed })),
        says("Done."),
    ];
    let chat = app.asked("Change 4 boards", &replies).await?;
    let id = chat["card"]["id"].as_str().ok_or("no id")?;
    let messages = chat["messages"].as_array().into_iter().flatten();
    let steps: Vec<_> = messages.filter(|one| one["role"] == "tool").collect();
    let changes = steps.iter().map(|step| &step["change"]);
    let about: Vec<_> = changes
        .map(|change| (&change["source"], &change["about"][0]))
        .collect();
    assert_eq!(
        json!(about),
        json!([
            ["job_board", "hackernews"],
            ["job_board", "remotive"],
            ["company", kelpie],
            ["feed", feed],
            ["feed", feed],
        ])
    );
    undo(&app, id, steps[1]).await?;
    assert_eq!(remotive(&app).await?, [false, false]);
    let list = app.call("sources.list", json!({})).await?;
    assert_eq!(list["sources"][0]["url"], kelpie, "{list}");
    let mut boards = list["job_boards"].as_array().into_iter().flatten();
    let board = boards.find(|board| board["source"] == "hackernews");
    assert_eq!(board.ok_or("no Hacker News")?["is_enabled"], false);
    Ok(())
}

#[tokio::test]
async fn an_unfollow_by_any_link_into_the_board_has_its_undo() -> Outcome {
    let app = App::new().await?;
    let board = "https://boards.greenhouse.io/kelpie";
    let sources = async || {
        let list = app.call("sources.list", json!({})).await?;
        Ok::<_, Box<dyn std::error::Error>>(list["sources"].clone())
    };
    app.call("sources.follow", json!({ "company": board }))
        .await?;
    let followed = sources().await?;
    assert_eq!(followed[0]["url"], board);
    let link = json!({ "url": format!("{board}/jobs/4000001") });
    let (chat, call) = changed(&app, "sources.unfollow", link).await?;
    assert_eq!(sources().await?, json!([]));
    undo(&app, &chat, &call).await?;
    assert_eq!(sources().await?, followed);
    Ok(())
}

/// With a resume in the store, a new route also starts the call that reads titles from it.
#[tokio::test]
async fn a_kind_of_work_goes_back_to_the_model_it_had() -> Outcome {
    let app = App::new().await?;
    let route = json!({ "kind": "mail", "provider": null });
    let (chat, call) = changed(&app, "llm.routes.set", route).await?;
    assert_eq!(call["change"]["fields"][0]["name"], "mail");
    assert_eq!(call["change"]["fields"][0]["to"], json!([]));
    undo(&app, &chat, &call).await?;
    let routes = app.call("llm.routes.get", json!({})).await?.to_string();
    assert!(!routes.contains("\"provider\":null"), "{routes}");
    Ok(())
}

#[tokio::test]
async fn a_call_that_changed_nothing_has_no_card_and_nothing_to_undo() -> Outcome {
    let app = App::new().await?;
    let kept = app
        .call("settings.update", json!({ "theme": "dark" }))
        .await?;
    assert_eq!(kept["theme"], "dark");
    start_at(&app, [true, true]).await?;
    for (tool, args) in [
        ("settings.update", json!({ "theme": "dark" })),
        ("sources.follow", json!({ "company": REMOTIVE })),
        ("jobs.list", json!({})),
        ("jobs.trash", json!({ "id": "no-job" })),
    ] {
        let (chat, call) = changed(&app, tool, args).await?;
        assert!(call["change"].is_null(), "{tool}: {call}");
        let undo = json!({ "id": chat, "message_id": call["id"] });
        assert_eq!(
            code(app.call("chats.undo", undo).await),
            Some(ErrorCode::InvalidInput)
        );
    }
    Ok(())
}
