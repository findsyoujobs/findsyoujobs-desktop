//! What a run does when the page shows a CAPTCHA.

use findsyoujobs_store::settings;

use crate::dispatch::Ctx;
use crate::error::CoreError;

/// Who goes on after a CAPTCHA came up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Next {
    /// The run waits, and the candidate can solve it in the live view and hand back.
    Candidate,
    /// The run goes on at once and asks nobody.
    Run,
}

/// The 1 place that both CAPTCHA stops of a run ask: before the press on Submit and after it. It does not
/// solve the CAPTCHA and does not touch the page. With no human in the loop it hands the control back.
pub(super) async fn at_captcha(ctx: &Ctx) -> Result<Next, CoreError> {
    let settings = ctx.store.read(settings::get).await?;
    Ok(match settings.human_in_the_loop {
        true => Next::Candidate,
        false => Next::Run,
    })
}
