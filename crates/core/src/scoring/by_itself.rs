//! The scoring that starts by itself (`coding-agent/specs/06-scoring.md` section 5.5.2).

use std::cmp::Reverse;

use findsyoujobs_sources::filters::{WantedTitle, added_words};
use findsyoujobs_store::jobs::{self, Unscored};
use findsyoujobs_store::ops::{RequestedBy, State};
use findsyoujobs_store::{Connection, StoreError};
use serde_json::json;
use tokio::sync::broadcast::{Receiver, error::RecvError};

use super::{FAIL_EVERY_CALL, KIND, asked, price};
use crate::dispatch::Ctx;
use crate::error::CoreError;
use crate::event::Event;
use crate::jobs::{DAY_MS, older_before};
use crate::prefs;

/// How many scores wait at most, so the jobs of the next scan soon take their place in the order.
const GROUP: usize = 10;

/// Queues the next scores that nobody asked for, each time an operation started or ended, as long as the app runs.
/// Only 1 loop runs in the app.
pub async fn watch(ctx: Ctx) {
    let mut events = ctx.events.subscribe();
    loop {
        if let Err(error) = queue_next(&ctx).await {
            eprintln!("the app could not queue the next scores: {error}");
        }
        if !an_operation_moved(&mut events).await {
            return;
        }
    }
}

/// Waits until an operation started, ended or waits, or until an event was missed. It is false once the app closes.
async fn an_operation_moved(events: &mut Receiver<Event>) -> bool {
    loop {
        match events.recv().await {
            Ok(Event::OperationChanged {
                progress: None,
                state,
                ..
            }) if state != State::Queued => return true,
            Err(RecvError::Lagged(_)) => return true,
            Ok(_) => {}
            Err(RecvError::Closed) => return false,
        }
    }
}

async fn queue_next(ctx: &Ctx) -> Result<(), CoreError> {
    let now = ctx.clock.now();
    let read = move |db: &_| {
        if !may_queue(db)? {
            return Ok(Ok(None));
        }
        let wanted = match prefs::read(db) {
            Ok(prefs) => prefs.filters().titles,
            Err(error) => return Ok(Err(error)),
        };
        let next = first(jobs::unscored(db, older_before(now))?, &wanted, now);
        let price = price(db, &next)?;
        Ok(Ok(price.map(|price| (next, price))))
    };
    let Some((next, price)) = ctx.store.read(read).await?? else {
        return Ok(());
    };
    let find = move |db: &_| {
        let still = match may_queue(db)? {
            true => jobs::still_to_score(db, &next)?,
            false => Vec::new(),
        };
        Ok(asked(still, &price))
    };
    ctx.runner
        .submit_batch(KIND, RequestedBy::Schedule, find)
        .await
}

fn may_queue(db: &Connection) -> Result<bool, StoreError> {
    jobs::may_score_unasked(db, &json!(FAIL_EVERY_CALL))
}

/// The next group: a sure place first, then the newest day, then the title closest to a wanted one.
fn first(mut jobs: Vec<Unscored>, wanted: &[WantedTitle], now: i64) -> Vec<String> {
    jobs.sort_by_cached_key(|job| {
        let at = job.posted_at.unwrap_or(job.ingested_at);
        let days = (now - at).div_euclid(DAY_MS);
        let added = added_words(&job.title, wanted).unwrap_or(usize::MAX);
        (job.doubt, days, added, Reverse(at))
    });
    jobs.into_iter().take(GROUP).map(|job| job.id).collect()
}
