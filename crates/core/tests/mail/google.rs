use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};

use super::web::google::{self, FakeGoogle, refusal};
use super::*;
use findsyoujobs_core::mail::watch;
use findsyoujobs_mail::oauth::App as Registered;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use url::Url;

const DONE: &str =
    "SELECT count(*) FROM operations WHERE kind = 'mail_check' AND state = 'succeeded'";

/// What the UI wants the browser to show, for each end of a sign-in.
pub(super) fn goodbye() -> Value {
    json!({
        "connected": "Connected <here>",
        "failed": "Not connected",
        "reasons": [
            { "code": "mail_denied", "words": "You said no." },
            { "code": "mail_app_refused", "words": "It refused the app." },
            { "code": "mail_unreachable", "words": "It is out of reach." },
            { "code": "mail_needs_approval", "words": "It needs an approval." },
            { "code": "mail_no_inbox", "words": "It has no mailbox." },
            { "code": "cancelled", "words": "You stopped it." },
        ],
        "back": "Close this & go back.",
    })
}

/// Checks that the browser showed these words, in this order, and none of the others.
pub(super) fn assert_shows(page: &str, words: &[&str]) {
    let (_, shown) = page.split_once("<body>").unwrap_or_default();
    let lines = shown.split('<').filter_map(|part| part.split_once('>'));
    let lines: Vec<_> = lines
        .map(|(_, text)| text)
        .filter(|text| !text.is_empty())
        .collect();
    assert_eq!(lines, words, "{page}");
}

/// The pages that the app opens in the candidate's browser.
pub(super) struct Opened(tokio::sync::Mutex<UnboundedReceiver<Url>>);

impl Opened {
    pub(super) async fn next(&self) -> Outcome<Url> {
        let page = self.0.lock().await.recv().await;
        Ok(page.ok_or("the app opened no page")?)
    }
}

/// 1 run of the app with mail on, beside the providers of `mail`. The command that opens a page returns once the
/// other end of `opening` is gone.
pub(super) async fn beside(mail: Postbox, opening: Receiver<()>) -> Outcome<(App, Opened)> {
    let (tell, opened) = unbounded_channel();
    let opener = Mutex::new((tell, opening));
    let app = App::with(|ctx| Ctx {
        mail: Arc::new(mail),
        open_link: Arc::new(move |link| {
            let url = Url::parse(link.as_str()).map_err(std::io::Error::other)?;
            let opener = opener.lock();
            let (tell, opening) = &*opener.map_err(|_| std::io::Error::other("poisoned"))?;
            tell.send(url).map_err(std::io::Error::other)?;
            while opening.recv().is_ok() {}
            Ok(())
        }),
        ..ctx
    })
    .await?;
    app.call("mail.enable", json!({})).await?;
    Ok((app, Opened(opened.into())))
}

/// 1 run of the app, beside a Google that knows it.
pub(super) struct AtGoogle {
    pub(super) app: App,
    pub(super) google: FakeGoogle,
    opened: Opened,
}

impl AtGoogle {
    pub(super) async fn new() -> Outcome<Self> {
        let (_, opening) = channel();
        Self::start(opening, |registered| registered).await
    }

    /// See `beside`.
    async fn opening_until(opening: Receiver<()>) -> Outcome<Self> {
        Self::start(opening, |registered| registered).await
    }

    /// With another registration than the one that Google knows.
    async fn with(change: impl FnOnce(Registered) -> Registered) -> Outcome<Self> {
        let (_, opening) = channel();
        Self::start(opening, change).await
    }

    async fn start(
        opening: Receiver<()>,
        change: impl FnOnce(Registered) -> Registered,
    ) -> Outcome<Self> {
        let google = FakeGoogle::start().await?;
        let registered = change(google.app()?);
        let mail = Postbox::trusting(Trust::only(google.authority())?).at_google(registered);
        let (app, opened) = beside(mail, opening).await?;
        Ok(Self {
            app,
            google,
            opened,
        })
    }

    async fn page(&self) -> Outcome<Url> {
        self.opened.next().await
    }

    async fn asks(&self, address: Option<&str>) -> Result<Value, CoreError> {
        let input = json!({
            "provider": "google", "address": address, "goodbye": goodbye(),
            "reads": { "folder": null },
        });
        self.app.call("mail.sign_in", input).await
    }

