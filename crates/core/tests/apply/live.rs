//! The candidate watches the page that a run works on.

use std::pin::pin;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use findsyoujobs_core::browser::{Frame, Jar};
use findsyoujobs_core::event::Event;
use findsyoujobs_fake_llm::{FakeLlm, Reply};
use serde_json::{Value, json};
use tokio::select;
use tokio::sync::watch::Receiver;
use tokio::sync::{broadcast, oneshot};

use super::model::streamed_after;
use super::{App, Outcome, answers, facts, soon};

/// A form whose questions to the model get no answer until the test lets it go on.
struct Held {
    asked: oneshot::Receiver<()>,
    go_on: oneshot::Sender<()>,
}

impl Held {
    async fn start(app: &App, id: &str) -> Outcome<Self> {
        let (reply, asked, go_on) = Reply::stream().hold();
        let first = Mutex::new(Some(reply));
        app.llm.otherwise(move |received| {
            let first = first.lock().unwrap_or_else(PoisonError::into_inner).take();
            streamed_after(first.unwrap_or_else(Reply::stream), &answers(received))
        });
        app.call("apply.start", json!({ "id": id })).await?;
        Ok(Self { asked, go_on })
    }

    async fn asks_the_model(&mut self, app: &App) -> Outcome {
        soon(&app.seam, async { Ok((&mut self.asked).await?) }).await?
    }
}

async fn cancel(app: &App, id: &str) -> Outcome {
    let going = app.form(id).await?["going"]["operation_id"].clone();
    app.call("operations.cancel", json!({ "id": going }))
        .await?;
    app.ended(id).await.map(drop)
}

async fn next(app: &App, frames: &mut Receiver<Option<Frame>>) -> Outcome<Frame> {
    let next = async {
        let frame = frames.wait_for(Option::is_some).await?.clone();
        frame.ok_or_else(|| "no frame".into())
    };
    let next = soon(&app.seam, next).await??;
    frames.mark_unchanged();
    Ok(next)
}

/// Waits until the live pages are as `is_there` wants them. The core says each change by an event.
async fn pages_once(app: &App, is_there: impl Fn(&[Value]) -> bool) -> Outcome<Vec<Value>> {
    let wait = async {
        loop {
            let mut events = app.ctx.events.subscribe();
            let pages = app.call("browser.pages", json!({})).await?;
            let pages = pages["pages"].as_array().cloned().unwrap_or_default();
            if is_there(&pages) {
                return Ok(pages);
            }
            while !matches!(events.recv().await?, Event::PagesChanged) {}
        }
    };
    soon(&app.seam, wait).await?
}

async fn pages(app: &App, count: usize) -> Outcome<Vec<Value>> {
    pages_once(app, |pages| pages.len() == count).await
}

/// Waits for the events that lead the window to this address.
async fn hears_of(app: &App, events: &mut broadcast::Receiver<Event>, url: &str) -> Outcome {
    let wait = async {
        loop {
            if matches!(events.recv().await?, Event::PagesChanged)
                && app.call("browser.pages", json!({})).await?["pages"][0]["url"] == url
            {
                return Ok(());
            }
        }
    };
    soon(&app.seam, wait).await?
}

/// How many fields of the newest run stand in this state, as the store holds them.
async fn in_state(app: &App, id: &str, state: &str) -> Outcome<u64> {
    let form = app.form(id).await?;
    let answers = form["answers"].as_array().ok_or("no answers")?;
    let count = answers.iter().filter(|one| one["state"] == state).count();
    Ok(count.try_into()?)
}

/// Lets a second pass on the app's clock while it counts the pictures of the page on screen, and gives
/// the count that it then tells.
async fn frames_after_a_second(app: &App, is_there: impl Fn(u64) -> bool) -> Outcome<u64> {
    let mut waits = app.seam.waits();
    let frames = |pages: &[Value]| {
        pages
            .first()
            .and_then(|page| page["frames_a_second"].as_u64())
    };
    let told = pages_once(app, |pages| frames(pages).is_some_and(&is_there));
    let mut told = pin!(told);
    loop {
        app.seam.run(Duration::from_secs(1));
        select! {
            biased;
            pages = &mut told => return Ok(frames(&pages?).ok_or("no page")?),
            begun = waits.changed() => begun?,
        }
    }
}

#[tokio::test]
async fn the_page_of_a_running_form_is_live_until_the_run_ends() -> Outcome {
    let app = App::ready().await?;
    assert!(pages(&app, 0).await?.is_empty());
    let id = app.application("captured-prodigal", "open").await?;
    let mut held = Held::start(&app, &id).await?;
    held.asks_the_model(&app).await?;
    let live = pages(&app, 1).await?;
    assert_eq!(live[0]["application_id"], id.as_str());

    let mut frames = app.dispatcher.frames();
    assert!(frames.borrow().is_none(), "a frame nobody asked for");
    let view = json!({ "page": live[0]["id"], "width": 676, "height": 500 });
    app.call("browser.show", view.clone()).await?;
    let frame = next(&app, &mut frames).await?;
    assert_eq!(live[0]["id"], frame.page);
    assert!(frame.jpeg.starts_with(b"\xff\xd8"));

    app.call("browser.hide", json!({})).await?;
    assert!(frames.borrow_and_update().is_none(), "the view is hidden");
    app.call("browser.show", view.clone()).await?;
    next(&app, &mut frames).await?;
    held.go_on.send(()).map_err(|()| "the model left")?;
    next(&app, &mut frames).await?;

    cancel(&app, &id).await?;
    assert!(pages(&app, 0).await?.is_empty());
    let gone = app.call("browser.show", view).await;
    assert_eq!(
        gone.err().map(|error| error.code().to_string()),
        Some("page_closed".into())
    );
    app.close_chrome().await
}

