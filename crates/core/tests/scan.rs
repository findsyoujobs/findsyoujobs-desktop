//! A scan from the click to the list: recorded job boards served over HTTPS, the real runner, and
//! a real store on the disk.

#[path = "scan/crash.rs"]
mod crash;
#[path = "scan/first.rs"]
mod first;
#[cfg(unix)]
#[path = "scan/in_chrome.rs"]
mod in_chrome;
#[path = "scan/left_out.rs"]
mod left_out;
#[path = "scan/list.rs"]
mod list;
#[path = "../../cdp/tests/waits/look.rs"]
mod look;
#[path = "common/model.rs"]
mod model;
#[path = "scan/newest.rs"]
mod newest;
#[path = "scan/pages.rs"]
mod pages;
#[path = "scan/preferences.rs"]
mod preferences;
#[path = "common/price.rs"]
mod price;
#[cfg(unix)]
#[path = "../../cdp/tests/program/mod.rs"]
mod program;
#[path = "scan/refresh.rs"]
mod refresh;
#[path = "scan/registry.rs"]
mod registry;
#[path = "scan/retries.rs"]
mod retries;
#[path = "scan/schedule.rs"]
mod schedule;
#[path = "scan/score.rs"]
mod score;
#[path = "../../sources/tests/sources/server.rs"]
#[expect(
    dead_code,
    reason = "the board readers' own tests use the rest of this server"
)]
mod server;
#[path = "common/site.rs"]
mod site;
#[path = "scan/twins.rs"]
mod twins;
#[path = "scan/unclear.rs"]
mod unclear;
#[path = "scan/unread.rs"]
mod unread;
#[path = "scan/writes.rs"]
mod writes;

use std::collections::{BTreeSet, HashMap};
use std::error::Error;
use std::fs;
use std::mem;
use std::path::Path;
use std::pin::pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Deadline, Seam, TimedOut};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::scan;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_sources::http::{Http, Network};
use findsyoujobs_store::{Connection, Store};
use look::what_the_chromes_do;
use serde_json::{Value, json};
use server::{Answer, Server, ok, reply};
use site::a_site;
use tempfile::TempDir;
use tokio::sync::{Notify, broadcast};
use tokio::time::Instant;

type Outcome = Result<(), Box<dyn Error>>;

const HANGS: Deadline = Deadline::lasting(Duration::from_secs(30));
const A_MINUTE: Duration = Duration::from_mins(1);
/// How long the app waits for the first answer of a Chrome before it starts 1 more.
const STANDS_STILL: Duration = Duration::from_secs(15);
const DAY: i64 = 86_400_000;
/// 2026-12-24 at 09:00 UTC.
const NOW: i64 = 1_798_102_800_000;
const GREENHOUSE: &str = "https://boards.greenhouse.io/acme";
const LEVER: &str = "https://jobs.lever.co/acme";
const GREENHOUSE_API: &str = "boards-api.greenhouse.io/v1/boards/acme/jobs?content=true";
const LEVER_API: &str = "api.lever.co/v0/postings/acme?mode=json";
const HOSTS: &[&str] = &[
    "boards-api.greenhouse.io",
    "api.lever.co",
    "jobs.lever.co",
    "acme.bamboohr.com",
    "thelabnyc.bamboohr.com",
    "aimpoint-digital.breezy.hr",
    "api.smartrecruiters.com",
    "nvidia.wd5.myworkdayjobs.com",
    "remotive.com",
    "jobicy.com",
];

#[derive(Clone)]
enum Page {
    Text(String),
    Status(u16),
    /// The text, once the test rings the bell.
    After(Arc<Notify>, String),
    Never,
    /// The connection ends with no answer.
    Cut,
    /// Status 429, with this `Retry-After`.
    SlowDown(Option<&'static str>),
    /// 1 page a request, in this order. The last one stays.
    InTurn(Vec<Page>),
}

/// The job boards as their own servers would answer. A test changes a page between 2 scans.
#[derive(Clone, Default)]
struct Boards(Arc<Mutex<HashMap<String, Page>>>);

impl Boards {
    fn set(&self, address: &str, page: Page) {
        let mut pages = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        pages.insert(address.to_owned(), page);
    }

    fn list(&self, address: &str, jobs: &[Value]) {
        let body = if address == LEVER_API {
            json!(jobs)
        } else {
            json!({ "jobs": jobs })
        };
        self.set(address, Page::Text(body.to_string()));
    }