    /// Signs in as a candidate who says yes, and returns the state of mail and what their browser
    /// showed.
    pub(super) async fn signs_in(&self) -> Outcome<(Value, String)> {
        let yes = async {
            let page = self.page().await?;
            visit(&self.google.says_yes(&page)?).await
        };
        let (status, shown) = tokio::join!(self.asks(None), yes);
        Ok((status?, shown?))
    }

    async fn stage(&self, id: &str) -> Outcome<String> {
        self.app.stage(id).await
    }
}

/// Opens an address of this computer, as a browser does, and returns the whole answer.
pub(super) async fn visit(url: &Url) -> Outcome<String> {
    let port = url.port().ok_or("the address has no port")?;
    let computer = url.host_str().unwrap_or_default();
    assert!(["127.0.0.1", "localhost"].contains(&computer), "{url}");
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await?;
    let path = &url[url::Position::BeforePath..];
    let head = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nAccept: text/html\r\n\r\n");
    stream.write_all(head.as_bytes()).await?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await?;
    Ok(answer)
}

#[tokio::test]
async fn r10_4_a_yes_at_google_connects_the_mailbox_and_the_app_reads_it() -> Outcome {
    let at = AtGoogle::new().await?;
    let id = at.app.queued(TIDELINE).await?;
    at.google
        .deliver(&["INBOX"], DEC_1 + DAY, &fixture("greenhouse-receipt")?);
    let (status, shown) = at.signs_in().await?;
    assert!(shown.starts_with("HTTP/1.1 200"), "{shown}");
    assert_shows(
        &shown,
        &["Connected &lt;here&gt;", "Close this &amp; go back."],
    );
    assert_eq!(
        status["mailbox"],
        json!({
            "provider": "google", "address": google::ADDRESS, "host": null, "port": null,
            "reads": { "folder": null, "label": null }, "read_at": null, "error_code": null,
        })
    );
    let token = at.app.ctx.secrets.get("mail/google".to_owned()).await?;
    assert_eq!(token.ok_or("no token")?.expose(), "refresh-0");
    tokio::spawn(watch(at.app.ctx.clone()));
    at.app.until(DONE, 1).await?;
    assert_eq!(at.stage(&id).await?, "applied");
    at.google
        .deliver(&["INBOX"], DEC_1 + 5 * DAY, &fixture("rejection")?);
    at.app.seam.run(Duration::from_mins(10));
    at.app.until(DONE, 2).await?;
    assert_eq!(at.stage(&id).await?, "rejected");
    let kept = at.app.rows().await?.join("\n");
    assert!(!kept.contains("access-") && !kept.contains("refresh-"));
    Ok(())
}

#[tokio::test]
async fn r10_4_only_the_answer_to_this_sign_in_ends_its_wait() -> Outcome {
    let at = AtGoogle::new().await?;
    let answers = async {
        let page = at.page().await?;
        let yes = at.google.says_yes(&page)?;
        let port = yes.port().ok_or("no port")?;
        let _silent = TcpStream::connect(("127.0.0.1", port)).await?;
        for path in ["favicon.ico", "?code=4/other&state=other", "?code=4/other"] {
            let shown = visit(&Url::parse(&format!("http://127.0.0.1:{port}/{path}"))?).await?;
            assert!(shown.starts_with("HTTP/1.1 404"), "{path}: {shown}");
        }
        visit(&yes).await
    };
    let (status, shown) = tokio::join!(at.asks(Some("asha@gmail.com")), answers);
    assert_eq!(status?["mailbox"]["address"], google::ADDRESS);
    assert!(shown?.starts_with("HTTP/1.1 200"));
    Ok(())
}

#[tokio::test]
async fn r10_4_the_page_offers_the_address_that_the_candidate_typed() -> Outcome {
    let at = AtGoogle::new().await?;
    let look = async {
        let page = at.page().await?;
        let hint = page.query_pairs().find(|(name, _)| name == "login_hint");
        assert_eq!(
            hint.map(|(_, value)| value.into_owned()).as_deref(),
            Some("asha@gmail.com")
        );
        visit(&at.google.says_no(&page)?).await
    };
    let (denied, shown) = tokio::join!(at.asks(Some("asha@gmail.com")), look);
    assert_eq!(code(denied), Some(ErrorCode::MailDenied));
    assert_shows(
        &shown?,
        &["Not connected", "You said no.", "Close this &amp; go back."],
    );
    let status = at.app.call("mail.status", json!({})).await?;
    assert_eq!(status["mailbox"], Value::Null);
    Ok(())
}

