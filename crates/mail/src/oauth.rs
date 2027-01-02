//! The sign-in at Google or Microsoft. The candidate says yes in their own browser, and the provider sends
//! that browser back to a port of this computer with a code for the app's tokens (RFC 8252, with the proof
//! of RFC 7636).

use std::io;
use std::net::Ipv4Addr;

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Response, StatusCode};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use url::{Url, form_urlencoded};

use crate::api::{client, is_busy, json, unreachable, unreadable};
use crate::mailbox::Failure;
use crate::trust::{Trust, ring};

/// The longest head of a browser's request that the app reads.
const LONGEST_HEAD: u64 = 16 * 1024;

/// The app as a provider knows it, once it is registered there.
#[derive(Clone)]
pub struct App {
    pub id: String,
    /// What Google calls a client secret, and wants with each question for tokens. It ships inside the
    /// app, so it keeps nothing secret
    /// (<https://developers.google.com/identity/protocols/oauth2/native-app>). Microsoft wants none.
    pub secret: Option<String>,
    /// What the app asks the candidate for. The last one is the right to read mail.
    pub scope: &'static str,
    /// The name of this computer in the address that the provider sends the browser back to. Microsoft
    /// takes any port only after `localhost`
    /// (<https://learn.microsoft.com/en-us/entra/identity-platform/reply-url#localhost-exceptions>).
    pub computer: &'static str,
    /// The page where the candidate says yes.
    pub consent: Url,
    /// The server that gives the tokens.
    pub tokens: Url,
    /// The server that ends a sign-in. Microsoft has none.
    pub revoke: Option<Url>,
    /// The server that reads the mail.
    pub api: Url,
}

/// What a provider gives for a yes.
pub struct Tokens {
    /// It reads the mail for about 1 hour.
    pub access: String,
    /// It gets the next access token, until the candidate signs out. Microsoft gives a new one each time,
    /// and each one ends after 90 days
    /// (<https://learn.microsoft.com/en-us/entra/identity-platform/refresh-tokens>).
    pub refresh: Option<String>,
    /// The address that the candidate signed in with, where the provider tells it here.
    pub address: Option<String>,
}

#[derive(Deserialize)]
struct Said {
    access_token: Option<String>,
    refresh_token: Option<String>,
    id_token: Option<String>,
    scope: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

/// Who signed in, in an id token.
#[derive(Deserialize)]
struct Person {
    email: Option<String>,
}

impl App {
    pub fn google(id: &str, secret: &str) -> Result<Self, Failure> {
        let url = |url| Url::parse(url).map_err(unreadable);
        Ok(Self {
            id: id.to_owned(),
            secret: Some(secret.to_owned()),
            scope: "https://www.googleapis.com/auth/gmail.readonly",
            computer: "127.0.0.1",
            consent: url("https://accounts.google.com/o/oauth2/v2/auth")?,
            tokens: url("https://oauth2.googleapis.com/token")?,
            revoke: Some(url("https://oauth2.googleapis.com/revoke")?),
            api: url("https://gmail.googleapis.com/gmail/v1/users/me/")?,
        })
    }

    /// For a personal account and for one of an employer or a school, which is what `common` says. The page
    /// asks which account, because the one that the browser is signed in with may not be the one for jobs.
    pub fn microsoft(id: &str) -> Result<Self, Failure> {
        let url = |url| Url::parse(url).map_err(unreadable);
        let at = "https://login.microsoftonline.com/common/oauth2/v2.0";
        Ok(Self {
            id: id.to_owned(),
            secret: None,
            scope: "openid email offline_access https://graph.microsoft.com/Mail.Read",
            computer: "localhost",
            consent: url(&format!("{at}/authorize?prompt=select_account"))?,
            tokens: url(&format!("{at}/token"))?,
            revoke: None,
            api: url("https://graph.microsoft.com/v1.0/me/")?,
        })
    }

    /// Ends the sign-in at the provider, so the token reads nothing more.
    pub async fn revoke(&self, trust: &Trust, token: &str) -> Result<(), Failure> {
        let Some(revoke) = &self.revoke else {
            return Ok(());
        };
        let answer = post(trust, revoke, &[("token", token)]).await?;
        match answer.status() {
            StatusCode::OK | StatusCode::BAD_REQUEST => Ok(()),
            status => Err(unreadable(status)),
        }
    }

