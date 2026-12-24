use std::io::{Cursor, Read};

use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use zip::ZipArchive;
use zip::result::ZipError;

use crate::ImportError;
use crate::limits::{Deadline, MAX_PART_BYTES, MAX_TEXT_BYTES, MAX_ZIP_BYTES, at_most};

const MAX_XML_DEPTH: usize = 256;

pub(crate) struct Archive {
    zip: ZipArchive<Cursor<Vec<u8>>>,
    left: usize,
}

impl Archive {
    pub fn open(bytes: Vec<u8>) -> Result<Self, ImportError> {
        let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(broken)?;
        for index in 0..zip.len() {
            let size = zip.by_index_raw(index).map_err(broken)?.size();
            at_most(MAX_PART_BYTES, to_usize(size), ImportError::DocUnsafe)?;
        }
        Ok(Self {
            zip,
            left: MAX_ZIP_BYTES,
        })
    }

    pub fn has(&self, name: &str) -> bool {
        self.zip.index_for_name(name).is_some()
    }

    /// Reads a member. `zip` stops with an error at a member that is longer than it claims.
    pub fn read(&mut self, name: &str) -> Result<Vec<u8>, ImportError> {
        let mut member = self.zip.by_name(name).map_err(broken)?;
        at_most(self.left, to_usize(member.size()), ImportError::DocUnsafe)?;
        let mut content = Vec::new();
        member
            .read_to_end(&mut content)
            .map_err(|_| ImportError::DocUnreadable)?;
        self.left -= content.len();
        Ok(content)
    }

    /// Reads an XML member. A document type or an entity in it is a sign of an attack, because no
    /// word processor writes one.
    pub fn xml(&mut self, name: &str) -> Result<String, ImportError> {
        let bytes = self.read(name)?;
        let text = String::from_utf8(bytes).map_err(|_| ImportError::DocUnreadable)?;
        if text.contains("<!DOCTYPE") || text.contains("<!ENTITY") {
            Err(ImportError::DocUnsafe)
        } else {
            Ok(text)
        }
    }
}

fn to_usize(size: u64) -> usize {
    usize::try_from(size).unwrap_or(usize::MAX)
}

fn broken(error: ZipError) -> ImportError {
    match error {
        ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => {
            ImportError::DocPasswordProtected
        }
        _ => ImportError::DocUnreadable,
    }
}

pub(crate) trait Visitor {
    fn size(&self) -> usize;

    fn open(&mut self, name: &str, element: &BytesStart<'_>);

    fn close(&mut self, _name: &str) {}

    fn text(&mut self, _text: &str) {}
}

pub(crate) fn walk(
    xml: &str,
    skipped: &[&str],
    deadline: &Deadline,
    visitor: &mut impl Visitor,
) -> Result<(), ImportError> {
    let mut reader = Reader::from_str(xml);
    let mut depth = 0_usize;
    let mut skip = None;
    loop {
        deadline.check()?;
        at_most(MAX_TEXT_BYTES, visitor.size(), ImportError::DocTooLarge)?;
        let event = reader
            .read_event()
            .map_err(|_| ImportError::DocUnreadable)?;
        if matches!(event, Event::Eof) {
            return at_most(0, depth, ImportError::DocUnreadable);
        }
        match event {
            Event::Start(element) => {
                depth += 1;
                at_most(MAX_XML_DEPTH, depth, ImportError::DocUnsafe)?;
                let name = element.local_name();
                let name = name.as_ref();
                if skip.is_none()
                    && (skipped.contains(&name) || skipped.contains(&element.name().as_ref()))
                {
                    skip = Some(depth);
                }
                if skip.is_none() {
                    visitor.open(name, &element);
                }
            }
            Event::Empty(element) if skip.is_none() => {
                let name = element.local_name();
                let name = name.as_ref();
                visitor.open(name, &element);
                visitor.close(name);
            }
            Event::End(element) => {
                if skip.is_none() {
                    visitor.close(element.local_name().as_ref());
                }
                if skip == Some(depth) {
                    skip = None;
                }
                depth = depth.saturating_sub(1);
            }
            Event::Text(text) if skip.is_none() => visitor.text(&text.xml10_content()),
            Event::CData(text) if skip.is_none() => visitor.text(&text.xml10_content()),
            Event::GeneralRef(reference) if skip.is_none() => {
                let character = reference
                    .resolve_char_ref()
                    .map_err(|_| ImportError::DocUnreadable)?;
                let text = character
                    .map(String::from)
                    .or_else(|| resolve_predefined_entity(&reference).map(str::to_owned));
                visitor.text(&text.ok_or(ImportError::DocUnreadable)?);
            }
            _ => {}
        }
    }
}

pub(crate) fn attribute(element: &BytesStart<'_>, name: &str) -> Option<String> {
    let found = element
        .attributes()
        .flatten()
        .find(|attribute| attribute.key.local_name().as_ref() == name)?;
    found
        .normalized_value(XmlVersion::Implicit1_0)
        .ok()
        .map(|value| value.into_owned())
}
