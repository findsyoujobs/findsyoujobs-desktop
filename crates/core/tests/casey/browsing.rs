use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::apply::page::OpenPage;
use findsyoujobs_core::browser::{Host, installed_at};
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Caller, Ctx, Turn, call};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_store::chats::Level;
use findsyoujobs_store::{Connection, Store};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::processes::chrome_is_gone;
use super::site::Site;
use super::turn::told;
use super::{App, Outcome, calls, says, shown};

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
        let folder = TempDir::new()?;
        let store = Arc::new(Store::open(folder.path())?);
        let turn = Turn {
            operation_id: "a-turn".to_owned(),
            level: Level::Autopilot,
            page: OpenPage::default(),
        };
        let clock = Arc::new(Clock::seam(0, 0).0);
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
async fn r13_19_a_click_on_an_open_page_is_refused_and_leaves_the_page_as_it_is() -> Outcome {
    let page = Turned::at("opens.html").await?;
    for (kind, label) in [
        ("link", "Apply on our site"),
        ("button", "Apply"),
        ("button", "Stay"),
    ] {
        let id = page.id(kind, label).await?;
        let (code, _) = page.refused("browser.click", json!({ "id": id })).await?;
        assert_eq!(code, ErrorCode::NoClick, "{label}");
    }
    let read = page.call("browser.read_text", json!({})).await?;
    assert_eq!(read["title"], "opens");
    page.end().await
}

#[tokio::test]
async fn r13_28_a_choice_on_an_open_page_is_refused_and_leaves_the_page_as_it_is() -> Outcome {
    let page = Turned::at("fields.html").await?;
    let before = page.call("browser.observe", json!({})).await?;
    let elements = before["elements"].as_array().ok_or("no elements")?;
    let choices = elements.iter().filter(|one| one["kind"] == "choice");
    let mut tried = 0;
    for one in choices {
        let option = one["options"][0].as_str().unwrap_or("on");
        let input = json!({ "id": one["id"], "option": option });
        let (code, _) = page.refused("browser.choose", input).await?;
        assert_eq!(code, ErrorCode::NoChoose, "{one}");
        tried += 1;
    }
    assert!(tried > 1, "{before}");
    let held = |seen: &Value| {
        let elements = seen["elements"].as_array().into_iter().flatten();
        let held = elements.map(|one| [&one["label"], &one["value"]].map(Value::clone));
        held.collect::<Vec<_>>()
    };
    let after = page.call("browser.observe", json!({})).await?;
    assert_eq!(held(&after), held(&before));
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
        ("browser.type", json!({ "id": later, "text": "a" })),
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
async fn r13_29_a_text_with_a_line_break_is_refused_in_every_field() -> Outcome {
    let page = Turned::at("fields.html").await?;
    let look = page.look().await?;
    let editable = look.iter().find(|one| one[3] == "old text");
    let editable = editable.ok_or("no editable text")?[0].clone();
    let input = json!({ "id": editable, "text": "Hi\nthere" });
    let (code, _) = page.refused("browser.type", input).await?;
    assert_eq!(code, ErrorCode::NoLineBreak);
    page.end().await?;

    let page = Turned::at("leaves.html").await?;
    let id = page.id("text", "Message").await?;
    for text in [
        "\n",
        "a\nb",
        "a\n",
        "a\r\nb",
        "a\rb",
        "a\u{b}b",
        "a\u{c}b",
        "a\u{85}b",
        "a\u{2028}b",
        "a\u{2029}b",
    ] {
        let input = json!({ "id": id, "text": text });
        let (code, why) = page.refused("browser.type", input).await?;
        assert_eq!(code, ErrorCode::NoLineBreak, "{text:?}");
        assert!(why.contains("may send"), "{why}");
    }
    page.call("browser.type", json!({ "id": id, "text": "a b" }))
        .await?;
    assert_eq!(page.value("text", "Message").await?, "a b");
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