#[tokio::test]
async fn r10_4_a_yes_without_the_right_to_read_mail_connects_nothing() -> Outcome {
    let at = AtGoogle::new().await?;
    at.google.grants("openid");
    let yes = async { visit(&at.google.says_yes(&at.page().await?)?).await };
    let (denied, _) = tokio::join!(at.asks(None), yes);
    assert_eq!(code(denied), Some(ErrorCode::MailDenied));
    assert!(
        at.app
            .ctx
            .secrets
            .get("mail/google".to_owned())
            .await?
            .is_none()
    );
    Ok(())
}

#[tokio::test]
async fn r10_4_a_google_that_refuses_the_app_says_why_in_its_own_words() -> Outcome {
    for (secret, words) in [
        ("", "invalid_request: client_secret is missing."),
        (
            "another",
            "invalid_client: The provided client secret is invalid.",
        ),
    ] {
        let secret = Some(secret.to_owned());
        let at = AtGoogle::with(|app| Registered { secret, ..app }).await?;
        let yes = async { visit(&at.google.says_yes(&at.page().await?)?).await };
        let (refused, shown) = tokio::join!(at.asks(None), yes);
        assert_shows(
            &shown?,
            &[
                "Not connected",
                "It refused the app.",
                words,
                "Close this &amp; go back.",
            ],
        );
        let refused = refused.err().ok_or("it signed in")?;
        assert_eq!(refused.code().to_string(), "mail_app_refused");
        assert_eq!(refused.detail(), words);
    }
    Ok(())
}

#[tokio::test]
async fn r10_4_the_browser_hears_that_the_mailbox_is_connected_once_the_app_kept_it() -> Outcome {
    let at = AtGoogle::new().await?;
    let look = async {
        let page = at.page().await?;
        visit(&at.google.says_yes(&page)?).await?;
        Outcome::Ok(at.app.count("SELECT count(*) FROM mail_account").await?)
    };
    let (_, kept) = tokio::join!(at.asks(None), look);
    assert_eq!(kept?, 1);
    Ok(())
}

#[tokio::test]
async fn r10_4_a_page_of_google_that_refuses_the_app_says_why() -> Outcome {
    let at = AtGoogle::new().await?;
    let refuse = async {
        let mut back = at.google.says_no(&at.page().await?)?;
        let state = back.query_pairs().find(|(name, _)| name == "state");
        let state = state.ok_or("no state")?.1.into_owned();
        back.query_pairs_mut().clear().extend_pairs([
            ("error", "org_internal"),
            ("error_description", "Only for <this> organization."),
            ("state", &state),
        ]);
        visit(&back).await
    };
    let (refused, shown) = tokio::join!(at.asks(None), refuse);
    let refused = refused.err().ok_or("it signed in")?;
    assert_eq!(refused.code(), ErrorCode::MailAppRefused);
    assert!(shown?.contains("org_internal: Only for &lt;this&gt; organization."));
    Ok(())
}

#[tokio::test]
async fn r10_4_a_cancel_or_a_silent_google_after_the_yes_shows_in_the_browser() -> Outcome {
    let silent = TcpListener::bind("127.0.0.1:0").await?;
    let tokens: Url = format!("https://{}/token", silent.local_addr()?).parse()?;
    let at = AtGoogle::with(|app| Registered { tokens, ..app }).await?;
    for (is_cancelled, code_shown, words) in [
        (true, ErrorCode::Cancelled, "You stopped it."),
        (false, ErrorCode::MailUnreachable, "It is out of reach."),
    ] {
        let yes = async { visit(&at.google.says_yes(&at.page().await?)?).await };
        let end = async {
            let (question, _) = silent.accept().await?;
            if is_cancelled {
                at.app.call("mail.cancel_sign_in", json!({})).await?;
            } else {
                at.app.seam.run(Duration::from_mins(1));
            }
            Outcome::Ok(question)
        };
        let (ended, shown, question) = tokio::join!(at.asks(None), yes, end);
        question?;
        assert_eq!(code(ended), Some(code_shown));
        assert_shows(
            &shown?,
            &["Not connected", words, "Close this &amp; go back."],
        );
    }
    Ok(())
}

