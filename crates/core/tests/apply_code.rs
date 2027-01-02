//! A form that waits for a mailed code gets it from the candidate.

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::apply::{CodeStep, wait_for_code};
use findsyoujobs_core::clock::{Clock, Seam};
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::event::Event;
use findsyoujobs_store::Store;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const NOW: i64 = 1_798_102_800_000;
const PRESSED_AT: i64 = NOW - 2_000;
const LIMIT: Duration = Duration::from_mins(20);

struct App {
    ctx: Ctx,
    seam: Seam,
    dispatcher: Dispatcher,
    id: String,
    _folder: TempDir,
}

impl App {
    /// With 1 application.
    async fn new() -> Outcome<Self> {
        let folder = TempDir::new()?;
        let (clock, seam) = Clock::seam(NOW, 0);
        let store = Arc::new(Store::open(folder.path())?);
        let ctx = Ctx::new(PathBuf::new(), store, Arc::new(clock))?;
        let dispatcher = Dispatcher::start(ACTIONS, || ctx.clone())?;
        let job = json!({
            "title": "Backend Engineer",
            "company": "Tideline Systems",
            "stage": "applied",
            "applied_at": NOW,
            "url": "https://job-boards.greenhouse.io/tideline/jobs/4410021",
        });
        let logged = dispatcher.dispatch("applications.add_manual", job).await?;
        let id = logged["card"]["id"].as_str().ok_or("no id")?.to_owned();
        Ok(Self {
            ctx,
            seam,
            dispatcher,
            id,
            _folder: folder,
        })
    }

    /// Waits for a code of 8 characters, as a run does. It comes back once the question is open.
    async fn waits(&self, refused: Option<&str>) -> Outcome<JoinHandle<Result<String, CoreError>>> {
        let step = CodeStep {
            application_id: self.id.clone(),
            sent_to: "asha@example.com".to_owned(),
            length: 8,
            refused: refused.map(str::to_owned),
            pressed_at: PRESSED_AT,
        };
        let told = Arc::new(Notify::new());
        let (ctx, tells) = (self.ctx.clone(), Arc::clone(&told));
        let wait =
            tokio::spawn(async move { wait_for_code(&ctx, step, || tells.notify_one()).await });
        told.notified().await;
        Ok(wait)
    }

    async fn code(&self) -> Outcome<Value> {
        let input = json!({ "id": self.id });
        Ok(self.dispatcher.dispatch("apply.get", input).await?["code"].take())
    }

    /// What the card says of the run and of the candidate.
    async fn needs(&self) -> Outcome<[Value; 3]> {
        let input = json!({ "id": self.id });
        let application = self.dispatcher.dispatch("applications.get", input).await?;
        Ok(["run_wants", "needs_user", "is_settled"].map(|name| application["card"][name].clone()))
    }

    async fn types(&self, id: &str, code: &str) -> Result<Value, ErrorCode> {
        let input = json!({ "id": id, "code": code });
        let answer = self.dispatcher.dispatch("apply.code", input).await;
        answer.map_err(|error| error.code())
    }
}

#[tokio::test]
async fn a_typed_code_reaches_the_run_that_waits_and_no_other() -> Outcome {
    let app = App::new().await?;
    assert_eq!(app.code().await?, Value::Null);
    let wait = app.waits(None).await?;
    let wanted = json!({
        "sent_to": "asha@example.com",
        "length": 8,
        "refused": null,
        "mailbox": "off",
        "mail_error": null,
        "pressed_at": PRESSED_AT,
        "gives_up_at": NOW + i64::try_from(LIMIT.as_millis())?,
    });
    assert_eq!(app.code().await?, wanted);
    let refused = Some(ErrorCode::InvalidInput);
    for (id, code) in [
        (app.id.as_str(), ""),
        (&app.id, "hQ7rTz2"),
        (&app.id, "hQ7rTz2M9"),
        ("another application", "hQ7rTz2M"),
    ] {
        assert_eq!(app.types(id, code).await.err(), refused, "{id} {code:?}");
    }
    assert_eq!(app.code().await?, wanted, "it still waits");
    let form = app.types(&app.id, " hQ7r Tz2M\n").await;
    assert_eq!(form.map(|form| form["code"].clone()), Ok(Value::Null));
    assert_eq!(wait.await??, "hQ7rTz2M");
    assert_eq!(app.types(&app.id, "hQ7rTz2M").await.err(), refused);
    Ok(())
}

#[tokio::test]
async fn a_code_that_the_page_refused_is_asked_for_again_with_its_words() -> Outcome {
    let app = App::new().await?;
    let wait = app.waits(Some("This code is not right.")).await?;
    assert_eq!(app.code().await?["refused"], "This code is not right.");
    app.types(&app.id, "aB3dE5gH")
        .await
        .map_err(|code| code.to_string())?;
    assert_eq!(wait.await??, "aB3dE5gH");
    Ok(())
}

#[tokio::test]
async fn a_run_that_gets_no_code_in_20_minutes_stops_and_takes_its_question_away() -> Outcome {
    let app = App::new().await?;
    let wait = app.waits(None).await?;
    app.seam.run(LIMIT);
    let end = wait.await?.map_err(|error| error.code());
    assert_eq!(end, Err(ErrorCode::EmailCodeNeeded));
    assert_eq!(app.code().await?, Value::Null);
    Ok(())
}

#[tokio::test]
async fn a_cancelled_run_takes_its_question_away() -> Outcome {
    let app = App::new().await?;
    let wait = app.waits(None).await?;
    wait.abort();
    assert!(wait.await.is_err_and(|error| error.is_cancelled()));
    assert_eq!(app.code().await?, Value::Null);
    assert_eq!(
        app.needs().await?,
        [json!(null), json!(false), json!(false)]
    );
    Ok(())
}

#[tokio::test]
async fn r8_23_a_form_needs_the_candidate_for_as_long_as_it_asks_them_for_a_code() -> Outcome {
    let app = App::new().await?;
    let nothing = [json!(null), json!(false), json!(false)];
    assert_eq!(app.needs().await?, nothing);
    let mut events = app.ctx.events.subscribe();
    let wait = app.waits(None).await?;
    assert_eq!(
        app.needs().await?,
        [json!("email_code"), json!(true), json!(false)]
    );
    assert!(matches!(events.try_recv()?, Event::ApplicationsChanged));
    app.types(&app.id, "hQ7rTz2M")
        .await
        .map_err(|code| code.to_string())?;
    wait.await??;
    assert_eq!(app.needs().await?, nothing);
    assert!(matches!(events.try_recv()?, Event::ApplicationsChanged));
    Ok(())
}
