//! Files built to break their reader, and files that are broken. Each gets its own error, in time.

use findsyoujobs_docs::ImportError;

use crate::build::{Outcome, fixture, markdown};

const MIB: usize = 1024 * 1024;

#[test]
fn r4_2_a_file_of_0_bytes_is_refused() {
    for name in ["resume.pdf", "resume.docx", "resume.txt", ""] {
        assert_eq!(
            markdown(Vec::new(), name),
            Err(ImportError::DocEmpty),
            "{name}"
        );
    }
}

#[test]
fn r4_2_a_file_over_20_mib_is_refused_and_one_of_20_mib_is_looked_at() {
    assert_eq!(
        markdown(vec![0; 20 * MIB], "resume.txt"),
        Err(ImportError::DocFormatUnsupported)
    );
    assert_eq!(
        markdown(vec![0; 20 * MIB + 1], "resume.txt"),
        Err(ImportError::DocTooLarge)
    );
    assert_eq!(
        markdown(vec![0; 21 * MIB], "resume.pdf"),
        Err(ImportError::DocTooLarge)
    );
}

#[test]
fn r4_2_a_text_or_markdown_file_gives_at_most_1_million_characters() -> Outcome {
    let text = "Ada ".repeat(250_001);
    let refused = markdown(text.into(), "resume.txt") == Err(ImportError::DocTooLarge);
    assert!(refused);
    let exact = "a".repeat(1_000_000);
    assert!(markdown(exact.clone().into(), "resume.md")? == exact);
    assert!(markdown((exact + "a").into(), "resume.md") == Err(ImportError::DocTooLarge));
    Ok(())
}

#[test]
fn r4_2_a_word_file_with_a_password_says_so() -> Outcome {
    assert_eq!(
        markdown(fixture("edge/password.docx")?, "resume.docx"),
        Err(ImportError::DocPasswordProtected)
    );
    Ok(())
}

#[test]
fn r4_2_every_error_has_a_code_and_a_sentence_for_the_log() -> Outcome {
    let codes = [
        (ImportError::DocFormatUnsupported, "doc_format_unsupported"),
        (ImportError::DocTooLarge, "doc_too_large"),
        (ImportError::DocEmpty, "doc_empty"),
        (ImportError::DocNoText, "doc_no_text"),
        (ImportError::DocUnreadable, "doc_unreadable"),
        (ImportError::DocUnsafe, "doc_unsafe"),
        (ImportError::DocPasswordProtected, "doc_password_protected"),
        (ImportError::DocTimedOut, "doc_timed_out"),
        (ImportError::TextNotUtf8, "text_not_utf8"),
        (ImportError::PagesNoPreview, "pages_no_preview"),
        (ImportError::PdfNoText, "pdf_no_text"),
    ];
    let sentences: std::collections::HashSet<String> =
        codes.iter().map(|(error, _)| error.to_string()).collect();
    assert_eq!(sentences.len(), codes.len());
    for (error, code) in codes {
        assert_eq!(serde_json::to_value(error)?, code);
        assert!(error.to_string().ends_with('.'), "{error}");
    }
    Ok(())
}
