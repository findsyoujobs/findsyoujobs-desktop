use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Deadline, Seam};

/// How long the app gives a Chrome that stands still at its start, before it ends it and starts 1 more.
const STANDS_STILL: Duration = Duration::from_secs(15);

/// A clock for the app's Chrome alone, and its hands. It stands still, so no limit of the app ends what Chrome does
/// slowly on a busy computer. A start of Chrome can stand still for good, and no test moves these hands for it. So the
/// limit of a start passes here once it has really passed.
pub fn chrome_clock(now_ms: i64) -> (Clock, Arc<Seam>) {
    let (clock, hands) = Clock::seam(now_ms, 0);
    let hands = Arc::new(hands);
    let (passes, mut waits) = (Arc::clone(&hands), hands.waits());
    tokio::spawn(async move {
        let computer = Clock::start(0);
        loop {
            let begun = computer.within(Deadline::BROWSER_STANDS_STILL, waits.changed());
            if begun.await.is_err() && waits.borrow().contains(&STANDS_STILL) {
                passes.run(STANDS_STILL);
            }
        }
    });
    (clock, hands)
}
