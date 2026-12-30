//! The candidate watches the page that a run works on.

use std::sync::{Mutex, PoisonError};

use findsyoujobs_core::browser::Frame;
use findsyoujobs_core::event::Event;
use findsyoujobs_fake_llm::Reply;
use serde_json::{Value, json};
use tokio::sync::oneshot;
use tokio::sync::watch::Receiver;

use super::model::streamed_after;
use super::{App, Outcome, answers, soon};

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

/// Waits until the app names as many live pages as this, which the core says by an event.
async fn pages(app: &App, count: usize) -> Outcome<Vec<Value>> {
    let wait = async {
        loop {
            let mut events = app.ctx.events.subscribe();
            let pages = app.call("browser.pages", json!({})).await?;
            let pages = pages["pages"].as_array().cloned().unwrap_or_default();
            if pages.len() == count {
                return Ok(pages);
            }
            while !matches!(events.recv().await?, Event::PagesChanged) {}
        }
    };
    soon(&app.seam, wait).await?
}

#[tokio::test]
async fn the_page_of_a_running_form_is_live_until_the_run_ends() -> Outcome {
    let app = App::ready().await?;
    assert!(pages(&app, 0).await?.is_empty());
    let id = app.application("greenhouse", "open").await?;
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
async fn a_view_follows_the_run_into_the_tab_that_the_posting_opens() -> Outcome {
    let app = App::ready().await?;
    let id = app.application("greenhouse", "tab").await?;
    let mut frames = app.dispatcher.frames();
    let mut held = Held::start(&app, &id).await?;
    let first = pages(&app, 1).await?;
    let view = json!({ "page": first[0]["id"], "width": 676, "height": 500 });
    app.call("browser.show", view).await?;
    held.asks_the_model(&app).await?;
    assert_eq!(pages(&app, 1).await?, first);
    frames.mark_unchanged();
    held.go_on.send(()).map_err(|()| "the model left")?;
    let types_there = async {
        frames.changed().await?;
        Ok(frames.borrow().is_some())
    };
    assert!(
        soon(&app.seam, types_there).await??,
        "the pictures stay with the tab that the app left"
    );

    let form = app.ended(&id).await?;
    assert_eq!(form["runs"][0]["status"], "submitted", "{form:#}");
    let gone = async { Ok(frames.wait_for(Option::is_none).await.map(drop)?) };
    soon(&app.seam, gone).await??;
    assert!(pages(&app, 0).await?.is_empty());
    app.close_chrome().await
}
