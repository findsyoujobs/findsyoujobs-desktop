use std::convert::Infallible;
use std::sync::PoisonError;

use tokio::select;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;

use super::{Page, PageError, read::decoded};
use crate::client::Event;
use crate::commands::page::{
    Base64File, ScreencastFrame, ScreencastFrameAck, StartScreencast, StopScreencast,
};
use crate::error::CdpError;

/// Pictures of what a page shows, each as a JPEG: 1 at the start and 1 after each change. Ask for the
/// next at once, because Chrome drops every change that comes while 3 pictures wait.
pub struct Cast {
    page: Page,
    events: Receiver<Event>,
    taken: Option<i64>,
}

impl Page {
    /// Starts to picture the page, no wider and no higher than this many pixels.
    pub async fn cast(&self, width: u32, height: u32) -> Result<Cast, PageError> {
        let events = self.0.client.events()?;
        self.call(&StartScreencast::new(width, height)).await?;
        Ok(Cast {
            page: self.clone(),
            events,
            taken: None,
        })
    }
}

impl Cast {
    /// The next picture of what the window shows. A call that is dropped halfway loses none. For a picture of
    /// the whole page Chrome stretches the view, and it casts that view too, so this leaves that one out.
    pub async fn next(&mut self) -> Result<Vec<u8>, PageError> {
        let page = self.page.clone();
        loop {
            if let Some(session_id) = self.taken.take() {
                self.page.call(&ScreencastFrameAck { session_id }).await?;
            }
            let frame = select! {
                biased;
                frame = self.frame() => frame?,
                ended = page.until(|_| None::<Infallible>) => match ended? {},
            };
            self.taken = Some(frame.session_id);
            let stretched = *page
                .0
                .stretched
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if stretched != Some(frame.metadata.device_height) {
                return decoded(Base64File { data: frame.data });
            }
        }
    }

    /// Ends the pictures.
    pub async fn stop(self) -> Result<(), PageError> {
        self.page.call(&StopScreencast {}).await.map(drop)
    }

    async fn frame(&mut self) -> Result<ScreencastFrame, CdpError> {
        loop {
            match self.events.recv().await {
                Ok(event) if event.session.as_ref() == Some(&self.page.0.session) => {
                    if let Some(frame) = event.parse()? {
                        return Ok(frame);
                    }
                }
                Ok(_) => {}
                Err(RecvError::Lagged(missed)) => return Err(CdpError::EventsLost { missed }),
                Err(RecvError::Closed) => return Err(CdpError::TargetDestroyed),
            }
        }
    }
}
