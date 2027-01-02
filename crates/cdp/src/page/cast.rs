use std::cmp::Reverse;
use std::convert::Infallible;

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
    widest: u32,
    highest: u32,
    /// The size of the last picture that [`Cast::next`] gave.
    size: Option<Size>,
}

/// The width of a picture and its height, where the lower of 2 equally wide ones is the larger size.
type Size = (u16, Reverse<u16>);

impl Page {
    /// Starts to picture the page, no wider and no higher than this many pixels.
    pub async fn cast(&self, width: u32, height: u32) -> Result<Cast, PageError> {
        let events = self.0.client.events()?;
        self.call(&StartScreencast::new(width, height)).await?;
        Ok(Cast {
            page: self.clone(),
            events,
            taken: None,
            widest: width,
            highest: height,
            size: None,
        })
    }
}

impl Cast {
    /// The next picture of the view. A call that is dropped halfway loses none. For a picture of the whole page
    /// Chrome stretches the view for a moment and casts that too, narrower or taller than the view itself. The view
    /// keeps its size, so this leaves such a picture out. It also leaves out a picture that is larger than this cast
    /// asked for, because Chrome may still send 1 of the cast before it.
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
            let size = size_of(&picture);
            let fits = size.is_none_or(|(wide, Reverse(high))| {
                u32::from(wide) <= self.widest && u32::from(high) <= self.highest
            });
            if fits && size >= self.size {
                self.size = size;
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

/// The size that a JPEG has in the header of its frame.
fn size_of(jpeg: &[u8]) -> Option<Size> {
    let mut at = 2;
    loop {
        let &[_, marker, long, length, _, high, tall, far, wide] =
            jpeg.get(at..)?.first_chunk::<9>()?;
        if matches!(marker, 0xc0..=0xc3) {
            let [width, height] = [[far, wide], [high, tall]].map(u16::from_be_bytes);
            return Some((width, Reverse(height)));
        }
        at += 2 + usize::from(u16::from_be_bytes([long, length]));
    }
}
