use std::fs;

use findsyoujobs_core::browser::{Jar, Page, Paper, PdfOptions};
use findsyoujobs_core::clock::Deadline;

use crate::rig::{Outcome, Rig, act, path, typed};
use crate::site::fixture;
use crate::waits::{MINUTE, within};

#[tokio::test]
async fn the_host_prints_a_resume_fills_every_kind_of_field_with_it_and_reads_the_confirmation()
-> Outcome {
    let rig = Rig::start().await?;
    let html = fs::read_to_string(fixture("resume.html"))?;
    let options = PdfOptions {
        paper: Paper::A4,
        margin_block_mm: 12.0,
        margin_inline_mm: 12.0,
    };
    let pdf = within(MINUTE, rig.host()?.print_pdf(html, options)).await??;
    assert!(pdf.starts_with(b"%PDF-"), "{} bytes", pdf.len());
    let resume = rig.data.path().join("resume.pdf");
    fs::write(&resume, &pdf)?;

    let tab = rig.at(Jar::Profile, "apply.html").await?;
    let texts = [
        ("#name", "Asha Rao"),
        ("#email", "asha@example.com"),
        ("#phone", "+1 555 0123"),
        ("#why", "I ship.\nI listen."),
        ("#city-inside", "Pune"),
        ("#heard-inside", "A friend"),
    ];
    for (field, text) in texts {
        let plan = typed(text);
        let type_text = |page: Page| async move {
            let field = page.wait_for(field).await?;
            page.type_text(&field, &plan).await
        };
        assert_eq!(act(&tab, type_text).await?, text, "{field}");
    }
    let choose = |page: Page| async move {
        let country = page.find("#country").await?;
        page.select_option(&country, "United States").await?;
        for choice in ["#visa-no", "#terms"] {
            let choice = page.find(choice).await?;
            page.set_checked(&choice, true, &path()).await?;
        }
        Ok(())
    };
    act(&tab, choose).await?;
    let attach = |page: Page| async move {
        let field = page.find("#resume").await?;
        page.upload(&field, &[resume]).await
    };
    act(&tab, attach).await?;
    let submit = |page: Page| async move {
        let before = page.mark();
        let button = page.find("#submit").await?;
        page.click(&button, &path()).await?;
        page.loaded_after(before).await?;
        let said = page.find("#confirmation").await?;
        let received = page.find("#received").await?;
        Ok((page.text_of(&said).await?, page.text_of(&received).await?))
    };
    let (said, received) = within(MINUTE, tab.run(Deadline::PAGE_LOAD, submit)).await??;

    assert_eq!(said, "Application received");
    let size = pdf.len();
    let wanted = [
        "name=Asha Rao",
        "email=asha@example.com",
        "phone=+1 555 0123",
        "why=I ship.\r\nI listen.",
        "country=US",
        "visa=no",
        "terms=agreed",
        &format!("resume=resume.pdf, {size} bytes"),
        "city=Pune",
        "heard=A friend",
    ];
    let submitted = rig.site.submitted();
    assert_eq!(submitted, [wanted.join("\n")]);
    println!("{said}\n{received}");
    Ok(within(MINUTE, tab.close()).await??)
}