    fn next(&self, address: &str) -> Option<Page> {
        let mut pages = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match pages.get_mut(address)? {
            Page::InTurn(turns) if turns.len() > 1 => Some(turns.remove(0)),
            Page::InTurn(turns) => turns.first().cloned(),
            page => Some(page.clone()),
        }
    }

    async fn serve(&self) -> Result<Server, Box<dyn Error>> {
        let boards = self.clone();
        Server::tls(HOSTS, move |request| {
            match boards.next(&format!("{}{}", request.host, request.path)) {
                Some(Page::Text(body)) => ok(&body),
                Some(Page::Status(status)) => reply(status, &[], b"no"),
                Some(Page::After(bell, body)) => match ok(&body) {
                    Answer::Whole(answer) => Answer::After(bell, answer),
                    held => held,
                },
                Some(Page::Never) => Answer::After(Arc::new(Notify::new()), Vec::new()),
                Some(Page::Cut) => Answer::Whole(Vec::new()),
                Some(Page::SlowDown(Some(asked))) => reply(429, &[("retry-after", asked)], b""),
                Some(Page::SlowDown(None)) => reply(429, &[], b""),
                Some(Page::InTurn(_)) | None => reply(404, &[], b"not here"),
            }
        })
        .await
    }
}

fn fixture(name: &str) -> Result<String, std::io::Error> {
    let root = env!("CARGO_MANIFEST_DIR");
    std::fs::read_to_string(format!("{root}/../../fixtures/sources/{name}"))
}

const DUTIES: &str = "You own the billing service from its database to its screens. You talk to the \
    customers who use it every week, you write down what breaks for them, and you ship the fix \
    yourself. You review the work of 3 other engineers and you are on call 1 week in 6.";

fn greenhouse_job(number: u32, title: &str, place: &str, published: &str) -> Value {
    json!({
        "absolute_url": format!("https://boards.greenhouse.io/acme/jobs/{number}"),
        "title": title,
        "company_name": "Acme",
        "location": { "name": place },
        "first_published": published,
        "content": DUTIES,
    })
}

fn lever_job(id: &str, title: &str, place: &str, created_at: i64) -> Value {
    json!({
        "hostedUrl": format!("https://jobs.lever.co/acme/{id}"),
        "text": title,
        "categories": { "location": place },
        "createdAt": created_at,
        "description": DUTIES,
    })
}

/// 1 run of the app on a data folder, with its queue going.
struct App {
    boards: Boards,
    server: Server,
    ctx: Ctx,
    seam: Arc<Seam>,
    dispatcher: Dispatcher,
    folder: TempDir,
}

fn core(folder: &Path, mut network: Network, now: i64) -> Result<(Ctx, Seam), Box<dyn Error>> {
    let (clock, seam) = Clock::seam(now, 0);
    let clock = Arc::new(clock);
    let (started, time) = (Instant::now(), clock.clone());
    network.now = Arc::new(move || {
        started + Duration::from_millis(time.running().try_into().unwrap_or_default())
    });
    let store = Arc::new(Store::open(folder)?);
    let mut ctx = Ctx::new(folder.to_owned(), store, clock)?;
    ctx.http = Arc::new(Http::with(network)?);
    ctx.secrets = Secrets::in_memory()?;
    ctx.job_boards = &[];
    ctx.people = Some(a_site());
    Ok((ctx, seam))
}

/// Takes every board out of the store but these.
async fn keep_boards(ctx: &Ctx, kept: &[&str]) -> Outcome {
    let kept = json!(kept).to_string();
    let drop = "DELETE FROM sources WHERE url NOT IN (SELECT value FROM json_each(?1))";
    let dropped = ctx.store.write(move |db| Ok(db.execute(drop, [kept])?));
    dropped.await?;
    Ok(())
}

impl App {
    /// The app with none of the boards it ships with, so a scan reads only the followed ones.
    async fn open(boards: Boards) -> Result<Self, Box<dyn Error>> {
        Self::with_registry(boards, &[]).await
    }

    /// The app on a new data folder, with only these of the boards it ships with.
    async fn with_registry(boards: Boards, kept: &[&str]) -> Result<Self, Box<dyn Error>> {
        let server = boards.serve().await?;
        let app = Self::on(TempDir::new()?, boards, server, NOW).await?;
        keep_boards(&app.ctx, kept).await?;
        Ok(app)
    }

