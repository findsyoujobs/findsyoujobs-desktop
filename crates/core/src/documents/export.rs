//! A resume as a PDF file in the candidate's Downloads folder.

use std::fs::File;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use findsyoujobs_docs::{name, page};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::Serialize;

use super::{DocumentInput, found};
use crate::browser::{BrowserError, Paper, PdfOptions};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

const OPTIONS: PdfOptions = PdfOptions {
    paper: Paper::A4,
    margin_block_mm: 14.0,
    margin_inline_mm: 13.0,
};
const MOST_NAME_CHARACTERS: usize = 60;
const MOST_COPIES: u32 = 1_000;
/// What the PDF says of the program that made it.
const MAKERS: [&[u8]; 2] = [b"/Creator (", b"/Producer ("];

/// A file the app wrote for the candidate.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ExportedFile {
    /// Where it is, in full.
    pub path: String,
    pub filename: String,
}

/// Prints a tailored resume to a PDF and puts it in the Downloads folder. It replaces no file.
pub async fn pdf(ctx: Ctx, input: DocumentInput) -> Result<ExportedFile, CoreError> {
    let (document, application) = found(&ctx, input.id).await?;
    let markdown = document.written.markdown;
    let pdf = printed(&ctx, &markdown, "Resume").await?;
    let folder = ctx.downloads.clone().ok_or_else(|| {
        let detail = "this computer names no Downloads folder";
        CoreError::new(ErrorCode::FileNotWritten, detail)
    })?;
    let owner = name(&markdown).map_or(String::new(), |owner| format!("{owner} "));
    let stem = format!("{owner}Resume - {}", application.company);
    let path = keep(folder, &stem, "pdf", pdf).await?;
    let filename = path.file_name().unwrap_or_default().to_string_lossy();
    Ok(ExportedFile {
        filename: filename.into_owned(),
        path: path.to_string_lossy().into_owned(),
    })
}

/// The PDF of a text in the resume's format. Its title names its owner and `what` it is.
pub(crate) async fn printed(ctx: &Ctx, markdown: &str, what: &str) -> Result<Vec<u8>, CoreError> {
    let title = match name(markdown) {
        Some(owner) => format!("{owner} {}", what.to_lowercase()),
        None => what.to_owned(),
    };
    let html = page(markdown, &title);
    Ok(without_makers(ctx.browser.print_pdf(html, OPTIONS).await?))
}

/// Writes a new file with a name that every file system takes.
pub(crate) async fn keep(
    folder: PathBuf,
    stem: &str,
    end: &'static str,
    bytes: Vec<u8>,
) -> Result<PathBuf, CoreError> {
    let stem = file_name(stem);
    let write = move || write_new(&folder, &stem, end, &bytes);
    let refused = |detail: String| CoreError::new(ErrorCode::FileNotWritten, detail);
    tokio::task::spawn_blocking(write)
        .await
        .map_err(|error| refused(error.to_string()))?
        .map_err(|error| refused(error.to_string()))
}

/// The same bytes, with spaces in the place of the 2 entries that name Chrome. The length stays,
/// because a PDF finds its parts by their place in the file.
fn without_makers(mut pdf: Vec<u8>) -> Vec<u8> {
    for maker in MAKERS {
        let start = pdf.windows(maker.len()).position(|bytes| bytes == maker);
        let Some(start) = start else { continue };
        let mut is_escaped = false;
        let end = pdf[start..].iter().position(|byte| {
            let ends = *byte == b')' && !is_escaped;
            is_escaped = *byte == b'\\' && !is_escaped;
            ends
        });
        if let Some(end) = end {
            pdf[start..=start + end].fill(b' ');
        }
    }
    pdf
}

/// A name every file system takes.
fn file_name(name: &str) -> String {
    let safe = name.chars().map(|c| {
        if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
            ' '
        } else {
            c
        }
    });
    let safe: String = safe.collect();
    let words: Vec<&str> = safe.split_whitespace().collect();
    let short: String = words.join(" ").chars().take(MOST_NAME_CHARACTERS).collect();
    short.trim_matches([' ', '.']).to_owned()
}

/// Writes a new file. If the name is taken, a number follows it.
fn write_new(folder: &Path, stem: &str, end: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    for copy in 1..=MOST_COPIES {
        let name = match copy {
            1 => format!("{stem}.{end}"),
            copy => format!("{stem} ({copy}).{end}"),
        };
        let path = folder.join(name);
        match File::create_new(&path) {
            Ok(mut file) => {
                file.write_all(bytes)?;
                file.sync_all()?;
                return Ok(path);
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        ErrorKind::AlreadyExists,
        format!("{MOST_COPIES} files have this name"),
    ))
}

impl From<BrowserError> for CoreError {
    fn from(error: BrowserError) -> Self {
        let code = match error {
            BrowserError::Missing { .. } => ErrorCode::BrowserMissing,
            BrowserError::TooOld { .. } => ErrorCode::BrowserTooOld,
            BrowserError::Deadline | BrowserError::NoAnswer { .. } => ErrorCode::BrowserTimedOut,
            BrowserError::ProfileInUse
            | BrowserError::LaunchFailed { .. }
            | BrowserError::IdentityNotApplied { .. }
            | BrowserError::PageClosed
            | BrowserError::Page(_) => ErrorCode::BrowserFailed,
        };
        Self::new(code, error.to_string())
    }
}
