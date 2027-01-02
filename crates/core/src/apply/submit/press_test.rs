//! Recorded forms in the real Chrome, and the press that may send them.

use std::error::Error;

use findsyoujobs_cdp::page::Hand;
use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_store::applications;
use findsyoujobs_store::jobs::{self, ManualJob};
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{Connection, Store, StoreError};
use serde_json::json;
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
const LISTS_PLACES: &str = include_str!("../../../../../fixtures/apply/lever-open-list.html");
const HAS_LONG_ANSWERS: &str = include_str!("../../../../../fixtures/apply/lever-pronouns.html");

/// NICE's real form, which does what `sends` says in place of its own submit. A link leads nowhere.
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
addEventListener("click", (event) => event.target.closest("a") && event.preventDefault());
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
        Self::with(form, started).await
    }

    /// The candidate pressed something at `EARLIER` that may have sent the form, and the run went back to it.
    async fn after_a_press(form: &'static str) -> Outcome<Self> {
        Self::with(form, pressed_once).await
    }

    async fn with(form: &'static str, run: Starts) -> Outcome<Self> {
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
        let run_id = ctx.store.write(run).await?;
        let sheet = Sheet::new(ctx.clone(), ctx.browser.open(Jar::Profile).await?);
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
            is_theirs: false,
            wants: RunWants::Submit,
            settling: Settling::default(),
            folder: self.folder.path().to_owned(),
            pictures: 0,
        })
    }

    async fn button(&self) -> Outcome<Press> {
        let buttons = self.sheet.buttons().await?.into_iter();
        let mut sends = buttons.filter(|(_, button)| button.sends() && button.submits);
        let (button, _) = sends.next().ok_or("no submit")?;
        Ok(Press::Click(button))
    }

    /// How many forms came to the server that refuses them.
    fn forms(&self) -> usize {
        let asked = self.employer.requests().into_iter();
        asked.filter(|one| one.path == "/refused").count()
    }

    async fn run(&self) -> Outcome<apply::Run> {
        let id = self.run_id.clone();
        let run = self.ctx.store.read(move |db| apply::get(db, &id)).await?;
        Ok(run.ok_or("no run")?)
    }

    /// The run fills the form again, and the database knows of this press.
    async fn goes_on_after(self, pressed_at: Option<i64>) -> Outcome {
        let run = self.run().await?;
        assert_eq!(
            (run.status, run.submitted_at),
            (Status::Filling, pressed_at)
        );
        self.ctx.browser.close().await;
        Ok(())
    }

    /// How many presses each frame heard that may have sent the form.
    async fn heard(&self) -> Result<usize, BrowserError> {
        let sights = self.sheet.sights().await?;
        Ok(sights.iter().map(Sight::sends).sum())
    }

    /// The candidate goes to `field` and presses Return there.
    async fn presses_return_in(&self, field: &str) -> Outcome {
        let page = self.sheet.tab.page();
        let node = page.find(field).await?;
        let focus = "(_, field) => { field.focus(); return true; }";
        assert!(page.ask::<bool>(&node, focus, Vec::new()).await?);
        page.take_control().await?;
        let key = |down| json!({ "type": "key", "down": down, "key": "Enter", "code": "Enter", "key_code": 13 });
        let hands: Vec<Hand> = serde_json::from_value(json!([key(true), key(false)]))?;
        Ok(page.forward(&hands).await?)
    }
}

fn told(clicked: &Clicked) -> String {
    match clicked {
        Clicked::Not(error) => format!("not: {error}"),
        Clicked::Changed => "changed".to_owned(),
        Clicked::Open(errors) => format!("open: {errors:?}"),
        Clicked::Code(said) => format!("code: {said:?}"),
        Clicked::Ended(end) => format!("{:?}: {}", end.status, end.detail),
    }
}

type Starts = fn(&Connection) -> Result<Option<String>, StoreError>;

fn pressed_once(db: &Connection) -> Result<Option<String>, StoreError> {
    let run = started(db)?;
    if let Some(run) = &run {
        apply::submitting(db, run, EARLIER, false)?;
        apply::go_back(db, run, Some(EARLIER))?;
    }
    Ok(run)
}

