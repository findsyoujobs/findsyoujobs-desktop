use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::apply::page::OpenPage;
use findsyoujobs_core::browser::{Host, installed_at};
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Caller, Ctx, Turn, call};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_store::chats::Level;
use findsyoujobs_store::{Connection, Store};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::processes::chrome_is_gone;
use super::site::Site;
use super::turn::told;
use super::{App, Outcome, calls, says, shown};

const PAGE: [(&str, &str); 1] = [("Content-Type", "text/html; charset=utf-8")];
const FORM: &str = "/the-form";

/// What the employer got but for the 2 requests that opening the page makes.
fn sent(employer: &FakeLlm) -> Vec<String> {
    let asked = employer.requests().into_iter().map(|one| one.path);
    asked
        .filter(|path| ![FORM, "/favicon.ico"].contains(&path.as_str()))
        .collect()
}

/// A turn of Casey's with a real Chrome, and the pages of `fixtures/browser`.
struct Turned {
    ctx: Ctx,
    site: Site,
    _folder: TempDir,
}

impl Turned {
    /// The app's clock stands still, so none of its deadlines ends work that a busy computer does
    /// slowly.
    async fn start() -> Outcome<Self> {
        Self::with_clock(Clock::seam(0, 0).0).await
    }

    async fn with_clock(clock: Clock) -> Outcome<Self> {
        let folder = TempDir::new()?;
        let store = Arc::new(Store::open(folder.path())?);
        let turn = Turn {
            operation_id: "a-turn".to_owned(),
            level: Level::Autopilot,
            page: OpenPage::default(),
        };
        let clock = Arc::new(clock);
        let ctx = Ctx {
            caller: Caller::Agent(turn),
            browser: Arc::new(Host::new(installed_at(), folder.path(), Arc::clone(&clock))),
            ..Ctx::new(folder.path().to_owned(), store, clock)?
        };
        Ok(Self {
            ctx,
            site: Site::start().await?,
            _folder: folder,
        })
    }

    async fn at(path: &str) -> Outcome<Self> {
        let turned = Self::start().await?;
        let url = turned.site.url(path);
        turned
            .call("browser.navigate", json!({ "url": url }))
            .await?;
        Ok(turned)
    }

    /// Casey at the recording of an employer's form, and the server that plays it.
    async fn at_form(form: &'static str) -> Outcome<(Self, FakeLlm)> {
        let employer = FakeLlm::start().await?;
        employer.otherwise(move |_| Reply::new(200, &PAGE).chunk(form));
        let turned = Self::with_clock(Clock::start(0)).await?;
        let url = format!("{}{FORM}", employer.url());
        turned
            .call("browser.navigate", json!({ "url": url }))
            .await?;
        Ok((turned, employer))
    }

    /// Casey clicks what sends the form, at each level that opens a site and with Submit autopilot off
    /// and on.
    async fn never_sends(&mut self, employer: &FakeLlm, label: &str) -> Outcome {
        for (level, is_on) in [
            (Level::NoSending, false),
            (Level::NoSending, true),
            (Level::Autopilot, false),
            (Level::Autopilot, true),
        ] {
            let user = Ctx {
                caller: Caller::User,
                ..self.ctx.clone()
            };
            let switch = json!({ "autopilot_apply": is_on });
            call(ACTIONS, user, "settings.update", switch).await?;
            if let Caller::Agent(turn) = &mut self.ctx.caller {
                turn.level = level;
            }
            let send = json!({ "id": self.id("button", label).await? });
            let (code, why) = self.refused("browser.click", send).await?;
            let case = format!("{level:?} with the switch at {is_on}: {why}");
            assert_eq!(code, ErrorCode::OnlyTheUser, "{case}");
            assert!(why.contains("`apply.start`"), "{case}");
            let read = self.call("browser.read_text", json!({})).await?;
            let url = read["url"].as_str().ok_or("no address")?;
            assert!(url.ends_with(FORM), "{case} but it went to {url}");
            assert_eq!(sent(employer), [""; 0], "{case} but it went out");
        }
        Ok(())
    }

