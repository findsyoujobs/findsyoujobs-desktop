//! What Chrome lets go while it holds back an email and the texts of a form, on forms that employers' own
//! sites served (`fixtures/apply/PROVENANCE.md`).

use std::path::PathBuf;

use findsyoujobs_core::browser::{HeldBack, Jar, Page, Paper, PdfOptions, Tab};
use findsyoujobs_core::clock::Deadline;
use findsyoujobs_fake_llm::{FakeLlm, Received, Reply};

use crate::rig::{Outcome, Rig, act, click, read, typed};
use crate::waits::{Failure, MINUTE, within};

const PAGE: [(&str, &str); 1] = [("Content-Type", "text/html; charset=utf-8")];
const FORM: &str = "/the-form";
/// The email that each recording holds, as another program may write it.
const EMAIL: &str = "Asha@Example.com";
/// It sends its answers in the body of a POST.
const WPFORMS: &str = include_str!("../../../../fixtures/apply/wpforms-1-consent-ticked.html");
const WPFORMS_SENDS: &str = "/templates/direct-deposit-authorization-form-template/";
/// None of its fields has a name, so Chrome puts none of them in the request.
const NICE: &str = include_str!("../../../../fixtures/apply/greenhouse-zero-answer.html");
/// It names no method, so Chrome puts its answers in the address of a GET.
const WORKABLE: &str = include_str!("../../../../fixtures/apply/workable-drawn-radios.html");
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

/// Presses Submit on WPForms' form, which holds the email.
async fn sends_wpforms(tab: &Tab, employer: &FakeLlm) -> Outcome {
    at_the_form(tab, employer).await?;
    click(tab, "[type=submit]").await
}

async fn is_refused(held_back: &mut HeldBack, employer: &FakeLlm) -> Outcome {
    let told = refused(held_back).await;
    assert_eq!(sent(employer, WPFORMS_SENDS).len(), 0, "the form went out");
    let request = format!("POST {}{WPFORMS_SENDS}", employer.url());
    assert_eq!(told?, request);
    Ok(())
}

/// The page that a press on Submit opens.
async fn has_landed(tab: &Tab, employer: &FakeLlm) -> Outcome {
    let form = format!("{}{FORM}", employer.url());
    let landed = |page: Page| async move { page.moved_from(&form).await };
    act(tab, landed).await.map(drop)
}

#[tokio::test]
async fn r9_16_a_form_with_the_email_goes_out_only_once_the_last_test_run_has_ended() -> Outcome {
    let rig = Rig::start().await?;
    let employer = playing(WPFORMS).await?;
    let host = rig.host()?;
    let (tab, other) = (
        host.open(Jar::Profile).await?,
        host.open(Jar::Profile).await?,
    );
    let mut first = tab.hold_back(EMAIL).await?;
    let mut second = other.hold_back(EMAIL).await?;
    other.hold_nothing_back().await?;
    sends_wpforms(&tab, &employer).await?;
    is_refused(&mut second, &employer).await?;
    is_refused(&mut first, &employer).await?;

    drop(second);
    other.hold_nothing_back().await?;
    sends_wpforms(&tab, &employer).await?;
    is_refused(&mut first, &employer).await?;

    drop(first);
    other.hold_nothing_back().await?;
    sends_wpforms(&tab, &employer).await?;
    has_landed(&tab, &employer).await?;
    assert_eq!(
        sent(&employer, WPFORMS_SENDS).len(),
        1,
        "the form did not go out"
    );
    Ok(())
}

#[tokio::test]
async fn r9_16_nothing_of_nices_form_goes_out_with_its_own_submit() -> Outcome {
    let rig = Rig::start().await?;
    let employer = playing(NICE).await?;
    let tab = rig.host()?.open(Jar::Profile).await?;
    let _held_back = tab.hold_back(EMAIL).await?;
    at_the_form(&tab, &employer).await?;
    click(&tab, "[type=submit]").await?;
    has_landed(&tab, &employer).await?;
    let presses = sent(&employer, "/nice/");
    let presses: Vec<_> = presses.iter().map(|one| (&*one.path, &*one.body)).collect();
    assert_eq!(presses, [("/nice/jobs/5089523101?", &b""[..])]);
    Ok(())
}

