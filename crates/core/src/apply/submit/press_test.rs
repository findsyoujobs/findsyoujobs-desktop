//! Recorded forms in the real Chrome, in a run whose earlier press may have sent the form.

use std::error::Error;

use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_store::applications;
use findsyoujobs_store::jobs::{self, ManualJob};
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{Connection, Store};
use tempfile::TempDir;

use super::*;
use crate::browser::Jar;
use crate::clock::Clock;
use crate::secrets::Secrets;

pub type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const PAGE: [(&str, &str); 1] = [("Content-Type", "text/html; charset=utf-8")];
const EARLIER: i64 = 1_798_102_800_000;
const BOXES: &str = r#"const box = '<input aria-label="Security code" maxlength="1" type="text" required>';
  form.insertAdjacentHTML("beforeend", `<fieldset><legend>Security code</legend>${box.repeat(8)}</fieldset>`);"#;

/// NICE's real form, which does what `sends` says in place of its own submit.
fn nice(sends: &str) -> &'static str {
    nice_with(sends, "")
}

/// The same form, which also does what `starts` says when it comes.
fn nice_with(sends: &str, starts: &str) -> &'static str {
    let form = include_str!("../../../../../fixtures/apply/greenhouse-zero-answer.html");
    let script = format!(
        r#"<script>
const form = document.getElementById("application-form");
form.noValidate = true;
form.addEventListener("submit", async (event) => {{ event.preventDefault(); {sends} }});
{starts}
</script>"#
    );
    format!("{form}{script}").leak()
}

pub struct Rig {
    pub ctx: Ctx,
    pub sheet: Arc<Sheet>,
    pub run_id: String,
    pub employer: FakeLlm,
    pub folder: TempDir,
}

impl Rig {
    pub async fn on(form: &'static str) -> Outcome<Self> {
        let (folder, employer) = (TempDir::new()?, FakeLlm::site().await?);
        employer.otherwise(move |request| match request.path.as_str() {
            "/refused" => Reply::new(428, &PAGE),
            _ => Reply::new(200, &PAGE).chunk(form),
        });
        let store = Arc::new(Store::open(folder.path())?);
        let ctx = Ctx {
            secrets: Secrets::in_memory()?,
            ..Ctx::new(folder.path().to_owned(), store, Arc::new(Clock::start(0)))?
        };
        let run_id = ctx.store.write(pressed_once).await?;
        let sheet = Sheet::new(ctx.clone(), ctx.browser.open(Jar::Profile).await?, "");
        sheet.load(employer.url()).await?;
        Ok(Self {
            sheet: Arc::new(sheet),
            ctx,
            run_id: run_id.ok_or("no run")?,
            employer,
            folder,
        })
    }

    async fn submit(&self) -> Outcome<Submit> {
        Ok(Submit {
            run: OpCtx::alone(self.ctx.clone()),
            run_id: self.run_id.clone(),
            application_id: self.run().await?.application_id,
            sheet: Arc::clone(&self.sheet),
            before: Shown::before(&self.sheet).await?,
            settling: Settling::default(),
            folder: self.folder.path().to_owned(),
            pictures: 0,
        })
    }

    async fn button(&self) -> Outcome<Option<Node>> {
        let buttons = self.sheet.buttons().await?.into_iter();
        let mut sends = buttons.filter(|(_, button)| button.sends() && button.submits);
        Ok(sends.next().map(|(node, _)| node))
    }

    async fn run(&self) -> Outcome<apply::Run> {
        let id = self.run_id.clone();
        let run = self.ctx.store.read(move |db| apply::get(db, &id)).await?;
        Ok(run.ok_or("no run")?)
    }

    /// The run fills the form again, and the database still knows its earlier press.
    async fn keeps_the_earlier_press(self) -> Outcome {
        let run = self.run().await?;
        let (status, pressed_at) = (run.status, run.submitted_at);
        assert_eq!((status, pressed_at), (Status::Filling, Some(EARLIER)));
        self.ctx.browser.close().await;
        Ok(())
    }
}

