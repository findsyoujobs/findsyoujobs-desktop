//! The candidate watches the page that a run works on: a real store on the disk, the real runner and
//! the real Chrome on blank tabs. An employer's own live form proves the rest.
//! The app has no pipe to Chrome on Windows yet, so these run on macOS and Linux.
#![cfg(unix)]

#[path = "common/model.rs"]
mod model;
#[path = "common/processes.rs"]
mod processes;

use std::error::Error;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::browser::{Frame, Jar};
use findsyoujobs_core::clock::{Clock, Deadline, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_store::Store;
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use model::{connect_to, streamed};
use processes::chrome_is_gone;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::select;
use tokio::sync::watch::Receiver;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const NOW: i64 = 1_798_102_800_000;
const RESUME: &str = "\
# Asha Verma

asha@example.com | +91 98765 43210 | Pune, India

## Summary

Backend engineer with 6 years in payments.

## Experience

**Senior engineer, Brightwater, Mar 2021 - Present**

- Moved 40 services to Kafka with no lost message

**Engineer, Harbour Bank, Jun 2018 - Feb 2021**

- Wrote the refunds service in Go

## Education

B.Tech Computer Science, COEP, 2018

## Skills

- **Data:** Redis, PostgreSQL, Kafka
";
const TAILORED: &str =
    r#"{"lines":[{"id":1},{"id":4,"keep":[3,2,1]},{"id":2},{"id":3}],"notes":[]}"#;

/// 1 run of the app on a data folder, with its queue going.
struct App {
    ctx: Ctx,
    seam: Seam,
    dispatcher: Dispatcher,
    folder: TempDir,
}

impl App {
    async fn start() -> Outcome<Self> {
        let folder = TempDir::new()?;
        let (clock, seam) = Clock::seam(NOW, 0);
        let store = Arc::new(Store::open(folder.path())?);
        let ctx = Ctx {
            secrets: Secrets::in_memory()?,
            ..Ctx::new(folder.path().to_owned(), store, Arc::new(clock))?
        };
        tokio::spawn(dispatch_loop(ctx.clone()));
        Ok(Self {
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            ctx,
            seam,
            folder,
        })
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
    }

    /// An application for the job at `posting`, with its resume written.
    async fn application(&self, llm: &FakeLlm, posting: String) -> Outcome<Value> {
        connect_to(llm, &self.ctx).await?;
        self.call("llm.routes.set", json!({ "kind": "extract" }))
            .await?;
        let resume =
            json!({ "markdown": RESUME, "source_format": "typed", "source_filename": null });
        self.call("resume.save", resume).await?;
        let job = ScannedJob {
            canonical_url: Some(posting),
            fingerprint: None,
            title: "Data engineer".to_owned(),
            company: "Kelpie Pay".to_owned(),
            location_text: "Pune, Maharashtra, India".to_owned(),
            workplace: "onsite",
            description: "We run payments on Kafka and Postgres.".to_owned(),
            posted_at: Some(NOW),
            posted_text: String::new(),
            pay: Pay::default(),
            source: "greenhouse",
            board_url: None,
            job_types: "[]".to_owned(),
            trust_flags: "[]".to_owned(),
            search_text: "data engineer".to_owned(),
            role_key: None,
        };
        let insert = move |db: &_| jobs::insert(db, &job, NOW);
        let job = self.ctx.store.write(insert).await?;
        llm.script(streamed(TAILORED));
        let application = self.call("jobs.apply", json!({ "id": job })).await?;
        Ok(application["card"]["id"].clone())
    }

    /// Waits until the app names as many live pages as this, which the core says by an event.
    async fn pages(&self, count: usize) -> Outcome<Vec<Value>> {
        let wait = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let pages = self.call("browser.pages", json!({})).await?;
                let pages = pages["pages"].as_array().cloned().unwrap_or_default();
                if pages.len() == count {
                    return Ok(pages);
                }
                while !matches!(events.recv().await?, Event::PagesChanged) {}
            }
        };
        soon(&self.seam, wait).await?
    }

    /// The next picture that `is_it` takes.
    async fn frame(
        &self,
        frames: &mut Receiver<Option<Frame>>,
        is_it: impl Fn(&Frame) -> bool,
    ) -> Outcome<Frame> {
        let next = async {
            let frame = frames.wait_for(|frame| frame.as_ref().is_some_and(&is_it));
            frame.await?.clone().ok_or_else(|| "no frame".into())
        };
        let next = soon(&self.seam, next).await??;
        frames.mark_unchanged();
        Ok(next)
    }

    /// Ends the app's Chrome, and proves that none is left on its folder.
    async fn close_chrome(&self) -> Outcome {
        self.ctx.browser.close().await;
        chrome_is_gone(self.folder.path()).await
    }
}

