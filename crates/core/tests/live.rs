//! The candidate watches the page that a run works on: a real store on the disk, the real runner and
//! the real Chrome on blank tabs. An employer's own live form proves the rest.
//! The app has no pipe to Chrome on Windows yet, so these run on macOS and Linux.
#![cfg(unix)]

#[path = "common/model.rs"]
mod model;
#[path = "common/processes.rs"]
mod processes;
#[path = "../../sources/tests/sources/server.rs"]
#[expect(
    dead_code,
    reason = "the board readers' own tests use the rest of this server"
)]
mod server;

use std::error::Error;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::browser::{Answers, Frame, Jar, Key, PageError};
use findsyoujobs_core::clock::{Clock, Deadline, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use findsyoujobs_core::people::Module;
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_people::{
    Act, Ask, Broke, Fault, Found, FromModule, ModuleEnd, Request, Stroke, ToModule, Who,
};
use findsyoujobs_store::Store;
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use model::{connect_to, streamed};
use processes::chrome_is_gone;
use serde_json::{Value, json};
use server::{Server, ok, reply};
use tempfile::TempDir;
use tokio::select;
use tokio::sync::broadcast;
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
        Self::on_a_site(None).await
    }

    async fn on_a_site(people: Option<Module>) -> Outcome<Self> {
        let folder = TempDir::new()?;
        let (clock, seam) = Clock::seam(NOW, 0);
        let store = Arc::new(Store::open(folder.path())?);
        let ctx = Ctx {
            secrets: Secrets::in_memory()?,
            people,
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

    /// Waits until the live pages are as `is_there` wants them. The core says each change by an event.
    async fn pages_once(&self, is_there: impl Fn(&[Value]) -> bool) -> Outcome<Vec<Value>> {
        let wait = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let pages = self.call("browser.pages", json!({})).await?;
                let pages = pages["pages"].as_array().cloned().unwrap_or_default();
                if is_there(&pages) {
                    return Ok(pages);
                }
                while !matches!(events.recv().await?, Event::PagesChanged) {}
            }
        };
        soon(&self.seam, wait).await?
    }

    /// The account on the site of people, once no sign-in runs any more.
    async fn after_the_sign_in(&self) -> Outcome<Value> {
        let wait = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let account = self.call("people.get", json!({})).await?;
                if account["signing_in"].is_null() {
                    return Ok(account);
                }
                events.recv().await?;
            }
        };
        soon(&self.seam, wait).await?
    }

    async fn pages(&self, count: usize) -> Outcome<Vec<Value>> {
        self.pages_once(|pages| pages.len() == count).await
    }

    /// Waits for the events that lead the window to this address.
    async fn hears_of(&self, events: &mut broadcast::Receiver<Event>, url: &str) -> Outcome {
        let wait = async {
            loop {
                if matches!(events.recv().await?, Event::PagesChanged)
                    && self.call("browser.pages", json!({})).await?["pages"][0]["url"] == url
                {
                    return Ok(());
                }
            }
        };
        soon(&self.seam, wait).await?
    }

    /// Lets seconds pass on the app's clock while it counts the pictures of the page on screen, until the
    /// count that it tells is as `is_there` wants it.
    async fn counts_pictures(&self, is_there: impl Fn(u64) -> bool) -> Outcome {
        let mut waits = self.seam.waits();
        let mut told = pin!(self.pages_once(|pages| {
            let page = pages.first();
            page.and_then(|page| page["frames_a_second"].as_u64())
                .is_some_and(&is_there)
        }));
        for _ in 0..100 {
            self.seam.run(Duration::from_secs(1));
            select! {
                biased;
                pages = &mut told => return pages.map(drop),
                begun = waits.changed() => begun?,
            }
        }
        Err("100 seconds went by without that count".into())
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
async fn the_window_hears_that_a_page_it_shows_went_elsewhere_and_how_many_pictures_come() -> Outcome
{
    let app = App::start().await?;
    let tab = app.ctx.browser.open(Jar::Profile).await?;
    let run = app
        .ctx
        .live
        .watch(Some("an application".into()), tab.page());
    let live = app.pages(1).await?;
    assert_eq!(live[0]["url"], "about:blank");
    assert_eq!(live[0]["frames_a_second"], 0, "nobody watches");

    let mut frames = app.dispatcher.frames();
    let view = json!({ "page": live[0]["id"], "width": 676, "height": 500 });
    app.call("browser.show", view).await?;
    app.frame(&mut frames, |_| true).await?;
    let mut events = app.ctx.events.subscribe();
    tab.page().navigate("about:blank?next").await?;
    app.hears_of(&mut events, "about:blank?next").await?;
    tab.page().read("location.hash = 'application'").await?;
    app.hears_of(&mut events, "about:blank?next#application")
        .await?;

    app.counts_pictures(|count| count > 0).await?;
    app.counts_pictures(|count| count == 0).await?;
    app.call("browser.hide", json!({})).await?;
    drop(run);
    tab.close().await?;
    app.close_chrome().await
}

#[tokio::test]
async fn the_window_hears_how_far_a_form_is_each_time_that_changes() -> Outcome {
    let app = App::start().await?;
    let tab = app.ctx.browser.open(Jar::Profile).await?;
    let run = app
        .ctx
        .live
        .watch(Some("an application".into()), tab.page());
    let live = app.pages(1).await?;
    assert_eq!(live[0]["answers"], Value::Null, "nobody read a form yet");

    let mut events = app.ctx.events.subscribe();
    for (filled, left) in [(12, 11), (13, 10)] {
        run.answered(Answers { filled, left });
        assert!(matches!(events.try_recv()?, Event::PagesChanged));
        let live = app.pages(1).await?;
        let told = json!({ "filled": filled, "left": left });
        assert_eq!(live[0]["answers"], told);
        run.answered(Answers { filled, left });
        assert!(events.is_empty(), "the window heard the same count twice");
    }

    drop(run);
    tab.close().await?;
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

fn at(event: &Value) -> Value {
    json!({ "page": 1, "events": [event] })
}

#[tokio::test]
async fn r9_5_the_candidate_drives_a_live_page_from_take_control_to_hand_back() -> Outcome {
    let app = App::start().await?;
    let tab = app.ctx.browser.open(Jar::Profile).await?;
    let run = app
        .ctx
        .live
        .watch(Some("an application".into()), tab.page());
    let live = app.pages(1).await?;
    assert_eq!(live[0]["is_taken"], false);
    let hears = "globalThis.heard = []; for (const name of ['mousedown', 'mousemove', 'keydown'])
        addEventListener(name, ({ type, clientX, clientY, key, detail }) =>
            globalThis.heard.push(type === 'keydown' ? key : [type, clientX / innerWidth, Math.round(clientY / innerHeight * 100), detail]))";
    tab.page().read(hears).await?;
    let mouse = |action: &str, x: f64| json!({ "type": "mouse", "action": action, "x": x, "y": 0.5, "held": false, "wheel": 0.0 });
    let press = mouse("mousePressed", 0.25);
    let early = app.call("browser.input", at(&press)).await;
    let not_yours = (ErrorCode::BrowserFailed, "not_in_control".to_owned());
    let why = |error: CoreError| (error.code(), error.detail().to_owned());
    assert_eq!(early.map_err(why), Err(not_yours.clone()));

    let mut events = app.ctx.events.subscribe();
    app.call("browser.take_control", json!({ "page": 1 }))
        .await?;
    assert!(matches!(events.try_recv()?, Event::PagesChanged));
    assert_eq!(app.pages(1).await?[0]["is_taken"], true);
    let key = json!({ "type": "key", "down": true, "key": "k", "code": "KeyK", "key_code": 75 });
    let lift = mouse("mouseReleased", 0.25);
    let aside = mouse("mouseMoved", 0.75);
    let all = json!({ "page": 1, "events": [press, lift, aside, key] });
    app.call("browser.input", all).await?;
    let heard = tab.page().read("globalThis.heard").await?;
    let wanted = json!([["mousedown", 0.25, 50, 1], ["mousemove", 0.75, 50, 0], "k"]);
    assert_eq!(heard, wanted);
    let root = tab.page().find("html").await?;
    let own = tab.page().press(&root, Key::Escape).await;
    assert_eq!(own, Err(PageError::TakenOver));

    app.call("browser.hand_back", json!({ "page": 1 })).await?;
    assert!(matches!(events.try_recv()?, Event::PagesChanged));
    assert_eq!(app.pages(1).await?[0]["is_taken"], false);
    let late = app.call("browser.input", at(&aside)).await;
    assert_eq!(late.map_err(why), Err(not_yours));

    drop(run);
    for action in ["browser.take_control", "browser.hand_back"] {
        let gone = app.call(action, json!({ "page": 1 })).await;
        let refused = gone.map_err(|error| error.code());
        assert_eq!(refused, Err(ErrorCode::PageClosed), "{action}");
    }
    tab.close().await?;
    app.close_chrome().await
}

/// A site that signs people in through a window that its page opens. In that window, "x" closes it and any
/// other key lets the candidate in.
fn a_site_with_a_second_window() -> Module {
    const PAGE: &str = "() => {
        addEventListener('keydown', () => {
            const apart = open('about:blank?apart');
            apart.addEventListener('keydown', ({ key }) => {
                if (key !== 'x') document.body.append('in');
                apart.close();
            });
        });
        return [];
    }";
    const IS_IN: &str = "() => document.body.textContent === 'in' || null";

    a_site_that_acts(&[
        Act::Read {
            script: PAGE.to_owned(),
        },
        Act::Await {
            script: IS_IN.to_owned(),
            who: Who::Candidate,
        },
    ])
}

/// A site that does these acts in a row, and then lets the candidate in.
fn a_site_that_acts(acts: &[Act]) -> Module {
    async fn done(acts: Vec<Act>, end: &mut ModuleEnd) -> Result<Found, Fault> {
        for act in acts {
            assert!(end.to_app.send(FromModule::Browser(act)).await.is_ok());
            match end.from_app.recv().await {
                Some(ToModule::Browser(Ok(_))) => {}
                Some(ToModule::Browser(Err(Broke::TimedOut { detail }))) => {
                    return Err(Fault::TimedOut { wanted: detail });
                }
                answer => {
                    let detail = format!("the page answers {answer:?}");
                    return Err(Fault::Transient { detail });
                }
            }
        }
        Ok(Found::Session {
            name: "Asha Verma".to_owned(),
        })
    }

    async fn serve(request: Request, mut end: ModuleEnd, acts: Vec<Act>) {
        let found = if let Ask::Budgets { .. } = request.ask {
            Ok(Found::Budgets { budgets: vec![] })
        } else {
            done(acts, &mut end).await
        };
        let said = found.map_or_else(FromModule::Error, FromModule::Result);
        if end.to_app.send(said).await.is_err() {
            eprintln!("the app left before the answer");
        }
    }

    let acts = acts.to_vec();
    Module {
        name: "Peoplesite",
        origin: "https://people.example".to_owned(),
        sent: "/sent/",
        serve: Arc::new(move |request, end| Box::pin(serve(request, end, acts.clone()))),
    }
}

/// A site that shows a page the module does not know. Its text sits in an open shadow root.
fn a_site_that_changed() -> Module {
    const PAGE: &str = "() => {
        const inside = document.body.appendChild(document.createElement('main')).attachShadow({ mode: 'open' });
        inside.innerHTML = '<p>a new kind of page</p>';
        return [];
    }";

    async fn serve(request: Request, mut end: ModuleEnd) {
        let said = if let Ask::Budgets { .. } = request.ask {
            FromModule::Result(Found::Budgets { budgets: vec![] })
        } else {
            let script = PAGE.to_owned();
            let act = FromModule::Browser(Act::Read { script });
            assert!(end.to_app.send(act).await.is_ok());
            assert!(end.from_app.recv().await.is_some());
            FromModule::Error(Fault::PageChanged {
                wanted: "the candidate's own picture".to_owned(),
            })
        };
        assert!(end.to_app.send(said).await.is_ok());
    }

    Module {
        serve: Arc::new(|request, end| Box::pin(serve(request, end))),
        ..a_site_with_a_second_window()
    }
}

