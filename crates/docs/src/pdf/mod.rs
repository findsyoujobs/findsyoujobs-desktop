mod bounds;
mod direction;
mod layout;
mod text;

use hayro_syntax::{DecryptionError, LoadPdfError, Pdf};

use crate::ImportError;
use crate::limits::Deadline;
use crate::markdown::Block;

const MIN_PAGE_WORDS: usize = 15;

pub(crate) struct Read {
    pub blocks: Vec<Block>,
    /// Whether a page shows more than its text says, such as a scan between 2 pages of text.
    pub unread_page: bool,
}

pub(crate) fn read(bytes: Vec<u8>, deadline: &Deadline) -> Result<Read, ImportError> {
    bounds::check_file(&bytes, deadline)?;
    let pdf = Pdf::new(bytes).map_err(|error| match error {
        LoadPdfError::Decryption(DecryptionError::PasswordProtected) => {
            ImportError::DocPasswordProtected
        }
        _ => ImportError::DocUnreadable,
    })?;
    bounds::check_streams(&pdf, deadline)?;
    let hyphenated = pdf.metadata().producer.as_deref().is_some_and(|producer| {
        producer
            .windows(3)
            .any(|word| word.eq_ignore_ascii_case(b"tex"))
    });
    let reader = text::Reader::new();
    let mut layout = layout::Layout::new();
    let (mut readable, mut unread_page) = (false, false);
    for page in pdf.pages().iter() {
        let page = reader.read(page, deadline)?;
        let hidden = page.image
            || page
                .glyphs
                .iter()
                .any(|glyph| glyph.text.contains(char::REPLACEMENT_CHARACTER));
        let words = layout.page(page, deadline)?;
        readable |= words >= MIN_PAGE_WORDS;
        unread_page |= words < MIN_PAGE_WORDS && hidden;
    }
    if !readable {
        return Err(ImportError::PdfNoText);
    }
    Ok(Read {
        blocks: layout.blocks(hyphenated),
        unread_page,
    })
}
