use findsyoujobs_store::Connection;
use findsyoujobs_store::mail::{self as rows, Verification};
use findsyoujobs_store::ops::RequestedBy;

use super::ask;
use crate::clock::{Deadline, TimedOut};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

/// The code or the link that finishes an application, from a mail that came at `since` or later. A run
/// that applies waits here for at most `limit`, which is [`Deadline::MAIL_CODE`] unless it knows better.
pub async fn wait_for_verification(
    ctx: &Ctx,
    application: &str,
    since: i64,
    limit: Deadline,
) -> Result<Verification, CoreError> {
    let look = async {
        loop {
            let (id, now) = (application.to_owned(), ctx.clock.now());
            let find = move |db: &Connection| rows::use_verification(db, &id, since, now);
            if let Some(found) = ctx.store.write(find).await? {
                return Ok(found);
            }
            ask(ctx, RequestedBy::App).await?;
            ctx.clock.until(rows::next_look(now)).await;
        }
    };
    match ctx.clock.within(limit, look).await {
        Ok(found) => found,
        Err(TimedOut) => Err(CoreError::new(
            ErrorCode::MailTimeout,
            "no mail with a code or a link came",
        )),
    }
}
