use std::fmt;

use serde::Serialize;

/// Why a file did not import. The code is the contract with the UI, and the text is for the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportError {
    /// The file is of a kind the app does not read, such as a `.doc` file or a picture.
    DocFormatUnsupported,
    /// The file is over 20 MB, or it holds more text than any resume.
    DocTooLarge,
    /// The file has 0 bytes.
    DocEmpty,
    /// The file is of a known kind and holds no text.
    DocNoText,
    /// The file is damaged or cut short.
    DocUnreadable,
    /// The file holds a part that could exhaust or trick its reader.
    DocUnsafe,
    /// The file needs a password.
    DocPasswordProtected,
    /// The app did not finish reading the file in 10 s.
    DocTimedOut,
    /// The text file is in an encoding other than UTF-8.
    TextNotUtf8,
    /// The Pages file holds no PDF preview, the only part the app can read.
    PagesNoPreview,
    /// Every page of the PDF is a picture, or its letters have no meaning a program can read.
    PdfNoText,
}

impl fmt::Display for ImportError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::DocFormatUnsupported => "The app can't read this kind of file. Save it as .docx or PDF.",
            Self::DocTooLarge => "The file is too big. The limits are 20 MB and 1 million characters of text.",
            Self::DocEmpty => "The file is empty.",
            Self::DocNoText => "The file holds no text.",
            Self::DocUnreadable => "The file is damaged. Save it again and retry.",
            Self::DocUnsafe => "The app does not open this file, because a part of it could harm the app. Save it as PDF.",
            Self::DocPasswordProtected => "The file has a password. Save a copy without it.",
            Self::DocTimedOut => "The app did not finish reading the file in 10 s.",
            Self::TextNotUtf8 => "The text is not in UTF-8. Save it as UTF-8.",
            Self::PagesNoPreview => "The Pages file holds no PDF preview. Export it from Pages as PDF.",
            Self::PdfNoText => "The PDF holds pictures of text, not text. Export it again from the program that made it.",
        })
    }
}

impl std::error::Error for ImportError {}