    async fn on(
        folder: TempDir,
        boards: Boards,
        server: Server,
        now: i64,
    ) -> Result<Self, Box<dyn Error>> {
        let network = server.network();
        Self::on_network(folder, boards, server, network, now).await
    }

    async fn on_network(
        folder: TempDir,
        boards: Boards,
        server: Server,
        network: Network,
        now: i64,
    ) -> Result<Self, Box<dyn Error>> {
        let core = core(folder.path(), network, now)?;
        Self::start(folder, boards, server, core).await
    }

    async fn start(
        folder: TempDir,
        boards: Boards,
        server: Server,
        (ctx, seam): (Ctx, Seam),
    ) -> Result<Self, Box<dyn Error>> {
        ctx.runner.recover().await?;
        scan::recover(&ctx).await?;
        tokio::spawn(dispatch_loop(ctx.clone()));
        Ok(Self {
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            boards,
            server,
            ctx,
            seam: Arc::new(seam),
            folder,
        })
    }

    /// Quits the app, then starts it again on the same data folder.
    async fn restarted(self, now: i64) -> Result<Self, Box<dyn Error>> {
        self.ctx.store.close()?;
        Self::on(self.folder, self.boards, self.server, now).await
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
    }

    async fn follow(&self, urls: &[&str]) -> Outcome {
        for url in urls {
            self.call("sources.follow", json!({ "company": url }))
                .await?;
        }
        Ok(())
    }

    /// Asks for a scan, waits for its end, and returns every event it sent. A scan that hangs is one with no request
    /// to a board for 30 s. A scan of 100 pages takes longer on a busy computer.
    async fn scan(&self) -> Result<Vec<Value>, Box<dyn Error>> {
        let mut events = self.ctx.events.subscribe();
        let mut hears = self.server.seen.subscribe();
        let asked = self.call("scan.run", json!({})).await?;
        let (clock, mut end) = (
            Clock::start(0),
            pin!(until_its_end(&mut events, &asked["id"])),
        );
        loop {
            let step = async {
                tokio::select! {
                    biased;
                    heard = &mut end => heard.map(Some),
                    asked = hears.changed() => Ok(asked.map(|()| None)?),
                }
            };
            match clock.within(HANGS, step).await {
                Ok(Ok(Some(heard))) => return Ok(heard),
                Ok(asked) => drop(asked?),
                Err(TimedOut) => self.give_up_what_hangs()?,
            }
        }
    }

    /// The app's clock stands still in a test, so no deadline of the app ends what hangs. This passes 15 s there, and
    /// the app goes on as it does for a candidate. It fails when no wait of the app ends within a minute.
    fn give_up_what_hangs(&self) -> Outcome {
        let waits = self.seam.waits().borrow().clone();
        eprintln!("no board got a request for 30 s, and the app waits for {waits:?}");
        eprintln!("{}", what_the_chromes_do());
        if let Ok(log) = fs::read_to_string(self.folder.path().join("chrome.log")) {
            eprintln!("Chrome's log:\n{log}");
        }
        if !waits.iter().any(|wait| *wait <= A_MINUTE) {
            return Err(TimedOut.into());
        }
        self.seam.run(STANDS_STILL);
        Ok(())
    }

    /// Scans while the app's clock runs, so a pause that a board asks for ends in no time.
    async fn scan_as_time_passes(&self) -> Result<Vec<Value>, Box<dyn Error>> {
        tokio::select! {
            events = self.scan() => events,
            () = self.time_passes() => Err("the clock stopped".into()),
        }
    }

    async fn time_passes(&self) {
        loop {
            self.seam.run(Duration::from_secs(1));
            tokio::task::yield_now().await;
        }
    }

    async fn jobs(&self, query: Value) -> Result<Vec<Value>, Box<dyn Error>> {
        let list = self.call("jobs.list", query).await?;
        Ok(list["jobs"].as_array().ok_or("no list of jobs")?.clone())
    }

    async fn titles(&self, query: Value) -> Result<Vec<String>, Box<dyn Error>> {
        let jobs = self.jobs(query).await?;
        let titles = jobs.iter().filter_map(|job| job["title"].as_str());
        Ok(titles.map(str::to_owned).collect())
    }