/// A run of 1 application that fills its form.
fn started(db: &Connection) -> Result<Option<String>, StoreError> {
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
    apply::start(db, &application, "an-operation", "paper", "", true, 1)
}

/// The gate of each click. Nothing here proves what became of the earlier press.
#[tokio::test]
async fn r11_16_the_database_refuses_a_click_on_a_form_that_may_be_out() -> Outcome {
    let sends = r#"await fetch("/refused", { method: "POST", body: "the form" });"#;
    let rig = Rig::after_a_press(nice(sends)).await?;
    let (form, button) = (rig.submit().await?, rig.button().await?);
    let clicked = settle(form, button).await.map(drop);
    let code = clicked.map_err(|error| error.code());
    assert_eq!(code, Err(ErrorCode::AlreadySent));
    assert_eq!(rig.forms(), 0);
    assert_eq!(rig.run().await?.clicks, 0);
    rig.goes_on_after(Some(EARLIER)).await
}

#[tokio::test]
async fn r11_48_an_open_change_sends_the_app_back_to_the_form_in_place_of_its_click() -> Outcome {
    let rig = Rig::on(nice("")).await?;
    let (form, button) = (rig.submit().await?, rig.button().await?);
    let id = rig.run_id.clone();
    let ask = move |db: &_| apply::change(db, &id, ("", "Notice"), "60", 2);
    assert!(rig.ctx.store.write(ask).await?);
    assert_eq!(told(&settle(form, button).await?), "changed");
    assert_eq!(rig.run().await?.clicks, 0);
    rig.goes_on_after(None).await
}

#[tokio::test]
async fn r11_16_a_cancel_before_the_click_leaves_no_press() -> Outcome {
    let rig = Rig::on(nice("")).await?;
    let (form, button) = (rig.submit().await?, rig.button().await?);
    form.run.cancel.cancel();
    let clicked = settle(form, button).await.map(drop);
    let code = clicked.map_err(|error| error.code());
    assert_eq!(code, Err(ErrorCode::Cancelled));
    rig.goes_on_after(None).await
}

#[tokio::test]
async fn r11_16_a_click_that_missed_the_button_leaves_no_press() -> Outcome {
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
    rig.goes_on_after(None).await
}

#[tokio::test]
async fn r11_16_a_hand_back_with_nothing_pressed_keeps_an_earlier_press() -> Outcome {
    let wants_a_code = format!(
        r#"{BOXES} form.querySelector("[type=submit]").disabled = true;
  document.querySelector("[aria-label=Apply]").remove();"#
    );
    let wants_a_code = nice_with("", &wants_a_code);
    for (form, says) in [(nice(""), "open: []"), (wants_a_code, "code: None")] {
        let rig = Rig::after_a_press(form).await?;
        let form = rig.submit().await?;
        let page = rig.sheet.tab.page();
        page.take_control().await?;
        page.hand_back().await?;
        let clicked = settle(form, Press::Hands).await?;
        assert_eq!(told(&clicked), says);
        rig.goes_on_after(Some(EARLIER)).await?;
    }
    Ok(())
}

#[tokio::test]
async fn r11_16_a_refusal_of_the_server_before_its_code_page_takes_the_press_back() -> Outcome {
    let refused = r#"await fetch("/refused", { method: "POST", body: "the form" });"#;
    let rig = Rig::on(nice(&format!("{refused} {BOXES}"))).await?;
    let (form, button) = (rig.submit().await?, rig.button().await?);
    let clicked = settle(form, button).await?;
    assert_eq!(told(&clicked), "code: None");
    rig.goes_on_after(None).await
}

