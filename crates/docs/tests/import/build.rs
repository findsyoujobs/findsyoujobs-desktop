//! Reads fixtures, and imports bytes with `import`, as an action does.

use std::error::Error;
use std::io::{Cursor, Write};
use std::path::PathBuf;

use findsyoujobs_docs::{ImportError, Imported, import};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

pub type Outcome = Result<(), Box<dyn Error>>;

const OPEN: &str = "urn:oasis:names:tc:opendocument:xmlns";

pub fn fixture(path: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/resumes");
    std::fs::read(root.join(path)).map_err(|error| format!("{path}: {error}").into())
}

pub fn gold(path: &str) -> Result<String, Box<dyn Error>> {
    Ok(String::from_utf8(fixture(path)?)?)
}

#[expect(
    clippy::expect_used,
    reason = "a test that can't start a runtime has nothing to check"
)]
pub fn read(bytes: Vec<u8>, filename: &str) -> Result<Imported, ImportError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("a runtime for the import");
    runtime.block_on(import(bytes, filename))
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