    async fn followed(&self) -> Result<Vec<Value>, Box<dyn Error>> {
        let list = self.call("sources.list", json!({})).await?;
        Ok(list["sources"].as_array().ok_or("no sources")?.clone())
    }

    async fn job_boards(&self) -> Result<Vec<Value>, Box<dyn Error>> {
        let list = self.call("sources.list", json!({})).await?;
        Ok(list["job_boards"].as_array().ok_or("no boards")?.clone())
    }

    /// Turns a job board on or off.
    async fn turn(&self, source: &str, is_enabled: bool) -> Result<Value, CoreError> {
        let input = json!({ "source": source, "is_enabled": is_enabled });
        self.call("sources.set_enabled", input).await
    }
}

async fn ended(
    events: &mut broadcast::Receiver<Event>,
    id: &Value,
) -> Result<Vec<Value>, Box<dyn Error>> {
    let end = until_its_end(events, id);
    Clock::start(0).within(HANGS, end).await?
}

async fn until_its_end(
    events: &mut broadcast::Receiver<Event>,
    id: &Value,
) -> Result<Vec<Value>, Box<dyn Error>> {
    let mut heard = Vec::new();
    loop {
        let event = serde_json::to_value(events.recv().await?)?;
        if event["id"] != *id {
            continue;
        }
        let state = event["state"].clone();
        heard.push(event);
        if state != "queued" && state != "running" {
            return Ok(heard);
        }
    }
}

fn last(events: &[Value], field: &str) -> Value {
    events
        .last()
        .map_or(Value::Null, |event| event[field].clone())
}

#[tokio::test]
async fn the_jobs_of_2_followed_boards_are_listed_newest_first_and_survive_a_restart() -> Outcome {
    let boards = Boards::default();
    boards.set(GREENHOUSE_API, Page::Text(fixture("greenhouse.json")?));
    boards.set(LEVER_API, Page::Text(fixture("lever.json")?));
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, "https://jobs.lever.co/acme/1234?lever-source=x"])
        .await?;
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");

    let jobs = app.jobs(json!({})).await?;
    let shown: Vec<_> = jobs
        .iter()
        .map(|job| (job["title"].as_str(), job["company"].as_str()))
        .collect();
    let anthropic = Some("Anthropic");
    assert_eq!(
        shown,
        [
            (Some("Corporate Network Engineer"), anthropic),
            (Some("Forward Deployed Engineer"), anthropic),
            (Some("Forward Deployed Engineer"), anthropic),
            (Some("Forward Deployed AI Engineer"), Some("acme")),
            (Some("Forward Deployed AI Engineer"), Some("acme")),
            (Some("Forward Deployed Software Engineer"), Some("acme")),
        ]
    );
    let detail = app.call("jobs.get", json!({ "id": jobs[0]["id"] })).await?;
    assert_eq!(
        detail["url"],
        "https://job-boards.greenhouse.io/anthropic/jobs/5489564008"
    );
    assert_eq!(detail["workplace"], "remote");
    let text = detail["description"].as_str().unwrap_or_default();
    assert!(text.chars().count() > 1_000, "{text}");
    assert!(!text.contains('<'), "{text}");

    let app = app.restarted(NOW + 60_000).await?;
    assert_eq!(app.jobs(json!({})).await?, jobs);
    Ok(())
}

