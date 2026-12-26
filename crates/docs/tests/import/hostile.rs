//! Files built to break their reader, and files that are broken. Each gets its own error, in time.

use std::future::{Future, poll_fn};
use std::io::Write;
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use findsyoujobs_docs::{ImportError, import, import_within};
use flate2::Compression;
use flate2::write::ZlibEncoder;

use crate::build::{Outcome, Pdf, docx, docx_with, fixture, markdown, odt, text, word, zip};

const MIB: usize = 1024 * 1024;
const LIMIT: Duration = Duration::from_secs(10);
const WORDS: &str =
    "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen";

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

fn deflated(bytes: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(bytes)?;
    encoder.finish()
}

/// A page whose forms call each other 20 times on each level. With 8 levels it draws 20 to the power
/// of 8 times.
fn looping_pdf(levels: usize) -> Vec<u8> {
    let mut pdf = Pdf::new();
    let mut form = pdf.stream("/Type/XObject/Subtype/Form/BBox[0 0 9 9]", b"0 0 m 1 1 l n");
    for _ in 1..levels {
        let resources = format!(
            "/Type/XObject/Subtype/Form/BBox[0 0 9 9]/Resources<</XObject<</X {form} 0 R>>>>"
        );
        form = pdf.stream(&resources, "/X Do ".repeat(20).as_bytes());
    }
    pdf.page(&"/X Do ".repeat(20), &format!("/XObject<</X {form} 0 R>>"));
    pdf.finish()
}

fn pdf_with(content: &str, resources: &str) -> Vec<u8> {
    let mut pdf = Pdf::new();
    pdf.page(content, resources);
    pdf.finish()
}

#[test]
fn r4_2_a_pdf_form_that_draws_itself_is_drawn_once_and_forms_17_deep_are_refused() {
    let form = "/Type/XObject/Subtype/Form/BBox[0 0 612 792]";
    let mut pdf = Pdf::new();
    let own = 5;
    let words = text(1, 11.0, 72.0, 700.0, WORDS) + "/X Do";
    let number = pdf.stream(
        &format!("{form}/Resources<</Font<</F1 3 0 R>>/XObject<</X {own} 0 R>>>>"),
        words.as_bytes(),
    );
    assert_eq!(number, own);
    pdf.page("/X Do", &format!("/XObject<</X {own} 0 R>>"));
    assert_eq!(
        markdown(pdf.finish(), "resume.pdf"),
        Ok(format!("{WORDS}\n"))
    );

    let nested = |depth: usize| {
        let mut pdf = Pdf::new();
        let words = text(1, 11.0, 72.0, 700.0, WORDS);
        let mut inner = pdf.stream(
            &format!("{form}/Resources<</Font<</F1 3 0 R>>>>"),
            words.as_bytes(),
        );
        for _ in 1..depth {
            inner = pdf.stream(
                &format!("{form}/Resources<</XObject<</X {inner} 0 R>>>>"),
                b"/X Do",
            );
        }
        pdf.page("/X Do", &format!("/XObject<</X {inner} 0 R>>"));
        markdown(pdf.finish(), "resume.pdf")
    };
    assert_eq!(nested(16), Ok(format!("{WORDS}\n")));
    assert_eq!(nested(17), Err(ImportError::DocUnsafe));
}

/// A page of text that fills `size` bytes with blanks behind it.
fn blank_page(size: usize) -> Vec<u8> {
    let mut page = text(1, 11.0, 72.0, 700.0, WORDS).into_bytes();
    page.resize(size, b' ');
    page
}

fn page_packed_as(filter: &str, data: &[u8]) -> Result<String, ImportError> {
    let mut pdf = Pdf::new();
    let content = pdf.stream(&format!("/Filter{filter}"), data);
    pdf.page_of(content, "");
    markdown(pdf.finish(), "resume.pdf")
}

