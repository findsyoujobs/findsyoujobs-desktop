//! Stands in for Google, and for the user's browser, while an agent drives the app by hand as the
//! recipe `mail.md` of the project skill `verify-findsyoujobs` does.
//!
//! With `FINDSYOUJOBS_QA_GOOGLE` set to a file, it writes its certificate there and prints the 2
//! addresses that the app takes from `FINDSYOUJOBS_GOOGLE` and `FINDSYOUJOBS_LINKS`. It then prints each
//! link that the app opens, and follows each line of its input: `yes` and `no` answer Google's page for
//! the user, `deliver <name>` puts the mail `fixtures/mail/<name>.eml` in the inbox, `end` ends the
//! sign-in as Google does when the user takes the access back, and `refuse` makes Google refuse the app
//! itself from then on. It shows no page.
//!
//! With the variable unset, it is the test of that.

#[path = "../../app/tests/listed/mod.rs"]
mod listed;
#[expect(dead_code, reason = "the stand-in uses a part of the fake Google")]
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

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const FILE: &str = "FINDSYOUJOBS_QA_GOOGLE";
const TEST: &str = "a_yes_signs_the_app_in_and_a_no_does_not";

#[tokio::main(flavor = "current_thread")]
async fn main() -> Outcome {
    if has_listed(TEST) {
        return Ok(());
    }
    let google = FakeGoogle::start().await?;
    let links = TcpListener::bind("127.0.0.1:0").await?;
    let Some(file) = env::var_os(FILE) else {
        return a_yes_signs_the_app_in_and_a_no_does_not(google, links).await;
    };
    fs::write(file, google.authority())?;
    println!("google {}", google.address()?);
    println!("links {}", links.local_addr()?);
    let (tell, lines) = unbounded_channel();
    thread::spawn(move || {
        for line in io::stdin().lines() {
            if line.map(|line| tell.send(line)).is_err() {
                return;
            }
        }
    });
    stand_in(&google, links, lines, |said| println!("{said}")).await
}

/// Follows `lines` until they end, and says what the app opened and what its own page answered.
async fn stand_in(
    google: &FakeGoogle,
    links: TcpListener,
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
                match follow(google, page.as_ref(), line.trim()).await {
                    Ok(done) => say(done),
                    Err(error) => say(format!("{line:?} failed: {error}")),
                }
            }
        }
    }
}

async fn follow(google: &FakeGoogle, page: Option<&Url>, line: &str) -> Outcome<String> {
    let asked = || page.ok_or("the app opened no page yet");
    match line.split_once(' ') {
        Some(("deliver", name)) => {
            let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/mail");
            let raw = fs::read(folder.join(format!("{name}.eml")))?;
            let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
            Ok(google.deliver(&["INBOX"], i64::try_from(now)?, &raw))
        }
        _ if line == "yes" => visit(&google.says_yes(asked()?)?).await,
        _ if line == "no" => visit(&google.says_no(asked()?)?).await,
        _ if line == "end" => {
            google.sign_out();
            Ok("the sign-in ended".to_owned())
        }
        _ if line == "refuse" => {
            google.refuse_app();
            Ok("Google refuses the app".to_owned())
        }
        _ => Err("it is none of yes, no, deliver <name>, end and refuse".into()),
    }
}

/// Opens an address of this computer, as a browser does after Google sent it there.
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
    google: FakeGoogle,
    links: TcpListener,
) -> Outcome {
    let trust = Trust::only(google.authority())?;
    let (app, address) = (google.app()?, links.local_addr()?);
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
    let serve = stand_in(&google, links, lines, |line| {
        if say.send(line).is_err() {
            eprintln!("the test left before the stand-in");
        }
    });
    let (user, serve) = tokio::join!(user, serve);
    user.and(serve)?;
    println!("test {TEST} ... ok");
    Ok(())
}
