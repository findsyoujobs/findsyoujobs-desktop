//! Stands in for Google or Microsoft, and for the user's browser, while an agent drives the app by hand as
//! the recipe `mail.md` of the project skill `verify-findsyoujobs` does.
//!
//! With `FINDSYOUJOBS_QA_GOOGLE` or `FINDSYOUJOBS_QA_MICROSOFT` set to a file, it writes its certificate
//! there and prints the 2 addresses that the app takes from `FINDSYOUJOBS_GOOGLE` or
//! `FINDSYOUJOBS_MICROSOFT`, and from `FINDSYOUJOBS_LINKS`. It then prints each link that the app opens, and
//! follows each line of its input: `yes` and `no` answer the provider's page for the user, `deliver <name>`
//! puts the mail `fixtures/mail/<name>.eml` in the inbox, `end` ends the sign-in as the provider does when
//! the user takes the access back, and `refuse` makes the provider refuse the app itself from then on. At
//! Microsoft, `approval` answers that an administrator has to allow the app, and `empty` takes the mailbox
//! of the account away. It shows no page.
//!
//! With both variables unset, it is the test of that.

#[path = "../../app/tests/listed/mod.rs"]
mod listed;
#[expect(dead_code, reason = "the stand-in uses a part of each fake provider")]
mod web;

use std::error::Error;
use std::net::SocketAddr;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs, io, thread};

use findsyoujobs_mail::mailbox::Failure;
use findsyoujobs_mail::oauth::{App, SignIn, Tokens};
use findsyoujobs_mail::trust::Trust;
use listed::has_listed;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use url::{Position, Url};
use web::google::FakeGoogle;
use web::microsoft::FakeMicrosoft;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

enum Provider {
    Google(FakeGoogle),
    Microsoft(FakeMicrosoft),
}
use Provider::{Google, Microsoft};

const TEST: &str = "a_yes_signs_the_app_in_and_a_no_does_not";

#[tokio::main(flavor = "current_thread")]
async fn main() -> Outcome {
    if has_listed(TEST) {
        return Ok(());
    }
    let links = TcpListener::bind("127.0.0.1:0").await?;
    let google = Google(FakeGoogle::start().await?);
    let microsoft = Microsoft(FakeMicrosoft::start().await?);
    let (provider, file) = if let Some(file) = env::var_os("FINDSYOUJOBS_QA_GOOGLE") {
        (google, file)
    } else if let Some(file) = env::var_os("FINDSYOUJOBS_QA_MICROSOFT") {
        (microsoft, file)
    } else {
        a_yes_signs_the_app_in_and_a_no_does_not(google, &links).await?;
        a_yes_signs_the_app_in_and_a_no_does_not(microsoft, &links).await?;
        println!("test {TEST} ... ok");
        return Ok(());
    };
    let (authority, name, address) = match &provider {
        Google(google) => (google.authority(), "google", google.address()?),
        Microsoft(microsoft) => (microsoft.authority(), "microsoft", microsoft.address()?),
    };
    fs::write(file, authority)?;
    println!("{name} {address}");
    println!("links {}", links.local_addr()?);
    let (tell, lines) = unbounded_channel();
    thread::spawn(move || {
        for line in io::stdin().lines() {
            if line.map(|line| tell.send(line)).is_err() {
                return;
            }
        }
    });
    stand_in(&provider, &links, lines, |said| println!("{said}")).await
}

/// Follows `lines` until they end, and says what the app opened and what its own page answered.
async fn stand_in(
    provider: &Provider,
    links: &TcpListener,
    mut lines: UnboundedReceiver<String>,
    say: impl Fn(String),
) -> Outcome {
    let mut page = None;
    loop {
        tokio::select! {
            visitor = links.accept() => {
                let mut link = String::new();
                visitor?.0.read_to_string(&mut link).await?;
                say(format!("opened {}", link.trim()));
                page = Some(Url::parse(link.trim())?);
            }
            line = lines.recv() => {
                let Some(line) = line else { return Ok(()) };
                match follow(provider, page.as_ref(), line.trim()).await {
                    Ok(done) => say(done),
                    Err(error) => say(format!("{line:?} failed: {error}")),
                }
            }
        }
    }
}

