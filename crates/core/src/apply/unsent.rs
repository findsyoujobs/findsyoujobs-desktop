//! The stop before Submit, for a test run on an employer's live form (R11.46).

use findsyoujobs_store::{Connection, StoreError, settings};

use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

/// Why the app does nothing that can send a form.
pub(super) type Unsent = (ErrorCode, String);

/// `None` says that the app may send a form now.
pub(super) fn refused(db: &Connection) -> Result<Option<Unsent>, StoreError> {
    let stops = settings::get(db)?.stops_before_submit;
    let why = || "the setting `stops_before_submit` is on".to_owned();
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
