//! What the app reads from each kind of file, and how it tells the kinds apart.

use findsyoujobs_docs::{Format, ImportError};

use crate::build::{Outcome, fixture, gold, markdown, odt, read, zip};

#[tokio::test]
async fn r4_1_import_reads_a_file_on_a_blocking_thread_and_returns_what_an_action_stores() -> Outcome
{
    let imported =
        findsyoujobs_docs::import(fixture("formats/marguerite-oyelaran.odt")?, "resume.odt")
            .await?;
    assert_eq!(
        imported.markdown,
        gold("libreoffice/marguerite-oyelaran.md")?
    );
    let json = serde_json::to_value(&imported)?;
    assert_eq!(json["format"], "odt");
    assert_eq!(json["warnings"], serde_json::json!([]));
    Ok(())
}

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
fn r4_1_the_content_tells_the_format_when_the_name_lies() -> Outcome {
    let gold = gold("libreoffice/marguerite-oyelaran.md")?;
    let cases = [
        ("formats/marguerite-oyelaran.odt", "resume", Format::Odt),
        ("formats/marguerite-oyelaran.odt", "resume.txt", Format::Odt),
    ];
    for (file, name, format) in cases {
        let imported = read(fixture(file)?, name)?;
        assert_eq!(
            (imported.markdown.as_str(), imported.format),
            (gold.as_str(), format),
            "{file} as {name}"
        );
    }
    Ok(())
}