/// Fails once a minute goes by in which `wait` neither ends nor begins a wait on the app's own clock,
/// which stands still in these tests.
async fn soon<T>(seam: &Seam, wait: impl Future<Output = Outcome<T>>) -> Outcome<Outcome<T>> {
    let (clock, limit) = (Clock::start(0), Deadline::lasting(Duration::from_mins(1)));
    let (mut wait, mut waits) = (pin!(wait), seam.waits());
    loop {
        let step = async {
            select! {
                biased;
                done = &mut wait => Ok(Some(done)),
                begun = waits.changed() => begun.map(|()| None),
            }
        };
        if let Some(done) = clock.within(limit, step).await?? {
            return Ok(done);
        }
    }
}

const PAINT: &str = "document.documentElement.style.background = 'black'";

#[tokio::test]
async fn a_page_is_live_until_its_run_lets_it_go() -> Outcome {
    let app = App::start().await?;
    assert!(app.pages(0).await?.is_empty());
    let tab = app.ctx.browser.open(Jar::Profile).await?;
    let run = app
        .ctx
        .live
        .watch(Some("an application".into()), tab.page());
    let live = app.pages(1).await?;
    assert_eq!(live[0]["application_id"], "an application");

    let mut frames = app.dispatcher.frames();
    assert!(frames.borrow().is_none(), "a frame nobody asked for");
    let view = json!({ "page": live[0]["id"], "width": 676, "height": 500 });
    app.call("browser.show", view.clone()).await?;
    let first = app.frame(&mut frames, |_| true).await?;
    assert_eq!(live[0]["id"], first.page);
    assert!(first.jpeg.starts_with(b"\xff\xd8"));

    app.call("browser.hide", json!({})).await?;
    assert!(frames.borrow_and_update().is_none(), "the view is hidden");
    app.call("browser.show", view.clone()).await?;
    app.frame(&mut frames, |_| true).await?;
    tab.page().read(PAINT).await?;
    app.frame(&mut frames, |frame| frame.jpeg != first.jpeg)
        .await?;

    drop(run);
    assert!(app.pages(0).await?.is_empty());
    let gone = app.call("browser.show", view).await;
    assert_eq!(
        gone.err().map(|error| error.code()),
        Some(ErrorCode::PageClosed)
    );
    tab.close().await?;
    app.close_chrome().await
}

#[tokio::test]
async fn a_view_follows_its_run_into_another_tab() -> Outcome {
    let app = App::start().await?;
    let first = app.ctx.browser.open(Jar::Profile).await?;
    let second = app.ctx.browser.open(Jar::Profile).await?;
    let run = app
        .ctx
        .live
        .watch(Some("an application".into()), first.page());
    let live = app.pages(1).await?;
    let mut frames = app.dispatcher.frames();
    let view = json!({ "page": live[0]["id"], "width": 676, "height": 500 });
    app.call("browser.show", view).await?;
    app.frame(&mut frames, |_| true).await?;

    run.moved_to(second.page()).await;
    let moved = app.frame(&mut frames, |_| true).await?;
    assert_eq!(live[0]["id"], moved.page);
    second.page().read(PAINT).await?;
    app.frame(&mut frames, |frame| frame.jpeg != moved.jpeg)
        .await?;

    drop(run);
    assert!(app.pages(0).await?.is_empty());
    first.close().await?;
    second.close().await?;
    app.close_chrome().await
}

#[tokio::test]
async fn no_page_is_live_before_its_posting_answers() -> Outcome {
    let app = App::start().await?;
    let (llm, slow) = (FakeLlm::start().await?, FakeLlm::start().await?);
    let (reply, asked, _never) = Reply::nothing().hold();
    slow.script(reply);
    let posting = format!("{}/posting", slow.url());
    let id = app.application(&llm, posting).await?;
    let form = app.call("apply.start", json!({ "id": id })).await?;
    soon(&app.seam, async { Ok(asked.await?) }).await??;
    let listed = app.call("browser.pages", json!({})).await?;
    assert_eq!(listed["pages"], json!([]), "a blank tab is live");
    let run = json!({ "id": form["going"]["operation_id"] });
    app.call("operations.cancel", run).await?;
    let left = async { Ok(slow.until_a_client_left().await?) };
    soon(&app.seam, left).await??;
    app.close_chrome().await
}