/// Why the next run that fails did.
async fn why_it_ended(app: &App, events: &mut broadcast::Receiver<Event>) -> Outcome<ErrorCode> {
    let ended = async {
        loop {
            if let Event::OperationChanged {
                error_code: Some(code),
                ..
            } = events.recv().await?
            {
                return Ok(code);
            }
        }
    };
    soon(&app.seam, ended).await?
}

#[tokio::test]
async fn a_page_the_app_does_not_know_stays_on_the_disk_for_whoever_fixes_the_reader() -> Outcome {
    let app = App::on_a_site(Some(a_site_that_changed())).await?;
    let mut events = app.ctx.events.subscribe();
    app.call("people.connect", json!({})).await?;
    assert_eq!(
        why_it_ended(&app, &mut events).await?,
        ErrorCode::SiteChanged
    );
    let kept = app.folder.path().join("people-pages");
    let page = std::fs::read_to_string(kept.join("people_sign_in.html"))?;
    assert!(page.contains("the candidate's own picture"), "{page}");
    assert!(page.contains("<p>a new kind of page</p>"), "{page}");
    let picture = std::fs::read(kept.join("people_sign_in.png"))?;
    assert!(picture.starts_with(b"\x89PNG"));
    app.call("people.disconnect", json!({})).await?;
    assert!(!kept.exists(), "a page of the site outlived the account");
    app.call("people.disconnect", json!({})).await?;
    app.close_chrome().await
}

