use std::error::Error;
use std::sync::Arc;

use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_store::{Store, settings};
use tempfile::TempDir;

use super::*;
use crate::browser::Jar;
use crate::clock::Clock;
use crate::secrets::Secrets;

/// NICE's real form with every answer in. It sends itself when Enter goes to a box of 1 line.
const NICE: &str = include_str!("../../../../../fixtures/apply/greenhouse-zero-answer.html");
const PAGE: [(&str, &str); 1] = [("Content-Type", "text/html; charset=utf-8")];
const NICE_SENDS: &str = "/nice/jobs/5089523101";

/// No recording holds Workday's list, which looks up a text on Enter. So this test takes "First Name" for
/// such a list.
#[tokio::test]
async fn r11_46_a_list_that_looks_up_on_enter_gets_no_enter_while_the_stop_is_on()
-> Result<(), Box<dyn Error>> {
    let (folder, employer) = (TempDir::new()?, FakeLlm::site().await?);
    employer.otherwise(|_| Reply::new(200, &PAGE).chunk(NICE));
    let store = Arc::new(Store::open(folder.path())?);
    let ctx = Ctx {
        secrets: Secrets::in_memory()?,
        ..Ctx::new(folder.path().to_owned(), store, Arc::new(Clock::start(0)))?
    };
    let stops = async |stops_before_submit: bool| {
        let turn = move |db: &_| {
            let now = settings::get(db)?;
            let turned = settings::Settings {
                stops_before_submit,
                ..now
            };
            settings::set(db, &turned)
        };
        ctx.store.write(turn).await
    };
    let sent = || {
        let requests = employer.requests().into_iter();
        requests
            .filter(|one| one.path.starts_with(NICE_SENDS))
            .count()
    };
    let sheet = Sheet::new(ctx.clone(), ctx.browser.open(Jar::Profile).await?, "");
    sheet.load(employer.url()).await?;
    let named = |spot: &Spot| spot.field.label == "First Name";
    let mut spot = sheet.fields().await?.into_iter().find(named);
    let spot = spot.as_mut().ok_or("no \"First Name\"")?;
    spot.field.control = Control::Prompt;

    stops(true).await?;
    assert!(
        !sheet.enters(spot, "").await?,
        "it types nothing to look up"
    );
    let told = sheet.enters(spot, "Asha").await;
    let told = told.map_err(|error| error.code());
    assert_eq!(told, Err(ErrorCode::StoppedBeforeSubmit));
    sheet.pick(spot, "Asha", false, |_| None).await?;
    assert_eq!(sent(), 0, "the form went out with no Enter");

    stops(false).await?;
    let enters = sheet.enters(spot, "Asha").await?;
    if let Err(gone) = sheet.pick(spot, "Asha", enters, |_| None).await {
        eprintln!("the page of the form went away: {gone}");
    }
    assert_eq!(sent(), 1, "Enter does not send this form");
    ctx.browser.close().await;
    Ok(())
}
