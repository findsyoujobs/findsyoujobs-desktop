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
#[derive(Clone, Copy, Debug)]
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

    /// How much longer to wait, at the wall time `now_ms`, once the wait has lasted `waited`. The
    /// wait never outlasts the span, so a clock set back can't hold it.
    pub fn remaining(self, now_ms: i64, waited: Duration) -> Duration {
        let ahead = self.at_ms.saturating_sub(now_ms).max(0).unsigned_abs();
        Duration::from_millis(ahead).min(self.span.saturating_sub(waited))
    }
}
