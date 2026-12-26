use findsyoujobs_cdp::page::{Paper, PdfOptions};

use crate::rig::{Outcome, Rig, done, refused};
use crate::site::fixture;

const A4: PdfOptions = PdfOptions {
    paper: Paper::A4,
    margin_block_mm: 15.0,
    margin_inline_mm: 15.0,
};

#[tokio::test]
async fn html_prints_to_a_pdf_of_the_paper_it_asks_for() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.blank().await?;
    let html = std::fs::read_to_string(fixture("resume.html"))?;
    let letter = PdfOptions {
        paper: Paper::Letter,
        ..A4
    };
    for (options, size) in [(A4, "[0 0 595.91998 841.91998]"), (letter, "[0 0 612 792]")] {
        let pdf = done(page.print_pdf(&html, &options)).await?;
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-"));
        assert_eq!(text.matches(size).count(), 2, "{size}");
    }
    Ok(())
}

#[tokio::test]
async fn a_page_with_a_broken_image_does_not_print() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.blank().await?;
    let html = "<!doctype html><img src='data:image/png;base64,broken'>";
    let broken = refused(page.print_pdf(html, &A4)).await?;
    assert_eq!(broken.code(), "load_failed", "{broken}");
    Ok(())
}

#[tokio::test]
async fn a_screenshot_is_a_png() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.at("apply.html").await?;
    let png = done(page.screenshot()).await?;
    assert!(png.starts_with(b"\x89PNG\r\n"));
    Ok(())
}
