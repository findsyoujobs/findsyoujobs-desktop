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
            ErrorCode::InvalidInput,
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
    ctx.store
        .write(move |db| resume::save(db, source))
        .await?
        .try_into()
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
