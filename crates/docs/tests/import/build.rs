//! Reads fixtures, and builds the small files whose bytes a test has to control.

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

/// A PDF whose object 1 is the catalog, 2 the page tree, 3 Helvetica and 4 Helvetica bold. The
/// file's table of objects does not know the `unlisted` bytes.
pub struct Pdf {
    pub unlisted: Vec<u8>,
    /// More entries for each page's fonts, such as "/F3 5 0 R".
    pub fonts: String,
    objects: Vec<Vec<u8>>,
    pages: Vec<usize>,
}

impl Pdf {
    pub fn new() -> Self {
        let font = |name: &str| {
            format!("<</Type/Font/Subtype/Type1/BaseFont/{name}/Encoding/WinAnsiEncoding>>")
                .into_bytes()
        };
        Self {
            unlisted: Vec::new(),
            fonts: String::new(),
            objects: vec![
                Vec::new(),
                Vec::new(),
                font("Helvetica"),
                font("Helvetica-Bold"),
            ],
            pages: Vec::new(),
        }
    }

    /// Adds an object and returns its number.
    pub fn object(&mut self, bytes: impl Into<Vec<u8>>) -> usize {
        self.objects.push(bytes.into());
        self.objects.len()
    }

    pub fn stream(&mut self, dict: &str, data: &[u8]) -> usize {
        let mut object = format!("<<{dict}/Length {}>>\nstream\n", data.len()).into_bytes();
        object.extend_from_slice(data);
        object.extend_from_slice(b"\nendstream");
        self.object(object)
    }

    /// Adds a page that draws `content`. `resources` is what the page may use besides the 2 fonts.
    pub fn page(&mut self, content: &str, resources: &str) {
        let content = self.stream("", content.as_bytes());
        self.page_of(content, resources);
    }

    pub fn page_of(&mut self, content: usize, resources: &str) {
        let page = self.object(format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Contents {content} 0 R/Resources<</Font<</F1 3 0 R/F2 4 0 R{}>>{resources}>>>>", self.fonts
        ));
        self.pages.push(page);
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.objects[0] = b"<</Type/Catalog/Pages 2 0 R>>".to_vec();
        let kids: Vec<String> = self
            .pages
            .iter()
            .map(|page| format!("{page} 0 R"))
            .collect();
        self.objects[1] = format!(
            "<</Type/Pages/Count {}/Kids[{}]>>",
            kids.len(),
            kids.join(" ")
        )
        .into_bytes();
        let mut out = [b"%PDF-1.7\n", &self.unlisted[..], b"\n"].concat();
        let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", self.objects.len() + 1);
        for (index, object) in self.objects.iter().enumerate() {
            table += &format!("{:010} 00000 n \n", out.len());
            out.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
            out.extend_from_slice(object);
            out.extend_from_slice(b"\nendobj\n");
        }
        let start = out.len();
        out.extend_from_slice(table.as_bytes());
        out.extend_from_slice(
            format!(
                "trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{start}\n%%EOF\n",
                self.objects.len() + 1
            )
            .as_bytes(),
        );
        out
    }
}

/// Draws 1 line of text. Font 1 is regular and font 2 is bold.
pub fn text(font: usize, size: f64, x: f64, y: f64, text: &str) -> String {
    format!("BT /F{font} {size} Tf 1 0 0 1 {x} {y} Tm ({text}) Tj ET\n")
}
