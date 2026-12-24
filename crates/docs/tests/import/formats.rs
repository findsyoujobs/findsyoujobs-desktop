//! What the app reads from each kind of file, and how it tells the kinds apart.

use findsyoujobs_docs::{Format, ImportError};

use crate::build::{Outcome, docx, docx_with, fixture, gold, markdown, odt, read, word, zip};

const RUN: &str = "<w:p><w:r><w:t>Ada Example</w:t></w:r></w:p>";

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
        (
            "libreoffice/marguerite-oyelaran.docx",
            "resume.pdf",
            Format::Docx,
        ),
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
fn r4_1_a_summary_is_a_section_in_each_language_of_the_app() {
    for title in [
        "Summary",
        "Zusammenfassung",
        "Resumen",
        "Résumé",
        "Riepilogo",
        "Resumo",
        "Samenvatting",
        "Podsumowanie",
        "Резюме",
        "概要",
        "个人简介",
        "الملخص",
        "सारांश",
    ] {
        let text = format!("Ada Example, engineer\n{title}\nI built engines for 9 years.\n");
        assert_eq!(
            markdown(text.into(), "resume.txt"),
            Ok(format!(
                "# Ada Example, engineer\n\n## {title}\n\nI built engines for 9 years.\n"
            )),
            "{title}"
        );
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
fn r4_1_docx_maps_styles_runs_lists_and_table_cells() -> Outcome {
    let styles = r#"
        <w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>
        <w:style w:type="paragraph" w:styleId="T"><w:name w:val="Title"/></w:style>
        <w:style w:type="paragraph" w:styleId="H"><w:name w:val="heading 1"/><w:rPr><w:b/></w:rPr></w:style>
        <w:style w:type="paragraph" w:styleId="Mine"><w:name w:val="My heading"/><w:basedOn w:val="H"/></w:style>
        <w:style w:type="paragraph" w:styleId="L"><w:name w:val="Dots"/><w:pPr><w:numPr><w:numId w:val="4"/></w:numPr></w:pPr></w:style>
        <w:style w:type="character" w:styleId="S"><w:name w:val="Strong"/><w:rPr><w:b/></w:rPr></w:style>"#;
    let styled = |style: &str, text: &str| {
        format!(
            r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
        )
    };
    let body = [
        styled("T", "Ada Example"),
        styled("Mine", "What I did"),
        r#"<w:p><w:r><w:rPr><w:rStyle w:val="S"/></w:rPr><w:t xml:space="preserve">Engineer, </w:t></w:r><w:r><w:rPr><w:b w:val="0"/><w:i/></w:rPr><w:t>Acme</w:t></w:r><w:r><w:tab/><w:t>2019</w:t></w:r></w:p>"#.to_owned(),
        styled("L", "Built it"),
        r#"<w:p><w:pPr><w:pStyle w:val="L"/><w:numPr><w:numId w:val="0"/></w:numPr></w:pPr><w:r><w:t>No mark here</w:t></w:r></w:p>"#.to_owned(),
        r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="2"/></w:numPr></w:pPr><w:r><w:t>Sold &amp; fixed it &#8211; &lt;twice&gt;</w:t></w:r></w:p>"#.to_owned(),
        r#"<w:p><w:pPr><w:outlineLvl w:val="1"/></w:pPr><w:r><w:t>Notes</w:t></w:r></w:p>"#.to_owned(),
        r#"<w:p><w:r><w:t>One</w:t><w:br/><w:t>Two</w:t><w:cr/><w:sym w:font="Symbol" w:char="F0B7"/><w:t xml:space="preserve"> Three</w:t></w:r></w:p>"#.to_owned(),
        format!("<w:tbl><w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr><w:tr><w:tc>{}{}</w:tc><w:tc>{}</w:tc></w:tr></w:tbl>", word("Rust"), word("9 years"), word("Lead, Acme"), styled("L", "Led it"), word("2020")),
    ]
    .concat();
    let gold = "# Ada Example\n\n## What I did\n\n**Engineer,** *Acme* · 2019\n\n- Built it\n\nNo mark here\n\n- Sold & fixed it – <twice>\n\n### Notes\n\nOne\n\nTwo\n\n- Three\n\nRust · 9 years\n\nLead, Acme · 2020\n\n- Led it\n";
    assert_eq!(
        markdown(docx_with(&body, &[("styles", styles)])?, "resume.docx")?,
        gold
    );
    Ok(())
}

#[test]
fn r4_1_docx_headings_come_from_sizes_when_the_writer_used_no_styles() -> Outcome {
    let sized = |size: u32, text: &str| {
        format!(r#"<w:p><w:r><w:rPr><w:sz w:val="{size}"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#)
    };
    let body = [
        sized(40, "Ada Example"),
        sized(26, "What I did"),
        sized(
            20,
            "I built engines for 9 years, and all of them still run.",
        ),
    ]
    .concat();
    let gold = "# Ada Example\n\n## What I did\n\nI built engines for 9 years, and all of them still run.\n";
    assert_eq!(markdown(docx(&body)?, "resume.docx")?, gold);
    Ok(())
}

#[test]
fn r4_1_docx_headings_keep_their_order_under_the_name() -> Outcome {
    let styles = r#"
        <w:style w:type="paragraph" w:styleId="T"><w:name w:val="Title"/></w:style>
        <w:style w:type="paragraph" w:styleId="1"><w:name w:val="heading 1"/></w:style>
        <w:style w:type="paragraph" w:styleId="2"><w:name w:val="heading 2"/></w:style>
        <w:style w:type="paragraph" w:styleId="L"><w:pPr><w:numId w:val="4"/></w:pPr><w:rPr><w:sz w:val="40"/></w:rPr></w:style>"#;
    let line = |style: &str, size: u32, text: &str| {
        format!(
            r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:rPr><w:sz w:val="{size}"/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#
        )
    };
    let words = line("", 20, "I built engines for 9 years");
    let cases = [
        (
            vec![
                line("T", 20, "Ada"),
                line("1", 20, "Work I did"),
                line("2", 20, "Acme"),
            ],
            "# Ada\n\n## Work I did\n\n### Acme",
        ),
        (
            vec![line("1", 40, "Ada"), line("2", 20, "Work I did")],
            "# Ada\n\n## Work I did",
        ),
        (
            vec![line("1", 20, "Work I did"), line("1", 20, "Things I know")],
            "## Work I did\n\n## Things I know",
        ),
        (
            vec![line("", 40, "Ada"), line("1", 20, "Work I did")],
            "# Ada\n\n## Work I did",
        ),
        (
            vec![line("1", 20, "Ada"), line("L", 40, "Engines")],
            "# Ada\n\n- Engines",
        ),
        (
            vec![line("1", 20, "Ada"), line("", 26, "Work I did")],
            "# Ada\n\n## Work I did",
        ),
        (
            vec![line("1", 20, "Ada"), line("1", 20, " "), line("T", 20, " ")],
            "# Ada",
        ),
    ];
    for (lines, gold) in cases {
        let body = lines.concat() + &words;
        assert_eq!(
            markdown(docx_with(&body, &[("styles", styles)])?, "resume.docx")?,
            format!("{gold}\n\nI built engines for 9 years\n")
        );
    }
    Ok(())
}

#[test]
fn r4_1_docx_a_table_row_is_1_line_unless_2_cells_hold_lists_or_text_of_their_own() -> Outcome {
    let bullet = r#"<w:p><w:pPr><w:numId w:val="2"/></w:pPr><w:r><w:t>Built it</w:t></w:r></w:p>"#;
    let row = |cells: &[String]| {
        let cells: String = cells
            .iter()
            .map(|cell| format!("<w:tc>{cell}</w:tc>"))
            .collect();
        docx(&format!("<w:tbl><w:tr>{cells}</w:tr></w:tbl>"))
    };
    let cases = [
        (
            vec![word("Acme"), String::new(), word("2019")],
            "Acme · 2019\n",
        ),
        (
            vec![word("Acme") + bullet, word("2019")],
            "Acme · 2019\n\n- Built it\n",
        ),
        (
            vec![word("Acme") + bullet, word("Leeds") + &word("2019")],
            "Acme\n\n- Built it\n\nLeeds\n\n2019\n",
        ),
        (
            vec![bullet.to_owned(), word("2019")],
            "- Built it\n\n2019\n",
        ),
    ];
    for (cells, gold) in cases {
        assert_eq!(markdown(row(&cells)?, "resume.docx")?, gold);
    }
    let named = r#"<w:p><w:pPr><w:numId w:val="2"/></w:pPr><w:r><w:t>Skills</w:t></w:r></w:p>"#;
    assert_eq!(markdown(docx(named)?, "resume.docx")?, "- Skills\n");
    Ok(())
}

#[test]
fn r4_1_docx_keeps_a_header_and_a_footer_once_and_drops_the_page_number() -> Outcome {
    let mail = word("ada@example.com | +1 312 555 0100");
    let field = |code: &str| {
        format!(
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText> {code} </w:instrText></w:r><w:r><w:t>1</w:t></w:r>"#
        )
    };
    let number = format!(
        "<w:p><w:r><w:t>Page </w:t></w:r>{}<w:r><w:t> of </w:t></w:r>{}</w:p>",
        field("PAGE"),
        field("NUMPAGES")
    );
    let simple =
        r#"<w:p><w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p>"#;
    let cited = format!(
        "<w:p><w:r><w:t>References are on page </w:t></w:r>{}</w:p>",
        field("PAGEREF refs")
    );
    let foot = format!("{number}{simple}{}", word("Written in May"));
    let parts = [
        ("header", mail.as_str()),
        ("header", mail.as_str()),
        ("footer", foot.as_str()),
    ];
    let gold = "ada@example.com | +1 312 555 0100\n\nAda Example\n\nReferences are on page 1\n\nWritten in May\n";
    assert_eq!(
        markdown(docx_with(&format!("{RUN}{cited}"), &parts)?, "resume.docx")?,
        gold
    );
    Ok(())
}

#[test]
fn r4_1_docx_shows_a_text_box_once_and_hides_deleted_text() -> Outcome {
    let body = format!(
        r#"<w:p><w:r><w:t>Ada</w:t></w:r><w:r><w:AlternateContent><w:Choice><w:txbxContent>{0}</w:txbxContent></w:Choice><w:Fallback><w:txbxContent>{0}</w:txbxContent></w:Fallback></w:AlternateContent></w:r><w:r><w:t xml:space="preserve"> Example</w:t></w:r></w:p>
        <w:p><w:del><w:r><w:delText>Old job</w:delText><w:t>Old job</w:t></w:r></w:del><w:moveFrom><w:r><w:t>Moved</w:t></w:r></w:moveFrom><w:ins><w:r><w:t>New</w:t></w:r></w:ins><w:del><w:r><w:br/></w:r></w:del><w:r><w:t xml:space="preserve"> job</w:t></w:r></w:p>"#,
        word("ada@example.com")
    );
    assert_eq!(
        markdown(docx(&body)?, "resume.docx")?,
        "ada@example.com\n\nAda Example\n\nNew job\n"
    );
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
            <s:header><t:p>ada@example.com</t:p></s:header><s:header-left><t:p>ada@example.com</t:p></s:header-left><s:header-first><t:p>ada@example.com</t:p></s:header-first>
            <s:footer><t:p>Written in May</t:p></s:footer><s:footer-left><t:p>Written in Leeds</t:p></s:footer-left><s:footer-first><t:p>Written at sea</t:p></s:footer-first>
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
        "ada@example.com\n\nAda Example\n\nWritten in May\n\nWritten in Leeds\n\nWritten at sea\n"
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
