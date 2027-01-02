//! The referrals from the button to the application: a real store on the disk, the real runner and the
//! real plan. A script stands in for the module that knows the site, so nothing here reaches one. An ask
//! goes out by a click in the real Chrome, on a blank tab. The app has no pipe to Chrome on Windows yet, so
//! the tests that send run on macOS and Linux.
#![cfg_attr(
    windows,
    expect(
        dead_code,
        unused_imports,
        reason = "only the tests that send use the rest"
    )
)]

#[cfg(unix)]
#[path = "people/chat.rs"]
mod chat;
#[path = "common/chrome_clock.rs"]
mod chrome_clock;
#[cfg(unix)]
#[path = "people/invite.rs"]
mod invite;
#[path = "people/limits.rs"]
mod limits;
#[path = "common/model.rs"]
mod model;
#[cfg(unix)]
#[path = "people/recorded.rs"]
mod recorded;
#[path = "../../sources/tests/sources/server.rs"]
#[expect(
    dead_code,
    reason = "the board readers' own tests use the rest of this server"
)]
mod server;

use std::collections::VecDeque;
use std::error::Error;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;

use chrome_clock::chrome_clock;
use findsyoujobs_core::apply::page::OpenPage;
use findsyoujobs_core::browser::{Host, installed_at};
use findsyoujobs_core::clock::{Clock, Deadline, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Caller, Ctx, Dispatcher, Turn, call};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::people::{self, Module};
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::FakeLlm;
use findsyoujobs_people::{
    Act, Ask, Budget, Card, Company, Fault, Found, FromModule, Line, Meter, ModuleEnd, Move,
    Outcome as Ended, Person, Request, Talk, ToModule, Why, Window,
};
use findsyoujobs_store::chats::Level;
use findsyoujobs_store::jobs::{self, ManualJob};
use findsyoujobs_store::ops::{RequestedBy, Subject};
use findsyoujobs_store::people::{
    self as store_people, AccountState, Spend, account, asks, sending, set_account, spend, spends,
};
use findsyoujobs_store::{Connection, Store};
use model::{connect_to, streamed};
use serde_json::{Value, json};
use server::{Answer, Server, ok, reply};
use tempfile::TempDir;
use tokio::sync::{Notify, oneshot};

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const NOW: i64 = 1_798_102_800_000;
const MINUTE: Duration = Duration::from_mins(1);
const HOUR: Duration = Duration::from_hours(1);
const DAY: Duration = Duration::from_hours(24);
const RESUME: &str = "\
# Asha Verma

asha@example.com

## Experience

**Senior engineer, Corvid Labs, Mar 2021 - Present**

- Rewrote the billing ledger that carries 2 million transactions a day
";
const TAILORED: &str = r#"{"lines":[{"id":1}],"notes":[]}"#;
const PITCH: &str = r#"{"experience":"billing ledger","employer":"Corvid Labs","line":1}"#;

enum Says {
    Now(Result<Found, Fault>),
    After(Vec<Act>, Result<Found, Fault>),
    Held(Arc<Notify>, Box<Says>),
    PanicsAfter(Vec<Act>),
    Real,
}

type Script = Arc<Mutex<VecDeque<(&'static str, Says)>>>;

#[derive(Clone, Default)]
struct Site {
    origin: String,
    script: Script,
    asked: Arc<Mutex<Vec<String>>>,
    refused: Arc<Mutex<Vec<String>>>,
    written: Arc<Notify>,
    budgets: Arc<Mutex<Vec<Budget>>>,
}

fn locked<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

fn budget(meter: Meter, window: Window, most: u32) -> Budget {
    Budget {
        meter,
        window,
        most,
    }
}

impl Site {
    fn new() -> Self {
        let site = Self {
            origin: "https://people.example".to_owned(),
            ..Self::default()
        };
        *locked(&site.budgets) = vec![
            budget(Meter::Invites, Window::Day, 13),
            budget(Meter::Notes, Window::Month, 3),
            budget(Meter::Messages, Window::Day, 17),
            budget(Meter::Searches, Window::Month, 250),
        ];
        site
    }

    fn on(&self, kind: &'static str, says: Says) {
        locked(&self.script).push_back((kind, says));
    }

    fn module(&self) -> Module {
        let site = self.clone();
        Module {
            name: "Peoplesite",
            origin: self.origin.clone(),
            sent: "/sent/",
            serve: Arc::new(move |request, end| Box::pin(site.clone().serve(request, end))),
        }
    }

    async fn serve(self, request: Request, mut end: ModuleEnd) {
        let kind = kind(&request.ask);
        if let Ask::Budgets { choices } = request.ask {
            let mut budgets = locked(&self.budgets).clone();
            for budget in &mut budgets {
                let is_own =
                    |own: &&Budget| (own.meter, own.window) == (budget.meter, budget.window);
                if let Some(own) = choices.overrides.iter().find(is_own) {
                    budget.most = own.most;
                }
            }
            tell(&end, Ok(Found::Budgets { budgets })).await;
            return;
        }
        self.write(&self.asked, named(&request.ask));
        let says = {
            let mut script = locked(&self.script);
            let next = script.iter().position(|(of, _)| *of == kind);
            next.and_then(|at| script.remove(at)).map(|(_, says)| says)
        };
        let says = match says {
            Some(Says::Held(go, says)) => {
                go.notified().await;
                Some(*says)
            }
            says => says,
        };
        match says {
            Some(Says::Now(answer)) => tell(&end, answer).await,
            Some(Says::After(acts, answer)) => {
                let answer = self.act(&mut end, acts).await.and(answer);
                tell(&end, answer).await;
            }
            Some(Says::PanicsAfter(acts)) => {
                let acted = self.act(&mut end, acts).await;
                assert!(acted.is_err(), "the module breaks");
            }
            Some(Says::Real) => findsyoujobs_linkedin::serve(request, end).await,
            Some(Says::Held(..)) | None => {
                let wanted = format!("a script for {kind}");
                tell(&end, Err(Fault::PageChanged { wanted })).await;
            }
        }
    }

    async fn act(&self, end: &mut ModuleEnd, acts: Vec<Act>) -> Result<(), Fault> {
        for act in acts {
            let asked = end.to_app.send(FromModule::Browser(act)).await;
            assert!(asked.is_ok(), "the app left");
            match end.from_app.recv().await {
                Some(ToModule::Browser(Ok(_))) => {}
                other => {
                    self.write(&self.refused, format!("{other:?}"));
                    let detail = "the app allows no more".to_owned();
                    return Err(Fault::Refused { detail });
                }
            }
        }
        Ok(())
    }

    fn write(&self, list: &Mutex<Vec<String>>, line: String) {
        locked(list).push(line);
        self.written.notify_waiters();
    }

    fn asked(&self) -> Vec<String> {
        locked(&self.asked).clone()
    }

    fn times(&self, kind: &str) -> usize {
        let asked = self.asked();
        asked.iter().filter(|one| one.starts_with(kind)).count()
    }
}

async fn tell(end: &ModuleEnd, answer: Result<Found, Fault>) {
    let said = match answer {
        Ok(found) => FromModule::Result(found),
        Err(fault) => FromModule::Error(fault),
    };
    if end.to_app.send(said).await.is_err() {
        eprintln!("the app left before the answer");
    }
}

fn kind(ask: &Ask) -> &'static str {
    match ask {
        Ask::Budgets { .. } => "budgets",
        Ask::Session => "session",
        Ask::SignIn => "sign_in",
        Ask::Companies { .. } => "companies",
        Ask::People { .. } => "people",
        Ask::Invite { .. } => "invite",
        Ask::IsInvited { .. } => "is_invited",
        Ask::Message { .. } => "message",
        Ask::IsMessaged { .. } => "is_messaged",
        Ask::Inbox => "inbox",
        Ask::Thread { .. } => "thread",
    }
}

fn named(ask: &Ask) -> String {
    let of = match ask {
        Ask::Invite { person, note } => {
            let how = if note.is_some() { "a note" } else { "no note" };
            format!("{} with {how}", person.handle)
        }
        Ask::IsInvited { person }
        | Ask::Message { person, .. }
        | Ask::IsMessaged { person, .. } => person.handle.clone(),
        Ask::Companies { name } => name.clone(),
        Ask::People {
            company,
            roles,
            page,
        } => format!("{company} {roles:?} page {page}"),
        Ask::Thread { name } => name.clone(),
        _ => String::new(),
    };
    format!("{} {of}", kind(ask)).trim().to_owned()
}

fn card(handle: &str, name: &str, headline: &str, degree: u8) -> Card {
    Card {
        person: Person {
            handle: handle.to_owned(),
            name: name.to_owned(),
        },
        degree: Some(degree),
        headline: headline.to_owned(),
        place: "Pune".to_owned(),
        is_invited: false,
    }
}

fn signed_in() -> Says {
    let name = "Asha Verma".to_owned();
    Says::Now(Ok(Found::Session { name }))
}

fn limit(wait: Option<Duration>) -> Says {
    let for_ms = wait.and_then(|wait| u64::try_from(wait.as_millis()).ok());
    Says::Now(Err(Fault::LimitReached { for_ms }))
}

fn companies(listed: &[(&str, &str)]) -> Says {
    let companies = listed.iter().map(|(handle, name)| Company {
        handle: (*handle).to_owned(),
        name: (*name).to_owned(),
        about: format!("Hospitals, {handle}"),
    });
    let companies = companies.collect();
    Says::Now(Ok(Found::Companies { companies }))
}

fn two_people() -> Says {
    Says::Now(Ok(Found::People {
        people: vec![
            card("dev-k", "Dev K.", "Technical Recruiter", 3),
            card("rhea-n", "Rhea Nair", "Staff Engineer", 2),
            card("omar-s", "Omar S.", "Engineering Manager", 2),
        ],
    }))
}

fn nobody() -> Says {
    Says::Now(Ok(Found::People { people: Vec::new() }))
}

fn send(meters: &[Meter], find: &str) -> Act {
    let step = |along| Move {
        gap_ms: 5,
        along,
        aside: 0.0,
    };
    Act::Send {
        meters: meters.to_vec(),
        find: find.to_owned(),
        path: vec![step(0.5), step(1.0)],
        rest_ms: 60_000,
    }
}

const BLANK: &str = "() => [[document.body, null]]";

fn after_a_send(meters: &[Meter], answer: Result<Found, Fault>) -> Says {
    Says::After(vec![send(meters, BLANK)], answer)
}

fn limit_after_a_send(meters: &[Meter]) -> Says {
    let limit = Err(Fault::LimitReached { for_ms: None });
    Says::After(vec![send(meters, BLANK), Act::Unsent], limit)
}

fn it_is_out() -> Result<Found, Fault> {
    Ok(Found::Settled {
        outcome: Ended::Sent,
        rest_ms: 60_000,
    })
}

fn sent(meters: &[Meter]) -> Says {
    after_a_send(meters, it_is_out())
}

const NOTED: &[Meter] = &[Meter::Invites, Meter::Notes];
const BARE: &[Meter] = &[Meter::Invites];
const WRITTEN: &[Meter] = &[Meter::Messages];

struct App {
    ctx: Ctx,
    seam: Seam,
    dispatcher: Dispatcher,
    site: Site,
    llm: FakeLlm,
    _folder: TempDir,
}

impl App {
    async fn new() -> Outcome<Self> {
        Self::with(Site::new(), Vec::new()).await
    }