#[tokio::test]
async fn a_scan_reports_each_board_as_it_finishes() -> Outcome {
    let boards = Boards::default();
    boards.list(GREENHOUSE_API, &[]);
    boards.list(LEVER_API, &[]);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, LEVER]).await?;
    let events = app.scan().await?;
    let steps: Vec<_> = events
        .iter()
        .map(|event| (event["state"].as_str(), event["progress_note"].as_str()))
        .collect();
    let running = Some("running");
    assert_eq!(
        steps,
        [
            (Some("queued"), None),
            (running, None),
            (running, Some("0/2/0")),
            (running, Some("1/2/0")),
            (running, Some("2/2/0")),
            (Some("succeeded"), None),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_board_that_is_gone_or_broken_is_named_and_loses_no_job() -> Outcome {
    let boards = Boards::default();
    boards.list(
        GREENHOUSE_API,
        &[greenhouse_job(
            1,
            "Engineer",
            "Pune",
            "2026-12-20T00:00:00Z",
        )],
    );
    boards.set(LEVER_API, Page::Status(404));
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, LEVER]).await?;
    assert_eq!(app.followed().await?[0]["last_read"], Value::Null);
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    let read = |jobs: u32, failure: Value| json!({ "at": NOW, "jobs": jobs, "not_wanted": 0, "unread": 0, "failure": failure });
    let followed = app.followed().await?;
    assert_eq!(followed[0]["last_read"], read(1, Value::Null));
    assert_eq!(followed[0]["company"], "Acme");
    assert_eq!(followed[1]["last_read"], read(0, json!("board_closed")));
    assert_eq!(followed[1]["company"], Value::Null);

    for (broken, code) in [
        ("{\"jobs\": [{\"title\": ", "board_unreadable"),
        ("<html>We moved</html>", "board_unreadable"),
        ("{\"error\": \"none\"}", "board_unreadable"),
    ] {
        app.boards
            .set(GREENHOUSE_API, Page::Text(broken.to_owned()));
        assert_eq!(last(&app.scan().await?, "state"), "succeeded", "{broken}");
        assert_eq!(
            app.followed().await?[0]["last_read"],
            read(0, json!(code)),
            "{broken}"
        );
        let jobs = app.jobs(json!({})).await?;
        assert_eq!(jobs.len(), 1, "{broken}");
        assert_eq!(jobs[0]["is_closed"], false, "{broken}");
    }
    Ok(())
}

#[tokio::test]
async fn a_job_with_a_missing_field_is_left_out_and_the_others_are_kept() -> Outcome {
    let boards = Boards::default();
    let mut short = greenhouse_job(3, "Too short", "Pune", "2026-12-20T00:00:00Z");
    short["content"] = json!("Apply now.");
    boards.list(
        GREENHOUSE_API,
        &[
            json!({ "title": "No link" }),
            json!(7),
            greenhouse_job(2, "Engineer", "Pune", "not a date"),
            short,
        ],
    );
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    let jobs = app.jobs(json!({})).await?;
    let kept: Vec<_> = jobs
        .iter()
        .map(|job| (&job["title"], &job["is_text_short"]))
        .collect();
    let (short, engineer) = (json!("Too short"), json!("Engineer"));
    assert_eq!(kept, [(&short, &json!(true)), (&engineer, &json!(false))]);
    assert_eq!(jobs[1]["posted_at"], Value::Null);
    Ok(())
}

#[tokio::test]
async fn a_second_scan_adds_only_new_jobs_and_closes_the_ones_the_board_dropped() -> Outcome {
    let boards = Boards::default();
    let job = |number, title| greenhouse_job(number, title, "Pune", "2026-12-20T00:00:00Z");
    boards.list(GREENHOUSE_API, &[job(1, "Stays"), job(2, "Goes")]);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    assert_eq!(app.titles(json!({})).await?.len(), 2);
    app.boards
        .list(GREENHOUSE_API, &[job(1, "Stays"), job(3, "Comes")]);
    app.seam.move_wall(DAY + 1);
    app.scan().await?;
    let list = app.call("jobs.list", json!({})).await?;
    assert_eq!(
        list["counts"],
        json!({ "all": 2, "new": 1, "closed": 1, "trashed": 0, "left_out": 0 })
    );
    let open: BTreeSet<_> = app.titles(json!({})).await?.into_iter().collect();
    assert_eq!(open, BTreeSet::from(["Comes", "Stays"].map(str::to_owned)));
    assert_eq!(app.titles(json!({ "tab": "closed" })).await?, ["Goes"]);
    assert_eq!(app.titles(json!({ "tab": "new" })).await?, ["Comes"]);

    app.boards
        .list(GREENHOUSE_API, &[job(1, "Stays"), job(2, "Goes")]);
    app.seam.move_wall(1);
    app.scan().await?;
    let back: BTreeSet<_> = app.titles(json!({})).await?.into_iter().collect();
    assert_eq!(back, BTreeSet::from(["Goes", "Stays"].map(str::to_owned)));
    Ok(())
}

