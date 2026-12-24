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
