use std::collections::HashMap;
use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use findsyoujobs_docs::{
    ImportError, Imported, MAX_TEXT_BYTES, Warning, check, import as import_file,
};
use findsyoujobs_store::resume::{self, Resume as Row, Source};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::app::NoInput;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::settings::known;
use crate::titles;

/// An edit that adds more than this makes every score old (`coding-agent/specs/06-scoring.md`).
const MAJOR_CHARACTERS: usize = 300;

/// Where the text of a resume came from: a file of 1 of these kinds, or the user's own typing.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SourceFormat {
    Pdf,
    Docx,
    Odt,
    Rtf,
    Pages,
    Md,
    Txt,
    Typed,
}

impl fmt::Display for SourceFormat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

/// The input of `resume.save`. A typed resume has no file name.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SaveResume {
    pub markdown: String,
    pub source_format: SourceFormat,
    pub source_filename: Option<String>,
    /// Whether this changes the text of the kept resume. Without it this is a new resume, and a
    /// connected model reads it once for the job titles it fits.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_edit: bool,
}

/// The user's resume. Its version goes up by 1 with each save.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Resume {
    pub markdown: String,
    pub version: u32,
    pub source_format: SourceFormat,
    pub source_filename: Option<String>,
    /// Milliseconds since 1970, UTC.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub updated_at: i64,
    pub warnings: Vec<Warning>,
}

/// The output of `resume.get`: `null` before the first save.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct KeptResume(pub Option<Resume>);

impl TryFrom<Row> for Resume {
    type Error = CoreError;

    fn try_from(Row { version, source }: Row) -> Result<Self, CoreError> {
        Ok(Self {
            version,
            source_format: known("source_format", &source.source_format)?,
            source_filename: source.source_filename,
            updated_at: source.updated_at,
            warnings: check(&source.markdown),
            markdown: source.markdown,
        })
    }
}

pub async fn get(ctx: Ctx, _input: NoInput) -> Result<KeptResume, CoreError> {
    let kept = ctx.store.read(resume::get).await?;
    Ok(KeptResume(kept.map(Resume::try_from).transpose()?))
}

pub async fn save(ctx: Ctx, input: SaveResume) -> Result<Resume, CoreError> {
    if input.markdown.trim().is_empty() {
        return Err(CoreError::new(
            ErrorCode::InvalidInput,
            "the resume has no text",
        ));
    }
    if input.markdown.len() > MAX_TEXT_BYTES {
        return Err(CoreError::new(
            ErrorCode::DocTooLarge,
            format!(
                "the resume has {} bytes of text, and the most is {MAX_TEXT_BYTES}",
                input.markdown.len()
            ),
        ));
    }
    let source = Source {
        markdown: input.markdown,
        source_format: input.source_format.to_string(),
        source_filename: input.source_filename,
        updated_at: ctx.clock.now(),
    };
    let saved = ctx.store.write(move |db| {
        let is_major = resume::last_major(db)?
            .is_none_or(|old| added(&old, &source.markdown) > MAJOR_CHARACTERS);
        resume::save(db, source, is_major, input.is_edit)
    });
    let saved = saved.await?;
    titles::ask_once(&ctx).await?;
    saved.try_into()
}

/// How many characters of words `new` has that `old` does not. A line that only moved adds none.
fn added(old: &str, new: &str) -> usize {
    let lines = |text: &str| text.lines().map(str::trim).map(str::to_owned).collect();
    let gone = left_over(lines(old), &lines(new));
    let came = left_over(lines(new), &lines(old));
    let words = |lines: &[String]| {
        let words = lines.iter().flat_map(|line| line.split_whitespace());
        words.map(str::to_owned).collect()
    };
    let words = left_over(words(&came), &words(&gone));
    words.iter().map(|word| word.chars().count()).sum()
}

/// The items of `from` that have no match of their own in `taken`.
fn left_over(from: Vec<String>, taken: &Vec<String>) -> Vec<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for item in taken {
        *counts.entry(item).or_default() += 1;
    }
    let is_left = |item: &String| match counts.get_mut(item.as_str()) {
        Some(count) if *count > 0 => {
            *count -= 1;
            false
        }
        _ => true,
    };
    from.into_iter().filter(is_left).collect()
}

/// The input of `resume.import`: a file's name, and its bytes in base64.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ResumeFile {
    pub filename: String,
    pub bytes: String,
}

pub async fn import(_ctx: Ctx, file: ResumeFile) -> Result<Imported, CoreError> {
    let bytes = STANDARD.decode(file.bytes).map_err(|error| {
        CoreError::new(
            ErrorCode::InvalidInput,
            format!("the file's bytes are not base64: {error}"),
        )
    })?;
    Ok(import_file(bytes, &file.filename).await?)
}

impl From<ImportError> for CoreError {
    fn from(error: ImportError) -> Self {
        let code = match error {
            ImportError::DocFormatUnsupported => ErrorCode::DocFormatUnsupported,
            ImportError::DocTooLarge => ErrorCode::DocTooLarge,
            ImportError::DocEmpty => ErrorCode::DocEmpty,
            ImportError::DocNoText => ErrorCode::DocNoText,
            ImportError::DocUnreadable => ErrorCode::DocUnreadable,
            ImportError::DocUnsafe => ErrorCode::DocUnsafe,
            ImportError::DocPasswordProtected => ErrorCode::DocPasswordProtected,
            ImportError::DocTimedOut => ErrorCode::DocTimedOut,
            ImportError::TextNotUtf8 => ErrorCode::TextNotUtf8,
            ImportError::PagesNoPreview => ErrorCode::PagesNoPreview,
            ImportError::PdfNoText => ErrorCode::PdfNoText,
        };
        Self::new(code, error.to_string())
    }
}
