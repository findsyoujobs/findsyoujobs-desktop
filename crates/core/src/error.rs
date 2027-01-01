use std::fmt;

use findsyoujobs_sources::http::{NoChrome, SourceError};
use findsyoujobs_store::StoreError;
use serde::{Deserialize, Serialize};

/// Why an action failed. The UI shows the translation of `error.<code>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    UnknownAction,
    InvalidInput,
    InvalidOutput,
    ActionPanicked,
    LinkRefused,
    LinkNotOpened,
    FolderNotOpened,
    UnknownKind,
    NoLane,
    UnknownOperation,
    NotRetryable,
    RetryFromSurface,
    RunPanicked,
    CancelForced,
    DatabaseTooNew,
    DatabaseUnreadable,
    DataFolderUnwritable,
    BackupFailed,
    MigrationFailed,
    StorePanicked,
    StoreFailed,
    AuthFailed,
    KeyLimit,
    CreditsOut,
    RefusedContent,
    QuotaExceeded,
    ExtraUsageOff,
    Paused,
    RateLimited,
    ProviderError,
    Timeout,
    EmptyReply,
    Network,
    ReplyCut,
    ReplyTooLarge,
    ModelUnavailable,
    BadRequest,
    UnknownReply,
    Cancelled,
    NoModel,
    ProviderChanged,
    PriceReached,
    NoResume,
    AddressInvalid,
    KeyInvalid,
    KeyMissing,
    CliMissing,
    CliSignedOut,
    CliPaysPerCall,
    CliOverridden,
    CliStartedOnKey,
    CliUnsupported,
    KeychainUnavailable,
    ScoreUnparseable,
    PostingClosed,
    PostingEmpty,
    ResumeFlat,
    DocumentUnparseable,
    GateFailed,
    UnknownDocument,
    DocumentSuperseded,
    BrowserMissing,
    BrowserTooOld,
    BrowserFailed,
    BrowserTimedOut,
    PageClosed,
    FileNotWritten,
    TitlesUnparseable,
    NoTitle,
    DocFormatUnsupported,
    DocTooLarge,
    DocEmpty,
    DocNoText,
    DocUnreadable,
    DocUnsafe,
    DocPasswordProtected,
    DocTimedOut,
    TextNotUtf8,
    PagesNoPreview,
    PdfNoText,
    UnknownJob,
    BoardUnknown,
    BoardClosed,
    BoardUnreachable,
    BoardBusy,
    BoardUnreadable,
    BoardTimedOut,
    BoardRefused,
    BoardIncomplete,
    NoIdentity,
    NotAWebLink,
    AlreadyTracked,
    UnknownApplication,
    UnknownQuestion,
    NeedsAnswer,
    AnswerNotOffered,
    FileNeeded,
    NameNeeded,
    AccountNeeded,
    CaptchaShown,
    EmailCodeNeeded,
    FormNotFound,
    FormStuck,
    BannerStays,
    FieldNotFilled,
    UploadUnfinished,
    SubmitRefused,
    SubmitUnconfirmed,
    StoppedBeforeSubmit,
    RequestHeldBack,
    AlreadySent,
    FormOnItsWay,
    ApplicationRejected,
    NoLink,
    ResumeNotWritten,
    AnswersUnparseable,
    MailOff,
    NoMailbox,
    MailRefused,
    MailDenied,
    MailAppRefused,
    MailUnregistered,
    MailUnreachable,
    MailUnreadable,
    MailTimeout,
    MailUnparseable,
    MailGone,
    MailMoved,
    UnknownMail,
    EmailInvalid,
    PhoneInvalid,
    UnknownChat,
    AgentUnparseable,
    TooManyCalls,
    TurnStopped,
    OnlyTheUser,
    AutopilotOff,
    NoSending,
    ReadOnly,
    NoPage,
    NoClick,
    NoChoose,
    NoType,
    NoUpload,
    ElementExpired,
    PeopleOff,
    PeopleSignedOut,
    PeopleCheckpoint,
    PeoplePaused,
    PersonGone,
    SiteChanged,
    AskIsOut,
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

