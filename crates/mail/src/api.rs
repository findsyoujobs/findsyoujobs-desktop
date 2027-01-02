//! A read of a mailbox over HTTPS, as Gmail and Microsoft Graph answer it.

use reqwest::redirect::Policy;
use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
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

/// What a provider says with an error.
#[derive(Default, Deserialize)]
struct Refusal {
    error: Reasons,
}

#[derive(Default, Deserialize)]
struct Reasons {
    /// The number of the status at Google, and a word at Microsoft.
    #[serde(default)]
    code: Value,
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
        whole(ask(self.question(url)).await?).await
    }

    /// The same, with a wish for how the server answers.
    pub(crate) async fn get_preferring<T: DeserializeOwned>(
        &self,
        url: Url,
        wish: &str,
    ) -> Result<Option<T>, Failure> {
        whole(ask(self.question(url).header("prefer", wish)).await?).await
    }

    /// The answer as it came.
    pub(crate) async fn bytes(&self, url: Url) -> Result<Option<Vec<u8>>, Failure> {
        let Some(answer) = ask(self.question(url)).await? else {
            return Ok(None);
        };
        let bytes = answer.bytes().await.map_err(|error| unreachable(&error))?;
        Ok(Some(bytes.into()))
    }

    fn question(&self, url: Url) -> RequestBuilder {
        self.client.get(url).bearer_auth(&self.token)
    }
}

async fn whole<T: DeserializeOwned>(answer: Option<Response>) -> Result<Option<T>, Failure> {
    match answer {
        Some(answer) => json(answer).await.map(Some),
        None => Ok(None),
    }
}

async fn ask(question: RequestBuilder) -> Result<Option<Response>, Failure> {
    let answer = question.send().await;
    let answer = answer.map_err(|error| unreachable(&error))?;
    match answer.status() {
        StatusCode::OK => Ok(Some(answer)),
        StatusCode::NOT_FOUND | StatusCode::GONE => Ok(None),
        status @ StatusCode::BAD_REQUEST => match json(answer).await {
            Ok(refusal) if has_forgotten(&refusal) => Ok(None),
            _ => Err(unreadable(status)),
        },
        StatusCode::UNAUTHORIZED => Err(Failure::Refused),
        StatusCode::FORBIDDEN => Err(forbidden(json(answer).await?)),
        status if is_busy(status) => Err(Failure::Unreachable(status.to_string())),
        status => Err(unreadable(status)),
    }
}

/// Whether Microsoft no longer knows the place in a mailbox that the question names. It says so with any status
/// from 400 on (<https://learn.microsoft.com/en-us/graph/delta-query-overview#token-duration>).
fn has_forgotten(Refusal { error }: &Refusal) -> bool {
    let word = error.code.as_str();
    word.is_some_and(|word| word.eq_ignore_ascii_case("syncStateNotFound"))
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