    async fn with(site: Site, chromes: Vec<PathBuf>) -> Outcome<Self> {
        let folder = TempDir::new()?;
        let (clock, seam) = Clock::seam(NOW, 0);
        let store = Arc::new(Store::open(folder.path())?);
        let of_chrome = Arc::new(chrome_clock(NOW).0);
        let browser = Host::new(chromes, folder.path(), of_chrome);
        let ctx = Ctx {
            browser: Arc::new(browser),
            secrets: Secrets::in_memory()?,
            people: Some(site.module()),
            ..Ctx::new(folder.path().to_owned(), store, Arc::new(clock))?
        };
        tokio::spawn(dispatch_loop(ctx.clone()));
        tokio::spawn(people::watch(ctx.clone()));
        let app = Self {
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            ctx,
            seam,
            site,
            llm: FakeLlm::start().await?,
            _folder: folder,
        };
        connect_to(&app.llm, &app.ctx).await?;
        app.llm.otherwise(|request| {
            let asked = String::from_utf8_lossy(&request.body);
            streamed(if asked.contains("=== REPLY ===") {
                r#"{"answer":"yes"}"#
            } else if asked.contains("asks people at a company") {
                PITCH
            } else {
                TAILORED
            })
        });
        let resume =
            json!({ "markdown": RESUME, "source_format": "typed", "source_filename": null });
        app.call("resume.save", resume).await?;
        Ok(app)
    }

    async fn connected() -> Outcome<Self> {
        let app = Self::new().await?;
        app.sign_in().await?;
        Ok(app)
    }

    async fn in_chrome() -> Outcome<Self> {
        let app = Self::with(Site::new(), installed_at()).await?;
        app.sign_in().await?;
        Ok(app)
    }

    async fn end(self) -> Outcome {
        self.ctx.browser.close().await;
        Ok(())
    }

    async fn sign_in(&self) -> Outcome {
        self.site.on("sign_in", signed_in());
        self.call("people.connect", json!({})).await?;
        let account = self
            .until("people.get", |account| account["state"] == "connected")
            .await?;
        assert_eq!(account["name"], "Asha Verma");
        Ok(())
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
    }

    async fn refused(&self, action: &str, input: Value) -> Outcome<ErrorCode> {
        let error = self.call(action, input).await.err();
        Ok(error.ok_or("the action went through")?.code())
    }

    async fn job(&self, title: &str, link: Option<&str>) -> Outcome<Value> {
        self.job_at("Lumen Health", title, link).await
    }

    async fn job_at(&self, company: &str, title: &str, link: Option<&str>) -> Outcome<Value> {
        let job = ManualJob {
            canonical_url: link.map(str::to_owned),
            content_hash: Some(title.to_owned()),
            fingerprint: None,
            title: title.to_owned(),
            company: company.to_owned(),
            description: "Build the ledger.".to_owned(),
            search_text: title.to_owned(),
            role_key: None,
        };
        let insert = move |db: &_| jobs::find_or_insert(db, &job, NOW);
        Ok(json!(self.ctx.store.write(insert).await?))
    }

    async fn start(&self) -> Outcome<Value> {
        self.site
            .on("companies", companies(&[("lumen", "Lumen Health")]));
        self.start_for("Backend Engineer").await
    }

    async fn start_for(&self, title: &str) -> Outcome<Value> {
        self.start_linked(title, None).await
    }

    async fn start_linked(&self, title: &str, link: Option<&str>) -> Outcome<Value> {
        let job = self.job(title, link).await?;
        let started = self.call("referrals.start", json!({ "id": job })).await?;
        Ok(started["card"]["id"].clone())
    }

    async fn until(&self, action: &str, is_so: impl Fn(&Value) -> bool) -> Outcome<Value> {
        self.within(Duration::from_secs(20), action, is_so).await
    }

    async fn within(
        &self,
        limit: Duration,
        action: &str,
        is_so: impl Fn(&Value) -> bool,
    ) -> Outcome<Value> {
        let clock = Clock::start(0);
        let mut last = Value::Null;
        let wait = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                let written = self.site.written.notified();
                last = self.call(action, json!({})).await?;
                if is_so(&last) {
                    return Ok::<_, Box<dyn Error>>(());
                }
                tokio::select! {
                    event = events.recv() => {
                        event?;
                    }
                    () = written => {}
                }
            }
        };
        let ended = clock.within(Deadline::lasting(limit), wait);
        match ended.await {
            Ok(ended) => ended.map(|()| last),
            Err(_) => Err(format!("it never came: {:?}\n{last:#}", self.site.asked()).into()),
        }
    }

    async fn until_no_run_goes_on(&self) -> Outcome {
        self.until("operations.list", |list| {
            let mut all = list["operations"].as_array().into_iter().flatten();
            all.all(|one| one["state"] != "running")
        })
        .await?;
        Ok(())
    }

    async fn failed(&self, kind: &str) -> Outcome<Value> {
        let is_it = |one: &&Value| one["kind"] == kind && one["state"] == "failed";
        let find = |list: &Value| {
            let all = list["operations"].as_array().into_iter().flatten();
            all.filter(is_it)
                .map(|one| one["error_code"].clone())
                .next()
        };
        let list = self
            .until("operations.list", |list| find(list).is_some())
            .await?;
        Ok(find(&list).ok_or("no run failed")?)
    }

    async fn stand(&self, wanted: &[(&str, &str)]) -> Outcome<Value> {
        let job = |list: &Value| list["jobs"][0].clone();
        let list = self
            .until("referrals.list", |list| {
                let people = job(list)["people"].as_array().cloned().unwrap_or_default();
                wanted.iter().all(|(name, standing)| {
                    let is_there =
                        |one: &Value| one["name"] == *name && one["standing"] == *standing;
                    people.iter().any(is_there)
                })
            })
            .await?;
        Ok(job(&list))
    }

    async fn used(&self) -> Outcome<[usize; 2]> {
        let now = self.ctx.clock.now();
        let spends = self.ctx.store.read(move |db: &_| spends(db, now)).await?;
        let of = |meter: Meter| {
            spends
                .iter()
                .filter(|one| one.meter == meter.name())
                .count()
        };
        Ok([of(Meter::Invites), of(Meter::Notes)])
    }

    async fn forms(&self) -> Outcome<Vec<(bool, String)>> {
        let read = |db: &Connection| {
            let runs =
                "SELECT input ->> 'sends', requested_by FROM operations WHERE kind = 'apply'";
            let mut runs = db.prepare(runs)?;
            let runs = runs.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
            Ok(runs.collect::<Result<_, _>>()?)
        };
        Ok(self.ctx.store.read(read).await?)
    }

    fn ask_of<'a>(&self, job: &'a Value, name: &str) -> Outcome<&'a Value> {
        let mut people = job["people"].as_array().into_iter().flatten();
        let person = people.find(|one| one["name"] == name);
        Ok(&person.ok_or("nobody has this name")?["asks"][0])
    }
}

async fn asked_for(server: &Server, path: &str) -> Outcome {
    let mut seen = server.seen.subscribe();
    let asks = seen.wait_for(|seen| seen.iter().any(|one| one.path == path));
    let limit = Deadline::lasting(Duration::from_secs(20));
    Clock::start(0).within(limit, asks).await??;
    Ok(())
}

const FIRST: Duration = Duration::from_mins(20);

#[cfg(unix)]
#[tokio::test]
async fn j12_the_app_finds_people_asks_them_and_applies_when_1_says_yes() -> Outcome {
    let app = App::in_chrome().await?;
    app.site.on("people", two_people());
    app.site.on("invite", sent(NOTED));
    app.site.on("invite", sent(NOTED));
    let before = app.ctx.clock.now();
    app.start().await?;
    let job = app
        .stand(&[
            ("Omar S.", "queued"),
            ("Rhea Nair", "queued"),
            ("Dev K.", "found"),
        ])
        .await?;
    let found = before..=app.ctx.clock.now();
    let first = app.ask_of(&job, "Omar S.")?["goes_at"].as_i64();
    let first = first.ok_or("the first ask has no time")?;
    assert_eq!(
        job["applies_at"],
        first + 2 * 86_400_000,
        "the days do not count from the first ask"
    );
    let note = app.ask_of(&job, "Omar S.")?["text"].clone();
    let note = note.as_str().ok_or("the note is no text")?;
    assert!(note.starts_with("Hi Omar, "), "{note}");
    assert!(note.contains("Backend Engineer at Lumen Health"), "{note}");
    assert!(note.ends_with("I have relevant experience in billing ledger at Corvid Labs."));
    assert_eq!(
        app.site.times("invite"),
        0,
        "an ask went out right after the sign-in"
    );
    app.seam.run(FIRST);
    app.stand(&[("Omar S.", "invite_sent")]).await?;
    app.seam.run(MINUTE);
    app.stand(&[("Rhea Nair", "invite_sent")]).await?;
    assert_eq!(
        app.site.asked()[1..],
        [
            "companies Lumen Health",
            "people lumen [\"Backend Engineer\", \"\"] page 1",
            "invite omar-s with a note",
            "invite rhea-n with a note"
        ]
    );

    let accepted = vec!["omar-s".to_owned()];
    let talks = Vec::new();
    app.site
        .on("inbox", Says::Now(Ok(Found::Inbox { talks, accepted })));
    app.site.on("message", sent(WRITTEN));
    app.seam.run(HOUR * 6);
    let job = app.until("referrals.list", |list| {
        let people = list["jobs"][0]["people"].as_array().cloned();
        let omar = people
            .unwrap_or_default()
            .into_iter()
            .find(|one| one["name"] == "Omar S.");
        omar.is_some_and(|omar| omar["asks"][1]["state"] == "sent")
    });
    let job = job.await?["jobs"][0].clone();
    let mut more = job["people"].as_array().into_iter().flatten();
    let more = more.find(|one| one["name"] == "Omar S.");
    let more = &more.ok_or("Omar is gone")?["asks"][1]["text"];
    let more = more.as_str().ok_or("the message is no text")?;
    assert!(more.contains("Rewrote the billing ledger"), "{more}");

    let talks = vec![Talk {
        name: "Omar S.".to_owned(),
        last: "Sure, send me your resume".to_owned(),
        is_ours: false,
    }];
    let lines = [
        ("Asha Verma", note),
        ("Asha Verma", more),
        ("Omar S.", "Sure, I will refer you.\nSend me your resume."),
    ];
    let lines = lines.map(|(from, text)| Line {
        from: from.to_owned(),
        text: text.to_owned(),
    });
    let accepted = Vec::new();
    app.site
        .on("inbox", Says::Now(Ok(Found::Inbox { talks, accepted })));
    let lines = lines.to_vec();
    app.site
        .on("thread", Says::Now(Ok(Found::Thread { lines })));
    app.seam.run(HOUR * 6);
    let job = app.stand(&[("Omar S.", "referred")]).await?;
    let omar = &job["people"][0];
    assert_eq!(omar["replies"][0]["quote"], "Sure, I will refer you.");
    let found_at = omar["found_at"].as_i64().ok_or("no time")?;
    assert!(found.contains(&found_at), "{found_at} is not in {found:?}");
    let list = app
        .until("referrals.list", |list| {
            list["jobs"][0]["stage"] == "queued"
        })
        .await?;
    assert_eq!(list["jobs"][0]["applies_at"], Value::Null);
    let ended_at = list["jobs"][0]["ended_at"].as_i64();
    assert!(ended_at >= omar["replies"][0]["read_at"].as_i64());
    let sent_url = "https://people.example/sent/";
    assert_eq!(list["account"]["sent_url"], sent_url);
    app.end().await
}