#[tokio::test]
async fn a_page_is_live_once_the_posting_is_there() -> Outcome {
    let app = App::ready().await?;
    let slow = FakeLlm::start().await?;
    let (reply, asked, go_on) = Reply::nothing().hold();
    let form = app.ats.posting("captured-prodigal", "open");
    slow.script(reply.head(302, &[("location", &form)]));
    let id = app
        .application_at(format!("{}/posting", slow.url()))
        .await?;
    app.call("apply.start", json!({ "id": id })).await?;
    soon(&app.seam, async { Ok(asked.await?) }).await??;
    let listed = app.call("browser.pages", json!({})).await?;
    assert_eq!(listed["pages"], json!([]), "a blank tab is live");
    go_on.send(()).map_err(|()| "Chrome left")?;
    pages(&app, 1).await?;
    cancel(&app, &id).await?;
    app.close_chrome().await
}

#[tokio::test]
async fn a_view_follows_its_run_into_another_tab() -> Outcome {
    let app = App::ready().await?;
    let first = app.ctx.browser.open(Jar::Profile).await?;
    let second = app.ctx.browser.open(Jar::Profile).await?;
    let run = app.ctx.live.watch("an application".into(), first.page());
    let live = pages(&app, 1).await?;
    let mut frames = app.dispatcher.frames();
    let view = json!({ "page": live[0]["id"], "width": 676, "height": 500 });
    app.call("browser.show", view).await?;
    next(&app, &mut frames).await?;

    run.moved_to(second.page()).await;
    let moved = next(&app, &mut frames).await?;
    assert_eq!(live[0]["id"], moved.page);
    let paint = "document.documentElement.style.background = 'black'";
    second.page().read(paint).await?;
    let painted = async {
        let is_painted =
            |frame: &Option<Frame>| frame.as_ref().is_some_and(|frame| frame.jpeg != moved.jpeg);
        Ok(frames.wait_for(is_painted).await.map(drop)?)
    };
    soon(&app.seam, painted).await??;

    drop(run);
    assert!(pages(&app, 0).await?.is_empty());
    first.close().await?;
    second.close().await?;
    app.close_chrome().await
}

#[tokio::test]
async fn a_live_page_says_where_it_stands_and_how_far_its_form_is() -> Outcome {
    let app = App::ready().await?;
    let mut facts = facts();
    facts["current_pay"] = json!({ "amount": 2_400_000, "currency": "INR" });
    app.call("applicant.save", facts).await?;
    let id = app.application("captured-prodigal", "open").await?;
    let mut held = Held::start(&app, &id).await?;
    held.asks_the_model(&app).await?;
    let live = pages(&app, 1).await?;
    let posting = app.ats.posting("captured-prodigal", "open");
    assert_eq!(live[0]["url"], posting.as_str());
    let counted = |pages: &[Value]| {
        let answers = &pages.first()?["answers"];
        Some((answers["filled"].as_u64()?, answers["left"].as_u64()?))
    };
    let (filled, left) = counted(&live).ok_or("no count")?;
    assert!(filled > 0, "no answer was in before the model's");
    assert_eq!(filled, in_state(&app, &id, "filled").await?);
    assert!(left > 0, "nothing to go");

    held.go_on.send(()).map_err(|()| "the model left")?;
    let is_midway = |(more, fewer)| more > filled && 0 < fewer && fewer < left;
    let midway = pages_once(&app, |pages| counted(pages).is_none_or(is_midway)).await?;
    assert!(counted(&midway).is_some(), "no answer was seen going in");
    let ended = pages_once(&app, |pages| {
        counted(pages).is_none_or(|(_, left)| left == 0)
    });
    assert!(
        counted(&ended.await?).is_some(),
        "it ended with answers to go"
    );
    app.ended(&id).await?;
    app.close_chrome().await
}

#[tokio::test]
async fn the_window_hears_that_a_page_it_shows_went_elsewhere_and_how_many_pictures_come() -> Outcome
{
    let app = App::ready().await?;
    let tab = app.ctx.browser.open(Jar::Profile).await?;
    let form = app.ats.posting("captured-prodigal", "open");
    let run = app.ctx.live.watch("an application".into(), tab.page());
    let live = pages(&app, 1).await?;
    assert_eq!(live[0]["url"], "about:blank");
    assert_eq!(live[0]["answers"], Value::Null, "nobody read a form yet");
    assert_eq!(live[0]["frames_a_second"], 0, "nobody watches");

    let mut frames = app.dispatcher.frames();
    let view = json!({ "page": live[0]["id"], "width": 676, "height": 500 });
    app.call("browser.show", view).await?;
    next(&app, &mut frames).await?;
    let within = format!("{form}#application");
    let mut events = app.ctx.events.subscribe();
    tab.page().navigate(&form).await?;
    hears_of(&app, &mut events, &form).await?;
    tab.page().read("location.hash = 'application'").await?;
    hears_of(&app, &mut events, &within).await?;

    frames_after_a_second(&app, |count| count > 0).await?;
    frames_after_a_second(&app, |count| count == 0).await?;
    app.call("browser.hide", json!({})).await?;
    drop(run);
    tab.close().await?;
    app.close_chrome().await
}
