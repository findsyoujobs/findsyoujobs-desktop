//! What the Chrome of a test run holds back once the app writes in a form (R9.16).

use std::iter::once;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use findsyoujobs_cdp::commands::fetch::{
    ContinueRequest, Enable, FailRequest, Request, RequestPaused,
};
use findsyoujobs_cdp::{CdpError, Client, Event};
use percent_encoding::percent_decode_str;
use serde::Serialize;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;
use url::Url;

const SHORTEST_THAT_IS_NO_CHANCE: usize = 10;
const WITH_NO_BODY: [&str; 3] = ["GET", "HEAD", "OPTIONS"];
pub(super) const WEB_SOCKETS_GO_NOWHERE: [&str; 2] = [
    "--proxy-server=http=direct://;https=direct://;socks=127.0.0.1:1",
    "--proxy-bypass-list=<-loopback>",
];
pub(super) const REPORTS_UNSEEN_BY_FETCH: &str = "Reporting";
pub(super) const UNSEEN_BY_FETCH: [&str; 3] = ["BackgroundFetch", "FedCm", "FetchUploadStreaming"];
pub(super) const NO_CONNECTION_UNSEEN_BY_FETCH: &str = "for (const name of ['RTCPeerConnection', 'webkitRTCPeerConnection', 'WebTransport', 'PaymentRequest']) delete globalThis[name];";

/// A request that never left the computer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HeldBack {
    /// The field that the app filled then, or the button that it pressed.
    pub during: String,
    pub method: String,
    pub host: String,
    pub path: String,
    /// What asked for it, by Chrome's own name, such as `Document` or `Ping`.
    pub kind: String,
}

#[derive(Default)]
struct Seen {
    has_written: bool,
    texts: Vec<String>,
    during: String,
    held_back: Vec<HeldBack>,
}

#[derive(Default)]
pub(super) struct Gate(Mutex<Seen>);

impl Gate {
    pub async fn of(client: &Client) -> Result<Arc<Self>, CdpError> {
        let gate = Arc::<Self>::default();
        tokio::spawn(Arc::clone(&gate).answer_each_request(client.clone(), client.events()?));
        client.call(None, &Enable {}).await?;
        Ok(gate)
    }

    pub fn begins(&self, act: &str) {
        act.clone_into(&mut self.seen().during);
    }

    pub fn writes(&self, texts: [&str; 2]) {
        let mut seen = self.seen();
        seen.has_written = true;
        for line in texts.iter().flat_map(|text| text.lines()).map(folded) {
            let line = line.trim().to_owned();
            let is_long = line.chars().count() >= SHORTEST_THAT_IS_NO_CHANCE || line.contains('@');
            if is_long && !seen.texts.contains(&line) {
                seen.texts.push(line);
            }
        }
    }

    pub fn has_written(&self) -> bool {
        self.seen().has_written
    }

    pub fn held_back(&self) -> Vec<HeldBack> {
        self.seen().held_back.clone()
    }

    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn answer_each_request(self: Arc<Self>, client: Client, mut events: Receiver<Event>) {
        loop {
            let paused = match events.recv().await {
                Ok(event) => event
                    .parse::<RequestPaused>()
                    .map(|own| (event.session, own)),
                Err(RecvError::Closed) => return,
                Err(missed) => {
                    eprintln!("a test run may hold back requests with no record: {missed}");
                    continue;
                }
            };
            let (session, paused) = match paused {
                Ok((session, Some(paused))) => (session, paused),
                Ok((_, None)) => continue,
                Err(unread) => {
                    eprintln!("a test run holds back a request with no record: {unread}");
                    continue;
                }
            };
            let (session, request_id) = (session.as_ref(), paused.request_id.clone());
            let answered = match self.refuses(&paused) {
                true => {
                    let refused = FailRequest::aborted(request_id);
                    client.call(session, &refused).await
                }
                false => client.call(session, &ContinueRequest { request_id }).await,
            };
            if let Err(gone) = answered {
                eprintln!("a paused request took no answer: {gone}");
            }
        }
    }