#[tokio::test]
async fn r10_4_a_cancel_a_second_sign_in_and_10_minutes_each_end_the_wait() -> Outcome {
    let at = AtGoogle::new().await?;
    let cancel = async {
        at.page().await?;
        Ok::<_, Box<dyn Error>>(at.app.call("mail.cancel_sign_in", json!({})).await?)
    };
    let (cancelled, status) = tokio::join!(at.asks(None), cancel);
    assert_eq!(code(cancelled), Some(ErrorCode::Cancelled));
    assert_eq!(status?["mailbox"], Value::Null);

    let second = async {
        at.page().await?;
        at.signs_in().await
    };
    let (first, second) = tokio::join!(at.asks(None), second);
    assert_eq!(code(first), Some(ErrorCode::Cancelled));
    assert_eq!(second?.0["mailbox"]["address"], google::ADDRESS);

    let late = async {
        at.page().await?;
        at.app.seam.run(Duration::from_mins(10));
        Ok::<_, Box<dyn Error>>(())
    };
    let (timed_out, late) = tokio::join!(at.asks(None), late);
    late?;
    assert_eq!(code(timed_out), Some(ErrorCode::Timeout));
    Ok(())
}

#[tokio::test]
async fn r10_3_mail_that_is_turned_off_ends_a_sign_in_that_waits() -> Outcome {
    let at = AtGoogle::new().await?;
    let off = async {
        at.page().await?;
        Ok::<_, Box<dyn Error>>(at.app.call("mail.disable", json!({})).await?)
    };
    let limit = Deadline::lasting(Duration::from_secs(30));
    let both = async { tokio::join!(at.asks(None), off) };
    let (ended, off) = Clock::start(0).within(limit, both).await?;
    assert_eq!(code(ended), Some(ErrorCode::Cancelled));
    assert_eq!(off?["is_on"], false);
    Ok(())
}

#[tokio::test]
async fn r10_4_a_cancel_and_10_minutes_end_the_wait_while_the_page_still_opens() -> Outcome {
    for (end, moved) in [(ErrorCode::Timeout, 10), (ErrorCode::Cancelled, 0)] {
        let (opened, opening) = channel();
        let at = AtGoogle::opening_until(opening).await?;
        let ends = async {
            at.page().await?;
            if end == ErrorCode::Cancelled {
                at.app.call("mail.cancel_sign_in", json!({})).await?;
            }
            at.app.seam.run(Duration::from_mins(moved));
            Outcome::Ok(())
        };
        let limit = Deadline::lasting(Duration::from_secs(30));
        let both = async { tokio::join!(at.asks(None), ends) };
        let (ended, done) = Clock::start(0).within(limit, both).await?;
        done?;
        assert_eq!(code(ended), Some(end));
        drop(opened);
    }
    Ok(())
}

#[tokio::test]
async fn r10_3_no_page_opens_with_mail_off_and_none_for_a_provider_the_app_is_not_registered_at()
-> Outcome {
    let at = AtGoogle::new().await?;
    let input = json!({ "provider": "microsoft", "goodbye": goodbye() });
    let refused = at.app.call("mail.sign_in", input).await;
    assert_eq!(code(refused), Some(ErrorCode::MailUnregistered));
    at.app.call("mail.disable", json!({})).await?;
    assert_eq!(code(at.asks(None).await), Some(ErrorCode::MailOff));
    assert!(at.opened.0.lock().await.try_recv().is_err());
    Ok(())
}