#[test]
fn r4_1_a_file_of_another_kind_is_refused_whatever_its_name() -> Outcome {
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    let sheet = zip(&[("[Content_Types].xml", b"<Types><Override ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/></Types>")])?;
    let slides = zip(&[
        (
            "mimetype",
            b"application/vnd.oasis.opendocument.presentation",
        ),
        ("content.xml", b"<a/>"),
    ])?;
    let other = zip(&[("photo.jpg", b"x")])?;
    let html = b"<html><body>Ada Example</body></html>".to_vec();
    for (bytes, name) in [
        (png.clone(), "resume.pdf"),
        (png, "resume.txt"),
        (sheet, "resume.docx"),
        (slides, "resume.odt"),
        (other, "resume.pages"),
        (html, "resume.doc"),
    ] {
        assert_eq!(
            markdown(bytes, name),
            Err(ImportError::DocFormatUnsupported),
            "{name}"
        );
    }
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
fn r4_1_a_file_with_no_text_says_so() -> Outcome {
    assert_eq!(
        markdown(odt("", "<text:p/>")?, "resume.odt"),
        Err(ImportError::DocNoText)
    );
    assert_eq!(
        markdown(" \n\t\n".into(), "resume.txt"),
        Err(ImportError::DocNoText)
    );
    assert_eq!(
        markdown(" \n\n".into(), "resume.md"),
        Err(ImportError::DocNoText)
    );
    Ok(())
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

#[test]
fn r4_1_a_line_break_inside_xml_text_is_a_space_and_a_ligature_is_its_letters() -> Outcome {
    let text = "Ada\n\tExample, ef\u{fb01}cient \u{f0e0}";
    let gold = "Ada Example, efficient\n";
    let paragraph = format!("<text:p>{text}</text:p>");
    assert_eq!(markdown(odt("", &paragraph)?, "resume.odt")?, gold);
    Ok(())
}

#[test]
fn r4_1_odt_maps_styles_spans_lists_and_table_cells() -> Outcome {
    let styles = r#"
        <style:style style:name="P1" style:family="paragraph" style:parent-style-name="Title"/>
        <style:style style:name="Title" style:family="paragraph" style:display-name="Title"/>
        <style:style style:name="T1" style:family="text"><style:text-properties fo:font-weight="bold"/></style:style>
        <style:style style:name="T2" style:family="text"><style:text-properties fo:font-style="italic" fo:font-weight="400"/></style:style>
        <style:style style:name="T3" style:family="text"><style:text-properties fo:font-weight="700"/></style:style>"#;
    let text = r#"
        <text:tracked-changes><text:p>Old job</text:p></text:tracked-changes>
        <text:p text:style-name="P1">Ada<text:s text:c="2"/>Example</text:p>
        <text:h text:outline-level="1">Experience</text:h>
        <text:p><text:span text:style-name="T1">Engineer,</text:span> <text:span text:style-name="T2">Acme</text:span><text:tab/><text:span text:style-name="T3">2019</text:span></text:p>
        <text:list><text:list-item><text:p>Built it</text:p><text:list><text:list-item><text:p>Twice</text:p></text:list-item></text:list></text:list-item></text:list>
        <text:p>One<text:line-break/>Two<svg:title>A photo &amp; <text:tab/>me</svg:title></text:p>
        <table:table><table:table-row><table:table-cell><text:p>Rust</text:p></table:table-cell><table:table-cell><text:p>9 years</text:p></table:table-cell></table:table-row></table:table>"#;
    let gold = "# Ada Example\n\n## Experience\n\n**Engineer,** *Acme* · **2019**\n\n- Built it\n- Twice\n\nOne\n\nTwo\n\nRust · 9 years\n";
    assert_eq!(markdown(odt(styles, text)?, "resume.odt")?, gold);
    Ok(())
}

#[test]
fn r4_1_odt_a_text_of_the_files_own_size_is_no_heading() -> Outcome {
    let styles = r#"
        <style:default-style style:family="graphic"><style:text-properties fo:font-size="10pt"/></style:default-style>
        <style:default-style style:family="paragraph"><style:text-properties fo:font-size="16pt"/></style:default-style>
        <text:list-level-style-bullet><style:text-properties fo:font-size="10pt"/></text:list-level-style-bullet>
        <style:style style:name="P" style:family="paragraph"><style:text-properties fo:font-size="16pt"/></style:style>"#;
    let text = r#"<text:p>I built engines for 9 years</text:p><text:p text:style-name="P">Written at sea</text:p>"#;
    let plain = "I built engines for 9 years\n\nWritten at sea\n";
    assert_eq!(markdown(odt(styles, text)?, "resume.odt")?, plain);
    Ok(())
}

#[test]
fn r4_1_odt_keeps_a_header_once_and_drops_the_page_number() -> Outcome {
    let imported = markdown(fixture("formats/desmond-achterberg.odt")?, "resume.odt")?;
    assert_eq!(imported, gold("libreoffice/desmond-achterberg.md")?);
    Ok(())
}

#[test]
fn r4_1_odt_puts_headers_first_and_footers_last() -> Outcome {
    let names = r#"xmlns:o="o" xmlns:t="t" xmlns:s="s""#;
    let styles = format!(
        "<o:styles {names}><s:master-page>
            <s:header><t:p>ada@example.com</t:p></s:header><s:header-first><t:p>ada@example.com</t:p></s:header-first>
            <s:footer><t:p>Written in May</t:p></s:footer><s:footer-first><t:p>Written at sea</t:p></s:footer-first>
        </s:master-page></o:styles>"
    );
    let content = format!("<o:text {names}><t:p>Ada Example</t:p></o:text>");
    let file = zip(&[
        ("mimetype", b"application/vnd.oasis.opendocument.text"),
        ("styles.xml", styles.as_bytes()),
        ("content.xml", content.as_bytes()),
    ])?;
    assert_eq!(
        markdown(file, "resume.odt")?,
        "ada@example.com\n\nAda Example\n\nWritten in May\n\nWritten at sea\n"
    );
    Ok(())
}

#[test]
fn r4_1_odt_from_a_mac_opens_although_its_manifest_names_a_document_type() -> Outcome {
    let manifest = b"<!DOCTYPE manifest:manifest PUBLIC \"-//OpenOffice.org//DTD Manifest 1.0//EN\" \"Manifest.dtd\"><m/>";
    let content = r#"<o:document-content xmlns:o="o" xmlns:t="t"><o:body><o:text><t:p>Ada Example</t:p></o:text></o:body></o:document-content>"#;
    let file = zip(&[
        ("mimetype", b"application/vnd.oasis.opendocument.text"),
        ("content.xml", content.as_bytes()),
        ("META-INF/manifest.xml", manifest),
    ])?;
    assert_eq!(markdown(file, "resume.odt")?, "Ada Example\n");
    Ok(())
}

#[test]
fn r4_1_odt_reads_text_however_the_xml_writes_it() -> Outcome {
    for (text, gold) in [
        ("<![CDATA[Ada & Co]]>", "Ada & Co\n"),
        (
            "Ada &#233; &#x4e2d; &amp; &lt;b&gt;",
            "Ada \u{e9} \u{4e2d} & <b>\n",
        ),
        (
            "See <text:a xlink:href=\"https://example.com\">my site</text:a>",
            "See my site\n",
        ),
        (
            r#"Ada<text:bookmark text:name="a"/> Lovelace"#,
            "Ada Lovelace\n",
        ),
    ] {
        let file = odt("", &format!("<text:p>{text}</text:p>"))?;
        assert_eq!(markdown(file, "resume.odt")?, gold, "{text}");
    }
    Ok(())
}