#[tokio::test]
async fn the_window_shows_no_page_of_the_site_that_the_app_still_opens() -> Outcome {
    let app = App::on_a_site(Some(a_site_that_changed())).await?;
    let mut events = app.ctx.events.subscribe();
    app.call("people.connect", json!({})).await?;
    let ended = async {
        let mut has_shown = false;
        loop {
            match events.recv().await? {
                Event::PagesChanged => has_shown = true,
                Event::OperationChanged {
                    error_code: Some(_),
                    ..
                } => return Outcome::Ok(has_shown),
                _ => {}
            }
        }
    };
    let has_shown = soon(&app.seam, ended).await??;
    assert!(!has_shown, "a blank page stood where the sign-in comes");
    app.close_chrome().await
}

fn is_theirs_at(url: &str) -> impl Fn(&[Value]) -> bool {
    move |pages| pages.len() == 1 && pages[0]["is_taken"] == true && pages[0]["url"] == url
}

#[tokio::test]
async fn the_candidate_signs_in_on_the_sites_page_and_in_a_window_that_it_opens() -> Outcome {
    let app = App::on_a_site(Some(a_site_with_a_second_window())).await?;
    let presses = async |key: &str| {
        let key =
            json!({ "type": "key", "down": true, "key": key, "code": "KeyX", "key_code": 88 });
        app.call("browser.input", at(&key)).await
    };
    app.call("people.connect", json!({})).await?;
    let live = app.pages_once(is_theirs_at("about:blank")).await?;
    assert_eq!(live[0]["application_id"], Value::Null);

    presses("a").await?;
    app.pages_once(is_theirs_at("about:blank?apart")).await?;
    presses("x").await?;
    app.pages_once(is_theirs_at("about:blank")).await?;

    presses("a").await?;
    app.pages_once(is_theirs_at("about:blank?apart")).await?;
    presses("k").await?;
    app.pages(0).await?;
    let account = app.after_the_sign_in().await?;
    assert_eq!(account["state"], "connected");
    assert_eq!(account["name"], "Asha Verma");
    app.close_chrome().await
}