#[cfg(unix)]
#[tokio::test]
async fn r12_22_with_no_note_left_the_invite_goes_bare_and_the_ask_follows_the_accept() -> Outcome {
    let app = App::in_chrome().await?;
    locked(&app.site.budgets)[1].most = 1;
    app.site.on("people", two_people());
    app.site.on("invite", sent(NOTED));
    app.site.on("invite", sent(BARE));
    app.start().await?;
    let job = app
        .stand(&[("Omar S.", "queued"), ("Rhea Nair", "queued")])
        .await?;
    assert_ne!(app.ask_of(&job, "Omar S.")?["text"], "");
    assert_eq!(app.ask_of(&job, "Omar S.")?["spent_notes"], 1);
    assert_eq!(app.ask_of(&job, "Rhea Nair")?["spent_notes"], 1);
    app.seam.run(FIRST);
    app.stand(&[("Omar S.", "invite_sent")]).await?;
    app.seam.run(MINUTE);
    let job = app.stand(&[("Rhea Nair", "invite_sent")]).await?;
    assert_eq!(app.ask_of(&job, "Rhea Nair")?["text"], "");
    locked(&app.site.budgets)[1].most = 5;
    let job = app.stand(&[("Rhea Nair", "invite_sent")]).await?;
    assert_eq!(app.ask_of(&job, "Omar S.")?["spent_notes"], 1);
    assert_eq!(app.ask_of(&job, "Rhea Nair")?["spent_notes"], 1);
    assert_eq!(
        app.site.asked()[3..],
        ["invite omar-s with a note", "invite rhea-n with no note"]
    );
    let accepted = vec!["rhea-n".to_owned()];
    let talks = Vec::new();
    app.site
        .on("inbox", Says::Now(Ok(Found::Inbox { talks, accepted })));
    app.site.on("message", sent(WRITTEN));
    app.seam.run(HOUR * 6);
    app.until("referrals.list", |_| app.site.times("message") == 1)
        .await?;
    let job = app.stand(&[("Rhea Nair", "message_sent")]).await?;
    let mut people = job["people"].as_array().into_iter().flatten();
    let rhea = people.find(|one| one["name"] == "Rhea Nair");
    let ask = &rhea.ok_or("Rhea is gone")?["asks"][1]["text"];
    let ask = ask.as_str().ok_or("the ask is no text")?;
    assert!(ask.starts_with("Hi Rhea, thanks for connecting. "), "{ask}");
    assert!(ask.contains("Backend Engineer at Lumen Health"), "{ask}");
    app.end().await
}

const TWO_EMPLOYERS: &str = "\
# Asha Verma

asha@example.com

## Experience

**Senior engineer, Corvid Labs, Mar 2021 - Present**

- Moved 40 services to Kafka with no lost message

**Engineer, Kelpie Pay, 2018 - 2021**

- Built payment ledgers for 3 banks
";

async fn picking(app: &App, picks: &'static [&'static str]) -> Outcome {
    let resume =
        json!({ "markdown": TWO_EMPLOYERS, "source_format": "typed", "source_filename": null });
    app.call("resume.save", resume).await?;
    let asked = Mutex::new(0);
    app.llm.otherwise(move |request| {
        if !String::from_utf8_lossy(&request.body).contains("asks people at a company") {
            return streamed(TAILORED);
        }
        let mut asked = locked(&asked);
        let pick = picks.get(*asked).or(picks.last());
        *asked += 1;
        streamed(pick.copied().unwrap_or_default())
    });
    Ok(())
}

const FALSE_CLAIM: &str = r#"{"experience":"payment ledgers","employer":"Corvid Labs","line":1}"#;
const TRUE_CLAIM: &str = r#"{"experience":"payment ledgers","employer":"Kelpie Pay","line":2}"#;

#[tokio::test]
async fn r12_22_work_at_1_employer_never_goes_out_with_the_name_of_another() -> Outcome {
    let app = App::connected().await?;
    picking(&app, &[FALSE_CLAIM]).await?;
    app.site.on("people", two_people());
    app.start().await?;
    let failed = app
        .until("operations.list", |list| {
            let mut all = list["operations"].as_array().into_iter().flatten();
            all.any(|one| one["kind"] == "referral_pitch" && one["state"] == "failed")
        })
        .await?;
    let mut failed = failed["operations"].as_array().into_iter().flatten();
    let failed = failed.find(|one| one["kind"] == "referral_pitch");
    assert_eq!(failed.ok_or("no pitch")?["error_code"], "gate_failed");
    app.seam.run(HOUR * 12);
    let job = app.stand(&[("Omar S.", "found")]).await?;
    assert_eq!(app.ask_of(&job, "Omar S.")?, &Value::Null);
    assert_eq!(app.site.times("invite"), 0);
    Ok(())
}

#[tokio::test]
async fn r12_22_a_refused_claim_is_asked_for_again_and_the_true_one_goes_out() -> Outcome {
    let app = App::connected().await?;
    picking(&app, &[FALSE_CLAIM, TRUE_CLAIM]).await?;
    app.site.on("people", two_people());
    app.start().await?;
    let job = app.stand(&[("Omar S.", "queued")]).await?;
    let note = app.ask_of(&job, "Omar S.")?["text"].clone();
    let note = note.as_str().ok_or("the note is no text")?;
    assert!(
        note.ends_with("I have relevant experience in payment ledgers at Kelpie Pay."),
        "{note}"
    );
    Ok(())
}

fn one_person(degree: u8) -> Says {
    let people = vec![card("omar-s", "Omar S.", "Engineering Manager", degree)];
    Says::Now(Ok(Found::People { people }))
}

const WAYS: [(&str, u8, &[Meter]); 2] = [("invite", 2, NOTED), ("message", 1, WRITTEN)];

#[tokio::test]
async fn r12_22_no_ask_has_a_line_break() -> Outcome {
    for degree in [2, 1] {
        let app = App::connected().await?;
        let people = vec![card("omar-s", "Omar\nS.", "Engineering Manager", degree)];
        app.site
            .on("people", Says::Now(Ok(Found::People { people })));
        app.site
            .on("companies", companies(&[("lumen", "Lumen Health")]));
        app.start_for("Backend\n Engineer").await?;
        let job = app.stand(&[("Omar\nS.", "queued")]).await?;
        let text = app.ask_of(&job, "Omar\nS.")?["text"].clone();
        let text = text.as_str().ok_or("the ask is no text")?;
        assert!(text.starts_with("Hi Omar, "), "{text}");
        assert!(text.contains(" Backend Engineer at Lumen Health"), "{text}");
        assert!(!text.contains('\n'), "{text}");
    }
    Ok(())
}

#[tokio::test]
async fn r12_17_with_asking_off_no_ask_goes_out_whoever_wants_it() -> Outcome {
    for (kind, degree, _) in WAYS {
        let app = App::connected().await?;
        app.site.on("people", one_person(degree));
        app.start().await?;
        app.stand(&[("Omar S.", "queued")]).await?;
        app.call("people.set", json!({ "asks_first": false }))
            .await?;
        app.seam.run(DAY);
        app.stand(&[("Omar S.", "paused")]).await?;
        assert_eq!(app.site.times(kind), 0, "{kind}");

        let job = json!({ "id": app.job("Data Engineer", None).await? });
        let own = app.refused("referrals.start", job.clone()).await?;
        assert_eq!(own, ErrorCode::PeopleOff);
        for level in [Level::Autopilot, Level::NoSending, Level::ReadOnly] {
            let casey = Ctx {
                caller: Caller::Agent(Turn {
                    operation_id: "a-turn".to_owned(),
                    level,
                    page: OpenPage::default(),
                }),
                ..app.ctx.clone()
            };
            let start = call(ACTIONS, casey.clone(), "referrals.start", job.clone()).await;
            assert!(start.is_err(), "{level:?}");
            let on = json!({ "asks_first": true });
            let turned_on = call(ACTIONS, casey, "people.set", on).await;
            assert!(turned_on.is_err(), "{level:?}");
        }
        app.until("referrals.list", |_| true).await?;
        assert_eq!(app.site.times(kind), 0, "{kind}");
    }
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn r12_17_asking_turned_off_during_a_run_stops_it_before_the_click() -> Outcome {
    for (kind, degree, meters) in WAYS {
        let app = App::in_chrome().await?;
        let go = Arc::new(Notify::new());
        app.site.on("people", one_person(degree));
        app.site
            .on(kind, Says::Held(Arc::clone(&go), Box::new(sent(meters))));
        app.start().await?;
        app.stand(&[("Omar S.", "queued")]).await?;
        app.seam.run(FIRST);
        app.until("referrals.list", |_| app.site.times(kind) == 1)
            .await?;
        let asks = |is_on: bool| app.call("people.set", json!({ "asks_first": is_on }));
        asks(false).await?;
        go.notify_one();
        assert_eq!(app.failed("people_send").await?, "people_off", "{kind}");
        let job = app.stand(&[("Omar S.", "paused")]).await?;
        assert_eq!(app.ask_of(&job, "Omar S.")?["sent_at"], Value::Null);

        app.site.on(kind, sent(meters));
        asks(true).await?;
        app.stand(&[("Omar S.", &format!("{kind}_sent"))]).await?;
        assert_eq!(app.site.times(kind), 2);
        app.end().await?;
    }
    Ok(())
}

#[cfg(unix)]
const LINK: &str = "() => [[document.querySelector('a[title=\"London jobs\"]'), null]]";
#[cfg(unix)]
const CLICKED: &str = "/jobs/jobs-in-london?locationName=London";

#[cfg(unix)]
async fn with_a_link(load: &Arc<Notify>) -> Outcome<Server> {
    const PAGE: &str = include_str!("../../../fixtures/sources/boards/reed.html");
    let loads = Arc::clone(load);
    let server = Server::plain(move |request| {
        let html = [("content-type", "text/html; charset=utf-8")];
        match reply(200, &html, PAGE.as_bytes()) {
            Answer::Whole(page) if request.path == "/" => Answer::After(Arc::clone(&loads), page),
            _ => ok(""),
        }
    });
    Ok(server.await?)
}

#[cfg(unix)]
#[tokio::test]
async fn r12_17_asking_turned_off_with_the_mouse_on_the_button_stops_the_click() -> Outcome {
    const TELL: &str = "() => {
        const tell = () => fetch('/the-mouse-is-on-it');
        document.querySelector('a[title=\"London jobs\"]').addEventListener('mouseover', tell);
        return [];
    }";

    let load = Arc::new(Notify::new());
    let server = with_a_link(&load).await?;
    let clicks = || {
        let paths = server.paths().into_iter();
        paths.filter(|path| path == CLICKED).count()
    };
    let app = App::in_chrome().await?;
    for _ in 0..2 {
        let url = format!("http://{}/", server.address);
        let script = TELL.to_owned();
        let acts = vec![
            send(BARE, BLANK),
            Act::Unsent,
            Act::Open { url },
            Act::Read { script },
            send(NOTED, LINK),
        ];
        app.site.on("invite", Says::After(acts, it_is_out()));
    }
    app.site.on("people", one_person(2));
    app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.seam.run(FIRST);
    asked_for(&server, "/").await?;

    let (begins, begun) = oneshot::channel();
    let (go_on, wait) = mpsc::channel::<()>();
    let store = Arc::clone(&app.ctx.store);
    let turn_off = move |db: &Connection| {
        let is_heard = begins.send(()).is_ok() && wait.recv().is_ok();
        assert!(is_heard, "the test ended");
        let mut account = account(db)?;
        account.asks_first = false;
        set_account(db, &account)
    };
    let turned_off = tokio::spawn(async move { store.write(turn_off).await });
    begun.await?;
    load.notify_one();
    asked_for(&server, "/the-mouse-is-on-it").await?;
    go_on.send(())?;
    turned_off.await??;

    assert_eq!(app.failed("people_send").await?, "people_off");
    let job = app.stand(&[("Omar S.", "paused")]).await?;
    assert_eq!(app.ask_of(&job, "Omar S.")?["sent_at"], Value::Null);
    assert_eq!(clicks(), 0, "the click went out");
    assert_eq!(app.used().await?, [0, 0]);

    load.notify_one();
    app.call("people.set", json!({ "asks_first": true }))
        .await?;
    app.stand(&[("Omar S.", "invite_sent")]).await?;
    asked_for(&server, CLICKED).await?;
    assert_eq!(clicks(), 1);
    assert_eq!(app.used().await?, [1, 1]);
    app.end().await
}

