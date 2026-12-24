//! What the app reads from each kind of file, and how it tells the kinds apart.

use findsyoujobs_docs::{Format, ImportError};

use crate::build::{Outcome, fixture, markdown};

#[test]
fn r4_1_the_7_formats_have_the_names_the_store_keeps() -> Outcome {
    let formats = [
        Format::Pdf,
        Format::Docx,
        Format::Odt,
        Format::Rtf,
        Format::Pages,
        Format::Md,
        Format::Txt,
    ];
    let names = serde_json::json!(["pdf", "docx", "odt", "rtf", "pages", "md", "txt"]);
    assert_eq!(serde_json::to_value(formats)?, names);
    Ok(())
}

#[test]
fn r4_1_a_doc_file_is_refused_and_the_message_names_docx_and_pdf() -> Outcome {
    let error = markdown(fixture("formats/marguerite-oyelaran.doc")?, "resume.doc");
    assert_eq!(error, Err(ImportError::DocFormatUnsupported));
    assert_eq!(
        serde_json::to_value(ImportError::DocFormatUnsupported)?,
        "doc_format_unsupported"
    );
    let message = ImportError::DocFormatUnsupported.to_string();
    assert!(
        message.contains(".docx") && message.contains("PDF"),
        "{message}"
    );
    Ok(())
}

#[test]
fn r4_1_a_text_file_that_is_not_utf_8_is_refused_and_never_guessed() {
    let latin = b"Zo\xeb Example, Orl\xe9ans".to_vec();
    assert_eq!(
        markdown(latin.clone(), "resume.txt"),
        Err(ImportError::TextNotUtf8)
    );
    assert_eq!(markdown(latin, "resume.md"), Err(ImportError::TextNotUtf8));
    let wide: Vec<u8> = "\u{feff}Ada Example"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(markdown(wide, "resume.txt"), Err(ImportError::TextNotUtf8));
}

#[test]
fn r4_1_markdown_keeps_every_character_except_the_byte_order_mark_and_carriage_returns() {
    let text =
        "\u{feff}#  Ada   Example\r\n\r\n*  a list | with marks  \r\n\r\n```\r\ncode\r\n```\r\n";
    assert_eq!(
        markdown(text.into(), "resume.md").as_deref(),
        Ok("#  Ada   Example\n\n*  a list | with marks  \n\n```\ncode\n```\n")
    );
    assert_eq!(
        markdown("Ada\rLovelace\n".into(), "resume.md").as_deref(),
        Ok("Ada\nLovelace\n")
    );
}

#[test]
fn r4_1_a_text_file_that_names_a_pdf_or_starts_with_the_letters_pk_is_still_text() {
    for (text, gold) in [
        (
            "Ada Lovelace\nI converted %PDF- files at work.\nExperience\n- Built X\n",
            "# Ada Lovelace\n\nI converted %PDF- files at work.\n\n## Experience\n\n- Built X\n",
        ),
        (
            "PK Solutions hired me.\nExperience\n- Built X\n",
            "PK Solutions hired me.\n\n## Experience\n\n- Built X\n",
        ),
        ("PK Sharma\nExperience\n", "# PK Sharma\n\n## Experience\n"),
    ] {
        for name in ["resume.txt", "resume"] {
            assert_eq!(markdown(text.into(), name).as_deref(), Ok(gold), "{name}");
        }
        assert_eq!(markdown(text.into(), "resume.md").as_deref(), Ok(text));
    }
}

#[test]
fn r4_1_plain_text_turns_section_names_list_marks_and_a_name_into_markdown() {
    let text = "Ada Example\rada@example.com\rWORK EXPERIENCE:\r• Built it\r* Sold it\r- Fixed it\ro Ran it\r#### Notes\rEducation   came \t first\r";
    let gold = "# Ada Example\n\nada@example.com\n\n## WORK EXPERIENCE:\n\n- Built it\n- Sold it\n- Fixed it\n- Ran it\n\n### Notes\n\nEducation came first\n";
    assert_eq!(markdown(text.into(), "resume.txt").as_deref(), Ok(gold));
}

#[test]
fn r4_1_a_text_or_markdown_file_with_no_text_says_so() {
    assert_eq!(
        markdown(" \n\t\n".into(), "resume.txt"),
        Err(ImportError::DocNoText)
    );
    assert_eq!(
        markdown(" \n\n".into(), "resume.md"),
        Err(ImportError::DocNoText)
    );
}

#[test]
fn r4_1_the_first_line_of_a_text_file_is_a_title_only_when_it_can_be_a_name() {
    for line in [
        "ada@example.com",
        "Room 12",
        "Name: Ada",
        "I am Ada and I build engines",
        "Ada Maria Augusta Byron King Lovelace",
        "I build engines.",
        "- Ada",
    ] {
        let text = markdown(line.into(), "resume.txt").unwrap_or_default();
        assert!(!text.starts_with('#'), "{text}");
    }
    assert_eq!(
        markdown("Ada Maria Augusta Byron Lovelace".into(), "resume.txt").as_deref(),
        Ok("# Ada Maria Augusta Byron Lovelace\n")
    );
    assert_eq!(
        markdown("Skills\nRust\n#Go\n####### C".into(), "resume.txt").as_deref(),
        Ok("## Skills\n\nRust\n\n#Go\n\n####### C\n")
    );
}
