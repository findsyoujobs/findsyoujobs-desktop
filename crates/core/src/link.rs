use std::io;
use std::path::Path;
use std::thread;

use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;
use url::Url;

use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

const LINK_LIMIT: usize = 8_000;

/// The input of `app.open_external`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct OpenExternal {
    pub url: String,
}

/// The output of `app.open_external`: the link as the browser got it.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct OpenedLink {
    pub url: String,
}

/// A link that is safe to hand to the user's browser. Only [`ExternalLink::parse`] makes one.
pub struct ExternalLink(String);

impl ExternalLink {
    /// Keeps the link as the `url` crate writes it back: a lower-case scheme and host, a punycode
    /// host, and a percent-encoded path. A refusal never repeats the link, which can hold a password.
    pub fn parse(link: &str) -> Result<Self, CoreError> {
        if link.contains(|c: char| c.is_whitespace() || c.is_control()) {
            return Err(refused("the link holds a space or a control character"));
        }
        let url =
            Url::parse(link).map_err(|error| refused(format!("the link is not a URL: {error}")))?;
        if !opens_in_browser(url.as_str().as_bytes()) {
            return Err(refused(format!(
                "the scheme {} is not http, https or mailto",
                url.scheme()
            )));
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(refused("the link holds a user name or a password"));
        }
        let length = url.as_str().len();
        if length > LINK_LIMIT {
            return Err(refused(format!(
                "the link has {length} characters, over the limit of {LINK_LIMIT}"
            )));
        }
        Ok(Self(url.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether the app may open `link`, the bytes of a link as the `url` crate writes it back. P20
/// proves this function.
pub fn opens_in_browser(link: &[u8]) -> bool {
    link.starts_with(b"http:") || link.starts_with(b"https:") || link.starts_with(b"mailto:")
}

pub(crate) fn open_folder(folder: &Path) -> io::Result<()> {
    open::that(folder)
}

pub(crate) fn open_in_browser(link: &ExternalLink) -> io::Result<()> {
    open::that(link.as_str())
}

pub async fn open_external(ctx: Ctx, input: OpenExternal) -> Result<OpenedLink, CoreError> {
    let link = ExternalLink::parse(&input.url)?;
    opened(move || (ctx.open_link)(&link).map(|()| OpenedLink { url: link.0 }))
        .await
        .map_err(|reason| CoreError::new(ErrorCode::LinkNotOpened, reason))
}

/// Runs `open` off the runtime's threads, and says why it did not open.
pub(crate) async fn opened<T: Send + 'static>(
    open: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> Result<T, String> {
    let (tell, told) = oneshot::channel();
    thread::spawn(move || {
        if tell.send(open()).is_err() {
            eprintln!("the caller left before its link opened");
        }
    });
    told.await
        .map_err(|error| format!("the call to the browser broke: {error}"))?
        .map_err(|error| reason_without_the_link(&error))
}

/// The `open` crate puts the whole command, link included, in the text of its own errors. An error
/// of the OS never names the link. <https://docs.rs/open/5.4.5/src/open/lib.rs.html#476>
fn reason_without_the_link(error: &io::Error) -> String {
    if error.get_ref().is_some() {
        "the program that opens links failed".into()
    } else {
        error.to_string()
    }
}

fn refused(reason: impl Into<String>) -> CoreError {
    CoreError::new(ErrorCode::LinkRefused, reason)
}
