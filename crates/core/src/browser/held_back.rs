//! What Chrome sends to no site while a test run fills a form (R9.16).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use findsyoujobs_cdp::commands::fetch::{
    ContinueRequest, Disable, Enable, FailRequest, Request, RequestPaused,
};
use findsyoujobs_cdp::{CdpError, Client, Event};
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::watch;
use url::form_urlencoded;

use super::BrowserError;

/// How many characters a text needs, so that no request of the page holds it by chance.
const SHORTEST: usize = 10;

/// The requests that 1 Chrome did not send. Chrome holds back what it was told to for as long as 1 of these
/// lives.
pub struct HeldBack(watch::Receiver<String>);

impl HeldBack {
    /// Waits for the next one. It gives the method, and the address without its query.
    pub async fn next(&mut self) -> Result<String, BrowserError> {
        let gone = |_| BrowserError::PageClosed;
        self.0.changed().await.map_err(gone)?;
        Ok(self.0.borrow_and_update().clone())
    }
}

/// Judges the requests of 1 Chrome.
#[derive(Default)]
pub(super) struct Gate {
    /// In lower case.
    texts: Mutex<Vec<String>>,
    refused: watch::Sender<String>,
    is_judged: tokio::sync::Mutex<bool>,
}

impl Gate {
    pub async fn hold_back(
        self: &Arc<Self>,
        client: &Client,
        email: &str,
    ) -> Result<HeldBack, CdpError> {
        let mut is_judged = self.is_judged.lock().await;
        if !self.is_held() {
            self.texts().clear();
        }
        let refused = self.refused.subscribe();
        self.texts().push(email.to_lowercase());
        if !*is_judged {
            let events = client.events()?;
            tokio::spawn(Arc::clone(self).judge(client.clone(), events));
            *is_judged = true;
        }
        client.call(None, &Enable {}).await?;
        Ok(HeldBack(refused))
    }

    pub fn hold_back_too(&self, text: &str) {
        if !self.is_held() {
            return;
        }
        let lines = text.lines().map(|line| line.trim().to_lowercase());
        let long = lines.filter(|line| line.chars().count() >= SHORTEST);
        self.texts().extend(long);
    }

    pub async fn hold_nothing_back(&self, client: &Client) -> Result<(), CdpError> {
        let is_judged = self.is_judged.lock().await;
        if *is_judged && !self.is_held() {
            client.call(None, &Disable {}).await?;
        }
        Ok(())
    }

    fn is_held(&self) -> bool {
        self.refused.receiver_count() > 0
    }

    fn texts(&self) -> MutexGuard<'_, Vec<String>> {
        self.texts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Answers each request that Chrome pauses. One that the app can't read gets no answer, so it never
    /// leaves.
    async fn judge(self: Arc<Self>, client: Client, mut events: Receiver<Event>) {
        loop {
            let event = match events.recv().await {
                Ok(event) => event,
                Err(RecvError::Closed) => return,
                Err(missed @ RecvError::Lagged(_)) => {
                    self.tell(format!("a request that the app missed: {missed}"));
                    continue;
                }
            };
            let paused = match event.parse::<RequestPaused>() {
                Ok(Some(paused)) => paused,
                Ok(None) => continue,
                Err(unread) => {
                    self.tell(unread.to_string());
                    continue;
                }
            };
            let session = event.session.as_ref();
            let request_id = paused.request_id.clone();
            let answered = if self.holds(&paused.request) {
                let request = &paused.request;
                let address = request.url.split(['?', '#']).next().unwrap_or_default();
                self.tell(format!("{} {address}", request.method));
                client
                    .call(session, &FailRequest::blocked(request_id))
                    .await
            } else {
                client.call(session, &ContinueRequest { request_id }).await
            };
            if let Err(gone) = answered {
                eprintln!("a paused request took no answer: {gone}");
            }
        }
    }

    fn tell(&self, request: String) {
        self.refused.send_replace(request);
    }

    fn holds(&self, request: &Request) -> bool {
        let texts = self.texts();
        body(request).is_none_or(|body| says(&body, &texts)) || says(request.url.as_bytes(), &texts)
    }
}

/// The text of a request, or `None` when Chrome does not tell it. A file is no text.
fn body(request: &Request) -> Option<Vec<u8>> {
    let parts = &request.post_data_entries;
    if request.has_post_data && parts.is_empty() {
        return None;
    }
    let texts = parts.iter().filter_map(|part| part.bytes.as_ref());
    let texts: Result<Vec<_>, _> = texts.map(|text| BASE64_STANDARD.decode(text)).collect();
    texts.ok().map(|texts| texts.concat())
}

/// Whether `sent` holds 1 of `texts`, which are in lower case, as it is or as a form writes it in an address.
fn says(sent: &[u8], texts: &[String]) -> bool {
    let holds = |words: &str| {
        let words = words.to_lowercase();
        texts.iter().any(|text| words.contains(text))
    };
    holds(&String::from_utf8_lossy(sent))
        || form_urlencoded::parse(sent).any(|(name, value)| holds(&name) || holds(&value))
}