#[tokio::test]
async fn r10_15_a_sign_in_that_google_ended_stops_the_checks_until_the_next_one() -> Outcome {
    let at = AtGoogle::new().await?;
    at.signs_in().await?;
    at.google.sign_out();
    tokio::spawn(watch(at.app.ctx.clone()));
    let failed = "SELECT count(*) FROM operations WHERE state = 'failed'";
    at.app.until(failed, 1).await?;
    for _ in 0..3 {
        at.app.seam.run(Duration::from_mins(10));
    }
    let status = at.app.settled().await?;
    assert_eq!(status["mailbox"]["error_code"], "mail_refused");
    assert_eq!(at.app.count(failed).await?, 1);
    at.signs_in().await?;
    at.app.until(DONE, 1).await?;
    let status = at.app.settled().await?;
    assert_eq!(status["mailbox"]["error_code"], Value::Null);
    Ok(())
}

#[tokio::test]
async fn r10_3_a_sign_out_forgets_the_token_and_the_mail_and_tells_google() -> Outcome {
    let at = AtGoogle::new().await?;
    at.app.queued(TIDELINE).await?;
    at.google
        .deliver(&["INBOX"], DEC_1 + DAY, &fixture("greenhouse-receipt")?);
    at.signs_in().await?;
    at.app.check().await?;
    let status = at.app.call("mail.disconnect", json!({})).await?;
    assert_eq!(status["mailbox"], Value::Null);
    assert!(
        at.app
            .ctx
            .secrets
            .get("mail/google".to_owned())
            .await?
            .is_none()
    );
    assert_eq!(at.app.count("SELECT count(*) FROM mails").await?, 0);
    assert_eq!(at.google.revoked().await, "refresh-0");
    Ok(())
}

#[tokio::test]
async fn r10_5_the_app_rests_between_2_parts_of_a_full_mailbox() -> Outcome {
    let at = AtGoogle::new().await?;
    let id = at.app.queued(TIDELINE).await?;
    for minute in 0..100 {
        let raw = written("lunch", "Friend <f@home.example>", "Lunch?", "At 1?");
        at.google.deliver(&["INBOX"], DEC_1 + minute * 60_000, &raw);
    }
    at.google
        .deliver(&["INBOX"], DEC_1 + DAY, &fixture("greenhouse-receipt")?);
    at.signs_in().await?;
    at.google.allows(100);
    let mut waits = at.app.seam.waits();
    at.app.call("mail.check_now", json!({})).await?;
    let minutes_pass = async {
        while waits.changed().await.is_ok() {
            if at.app.count("SELECT count(*) FROM mail_folders").await? == 1 {
                at.google.allows(100);
                at.app.seam.run(Duration::from_secs(30));
            }
        }
        Outcome::Ok(())
    };
    tokio::select! {
        done = at.app.until(DONE, 1) => done?,
        stuck = minutes_pass => stuck?,
    }
    assert_eq!(at.stage(&id).await?, "applied");
    Ok(())
}

#[tokio::test]
async fn r10_4b_the_app_reads_only_the_label_that_the_candidate_picked() -> Outcome {
    let at = AtGoogle::new().await?;
    let id = at.app.queued(TIDELINE).await?;
    at.google.add_label("Label_7", "Jobs R&D-team");
    at.google
        .deliver(&["INBOX"], DEC_1 + 5 * DAY, &fixture("rejection")?);
    at.google.deliver(
        &["INBOX", "Label_7"],
        DEC_1 + DAY,
        &fixture("greenhouse-receipt")?,
    );
    at.signs_in().await?;
    let folders = at.app.call("mail.folders", json!({})).await?;
    let label = json!({ "name": "Jobs R&D-team", "label": "Jobs R&D-team" });
    assert!(
        folders["folders"]
            .as_array()
            .ok_or("no list")?
            .contains(&label)
    );
    let reads = json!({ "reads": { "folder": "Jobs R&D-team" } });
    let status = at.app.call("mail.settings.set", reads).await?;
    assert_eq!(status["mailbox"]["reads"]["label"], "Jobs R&D-team");
    at.app.check().await?;
    assert_eq!(at.stage(&id).await?, "applied");
    Ok(())
}

#[tokio::test]
async fn a_google_that_takes_no_question_now_says_nothing_about_the_sign_in() -> Outcome {
    let at = AtGoogle::new().await?;
    at.signs_in().await?;
    at.google
        .break_with(Some((403, refusal(403, "userRateLimitExceeded"))));
    let status = at.app.check().await?;
    assert_eq!(status["mailbox"]["error_code"], "mail_unreachable");
    Ok(())
}
