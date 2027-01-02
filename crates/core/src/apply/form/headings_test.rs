use std::error::Error;
use std::sync::Arc;

use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_store::Store;
use tempfile::TempDir;

use super::*;
use crate::browser::Jar;
use crate::clock::Clock;
use crate::secrets::Secrets;

const PAGE: [(&str, &str); 1] = [("Content-Type", "text/html; charset=utf-8")];
const JOBVITE: &str = include_str!("../../../../../fixtures/apply/jobvite-2-addresses.html");
const NICE: &str = include_str!("../../../../../fixtures/apply/greenhouse-zero-answer.html");
const DAVIDSON: &str = include_str!("../../../../../fixtures/apply/lever-references.html");

/// The headings over each field of `form` for a job with the title `title`, from the top of the page down.
async fn headings_on(
    form: String,
    title: &str,
) -> Result<Vec<(String, Vec<String>)>, Box<dyn Error>> {
    let (folder, employer) = (TempDir::new()?, FakeLlm::site().await?);
    let form: &'static str = form.leak();
    employer.otherwise(move |_| Reply::new(200, &PAGE).chunk(form));
    let store = Arc::new(Store::open(folder.path())?);
    let ctx = Ctx {
        secrets: Secrets::in_memory()?,
        ..Ctx::new(folder.path().to_owned(), store, Arc::new(Clock::start(0)))?
    };
    let sheet = Sheet::new(ctx.clone(), ctx.browser.open(Jar::Profile).await?, title);
    sheet.load(employer.url()).await?;
    let spots = sheet.fields().await?.into_iter();
    let read = spots.map(|spot| {
        let Field {
            mut over,
            section,
            within,
            ..
        } = spot.field;
        over.extend([section, within]);
        over.retain(|heading| !heading.is_empty());
        (spot.field.label, over)
    });
    let read = read.collect();
    ctx.browser.close().await;
    Ok(read)
}

fn over<'a>(read: &'a [(String, Vec<String>)], label: &str) -> Vec<&'a [String]> {
    let of_it = read.iter().filter(|(one, _)| one == label);
    of_it.map(|(_, over)| &over[..]).collect()
}

/// Jobvite's form has a heading of rank 5 over headings of rank 6. In NICE's form, "Phone" is the legend of an earlier
/// box alone.
#[tokio::test]
async fn r11_47_a_field_has_each_heading_from_the_top_of_the_page_down()
-> Result<(), Box<dyn Error>> {
    let read = headings_on(JOBVITE.to_owned(), "Driver").await?;
    let form = "Personal Information";
    assert_eq!(over(&read, "First Name"), [[form, "General Information"]]);
    assert_eq!(
        over(&read, "Address"),
        [
            [form, "General Information"],
            [form, "Previous Three Year Residency"]
        ]
    );
    let read = headings_on(NICE.to_owned(), "Specialist Software Engineer, CX").await?;
    assert_eq!(over(&read, "Cover Letter"), [["Apply for this job"]]);
    Ok(())
}

/// A script of ours puts the first 3 fields of D.A. Davidson's form in a box with "Partner" over them.
#[tokio::test]
async fn r11_47_the_name_of_a_box_is_over_the_fields_in_it_alone() -> Result<(), Box<dyn Error>> {
    const FORM: &str = "Submit your application";
    for (html, over_it, is_over_the_rest) in [
        (
            r#"<fieldset><legend>Partner</legend><p id="here"></p></fieldset>"#,
            &[FORM, "Partner"][..],
            false,
        ),
        (
            r#"<table><caption>Partner</caption><tr><td id="here"></table>"#,
            &["Partner", FORM],
            false,
        ),
        (
            r#"<table><caption>Partner</caption><tr><td>
            <table><caption>Details</caption><tr><td id="here"></table></table>"#,
            &["Partner", "Details", FORM],
            false,
        ),
        (
            r#"<section><h2>Partner</h2><p id="here"></p></section>"#,
            &["Partner", FORM],
            false,
        ),
        (
            r#"<div role="group" aria-label="Partner" id="here"></div>"#,
            &["Partner", FORM],
            false,
        ),
        (
            r#"<div role="region" aria-label="Partner" id="here"></div>"#,
            &["Partner", FORM],
            false,
        ),
        (
            r#"<section><h2>Partner</h2></section><p id="here"></p>"#,
            &["Partner", FORM],
            true,
        ),
        (
            r#"<h2>Partner</h2><p id="here"></p>"#,
            &["Partner", FORM],
            true,
        ),
        (
            r#"<h6 aria-level="2">Partner</h6><p id="here"></p>"#,
            &["Partner", FORM],
            true,
        ),
        (
            r#"<p role="heading">Partner</p><p id="here"></p>"#,
            &["Partner", FORM],
            true,
        ),
    ] {
        let script = format!(
            "<script>const first = document.querySelector('.application-form.section');
            first.insertAdjacentHTML('beforebegin', `{html}`);
            document.getElementById('here').append(first);</script>"
        );
        let read = headings_on([DAVIDSON, &script].concat(), "").await?;
        assert_eq!(over(&read, "Full name"), [over_it], "{html}");
        let rest = over(&read, "First name").concat();
        let has_it = rest.iter().any(|heading| heading == "Partner");
        assert_eq!(has_it, is_over_the_rest, "{html}: {rest:?}");
        assert!(
            rest.iter().any(|heading| heading == "Personal Information"),
            "{html}"
        );
    }
    Ok(())
}

/// The title of the job says nothing only where it stands over the first field, and only once.
#[tokio::test]
async fn r11_47_the_title_of_the_job_is_no_heading_where_the_form_begins_with_it()
-> Result<(), Box<dyn Error>> {
    let titled = DAVIDSON.replace("<form ", "<h2>References</h2><form ");
    for (form, title, first, last) in [
        (
            &titled,
            "References",
            &["Submit your application"][..],
            &["References"][..],
        ),
        (
            &titled,
            "Driver",
            &["References", "Submit your application"],
            &["References"; 2],
        ),
        (
            &DAVIDSON.to_owned(),
            "References",
            &["Submit your application"],
            &["References"],
        ),
        (
            &DAVIDSON.to_owned(),
            "Submit your application",
            &[],
            &["References"],
        ),
    ] {
        let read = headings_on(form.clone(), title).await?;
        assert_eq!(over(&read, "Full name"), [first], "{title}");
        assert_eq!(over(&read, "1. Name"), [last], "{title}");
    }
    Ok(())
}
