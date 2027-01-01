//! The candidate's mailbox, read by the real runner from a real IMAP server over TLS that holds the
//! mails of `fixtures/mail`.

#[path = "../common/model.rs"]
mod model;
#[allow(dead_code, reason = "each test program uses its own part of it")]
#[path = "../../../mail/tests/web/mod.rs"]
mod web;

mod codes;
mod doubt;
mod google;
mod model_reads;
mod moves;
mod reads_again;
mod refusals;
mod scope;

use std::error::Error;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Deadline, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::mail::Postbox;
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_fake_llm::FakeLlm;
use findsyoujobs_fake_mail::{FakeMail, HOST};
use findsyoujobs_mail::trust::Trust;
use findsyoujobs_store::apply::{self, End, Status};
use findsyoujobs_store::jobs::{self, Pay, ScannedJob};
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{Connection, Store, StoreError, applications};
use serde_json::{Value, json};
use tempfile::TempDir;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const DAY: i64 = 24 * 60 * 60 * 1_000;
const DEC_1: i64 = 1_796_126_400_000;
const NOW: i64 = DEC_1 + 14 * DAY;
const ADDRESS: &str = "asha.raman.jobs@example.com";
const PASSWORD: &str = "abcdefghijklmnop";

const TIDELINE: [&str; 3] = [
    "Tideline Systems",
    "Backend Engineer",
    "https://job-boards.greenhouse.io/tideline/jobs/4410021",
];
const NORTHWIND: [&str; 3] = [
    "Northwind",
    "Platform Engineer",
    "https://jobs.lever.co/northwind/6d1f0c52-7f0e-4b8e-9d7b-3f3b5a6c0d11",
];
const LUMEN: [&str; 3] = [
    "Lumen Health",
    "Senior Data Engineer",
    "https://careers.lumenhealth.example/jobs/senior-data-engineer",
];
const OAKRIDGE: [&str; 3] = [
    "Oakridge",
    "Site Reliability Engineer",
    "https://oakridge.wd5.myworkdayjobs.com/en-US/Careers/job/Remote/Site-Reliability-Engineer_R-20417",
];

fn code<T>(outcome: Result<T, CoreError>) -> Option<ErrorCode> {
    outcome.err().map(|error| error.code())
}

fn fixture(name: &str) -> Outcome<Vec<u8>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/mail");
    Ok(fs::read(folder.join(format!("{name}.eml")))?)
}

fn written(id: &str, from: &str, subject: &str, text: &str) -> Vec<u8> {
    let kind = "Content-Type: text/plain; charset=utf-8";
    format!("From: {from}\r\nSubject: {subject}\r\nMessage-ID: <{id}@mail.example>\r\n{kind}\r\n\r\n{text}\r\n")
        .into_bytes()
}

/// 1 run of the app, with its queue going, on a mailbox of a fake provider.
struct App {
    mail: FakeMail,
    ctx: Ctx,
    seam: Seam,
    dispatcher: Dispatcher,
    _folder: TempDir,
}

impl App {
    /// With mail off.
    async fn new() -> Outcome<Self> {
        Self::with(|ctx| ctx).await
    }

    async fn with(change: impl FnOnce(Ctx) -> Ctx) -> Outcome<Self> {
        let folder = TempDir::new()?;
        let mail = FakeMail::start(ADDRESS, PASSWORD).await?;
        let (clock, seam) = Clock::seam(NOW, 0);
        let store = Arc::new(Store::open(folder.path())?);
        let trust = Trust::only(mail.authority())?;
        let ctx = change(Ctx {
            secrets: Secrets::in_memory()?,
            mail: Arc::new(Postbox::trusting(trust)),
            ..Ctx::new(folder.path().to_owned(), store, Arc::new(clock))?
        });
        tokio::spawn(dispatch_loop(ctx.clone()));
        Ok(Self {
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            mail,
            ctx,
            seam,
            _folder: folder,
        })
    }

    /// With mail on, and all of the mailbox to read.
    async fn connected() -> Outcome<Self> {
        let app = Self::new().await?;
        app.call("mail.enable", json!({})).await?;
        app.connect(PASSWORD, json!({ "folder": null })).await?;
        app.mail.forget_commands();
        Ok(app)
    }

    async fn connect(&self, password: &str, reads: Value) -> Result<Value, CoreError> {
        let input = json!({
            "address": ADDRESS,
            "host": HOST,
            "port": self.mail.port(),
            "password": password,
            "reads": reads,
        });
        self.call("mail.connect", input).await
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        self.dispatcher.dispatch(action, input).await
    }

    /// Starts an application on December 1, as "Apply now" does, and returns its id.
    async fn queued(&self, [company, title, url]: [&str; 3]) -> Outcome<String> {
        let job = ScannedJob {
            canonical_url: Some(url.to_owned()),
            fingerprint: None,
            title: title.to_owned(),
            company: company.to_owned(),
            location_text: "Pune".to_owned(),
            workplace: "onsite",
            description: String::new(),
            posted_at: None,
            posted_text: String::new(),
            pay: Pay::default(),
            source: "greenhouse",
            board_url: None,
            job_types: "[]".to_owned(),
            trust_flags: "[]".to_owned(),
            search_text: title.to_lowercase(),
            role_key: None,
        };
        let start = move |db: &Connection| {
            let job = jobs::insert(db, &job, DEC_1)?;
            applications::start(db, &job, RequestedBy::User, DEC_1)
        };
        let id = self.ctx.store.write(start).await?;
        Ok(id.ok_or("the job has an application")?)
    }