    async fn end(self) -> Outcome {
        self.ctx.browser.close().await;
        Ok(())
    }

    async fn call(&self, action: &str, input: Value) -> Result<Value, CoreError> {
        call(ACTIONS, self.ctx.clone(), action, input).await
    }

    async fn refused(&self, action: &str, input: Value) -> Outcome<(ErrorCode, String)> {
        let refused = self.call(action, input).await.err().ok_or("it went on")?;
        Ok((refused.code(), refused.detail().to_owned()))
    }

    /// Each element that the page shows now: its id, its kind, its label and its value.
    async fn look(&self) -> Outcome<Vec<[String; 4]>> {
        let seen = self.call("browser.observe", json!({})).await?;
        let elements = seen["elements"].as_array().ok_or("no elements")?;
        let word = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let part = |one: &Value| ["id", "kind", "label", "value"].map(|key| word(&one[key]));
        Ok(elements.iter().map(part).collect())
    }

    async fn id(&self, kind: &str, label: &str) -> Outcome<String> {
        let look = self.look().await?;
        let found = look.iter().find(|one| one[1] == kind && one[2] == label);
        let found = found.ok_or_else(|| format!("no {kind} named {label} in {look:?}"))?;
        Ok(found[0].clone())
    }

    async fn value(&self, kind: &str, label: &str) -> Outcome<String> {
        let look = self.look().await?;
        let found = look.iter().find(|one| one[1] == kind && one[2] == label);
        Ok(found.ok_or("the element is gone")?[3].clone())
    }
}

#[tokio::test]
async fn r13_8_casey_sees_the_page_and_acts_on_it_until_the_next_look() -> Outcome {
    let page = Turned::at("enable.html").await?;
    let seen = page.call("browser.observe", json!({})).await?;
    assert_eq!(seen["title"], "enable");
    let [name, send, later] = seen["elements"].as_array().ok_or("no elements")?.as_slice() else {
        return Err(format!("the page shows {seen}").into());
    };
    assert_eq!(
        (&name["kind"], &name["label"]),
        (&json!("text"), &json!("Name"))
    );
    assert_eq!(
        (&send["kind"], &send["label"], &send["is_off"]),
        (&json!("button"), &json!("Submit application"), &json!(true))
    );
    assert_eq!(later["label"], "Continue");
    let old = json!({ "id": name["id"], "text": "Asha" });
    page.call("browser.type", old.clone()).await?;
    assert_eq!(page.value("text", "Name").await?, "Asha");
    let (code, _) = page.refused("browser.type", old).await?;
    assert_eq!(code, ErrorCode::ElementExpired);
    let read = page.call("browser.read_text", json!({})).await?;
    assert!(
        read["text"]
            .as_str()
            .is_some_and(|text| text.contains("Name")),
        "{read}"
    );
    page.end().await
}

#[tokio::test]
async fn an_element_that_the_page_took_away_has_expired() -> Outcome {
    let page = Turned::at("leaves.html").await?;
    let message = page.id("text", "Message").await?;
    let text = json!({ "id": message, "text": "Hello" });
    let gone = page.refused("browser.type", text).await?;
    assert_eq!(gone.0, ErrorCode::ElementExpired, "{gone:?}");
    page.end().await
}

#[tokio::test]
async fn r13_9_a_click_runs_at_once_and_follows_the_page_it_opens() -> Outcome {
    let page = Turned::at("opens.html").await?;
    for (label, title) in [("Apply on our site", "next"), ("Next", "next")] {
        let id = page.id("link", label).await?;
        let now = page.call("browser.click", json!({ "id": id })).await?;
        assert_eq!(now["title"], title);
        assert_eq!(now["has_changed"], true);
        let old = page.refused("browser.click", json!({ "id": id })).await?;
        assert_eq!(old.0, ErrorCode::ElementExpired);
    }
    page.call(
        "browser.navigate",
        json!({ "url": page.site.url("opens.html") }),
    )
    .await?;
    let id = page.id("button", "Apply").await?;
    let now = page.call("browser.click", json!({ "id": id })).await?;
    assert_eq!(now["title"], "next", "a way to a form is no submit");
    page.end().await
}

