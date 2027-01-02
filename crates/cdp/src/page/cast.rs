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
    /// the whole page Chrome stretches the view and casts that too, at times with the size of the true view beside
    /// it. So this leaves out each picture that has the shape of the whole page.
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
            let picture = decoded(Base64File { data: frame.data })?;
            let whole = *page.0.whole.lock().unwrap_or_else(PoisonError::into_inner);
            let is_whole = whole
                .zip(size_of(&picture))
                .is_some_and(|(shape, (width, height))| (width - shape * height).abs() <= 1.0);
            if !is_whole {
                return Ok(picture);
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

/// The width and the height that a JPEG has in the header of its frame.
fn size_of(jpeg: &[u8]) -> Option<(f64, f64)> {
    let mut at = 2;
    loop {
        let &[_, marker, long, length, _, high, tall, far, wide] =
            jpeg.get(at..)?.first_chunk::<9>()?;
        if matches!(marker, 0xc0..=0xc3) {
            let [width, height] = [[far, wide], [high, tall]].map(u16::from_be_bytes);
            return Some((width.into(), height.into()));
        }
        at += 2 + usize::from(u16::from_be_bytes([long, length]));
    }
}
