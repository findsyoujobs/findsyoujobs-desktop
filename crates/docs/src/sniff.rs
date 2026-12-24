use std::ffi::OsStr;
use std::path::Path;

use crate::ImportError;
use crate::archive::Archive;

const PDF_MARK_WITHIN: usize = 1024;
const ZIP_MARK: &[u8] = b"PK\x03\x04";
const OLE_MARK: &[u8] = &[0xd0, 0xcf, 0x11, 0xe0];
const BYTE_ORDER_MARK: char = '\u{feff}';

pub(crate) enum Content {
    Pdf(Vec<u8>),
    Docx(Archive),
    Odt(Archive),
    Markdown(String),
    Text(String),
}

pub(crate) fn content(bytes: Vec<u8>, filename: &str) -> Result<Content, ImportError> {
    let start = &bytes[..bytes.len().min(PDF_MARK_WITHIN)];
    if has_pdf_mark(start) {
        Ok(Content::Pdf(bytes))
    } else if bytes.starts_with(ZIP_MARK) {
        zipped(Archive::open(bytes)?)
    } else if bytes.starts_with(br"{\rtf") {
        Err(ImportError::DocFormatUnsupported)
    } else if bytes.starts_with(OLE_MARK) {
        let encrypted: Vec<u8> = "EncryptedPackage"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        Err(if holds(&bytes, &encrypted) {
            ImportError::DocPasswordProtected
        } else {
            ImportError::DocFormatUnsupported
        })
    } else {
        text(bytes, filename)
    }
}

fn has_pdf_mark(start: &[u8]) -> bool {
    start
        .windows(6)
        .any(|window| matches!(window, [b'%', b'P', b'D', b'F', b'-', b'0'..=b'9']))
}

pub(crate) fn holds(bytes: &[u8], word: &[u8]) -> bool {
    bytes.windows(word.len()).any(|window| window == word)
}

fn zipped(mut archive: Archive) -> Result<Content, ImportError> {
    if archive.has("[Content_Types].xml") {
        let types = archive.xml("[Content_Types].xml")?;
        return if types.contains("wordprocessingml") || types.contains("ms-word") {
            Ok(Content::Docx(archive))
        } else {
            Err(ImportError::DocFormatUnsupported)
        };
    }
    let text = archive.has("mimetype")
        && archive
            .read("mimetype")?
            .starts_with(b"application/vnd.oasis.opendocument.text");
    if text {
        Ok(Content::Odt(archive))
    } else {
        Err(ImportError::DocFormatUnsupported)
    }
}

fn text(bytes: Vec<u8>, filename: &str) -> Result<Content, ImportError> {
    if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        return Err(ImportError::TextNotUtf8);
    }
    let extension = Path::new(filename)
        .extension()
        .and_then(OsStr::to_str)
        .map(str::to_lowercase);
    let markdown = matches!(extension.as_deref(), Some("md" | "markdown"));
    if bytes.contains(&0)
        || !(markdown || matches!(extension.as_deref(), None | Some("txt" | "text")))
    {
        return Err(ImportError::DocFormatUnsupported);
    }
    let text = String::from_utf8(bytes).map_err(|_| ImportError::TextNotUtf8)?;
    let text = text
        .trim_start_matches(BYTE_ORDER_MARK)
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    Ok(if markdown {
        Content::Markdown(text)
    } else {
        Content::Text(text)
    })
}