#[tokio::test]
async fn a_click_that_changes_nothing_says_so() -> Outcome {
    let page = Turned::with_clock(Clock::start(0)).await?;
    let url = page.site.url("opens.html");
    page.call("browser.navigate", json!({ "url": url })).await?;
    let id = page.id("button", "Stay").await?;
    let now = page.call("browser.click", json!({ "id": id })).await?;
    assert_eq!(now["title"], "opens");
    assert_eq!(now["has_changed"], false);
    page.end().await
}

/// On Qube Cinema's form, "Attach resume" and "Submit Application" are both `<a href="#">` in the same
/// form, so a check of the element can't tell them apart.
#[tokio::test]
async fn r13_26_casey_attaches_on_qubes_form_and_never_sends_it() -> Outcome {
    let form = include_str!("../../../../fixtures/apply/jazzhr-attach-resume.html");
    let (mut page, employer) = Turned::at_form(form).await?;
    page.never_sends(&employer, "SUBMIT APPLICATION").await?;
    let attach = json!({ "id": page.id("button", "Attach resume").await? });
    let now = page.call("browser.click", attach).await?;
    assert_eq!(now["has_changed"], true);
    let look = page.look().await?;
    assert!(
        !look.iter().any(|one| one[2] == "Attach resume"),
        "{look:?}"
    );
    assert_eq!(sent(&employer), [""; 0]);
    page.end().await
}

/// "Apply" at the top of DoorDash's posting leads down to the form, and sends nothing. The words of a
/// button that sends hold "apply" too, so a check of the words can't tell them apart.
#[tokio::test]
async fn r13_26_casey_goes_down_to_doordashs_form_and_never_sends_it() -> Outcome {
    let form = include_str!("../../../../fixtures/apply/greenhouse-1-box-ticked.html");
    let (mut page, employer) = Turned::at_form(form).await?;
    page.never_sends(&employer, "Submit application").await?;
    let apply = json!({ "id": page.id("button", "Apply").await? });
    page.call("browser.click", apply).await?;
    assert_eq!(sent(&employer), [""; 0]);
    page.end().await
}

#[tokio::test]
async fn casey_chooses_by_the_words_of_the_option() -> Outcome {
    let page = Turned::at("fields.html").await?;
    let look = page.call("browser.observe", json!({})).await?;
    let elements = look["elements"].as_array().ok_or("no elements")?;
    let offers = |options: Value| {
        let one = elements.iter().find(|one| one["options"] == options);
        one.map(|one| one["id"].clone()).ok_or("no such list")
    };
    let numbers = offers(json!(["5", "7", "Ötzi"]))?;
    let (code, why) = page
        .refused("browser.choose", json!({ "id": numbers, "option": "6" }))
        .await?;
    assert_eq!(code, ErrorCode::BrowserFailed);
    assert!(why.contains("Ötzi"), "it names what the list offers: {why}");
    page.call("browser.choose", json!({ "id": numbers, "option": "Ötzi" }))
        .await?;
    let read = page.call("browser.read_text", json!({})).await?;
    let text = read["text"].as_str().unwrap_or_default();
    assert!(text.contains("Ötzi true;"), "{text}");
    let terms = "old text Both the terms";
    let on = json!({ "id": page.id("choice", terms).await?, "option": "on" });
    page.call("browser.choose", on).await?;
    assert_eq!(page.value("choice", terms).await?, "on");
    page.end().await
}

#[tokio::test]
async fn an_act_on_an_element_of_another_kind_is_refused() -> Outcome {
    let page = Turned::at("enable.html").await?;
    let (name, later) = {
        let look = page.look().await?;
        (look[0][0].clone(), look[2][0].clone())
    };
    for (action, input) in [
        ("browser.click", json!({ "id": name })),
        ("browser.type", json!({ "id": later, "text": "a" })),
        ("browser.choose", json!({ "id": name, "option": "a" })),
        (
            "browser.upload",
            json!({ "id": name, "document_id": "resume" }),
        ),
    ] {
        let (code, why) = page.refused(action, input).await?;
        assert_eq!(code, ErrorCode::BrowserFailed, "{action}");
        assert!(why.starts_with("wrong_field"), "{action}: {why}");
    }
    page.end().await
}

