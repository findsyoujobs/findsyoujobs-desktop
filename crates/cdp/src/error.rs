use std::fmt;

/// Why a call to Chrome failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CdpError {
    /// The method is on the denylist. Nothing was written to the pipe.
    Denied { method: &'static str },
    /// The params are not JSON. Nothing was written to the pipe.
    BadParams { method: &'static str, cause: String },
    /// The pipe closed. Chrome crashed, exited or was killed.
    BrowserCrashed { cause: String },
    /// Chrome sent bytes that are no CDP message. No call can trust the pipe after them.
    BadMessage { cause: String },
    /// The renderer of the session's tab crashed.
    TargetCrashed,
    /// The session ended: its tab closed, or something detached from it.
    TargetDetached,
    /// The session's target is gone.
    TargetDestroyed,
    /// Chrome answered the call with an error.
    Refused {
        method: &'static str,
        code: i64,
        message: String,
    },
    /// Chrome's result does not have the shape the method's reply type names.
    BadReply { method: &'static str, cause: String },
    /// The evaluated expression threw.
    Threw { thrown: String },
    /// The evaluated expression gave a value JSON can't hold, such as `NaN`.
    NotJson { value: String },
    /// The evaluated expression gave a plain value where the app needs an object.
    NotAnObject { value: String },
    /// The app fell behind Chrome's events, so it no longer knows what the page shows.
    EventsLost { missed: u64 },
}

impl fmt::Display for CdpError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Denied { method } => write!(formatter, "denied: {method} is on the denylist"),
            Self::BadParams { method, cause } => write!(formatter, "bad_params: {method}: {cause}"),
            Self::BrowserCrashed { cause } => write!(formatter, "browser_crashed: {cause}"),
            Self::BadMessage { cause } => write!(formatter, "bad_message: {cause}"),
            Self::TargetCrashed => formatter.write_str("target_crashed"),
            Self::TargetDetached => formatter.write_str("target_detached"),
            Self::TargetDestroyed => formatter.write_str("target_destroyed"),
            Self::Refused {
                method,
                code,
                message,
            } => write!(formatter, "refused: {method}: {message} ({code})"),
            Self::BadReply { method, cause } => write!(formatter, "bad_reply: {method}: {cause}"),
            Self::Threw { thrown } => write!(formatter, "threw: {thrown}"),
            Self::NotJson { value } => write!(formatter, "not_json: {value}"),
            Self::NotAnObject { value } => write!(formatter, "not_an_object: {value}"),
            Self::EventsLost { missed } => write!(formatter, "events_lost: {missed}"),
        }
    }
}

impl std::error::Error for CdpError {}
