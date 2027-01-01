use std::fmt;
use std::path::PathBuf;

use crate::error::CdpError;

/// Why a call on a [`Page`](super::Page) failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageError {
    /// Chrome or the page's tab failed, or answered what the app cannot use.
    Cdp(CdpError),
    /// No server has the name in the URL.
    Dns { url: String },
    /// The server's certificate or its encryption is no good.
    Tls { url: String, reason: String },
    /// The server answered with an error status.
    HttpStatus { url: String, status: u16 },
    /// The document did not arrive, for a reason Chrome names.
    LoadFailed { url: String, reason: String },
    /// The URL is a file to download, and the page stayed where it was.
    DownloadRefused { url: String },
    /// No node of the page matches.
    SelectorMissing { selector: String },
    /// More than 1 node of the page matches, and the app never guesses which 1 is meant.
    SelectorAmbiguous { selector: String, found: usize },
    /// The page moved on or took the node out, before or during the act.
    NodeGone { cause: String },
    /// The node is drawn nowhere, so no mouse can reach it. Nothing was sent.
    TargetHidden,
    /// The node is disabled or read-only. Nothing was sent.
    TargetDisabled,
    /// Another element covers the node. Nothing was pressed.
    ClickBlocked { by: String },
    /// The press went out, and no trusted click reached the node.
    ClickNotReceived,
    /// The files were dropped, and no trusted drop reached the node.
    DropNotReceived,
    /// The node is another kind of field than the act needs. Nothing was sent.
    WrongField { wanted: &'static str, found: String },
    /// The text has a line break, and the field holds 1 line. Nothing was typed.
    LineBreakRefused,
    /// The field takes a date or a time, and the text is not in its format, such as `2026-12-25`.
    /// Nothing was typed.
    FormatRefused { kind: String },
    /// The select has no such option that can be chosen. Nothing was sent.
    OptionMissing { label: String, offered: Vec<String> },
    /// The app cannot read this file. Nothing was sent.
    FileMissing { path: PathBuf, reason: String },
    /// The file input takes other kinds of file. Nothing was sent.
    FileTypeRefused { file: String, accept: String },
    /// The field holds something other than what the app put there.
    ValueChanged { read: String },
    /// The page marks the field as wrong.
    FieldInvalid { message: String },
    /// A site keeps cookies that the app removed.
    CookiesStay { left: usize },
    /// With the mouse on the node, the app took the click back or the page gave the node away. Nothing was
    /// pressed. Or the page gave the node away between 2 keys, and no key went anywhere else.
    HeldBack,
    /// The candidate has the page, so the app sends nothing.
    TakenOver,
    /// The candidate's input came while the page was not theirs. Nothing was sent.
    NotInControl,
}

impl PageError {
    /// The failure's name, as the app keeps it and translates it.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Cdp(CdpError::BrowserCrashed { .. }) => "browser_crashed",
            Self::Cdp(CdpError::TargetCrashed) => "page_crashed",
            Self::Cdp(CdpError::TargetDetached | CdpError::TargetDestroyed) => "window_closed",
            Self::Cdp(_) => "browser_failed",
            Self::Dns { .. } => "dns",
            Self::Tls { .. } => "tls",
            Self::HttpStatus { .. } => "http_status",
            Self::LoadFailed { .. } => "load_failed",
            Self::DownloadRefused { .. } => "download_refused",
            Self::SelectorMissing { .. } => "selector_missing",
            Self::SelectorAmbiguous { .. } => "selector_ambiguous",
            Self::NodeGone { .. } => "node_gone",
            Self::TargetHidden => "target_hidden",
            Self::TargetDisabled => "target_disabled",
            Self::ClickBlocked { .. } => "click_blocked",
            Self::ClickNotReceived => "click_not_received",
            Self::DropNotReceived => "drop_not_received",
            Self::WrongField { .. } => "wrong_field",
            Self::LineBreakRefused => "line_break_refused",
            Self::FormatRefused { .. } => "format_refused",
            Self::OptionMissing { .. } => "option_missing",
            Self::FileMissing { .. } => "file_missing",
            Self::FileTypeRefused { .. } => "file_type_refused",
            Self::ValueChanged { .. } => "value_changed",
            Self::FieldInvalid { .. } => "field_invalid",
            Self::CookiesStay { .. } => "cookies_stay",
            Self::HeldBack => "held_back",
            Self::TakenOver => "taken_over",
            Self::NotInControl => "not_in_control",
        }
    }
}

/// It never repeats what a field holds, because that can be a password.
impl fmt::Display for PageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.code())?;
        match self {
            Self::Cdp(error) => write!(formatter, ": {error}"),
            Self::Dns { url } | Self::DownloadRefused { url } => write!(formatter, ": {url}"),
            Self::Tls { url, reason } | Self::LoadFailed { url, reason } => {
                write!(formatter, ": {url}: {reason}")
            }
            Self::HttpStatus { url, status } => write!(formatter, ": {url}: {status}"),
            Self::SelectorMissing { selector } => write!(formatter, ": {selector}"),
            Self::SelectorAmbiguous { selector, found } => {
                write!(formatter, ": {selector} matches {found} nodes")
            }
            Self::NodeGone { cause } => write!(formatter, ": {cause}"),
            Self::ClickBlocked { by } => write!(formatter, ": {by} covers it"),
            Self::WrongField { wanted, found } => {
                write!(formatter, ": wanted {wanted}, found {found}")
            }
            Self::FormatRefused { kind } => write!(formatter, ": the field takes a {kind}"),
            Self::OptionMissing { label, offered } => {
                write!(formatter, ": {label:?} is not in {offered:?}")
            }
            Self::FileMissing { path, reason } => {
                write!(formatter, ": {}: {reason}", path.display())
            }
            Self::FileTypeRefused { file, accept } => {
                write!(formatter, ": {file} is not one of {accept}")
            }
            Self::ValueChanged { read } => {
                write!(
                    formatter,
                    ": the field reads {} characters",
                    read.chars().count()
                )
            }
            Self::FieldInvalid { message } => write!(formatter, ": {message}"),
            Self::CookiesStay { left } => write!(formatter, ": {left} are left"),
            Self::TargetHidden
            | Self::TargetDisabled
            | Self::ClickNotReceived
            | Self::DropNotReceived
            | Self::LineBreakRefused
            | Self::HeldBack
            | Self::TakenOver
            | Self::NotInControl => Ok(()),
        }
    }
}

impl std::error::Error for PageError {}

impl From<CdpError> for PageError {
    fn from(error: CdpError) -> Self {
        Self::Cdp(error)
    }
}
