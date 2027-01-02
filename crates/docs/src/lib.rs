//! Reads a candidate's resume file into markdown, checks the result for what a recruiter would miss,
//! builds a resume for 1 job out of its lines, and draws a resume as a page.
//!
//! Every file counts as hostile. The limits are in [`import`].

mod archive;
mod check;
mod document;
mod docx;
mod error;
mod limits;
mod markdown;
mod odt;
mod page;
mod pdf;
mod sniff;
mod tailor;
mod text;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use serde::Serialize;

pub use check::{Warning, WarningCode, check};
pub use error::ImportError;
pub use limits::MAX_TEXT_BYTES;
use limits::{Deadline, MAX_FILE_BYTES, MAX_TIME, at_most};
pub use page::{html, page};
use sniff::Content;
pub use tailor::{
    About, Changes, Degree, Entry, Finding, FindingCode, Level, Master, Pick, Shortened, about,
    changes, name,
};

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

#[cfg(all(panic = "abort", not(kani)))]
compile_error!("the importer contains a parser's panic, so the app has to unwind");

/// Imports a resume file on a blocking thread, so the caller's thread stays free.
///
/// It takes at most 20 MB and 1 million bytes of text, unpacks at most 40 MiB from 1 part of
/// the file, and gives up after 10 s.
#[expect(
    clippy::disallowed_methods,
    reason = "the wait is on the parse, and the 10 s limit of R4.2 ends an import that a hostile file holds up"
)]
pub async fn import(bytes: Vec<u8>, filename: &str) -> Result<Imported, ImportError> {
    let filename = filename.to_owned();
    let work = tokio::task::spawn_blocking(move || import_within(bytes, &filename, MAX_TIME));
    match tokio::time::timeout(MAX_TIME, work).await {
        Ok(Ok(imported)) => imported,
        Ok(Err(_stopped)) => Err(ImportError::DocUnreadable),
        Err(_late) => Err(ImportError::DocTimedOut),
    }
}

/// Imports a resume file on the caller's thread, in at most `time`. A file that makes a parser
/// panic is unreadable.
pub fn import_within(
    bytes: Vec<u8>,
    filename: &str,
    time: Duration,
) -> Result<Imported, ImportError> {
    let deadline = Deadline::after(time);
    let read = catch_unwind(AssertUnwindSafe(|| read(bytes, filename, &deadline)));
    read.unwrap_or(Err(ImportError::DocUnreadable))
}

fn read(bytes: Vec<u8>, filename: &str, deadline: &Deadline) -> Result<Imported, ImportError> {
    if bytes.is_empty() {
        return Err(ImportError::DocEmpty);
    }
    at_most(MAX_FILE_BYTES, bytes.len(), ImportError::DocTooLarge)?;
    let mut unread_page = false;
    let (format, blocks) = match sniff::content(bytes, filename)? {
        Content::Pdf(bytes) => {
            let read = pdf::read(bytes, deadline)?;
            unread_page = read.unread_page;
            (Format::Pdf, read.blocks)
        }
        Content::Docx(archive) => (Format::Docx, docx::read(archive, deadline)?),
        Content::Odt(archive) => (Format::Odt, odt::read(archive, deadline)?),
        Content::Text(text) => (Format::Txt, text::blocks(&text)),
        Content::Markdown(text) => return imported(Format::Md, text, false),
    };
    imported(format, markdown::render(&blocks), unread_page)
}

fn imported(format: Format, markdown: String, unread_page: bool) -> Result<Imported, ImportError> {
    if markdown.trim().is_empty() {
        return Err(ImportError::DocNoText);
    }
    at_most(MAX_TEXT_BYTES, markdown.len(), ImportError::DocTooLarge)?;
    let mut warnings = check(&markdown);
    if unread_page {
        warnings.push(Warning {
            code: WarningCode::Unreadable,
            line: None,
        });
    }
    Ok(Imported {
        markdown,
        format,
        warnings,
    })
}