#[tokio::test]
async fn r5_9_the_same_job_on_2_boards_is_1_row_until_the_user_says_they_differ() -> Outcome {
    let boards = Boards::default();
    boards.list(
        GREENHOUSE_API,
        &[
            greenhouse_job(1, "Senior  Engineer", "Pune", "2026-12-20T00:00:00Z"),
            greenhouse_job(2, "Senior Engineer", "Berlin", "2026-12-19T00:00:00Z"),
            greenhouse_job(3, "Designer", "Berlin", "2026-12-18T00:00:00Z"),
        ],
    );
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    let flagged = |jobs: &[Value]| -> Vec<bool> {
        jobs.iter()
            .map(|job| job["is_duplicate"] == json!(true))
            .collect()
    };
    let one_board = app.jobs(json!({})).await?;
    assert_eq!(flagged(&one_board), [false; 3], "1 board lists 2 openings");

    app.boards.list(
        LEVER_API,
        &[lever_job("a", "Senior Engineer", "Pune", NOW - DAY)],
    );
    app.follow(&[LEVER]).await?;
    let report = app.reports_of(&app.scan().await?).await?[1].clone();
    assert_eq!(
        (
            &report["source"],
            &report["inserted"],
            &report["seen_again"]
        ),
        (&json!("lever"), &json!(0), &json!(1)),
        "{report}"
    );
    app.scan().await?;
    let list = app.call("jobs.list", json!({})).await?;
    assert_eq!(list["counts"]["all"], 3);
    assert_eq!(list["unfiltered"], 3);
    let jobs = app.jobs(json!({})).await?;
    assert_eq!(flagged(&jobs), [false; 3], "1 row needs no mark");

    let pune = app.call("jobs.get", json!({ "id": jobs[0]["id"] })).await?;
    let twins = pune["duplicates"].as_array().ok_or("no duplicates")?;
    assert_eq!(twins.len(), 1);
    assert_eq!(twins[0]["source"], "lever");
    assert_eq!(twins[0]["same_percent"], 100);
    assert_eq!(twins[0]["is_joined"], true);
    let lever = json!({ "id": twins[0]["id"] });
    let pair = json!({ "id": jobs[0]["id"], "other_id": twins[0]["id"] });
    app.call("jobs.dismiss_duplicate", pair).await?;
    app.scan().await?;
    let jobs = app.jobs(json!({})).await?;
    assert_eq!(flagged(&jobs), [true, false, true, false]);

    let twins = app.call("jobs.get", lever.clone()).await?["duplicates"].clone();
    assert_eq!(twins.as_array().map(Vec::len), Some(1));
    assert_eq!(twins[0]["is_joined"], false, "1 is in Berlin");
    let pair = json!({ "id": lever["id"], "other_id": twins[0]["id"] });
    app.call("jobs.dismiss_duplicate", pair).await?;
    app.scan().await?;
    assert_eq!(flagged(&app.jobs(json!({})).await?), [false; 4]);
    Ok(())
}

#[tokio::test]
async fn a_board_that_lists_1_role_twice_in_1_place_has_both_flagged() -> Outcome {
    let boards = Boards::default();
    let job = |number, place| greenhouse_job(number, "Engineer", place, "2026-12-20T00:00:00Z");
    boards.list(
        GREENHOUSE_API,
        &[job(1, "Pune"), job(2, "Pune"), job(3, "Berlin")],
    );
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    let mut flagged: Vec<_> = app
        .jobs(json!({}))
        .await?
        .iter()
        .map(|job| {
            (
                job["location"].to_string(),
                job["is_duplicate"] == json!(true),
            )
        })
        .collect();
    flagged.sort();
    let expected = [("Berlin", false), ("Pune", true), ("Pune", true)];
    assert_eq!(
        flagged,
        expected.map(|(place, twin)| (json!(place).to_string(), twin))
    );
    Ok(())
}

#[tokio::test]
async fn a_link_that_2_boards_list_is_1_job() -> Outcome {
    let boards = Boards::default();
    let link = "https://acme.example/careers?gh_jid=7";
    let mut on_greenhouse = greenhouse_job(7, "Engineer", "Pune", "2026-12-20T00:00:00Z");
    on_greenhouse["absolute_url"] = json!(format!("{link}&utm_source=feed"));
    let mut on_lever = lever_job("7", "Engineer", "Pune", NOW - DAY);
    on_lever["hostedUrl"] = json!(link);
    boards.list(GREENHOUSE_API, &[on_greenhouse]);
    boards.list(LEVER_API, &[on_lever]);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE, LEVER]).await?;
    app.scan().await?;
    let jobs = app.jobs(json!({})).await?;
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0]["is_duplicate"], false);
    Ok(())
}

