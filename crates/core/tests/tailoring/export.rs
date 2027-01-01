//! The PDFs that the real Chrome prints. The app has no pipe to Chrome on Windows yet, so these run
//! on macOS and Linux.
#![cfg(unix)]

#[path = "../common/closing.rs"]
mod closing;
#[path = "../common/processes.rs"]
mod processes;
#[path = "../../../cdp/tests/program/mod.rs"]
mod program;

use std::path::Path;

use closing::close_without_a_wait;
use findsyoujobs_core::browser::installed_at;
use findsyoujobs_core::secrets::Secrets;
use findsyoujobs_docs::{Format, import};
use findsyoujobs_fake_llm::FakeLlm;
use processes::chrome_is_gone;
use program::write_program;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::model::streamed;
use crate::{App, Outcome, RESUME};

impl App {
    /// Ends the app's Chrome, and proves that none is left on its folder.
    async fn close_chrome(&self) -> Outcome {
        close_without_a_wait(&self.ctx.browser, &self.chrome).await?;
        chrome_is_gone(self.folder()).await
    }
}

/// A resume with every line it can have, on paper, and what the PDF says when it is read back.
async fn printed(resume: &str, answer: &str) -> Outcome<(Vec<u8>, String, String)> {
    printed_by(&App::with(resume).await?, answer).await
}

async fn printed_by(app: &App, answer: &str) -> Outcome<(Vec<u8>, String, String)> {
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

/// How many lines of the resume a model can choose.
fn count_lines(resume: &str) -> Outcome<usize> {
    let master = findsyoujobs_docs::Master::read(resume).ok_or("no sections")?;
    let numbered = master.numbered();
    Ok(numbered
        .lines()
        .filter(|line| line.starts_with('['))
        .count())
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

/// 2 of 12,482 starts of Chrome on 1 Mac stood still for good.
#[tokio::test(flavor = "multi_thread")]
async fn a_resume_is_printed_though_chrome_stands_still_at_its_first_start() -> Outcome {
    let folder = TempDir::new()?;
    let chrome = installed_at().into_iter().find(|chrome| chrome.is_file());
    let chrome = chrome.ok_or("this computer has no Google Chrome")?;
    let stands_still_once = folder.path().join("stands-still-once");
    let script = format!(
        "#!/bin/sh\nmkdir \"$0.started\" 2>/dev/null && exec sleep 600\nexec '{}' \"$@\"\n",
        chrome.display()
    );
    write_program(&stands_still_once, &script)?;
    let (fake, secrets) = (FakeLlm::start().await?, Secrets::in_memory()?);
    let app = App::on(folder, fake, secrets, vec![stands_still_once]).await?;
    let (_, read, html) = printed_by(&app.ready_with(RESUME).await?, &whole(6)).await?;
    assert_eq!(letters(&read), shown(&html));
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
    let (pdf, read, html) = printed(&resume, &whole(count_lines(&resume)?)).await?;
    assert!(read.chars().any(|c| ('\u{900}'..='\u{97f}').contains(&c)));
    assert_eq!(letters(&read), shown(&html));
    assert!(has_only_embedded_fonts(&pdf));
    Ok(())
}

const ARABIC: &str = "\
# ليلى حداد

layla@example.com | +971 50 123 4567 | دبي، الإمارات

## الملخص

مهندسة برمجيات لديها 6 سنوات من الخبرة في أنظمة الدفع. بنت دفاتر تسوي 4 ملايين تحويل يوميًا.

## الخبرة

**مهندسة أولى، شركة النور، 2021 - 2024**

- نقلت 40 خدمة إلى Apache Kafka دون فقدان أي رسالة، ثم كتبت الدليل الذي تستخدمه 5 فرق أخرى اليوم عند نقل خدماتها من الخادم القديم إلى الجديد
- خفضت زمن التشغيل الليلي بنسبة 85% من 6 ساعات (360 دقيقة) إلى 54 دقيقة
- البريد الإلكتروني للفريق payments@noor.example والموقع noor.example/jobs

**مهندسة، بنك الميناء، 2018 - 2021**

- كتبت خدمة المبالغ المستردة بلغة Go

## التعليم

بكالوريوس علوم الحاسوب، جامعة الشارقة، 2018

## المهارات

- **البيانات:** Redis، Postgres، Kafka
";
const HEBREW: &str = "\
# נועה לוי

noa@example.com | +972 50 123 4567 | תל אביב

## Summary

מהנדסת תוכנה עם 6 שנות ניסיון במערכות תשלום.

## Experience

**מהנדסת בכירה, אור בע\"מ, 2021 - 2024**

- העבירה 40 שירותים אל Apache Kafka בלי לאבד הודעה
- קיצרה את הריצה הלילית ב-85% (360 דקות) עד 54 דקות
- Wrote the refunds service for בנק הנמל in Go

## Skills

- **Data:** Redis, Postgres, Kafka
";

#[tokio::test(flavor = "multi_thread")]
async fn a_resume_written_from_right_to_left_reads_back_as_it_was_written() -> Outcome {
    for resume in [ARABIC, HEBREW] {
        let (pdf, read, _) = printed(resume, &whole(count_lines(resume)?)).await?;
        assert_eq!(read, resume);
        assert!(has_only_embedded_fonts(&pdf));
    }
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
