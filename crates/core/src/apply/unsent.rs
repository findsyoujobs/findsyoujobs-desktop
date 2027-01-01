//! The stop before Submit, for a test run on an employer's live form (R11.46).

use findsyoujobs_store::{Connection, StoreError, settings};

use crate::browser::{Jar, Tab};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

/// Why the app does nothing that can send a form, or `None` when it may.
pub(super) fn refused(db: &Connection) -> Result<Option<(ErrorCode, String)>, StoreError> {
    let stops = settings::get(db)?.stops_before_submit;
    let why = || "The app was started for a test, so it never presses Submit.".to_owned();
    Ok(stops.then(|| (ErrorCode::StoppedBeforeSubmit, why())))
}

/// Comes before each act that can send a form, but for the press on Submit, which reads [`refused`] in
/// the write that keeps the press.
pub(crate) async fn may_send(ctx: &Ctx) -> Result<(), CoreError> {
    match ctx.store.read(refused).await? {
        Some((code, detail)) => Err(CoreError::new(code, detail)),
        None => Ok(()),
    }
}

pub(super) async fn start_chrome(ctx: &Ctx) -> Result<(), CoreError> {
    let is_test_run = ctx.store.read(refused).await?.is_some();
    Ok(ctx.browser.start(is_test_run).await?)
}

pub(super) async fn tab_for_a_form(ctx: &Ctx) -> Result<Tab, CoreError> {
    Ok(match ctx.store.read(refused).await? {
        Some(_) => ctx.browser.open_for_test_run().await?,
        None => ctx.browser.open(Jar::Profile).await?,
    })
}
