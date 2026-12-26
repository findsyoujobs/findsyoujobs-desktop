//! The resumes in `tests/fixtures/resumes`, each against the markdown a person wrote for it.

use findsyoujobs_docs::Format;

use crate::build::{Outcome, fixture, gold, read};

#[test]
fn j4_1_plain_text_gives_the_same_headings_and_bullets_and_has_no_bold_to_give() -> Outcome {
    let gold = gold("libreoffice/marguerite-oyelaran.md")?.replace("**", "");
    let imported = read(fixture("formats/marguerite-oyelaran.txt")?, "resume.txt")?;
    assert_eq!(imported.markdown, gold);
    assert_eq!(imported.format, Format::Txt);
    assert_eq!(imported.warnings, []);
    Ok(())
}

#[test]
fn j4_1_the_same_resume_gives_the_same_markdown_from_docx_odt_and_markdown() -> Outcome {
    let gold = gold("libreoffice/marguerite-oyelaran.md")?;
    for (file, name, format) in [
        (
            "libreoffice/marguerite-oyelaran.docx",
            "resume.docx",
            Format::Docx,
        ),
        ("formats/marguerite-oyelaran.odt", "resume.odt", Format::Odt),
        (
            "libreoffice/marguerite-oyelaran.md",
            "resume.md",
            Format::Md,
        ),
    ] {
        let imported = read(fixture(file)?, name)?;
        assert_eq!(imported.markdown, gold, "{file}");
        assert_eq!(imported.format, format, "{file}");
        assert_eq!(imported.warnings, [], "{file}");
    }
    Ok(())
}

#[test]
fn r4_1_word_files_match_their_gold_markdown() -> Outcome {
    for name in [
        "libreoffice/desmond-achterberg",
        "libreoffice/kaveri-nandgiri",
        "libreoffice/marguerite-oyelaran",
        "libreoffice/rukmini-devadhar",
        "second/thaddeus-okonjo-pryce",
    ] {
        let imported = read(fixture(&format!("{name}.docx"))?, "resume.docx")?;
        assert_eq!(imported.markdown, gold(&format!("{name}.md"))?, "{name}");
        assert_eq!(imported.format, Format::Docx, "{name}");
        assert_eq!(imported.warnings, [], "{name}");
    }
    Ok(())
}

/// A Mac names a bracket by its shape on the page, gives an accent a place and no width, and draws
/// from left to right whatever the language.
#[test]
fn a_pdf_in_arabic_or_hebrew_gives_the_text_in_the_order_it_was_written() -> Outcome {
    for name in ["right-to-left/arabic", "right-to-left/hebrew"] {
        let imported = read(fixture(&format!("{name}.pdf"))?, "resume.pdf")?;
        assert_eq!(imported.markdown, gold(&format!("{name}.md"))?, "{name}");
        assert_eq!(imported.format, Format::Pdf, "{name}");
    }
    Ok(())
}
