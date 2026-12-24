use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use findsyoujobs_docs::{ImportError, Imported, import as import_file};
use serde::Deserialize;

use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

/// The input of `resume.import`: a file's name, and its bytes in base64.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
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
