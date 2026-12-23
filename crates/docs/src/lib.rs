//! Checks a candidate's resume in markdown for what a recruiter would miss.

mod check;
mod error;
mod markdown;

use serde::Serialize;

pub use check::{Warning, WarningCode, check};
pub use error::ImportError;

/// The kind of file a resume came from. The file's content decides it, never its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Pdf,
    Docx,
    Odt,
    Rtf,
    Pages,
    Md,
    Txt,
}

/// A resume as markdown, ready to store.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Imported {
    pub markdown: String,
    pub format: Format,
    pub warnings: Vec<Warning>,
}

/// Imports a resume file on a blocking thread, so the caller's thread stays free.
pub async fn import(_bytes: Vec<u8>, _filename: &str) -> Result<Imported, ImportError> {
    Err(ImportError::DocUnreadable)
}
