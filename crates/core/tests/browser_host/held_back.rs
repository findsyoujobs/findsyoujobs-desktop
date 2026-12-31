//! What Chrome lets go while it holds back an email, on forms that employers' own sites served
//! (`fixtures/apply/PROVENANCE.md`).

use std::path::PathBuf;

use findsyoujobs_core::browser::{HeldBack, Jar, Page, Paper, PdfOptions, Tab};
use findsyoujobs_core::clock::Deadline;
use findsyoujobs_fake_llm::{FakeLlm, Received, Reply};

use crate::rig::{Outcome, Rig, act, click, read};
use crate::waits::{Failure, MINUTE, within};

const PAGE: [(&str, &str); 1] = [("Content-Type", "text/html; charset=utf-8")];
const FORM: &str = "/the-form";
/// The email that each recording holds, as another program may write it.
const EMAIL: &str = "Asha@Example.com";
/// It sends its answers in the body of a POST.
const WPFORMS: &str = include_str!("../../../../fixtures/apply/wpforms-1-consent-ticked.html");
/// It sends its answers in the address of a GET. Its email field has no name, so Chrome would leave it out.
const NICE: &str = concat!(
    include_str!("../../../../fixtures/apply/greenhouse-zero-answer.html"),
    r#"<script>document.getElementById("email").name = "email";</script>"#
);
const ON_A4: PdfOptions = PdfOptions {
    paper: Paper::A4,
    margin_block_mm: 15.0,
    margin_inline_mm: 15.0,
};
const JAZZHR: &str = include_str!("../../../../fixtures/apply/jazzhr-attach-resume.html");

/// A server that plays the recording of a form.
async fn playing(form: &'static str) -> Result<FakeLlm, Failure> {
    let employer = FakeLlm::start().await?;
    employer.otherwise(move |_| Reply::new(200, &PAGE).chunk(form));
    Ok(employer)
}

fn sent(employer: &FakeLlm, to: &str) -> Vec<Received> {
    let requests = employer.requests().into_iter();
    requests.filter(|one| one.path.starts_with(to)).collect()
}

async fn at_the_form(tab: &Tab, employer: &FakeLlm) -> Outcome {
    let url = format!("{}{FORM}", employer.url());
    let load = |page: Page| async move { page.navigate(&url).await };
    within(MINUTE, tab.run(Deadline::PAGE_LOAD, load)).await??;
    Ok(())
}

async fn refused(held_back: &mut HeldBack) -> Result<String, Failure> {
    Ok(within(MINUTE, held_back.next()).await??)
}

#[tokio::test]
async fn r9_16_a_form_with_the_email_goes_out_only_once_nothing_is_held_back() -> Outcome {
    for (form, method, to) in [
        (
            WPFORMS,
            "POST",
            "/templates/direct-deposit-authorization-form-template/",
        ),
        (NICE, "GET", "/nice/jobs/5089523101"),
    ] {
        let rig = Rig::start().await?;
        let employer = playing(form).await?;
        let tab = rig.host()?.open(Jar::Profile).await?;
        let mut held_back = tab.hold_back(EMAIL).await?;
        at_the_form(&tab, &employer).await?;
        click(&tab, "[type=submit]").await?;
        let request = format!("{method} {}{to}", employer.url());
        let told = refused(&mut held_back).await;
        assert_eq!(sent(&employer, to).len(), 0, "{request} went out");
        assert_eq!(told?, request);

        tab.hold_nothing_back().await?;
        at_the_form(&tab, &employer).await?;
        click(&tab, "[type=submit]").await?;
        let form = format!("{}{FORM}", employer.url());
        let landed = |page: Page| async move { page.moved_from(&form).await };
        act(&tab, landed).await?;
        assert_eq!(sent(&employer, to).len(), 1, "{request} did not go out");
    }
    Ok(())
}

/// Greenhouse's script sends a resume to its store with the fields of that store and no answer
/// (`submit-methods.md` in the lab repo). The recordings leave out the scripts, so this one sends the file that
/// the form holds in the same way.
#[tokio::test]
async fn r9_16_a_resume_that_holds_the_email_goes_out() -> Outcome {
    const SEND: &str = "(() => { const all = new FormData(); all.append('key', 'uploads/1'); all.append('file', document.querySelector('input[type=file]').files[0]); return fetch('/upload', { method: 'POST', body: all }).then((reply) => reply.status); })()";
    let rig = Rig::start().await?;
    let employer = playing(JAZZHR).await?;
    let email = EMAIL.to_lowercase();
    let resume = format!("<a href=\"mailto:{email}\">{email}</a>");
    let host = rig.host()?;
    let pdf = within(MINUTE, host.print_pdf(resume, ON_A4)).await??;
    let holds = |bytes: &[u8]| String::from_utf8_lossy(bytes).contains(&email);
    assert!(holds(&pdf), "the PDF does not hold the email as a text");
    let file: PathBuf = rig.data.path().join("Asha Verma Resume.pdf");
    std::fs::write(&file, &pdf)?;

    let tab = host.open(Jar::Profile).await?;
    let _held_back = tab.hold_back(EMAIL).await?;
    at_the_form(&tab, &employer).await?;
    let put = |page: Page| async move {
        let field = page.find("input[type=file]").await?;
        page.upload(&field, &[file]).await
    };
    act(&tab, put).await?;
    assert_eq!(read(&tab, SEND).await?, 200);
    let uploads = sent(&employer, "/upload");
    let [upload] = &uploads[..] else {
        return Err(format!("{} uploads reached the server", uploads.len()).into());
    };
    assert!(holds(&upload.body), "the file lost its text");
    Ok(())
}
