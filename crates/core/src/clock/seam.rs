use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::{Notify, watch};
use tokio::time::Instant;

use super::{Clock, Reading, Source, ms};

/// The hands of a test clock. Its time stands still until 1 of these calls moves it.
pub struct Seam {
    time: Arc<Time>,
    wake: Arc<Notify>,
}

impl Clock {
    /// A clock for tests, set to `now_ms`, and the hands that move it.
    pub fn seam(now_ms: i64, held_ms: i64) -> (Self, Seam) {
        let time = Arc::new(Time {
            hands: Mutex::new(Hands {
                wall_at_start_ms: now_ms,
                awake: Duration::ZERO,
                runs: Vec::new(),
                last_wake_ms: None,
            }),
            ran: Notify::new(),
            waits: watch::Sender::default(),
        });
        let wake = Arc::<Notify>::default();
        let clock = Self {
            source: Source::Seam(Arc::clone(&time)),
            held_ms,
            wake: Arc::clone(&wake),
        };
        (clock, Seam { time, wake })
    }
}

impl Seam {
    /// Sets the wall clock by hand, `by_ms` forward or back. The app's timers don't move, and no
    /// wake signal fires.
    pub fn move_wall(&self, by_ms: i64) {
        self.time.hands().shift(by_ms);
    }

    /// Passes `span` with the app running. A deadline inside it times out as it would on the
    /// computer's clock, and a due time inside it ends its wait once, at the end of `span`.
    pub fn run(&self, span: Duration) {
        let mut hands = self.time.hands();
        hands.awake = hands.awake.saturating_add(span);
        hands.runs.push((Instant::now(), span));
        drop(hands);
        self.time.ran.notify_waiters();
    }

    /// How long each wait that goes on now may take. It changes each time the app begins a wait on this
    /// clock, which shows that the app goes on.
    pub fn waits(&self) -> watch::Receiver<Vec<Duration>> {
        self.time.waits.subscribe()
    }

    /// Sleeps the computer for `span`, wakes it and fires the wake signal.
    pub fn sleep(&self, span: Duration) {
        let mut hands = self.time.hands();
        hands.shift(ms(span));
        hands.last_wake_ms = Some(hands.at(hands.awake).wall_ms);
        drop(hands);
        self.wake.notify_waiters();
    }
}

pub(super) struct Time {
    hands: Mutex<Hands>,
    ran: Notify,
    waits: watch::Sender<Vec<Duration>>,
}

/// 1 wait on the clock, from its beginning until it ends or nobody waits any more.
struct Wait<'a> {
    time: &'a Time,
    limit: Duration,
}

impl Drop for Wait<'_> {
    fn drop(&mut self) {
        self.time.waits.send_if_modified(|waits| {
            if let Some(at) = waits.iter().position(|limit| *limit == self.limit) {
                waits.swap_remove(at);
            }
            false
        });
    }
}

struct Hands {
    wall_at_start_ms: i64,
    awake: Duration,
    /// Each span that a test passed, and when it did.
    runs: Vec<(Instant, Duration)>,
    last_wake_ms: Option<i64>,
}

impl Hands {
    fn shift(&mut self, by_ms: i64) {
        self.wall_at_start_ms = self.wall_at_start_ms.saturating_add(by_ms);
    }

    fn at(&self, awake: Duration) -> Reading {
        Reading {
            wall_ms: self.wall_at_start_ms.saturating_add(ms(awake)),
            awake,
        }
    }
}

impl Time {
    pub fn read(&self) -> Reading {
        let hands = self.hands();
        hands.at(hands.awake)
    }

    pub async fn reaches(&self, awake: Duration) -> Reading {
        let _wait = self.begin(awake.saturating_sub(self.read().awake));
        loop {
            let ran = self.ran.notified();
            if let Some(reading) = self.passed(awake) {
                return reading;
            }
            ran.await;
        }
    }

    pub fn since(&self, moment: Instant) -> Duration {
        let hands = self.hands();
        let later = hands.runs.iter().filter(|(ran, _)| *ran > moment);
        later.map(|(_, span)| *span).sum()
    }

    fn begin(&self, limit: Duration) -> Wait<'_> {
        self.waits.send_modify(|waits| waits.push(limit));
        Wait { time: self, limit }
    }

    pub fn last_wake_ms(&self) -> Option<i64> {
        self.hands().last_wake_ms
    }

    fn passed(&self, awake: Duration) -> Option<Reading> {
        let hands = self.hands();
        hands.awake.checked_sub(awake).map(|_| hands.at(awake))
    }

    fn hands(&self) -> MutexGuard<'_, Hands> {
        self.hands.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
