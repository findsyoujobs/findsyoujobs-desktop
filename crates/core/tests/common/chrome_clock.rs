use std::sync::Arc;
use std::time::Duration;

use findsyoujobs_core::clock::{Clock, Deadline, Seam};

/// How long the app gives a Chrome to close, to open a tab and to start.
const LIMITS: [Duration; 3] = [
    Duration::from_secs(3),
    Duration::from_secs(10),
    Duration::from_secs(15),
];

/// A clock for the app's Chrome alone, and its hands. It stands still, so no limit of the app ends what Chrome does
/// slowly on a busy computer. Chrome can also stand still for good as it starts, opens a tab or closes, and no test
/// moves these hands for it. So the shortest of these limits passes here once the app really waited 15 s and began no
/// other wait.
pub fn chrome_clock(now_ms: i64) -> (Clock, Arc<Seam>) {
    let (clock, hands) = Clock::seam(now_ms, 0);
    let hands = Arc::new(hands);
    let (passes, mut waits) = (Arc::clone(&hands), hands.waits());
    tokio::spawn(async move {
        let computer = Clock::start(0);
        loop {
            let begun = computer.within(Deadline::BROWSER_STANDS_STILL, waits.changed());
            if begun.await.is_ok() {
                continue;
            }
            let waits = waits.borrow().clone().into_iter();
            if let Some(limit) = waits.filter(|wait| LIMITS.contains(wait)).min() {
                passes.run(limit);
            }
        }
    });
    (clock, hands)
}
