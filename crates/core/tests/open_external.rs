use std::error::Error;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::link::ExternalLink;
use findsyoujobs_store::Store;
use serde_json::{Value, json};
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

const LONGEST_LINK: usize = 8_000;
const WAIT: Duration = Duration::from_secs(30);

#[expect(
    clippy::disallowed_methods,
    reason = "the wait is on the event, and a broken browser call fails the test after `WAIT` instead of hanging it"
)]
fn arrived<T>(events: &mpsc::Receiver<T>) -> Result<T, mpsc::RecvTimeoutError> {
    events.recv_timeout(WAIT)
}

fn with_browser(
    browser: impl Fn(&ExternalLink) -> io::Result<()> + Send + Sync + 'static,
) -> Result<(TempDir, Dispatcher), Box<dyn Error>> {
    let folder = TempDir::new()?;
    let store = Arc::new(Store::open(folder.path())?);
    let mut ctx = Ctx::new(
        PathBuf::from("data-dir-under-test"),
        store,
        Arc::new(Clock::start(0)),
    )?;
    ctx.open_link = Arc::new(browser);
    Ok((folder, Dispatcher::start(ACTIONS, || ctx)?))
}

type StandIn = (TempDir, Dispatcher, mpsc::Receiver<String>);

fn with_browser_stand_in() -> Result<StandIn, Box<dyn Error>> {
    let (opened, opening) = mpsc::channel();
    let (folder, dispatcher) = with_browser(move |link| {
        opened
            .send(link.as_str().to_owned())
            .map_err(io::Error::other)
    })?;
    Ok((folder, dispatcher, opening))
}

async fn open(dispatcher: &Dispatcher, input: Value) -> Result<Value, (Value, String)> {
    dispatcher
        .dispatch("app.open_external", input)
        .await
        .map_err(|error| {
            let error = json!(error);
            (
                error["code"].clone(),
                error["detail"].as_str().unwrap_or_default().to_owned(),
            )
        })
}

async fn assert_refused(links: &[&str], reason: &str) -> Outcome {
    let (_folder, dispatcher, opening) = with_browser_stand_in()?;
    for link in links {
        assert_eq!(
            open(&dispatcher, json!({ "url": link })).await,
            Err((json!("link_refused"), reason.to_owned())),
            "{link:?}"
        );
        assert_eq!(opening.try_recv(), Err(mpsc::TryRecvError::Empty));
    }
    Ok(())
}

async fn assert_opens(link: &str, as_opened: &str) -> Outcome {
    let (_folder, dispatcher, opening) = with_browser_stand_in()?;
    assert_eq!(
        open(&dispatcher, json!({ "url": link })).await,
        Ok(json!({ "url": as_opened }))
    );
    assert_eq!(opening.try_iter().collect::<Vec<_>>(), [as_opened]);
    Ok(())
}

#[tokio::test]
async fn r1_9_an_https_an_http_and_a_mailto_link_open_once_in_the_browser() -> Outcome {
    assert_opens("https://a.b/c", "https://a.b/c").await?;
    assert_opens("http://a.b/c?d=e&f=g#h", "http://a.b/c?d=e&f=g#h").await?;
    assert_opens("mailto:x@y.z", "mailto:x@y.z").await?;
    assert_opens("https://a.b/@company/jobs", "https://a.b/@company/jobs").await
}

#[tokio::test]
async fn r1_9_a_mixed_case_scheme_opens_in_lower_case() -> Outcome {
    assert_opens("HttpS://A.B/C", "https://a.b/C").await?;
    assert_opens("MailTo:X@Y.z", "mailto:X@Y.z").await
}

#[tokio::test]
async fn r1_9_an_internationalized_host_opens_as_punycode_and_its_path_percent_encoded() -> Outcome
{
    assert_opens(
        "https://münchen.de/käse",
        "https://xn--mnchen-3ya.de/k%C3%A4se",
    )
    .await
}