    /// New tokens for a refresh token.
    pub async fn refresh(&self, trust: &Trust, token: &str) -> Result<Tokens, Failure> {
        let grant = [("grant_type", "refresh_token"), ("refresh_token", token)];
        self.ask(trust, &grant).await
    }

    /// Whether the candidate gave the right to read mail. Microsoft writes the name of a right with or
    /// without its server, and in letters of either size.
    fn may_read(&self, given: &str) -> bool {
        let name = |right: &str| right.rsplit('/').next().unwrap_or_default().to_lowercase();
        given
            .split(' ')
            .any(|right| name(right) == name(self.scope))
    }

    async fn ask(&self, trust: &Trust, grant: &[(&str, &str)]) -> Result<Tokens, Failure> {
        let mut fields = vec![("client_id", self.id.as_str())];
        fields.extend(self.secret.iter().map(|it| ("client_secret", it.as_str())));
        fields.extend(grant);
        let answer = post(trust, &self.tokens, &fields).await?;
        let said: Said = json(answer).await?;
        match (said.access_token, said.error.as_deref()) {
            (Some(_), _) if said.scope.is_some_and(|given| !self.may_read(&given)) => {
                Err(Failure::Denied)
            }
            (Some(access), _) => Ok(Tokens {
                access,
                refresh: said.refresh_token,
                address: said.id_token.as_deref().map(address).transpose()?.flatten(),
            }),
            (None, Some("invalid_grant" | "interaction_required")) => Err(Failure::Refused),
            (None, Some(error)) => Err(refused(error, said.error_description)),
            (None, None) => Err(unreadable("it gave no token")),
        }
    }
}

/// The address in an id token. The token came straight from the provider over TLS, so the app reads it without
/// a look at its signature (<https://openid.net/specs/openid-connect-core-1_0.html#IDTokenValidation>).
fn address(id_token: &str) -> Result<Option<String>, Failure> {
    let broken = || unreadable("its id token has another form than the app knows");
    let person = id_token.split('.').nth(1).ok_or_else(broken)?;
    let person = BASE64_URL_SAFE_NO_PAD.decode(person);
    let person = person.map_err(|_| broken())?;
    let person: Person = serde_json::from_slice(&person).map_err(|_| broken())?;
    Ok(person.email)
}

/// The provider refused the app, with an error code and maybe a sentence. Microsoft puts the numbers of the
/// question after its sentence.
fn refused(error: &str, description: Option<String>) -> Failure {
    let sentence = description
        .as_deref()
        .and_then(|words| words.split("Trace ID:").next());
    let words = [Some(error), sentence.map(str::trim)];
    Failure::AppRefused(words.into_iter().flatten().collect::<Vec<_>>().join(": "))
}

/// Whether the page sent the candidate back because their employer has to allow the app first
/// (<https://learn.microsoft.com/en-us/entra/identity-platform/reference-error-codes>).
fn needs_an_administrator(description: &str) -> bool {
    let codes = ["AADSTS90094", "AADSTS90095"];
    codes.iter().any(|code| description.contains(code))
}

async fn post(trust: &Trust, to: &Url, fields: &[(&str, &str)]) -> Result<Response, Failure> {
    let form = form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish();
    let question = client(trust)?
        .post(to.clone())
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(form);
    let answer = question.send().await;
    let answer = answer.map_err(|error| unreachable(&error))?;
    match answer.status() {
        status if is_busy(status) => Err(Failure::Unreachable(status.to_string())),
        _ => Ok(answer),
    }
}

/// A sign-in that waits for the candidate's yes.
pub struct SignIn<'a> {
    app: &'a App,
    listener: TcpListener,
    back: String,
    /// It shows that an answer belongs to this sign-in.
    state: String,
    /// It shows the provider that the app that asks for the tokens is the one that began.
    verifier: String,
}

impl<'a> SignIn<'a> {
    /// Opens a port of this computer that only its own programs reach.
    pub async fn start(app: &'a App) -> Result<Self, Failure> {
        let broken = |error: io::Error| Failure::Unreachable(error.to_string());
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await;
        let listener = listener.map_err(broken)?;
        let port = listener.local_addr().map_err(broken)?.port();
        Ok(Self {
            app,
            listener,
            back: format!("http://{}:{port}", app.computer),
            state: random()?,
            verifier: random()?,
        })
    }