#[tokio::test]
async fn cancel_ends_a_sign_in_at_once_while_a_window_of_its_page_stands_open() -> Outcome {
    let app = App::on_a_site(Some(a_site_with_a_second_window())).await?;
    let account = app.call("people.connect", json!({})).await?;
    app.pages_once(is_theirs_at("about:blank")).await?;
    let key = json!({ "type": "key", "down": true, "key": "a", "code": "KeyA", "key_code": 65 });
    app.call("browser.input", at(&key)).await?;
    app.pages_once(is_theirs_at("about:blank?apart")).await?;
    app.call("operations.cancel", json!({ "id": account["signing_in"] }))
        .await?;
    app.pages(0).await?;
    let account = app.after_the_sign_in().await?;
    assert_eq!(account["state"], "off");
    app.close_chrome().await
}

/// The server's word that a page asked it for this address.
async fn asked_for(app: &App, server: &Server, path: &str) -> Outcome {
    let mut seen = server.seen.subscribe();
    let asks = async {
        seen.wait_for(|seen| seen.iter().any(|one| one.path == path))
            .await?;
        Ok(())
    };
    soon(&app.seam, asks).await?
}

/// A slow page and a changed one look the same to the app, so it says which wait ran out and keeps the page.
#[tokio::test]
async fn a_page_that_never_shows_what_the_site_waits_for_ends_the_run_as_timed_out() -> Outcome {
    const FACE: &str =
        "(verbs) => (() => ({ face: () => { fetch('/looked'); return null; } }))(verbs).face()";
    let server = Server::plain(|_| ok("")).await?;
    let site = a_site_that_acts(&[
        Act::Open {
            url: format!("http://{}/", server.address),
        },
        Act::Await {
            script: FACE.to_owned(),
            who: Who::Page,
        },
    ]);
    let app = App::on_a_site(Some(site)).await?;
    let mut events = app.ctx.events.subscribe();
    app.call("people.connect", json!({})).await?;
    asked_for(&app, &server, "/looked").await?;
    app.seam.run(Duration::from_secs(20));
    assert_eq!(
        why_it_ended(&app, &mut events).await?,
        ErrorCode::BrowserTimedOut
    );
    let kept = app.folder.path().join("people-pages/people_sign_in.html");
    let page = std::fs::read_to_string(kept)?;
    assert!(page.contains("wanted: \"face()\""), "{page}");
    app.close_chrome().await
}

