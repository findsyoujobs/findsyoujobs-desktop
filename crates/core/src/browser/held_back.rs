//! What Chrome sends to no site while a test run fills a form (R9.16).

use std::sync::{Arc, Mutex, PoisonError};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use findsyoujobs_cdp::commands::fetch::{
    ContinueRequest, Disable, Enable, FailRequest, Request, RequestPaused,
};
use findsyoujobs_cdp::{CdpError, Client, Event};
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{OnceCell, watch};
use url::form_urlencoded;

use super::BrowserError;

/// The requests that 1 Chrome did not send.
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
    text: Mutex<Option<String>>,
    refused: watch::Sender<String>,
    judges: OnceCell<()>,
}

impl Gate {
    pub async fn hold_back(
        self: &Arc<Self>,
        client: &Client,
        text: &str,
    ) -> Result<HeldBack, CdpError> {
        let refused = self.refused.subscribe();
        self.hold(Some(text.to_lowercase()));
        let judge = async || {
            let events = client.events()?;
            tokio::spawn(Arc::clone(self).judge(client.clone(), events));
            Ok::<_, CdpError>(())
        };
        self.judges.get_or_try_init(judge).await?;
        client.call(None, &Enable {}).await?;
        Ok(HeldBack(refused))
    }

    pub async fn hold_nothing_back(&self, client: &Client) -> Result<(), CdpError> {
        self.hold(None);
        if self.judges.initialized() {
            client.call(None, &Disable {}).await?;
        }
        Ok(())
    }

    fn hold(&self, text: Option<String>) {
        *self.text.lock().unwrap_or_else(PoisonError::into_inner) = text;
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
            let answered = if self.holds(&paused) {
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

    fn holds(&self, paused: &RequestPaused) -> bool {
        let text = self.text.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(text) = text.as_deref() else {
            return false;
        };
        let request = &paused.request;
        let only_reads = matches!(request.method.as_str(), "GET" | "HEAD" | "OPTIONS");
        let in_body = || body(request).is_none_or(|body| says(&body, text));
        let in_address = || says(request.url.as_bytes(), text);
        !only_reads && in_body() || paused.resource_type == "Document" && in_address()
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

/// Whether `sent` holds `text`, which is in lower case, as it is or as a form writes it in an address.
fn says(sent: &[u8], text: &str) -> bool {
    let holds = |words: &str| words.to_lowercase().contains(text);
    holds(&String::from_utf8_lossy(sent))
        || form_urlencoded::parse(sent).any(|(name, value)| holds(&name) || holds(&value))
}
