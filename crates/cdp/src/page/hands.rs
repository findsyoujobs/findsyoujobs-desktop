use serde::Deserialize;
use tokio::sync::MutexGuard;

use super::{Page, PageError, Point, parsed};
use crate::CdpError;
use crate::commands::input::{DispatchKeyEvent, DispatchMouseEvent, InsertText, MouseAction};

/// Whose input the page takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Driver {
    #[default]
    App,
    Candidate,
    /// Nobody's, until the app has read what the candidate left ([`Page::handed_back`]).
    HandedBack,
}

/// What the candidate's hand does on the page. `x` and `y` go from 0 to 1 across what the page shows.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Hand {
    Mouse {
        action: MouseAction,
        x: f64,
        y: f64,
        /// Whether the left button is down. No other button goes to the page.
        held: bool,
        /// How many pixels down the wheel turns.
        wheel: f64,
    },
    /// Presses or lifts a key, by its names in the browser's own events.
    Key {
        down: bool,
        key: String,
        code: String,
        key_code: u8,
    },
    /// Writes a text at once, as a paste does.
    Text { text: String },
}

impl Page {
    /// Gives the page to the candidate. From then on each input of the app fails with `taken_over`.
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

    /// Whether the candidate ever pressed the mouse or a key on the page, or pasted there. No later hand back takes it
    /// away.
    pub fn has_candidates_press(&self) -> bool {
        self.0.state.borrow().has_candidates_press
    }

    /// Ends once the candidate has taken the page.
    pub async fn taken(&self) -> Result<(), PageError> {
        self.until(|state| (state.driver != Driver::App).then_some(()))
            .await
    }

    /// Ends once the candidate has pressed the mouse or a key or pasted, or no longer has the page.
    pub async fn pressed_or_back(&self) -> Result<(), PageError> {
        self.until(|state| {
            let is_over = state.has_candidates_press || state.driver != Driver::Candidate;
            is_over.then_some(())
        })
        .await
    }

    /// Ends once the candidate has had the page and gave it back, and lets the app's input through again.
    pub async fn handed_back(&self) -> Result<(), PageError> {
        self.taken().await?;
        self.until(|state| (state.driver != Driver::Candidate).then_some(()))
            .await?;
        self.driven_by(Driver::App);
        Ok(())
    }

    /// Sends the candidate's own input to the page as trusted input, the oldest first. An input that closes
    /// the window has arrived, and the ones after it have nowhere to go.
    pub async fn forward(&self, hands: &[Hand]) -> Result<(), PageError> {
        let _input = self.0.input.lock().await;
        if self.driver() != Driver::Candidate {
            return Err(PageError::NotInControl);
        }
        let size: Point = parsed(self.read("({ x: innerWidth, y: innerHeight })").await?)?;
        for hand in hands {
            match self.pass_on(hand.clone(), size).await {
                Err(PageError::Cdp(CdpError::TargetDetached | CdpError::TargetDestroyed)) => break,
                sent => sent?,
            }
        }
        Ok(())
    }

    async fn pass_on(&self, hand: Hand, size: Point) -> Result<(), PageError> {
        let presses = match &hand {
            Hand::Mouse { action, .. } => *action == MouseAction::Press,
            Hand::Key { down, .. } => *down,
            Hand::Text { .. } => true,
        };
        self.0.state.send_modify(|state| {
            state.has_candidates_press |= presses;
            state.traffic.stir();
        });
        match hand {
            Hand::Mouse {
                action,
                x,
                y,
                held,
                wheel,
            } => {
                let (x, y) = (x * size.x, y * size.y);
                let mut event = DispatchMouseEvent::new(action, x, y);
                event.buttons |= u8::from(held);
                event.delta_y = wheel;
                self.call(&event).await?;
                self.mouse_is_at(Point { x, y });
            }
            Hand::Key {
                down,
                key,
                code,
                key_code,
            } => {
                let text = if key == "Enter" { "\r" } else { &key };
                let is_text = down && text.chars().count() == 1;
                let event = DispatchKeyEvent {
                    action: if down { "keyDown" } else { "keyUp" },
                    text: is_text.then(|| text.to_owned()),
                    key,
                    code,
                    windows_virtual_key_code: key_code,
                };
                self.call(&event).await?;
            }
            Hand::Text { text } => {
                self.call(&InsertText { text }).await?;
            }
        }
        Ok(())
    }

    pub(super) async fn input(&self) -> Result<MutexGuard<'_, ()>, PageError> {
        let input = self.0.input.lock().await;
        let is_apps = self.driver() == Driver::App;
        is_apps.then_some(input).ok_or(PageError::TakenOver)
    }

    fn driven_by(&self, driver: Driver) {
        self.0.state.send_modify(|state| {
            state.driver = driver;
            state.traffic.learns = false;
        });
    }
}
