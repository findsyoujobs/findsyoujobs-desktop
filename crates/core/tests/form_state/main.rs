//! What an application shows of the tries to send its form, and what a form asked.

mod answers;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_store::applications;
use findsyoujobs_store::apply::{self, End, Status};
use findsyoujobs_store::jobs::{self, ManualJob};
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{Connection, Store, StoreError};
use serde_json::{Value, json};
use tempfile::TempDir;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const FORM: &str = "https://jobs.example/form";
const PAPER: &str = "paper for Kelpie Pay";

struct Opened {
    dispatcher: Dispatcher,
    store: Arc<Store>,
    id: String,
    _folder: TempDir,
}

fn ran(
    db: &Connection,
    id: &str,
    status: Status,
    code: Option<&str>,
    at: i64,
) -> Result<(), StoreError> {
    let run = apply::start(db, id, "an-operation", PAPER, FORM, at)?;
    ended(db, &run, status, code, at + 1)
}

fn ended(
    db: &Connection,
    run: &str,
    status: Status,
    code: Option<&str>,
    at: i64,
) -> Result<(), StoreError> {
    let end = End {
        status,
        code: code.map(str::to_owned),
        detail: String::new(),
        final_url: String::new(),
        evidence_from: None,
        evidence: String::new(),
    };
    apply::end(db, run, &end, at)
}

/// An application to `company` whose tailored resume is written.
fn queued(db: &Connection, company: &str) -> Result<Option<String>, StoreError> {
    let job = ManualJob {
        canonical_url: Some(format!("{FORM}?for={company}")),
        content_hash: None,
        fingerprint: None,
        title: "Engineer".to_owned(),
        company: company.to_owned(),
        description: String::new(),
        search_text: String::new(),
        role_key: None,
    };
    let job = jobs::find_or_insert(db, &job, 1)?;
    let id = applications::start(db, &job, RequestedBy::User, 1)?;
    db.execute(
        "INSERT INTO documents (id, application_id, operation_id, markdown, model,
            resume_markdown, resume_version, created_at)
        VALUES ('paper for ' || ?1, ?2, 'tailored for ' || ?1, '# Asha', 'a-model', '# Asha', 1, 1)",
        (company, &id),
    )?;
    Ok(id)
}

impl Opened {
    async fn queued() -> Outcome<Self> {
        let folder = TempDir::new()?;
        let store = Arc::new(Store::open(folder.path())?);
        let clock = Arc::new(Clock::start(0));
        let ctx = Ctx::new(PathBuf::new(), Arc::clone(&store), clock)?;
        let id = store.write(|db| queued(db, "Kelpie Pay")).await?;
        let id = id.ok_or("no application")?;
        Ok(Self {
            dispatcher: Dispatcher::start(ACTIONS, || ctx.clone())?,
            store,
            id,
            _folder: folder,
        })
    }

    async fn write(
        &self,
        change: impl FnOnce(&Connection, &str) -> Result<(), StoreError> + Send + 'static,
    ) -> Outcome {
        let id = self.id.clone();
        Ok(self.store.write(move |db| change(db, &id)).await?)
    }

    async fn application(&self) -> Outcome<Value> {
        let input = json!({ "id": self.id });
        Ok(self.dispatcher.dispatch("applications.get", input).await?)
    }
}

#[tokio::test]
async fn the_history_keeps_each_try_between_the_events_around_it() -> Outcome {
    let app = Opened::queued().await?;
    app.write(|db, id| {
        ran(db, id, Status::Blocked, Some("captcha_shown"), 2)?;
        applications::write_notes(db, id, "Try again", RequestedBy::User, 5)?;
        ran(db, id, Status::Blocked, Some("email_code_needed"), 6)
    })
    .await?;
    let application = app.application().await?;
    let history = application["history"].as_array().ok_or("no history")?;
    let rows: Vec<_> = history
        .iter()
        .map(|event| (&event["kind"], &event["form"]["code"], &event["at"]))
        .collect();
    let none = Value::Null;
    assert_eq!(
        rows,
        [
            (&json!("form_tried"), &json!("email_code_needed"), &json!(7)),
            (&json!("notes"), &none, &json!(5)),
            (&json!("form_tried"), &json!("captcha_shown"), &json!(3)),
            (&json!("started"), &none, &json!(1)),
        ]
    );
    Ok(())
}