#[tokio::test]
async fn r1_9_a_quote_reaches_the_browser_percent_encoded() -> Outcome {
    assert_opens(r#"https://a.b/"c""#, "https://a.b/%22c%22").await
}

#[tokio::test]
async fn r1_9_every_other_scheme_is_refused() -> Outcome {
    for (link, scheme) in [
        ("javascript:alert(1)", "javascript"),
        ("JavaScript:alert(1)", "javascript"),
        ("javascript:https://a.b/c", "javascript"),
        ("file:///etc/passwd", "file"),
        ("FILE:///etc/passwd", "file"),
        ("data:text/html,<script>alert(1)</script>", "data"),
        ("findsyoujobs://apply", "findsyoujobs"),
        ("tel:+15550100", "tel"),
        ("ftp://a.b/c", "ftp"),
        ("httpx://a.b/c", "httpx"),
        ("view-source:https://a.b/c", "view-source"),
        ("blob:https://a.b/c", "blob"),
    ] {
        assert_refused(
            &[link],
            &format!("the scheme {scheme} is not http, https or mailto"),
        )
        .await?;
    }
    Ok(())
}

#[tokio::test]
async fn r1_9_text_that_is_not_an_absolute_url_is_refused() -> Outcome {
    assert_refused(
        &["", "https", "a.b/c", "//a.b/c", "/etc/passwd"],
        "the link is not a URL: relative URL without a base",
    )
    .await?;
    assert_refused(
        &["https://", "http://?q"],
        "the link is not a URL: empty host",
    )
    .await
}

#[tokio::test]
async fn r1_9_a_link_with_a_space_or_a_control_character_is_refused() -> Outcome {
    assert_refused(
        &[
            " ",
            " https://a.b/c",
            "https://a.b/c ",
            "https://a.b/c d",
            "mailto:x@y.z\nBcc:all@y.z",
            "https://a.b/\r\nc",
            "https://a.b/\tc",
            "java\nscript:alert(1)",
            "https://a.b/\0",
            "https://a.b/\u{7f}",
            "https://a.b/\u{85}",
            "https://a.b/\u{a0}",
            "https://a.b/\u{2028}",
        ],
        "the link holds a space or a control character",
    )
    .await
}

#[tokio::test]
async fn r1_9_a_link_with_a_user_or_a_password_is_refused_and_the_detail_names_neither() -> Outcome
{
    assert_refused(
        &[
            "https://user:secret@a.b/c",
            "https://user@a.b/c",
            "https://:secret@a.b/c",
            "https://bank.example@a.b/c",
        ],
        "the link holds a user name or a password",
    )
    .await
}

#[tokio::test]
async fn r1_9_a_link_over_8_000_characters_is_refused() -> Outcome {
    let start = "https://a.b/";
    let longest = format!("{start}{}", "c".repeat(LONGEST_LINK - start.len()));
    assert_opens(&longest, &longest).await?;
    assert_refused(
        &[&format!("{longest}c")],
        "the link has 8001 characters, over the limit of 8000",
    )
    .await?;
    assert_refused(
        &[&format!("{start}{}", "c".repeat(100_000 - start.len()))],
        "the link has 100000 characters, over the limit of 8000",
    )
    .await
}

#[tokio::test]
async fn r1_9_the_limit_counts_the_link_as_the_browser_gets_it() -> Outcome {
    let start = "https://a.b/";
    assert_refused(
        &[&format!("{start}{}", "é".repeat(2_000))],
        "the link has 12012 characters, over the limit of 8000",
    )
    .await
}

#[tokio::test]
async fn r1_9_a_missing_url_a_url_that_is_not_text_and_an_extra_field_are_invalid_input() -> Outcome
{
    let (_folder, dispatcher, opening) = with_browser_stand_in()?;
    for (input, named) in [
        (json!({}), "missing field `url`"),
        (json!({ "url": 5 }), "invalid type: integer `5`"),
        (json!({ "url": null }), "invalid type: null"),
        (
            json!({ "url": ["https://a.b/c"] }),
            "invalid type: sequence",
        ),
        (
            json!({ "url": "https://a.b/c", "in": "app" }),
            "unknown field `in`",
        ),
    ] {
        let refused = open(&dispatcher, input.clone()).await;
        assert!(
            refused
                .as_ref()
                .is_err_and(|(code, detail)| code == "invalid_input" && detail.contains(named)),
            "{input} answered {refused:?}"
        );
    }
    assert_eq!(opening.try_recv(), Err(mpsc::TryRecvError::Empty));
    Ok(())
}

#[tokio::test]
async fn r1_9_a_browser_that_does_not_open_is_link_not_opened_with_the_reason() -> Outcome {
    let (_folder, dispatcher) = with_browser(|_link| Err(io::ErrorKind::NotFound.into()))?;
    assert_eq!(
        open(&dispatcher, json!({ "url": "https://a.b/c" })).await,
        Err((json!("link_not_opened"), "entity not found".into()))
    );
    Ok(())
}

#[tokio::test]
async fn r1_9_a_link_that_does_not_open_never_shows_in_the_error() -> Outcome {
    let (_folder, dispatcher) = with_browser(|link| {
        Err(io::Error::other(format!(
            "Launcher \"/usr/bin/open\" \"--\" {:?} failed with ExitStatus(1)",
            link.as_str()
        )))
    })?;
    assert_eq!(
        open(
            &dispatcher,
            json!({ "url": "mailto:someone@a.b?body=private" })
        )
        .await,
        Err((
            json!("link_not_opened"),
            "the program that opens links failed".into()
        ))
    );
    Ok(())
}

#[tokio::test]
#[expect(clippy::panic, reason = "the test needs a browser call that panics")]
async fn r1_9_a_panic_while_the_browser_opens_is_link_not_opened() -> Outcome {
    let (_folder, dispatcher) = with_browser(|_link| panic!("the test browser broke"))?;
    assert_eq!(
        open(&dispatcher, json!({ "url": "https://a.b/c" })).await,
        Err((
            json!("link_not_opened"),
            "the call to the browser broke: channel closed".into()
        ))
    );
    Ok(())
}

#[tokio::test]
async fn r1_9_a_browser_that_is_slow_to_start_holds_up_no_other_work() -> Outcome {
    let (other_work_done, waiting) = mpsc::channel();
    let waiting = std::sync::Mutex::new(waiting);
    let (_folder, dispatcher) = with_browser(move |_link| {
        let waiting = waiting
            .lock()
            .map_err(|error| io::Error::other(error.to_string()))?;
        arrived(&waiting).map_err(io::Error::other)
    })?;
    let (opened, told) = tokio::join!(
        open(&dispatcher, json!({ "url": "https://a.b/c" })),
        async { other_work_done.send(()) }
    );
    told?;
    assert_eq!(opened, Ok(json!({ "url": "https://a.b/c" })));
    Ok(())
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn r1_9_the_app_hands_the_link_to_the_browser_the_os_picks() -> Outcome {
    const OPENED: &str = "FINDSYOUJOBS_OPENED_LINK";
    if std::env::var_os(OPENED).is_some() {
        let folder = TempDir::new()?;
        let ctx = Ctx::new(
            folder.path().into(),
            Arc::new(Store::open(folder.path())?),
            Arc::new(Clock::start(0)),
        )?;
        let dispatcher = Dispatcher::start(ACTIONS, || ctx)?;
        let opened = open(&dispatcher, json!({ "url": "https://a.b/c" })).await;
        assert_eq!(opened, Ok(json!({ "url": "https://a.b/c" })));
        return Ok(());
    }
    let folder = TempDir::new()?;
    let opened = folder.path().join("opened");
    let app = std::process::Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "r1_9_the_app_hands_the_link_to_the_browser_the_os_picks",
        ])
        .env(
            "PATH",
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/browser"),
        )
        .env(OPENED, &opened)
        .status()?;
    assert!(app.success());
    assert_eq!(std::fs::read_to_string(opened)?, "https://a.b/c");
    Ok(())
}
