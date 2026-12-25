use std::time::Duration;

/// A wall time the app recorded before it waits for it, and its span, the longest such a wait may
/// last. Only this crate builds one, so no code can pass a fixed wait off as a due time.
///
/// ```compile_fail,E0451
/// let forged = findsyoujobs_store::DueAt {
///     at_ms: 0,
///     span: std::time::Duration::ZERO,
/// };
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DueAt {
    at_ms: i64,
    span: Duration,
}

impl DueAt {
    /// A due time for a Rust test.
    #[cfg(feature = "test-seams")]
    pub fn at(at_ms: i64, span: Duration) -> Self {
        Self { at_ms, span }
    }

    /// The time `gap` after `now_ms`.
    pub(crate) fn after(now_ms: i64, gap: Duration) -> Self {
        let gap_ms = i64::try_from(gap.as_millis()).unwrap_or(i64::MAX);
        Self {
            at_ms: now_ms.saturating_add(gap_ms),
            span: gap,
        }
    }

    /// The time `at_ms`, kept with the `wait_ms` it was set with.
    pub(crate) fn kept(at_ms: i64, wait_ms: i64) -> Self {
        Self {
            at_ms,
            span: Duration::from_millis(wait_ms.max(0).unsigned_abs()),
        }
    }

    /// When it is, in milliseconds since 1970, UTC.
    pub fn at_ms(self) -> i64 {
        self.at_ms
    }

    /// How much longer to wait, at the wall time `now_ms`, once the wait has lasted `waited`. The
    /// wait never outlasts the span, so a clock set back can't hold it.
    pub fn remaining(self, now_ms: i64, waited: Duration) -> Duration {
        let ahead = self.at_ms.saturating_sub(now_ms).max(0).unsigned_abs();
        Duration::from_millis(ahead).min(self.span.saturating_sub(waited))
    }
}
