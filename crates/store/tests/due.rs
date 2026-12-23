use std::time::Duration;

use findsyoujobs_store::DueAt;

const NOW: i64 = 1_766_448_000_000;
const MINUTE: Duration = Duration::from_secs(60);
const HOUR: Duration = Duration::from_secs(3600);

#[test]
fn r2_45_a_wait_lasts_until_its_due_time_and_never_past_its_span() {
    let due = DueAt::at(NOW + 60_000, HOUR);
    for (now_ms, waited, remaining) in [
        (NOW, Duration::ZERO, MINUTE),
        (NOW + 59_999, MINUTE, Duration::from_millis(1)),
        (NOW + 60_000, MINUTE, Duration::ZERO),
        (NOW + 60_001, MINUTE, Duration::ZERO),
        (NOW - 86_400_000, Duration::ZERO, HOUR),
        (NOW - 86_400_000, HOUR - MINUTE, MINUTE),
        (NOW - 86_400_000, HOUR + MINUTE, Duration::ZERO),
        (i64::MIN, Duration::ZERO, HOUR),
    ] {
        assert_eq!(
            due.remaining(now_ms, waited),
            remaining,
            "at {now_ms}, after {waited:?}"
        );
    }
}
