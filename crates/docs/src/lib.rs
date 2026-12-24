//! Reads a candidate's resume file into markdown, and checks the result for what a recruiter would
//! miss.
//!
//! Every file counts as hostile. The limits are in [`import`].

mod check;
mod error;
mod limits;
mod markdown;
mod sniff;
mod text;

use serde::Serialize;

pub use check::{Warning, WarningCode, check};
pub use error::ImportError;
pub use limits::MAX_TEXT_BYTES;
use limits::{MAX_FILE_BYTES, MAX_TIME, at_most};
use sniff::Content;

/// The kind of file a resume came from. The file's content decides it. Its name only tells
/// markdown from plain text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "ResumeFormat")
)]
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
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "ImportedResume")
)]
pub struct Imported {
    pub markdown: String,
    pub format: Format,
    pub warnings: Vec<Warning>,
}

/// Imports a resume file on a blocking thread, so the caller's thread stays free.
///
/// It takes at most 20 MB and 1 million bytes of text, and gives up after 10 s.
#[expect(
    clippy::disallowed_methods,
    reason = "the wait is on the parse, and the 10 s limit of R4.2 ends an import that a hostile file holds up"
)]
pub async fn import(bytes: Vec<u8>, filename: &str) -> Result<Imported, ImportError> {
    let filename = filename.to_owned();
    let work = tokio::task::spawn_blocking(move || read(bytes, &filename));
    match tokio::time::timeout(MAX_TIME, work).await {
        Ok(Ok(imported)) => imported,
        Ok(Err(_stopped)) => Err(ImportError::DocUnreadable),
        Err(_elapsed) => Err(ImportError::DocTimedOut),
    }
}

fn read(bytes: Vec<u8>, filename: &str) -> Result<Imported, ImportError> {
    if bytes.is_empty() {
        return Err(ImportError::DocEmpty);
    }
    at_most(MAX_FILE_BYTES, bytes.len(), ImportError::DocTooLarge)?;
    let (format, blocks) = match sniff::content(bytes, filename)? {
        Content::Text(text) => (Format::Txt, text::blocks(&text)),
        Content::Markdown(text) => return imported(Format::Md, text),
    };
    imported(format, markdown::render(&blocks))
}

fn imported(format: Format, markdown: String) -> Result<Imported, ImportError> {
    if markdown.trim().is_empty() {
        return Err(ImportError::DocNoText);
    }
    at_most(MAX_TEXT_BYTES, markdown.len(), ImportError::DocTooLarge)?;
    let warnings = check(&markdown);
    Ok(Imported {
        markdown,
        format,
        warnings,
    })
}