/// The server refused the form, and the page shows an error. Then the candidate takes the page again and presses
/// nothing, and the app tries to click all the same.
#[tokio::test]
async fn r9_5_the_database_refuses_each_click_of_the_app_after_a_press_of_the_candidate() -> Outcome
{
    let sends = r#"await fetch("/refused", { method: "POST", body: "the form" });
  const name = document.getElementById("first_name");
  name.setAttribute("aria-invalid", "true");
  name.insertAdjacentHTML("afterend", '<p role="alert">Enter your first name</p>');"#;
    let rig = Rig::on(nice(sends)).await?;
    let (form, page) = (rig.submit().await?, rig.sheet.tab.page());
    rig.presses_return_in("#first_name").await?;
    page.hand_back().await?;
    let pressed = told(&settle(form, Press::Hands).await?);
    assert!(pressed.starts_with("open: [("), "{pressed}");
    for is_taken_again in [false, true] {
        if is_taken_again {
            let form = rig.submit().await?;
            page.take_control().await?;
            page.hand_back().await?;
            assert_eq!(told(&settle(form, Press::Hands).await?), "open: []");
        }
        let run = rig.run().await?;
        let (pressed_at, status) = (run.submitted_at, run.status);
        assert!(pressed_at > Some(EARLIER), "{run:?}");
        assert_eq!(status, Status::Filling);
        let (form, button) = (rig.submit().await?, rig.button().await?);
        assert!(settle(form, button).await.is_err());
        assert_eq!(rig.run().await?.clicks, run.clicks);
    }
    assert_eq!(rig.forms(), 1);
    rig.ctx.browser.close().await;
    Ok(())
}

/// The page does nothing at the app's press. While the app waits for its answer, the candidate takes the page, presses
/// Return and hands it back. Then the page shows an error.
#[tokio::test]
async fn r9_5_a_press_of_the_candidate_while_the_app_waits_for_its_own_is_theirs() -> Outcome {
    let sends = r#"if (!form.dataset.pressed) { form.dataset.pressed = "once"; return; }
  const name = document.getElementById("last_name");
  name.setAttribute("aria-invalid", "true");
  name.insertAdjacentHTML("afterend", '<p role="alert">Enter your last name</p>');"#;
    let rig = Rig::on(nice(sends)).await?;
    let (form, button) = (rig.submit().await?, rig.button().await?);
    let page = rig.sheet.tab.page();
    let hands = async {
        page.wait_for("[data-pressed]").await?;
        rig.presses_return_in("#first_name").await?;
        Ok(page.hand_back().await?)
    };
    let (clicked, pressed): (_, Outcome) = tokio::join!(settle(form, button), hands);
    pressed?;
    let clicked = told(&clicked?);
    assert!(clicked.starts_with("open: [("), "{clicked}");
    settle(rig.submit().await?, Press::Hands).await?;
    let run = rig.run().await?;
    assert!(run.submitted_at.is_some(), "{run:?}");
    rig.ctx.browser.close().await;
    Ok(())
}

/// Return in a field may send a form. In a long answer it writes a new line, in an open list it takes an option, and
/// on a link it opens the link. In a field of 1 line Chrome clicks the form's submit too, also below the open list,
/// because the recording has no script that takes the option.
#[tokio::test]
async fn r9_5_return_counts_as_a_press_only_where_it_can_send_the_form() -> Outcome {
    for (form, field, heard) in [
        (nice(""), "#first_name", 2),
        (nice(""), "a.footer-logo-link", 0),
        (HAS_LONG_ANSWERS, "textarea[name$='[field5]']", 0),
        (LISTS_PLACES, "#location-input", 1),
    ] {
        let rig = Rig::on(form).await?;
        assert_eq!(rig.heard().await?, 0);
        rig.presses_return_in(field).await?;
        assert_eq!(rig.heard().await?, heard, "{field}");
        rig.ctx.browser.close().await;
    }
    Ok(())
}

/// The events of a script are not the candidate's, and the page's own scripts make some.
#[tokio::test]
async fn r9_5_a_press_that_a_script_makes_is_no_press() -> Outcome {
    let rig = Rig::on(nice("")).await?;
    let presses = r#"(_, form) => {
        form.querySelector("button[type=submit]").click();
        const key = new KeyboardEvent("keydown", { key: "Enter", bubbles: true });
        document.getElementById("first_name").dispatchEvent(key);
        return true;
    }"#;
    assert_eq!(rig.heard().await?, 0);
    let page = rig.sheet.tab.page();
    let form = page.find("#application-form").await?;
    assert!(page.ask::<bool>(&form, presses, Vec::new()).await?);
    assert_eq!(rig.heard().await?, 0);
    rig.ctx.browser.close().await;
    Ok(())
}