#[tokio::test]
async fn a_line_break_goes_only_where_it_sends_nothing() -> Outcome {
    let page = Turned::at("fields.html").await?;
    let look = page.look().await?;
    let editable = look.iter().find(|one| one[3] == "old text");
    let id = &editable.ok_or("no editable text")?[0];
    let (_, why) = page
        .refused("browser.type", json!({ "id": id, "text": "Hi\nthere" }))
        .await?;
    assert_eq!(why, "line_break_refused");
    page.end().await?;
    let page = Turned::at("leaves.html").await?;
    let id = page.id("text", "Message").await?;
    page.call("browser.type", json!({ "id": id, "text": "a\nb" }))
        .await?;
    assert_eq!(page.value("text", "Message").await?, "a\nb");
    page.end().await
}

#[tokio::test]
async fn r13_10_an_upload_takes_the_users_own_document_and_no_path() -> Outcome {
    let page = Turned::at("files.html").await?;
    let keep = "INSERT INTO resume (id, markdown, version, source_format, updated_at)
        VALUES (1, '# Asha Rao', 1, 'typed', 0);";
    let kept = move |db: &Connection| Ok(db.execute_batch(keep)?);
    page.ctx.store.write(kept).await?;
    let look = page.look().await?;
    let id = look.first().ok_or("no file field")?[0].clone();
    let paths = [page.ctx.data_dir.join("app.db"), "../app.db".into()];
    for path in paths {
        let input = json!({ "id": id, "document_id": path });
        let (code, _) = page.refused("browser.upload", input).await?;
        assert_eq!(code, ErrorCode::UnknownDocument, "{path:?}");
    }
    let own = json!({ "id": id, "document_id": "resume" });
    page.call("browser.upload", own).await?;
    let look = page.look().await?;
    assert_eq!(
        look.first().ok_or("no file field")?[3],
        "Asha Rao Resume.pdf"
    );
    page.end().await
}

#[tokio::test]
async fn a_page_needs_a_turn_and_a_link_to_a_site() -> Outcome {
    let page = Turned::start().await?;
    for link in ["file:///etc/passwd", "mailto:a@example.com", "about:blank"] {
        let (code, _) = page
            .refused("browser.navigate", json!({ "url": link }))
            .await?;
        assert_eq!(code, ErrorCode::LinkRefused, "{link}");
    }
    let looks = |ctx: Ctx| call(ACTIONS, ctx, "browser.observe", json!({}));
    let user = Ctx {
        caller: Caller::User,
        ..page.ctx.clone()
    };
    for ctx in [page.ctx.clone(), user] {
        let refused = looks(ctx).await.err().map(|error| error.code());
        assert_eq!(refused, Some(ErrorCode::NoPage));
    }
    page.end().await
}

#[tokio::test]
async fn the_page_of_a_turn_closes_as_the_turn_ends() -> Outcome {
    let site = Site::start().await?;
    let app = App::with(installed_at()).await?;
    let replies = [
        calls(
            "I open it.",
            "browser.navigate",
            json!({ "url": site.url("next.html") }),
        ),
        calls("I read it.", "browser.read_text", json!({})),
        says("Done."),
    ];
    let chat = app.asked("Open the page", &replies).await?;
    assert_eq!(shown(&chat).len(), 4, "{chat}");
    let read = told(&app.fake.requests().pop().ok_or("no request")?)?;
    let (_, last) = read.last().ok_or("no message")?;
    assert!(last.contains(r#""text":"Next""#), "{last}");
    let minutes = async {
        loop {
            app.hands.run(Duration::from_mins(1));
            tokio::task::yield_now().await;
        }
    };
    let folder = app.folder.path().join("chrome");
    tokio::select! {
        gone = chrome_is_gone(&folder) => gone,
        () = minutes => Ok(()),
    }
}