    /// Puts a fixture in the inbox, as if it came this many days after December 1.
    fn arrives(&self, name: &str, day: i64) -> Outcome {
        self.receives(day, &fixture(name)?)
    }

    fn receives(&self, day: i64, raw: &[u8]) -> Outcome {
        Ok(self.mail.deliver("INBOX", DEC_1 + day * DAY, raw)?)
    }

    /// Presses Check now, and waits until every work on the mail ended.
    async fn check(&self) -> Outcome<Value> {
        self.call("mail.check_now", json!({})).await?;
        self.settled().await
    }

    async fn settled(&self) -> Outcome<Value> {
        let open = "SELECT count(*) FROM operations
            WHERE kind LIKE 'mail%' AND state IN ('queued', 'running')";
        self.until(open, 0).await?;
        Ok(self.call("mail.status", json!({})).await?)
    }

    /// Waits until the store answers `sql` with `expected`.
    async fn until(&self, sql: &'static str, expected: i64) -> Outcome {
        let wait = async {
            loop {
                let mut events = self.ctx.events.subscribe();
                if self.count(sql).await? == expected {
                    return Ok(());
                }
                events.recv().await?;
            }
        };
        let limit = Deadline::lasting(Duration::from_secs(30));
        Clock::start(0).within(limit, wait).await?
    }

    async fn count(&self, sql: &'static str) -> Result<i64, StoreError> {
        let read = move |db: &Connection| Ok(db.query_row(sql, [], |row| row.get(0))?);
        self.ctx.store.read(read).await
    }

    async fn application(&self, id: &str) -> Result<Value, CoreError> {
        self.call("applications.get", json!({ "id": id })).await
    }

    async fn stage(&self, id: &str) -> Outcome<String> {
        let application = self.application(id).await?;
        let stage = application["card"]["stage"].as_str().ok_or("no stage")?;
        Ok(stage.to_owned())
    }

    async fn signals(&self) -> Outcome<Vec<Value>> {
        let mut signals = self.call("mail.signals", json!({})).await?;
        let Value::Array(signals) = signals["signals"].take() else {
            return Err("no list of signals".into());
        };
        Ok(signals)
    }

    /// Keeps a run that pressed Submit this many days after December 1 and could not find out if the form arrived.
    async fn submits_unclearly(&self, id: &str, day: i64) -> Outcome<String> {
        let (id, at) = (id.to_owned(), DEC_1 + day * DAY);
        let submit = move |db: &Connection| {
            db.execute(
                "INSERT INTO documents (id, application_id, operation_id, markdown, model,
                    resume_markdown, resume_version, created_at)
                VALUES (?1, ?1, ?1, '# Asha', 'a-model', '# Asha', 1, 1)",
                [&id],
            )?;
            let run = apply::start(db, &id, "an-operation", &id, TIDELINE[2], true, at)?;
            let Some(run) = run else { return Ok(None) };
            apply::submitting(db, &run, at, true)?;
            let end = End {
                status: Status::Unconfirmed,
                code: Some("submit_unconfirmed".to_owned()),
                detail: String::new(),
                final_url: TIDELINE[2].to_owned(),
                evidence_from: None,
                evidence: String::new(),
            };
            apply::end(db, &run, &end, at)?;
            Ok(Some(run))
        };
        let run = self.ctx.store.write(submit).await?;
        Ok(run.ok_or("an earlier run has clicked")?)
    }

    async fn run_status(&self, run: String) -> Outcome<Status> {
        let run = self.ctx.store.read(move |db| apply::get(db, &run)).await?;
        Ok(run.ok_or("no run")?.status)
    }

    /// Every row that a check can write, but for the time of the last check.
    async fn rows(&self) -> Result<Vec<String>, StoreError> {
        let read = |db: &Connection| {
            let mut rows = Vec::new();
            for table in [
                "mails",
                "mail_applications",
                "mail_folders",
                "application_events",
                "applications",
            ] {
                let mut query = db.prepare(&format!("SELECT * FROM {table}"))?;
                let columns = query.column_count();
                let found = query.query_map([], |row| {
                    let values = (0..columns).map(|at| Ok(format!("{:?}", row.get_ref(at)?)));
                    values.collect::<Result<Vec<_>, _>>()
                })?;
                for row in found {
                    rows.push(format!("{table} {}", row?.join(" ")));
                }
            }
            Ok(rows)
        };
        self.ctx.store.read(read).await
    }

    fn fetched_mails(&self) -> usize {
        let commands = self.mail.commands();
        let is_body = |command: &&String| command.contains("BODY.PEEK[]");
        commands.iter().filter(is_body).count()
    }
}
