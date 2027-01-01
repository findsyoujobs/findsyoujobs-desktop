use std::fmt;
use std::path::PathBuf;

use findsyoujobs_cdp::page::PageError;

/// Why the browser did not do what the app asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserError {
    /// Google Chrome is at none of the places its installer uses.
    Missing { looked_at: Vec<PathBuf> },
    /// Chrome answered, and the app needs a newer one.
    TooOld { version: String },
    /// Another Chrome runs on the profile's folder.
    ProfileInUse,
    /// Chrome ended before its first answer, or did not start.
    LaunchFailed { reason: String },
    /// Chrome gave no answer since the app first started it, `waited_ms` before.
    NoAnswer { waited_ms: i64 },
    /// Chrome can't show sites the identity that the app asked for.
    IdentityNotApplied { reason: String },
    /// The work did not end in time.
    Deadline,
    /// The tab had ended before the work's turn came, and Chrome still ran.
    PageClosed,
    /// Chrome or the page refused or failed the act.
    Page(PageError),
}

impl BrowserError {
    /// The failure's name, as `coding-agent/specs/09-browser.md` section 5.2 lists it.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Missing { .. } => "browser_missing",
            Self::TooOld { .. } => "browser_too_old",
            Self::ProfileInUse => "profile_in_use",
            Self::LaunchFailed { .. } => "launch_failed",
            Self::IdentityNotApplied { .. } => "identity_not_applied",
            Self::Deadline | Self::NoAnswer { .. } => "deadline",
            Self::PageClosed => "page_closed",
            Self::Page(error) => error.code(),
        }
    }
}

impl fmt::Display for BrowserError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { looked_at } => write!(formatter, "{}: {looked_at:?}", self.code()),
            Self::TooOld { version } => write!(formatter, "{}: {version}", self.code()),
            Self::LaunchFailed { reason } | Self::IdentityNotApplied { reason } => {
                write!(formatter, "{}: {reason}", self.code())
            }
            Self::NoAnswer { waited_ms } => write!(
                formatter,
                "{}: Chrome gave no answer in the {} s since its first start",
                self.code(),
                waited_ms / 1000
            ),
            Self::ProfileInUse | Self::Deadline | Self::PageClosed => {
                formatter.write_str(self.code())
            }
            Self::Page(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for BrowserError {}

impl<T: Into<PageError>> From<T> for BrowserError {
    fn from(error: T) -> Self {
        Self::Page(error.into())
    }
}
