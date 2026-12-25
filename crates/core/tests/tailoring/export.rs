use std::path::Path;

use findsyoujobs_core::browser::Host;
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::error::ErrorCode;
use findsyoujobs_docs::{Format, import};
use serde_json::{Value, json};

use crate::model::streamed;
use crate::{App, Outcome, RESUME, code};

/// A resume with every line it can have, on paper, and what the PDF says when it is read back.
async fn printed(resume: &str, answer: &str) -> Outcome<(Vec<u8>, String, String)> {
    let app = App::with(resume).await?;
    app.fake.script(streamed(answer));
    let id = app.applied().await?;
    let written = app.settled(&id).await?;
    let document = &written["document"];
    let input = json!({ "id": document["id"] });
    let file = app.call("documents.export_pdf", input).await?;
    app.close_chrome().await?;
    let path = file["path"].as_str().ok_or("no path")?;
    assert_eq!(
        Path::new(path).file_name(),
        file["filename"].as_str().map(AsRef::as_ref)
    );
    let pdf = std::fs::read(path)?;
    let read = import(pdf.clone(), "resume.pdf").await?;
    assert_eq!(read.format, Format::Pdf);
    let html = document["html"].as_str().ok_or("no html")?;
    Ok((pdf, read.markdown, html.to_owned()))
}

/// The letters and digits of a page's text, in its order.
fn shown(html: &str) -> String {
    let mut text = String::new();
    let mut is_tag = false;
    for c in html.chars() {
        match c {
            '<' => is_tag = true,
            '>' => is_tag = false,
            _ if !is_tag => text.push(c),
            _ => {}
        }
    }
    let text = text.replace("&amp;", "&").replace("&quot;", "\"");
    letters(&text.replace("&lt;", "<").replace("&gt;", ">"))
}

fn letters(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}

fn count(pdf: &[u8], words: &str) -> usize {
    pdf.windows(words.len())
        .filter(|bytes| *bytes == words.as_bytes())
        .count()
}

/// Every font of the file carries its own shapes, so it looks the same on every computer. A Type 3
/// font is made of them.
fn has_only_embedded_fonts(pdf: &[u8]) -> bool {
    let files = count(pdf, "/FontFile2") + count(pdf, "/FontFile3");
    let outside = count(pdf, "/Subtype /TrueType") + count(pdf, "/Subtype /Type1");
    files > 0 && files == count(pdf, "/Subtype /CIDFontType2") && outside == 0
}

fn whole(lines: usize) -> String {
    let lines: Vec<Value> = (1..=lines).map(|id| json!({ "id": id })).collect();
    json!({ "lines": lines }).to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_pdf_says_what_the_preview_says_in_its_order_with_its_own_fonts() -> Outcome {
    let (pdf, read, html) = printed(RESUME, &whole(6)).await?;
    assert_eq!(letters(&read), shown(&html));
    assert_eq!(count(&pdf, "/Type /Page\n"), 1);
    assert!(has_only_embedded_fonts(&pdf));
    assert_eq!(count(&pdf, "/Creator"), 0);
    assert_eq!(count(&pdf, "/Producer"), 0);
    assert_eq!(count(&pdf, "Skia"), 0);
    assert_eq!(count(&pdf, "HeadlessChrome"), 0);
    assert_eq!(count(&pdf, "/Title (Asha Verma resume)"), 1);
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_long_resume_takes_2_pages_and_loses_no_line() -> Outcome {
    let mut resume = RESUME.to_owned() + "\n## Projects\n\n";
    for project in 1..=45 {
        resume.push_str(&format!(
            "- Shipped project {project} for the payments team\n"
        ));
    }
    let (pdf, read, html) = printed(&resume, &whole(51)).await?;
    assert_eq!(count(&pdf, "/Type /Page\n"), 2);
    assert_eq!(letters(&read), shown(&html));
    assert!(read.contains("project 45"));
    assert!(has_only_embedded_fonts(&pdf));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_resume_in_devanagari_keeps_its_letters_in_the_pdf() -> Outcome {
    let fixture = "../docs/tests/fixtures/resumes/libreoffice/kaveri-nandgiri.md";
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture);
    let resume = std::fs::read_to_string(fixture)?;
    let master = findsyoujobs_docs::Master::read(&resume).ok_or("no sections")?;
    let lines = master
        .numbered()
        .lines()
        .filter(|line| line.starts_with('['))
        .count();
    let (pdf, read, html) = printed(&resume, &whole(lines)).await?;
    assert!(read.chars().any(|c| ('\u{900}'..='\u{97f}').contains(&c)));
    assert_eq!(letters(&read), shown(&html));
    assert!(has_only_embedded_fonts(&pdf));
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_export_replaces_no_file_and_an_edit_is_in_it() -> Outcome {
    let app = App::with(RESUME).await?;
    let (_, resume) = app.written().await?;
    let id = &resume["document"]["id"];
    let export = || app.call("documents.export_pdf", json!({ "id": id }));
    assert_eq!(
        export().await?["filename"],
        "Asha Verma Resume - Kelpie Pay.pdf"
    );
    let edited = "# Asha / Verma: \"A\"\n\n## Skills\n\n- Typed by hand, on a quiet afternoon in Pune\n- Then read again from the first line to the last, and sent to nobody";
    let input = json!({ "id": id, "markdown": edited });
    app.call("documents.update", input).await?;
    let second = export().await?;
    assert_eq!(second["filename"], "Asha Verma A Resume - Kelpie Pay.pdf");
    let third = export().await?;
    assert_eq!(
        third["filename"],
        "Asha Verma A Resume - Kelpie Pay (2).pdf"
    );
    app.close_chrome().await?;
    let pdf = std::fs::read(third["path"].as_str().ok_or("no path")?)?;
    let read = import(pdf, "resume.pdf").await?;
    assert_eq!(
        letters(&read.markdown),
        shown(&findsyoujobs_docs::html(edited))
    );
    assert_eq!(
        std::fs::read_dir(app.folder().join("Downloads"))?.count(),
        3
    );
    Ok(())
}

#[tokio::test]
async fn an_export_with_no_chrome_or_of_no_resume_says_so() -> Outcome {
    let mut app = App::with(RESUME).await?;
    let (_, resume) = app.written().await?;
    let input = json!({ "id": resume["document"]["id"] });
    let nowhere = vec![app.folder().join("no-chrome")];
    let host = Host::new(nowhere, app.folder(), Clock::start(0).into());
    app.ctx.browser = host.into();
    let export = findsyoujobs_core::documents::export_pdf;
    let of = |input: &Value| serde_json::from_value(input.clone());
    let missing = export(app.ctx.clone(), of(&input)?).await;
    assert_eq!(code(missing), Some(ErrorCode::BrowserMissing));
    let none = json!({ "id": "none" });
    let unknown = export(app.ctx.clone(), of(&none)?).await;
    assert_eq!(code(unknown), Some(ErrorCode::UnknownDocument));
    Ok(())
}
