use tokio::sync::MutexGuard;

use super::{Page, PageError, Point};
use crate::commands::input::{DispatchKeyEvent, DispatchMouseEvent, MouseAction};

/// Whose input the page takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Driver {
    #[default]
    App,
    Candidate,
    /// Nobody's, until the app has read what the candidate left ([`Page::handed_back`]).
    HandedBack,
}

/// 1 move of the candidate's mouse, wheel or keyboard, where the page draws it.
#[derive(Clone, Debug, PartialEq)]
pub enum Hand {
    Mouse {
        action: MouseAction,
        x: f64,
        y: f64,
        /// Whether the left button is down. No other button goes to the page.
        held: bool,
        clicks: u8,
    },
    Wheel {
        x: f64,
        y: f64,
        across: f64,
        down: f64,
    },
    Key {
        down: bool,
        key: String,
        code: String,
        key_code: u8,
        text: Option<String>,
        shift: bool,
    },
}

const SHIFT: u8 = 8;

impl Page {
    /// Gives the page to the candidate, once the input that the app sends now has ended. From then on
    /// each input of the app fails with `taken_over`, and its reads go on.
    pub async fn take_control(&self) -> Result<(), PageError> {
        let _input = self.0.input.lock().await;
        self.documents()?;
        self.driven_by(Driver::Candidate);
        Ok(())
    }

    /// Takes the page from the candidate. The app sends nothing before it calls [`Page::handed_back`].
    pub async fn hand_back(&self) -> Result<(), PageError> {
        let _input = self.0.input.lock().await;
        if self.driver() == Driver::Candidate {
            self.driven_by(Driver::HandedBack);
        }
        Ok(())
    }

    pub fn driver(&self) -> Driver {
        self.0.state.borrow().driver
    }

    /// Ends once the candidate has taken the page.
    pub async fn taken(&self) -> Result<(), PageError> {
        self.until(|state| (state.driver != Driver::App).then_some(()))
            .await
    }

    /// Ends once the candidate has given the page back, and lets the app's input through again.
    pub async fn handed_back(&self) -> Result<(), PageError> {
        self.until(|state| (state.driver != Driver::Candidate).then_some(()))
            .await?;
        self.driven_by(Driver::App);
        Ok(())
    }

    /// Sends the candidate's own input to the page as trusted input.
    pub async fn forward(&self, hand: &Hand) -> Result<(), PageError> {
        let _input = self.0.input.lock().await;
        if self.driver() != Driver::Candidate {
            return Err(PageError::NotInControl);
        }
        match *hand {
            Hand::Mouse {
                action,
                x,
                y,
                held,
                clicks,
            } => {
                let event = DispatchMouseEvent::by_hand(action, (x, y), held, clicks);
                self.call(&event).await?;
                self.mouse_is_at(Point { x, y });
            }
            Hand::Wheel { x, y, across, down } => {
                let event = DispatchMouseEvent::wheel((x, y), across, down);
                self.call(&event).await?;
            }
            Hand::Key {
                down,
                ref key,
                ref code,
                key_code,
                ref text,
                shift,
            } => {
                let event = DispatchKeyEvent {
                    action: if down { "keyDown" } else { "keyUp" },
                    key: key.clone(),
                    code: code.clone(),
                    windows_virtual_key_code: key_code,
                    text: text.clone(),
                    modifiers: if shift { SHIFT } else { 0 },
                };
                self.call(&event).await?;
            }
        }
        Ok(())
    }

    /// The app's turn to send input. The candidate takes control only between 2 of them.
    pub(super) async fn input(&self) -> Result<MutexGuard<'_, ()>, PageError> {
        let input = self.0.input.lock().await;
        match self.driver() {
            Driver::App => Ok(input),
            Driver::Candidate | Driver::HandedBack => Err(PageError::TakenOver),
        }
    }

    fn driven_by(&self, driver: Driver) {
        self.0.state.send_modify(|state| state.driver = driver);
    }
}