/// The plan of these 2 letters takes 6 seconds, so its act may take 22. A read of a page may take 10.
#[tokio::test]
async fn r12_9_a_text_is_typed_for_as_long_as_its_plan_says() -> Outcome {
    const FORM: &str = include_str!("../../../fixtures/apply/jazzhr-attach-resume.html");
    const TELL: &str = "() => {
        const field = document.querySelector('#resumator-firstname-value');
        field.addEventListener('input', () => fetch(`/typed/${field.value}`));
        return [];
    }";
    const FIELD: &str = "() => [[document.querySelector('#resumator-firstname-value'), null]]";
    let server = Server::plain(|request| {
        let html = [("content-type", "text/html; charset=utf-8")];
        if request.path == "/" {
            reply(200, &html, FORM.as_bytes())
        } else {
            ok("")
        }
    })
    .await?;
    let keys = [(0, 'A'), (6_000, 'b')].map(|(gap_ms, character)| Stroke { gap_ms, character });
    let site = a_site_that_acts(&[
        Act::Open {
            url: format!("http://{}/", server.address),
        },
        Act::Read {
            script: TELL.to_owned(),
        },
        Act::Type {
            find: FIELD.to_owned(),
            keys: keys.to_vec(),
        },
    ]);
    let app = App::on_a_site(Some(site)).await?;
    app.call("people.connect", json!({})).await?;
    asked_for(&app, &server, "/typed/A").await?;
    app.seam.run(Duration::from_secs(20));
    let account = app.after_the_sign_in().await?;
    assert_eq!(account["name"], "Asha Verma", "{account:#}");
    asked_for(&app, &server, "/typed/Ab").await?;
    app.close_chrome().await
}
