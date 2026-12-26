use std::time::Duration;

/// Waits `gap` between 2 acts of a paced flow, such as 2 keys. It is a deliberate delay, and nothing
/// may take from it that something happened.
#[expect(
    clippy::disallowed_methods,
    reason = "ban B2: the 1 deliberate delay, by the step 9 plan's section on timers"
)]
pub async fn pace(gap: Duration) {
    if !gap.is_zero() {
        tokio::time::sleep(gap).await;
    }
}