async fn follow(provider: &Provider, page: Option<&Url>, line: &str) -> Outcome<String> {
    let asked = || page.ok_or("the app opened no page yet");
    match (line.split_once(' ').unwrap_or((line, "")), provider) {
        (("deliver", name), _) => {
            let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/mail");
            let raw = fs::read(folder.join(format!("{name}.eml")))?;
            let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
            let now = i64::try_from(now)?;
            Ok(match provider {
                Google(google) => google.deliver(&["INBOX"], now, &raw),
                Microsoft(microsoft) => microsoft.deliver(&microsoft.id_of("Inbox"), now, &raw),
            })
        }
        (("yes", ""), Google(google)) => visit(&google.says_yes(asked()?)?).await,
        (("yes", ""), Microsoft(microsoft)) => visit(&microsoft.says_yes(asked()?)?).await,
        (("no", ""), Google(google)) => visit(&google.says_no(asked()?)?).await,
        (("no", ""), Microsoft(microsoft)) => visit(&microsoft.says_no(asked()?)?).await,
        (("approval", ""), Microsoft(microsoft)) => {
            visit(&microsoft.asks_an_administrator(asked()?)?).await
        }
        (("empty", ""), Microsoft(microsoft)) => {
            microsoft.has_no_mailbox();
            Ok("the account has no mailbox".to_owned())
        }
        (("end", ""), _) => {
            match provider {
                Google(google) => google.sign_out(),
                Microsoft(microsoft) => microsoft.sign_out(),
            }
            Ok("the sign-in ended".to_owned())
        }
        (("refuse", ""), _) => {
            match provider {
                Google(google) => google.refuse_app(),
                Microsoft(microsoft) => microsoft.refuse_app(),
            }
            Ok("the provider refuses the app".to_owned())
        }
        _ => Err("it is no line that this stand-in knows".into()),
    }
}

/// Opens an address of this computer, as a browser does after the provider sent it there.
async fn visit(url: &Url) -> Outcome<String> {
    let port = url.port().ok_or("the address has no port")?;
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await?;
    let path = &url[Position::BeforePath..];
    let head = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
    stream.write_all(head.as_bytes()).await?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await?;
    Ok(answer)
}

/// Signs in as the app does, with a user who answers `answer` once the page is open.
async fn signs_in(
    app: &App,
    trust: &Trust,
    links: SocketAddr,
    tell: &UnboundedSender<String>,
    said: &mut UnboundedReceiver<String>,
    answer: &str,
) -> Outcome<Result<Tokens, Failure>> {
    let waiting = SignIn::start(app).await?;
    let page = waiting.page(None);
    let mut browser = TcpStream::connect(links).await?;
    browser.write_all(format!("{page}\n").as_bytes()).await?;
    drop(browser);
    assert_eq!(said.recv().await, Some(format!("opened {page}")));
    tell.send(answer.to_owned())?;
    let end = async {
        let (browser, code) = waiting.answer().await?;
        let tokens = match code {
            Ok(code) => waiting.tokens(trust, &code).await,
            Err(failure) => Err(failure),
        };
        browser.show("The end", &["Go back."]).await?;
        Outcome::Ok(tokens)
    };
    let (tokens, shown) = tokio::join!(end, said.recv());
    assert!(shown.is_some_and(|shown| shown.contains("Go back.")));
    tokens
}

async fn a_yes_signs_the_app_in_and_a_no_does_not(
    provider: Provider,
    links: &TcpListener,
) -> Outcome {
    let (authority, app) = match &provider {
        Google(google) => (google.authority(), google.app()?),
        Microsoft(microsoft) => (microsoft.authority(), microsoft.app()?),
    };
    let (trust, address) = (Trust::only(authority)?, links.local_addr()?);
    let (tell, lines) = unbounded_channel();
    let (say, mut said) = unbounded_channel();
    let user = async {
        let yes = signs_in(&app, &trust, address, &tell, &mut said, "yes").await?;
        assert!(yes.is_ok_and(|tokens| tokens.refresh.is_some()));
        let no = signs_in(&app, &trust, address, &tell, &mut said, "no").await?;
        assert!(matches!(no, Err(Failure::Denied)));
        tell.send("refuse".to_owned())?;
        assert!(said.recv().await.is_some());
        let refused = signs_in(&app, &trust, address, &tell, &mut said, "yes").await?;
        assert!(matches!(refused, Err(Failure::AppRefused(_))));
        drop(tell);
        Outcome::Ok(())
    };
    let serve = stand_in(&provider, links, lines, |line| {
        if say.send(line).is_err() {
            eprintln!("the test left before the stand-in");
        }
    });
    let (user, serve) = tokio::join!(user, serve);
    user.and(serve)
}
