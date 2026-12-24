//! Files built to break their reader, and files that are broken. Each gets its own error, in time.

use std::time::Duration;

use findsyoujobs_docs::{ImportError, import_within};

use crate::build::{Outcome, docx, docx_with, fixture, markdown, odt, word, zip};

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
fn r4_2_a_zip_member_of_50_mib_is_refused_whether_it_claims_its_size_or_lies_about_it() -> Outcome {
    let member = vec![b' '; 50 * MIB];
    let bomb = zip(&[
        ("[Content_Types].xml", b"<Types>wordprocessingml</Types>"),
        ("word/media/a.bin", &member),
    ])?;
    assert!(bomb.len() < MIB, "{}", bomb.len());
    assert_eq!(markdown(bomb, "resume.docx"), Err(ImportError::DocUnsafe));

    let honest = u32::try_from(member.len())?.to_le_bytes();
    let mut liar = zip(&[
        ("mimetype", b"application/vnd.oasis.opendocument.text"),
        ("content.xml", &member),
    ])?;
    let claims: Vec<usize> = liar
        .windows(4)
        .enumerate()
        .filter(|(_, window)| *window == honest)
        .map(|(at, _)| at)
        .collect();
    assert_eq!(
        claims.len(),
        2,
        "the local header and the central directory each hold the size"
    );
    for at in claims {
        liar[at..at + 4].copy_from_slice(&1000_u32.to_le_bytes());
    }
    assert_eq!(
        markdown(liar, "resume.odt"),
        Err(ImportError::DocUnreadable)
    );
    Ok(())
}

#[test]
fn r4_2_a_zip_member_may_hold_40_mib_and_not_1_byte_more_and_all_together_64_mib() -> Outcome {
    let content = r#"<o:text xmlns:o="o" xmlns:t="t"><t:p>Ada</t:p></o:text>"#;
    let file = |styles: usize, meta: usize| {
        zip(&[
            ("mimetype", b"application/vnd.oasis.opendocument.text"),
            ("META-INF/manifest.xml", " ".repeat(meta).as_bytes()),
            ("styles.xml", " ".repeat(styles).as_bytes()),
            ("content.xml", content.as_bytes()),
        ])
    };
    assert_eq!(
        markdown(file(40 * MIB, 0)?, "resume.odt"),
        Ok("Ada\n".to_owned())
    );
    assert_eq!(
        markdown(file(40 * MIB + 1, 0)?, "resume.odt"),
        Err(ImportError::DocUnsafe)
    );
    assert_eq!(
        markdown(file(32 * MIB, 32 * MIB)?, "resume.odt"),
        Err(ImportError::DocUnsafe)
    );
    Ok(())
}

#[test]
fn r4_2_no_format_gives_more_than_1_million_characters() -> Outcome {
    let text = "Ada ".repeat(250_001);
    for (file, name) in [
        (docx(&word(&text))?, "resume.docx"),
        (odt("", &format!("<text:p>{text}</text:p>"))?, "resume.odt"),
        (text.clone().into(), "resume.txt"),
    ] {
        let refused = markdown(file, name) == Err(ImportError::DocTooLarge);
        assert!(refused, "{name}");
    }
    let exact = "a".repeat(1_000_000);
    assert!(markdown(exact.clone().into(), "resume.md")? == exact);
    assert!(markdown((exact + "a").into(), "resume.md") == Err(ImportError::DocTooLarge));
    Ok(())
}