    fn refuses(&self, paused: &RequestPaused) -> bool {
        let mut seen = self.seen();
        let (request, kind) = (&paused.request, &paused.resource_type);
        let mut words = once(&request.url).chain(request.headers.values());
        let can_carry = request.has_post_data
            || !WITH_NO_BODY.contains(&request.method.as_str())
            || kind == "Document"
            || words.any(|words| says(words, &seen.texts));
        if !seen.has_written || !can_carry {
            return false;
        }
        let (host, path) = match Url::parse(&request.url) {
            Ok(url) => (
                url.host_str().unwrap_or_default().to_owned(),
                url.path().to_owned(),
            ),
            Err(unread) => (String::new(), unread.to_string()),
        };
        let one = HeldBack {
            during: seen.during.clone(),
            method: request.method.clone(),
            host,
            path,
            kind: kind.clone(),
        };
        if !is_of_an_extension(request) && !seen.held_back.contains(&one) {
            seen.held_back.push(one);
        }
        true
    }
}

/// Chrome writes the origin of a request itself, so no page can give this one.
fn is_of_an_extension(request: &Request) -> bool {
    let mut headers = request.headers.iter();
    headers.any(|(name, from)| {
        name.eq_ignore_ascii_case("origin") && from.starts_with("chrome-extension://")
    })
}

fn folded(text: &str) -> String {
    text.to_lowercase().replace('+', " ")
}

fn says(sent: &str, texts: &[String]) -> bool {
    let mut sent = folded(sent);
    loop {
        if texts.iter().any(|text| sent.contains(text)) {
            return true;
        }
        let decoded = percent_decode_str(&sent).decode_utf8_lossy();
        let plain = folded(&without_json_escapes(&decoded));
        if plain == sent {
            return false;
        }
        sent = plain;
    }
}

fn without_json_escapes(text: &str) -> String {
    let (mut plain, mut rest) = (String::new(), text);
    while let Some((before, escape)) = rest.split_once('\\') {
        plain.push_str(before);
        let code = escape.strip_prefix('u');
        let letter = code.and_then(|code| {
            let (hex, after) = code.split_at_checked(4)?;
            let letter = char::from_u32(u32::from_str_radix(hex, 16).ok()?)?;
            Some((letter, after))
        });
        rest = letter.map_or(escape, |(letter, after)| {
            plain.push(letter);
            after
        });
    }
    plain + rest
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json};

    use super::*;

    /// The extension "Google Docs Offline" that Chrome installs by itself sent this, as Chrome told it.
    #[test]
    fn r9_16_the_list_leaves_out_what_an_extension_asks_for() -> Result<(), serde_json::Error> {
        let report = |origin: &str| {
            from_value::<RequestPaused>(json!({
                "requestId": "interception-job-1.0",
                "request": {
                    "url": "https://docs.google.com/offline/extension/report?v=1&optin=unknown",
                    "method": "POST",
                    "headers": { "Accept": "*/*", "Origin": origin },
                },
                "resourceType": "XHR",
            }))
        };
        let gate = Gate::default();
        gate.begins("Resume/CV");
        gate.writes(["", "Li"]);
        let of_the_extension = report("chrome-extension://ghbmnnjooekpmoecnnnilnnbdlolhkhi")?;
        assert!(gate.refuses(&of_the_extension), "it went out");
        assert_eq!(gate.held_back(), []);
        let of_a_google_form = report("https://docs.google.com")?;
        assert!(gate.refuses(&of_a_google_form), "it went out");
        let held_back = gate.held_back();
        let paths: Vec<_> = held_back.iter().map(|one| one.path.as_str()).collect();
        assert_eq!(paths, ["/offline/extension/report"]);
        Ok(())
    }
}