/// A failure that crosses to the UI. `detail` is for the log. A screen shows it only when the reason is
/// in the build of the app, so that the user can pass it on.
///
/// Only [`CoreError::new`] builds one, so every detail is cut to 200 characters:
///
/// ```compile_fail
/// use findsyoujobs_core::error::{CoreError, ErrorCode};
///
/// CoreError { code: ErrorCode::InvalidInput, detail: "x".repeat(100_000) };
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CoreError {
    code: ErrorCode,
    detail: String,
}

pub(crate) const DETAIL_LIMIT: usize = 200;

impl CoreError {
    pub fn code(&self) -> ErrorCode {
        self.code
    }

    pub fn detail(&self) -> &str {
        &self.detail
    }

    /// Keeps the first 200 characters of a longer detail, so a detail never echoes a long name whole.
    pub fn new(code: ErrorCode, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        let detail = match detail.char_indices().nth(DETAIL_LIMIT) {
            Some((end, _)) => format!(
                "{}... (cut from {} characters)",
                &detail[..end],
                detail.chars().count()
            ),
            None => detail,
        };
        Self { code, detail }
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: {}", self.code, self.detail)
    }
}

impl std::error::Error for CoreError {}

impl From<StoreError> for CoreError {
    fn from(error: StoreError) -> Self {
        let code = match error {
            StoreError::TooNew { .. } => ErrorCode::DatabaseTooNew,
            StoreError::Unreadable { .. } => ErrorCode::DatabaseUnreadable,
            StoreError::FolderUnwritable { .. } => ErrorCode::DataFolderUnwritable,
            StoreError::BackupFailed { .. } => ErrorCode::BackupFailed,
            StoreError::MigrationFailed { .. } => ErrorCode::MigrationFailed,
            StoreError::NoLane { .. } => ErrorCode::NoLane,
            StoreError::Panicked(_) => ErrorCode::StorePanicked,
            StoreError::Sqlite(_) => ErrorCode::StoreFailed,
            StoreError::Refused(reason) => {
                return match reason.downcast::<Self>() {
                    Ok(refused) => *refused,
                    Err(reason) => Self::new(ErrorCode::StoreFailed, reason.to_string()),
                };
            }
        };
        Self::new(code, error.to_string())
    }
}

/// A write that fails with it changes nothing.
impl From<CoreError> for StoreError {
    fn from(refused: CoreError) -> Self {
        Self::Refused(Box::new(refused))
    }
}

impl From<SourceError> for CoreError {
    fn from(error: SourceError) -> Self {
        let code = match error {
            SourceError::BadUrl { .. } | SourceError::UnknownBoard { .. } => {
                ErrorCode::BoardUnknown
            }
            SourceError::BoardClosed { .. } => ErrorCode::BoardClosed,
            SourceError::PostingGone { .. } => ErrorCode::PostingClosed,
            SourceError::NotPublic { .. } | SourceError::Unreachable { .. } => {
                ErrorCode::BoardUnreachable
            }
            SourceError::Timeout { .. } => ErrorCode::BoardTimedOut,
            SourceError::Status {
                status: 401 | 403, ..
            } => ErrorCode::BoardRefused,
            SourceError::Incomplete { .. } => ErrorCode::BoardIncomplete,
            SourceError::RateLimited { .. } | SourceError::CoolingDown { .. } => {
                ErrorCode::BoardBusy
            }
            SourceError::NoChrome { why, .. } => match why {
                NoChrome::Missing => ErrorCode::BrowserMissing,
                NoChrome::TooOld => ErrorCode::BrowserTooOld,
                NoChrome::NotStarted => ErrorCode::BrowserFailed,
            },
            SourceError::TooManyRedirects { .. }
            | SourceError::TooLarge { .. }
            | SourceError::NotText { .. }
            | SourceError::Status { .. }
            | SourceError::BadReply { .. }
            | SourceError::NoneReadable { .. } => ErrorCode::BoardUnreadable,
        };
        Self::new(code, error.to_string())
    }
}