fn told(clicked: &Clicked) -> String {
    match clicked {
        Clicked::Not(error) => format!("not: {error}"),
        Clicked::Open(errors) => format!("open: {errors:?}"),
        Clicked::Code(said) => format!("code: {said:?}"),
        Clicked::Ended(end) => format!("{:?}: {}", end.status, end.detail),
    }
}

/// A run of 1 application that pressed Submit at `EARLIER` and then went back to the form.
fn pressed_once(db: &Connection) -> Result<Option<String>, findsyoujobs_store::StoreError> {
    let job = ManualJob {
        canonical_url: None,
        content_hash: Some("nice-engineer".to_owned()),
        fingerprint: None,
        title: "Engineer".to_owned(),
        company: "NICE".to_owned(),
        description: String::new(),
        search_text: String::new(),
        role_key: None,
    };
    let job = jobs::find_or_insert(db, &job, 1)?;
    let Some(application) = applications::start(db, &job, RequestedBy::User, 1)? else {
        return Ok(None);
    };
    db.execute(
        "INSERT INTO documents (id, application_id, operation_id, markdown, model, resume_markdown,
            resume_version, created_at) VALUES ('paper', ?1, 'tailored', '# Asha', 'a-model', '# Asha', 1, 1)",
        [&application],
    )?;
    let run = apply::start(db, &application, "an-operation", "paper", "", true, 1)?;
    if let Some(run) = &run {
        apply::submitting(db, run, EARLIER, true)?;
        apply::go_back(db, run, Some(EARLIER))?;
    }
    Ok(run)
}

#[tokio::test]
async fn r11_16_a_cancel_before_the_click_keeps_an_earlier_press() -> Outcome {
    let rig = Rig::on(nice("")).await?;
    let (form, button) = (rig.submit().await?, rig.button().await?);
    form.run.cancel.cancel();
    let clicked = settle(form, button).await.map(drop);
    let code = clicked.map_err(|error| error.code());
    assert_eq!(code, Err(ErrorCode::Cancelled));
    rig.keeps_the_earlier_press().await
}

#[tokio::test]
async fn r11_16_a_click_that_missed_the_button_keeps_an_earlier_press() -> Outcome {
    let rig = Rig::on(nice("")).await?;
    let (form, button) = (rig.submit().await?, rig.button().await?);
    let covers = r#"(_, form) => {
        form.insertAdjacentHTML("beforeend", '<div style="position: fixed; inset: 0; z-index: 9999"></div>');
        return true;
    }"#;
    let page = rig.sheet.tab.page();
    let node = page.find("#application-form").await?;
    assert!(page.ask::<bool>(&node, covers, Vec::new()).await?);
    let clicked = settle(form, button).await?;
    let told = told(&clicked);
    assert!(told.starts_with("not: "), "{told}");
    rig.keeps_the_earlier_press().await
}

#[tokio::test]
async fn r11_16_a_hand_back_with_nothing_pressed_keeps_an_earlier_press() -> Outcome {
    let wants_a_code = format!(
        r#"{BOXES} form.querySelector("[type=submit]").disabled = true;
  document.querySelector("[aria-label=Apply]").remove();"#
    );
    let wants_a_code = nice_with("", &wants_a_code);
    for (form, says) in [(nice(""), "open: []"), (wants_a_code, "code: None")] {
        let rig = Rig::on(form).await?;
        let form = rig.submit().await?;
        let page = rig.sheet.tab.page();
        page.take_control().await?;
        page.hand_back().await?;
        let clicked = settle(form, None).await?;
        assert_eq!(told(&clicked), says);
        rig.keeps_the_earlier_press().await?;
    }
    Ok(())
}

#[tokio::test]
async fn r11_16_a_code_page_after_a_refusal_keeps_an_earlier_press() -> Outcome {
    let refused = r#"await fetch("/refused", { method: "POST", body: "the form" });"#;
    let rig = Rig::on(nice(&format!("{refused} {BOXES}"))).await?;
    let (form, button) = (rig.submit().await?, rig.button().await?);
    let clicked = settle(form, button).await?;
    assert_eq!(told(&clicked), "code: None");
    rig.keeps_the_earlier_press().await
}
