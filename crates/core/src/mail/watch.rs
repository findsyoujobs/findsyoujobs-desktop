use findsyoujobs_store::mail as rows;
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::{Connection, DueAt, StoreError};
use futures_util::future::OptionFuture;

use super::ask;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

/// Queues a check every 10 minutes while mail is on, and forgets each code and link after 7 days. Only
/// 1 loop runs in the app.
pub async fn watch(ctx: Ctx) {
    loop {
        let next = match look(&ctx).await {
            Ok(next) => next,
            Err(error) => {
                eprintln!("the app could not plan its next look at the mail: {error}");
                Some(rows::next_look(ctx.clock.now()))
            }
        };
        let due = OptionFuture::from(next.map(|due| ctx.clock.until(due)));
        tokio::select! {
            () = ctx.mail.changed.notified() => {}
            Some(()) = due => {}
        }
    }
}

/// Does what is due now, and returns when to look again.
async fn look(ctx: &Ctx) -> Result<Option<DueAt>, CoreError> {
    let refused = ErrorCode::MailRefused.to_string();
    let now = ctx.clock.now();
    let plan = move |db: &Connection| -> Result<_, StoreError> {
        rows::purge(db, now)?;
        Ok((rows::next_check(db, &refused, now)?, rows::next_purge(db)?))
    };
    let (check, purge) = ctx.store.write(plan.clone()).await?;
    let is_due = check.is_some_and(|due| due.at_ms() <= now);
    let (check, purge) = if is_due {
        ask(ctx, RequestedBy::Schedule).await?;
        ctx.store.write(plan).await?
    } else {
        (check, purge)
    };
    Ok(check.into_iter().chain(purge).min_by_key(|due| due.at_ms()))
}