/// Bytes that no packing makes smaller.
fn noise(size: usize) -> Vec<u8> {
    let mut state = 1_u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        state.to_be_bytes()[0]
    };
    (0..size).map(|_| next()).collect()
}

#[test]
fn r4_2_a_pdf_stream_may_inflate_to_40_mib_and_not_1_byte_more() -> Outcome {
    let flate = "/FlateDecode";
    let largest = deflated(&blank_page(40 * MIB))?;
    assert_eq!(page_packed_as(flate, &largest), Ok(format!("{WORDS}\n")));
    let bomb = deflated(&blank_page(40 * MIB + 1))?;
    assert_eq!(page_packed_as(flate, &bomb), Err(ImportError::DocUnsafe));
    let twice = deflated(&bomb)?;
    assert_eq!(
        page_packed_as("[/FlateDecode/FlateDecode]", &twice),
        Err(ImportError::DocUnsafe)
    );
    Ok(())
}

#[test]
fn r4_2_a_pdf_stream_with_no_zlib_header_or_a_false_one_is_measured_too() -> Outcome {
    let packed = |size: usize| deflated(&blank_page(size)).map(|zlib| zlib[2..].to_vec());
    let bomb = packed(41 * MIB)?;
    let small = packed(1000)?;
    let words = Ok(format!("{WORDS}\n"));
    assert_eq!(page_packed_as("/FlateDecode", &small), words);
    assert_eq!(
        page_packed_as("/FlateDecode", &bomb),
        Err(ImportError::DocUnsafe)
    );
    let stored_block = [&[0x78, 0x20, 0x00, 0xdf, 0xff], &[b' '; 0x20][..]].concat();
    let behind = |data: &[u8]| [&stored_block[..], data].concat();
    assert_eq!(page_packed_as("/FlateDecode", &behind(&small)), words);
    assert_eq!(
        page_packed_as("/FlateDecode", &behind(&bomb)),
        Err(ImportError::DocUnsafe)
    );
    Ok(())
}

#[test]
fn r4_2_the_streams_of_a_pdf_may_inflate_to_256_mib_together() -> Outcome {
    let blanks = deflated(&vec![b' '; 36 * MIB])?;
    let with = |streams: usize| {
        let mut pdf = Pdf::new();
        for _ in 0..streams {
            pdf.stream("/Filter/FlateDecode", &blanks);
        }
        pdf.page(&text(1, 11.0, 72.0, 700.0, WORDS), "");
        markdown(pdf.finish(), "resume.pdf")
    };
    assert_eq!(with(7), Ok(format!("{WORDS}\n")));
    assert_eq!(with(8), Err(ImportError::DocUnsafe));
    Ok(())
}

#[test]
fn r4_2_a_bomb_that_the_file_does_not_list_is_refused() -> Outcome {
    let with = |size: usize| -> Result<_, Box<dyn std::error::Error>> {
        let bomb = deflated(&vec![b' '; size])?;
        let mut pdf = Pdf::new();
        pdf.unlisted = [
            b"9 0 obj\n<</Type/XRef/W[1 1 1]/Filter/FlateDecode>>\nstream\r\n",
            &bomb[..],
            b"\nendstream\nendobj",
        ]
        .concat();
        pdf.page(&text(1, 11.0, 72.0, 700.0, WORDS), "");
        Ok(markdown(pdf.finish(), "resume.pdf"))
    };
    assert_eq!(with(30 * MIB)?, Ok(format!("{WORDS}\n")));
    assert_eq!(with(41 * MIB)?, Err(ImportError::DocUnsafe));
    Ok(())
}

#[test]
fn r4_2_a_pdf_with_65_open_streams_is_refused() {
    let with = |open: usize| {
        let mut pdf = Pdf::new();
        pdf.unlisted = format!("% {}", "stream ".repeat(open - 1)).into();
        pdf.page(&text(1, 11.0, 72.0, 700.0, WORDS), "");
        markdown(pdf.finish(), "resume.pdf")
    };
    assert_eq!(with(64), Ok(format!("{WORDS}\n")));
    assert_eq!(with(65), Err(ImportError::DocUnreadable));
}