#[tokio::test]
async fn a_scan_that_reaches_no_board_fails_as_a_lost_network_and_keeps_the_list() -> Outcome {
    let boards = Boards::default();
    boards.list(
        GREENHOUSE_API,
        &[greenhouse_job(
            1,
            "Engineer",
            "Pune",
            "2026-12-20T00:00:00Z",
        )],
    );
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    let mut offline = app.server.network();
    offline.lookup = Arc::new(|_| Box::pin(async { Err(std::io::Error::other("no network")) }));
    app.ctx.store.close()?;
    let (mut ctx, _seam) = core(app.folder.path(), offline, NOW + DAY)?;
    ctx.data_dir = app.folder.path().to_owned();
    tokio::spawn(dispatch_loop(ctx.clone()));
    let dispatcher = Dispatcher::start(ACTIONS, || ctx.clone())?;
    let mut events = ctx.events.subscribe();
    let asked = dispatcher.dispatch("scan.run", json!({})).await?;
    let events = ended(&mut events, &asked["id"]).await?;
    assert_eq!(last(&events, "state"), "failed");
    assert_eq!(last(&events, "error_code"), "network");
    let list = dispatcher.dispatch("jobs.list", json!({})).await?;
    assert_eq!(list["counts"]["all"], 1);
    assert_eq!(list["jobs"][0]["is_closed"], false);
    Ok(())
}

#[tokio::test]
async fn a_scan_stops_when_the_user_cancels_it_while_a_board_is_silent() -> Outcome {
    let boards = Boards::default();
    boards.set(GREENHOUSE_API, Page::Never);
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    let mut events = app.ctx.events.subscribe();
    let asked = app.call("scan.run", json!({})).await?;
    loop {
        if serde_json::to_value(events.recv().await?)?["progress_note"] == "0/1/0" {
            break;
        }
    }
    app.call("operations.cancel", json!({ "id": asked["id"] }))
        .await?;
    let events = ended(&mut events, &asked["id"]).await?;
    assert_eq!(last(&events, "state"), "cancelled");
    assert_eq!(last(&events, "error_code"), Value::Null);
    Ok(())
}

#[tokio::test]
async fn a_scan_asked_while_1_waits_is_the_waiting_one() -> Outcome {
    let boards = Boards::default();
    let server = boards.serve().await?;
    let folder = TempDir::new()?;
    let (ctx, _seam) = core(folder.path(), server.network(), NOW)?;
    let dispatcher = Dispatcher::start(ACTIONS, || ctx.clone())?;
    let first = dispatcher.dispatch("scan.run", json!({})).await?;
    assert_eq!(first["kind"], "scan");
    assert_eq!(first["state"], "queued");
    let second = dispatcher.dispatch("scan.run", json!({})).await?;
    assert_eq!(second["id"], first["id"]);
    Ok(())
}

#[tokio::test]
async fn an_unfollowed_board_is_not_read_again_and_its_jobs_stay() -> Outcome {
    let boards = Boards::default();
    boards.list(
        GREENHOUSE_API,
        &[greenhouse_job(
            1,
            "Engineer",
            "Pune",
            "2026-12-20T00:00:00Z",
        )],
    );
    let app = App::open(boards).await?;
    app.follow(&[GREENHOUSE]).await?;
    app.scan().await?;
    app.call("sources.unfollow", json!({ "url": GREENHOUSE }))
        .await?;
    assert_eq!(app.followed().await?, Vec::<Value>::new());
    let read = app.server.paths().len();
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    assert_eq!(app.server.paths().len(), read);
    assert_eq!(app.titles(json!({})).await?, ["Engineer"]);
    Ok(())
}

#[tokio::test]
async fn a_link_that_is_no_job_board_is_refused_by_name() -> Outcome {
    let app = App::open(Boards::default()).await?;
    for link in ["https://example.com/careers", "acme", ""] {
        let refused = app.call("sources.follow", json!({ "company": link })).await;
        let code = refused.map_err(|error| error.code());
        assert_eq!(code, Err(ErrorCode::BoardUnknown), "{link}");
    }
    assert_eq!(app.followed().await?, Vec::<Value>::new());
    Ok(())
}
