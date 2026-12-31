//! What a site reads of the app's Chrome (`coding-agent/specs/09-browser.md`, R9.3).

/// The largest window that the app gives a page, in CSS pixels.
const WINDOW: (u32, u32) = (1440, 900);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Identity {
    /// Chrome's own headless launch, which says so.
    Headless,
    /// The Chrome that the candidate uses, in a window on their main display. The app shows it only after a site refused
    /// the headless one.
    Chrome,
}

/// The candidate's main display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// Its size, in its own pixels.
    pub width: u32,
    pub height: u32,
    /// How many of its own pixels make 1 CSS pixel.
    pub scale: f64,
}

impl Screen {
    /// The flags that make a headless Chrome say what a Chrome with a window on this display says.
    pub(super) fn flags(&self, user_agent: &str) -> Vec<String> {
        let Self {
            width,
            height,
            scale,
        } = *self;
        let fits = |most: u32, pixels: u32| most.min((f64::from(pixels) / scale) as u32);
        vec![
            format!("--user-agent={user_agent}"),
            "--disable-blink-features=AutomationControlled".into(),
            format!("--screen-info={{0,0 {width}x{height} devicePixelRatio={scale}}}"),
            format!(
                "--window-size={},{}",
                fits(WINDOW.0, width),
                fits(WINDOW.1, height)
            ),
        ]
    }
}