/// A PDF whose catalog and page tree stand in an object stream, with `fill` behind them.
fn packed_objects(filter: &str, pack: impl Fn(&[u8]) -> Vec<u8>, fill: &[u8]) -> Vec<u8> {
    let objects = b"1 0 2 30 <</Type/Catalog/Pages 2 0 R>>  <</Type/Pages/Count 0/Kids[]>>";
    let data = pack(&[objects, fill].concat());
    let mut out = format!(
        "%PDF-1.7\n3 0 obj\n<</N 2/F#69rst 9/Filter{filter}/Length {}>>\nstream\n",
        data.len()
    )
    .into_bytes();
    out.extend(data);
    out.extend(b"\nendstream\nendobj\n");
    let start = out.len();
    let entry = |kind: u8, place: usize, index: u8| {
        let place = u32::try_from(place).unwrap_or(u32::MAX).to_be_bytes();
        [&[kind], &place[..], &[index]].concat()
    };
    let table = [
        entry(0, 0, 0),
        entry(2, 3, 0),
        entry(2, 3, 1),
        entry(1, 9, 0),
        entry(1, start, 0),
    ]
    .concat();
    out.extend(
        format!(
            "4 0 obj\n<</Type/XRef/Size 5/W[1 4 1]/Root 1 0 R/Length {}>>\nstream\n",
            table.len()
        )
        .bytes(),
    );
    out.extend(table);
    out.extend(format!("\nendstream\nendobj\nstartxref\n{start}\n%%EOF\n").bytes());
    out
}

#[test]
fn r4_2_packed_objects_that_cannot_be_measured_get_a_small_limit() {
    let open = Err(ImportError::PdfNoText);
    let refused = Err(ImportError::DocUnsafe);
    let read = |filter: &str, pack: &dyn Fn(&[u8]) -> Vec<u8>, fill: &[u8]| {
        markdown(packed_objects(filter, pack, fill), "resume.pdf")
    };
    let flate = |bytes: &[u8]| deflated(bytes).unwrap_or_default();
    let with_tail = |tail: usize| move |bytes: &[u8]| [flate(bytes), vec![0; tail]].concat();
    let large = noise(140_000);
    let spaces = |size: usize| vec![b' '; size];
    assert_eq!(read("/FlateDecode", &flate, &spaces(30 * MIB)), open);
    assert_eq!(read("/FlateDecode", &flate, &spaces(41 * MIB)), refused);
    assert_eq!(read("/FlateDecode", &flate, &large), open);
    let (line_ends, zlib_header, zlib_sum) = (2, 2, 4);
    let tail = 128 * 1024 - line_ends - zlib_header - zlib_sum;
    assert_eq!(read("/FlateDecode", &with_tail(tail), &large), open);
    assert_eq!(read("/FlateDecode", &with_tail(tail + 1), &large), refused);

    let runs = |bytes: &[u8]| {
        let mut out = vec![u8::try_from(bytes.len() - 1).unwrap_or(0)];
        out.extend(bytes);
        out.push(128);
        out
    };
    let filled = |size: usize| {
        move |bytes: &[u8]| {
            let mut out = runs(bytes);
            out.resize(size - "\n\n".len(), 0);
            out
        }
    };
    let disguised = |bytes: &[u8]| [&[3, 0], &filled(140_000)(bytes)[..]].concat();
    assert_eq!(read("/RunLengthDecode", &filled(128 * 1024), &[]), open);
    assert_eq!(
        read("/RunLengthDecode", &filled(128 * 1024 + 1), &[]),
        refused
    );
    assert_eq!(read("/RunLengthDecode", &disguised, &[]), refused);
}