    /// The provider's page for this sign-in. `address` is the mailbox it names there, if the app knows it.
    pub fn page(&self, address: Option<&str>) -> Url {
        let challenge = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(&self.verifier));
        let mut page = self.app.consent.clone();
        page.query_pairs_mut()
            .extend_pairs([
                ("client_id", self.app.id.as_str()),
                ("redirect_uri", &self.back),
                ("response_type", "code"),
                ("scope", self.app.scope),
                ("state", &self.state),
                ("code_challenge", &challenge),
                ("code_challenge_method", "S256"),
            ])
            .extend_pairs(address.map(|address| ("login_hint", address)));
        page
    }

    /// Waits for the candidate's answer: the code that `tokens` takes, or why there is none. Their
    /// browser then waits to hear how the sign-in ended.
    pub async fn answer(&self) -> Result<(Browser, Result<String, Failure>), Failure> {
        let mut visits = FuturesUnordered::new();
        loop {
            tokio::select! {
                visitor = self.listener.accept() => match visitor {
                    Ok((stream, _)) => visits.push(asked(stream)),
                    Err(error) => return Err(Failure::Unreachable(error.to_string())),
                },
                Some(visit) = visits.next() => {
                    let missed = match visit {
                        Ok((stream, path)) => match self.read(&path) {
                            Some(code) => return Ok((Browser(stream), code)),
                            None => send(stream, "404 Not Found", "").await,
                        },
                        Err(error) => Err(error),
                    };
                    if let Err(error) = missed {
                        eprintln!("a browser left before its answer: {error}");
                    }
                }
            }
        }
    }

    /// The tokens for the code of a yes.
    pub async fn tokens(&self, trust: &Trust, code: &str) -> Result<Tokens, Failure> {
        let grant = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", &self.back),
            ("code_verifier", &self.verifier),
        ];
        self.app.ask(trust, &grant).await
    }

    fn read(&self, path: &str) -> Option<Result<String, Failure>> {
        let (_, query) = path.split_once('?')?;
        let value = |name: &str| {
            let mut pairs = form_urlencoded::parse(query.as_bytes());
            pairs.find_map(|(key, value)| (key == name).then(|| value.into_owned()))
        };
        if value("state")? != self.state {
            return None;
        }
        Some(match (value("code"), value("error").as_deref()) {
            (Some(code), _) => Ok(code),
            (None, Some(error)) => Err(match value("error_description") {
                Some(words) if needs_an_administrator(&words) => refused(error, Some(words)),
                _ if error == "access_denied" => Failure::Denied,
                words => refused(error, words),
            }),
            (None, None) => Err(unreadable("it gave no code")),
        })
    }
}

/// The candidate's browser. It waits for the page that says how their sign-in ended.
pub struct Browser(TcpStream);

impl Browser {
    pub async fn show(self, title: &str, lines: &[&str]) -> io::Result<()> {
        let safe = |words: &str| {
            let words = words.replace('&', "&amp;");
            words.replace('<', "&lt;").replace('>', "&gt;")
        };
        let lines = lines
            .iter()
            .map(|line| format!("<p dir=\"auto\">{}</p>", safe(line)));
        let page = format!(
            "<!doctype html><meta charset=\"utf-8\"><title>Finds you jobs</title>\
             <meta name=\"color-scheme\" content=\"light dark\">\
             <style>body{{font:18px/1.5 system-ui;margin:4rem auto;max-width:36rem;padding:0 1rem;\
             overflow-wrap:anywhere;text-align:center}}</style>\
             <body><h1 dir=\"auto\">{}</h1>{}</body>",
            safe(title),
            lines.collect::<String>()
        );
        send(self.0, "200 OK", &page).await
    }
}

async fn send(mut stream: TcpStream, status: &str, page: &str) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n",
        page.len()
    );
    stream.write_all((head + page).as_bytes()).await
}

/// The path that a browser asks this computer for.
async fn asked(mut stream: TcpStream) -> io::Result<(TcpStream, String)> {
    let mut reader = BufReader::new(&mut stream).take(LONGEST_HEAD);
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        if reader.read_line(&mut head).await? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
    }
    let path = head.split(' ').nth(1).unwrap_or_default().to_owned();
    Ok((stream, path))
}

/// 256 random bits as a text that fits in a link.
fn random() -> Result<String, Failure> {
    let mut bytes = [0; 32];
    let filled = ring().secure_random.fill(&mut bytes);
    filled.map_err(|_| Failure::Unreachable("this computer gave no random number".to_owned()))?;
    Ok(BASE64_URL_SAFE_NO_PAD.encode(bytes))
}
