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
fn j4_1_the_same_resume_gives_the_same_markdown_from_odt_and_markdown() -> Outcome {
    let gold = gold("libreoffice/marguerite-oyelaran.md")?;
    for (file, name, format) in [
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