#[test]
fn r4_2_a_pdf_stream_over_128_kib_in_a_packing_the_app_cannot_measure_is_refused() {
    let with = |dict: &str, size: usize| {
        let mut pdf = Pdf::new();
        pdf.stream(dict, &noise(size));
        pdf.page(&text(1, 11.0, 72.0, 700.0, WORDS), "");
        markdown(pdf.finish(), "resume.pdf")
    };
    let words = Ok(format!("{WORDS}\n"));
    assert_eq!(with("/Filter/RunLengthDecode", 128 * 1024), words);
    assert_eq!(
        with("/Filter/RunLengthDecode", 128 * 1024 + 1),
        Err(ImportError::DocUnsafe)
    );
    let photo = "/Type/XObject/Subtype/Image/Filter/DCTDecode/Width 1/Height 1";
    assert_eq!(with(photo, 200_000), words);
}

#[test]
fn r4_2_a_pdf_that_repeats_1_long_text_until_it_fills_the_memory_is_refused() {
    let long = "a".repeat(100_000);
    let content = format!(
        "/Span<</ActualText({long})>>BDC {}EMC ",
        text(1, 9.0, 72.0, 700.0, "x")
    )
    .repeat(30);
    assert_eq!(
        markdown(pdf_with(&content, ""), "resume.pdf"),
        Err(ImportError::DocTooLarge)
    );
}

/// hayro-font 0.6.0 adds 1 to the largest number a font can name. That panics in a debug build and
/// wraps in a release one.
#[test]
fn p21_a_panic_inside_a_parser_is_an_unreadable_file() {
    let mut pdf = Pdf::new();
    let form = pdf.stream(
        "/Type/XObject/Subtype/Form/BBox[0 0 612 792]/Resources<</Font<</F1<</Type/Font/Subtype/TrueType/BaseFont/A/Encoding<</Differences[9223372036854775807/a/b]>>>>>>>>",
        text(1, 11.0, 72.0, 700.0, WORDS).as_bytes(),
    );
    pdf.page("/X Do", &format!("/XObject<</X {form} 0 R>>"));
    let result = markdown(pdf.finish(), "resume.pdf");
    let expected = if cfg!(debug_assertions) {
        Err(ImportError::DocUnreadable)
    } else {
        Ok(format!("{WORDS}\n"))
    };
    assert_eq!(result, expected);
}

#[test]
fn jr_8_a_pdf_of_2000_pages_gives_all_its_text() -> Outcome {
    let mut pdf = Pdf::new();
    for page in 1..=2000 {
        let line = format!("- Page {page}: {WORDS}");
        pdf.page(&text(1, 11.0, 72.0, 400.0, &line), "");
    }
    let imported = markdown(pdf.finish(), "resume.pdf")?;
    let pages: Vec<&str> = imported.lines().collect();
    assert_eq!(pages.len(), 2000);
    assert_eq!(pages[1999], format!("- Page 2000: {WORDS}"));
    Ok(())
}

#[test]
fn r4_2_a_parse_stops_when_its_time_is_up() {
    let result = import_within(looping_pdf(3), "resume.pdf", Duration::from_millis(5));
    assert_eq!(result, Err(ImportError::DocTimedOut));
}

/// The clock of the runtime stands still until the test moves it.
#[test]
fn r4_2_an_import_leaves_the_caller_s_thread_free_and_gives_up_at_10_s() -> Outcome {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()?;
    runtime.block_on(async {
        let mut work = pin!(import(looping_pdf(8), "resume.pdf"));
        let mut state = async || poll_fn(|context| Poll::Ready(work.as_mut().poll(context))).await;
        assert_eq!(state().await, Poll::Pending);
        tokio::time::advance(LIMIT - Duration::from_millis(1)).await;
        assert_eq!(state().await, Poll::Pending);
        tokio::time::advance(Duration::from_millis(1)).await;
        assert_eq!(state().await, Poll::Ready(Err(ImportError::DocTimedOut)));
    });
    runtime.shutdown_background();
    Ok(())
}