#[tokio::test]
async fn r9_16_a_form_that_puts_an_answer_in_the_address_stays() -> Outcome {
    const PAY: &str = "INR 2,500,000";
    for (field, text) in [("email", EMAIL), ("QA_12920028", PAY)] {
        let rig = Rig::start().await?;
        let employer = playing(WORKABLE).await?;
        let tab = rig.host()?.open(Jar::Profile).await?;
        let mut held_back = tab.hold_back(EMAIL).await?;
        if text != EMAIL {
            tab.hold_back_too(text);
        }
        at_the_form(&tab, &employer).await?;
        let types = |page: Page| async move {
            let field = page.find(&format!("[name={field}]")).await?;
            page.type_text(&field, &typed(text)).await
        };
        act(&tab, types).await?;
        read(&tab, "void document.querySelector('form').submit()").await?;
        let told = refused(&mut held_back).await?;
        assert_eq!(told, format!("GET {}{FORM}", employer.url()));
        let forms = sent(&employer, FORM);
        assert_eq!(forms.len(), 1, "\"{text}\" went out in an address");
    }
    Ok(())
}

/// Greenhouse's own script sends the form as JSON. No site was seen sending an answer in 1 of the other ways,
/// so a script on the recording of a real page asks for each of them.
#[tokio::test]
async fn r9_16_an_answer_stays_in_ways_that_no_site_was_seen_sending_it() -> Outcome {
    const ASKS: [(&str, &str); 7] = [
        (
            "POST",
            "fetch('/asks', { method: 'POST', body: JSON.stringify({ job_application: { pay } }) })",
        ),
        ("PUT", "fetch('/asks', { method: 'PUT', body: pay })"),
        ("GET", "fetch('/asks?' + new URLSearchParams({ pay }))"),
        (
            "GET",
            "new Image().src = '/asks?pay=' + encodeURIComponent(pay)",
        ),
        (
            "GET",
            "document.body.appendChild(document.createElement('iframe')).src = '/asks/' + pay",
        ),
        (
            "POST",
            "navigator.sendBeacon('/asks', new URLSearchParams({ pay }))",
        ),
        (
            "POST",
            "fetch('/asks', { method: 'POST', body: new URLSearchParams({ letter: 'Dear team,\\r\\nI run Kafka.' }) })",
        ),
    ];
    const SHORT: &str = "fetch('/asks?city=Bengaluru').then((reply) => reply.status)";
    let rig = Rig::start().await?;
    let employer = playing(NICE).await?;
    let host = rig.host()?;
    let tab = host.open(Jar::Profile).await?;
    let mut held_back = tab.hold_back(EMAIL).await?;
    for text in ["INR 2,500,000", "Dear team,\nI run Kafka.", "Bengaluru"] {
        tab.hold_back_too(text);
    }
    at_the_form(&tab, &employer).await?;
    let pay = |ask: &str| format!("void ((pay) => {{ {ask}; }})('INR 2,500,000')");
    for (method, ask) in ASKS {
        read(&tab, &pay(ask)).await?;
        let told = refused(&mut held_back).await?;
        let kept = told.starts_with(&format!("{method} {}/asks", employer.url()));
        assert!(kept, "{ask} went out, and Chrome held back {told}");
    }
    assert_eq!(sent(&employer, "/asks").len(), 0);
    assert_eq!(read(&tab, SHORT).await?, 200);

    drop(held_back);
    let _next = tab.hold_back(EMAIL).await?;
    let again = "fetch('/asks?pay=INR+2,500,000').then((reply) => reply.status)";
    assert_eq!(read(&tab, again).await?, 200);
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
