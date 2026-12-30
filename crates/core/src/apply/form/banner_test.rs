use std::error::Error;
use std::sync::Arc;

use findsyoujobs_fake_llm::{FakeLlm, Reply};
use findsyoujobs_store::Store;
use tempfile::TempDir;

use super::*;
use crate::browser::Jar;
use crate::clock::Clock;
use crate::secrets::Secrets;

/// Qube Cinema's real form with its cookie banner, which takes 0.2 s to fade out after the press.
const FORM: &str = include_str!("../../../../../fixtures/apply/jazzhr-cookie-banner.html");

#[tokio::test]
async fn a_cookie_banner_is_gone_once_the_app_has_ended_it() -> Result<(), Box<dyn Error>> {
    let (folder, employer) = (TempDir::new()?, FakeLlm::start().await?);
    let page = [("Content-Type", "text/html; charset=utf-8")];
    employer.otherwise(move |_| Reply::new(200, &page).chunk(FORM));
    let store = Arc::new(Store::open(folder.path())?);
    let ctx = Ctx {
        secrets: Secrets::in_memory()?,
        ..Ctx::new(folder.path().to_owned(), store, Arc::new(Clock::start(0)))?
    };
    let sheet = Sheet::new(ctx.clone(), ctx.browser.open(Jar::Profile).await?);
    sheet.load(employer.url()).await?;
    let shown = async || -> Result<Vec<String>, BrowserError> {
        let buttons = sheet.buttons().await?.into_iter();
        let ends = buttons.filter(|(_, one)| one.ends_banner().is_some());
        Ok(ends.map(|(_, one)| one.text).collect())
    };

    assert_eq!(shown().await?, ["Dismiss", "REJECT ALL"]);
    sheet.end_banner().await?;
    assert_eq!(shown().await?, [""; 0]);
    ctx.browser.close().await;
    Ok(())
}
