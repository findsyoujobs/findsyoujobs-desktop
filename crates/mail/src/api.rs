//! A read of a mailbox over HTTPS, as Gmail and Microsoft Graph answer it.

use reqwest::redirect::Policy;
use reqwest::{Client, Response, StatusCode};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use url::Url;

use crate::mailbox::Failure;
use crate::trust::Trust;

pub(crate) fn unreachable(error: &reqwest::Error) -> Failure {
    Failure::Unreachable(error.to_string())
}

pub(crate) fn unreadable(why: impl ToString) -> Failure {
    Failure::Unreadable(why.to_string())
}

/// A client that sends nothing without TLS and follows no redirect, so a token stays with its server.
pub(crate) fn client(trust: &Trust) -> Result<Client, Failure> {
    let client = Client::builder()
        .tls_backend_preconfigured((*trust.0).clone())
        .https_only(true)
        .redirect(Policy::none());
    client.build().map_err(|error| unreachable(&error))
}

/// The answer as JSON. An error never repeats it, because it can hold a mail or a token.
pub(crate) async fn json<T: DeserializeOwned>(answer: Response) -> Result<T, Failure> {
    let broken = |error: reqwest::Error| match error.is_decode() {
        true => unreadable("it has another form than the app knows"),
        false => unreachable(&error),
    };
    answer.json().await.map_err(broken)
}

/// Whether the server can answer the same question later.
pub(crate) fn is_busy(status: StatusCode) -> bool {
    status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
}

/// What Google says with a 403.
#[derive(Default, Deserialize)]
struct Refusal {
    error: Reasons,
}

#[derive(Default, Deserialize)]
struct Reasons {
    #[serde(default)]
    message: String,
    #[serde(default)]
    errors: Vec<Reason>,
}

#[derive(Deserialize)]
struct Reason {
    reason: String,
}

/// 1 mailbox at a provider, under the access token of a sign-in. It sends only `GET`.
pub(crate) struct Api {
    client: Client,
    token: String,
}

impl Api {
    pub(crate) fn new(trust: &Trust, token: String) -> Result<Self, Failure> {
        Ok(Self {
            client: client(trust)?,
            token,
        })
    }

    /// The answer, or `None` when the server has no such thing, or no longer has it.
    pub(crate) async fn get<T: DeserializeOwned>(&self, url: Url) -> Result<Option<T>, Failure> {
        let Some(answer) = self.ask(url).await? else {
            return Ok(None);
        };
        json(answer).await.map(Some)
    }

    async fn ask(&self, url: Url) -> Result<Option<Response>, Failure> {
        let question = self.client.get(url).bearer_auth(&self.token);
        let answer = question.send().await;
        let answer = answer.map_err(|error| unreachable(&error))?;
        match answer.status() {
            StatusCode::OK => Ok(Some(answer)),
            StatusCode::NOT_FOUND | StatusCode::GONE => Ok(None),
            StatusCode::UNAUTHORIZED => Err(Failure::Refused),
            StatusCode::FORBIDDEN => Err(forbidden(json(answer).await?)),
            status if is_busy(status) => Err(Failure::Unreachable(status.to_string())),
            status => Err(unreadable(status)),
        }
    }
}

/// Gmail answers 403 to 1 question too many, to a token that may not read, and to an app that may not ask
/// (<https://developers.google.com/workspace/gmail/api/guides/handle-errors>).
fn forbidden(Refusal { error }: Refusal) -> Failure {
    match error.errors.first().map(|first| first.reason.as_str()) {
        Some("rateLimitExceeded" | "userRateLimitExceeded" | "dailyLimitExceeded") => {
            Failure::Unreachable("it takes no question now".to_owned())
        }
        Some("insufficientPermissions") => Failure::Refused,
        Some(reason) => Failure::AppRefused(format!("{reason}: {}", error.message)),
        None => Failure::AppRefused(error.message),
    }
}
