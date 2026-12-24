//! Reads fixtures, and imports bytes with `import`, as an action does.

use std::error::Error;
use std::io::{Cursor, Write};
use std::path::PathBuf;
use std::time::Duration;

use findsyoujobs_docs::{ImportError, Imported, import_within};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

pub type Outcome = Result<(), Box<dyn Error>>;

/// Long enough for a slow machine in debug mode. The tests of the 10 s limit set their own time.
const PATIENT: Duration = Duration::from_secs(120);

const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const WORD_TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";
const OPEN: &str = "urn:oasis:names:tc:opendocument:xmlns";

pub fn fixture(path: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/resumes");
    std::fs::read(root.join(path)).map_err(|error| format!("{path}: {error}").into())
}

pub fn gold(path: &str) -> Result<String, Box<dyn Error>> {
    Ok(String::from_utf8(fixture(path)?)?)
}

pub fn read(bytes: Vec<u8>, filename: &str) -> Result<Imported, ImportError> {
    import_within(bytes, filename, PATIENT)
}

pub fn markdown(bytes: Vec<u8>, filename: &str) -> Result<String, ImportError> {
    read(bytes, filename).map(|imported| imported.markdown)
}

pub fn zip(members: &[(&str, &[u8])]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in members {
        zip.start_file(
            *name,
            SimpleFileOptions::default().compression_level(Some(1)),
        )?;
        zip.write_all(bytes)?;
    }
    Ok(zip.finish()?.into_inner())
}

/// A Word file from the XML of its body.
pub fn docx(body: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    docx_with(body, &[])
}

/// A Word file with more parts, each with its kind, such as "header" or "styles".
pub fn docx_with(body: &str, parts: &[(&str, &str)]) -> Result<Vec<u8>, Box<dyn Error>> {
    let main = format!(r#"<w:document xmlns:w="{WORD}"><w:body>{body}</w:body></w:document>"#);
    let mut types = format!(
        r#"<Override PartName="/word/document.xml" ContentType="{WORD_TYPE}.document.main+xml"/>"#
    );
    let mut members = vec![("word/document.xml".to_owned(), main)];
    for (index, (kind, xml)) in parts.iter().enumerate() {
        types += &format!(
            r#"<Override PartName="/word/part{index}.xml" ContentType="{WORD_TYPE}.{kind}+xml"/>"#
        );
        members.push((format!("word/part{index}.xml"), part(xml)));
    }
    members.push((
        "[Content_Types].xml".to_owned(),
        format!("<Types>{types}</Types>"),
    ));
    let members: Vec<(&str, &[u8])> = members
        .iter()
        .map(|(name, xml)| (name.as_str(), xml.as_bytes()))
        .collect();
    zip(&members)
}

/// The XML of a Word part that is not the main one.
pub fn part(xml: &str) -> String {
    format!(r#"<w:part xmlns:w="{WORD}">{xml}</w:part>"#)
}

/// A Word paragraph with 1 run.
pub fn word(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

/// An ODT file from the XML of its text and of its own styles.
pub fn odt(styles: &str, text: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let names = ["office", "text", "style", "table"]
        .map(|name| format!(r#"xmlns:{name}="{OPEN}:{name}:1.0""#))
        .join(" ");
    let content = format!(
        r#"<office:document-content {names} xmlns:fo="{OPEN}:xsl-fo-compatible:1.0" xmlns:svg="{OPEN}:svg-compatible:1.0"><office:automatic-styles>{styles}</office:automatic-styles><office:body><office:text>{text}</office:text></office:body></office:document-content>"#
    );
    zip(&[
        ("mimetype", b"application/vnd.oasis.opendocument.text"),
        ("content.xml", content.as_bytes()),
    ])
}