#[test]
fn r4_2_parts_that_repeat_without_end_are_refused_before_they_fill_the_memory() -> Outcome {
    let styles: String = (0..51_000)
        .map(|id| format!(r#"<style:style style:name="{id}"/>"#))
        .collect();
    for file in [odt("", &"<text:p/>".repeat(51_000))?, odt(&styles, "")?] {
        let result = markdown(file, "resume.odt");
        assert_eq!(result, Err(ImportError::DocTooLarge));
    }
    Ok(())
}

#[test]
fn r4_2_a_zip_member_with_a_password_says_so() -> Outcome {
    let mut locked = odt("", "<text:p>Ada</text:p>")?;
    for (header, flags) in [(b"PK\x03\x04", 6), (b"PK\x01\x02", 8)] {
        let places: Vec<usize> = locked
            .windows(4)
            .enumerate()
            .filter(|(_, window)| *window == header)
            .map(|(at, _)| at + flags)
            .collect();
        for at in places {
            locked[at] |= 1;
        }
    }
    assert_eq!(
        markdown(locked, "resume.odt"),
        Err(ImportError::DocPasswordProtected)
    );
    Ok(())
}

#[test]
fn r4_2_xml_that_stops_in_the_middle_is_unreadable() -> Outcome {
    for text in [
        "<text:p>",
        "<text:p>Ada</text:p></office:text></office:text><office:text>",
    ] {
        assert_eq!(
            markdown(odt("", text)?, "resume.odt"),
            Err(ImportError::DocUnreadable),
            "{text}"
        );
    }
    let cut = br#"<o:text xmlns:o="o" xmlns:t="t"><t:p>Ada"#;
    let file = zip(&[
        ("mimetype", b"application/vnd.oasis.opendocument.text"),
        ("content.xml", cut),
    ])?;
    assert_eq!(
        markdown(file, "resume.odt"),
        Err(ImportError::DocUnreadable)
    );
    let no_body = zip(&[("mimetype", b"application/vnd.oasis.opendocument.text")])?;
    assert_eq!(
        markdown(no_body, "resume.odt"),
        Err(ImportError::DocUnreadable)
    );
    Ok(())
}

#[test]
fn r4_2_xml_may_nest_256_deep() -> Outcome {
    let nested = |depth: usize| {
        let spans = depth - 4;
        let open = "<text:span>".repeat(spans);
        let close = "</text:span>".repeat(spans);
        odt("", &format!("<text:p>{open}Ada{close}</text:p>"))
    };
    assert_eq!(markdown(nested(256)?, "resume.odt")?, "Ada\n");
    assert_eq!(
        markdown(nested(257)?, "resume.odt"),
        Err(ImportError::DocUnsafe)
    );
    Ok(())
}

#[test]
fn r4_2_a_document_type_or_an_entity_in_any_part_that_is_parsed_is_refused() -> Outcome {
    let bomb = r#"<!DOCTYPE a [<!ENTITY b "b"><!ENTITY c "&b;&b;">]>"#;
    let entity = r#"<!ENTITY b SYSTEM "file:///etc/passwd">"#;
    let outside = "<!DOCTYPE a SYSTEM \"http://evil.example/x.dtd\">";
    for attack in [bomb, entity, outside] {
        assert_eq!(
            markdown(odt("", attack)?, "resume.odt"),
            Err(ImportError::DocUnsafe),
            "{attack}"
        );
        for word_file in [
            docx(attack)?,
            docx_with(&word("Ada"), &[("styles", attack)])?,
            docx_with(&word("Ada"), &[("header", attack)])?,
        ] {
            assert_eq!(
                markdown(word_file, "resume.docx"),
                Err(ImportError::DocUnsafe),
                "{attack}"
            );
        }
        let styled = zip(&[
            ("mimetype", b"application/vnd.oasis.opendocument.text"),
            ("styles.xml", attack.as_bytes()),
            ("content.xml", br#"<t:p xmlns:t="t">Ada</t:p>"#),
        ])?;
        assert_eq!(
            markdown(styled, "resume.odt"),
            Err(ImportError::DocUnsafe),
            "{attack}"
        );
    }
    assert_eq!(
        markdown(odt("", "<text:p>&lol;</text:p>")?, "resume.odt"),
        Err(ImportError::DocUnreadable)
    );
    Ok(())
}

#[test]
fn r4_2_a_word_file_with_macros_and_outside_links_gives_its_text_only() -> Outcome {
    let types = br#"<Types><Override PartName="/word/document.xml" ContentType="application/vnd.ms-word.document.macroEnabled.main+xml"/><Override PartName="/word/vbaProject.bin" ContentType="application/vnd.ms-office.vbaProject"/></Types>"#;
    let links = br#"<Relationships><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/attachedTemplate" Target="http://evil.example/t.dotm" TargetMode="External"/></Relationships>"#;
    let body = r#"<w:document xmlns:w="w" xmlns:r="r"><w:body><w:p><w:hyperlink r:id="r1"><w:r><w:t>My work</w:t></w:r></w:hyperlink></w:p></w:body></w:document>"#;
    let file = zip(&[
        ("[Content_Types].xml", types),
        ("word/document.xml", body.as_bytes()),
        ("word/_rels/document.xml.rels", links),
        ("word/vbaProject.bin", b"\xd0\xcf\x11\xe0Sub AutoOpen()"),
    ])?;
    assert_eq!(markdown(file, "resume.docm")?, "My work\n");
    Ok(())
}

#[test]
fn r4_2_a_word_file_without_its_main_part_is_unreadable() -> Outcome {
    let types = br#"<Types><Override PartName="/word/gone.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
    assert_eq!(
        markdown(zip(&[("[Content_Types].xml", types)])?, "resume.docx"),
        Err(ImportError::DocUnreadable)
    );
    Ok(())
}

#[test]
fn r4_2_styles_that_inherit_from_each_other_in_a_circle_end() -> Outcome {
    let circle = r#"<w:style w:type="paragraph" w:styleId="A"><w:basedOn w:val="B"/></w:style><w:style w:type="paragraph" w:styleId="B"><w:basedOn w:val="A"/></w:style>"#;
    let body = r#"<w:p><w:pPr><w:pStyle w:val="A"/></w:pPr><w:r><w:t>Ada</w:t></w:r></w:p>"#;
    assert_eq!(
        markdown(docx_with(body, &[("styles", circle)])?, "resume.docx")?,
        "Ada\n"
    );
    Ok(())
}

#[test]
fn r4_2_a_word_or_odt_file_with_a_password_says_so() -> Outcome {
    assert_eq!(
        markdown(fixture("edge/password.docx")?, "resume.docx"),
        Err(ImportError::DocPasswordProtected)
    );
    let manifest = br#"<m:manifest><m:file-entry m:full-path="content.xml"><m:encryption-data/></m:file-entry></m:manifest>"#;
    let odt = zip(&[
        ("mimetype", b"application/vnd.oasis.opendocument.text"),
        ("content.xml", b"\x81\x02"),
        ("META-INF/manifest.xml", manifest),
    ])?;
    assert_eq!(
        markdown(odt, "resume.odt"),
        Err(ImportError::DocPasswordProtected)
    );
    Ok(())
}

#[test]
fn r4_2_a_file_cut_in_half_is_never_imported_in_part() -> Outcome {
    for (file, name) in [
        ("libreoffice/marguerite-oyelaran.docx", "resume.docx"),
        ("formats/marguerite-oyelaran.odt", "resume.odt"),
    ] {
        let mut bytes = fixture(file)?;
        bytes.truncate(bytes.len() / 2);
        assert_eq!(
            markdown(bytes, name),
            Err(ImportError::DocUnreadable),
            "{file}"
        );
    }
    assert_eq!(
        markdown(b"PK\x03\x04 and nothing else".to_vec(), "resume.odt"),
        Err(ImportError::DocUnreadable)
    );
    Ok(())
}

#[test]
fn r4_2_a_file_that_is_not_read_in_its_time_says_so() -> Outcome {
    let file = fixture("formats/marguerite-oyelaran.odt")?;
    assert_eq!(
        import_within(file, "resume.odt", Duration::ZERO),
        Err(ImportError::DocTimedOut)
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