#[tokio::test]
async fn r12_10_an_ask_whose_click_never_came_is_tried_again_after_a_day() -> Outcome {
    let not_there = Ok(Found::Settled {
        outcome: Ended::NotSent { why: Why::NotThere },
        rest_ms: 60_000,
    });
    for end in [Says::Now(not_there), Says::PanicsAfter(Vec::new())] {
        let app = App::connected().await?;
        app.site.on("people", one_person(2));
        app.site.on("invite", end);
        app.start().await?;
        app.stand(&[("Omar S.", "queued")]).await?;
        app.seam.run(FIRST);
        let next = app.ctx.clock.now() + 86_400_000;
        app.until("referrals.list", |list| {
            let ask = app.ask_of(&list["jobs"][0], "Omar S.");
            ask.is_ok_and(|ask| ask["goes_at"] == next && ask["state"] == "queued")
        })
        .await?;
        assert_eq!(app.site.times("invite"), 1);
    }
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn r12_6_an_invite_that_goes_out_with_no_form_counts_and_the_14th_of_the_day_waits() -> Outcome
{
    for connect in [sent(BARE), Says::Now(it_is_out())] {
        let app = App::in_chrome().await?;
        let start = app.ctx.clock.now();
        let twelve = move |db: &Connection| {
            (0..12).try_for_each(|_| spend(db, Meter::Invites.name(), None, start))
        };
        app.ctx.store.write(twelve).await?;
        app.site.on("people", two_people());
        app.site.on("invite", connect);
        app.site.on("invite", sent(NOTED));
        app.start().await?;
        app.stand(&[("Omar S.", "queued"), ("Rhea Nair", "queued")])
            .await?;
        app.seam.run(FIRST);
        let job = app.stand(&[("Omar S.", "invite_sent")]).await?;
        let now = app.ctx.clock.now();
        assert_eq!(app.ask_of(&job, "Omar S.")?["sent_at"], now);
        assert_eq!(app.ask_of(&job, "Omar S.")?["text"], "", "no note went out");
        assert_eq!(app.used().await?, [13, 0]);
        assert_eq!(
            app.ctx.store.read(account).await?.next_send_at,
            now + 60_000
        );
        let day = i64::try_from(DAY.as_millis())?;
        assert_eq!(app.ask_of(&job, "Rhea Nair")?["goes_at"], start + day);
        app.seam.run(HOUR * 23);
        app.until("referrals.list", |_| true).await?;
        assert_eq!(app.site.times("invite"), 1);
        app.seam.run(HOUR);
        app.stand(&[("Rhea Nair", "invite_sent")]).await?;
        app.end().await?;
    }
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn r12_6_an_invite_whose_form_asks_for_an_email_counts_nothing() -> Outcome {
    let app = App::in_chrome().await?;
    app.site.on("people", one_person(2));
    let settled = Found::Settled {
        outcome: Ended::NotSent {
            why: Why::AsksForEmail,
        },
        rest_ms: 60_000,
    };
    app.site.on("invite", after_a_send(BARE, Ok(settled)));
    app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.seam.run(FIRST);
    let job = app.stand(&[("Omar S.", "found")]).await?;
    assert_eq!(job["people"][0]["not_asked"], "asks_for_email");
    assert_eq!(app.used().await?, [0, 0]);
    app.end().await
}

#[cfg(unix)]
#[tokio::test]
async fn r12_10_an_invite_whose_form_stands_open_has_not_gone_out() -> Outcome {
    let app = App::in_chrome().await?;
    app.site.on("people", one_person(2));
    let form = || vec![send(BARE, BLANK), Act::Unsent];
    let wanted = "Add a note".to_owned();
    app.site.on(
        "invite",
        Says::After(form(), Err(Fault::PageChanged { wanted })),
    );
    let mut whole = form();
    whole.push(send(NOTED, BLANK));
    app.site.on("invite", Says::After(whole, it_is_out()));
    app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.seam.run(FIRST);
    assert_eq!(app.failed("people_send").await?, "site_changed");
    let job = app.stand(&[("Omar S.", "queued")]).await?;
    let next = app.ctx.clock.now() + 86_400_000;
    assert_eq!(app.ask_of(&job, "Omar S.")?["goes_at"], next);
    assert_eq!(app.ask_of(&job, "Omar S.")?["sent_at"], Value::Null);
    assert_eq!(app.used().await?, [0, 0]);
    let rests_until = app.ctx.store.read(account).await?.next_send_at;
    assert!(rests_until <= app.ctx.clock.now(), "it rests after no send");
    app.seam.run(DAY);
    let job = app.stand(&[("Omar S.", "invite_sent")]).await?;
    assert_ne!(app.ask_of(&job, "Omar S.")?["text"], "");
    assert_eq!(app.used().await?, [1, 1]);
    app.end().await
}

#[cfg(unix)]
#[tokio::test]
async fn r12_10_a_run_can_be_cancelled_while_the_form_stands_open() -> Outcome {
    let server = Server::plain(|_| ok("")).await?;
    let app = App::in_chrome().await?;
    app.site.on("people", one_person(2));
    let ms = u64::try_from(HOUR.as_millis())?;
    let url = format!("http://{}/", server.address);
    let acts = vec![
        send(BARE, BLANK),
        Act::Unsent,
        Act::Open { url },
        Act::Rest { ms },
        send(NOTED, BLANK),
    ];
    app.site.on("invite", Says::After(acts, it_is_out()));
    app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.seam.run(FIRST);
    asked_for(&server, "/").await?;
    let run = |list: &Value| {
        let mut all = list["operations"].as_array().into_iter().flatten();
        all.find(|one| one["kind"] == "people_send").cloned()
    };
    let list = app.call("operations.list", json!({})).await?;
    let id = run(&list).ok_or("no run")?["id"].clone();
    app.call("operations.cancel", json!({ "id": id })).await?;
    app.until("operations.list", |list| {
        run(list).is_some_and(|one| one["state"] == "cancelled")
    })
    .await?;
    let job = app.stand(&[("Omar S.", "queued")]).await?;
    assert_eq!(app.ask_of(&job, "Omar S.")?["sent_at"], Value::Null);
    assert_eq!(app.used().await?, [0, 0]);
    app.end().await
}

#[tokio::test]
async fn only_a_click_that_this_run_made_can_be_taken_back() -> Outcome {
    let app = App::connected().await?;
    app.site.on("people", one_person(2));
    app.site
        .on("invite", Says::After(vec![Act::Unsent], it_is_out()));
    app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.seam.run(FIRST);
    app.until("referrals.list", |_| !locked(&app.site.refused).is_empty())
        .await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn r12_10_the_look_right_after_the_click_is_the_first_of_the_3() -> Outcome {
    let app = App::in_chrome().await?;
    app.site.on("people", one_person(2));
    let not_there = || {
        let outcome = Ended::NotSent { why: Why::NotThere };
        Ok(Found::Settled {
            outcome,
            rest_ms: 0,
        })
    };
    app.site.on("invite", after_a_send(BARE, not_there()));
    app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.seam.run(FIRST);
    app.stand(&[("Omar S.", "checking")]).await?;
    for look in 1..=2 {
        app.site.on("is_invited", Says::Now(not_there()));
        app.seam.run(MINUTE * 10);
        app.until("referrals.list", |_| app.site.times("is_invited") == look)
            .await?;
        app.until_no_run_goes_on().await?;
    }
    app.stand(&[("Omar S.", "not_confirmed")]).await?;
    assert_eq!(app.site.times("invite"), 1);
    app.end().await
}

#[cfg(unix)]
#[tokio::test]
async fn r12_15_a_person_who_accepts_no_invite_in_60_days_is_archived() -> Outcome {
    let app = App::in_chrome().await?;
    app.site.on("people", one_person(2));
    app.site.on("invite", sent(NOTED));
    app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.seam.run(FIRST);
    app.stand(&[("Omar S.", "invite_sent")]).await?;
    let is_archived = |list: &Value| list["jobs"][0]["people"][0]["is_archived"].clone();
    app.seam.run(DAY * 59);
    let list = app.until("referrals.list", |_| true).await?;
    assert_eq!(is_archived(&list), false);
    app.seam.run(DAY);
    app.until("referrals.list", |list| is_archived(list) == true)
        .await?;
    app.end().await
}

#[cfg(unix)]
#[tokio::test]
async fn r12_10_an_invite_that_may_have_gone_out_is_looked_for_3_times_and_never_sent_again()
-> Outcome {
    let app = App::in_chrome().await?;
    app.call("people.set", json!({ "people_per_job": 1 }))
        .await?;
    app.site.on("people", two_people());
    let lost = Fault::Transient {
        detail: "the tab is gone".to_owned(),
    };
    app.site.on("invite", after_a_send(NOTED, Err(lost)));
    app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.seam.run(FIRST);
    app.stand(&[("Omar S.", "checking")]).await?;
    for look in 1..=3 {
        let outcome = Ended::NotSent { why: Why::NotThere };
        let rest_ms = 0;
        app.site.on(
            "is_invited",
            Says::Now(Ok(Found::Settled { outcome, rest_ms })),
        );
        app.seam.run(MINUTE * 10);
        app.until("referrals.list", |_| app.site.times("is_invited") == look)
            .await?;
        app.until_no_run_goes_on().await?;
    }
    app.stand(&[("Omar S.", "not_confirmed")]).await?;
    app.seam.run(DAY);
    app.until("people.get", |account| {
        account["meters"][1]["windows"][0]["used"] == 0
    })
    .await?;
    assert_eq!(app.site.times("invite"), 1);
    app.end().await
}

#[cfg(unix)]
#[tokio::test]
async fn r12_11_after_a_send_that_broke_past_its_click_the_next_waits_for_the_longest_rest()
-> Outcome {
    let app = App::in_chrome().await?;
    app.site.on("people", two_people());
    let changed = Fault::PageChanged {
        wanted: "the person's name in the invite form".to_owned(),
    };
    app.site.on("invite", after_a_send(NOTED, Err(changed)));
    app.start().await?;
    app.stand(&[("Omar S.", "queued"), ("Rhea Nair", "queued")])
        .await?;
    app.seam.run(FIRST);
    let next = app.ctx.clock.now() + 15 * 60 * 1_000;
    app.until("referrals.list", |list| {
        let asks = app.ask_of(&list["jobs"][0], "Rhea Nair");
        asks.is_ok_and(|ask| ask["goes_at"] == next)
    })
    .await?;
    app.stand(&[("Omar S.", "checking")]).await?;
    assert_eq!(app.site.times("invite"), 1);
    app.end().await
}

#[cfg(unix)]
#[tokio::test]
async fn r12_11_a_run_that_dies_right_after_its_click_holds_the_next_send_back_for_15_minutes()
-> Outcome {
    let app = App::in_chrome().await?;
    app.site.on("people", two_people());
    app.site
        .on("invite", Says::PanicsAfter(vec![send(NOTED, BLANK)]));
    app.site.on("invite", sent(NOTED));
    app.start().await?;
    app.stand(&[("Omar S.", "queued"), ("Rhea Nair", "queued")])
        .await?;
    app.seam.run(FIRST);
    assert_eq!(app.failed("people_send").await?, "run_panicked");
    let job = app.stand(&[("Omar S.", "checking")]).await?;
    let next = app.ctx.clock.now() + 15 * 60_000;
    assert_eq!(app.ask_of(&job, "Rhea Nair")?["goes_at"], next);
    assert_eq!(app.site.times("invite"), 1);
    app.seam.run(MINUTE * 15);
    app.stand(&[("Omar S.", "checking"), ("Rhea Nair", "invite_sent")])
        .await?;
    app.end().await
}

#[cfg(unix)]
#[tokio::test]
async fn r12_11_the_end_of_a_send_never_shortens_the_rest() -> Outcome {
    for (at_the_end, rest_ms) in [(0, 60_000), (120_000, 120_000)] {
        let app = App::in_chrome().await?;
        app.site.on("people", one_person(2));
        let settled = Found::Settled {
            outcome: Ended::Sent,
            rest_ms: at_the_end,
        };
        app.site.on("invite", after_a_send(NOTED, Ok(settled)));
        app.start().await?;
        app.stand(&[("Omar S.", "queued")]).await?;
        app.seam.run(FIRST);
        app.stand(&[("Omar S.", "invite_sent")]).await?;
        let rests_until = app.ctx.store.read(account).await?.next_send_at;
        assert_eq!(rests_until, app.ctx.clock.now() + rest_ms);
        app.end().await?;
    }
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn r12_6_an_invite_given_back_at_its_form_stays_in_when_another_takes_the_last() -> Outcome {
    let load = Arc::new(Notify::new());
    let server = with_a_link(&load).await?;
    let app = App::in_chrome().await?;
    let start = app.ctx.clock.now();
    let twelve = move |db: &Connection| {
        (0..12).try_for_each(|_| spend(db, Meter::Invites.name(), None, start))
    };
    app.ctx.store.write(twelve).await?;
    app.site.on("people", two_people());
    let url = format!("http://{}/", server.address);
    let acts = vec![
        send(BARE, BLANK),
        Act::Unsent,
        Act::Open { url },
        send(NOTED, LINK),
    ];
    app.site.on("invite", Says::After(acts, it_is_out()));
    app.start().await?;
    let job = app
        .stand(&[("Omar S.", "queued"), ("Rhea Nair", "queued")])
        .await?;
    let rhea = app.ask_of(&job, "Rhea Nair")?["id"].clone();
    app.seam.run(FIRST);
    asked_for(&server, "/").await?;
    assert_eq!(app.used().await?, [12, 0]);

    let rhea = rhea.as_str().ok_or("the ask has no id")?.to_owned();
    let now = app.ctx.clock.now();
    let out = move |db: &Connection| sending(db, &rhea, &[Meter::Invites.name()], now);
    assert!(app.ctx.store.write(out).await?);
    load.notify_one();
    assert_eq!(app.failed("people_send").await?, "people_paused");
    let refused = locked(&app.site.refused).join("");
    assert!(refused.contains("invites"), "{refused}");
    let job = app
        .stand(&[("Omar S.", "queued"), ("Rhea Nair", "checking")])
        .await?;
    assert_eq!(app.ask_of(&job, "Omar S.")?["sent_at"], Value::Null);
    assert_eq!(app.used().await?, [13, 0]);
    assert!(!server.paths().iter().any(|path| path == CLICKED));
    app.end().await
}

#[cfg(unix)]
#[tokio::test]
async fn r12_6_a_limit_gives_the_invite_back_and_stops_invites_for_7_days() -> Outcome {
    let app = App::in_chrome().await?;
    app.site.on("people", two_people());
    app.site.on("invite", limit_after_a_send(NOTED));
    app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.seam.run(FIRST);
    let account = app
        .until("people.get", |account| account["pauses"] != json!([]))
        .await?;
    let now = app.ctx.clock.now();
    let week = i64::try_from((DAY * 7).as_millis())?;
    let pause = json!({ "signal": "limit", "meter": "invites", "since": now, "until": now + week });
    assert_eq!(account["pauses"], json!([pause]));
    assert_eq!(account["meters"][0]["windows"][0]["used"], 0);
    let job = app.stand(&[("Omar S.", "queued")]).await?;
    assert_eq!(app.ask_of(&job, "Omar S.")?["goes_at"], now + week);
    app.seam.run(DAY);
    app.until("referrals.list", |_| true).await?;
    assert_eq!(app.site.times("invite"), 1);
    app.end().await
}

#[cfg(unix)]
#[tokio::test]
async fn r12_7_a_limit_on_people_searches_stops_the_searches_and_an_invite_still_goes_out()
-> Outcome {
    let app = App::in_chrome().await?;
    app.site.on("people", two_people());
    app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    let for_ms = u64::try_from(DAY.as_millis())?;
    let limit = Fault::LimitReached {
        for_ms: Some(for_ms),
    };
    app.site.on("people", Says::Now(Err(limit)));
    let id = app.start_for("Data Engineer").await?;
    assert_eq!(app.failed("people_find").await?, "people_paused");
    let account = app.call("people.get", json!({})).await?;
    let ends_at = app.ctx.clock.now() + i64::try_from(for_ms)?;
    assert_eq!(account["pauses"][0]["meter"], "searches");
    assert_eq!(account["next_search_at"], ends_at);
    let press = app.refused("referrals.discover", json!({ "id": id }));
    assert_eq!(press.await?, ErrorCode::PeoplePaused);

    for _ in 0..2 {
        app.site.on("invite", sent(NOTED));
    }
    app.seam.run(FIRST);
    let is_sent = |account: &Value| account["meters"][0]["windows"][0]["used"] == 1;
    app.until("people.get", is_sent).await?;
    for reads in 1..=2 {
        let (talks, accepted) = (Vec::new(), Vec::new());
        let inbox = Found::Inbox { talks, accepted };
        app.site.on("inbox", Says::Now(Ok(inbox)));
        app.seam.run(HOUR * 7);
        let is_read =
            |account: &Value| app.site.times("inbox") == reads && account["is_reading"] == false;
        app.until("people.get", is_read).await?;
    }
    assert_eq!(app.site.times("people"), 2);

    app.site.on("session", signed_in());
    app.site.on("people", nobody());
    app.seam.run(HOUR * 10);
    app.until("people.get", |_| app.site.times("people") == 3)
        .await?;
    app.end().await
}

async fn three_jobs_with_people(app: &App) -> Outcome<Vec<Value>> {
    for _ in 0..3 {
        app.site.on("people", one_person(2));
    }
    let mut jobs = vec![app.start().await?];
    for title in ["Data Engineer", "Platform Engineer"] {
        jobs.push(app.start_for(title).await?);
    }
    app.until("referrals.list", |list| {
        let jobs = list["jobs"].as_array().into_iter().flatten();
        jobs.filter(|job| job["is_searched"] == true).count() == 3
    })
    .await?;
    app.until_no_run_goes_on().await?;
    Ok(jobs)
}

#[tokio::test]
async fn r12_7_after_a_signal_no_queued_work_opens_a_page_and_every_search_runs_when_it_may()
-> Outcome {
    let for_ms = u64::try_from(HOUR.as_millis())?;
    let restricted = Fault::Restricted {
        for_ms: Some(for_ms),
        is_final: false,
    };
    let limit = Fault::LimitReached {
        for_ms: Some(for_ms),
    };
    let reads = ["session", "inbox"].as_slice();
    for (fault, code, still) in [
        (Fault::Throttled, "people_paused", [].as_slice()),
        (restricted, "people_paused", &[]),
        (limit, "people_paused", reads),
        (Fault::Checkpoint, "people_checkpoint", &[]),
        (Fault::SignedOut, "people_signed_out", &[]),
    ] {
        let app = App::connected().await?;
        let jobs = three_jobs_with_people(&app).await?;
        let before = app.site.asked().len();
        let go = Arc::new(Notify::new());
        let signal = Box::new(Says::Now(Err(fault)));
        app.site.on("people", Says::Held(Arc::clone(&go), signal));
        app.call("referrals.discover", json!({ "id": jobs[0] }))
            .await?;
        app.until("people.get", |_| app.site.asked().len() > before)
            .await?;
        for id in &jobs[1..] {
            app.call("referrals.discover", json!({ "id": id })).await?;
        }
        app.call("contacts.sync", json!({})).await?;
        app.call("people.check", json!({})).await?;
        if !still.is_empty() {
            app.site.on("session", signed_in());
            let (talks, accepted) = (Vec::new(), Vec::new());
            let inbox = Found::Inbox { talks, accepted };
            app.site.on("inbox", Says::Now(Ok(inbox)));
        }
        go.notify_one();
        let codes = |list: &Value| -> Vec<Value> {
            let all = list["operations"].as_array().into_iter().flatten();
            let finds = all.filter(|one| one["kind"] == "people_find" && one["state"] == "failed");
            finds.map(|one| one["error_code"].clone()).collect()
        };
        let list = app
            .until("operations.list", |list| {
                let mut all = list["operations"].as_array().into_iter().flatten();
                let is_open = |one: &Value| one["state"] == "queued" || one["state"] == "running";
                codes(list).len() == 3 && !all.any(is_open)
            })
            .await?;
        assert_eq!(codes(&list), [code; 3]);
        let first = "people lumen [\"Backend Engineer\", \"\"] page 2";
        let mut asked = app.site.asked().split_off(before);
        asked[1..].sort_unstable_by(|one, other| other.cmp(one));
        assert_eq!(asked[0], first, "{code}");
        assert_eq!(asked[1..], *still, "{code}");

        for _ in &jobs {
            app.site.on("people", nobody());
        }
        let before = app.site.times("people");
        match code {
            "people_paused" => app.site.on("session", signed_in()),
            "people_signed_out" => app.sign_in().await?,
            _ => {
                app.site.on("sign_in", signed_in());
                app.call("people.connect", json!({})).await?;
                app.until("people.get", |account| account["state"] == "to_continue")
                    .await?;
                app.call("people.resume", json!({})).await?;
            }
        }
        if code == "people_paused" {
            app.seam.run(HOUR);
        }
        app.until("people.get", |_| app.site.times("people") == before + 3)
            .await?;
        for title in ["Backend Engineer", "Data Engineer", "Platform Engineer"] {
            let search = format!("people lumen [\"{title}\", \"\"] page 2");
            let times = app.site.times(&search);
            assert_eq!(times, 1 + usize::from(search == first), "{search}");
        }
    }
    Ok(())
}

fn finds(list: &Value) -> Vec<&Value> {
    let all = list["operations"].as_array().into_iter().flatten();
    all.filter(|one| one["kind"] == "people_find").collect()
}

/// The site holds its answer to a search for the first job while the candidate asks for the others, and
/// then it gives `answer`.
async fn with_the_rest_queued(app: &App, jobs: &[Value], answer: Says) -> Outcome<Arc<Notify>> {
    let before = app.site.asked().len();
    let go = Arc::new(Notify::new());
    let held = Says::Held(Arc::clone(&go), Box::new(answer));
    app.site.on("people", held);
    let [first, rest @ ..] = jobs else {
        return Err("there is no job".into());
    };
    app.call("referrals.discover", json!({ "id": first }))
        .await?;
    app.until("people.get", |_| app.site.asked().len() > before)
        .await?;
    for id in rest {
        app.call("referrals.discover", json!({ "id": id })).await?;
    }
    Ok(go)
}

#[tokio::test]
async fn r12_7_after_a_pause_only_the_searches_that_are_still_wanted_run() -> Outcome {
    let app = App::connected().await?;
    let jobs = three_jobs_with_people(&app).await?;
    let now = app.ctx.clock.now();
    let an_ask_is_out = move |db: &Connection| {
        let Some(ask) = asks(db)?.into_iter().next() else {
            return Ok(false);
        };
        sending(db, &ask.id, &[], now)?;
        store_people::sent(db, &ask.id, now)?;
        Ok(true)
    };
    app.until("referrals.list", |list| {
        list["jobs"][0]["people"][0]["standing"] == "queued"
    })
    .await?;
    assert!(app.ctx.store.write(an_ask_is_out).await?);
    let throttled = Says::Now(Err(Fault::Throttled));
    let go = with_the_rest_queued(&app, &jobs, throttled).await?;
    go.notify_one();
    let stopped = |list: &Value| {
        let stopped = |one: &&&Value| one["error_code"] == "people_paused";
        finds(list).iter().filter(stopped).count() == 3
    };
    let list = app.until("operations.list", stopped).await?;
    app.call("applications.archive", json!({ "id": jobs[0] }))
        .await?;
    let second = finds(&list)
        .into_iter()
        .find(|one| one["application_id"] == jobs[1] && one["state"] == "failed")
        .ok_or("the second search is lost")?;
    let given_up = app
        .call("operations.cancel", json!({ "id": second["id"] }))
        .await?;
    assert_eq!(given_up["state"], "cancelled");
    app.call("people.set", json!({ "asks_first": false }))
        .await?;

    let before = app.site.times("people");
    app.site.on("session", signed_in());
    for _ in &jobs {
        app.site.on("people", nobody());
    }
    app.seam.run(HOUR);
    app.until("people.get", |_| app.site.times("people") > before)
        .await?;
    for reads in 1..=2 {
        let (talks, accepted) = (Vec::new(), Vec::new());
        let inbox = Found::Inbox { talks, accepted };
        app.site.on("inbox", Says::Now(Ok(inbox)));
        app.seam.run(HOUR * 7);
        let is_read =
            |account: &Value| app.site.times("inbox") == reads && account["is_reading"] == false;
        app.until("people.get", is_read).await?;
    }
    let ran = app.site.asked();
    let ran: Vec<_> = ran.iter().filter(|one| one.ends_with("page 2")).collect();
    let [stopped, wanted] = ["Backend", "Platform"]
        .map(|title| format!("people lumen [\"{title} Engineer\", \"\"] page 2"));
    assert_eq!(ran, [&stopped, &wanted]);
    Ok(())
}

#[tokio::test]
async fn r12_7_a_queued_search_for_an_application_that_was_archived_opens_no_page() -> Outcome {
    let app = App::connected().await?;
    let jobs = three_jobs_with_people(&app).await?;
    let before = app.site.asked().len();
    let go = with_the_rest_queued(&app, &jobs[..2], nobody()).await?;
    app.call("applications.archive", json!({ "id": jobs[1] }))
        .await?;
    go.notify_one();
    assert_eq!(app.failed("people_find").await?, "cancelled");
    assert_eq!(app.site.asked().len(), before + 1);
    Ok(())
}

#[tokio::test]
async fn r12_7_the_look_up_of_a_company_waits_for_a_limit_on_searches() -> Outcome {
    let app = App::connected().await?;
    app.site.on("people", one_person(2));
    let known = app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.until_no_run_goes_on().await?;
    let go = with_the_rest_queued(&app, &[known], limit(Some(DAY))).await?;
    let job = app.job_at("Corvid Labs", "Data Engineer", None).await?;
    let started = app.call("referrals.start", json!({ "id": job })).await?;
    app.call("referrals.discover", json!({ "id": started["card"]["id"] }))
        .await?;
    go.notify_one();
    app.until("operations.list", |list| {
        let stopped = |one: &&&Value| one["error_code"] == "people_paused";
        finds(list).iter().filter(stopped).count() == 2
    })
    .await?;
    assert_eq!(app.site.times("companies"), 1);

    app.site.on("session", signed_in());
    app.site
        .on("companies", companies(&[("corvid", "Corvid Labs")]));
    for _ in 0..2 {
        app.site.on("people", nobody());
    }
    app.seam.run(DAY);
    app.until("people.get", |_| app.site.times("people corvid") == 1)
        .await?;
    assert_eq!(app.site.times("companies"), 2);
    Ok(())
}

#[tokio::test]
async fn r12_7_after_a_signal_a_queued_ask_opens_no_page_and_neither_does_the_look_for_one()
-> Outcome {
    let app = App::connected().await?;
    app.site.on("people", two_people());
    let id = app.start().await?;
    app.stand(&[("Omar S.", "queued"), ("Rhea Nair", "queued")])
        .await?;
    app.until_no_run_goes_on().await?;
    let before = app.site.asked().len();
    let throttled = Says::Now(Err(Fault::Throttled));
    let go = with_the_rest_queued(&app, &[id], throttled).await?;
    let now = app.ctx.clock.now();
    let one_is_out = move |db: &Connection| {
        let asks = asks(db)?;
        if let Some(ask) = asks.first() {
            sending(db, &ask.id, &[], now)?;
        }
        Ok(asks)
    };
    let asks = app.ctx.store.write(one_is_out).await?;
    assert_eq!(asks.len(), 2);
    for ask in asks {
        let (subject, input) = (Subject::default(), json!({ "ask_id": ask.id }));
        let runner = &app.ctx.runner;
        runner
            .submit(people::SEND, RequestedBy::App, subject, input)
            .await?;
    }
    go.notify_one();
    let list = app
        .until("operations.list", |list| {
            let mut all = list["operations"].as_array().into_iter().flatten();
            all.all(|one| one["state"] != "queued" && one["state"] != "running")
        })
        .await?;
    let all = list["operations"].as_array().into_iter().flatten();
    let sends = all.filter(|one| one["kind"] == people::SEND);
    let codes: Vec<_> = sends.map(|one| one["error_code"].clone()).collect();
    assert_eq!(codes, ["people_paused"; 2]);
    assert_eq!(app.site.asked().len(), before + 1);
    Ok(())
}

/// 1 job with Omar, and a search by hand that `signal` stopped.
async fn a_stopped_search(app: &App, signal: Says) -> Outcome<Value> {
    app.site.on("people", one_person(2));
    let id = app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.until_no_run_goes_on().await?;
    app.site.on("people", signal);
    app.call("referrals.discover", json!({ "id": id })).await?;
    app.failed("people_find").await?;
    Ok(id)
}

#[tokio::test]
async fn r12_7_a_pause_of_all_work_and_a_limit_on_searches_both_end_before_the_next_search()
-> Outcome {
    for (limit_lasts, next) in [(HOUR / 2, HOUR), (DAY, DAY)] {
        let app = App::connected().await?;
        let id = a_stopped_search(&app, limit(Some(limit_lasts))).await?;
        app.site.on("session", Says::Now(Err(Fault::Throttled)));
        app.call("people.check", json!({})).await?;
        app.failed("people_check").await?;
        let now = app.ctx.clock.now();
        let after =
            |wait: Duration| Ok::<_, Box<dyn Error>>(now + i64::try_from(wait.as_millis())?);
        let account = app.call("people.get", json!({})).await?;
        let pause =
            json!({ "signal": "throttled", "meter": null, "since": now, "until": after(HOUR)? });
        assert_eq!(account["pauses"], json!([pause]));
        assert_eq!(account["next_search_at"], after(next)?);

        for _ in 0..2 {
            app.site.on("session", signed_in());
        }
        app.site.on("people", nobody());
        app.seam.run(HOUR);
        if next > HOUR {
            let has_a_limit = |account: &Value| account["pauses"][0]["meter"] == "searches";
            app.until("people.get", has_a_limit).await?;
            let press = app.refused("referrals.discover", json!({ "id": id }));
            assert_eq!(press.await?, ErrorCode::PeoplePaused);
            assert_eq!(app.site.times("people"), 2);
            app.until_no_run_goes_on().await?;
            app.seam.run(next - HOUR);
        }
        app.until("people.get", |_| app.site.times("people") == 3)
            .await?;
    }
    Ok(())
}

#[tokio::test]
async fn r12_7_a_pause_that_ends_while_the_computer_sleeps_is_over_when_it_wakes() -> Outcome {
    let app = App::connected().await?;
    a_stopped_search(&app, Says::Now(Err(Fault::Throttled))).await?;
    app.site.on("session", signed_in());
    app.site.on("people", nobody());
    app.seam.sleep(HOUR * 8);
    app.seam.run(MINUTE);
    app.until("people.get", |_| app.site.times("people") == 3)
        .await?;
    assert_eq!(app.site.times("session"), 1);
    Ok(())
}

#[tokio::test]
async fn r12_7_a_sign_in_during_a_pause_leaves_the_pause() -> Outcome {
    let app = App::connected().await?;
    let id = a_stopped_search(&app, Says::Now(Err(Fault::Throttled))).await?;
    let before = app.site.asked().len();
    let out = |db: &Connection| {
        let mut account = account(db)?;
        account.state = AccountState::SignedOut;
        set_account(db, &account)
    };
    app.ctx.store.write(out).await?;
    app.sign_in().await?;
    let account = app.call("people.get", json!({})).await?;
    assert_eq!(account["pauses"][0]["signal"], "throttled");
    let press = app.refused("referrals.discover", json!({ "id": id }));
    assert_eq!(press.await?, ErrorCode::PeoplePaused);
    assert_eq!(app.site.asked()[before..], ["sign_in"]);
    Ok(())
}

#[tokio::test]
async fn r12_7_a_limit_that_is_over_stays_until_the_site_answers() -> Outcome {
    let app = App::connected().await?;
    let start = app.ctx.clock.now();
    let id = a_stopped_search(&app, limit(Some(DAY))).await?;
    let detail = "no network".to_owned();
    app.site
        .on("session", Says::Now(Err(Fault::Transient { detail })));
    app.seam.run(DAY);
    app.failed("people_check").await?;
    let account = app.call("people.get", json!({})).await?;
    let until = start + i64::try_from(DAY.as_millis())?;
    let over = json!({ "signal": "limit", "meter": "searches", "since": start, "until": until });
    assert_eq!(account["pauses"], json!([over]));
    assert_eq!(account["next_search_at"], Value::Null);
    let press = app.refused("referrals.discover", json!({ "id": id }));
    assert_eq!(press.await?, ErrorCode::PeoplePaused);
    assert_eq!(app.site.times("people"), 2);

    app.site.on("session", signed_in());
    app.site.on("people", nobody());
    app.seam.run(HOUR);
    app.until("people.get", |_| app.site.times("people") == 3)
        .await?;
    let account = app.call("people.get", json!({})).await?;
    assert_eq!(account["pauses"], json!([]));
    Ok(())
}

#[tokio::test]
async fn r12_7_the_account_names_each_kind_that_met_a_limit() -> Outcome {
    let app = App::connected().await?;
    app.site.on("people", one_person(2));
    let id = app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.site.on("people", limit(Some(DAY)));
    app.until_no_run_goes_on().await?;
    app.call("referrals.discover", json!({ "id": id })).await?;
    app.failed("people_find").await?;
    let searches = app.ctx.clock.now();
    app.site.on("invite", limit(None));
    app.seam.run(FIRST);
    let account = app
        .until("people.get", |account| account["pauses"][1].is_object())
        .await?;
    let invites = app.ctx.clock.now();
    let day = i64::try_from(DAY.as_millis())?;
    let named = |meter: &str, since: i64, days: i64| {
        let until = since + days * day;
        json!({ "signal": "limit", "meter": meter, "since": since, "until": until })
    };
    let of_invites = named("invites", invites, 7);
    assert_eq!(
        account["pauses"],
        json!([of_invites, named("searches", searches, 1)])
    );
    assert_eq!(account["next_search_at"], searches + day);
    let press = app.refused("referrals.discover", json!({ "id": id }));
    assert_eq!(press.await?, ErrorCode::PeoplePaused);

    app.site.on("session", signed_in());
    app.site.on("people", nobody());
    app.seam.run(DAY);
    let account = app
        .until("people.get", |account| account["pauses"][1].is_null())
        .await?;
    assert_eq!(account["pauses"], json!([of_invites]));
    assert_eq!(account["next_search_at"], Value::Null);
    app.until("people.get", |_| app.site.times("people") == 3)
        .await?;
    assert_eq!(app.site.times("invite"), 1);
    Ok(())
}

#[tokio::test]
async fn r12_7_a_search_past_a_lowered_cap_waits_and_the_account_says_until_when() -> Outcome {
    let app = App::connected().await?;
    app.site.on("people", one_person(2));
    let id = app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    let start = app.ctx.clock.now();
    let six = move |db: &Connection| {
        (0..6).try_for_each(|_| spend(db, Meter::Searches.name(), None, start))
    };
    app.ctx.store.write(six).await?;
    app.site.on("people", limit(Some(DAY)));
    app.until_no_run_goes_on().await?;
    app.call("referrals.discover", json!({ "id": id })).await?;
    app.failed("people_find").await?;
    app.site.on("session", signed_in());
    app.seam.run(DAY);
    let account = app
        .until("people.get", |account| account["pauses"] == json!([]))
        .await?;
    let month = Window::Month.ms();
    assert_eq!(account["next_search_at"], start + month);
    let press = app.refused("referrals.discover", json!({ "id": id }));
    assert_eq!(press.await?, ErrorCode::PeoplePaused);
    assert_eq!(app.site.times("people"), 2);

    app.site.on("people", nobody());
    app.seam.run(DAY * 30);
    app.until("people.get", |_| app.site.times("people") == 3)
        .await?;
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn r12_7_a_message_waits_during_a_limit_on_messages_and_an_invite_goes_out() -> Outcome {
    let app = App::in_chrome().await?;
    let people = vec![
        card("omar-s", "Omar S.", "Engineering Manager", 1),
        card("rhea-n", "Rhea Nair", "Staff Engineer", 2),
    ];
    app.site
        .on("people", Says::Now(Ok(Found::People { people })));
    app.site.on("message", limit(Some(DAY)));
    app.site.on("invite", sent(NOTED));
    app.start().await?;
    app.stand(&[("Omar S.", "queued"), ("Rhea Nair", "queued")])
        .await?;
    app.seam.run(FIRST);
    let job = app.stand(&[("Rhea Nair", "invite_sent")]).await?;
    let now = app.ctx.clock.now();
    let until = now + i64::try_from(DAY.as_millis())?;
    assert_eq!(app.ask_of(&job, "Omar S.")?["goes_at"], until);
    let account = app.call("people.get", json!({})).await?;
    let pause = json!({ "signal": "limit", "meter": "messages", "since": now, "until": until });
    assert_eq!(account["pauses"], json!([pause]));
    assert_eq!(account["next_search_at"], Value::Null);
    app.seam.run(HOUR * 23);
    app.until("referrals.list", |_| true).await?;
    assert_eq!(app.site.times("message"), 1);
    app.site.on("session", signed_in());
    app.site.on("message", sent(WRITTEN));
    app.seam.run(HOUR);
    app.stand(&[("Omar S.", "message_sent")]).await?;
    app.end().await
}

#[tokio::test]
async fn r12_7_a_restriction_lowers_the_limit_on_invites() -> Outcome {
    let app = App::connected().await?;
    let start = app.ctx.clock.now();
    let ten = move |db: &Connection| {
        (0..10).try_for_each(|_| spend(db, Meter::Invites.name(), None, start))
    };
    app.ctx.store.write(ten).await?;
    app.site.on("people", one_person(2));
    let id = app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    let restricted = Fault::Restricted {
        for_ms: Some(u64::try_from(HOUR.as_millis())?),
        is_final: false,
    };
    app.site.on("people", Says::Now(Err(restricted)));
    app.until_no_run_goes_on().await?;
    app.call("referrals.discover", json!({ "id": id })).await?;
    app.failed("people_find").await?;
    app.site.on("session", signed_in());
    app.site.on("people", nobody());
    app.seam.run(HOUR);
    let account = app
        .until("people.get", |account| account["pauses"] == json!([]))
        .await?;
    let invites = json!({ "span": "day", "used": 10, "most": 8, "usual": 13, "own": null });
    assert_eq!(account["meters"][1]["windows"], json!([invites]));
    let job = app.stand(&[("Omar S.", "queued")]).await?;
    let day = i64::try_from(DAY.as_millis())?;
    assert_eq!(app.ask_of(&job, "Omar S.")?["goes_at"], start + day);
    Ok(())
}

#[tokio::test]
async fn r12_7_a_restriction_stops_the_site_and_the_application_still_goes_out_after_2_days()
-> Outcome {
    let app = App::connected().await?;
    let restricted = Fault::Restricted {
        for_ms: None,
        is_final: false,
    };
    app.site.on("people", Says::Now(Err(restricted)));
    app.start().await?;
    let account = app
        .until("people.get", |account| account["pauses"] != json!([]))
        .await?;
    assert_eq!(account["pauses"][0]["signal"], "restricted");
    assert_eq!(
        app.refused("contacts.sync", json!({})).await?,
        ErrorCode::PeoplePaused
    );
    let list = app.call("referrals.list", json!({})).await?;
    assert_eq!(list["jobs"][0]["applies_because"], "days_over");
    app.seam.run(DAY);
    app.seam.run(DAY);
    app.until("referrals.list", |list| {
        list["jobs"][0]["stage"] == "queued"
    })
    .await?;
    assert_eq!(app.site.times("people"), 1);
    Ok(())
}

#[tokio::test]
async fn r12_7_after_a_pause_the_app_reads_the_session_before_it_goes_on() -> Outcome {
    let app = App::connected().await?;
    app.site.on("people", Says::Now(Err(Fault::Throttled)));
    app.start().await?;
    assert_eq!(app.failed("people_find").await?, "people_paused");
    let account = app.call("people.get", json!({})).await?;
    assert_eq!(account["pauses"][0]["signal"], "throttled");
    app.site.on("session", signed_in());
    app.site.on("people", two_people());
    app.seam.run(HOUR);
    app.stand(&[("Omar S.", "queued")]).await?;
    let search = "people lumen [\"Backend Engineer\", \"\"] page 1";
    assert_eq!(
        app.site.asked()[1..5],
        ["companies Lumen Health", search, "session", search]
    );
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn asks_wait_while_the_candidate_is_signed_out_and_go_on_20_minutes_after() -> Outcome {
    let app = App::in_chrome().await?;
    app.site.on("people", two_people());
    app.site.on("invite", Says::Now(Err(Fault::SignedOut)));
    app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.seam.run(FIRST);
    app.stand(&[("Omar S.", "paused")]).await?;
    let account = app.call("people.get", json!({})).await?;
    assert_eq!(account["state"], "signed_out");
    assert_eq!(
        app.refused("contacts.sync", json!({})).await?,
        ErrorCode::PeopleSignedOut
    );
    app.sign_in().await?;
    app.site.on("invite", sent(NOTED));
    app.seam.run(MINUTE * 19);
    app.stand(&[("Omar S.", "queued")]).await?;
    assert_eq!(app.site.times("invite"), 1);
    app.seam.run(MINUTE);
    app.stand(&[("Omar S.", "invite_sent")]).await?;
    app.end().await
}

#[cfg(unix)]
#[tokio::test]
async fn r12_7_after_a_checkpoint_asks_go_on_only_when_the_candidate_says_so() -> Outcome {
    let app = App::in_chrome().await?;
    app.site.on("people", two_people());
    app.site.on("invite", Says::Now(Err(Fault::Checkpoint)));
    app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.seam.run(FIRST);
    app.until("people.get", |account| account["state"] == "checkpoint")
        .await?;
    let check = app.refused("people.check", json!({}));
    assert_eq!(check.await?, ErrorCode::PeopleCheckpoint);
    app.site.on("sign_in", signed_in());
    app.call("people.connect", json!({})).await?;
    app.until("people.get", |account| account["state"] == "to_continue")
        .await?;
    app.seam.run(DAY);
    app.stand(&[("Omar S.", "paused")]).await?;
    assert_eq!(app.site.times("invite"), 1);
    app.site.on("invite", sent(NOTED));
    app.call("people.resume", json!({})).await?;
    app.stand(&[("Omar S.", "invite_sent")]).await?;
    app.end().await
}

#[tokio::test]
async fn a_module_that_breaks_ends_its_operation_and_nothing_else() -> Outcome {
    let app = App::connected().await?;
    app.site.on("people", Says::PanicsAfter(Vec::new()));
    app.start().await?;
    assert_eq!(app.failed("people_find").await?, "run_panicked");
    app.site.on("people", two_people());
    app.seam.run(HOUR);
    app.stand(&[("Omar S.", "queued")]).await?;
    Ok(())
}

#[tokio::test]
async fn a_search_that_met_a_changed_page_or_none_at_all_runs_again_after_a_day() -> Outcome {
    let wanted = "results()".to_owned();
    let changed = Fault::PageChanged {
        wanted: wanted.clone(),
    };
    for fault in [changed, Fault::TimedOut { wanted }] {
        let app = App::connected().await?;
        app.site.on("people", Says::Now(Err(fault)));
        app.start().await?;
        assert_eq!(app.failed("people_find").await?, "site_changed");
        app.seam.run(HOUR * 2);
        app.site.on("people", nobody());
        app.start_for("Platform Engineer").await?;
        let is_over = |list: &Value| {
            let mut jobs = list["jobs"].as_array().into_iter().flatten();
            jobs.any(|job| job["title"] == "Platform Engineer" && job["is_searched"] == true)
        };
        app.until("referrals.list", is_over).await?;
        let first = "people lumen [\"Backend Engineer\", \"\"] page 1";
        assert_eq!(app.site.times(first), 1, "{:?}", app.site.asked());
        app.site.on("people", nobody());
        app.seam.run(DAY);
        app.until("referrals.list", |_| app.site.times(first) == 2)
            .await?;
    }
    Ok(())
}

#[tokio::test]
async fn an_app_that_allows_no_send_sends_nothing() -> Outcome {
    let app = App::connected().await?;
    for budget in locked(&app.site.budgets).iter_mut().take(3) {
        budget.most = 0;
    }
    app.site.on("people", two_people());
    app.start().await?;
    let job = app.stand(&[("Omar S.", "queued")]).await?;
    assert_eq!(app.ask_of(&job, "Omar S.")?["goes_at"], Value::Null);
    app.seam.run(DAY);
    app.until("referrals.list", |_| true).await?;
    assert_eq!(app.site.times("invite"), 0);
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn r12_6_the_app_refuses_a_send_that_passes_a_budget() -> Outcome {
    let app = App::in_chrome().await?;
    locked(&app.site.budgets)[2].most = 0;
    app.site.on("people", two_people());
    let meters = &[Meter::Invites, Meter::Messages];
    app.site.on("invite", sent(meters));
    app.start().await?;
    app.stand(&[("Omar S.", "queued")]).await?;
    app.seam.run(FIRST);
    app.until("referrals.list", |_| !locked(&app.site.refused).is_empty())
        .await?;
    let job = app.stand(&[("Omar S.", "queued")]).await?;
    assert_eq!(app.ask_of(&job, "Omar S.")?["sent_at"], Value::Null);
    let account = app.call("people.get", json!({})).await?;
    assert_eq!(account["meters"][1]["windows"][0]["used"], 0);
    app.end().await
}

#[tokio::test]
async fn the_candidate_can_stop_an_ask_and_never_ask_a_person() -> Outcome {
    let app = App::connected().await?;
    app.site.on("people", two_people());
    app.start().await?;
    let job = app
        .stand(&[("Omar S.", "queued"), ("Rhea Nair", "queued")])
        .await?;
    let ask = app.ask_of(&job, "Omar S.")?["id"].clone();
    app.call("asks.stop", json!({ "id": ask })).await?;
    let job = app
        .stand(&[("Omar S.", "found"), ("Dev K.", "queued")])
        .await?;
    let mut people = job["people"].as_array().into_iter().flatten();
    let omar = people.find(|one| one["name"] == "Omar S.");
    assert_eq!(omar.ok_or("Omar is gone")?["not_asked"], "stopped");
    assert_eq!(
        app.refused("asks.stop", json!({ "id": ask })).await?,
        ErrorCode::AskIsOut
    );
    let mut people = job["people"].as_array().into_iter().flatten();
    let rhea = people.find(|one| one["name"] == "Rhea Nair");
    let rhea = rhea.ok_or("Rhea is gone")?["contact_id"].clone();
    app.call("contacts.never_ask", json!({ "id": rhea }))
        .await?;
    let job = app.stand(&[("Rhea Nair", "found")]).await?;
    let mut people = job["people"].as_array().into_iter().flatten();
    let rhea = people.find(|one| one["name"] == "Rhea Nair");
    assert_eq!(rhea.ok_or("Rhea is gone")?["is_never"], true);
    app.seam.run(DAY);
    app.until("referrals.list", |_| true).await?;
    let asked = app.site.asked();
    let others = asked
        .iter()
        .any(|one| one.contains("omar-s") || one.contains("rhea-n"));
    assert!(!others, "{asked:?}");
    Ok(())
}

#[tokio::test]
async fn r12_3_with_no_account_or_no_wish_to_ask_no_referral_starts() -> Outcome {
    let app = App::new().await?;
    let job = app.job("Backend Engineer", None).await?;
    let start = || app.refused("referrals.start", json!({ "id": job }));
    assert_eq!(start().await?, ErrorCode::PeopleOff);
    assert_eq!(
        app.refused("people.check", json!({})).await?,
        ErrorCode::PeopleOff
    );
    app.sign_in().await?;
    app.call("people.set", json!({ "asks_first": false }))
        .await?;
    assert_eq!(start().await?, ErrorCode::PeopleOff);
    let listed = app.call("applications.list", json!({})).await?;
    assert_eq!(listed["applications"], json!([]));
    Ok(())
}

#[tokio::test]
async fn r12_5_a_limit_set_by_hand_stands_until_it_is_emptied_or_the_plan_changes() -> Outcome {
    let app = App::connected().await?;
    let limit = |meter: &str, span: &str, most: Value| json!({ "limit": { "meter": meter, "span": span, "most": most } });
    let invites = |account: &Value| account["meters"][1]["windows"][0].clone();
    let estimate = json!({ "span": "day", "used": 0, "most": 13, "usual": 13, "own": null });
    assert_eq!(invites(&app.call("people.get", json!({})).await?), estimate);
    for most in [5, 20] {
        let set = app.call("people.set", limit("invites", "day", json!(most)));
        let own = json!({ "span": "day", "used": 0, "most": most, "usual": most, "own": most });
        assert_eq!(invites(&set.await?), own);
    }
    let set = app.call("people.set", limit("messages", "day", json!(9)));
    assert_eq!(invites(&set.await?)["own"], 20, "1 limit leaves the others");
    let emptied = app.call("people.set", limit("invites", "day", Value::Null));
    assert_eq!(invites(&emptied.await?), estimate);
    app.call("people.set", limit("invites", "day", json!(5)))
        .await?;
    let other_plan = app.call("people.set", json!({ "membership": "premium" }));
    assert_eq!(invites(&other_plan.await?), estimate);
    for wrong in [
        limit("invites", "day", json!(0)),
        limit("invites", "day", json!(1_001)),
        limit("invites", "month", json!(5)),
    ] {
        let refused = app.refused("people.set", wrong.clone()).await?;
        assert_eq!(refused, ErrorCode::InvalidInput, "{wrong}");
    }
    Ok(())
}

#[tokio::test]
async fn nobody_at_the_company_means_no_wait() -> Outcome {
    let app = App::connected().await?;
    app.site.on("people", nobody());
    app.start().await?;
    app.until("referrals.list", |list| {
        list["jobs"][0]["stage"] == "queued"
    })
    .await?;
    assert_eq!(
        app.site.asked()[1..],
        [
            "companies Lumen Health",
            "people lumen [\"Backend Engineer\", \"\"] page 1"
        ]
    );
    Ok(())
}

const THREE: &[(&str, &str)] = &[
    ("lumen", "Lumen Health"),
    ("lumen-labs", "Lumen Labs"),
    ("lumen-health-gmbh", "Lumen Health GmbH"),
    ("lumenhealth", "LUMEN HEALTH, Inc."),
];

fn offered(job: &Value) -> Vec<&str> {
    let companies = job["companies"].as_array().into_iter().flatten();
    companies.filter_map(|one| one["handle"].as_str()).collect()
}

#[tokio::test]
async fn j12_10_a_name_that_3_companies_have_asks_the_candidate_once_and_keeps_the_answer()
-> Outcome {
    let app = App::connected().await?;
    app.site.on("companies", companies(THREE));
    let first = app.start_for("Backend Engineer").await?;
    let is_asked = |list: &Value| !offered(&list["jobs"][0]).is_empty();
    let list = app.until("referrals.list", is_asked).await?;
    let job = &list["jobs"][0];
    assert_eq!(offered(job), ["lumen", "lumen-health-gmbh", "lumenhealth"]);
    assert_eq!(job["is_searched"], false);
    assert_eq!(
        app.site.times("people"),
        0,
        "the app asked before the answer"
    );

    let second = app.start_for("Data Engineer").await?;
    let list = app.call("referrals.list", json!({})).await?;
    assert_eq!(offered(&list["jobs"][1]).len(), 3);
    assert_eq!(app.site.times("companies"), 1, "the app looked twice");

    for (id, handle, code) in [
        (&first, json!("lumen-labs"), ErrorCode::InvalidInput),
        (
            &json!("nobody"),
            json!("lumen"),
            ErrorCode::UnknownApplication,
        ),
    ] {
        let input = json!({ "id": id, "handle": handle });
        assert_eq!(app.refused("referrals.resolve_company", input).await?, code);
    }
    app.site.on("people", two_people());
    app.site.on("people", nobody());
    let pick = json!({ "id": second, "handle": "lumenhealth" });
    app.call("referrals.resolve_company", pick.clone()).await?;
    app.until("referrals.list", |_| app.site.times("people") == 2)
        .await?;
    let asked = app.site.asked();
    let mut searches: Vec<_> = asked
        .iter()
        .filter(|one| one.starts_with("people"))
        .collect();
    searches.sort();
    assert_eq!(
        searches,
        [
            "people lumenhealth [\"Backend Engineer\", \"\"] page 1",
            "people lumenhealth [\"Data Engineer\", \"\"] page 1"
        ]
    );
    assert_eq!(app.site.times("companies"), 1, "the app looked twice");
    assert_eq!(
        app.refused("referrals.resolve_company", pick).await?,
        ErrorCode::InvalidInput,
        "an answer that the app acted on changed"
    );
    Ok(())
}

#[tokio::test]
async fn an_employer_that_is_none_of_the_companies_has_nobody_until_the_candidate_looks_again()
-> Outcome {
    let app = App::connected().await?;
    app.site
        .on("companies", companies(&[("lumen-labs", "Lumen Labs")]));
    let id = app.start_for("Backend Engineer").await?;
    let is_asked = |list: &Value| offered(&list["jobs"][0]) == ["lumen-labs"];
    app.until("referrals.list", is_asked).await?;
    let none = json!({ "id": id, "handle": null });
    app.call("referrals.resolve_company", none).await?;
    let list = app
        .until("referrals.list", |list| {
            let job = &list["jobs"][0];
            job["stage"] == "queued" && job["is_searching"] == false
        })
        .await?;
    assert_eq!(list["jobs"][0]["is_searched"], true);
    assert_eq!(offered(&list["jobs"][0]), Vec::<&str>::new());
    assert_eq!(app.site.asked()[1..], ["companies Lumen Health"]);

    app.site
        .on("companies", companies(&[("lumen", "Lumen Health")]));
    app.site.on("people", two_people());
    app.call("referrals.discover", json!({ "id": id })).await?;
    app.until("referrals.list", |list| {
        list["jobs"][0]["people"].as_array().map(Vec::len) == Some(3)
    })
    .await?;
    Ok(())
}

#[tokio::test]
async fn an_employer_that_the_site_does_not_list_has_nobody() -> Outcome {
    let app = App::connected().await?;
    app.site.on("companies", companies(&[]));
    app.start_for("Backend Engineer").await?;
    app.until("referrals.list", |list| {
        list["jobs"][0]["stage"] == "queued"
    })
    .await?;
    assert_eq!(app.site.asked()[1..], ["companies Lumen Health"]);
    Ok(())
}

#[tokio::test]
async fn a_question_that_nobody_answers_holds_the_application_no_longer_than_its_wait() -> Outcome {
    let app = App::connected().await?;
    app.site.on("companies", companies(THREE));
    let job = app.job("Backend Engineer", None).await?;
    let started = app.call("referrals.start", json!({ "id": job })).await?;
    assert_eq!(started["card"]["stage"], "seeking_referral");
    app.until("referrals.list", |list| {
        !offered(&list["jobs"][0]).is_empty()
    })
    .await?;
    app.seam.run(DAY);
    let list = app.call("referrals.list", json!({})).await?;
    assert_eq!(list["jobs"][0]["stage"], "seeking_referral");
    app.seam.run(DAY);
    app.until("referrals.list", |list| {
        list["jobs"][0]["stage"] == "queued"
    })
    .await?;
    assert_eq!(app.site.times("companies"), 1);
    Ok(())
}

#[tokio::test]
async fn the_end_of_a_wait_sends_the_form_unless_the_candidate_finishes_it_by_hand() -> Outcome {
    for (by_hand, forms) in [(false, vec![(true, "app".to_owned())]), (true, Vec::new())] {
        let app = App::connected().await?;
        app.site.on("companies", companies(THREE));
        let link = Some("https://jobs.example/form");
        let id = app.start_linked("Backend Engineer", link).await?;
        app.until("referrals.list", |list| {
            !offered(&list["jobs"][0]).is_empty()
        })
        .await?;
        if by_hand {
            let form = app.call("apply.take_over", json!({ "id": id })).await?;
            assert_eq!(form["is_taken_over"], true);
        }
        assert_eq!(app.forms().await?, []);
        app.seam.run(DAY * 2);
        app.until("referrals.list", |list| {
            list["jobs"][0]["stage"] == "queued"
        })
        .await?;
        assert_eq!(app.forms().await?, forms, "by hand: {by_hand}");
    }
    Ok(())
}

#[tokio::test]
async fn a_build_with_no_module_says_so_and_plans_nothing() -> Outcome {
    let mut app = App::new().await?;
    app.ctx.people = None;
    let ctx = app.ctx.clone();
    app.dispatcher = Dispatcher::start(ACTIONS, || ctx)?;
    let account = app.call("people.get", json!({})).await?;
    assert_eq!(account["site"], Value::Null);
    assert_eq!(account["meters"], json!([]));
    assert_eq!(
        app.refused("people.connect", json!({})).await?,
        ErrorCode::PeopleOff
    );
    people::watch(app.ctx.clone()).await;
    Ok(())
}

#[tokio::test]
async fn r12_26_a_job_keeps_1_referrer_with_a_name_and_a_contact_that_reads_as_one() -> Outcome {
    let app = App::new().await?;
    let id = app.job("Backend Engineer", None).await?;
    let other = app.job("Data Engineer", None).await?;
    let referrer = |name: &str, contact: &str, may_name: bool| json!({ "id": id, "referrer": { "name": name, "contact": contact, "may_name": may_name } });
    for (name, contact, why) in [
        (" ", "", ErrorCode::InvalidInput),
        ("Mira K.", "mira@", ErrorCode::EmailInvalid),
        ("Mira K.", "call me", ErrorCode::PhoneInvalid),
    ] {
        let input = referrer(name, contact, true);
        assert_eq!(
            app.refused("jobs.set_referrer", input).await?,
            why,
            "{name} {contact}"
        );
    }
    let nobody = json!({ "id": "no-job", "referrer": null });
    let unknown = app.refused("jobs.set_referrer", nobody).await?;
    assert_eq!(unknown, ErrorCode::UnknownJob);
    let job = app.call("jobs.get", json!({ "id": id })).await?;
    assert_eq!(job["referrer"], Value::Null, "a refused referrer stayed");

    for (name, contact) in [
        ("Mira K.", ""),
        ("Dev P.", "+91 98765 43210"),
        ("Mira K.", "mira@example.com"),
    ] {
        let input = referrer(&format!(" {name} "), &format!("{contact} "), true);
        let job = app.call("jobs.set_referrer", input).await?;
        let kept = json!({ "name": name, "contact": contact, "may_name": true });
        assert_eq!(job["referrer"], kept);
    }
    let twin = app.call("jobs.get", json!({ "id": other })).await?;
    assert_eq!(
        twin["referrer"],
        Value::Null,
        "another job got the referrer"
    );
    let gone = json!({ "id": id, "referrer": null });
    let job = app.call("jobs.set_referrer", gone).await?;
    assert_eq!(job["referrer"], Value::Null);
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn r12_8_a_person_whose_page_is_gone_says_so_and_the_list_still_answers() -> Outcome {
    let server = Server::plain(|_| reply(404, &[("content-type", "text/html")], b"gone")).await?;
    let site = Site {
        origin: format!("http://{}", server.address),
        ..Site::new()
    };
    let app = App::with(site, installed_at()).await?;
    app.sign_in().await?;
    app.site.on("people", two_people());
    app.site.on("invite", Says::Real);
    app.site.on("invite", sent(NOTED));
    app.start().await?;
    app.stand(&[("Omar S.", "queued"), ("Rhea Nair", "queued")])
        .await?;
    app.seam.run(FIRST);
    assert_eq!(app.failed(people::SEND).await?, "person_gone");
    let job = app.stand(&[("Omar S.", "found")]).await?;
    let mut people = job["people"].as_array().into_iter().flatten();
    let omar = people.find(|one| one["name"] == "Omar S.");
    assert_eq!(omar.ok_or("Omar is no row")?["not_asked"], "person_gone");
    assert_eq!(app.ask_of(&job, "Omar S.")?["state"], "not_sent");
    app.seam.run(MINUTE);
    app.stand(&[("Rhea Nair", "invite_sent")]).await?;
    assert_eq!(app.used().await?, [1, 1]);
    app.end().await
}
