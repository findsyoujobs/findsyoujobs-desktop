use fastrand::Rng;
use findsyoujobs_people::{Move, Stroke, Turn};

const FRAME_MS: f64 = 16.7;
const GAP_SHAPE: f64 = 0.8;
const GAP_SCALE_MS: f64 = 90_000.0;
const GAP_FLOOR_MS: f64 = 30_000.0;
const GAP_CAP_MS: f64 = 900_000.0;
const KEY_MEDIAN_MS: f64 = 130.0;
const KEY_SPREAD_MS: f64 = 101.0;

fn between(rng: &mut Rng, low: f64, high: f64) -> f64 {
    low + rng.f64() * (high - low)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "every pause here is a few minutes at most"
)]
fn whole(ms: f64) -> u64 {
    ms.max(0.0).round() as u64
}

fn log_normal(rng: &mut Rng, median: f64, spread: f64) -> f64 {
    let sigma = (1.0 + (spread / median).powi(2)).ln().sqrt();
    let radius = (-2.0 * (1.0 - rng.f64()).ln()).sqrt();
    median * (sigma * radius * (std::f64::consts::TAU * rng.f64()).cos()).exp()
}

/// How long the account rests between 2 sends.
pub(crate) fn rest_between_sends(rng: &mut Rng) -> u64 {
    let drawn = GAP_SCALE_MS * (-(1.0 - rng.f64()).ln()).powf(1.0 / GAP_SHAPE);
    whole((GAP_FLOOR_MS + drawn).min(GAP_CAP_MS))
}

/// How long a person looks at a page before they act on it.
pub(crate) fn look(rng: &mut Rng) -> u64 {
    whole(between(rng, 1_200.0, 2_800.0))
}

/// The mouse's way to a target, slow at both ends.
pub(crate) fn path(rng: &mut Rng) -> Vec<Move> {
    let points = rng.u32(24..48);
    let (early, late) = (between(rng, -0.12, 0.12), between(rng, -0.06, 0.06));
    (1..=points)
        .map(|point| {
            let time = f64::from(point) / f64::from(points);
            let along = time * time * (3.0 - 2.0 * time);
            let back = 1.0 - along;
            Move {
                gap_ms: whole(between(rng, 6.0, 14.0)),
                along,
                aside: 3.0 * back * back * along * early + 3.0 * back * along * along * late,
            }
        })
        .collect()
}

pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How a text is typed. A line break sends a message on this site, so it becomes a space.
pub(crate) fn typing(rng: &mut Rng, text: &str) -> Vec<Stroke> {
    let mut is_after_stop = false;
    let mut keys = Vec::new();
    for character in one_line(text).chars() {
        let stop = if is_after_stop {
            between(rng, 150.0, 400.0)
        } else {
            0.0
        };
        is_after_stop = matches!(character, '.' | ',' | '?');
        keys.push(Stroke {
            gap_ms: whole(log_normal(rng, KEY_MEDIAN_MS, KEY_SPREAD_MS).max(30.0) + stop),
            character,
        });
    }
    keys
}

/// 1 pull at the wheel: it speeds up in 3 events and then dies down.
pub(crate) fn wheel(rng: &mut Rng, down: u32) -> Vec<Turn> {
    let peak = between(rng, 120.0, 155.0);
    let rise = [0.01, 0.12, 0.4, 0.75].map(|part| part * peak);
    let mut speeds = rise.to_vec();
    let mut speed = peak;
    while speed >= 1.0 {
        speeds.push(speed);
        speed *= between(rng, 0.91, 0.95);
    }
    let mut left = i32::try_from(down).unwrap_or(i32::MAX);
    let mut turns = Vec::new();
    for speed in speeds {
        let step = i32::try_from(whole(speed))
            .unwrap_or(0)
            .clamp(1, left.max(1));
        if left <= 0 {
            break;
        }
        left -= step;
        turns.push(Turn {
            gap_ms: whole(between(rng, FRAME_MS - 1.2, FRAME_MS + 1.1)),
            down: step,
        });
    }
    turns
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rests_between_sends_keep_the_floor_and_the_cap_and_mostly_stay_short() {
        let mut rng = Rng::with_seed(7);
        let mut rests: Vec<u64> = (0..10_000).map(|_| rest_between_sends(&mut rng)).collect();
        rests.sort_unstable();
        assert!(rests[0] >= 30_000, "{}", rests[0]);
        assert!(rests[9_999] <= 900_000, "{}", rests[9_999]);
        let mean = rests.iter().sum::<u64>() / 10_000;
        assert!(
            mean > rests[5_000] + 20_000,
            "mean {mean}, median {}",
            rests[5_000]
        );
    }

    #[test]
    fn a_long_message_takes_as_long_as_a_hand_needs() {
        let mut rng = Rng::with_seed(7);
        for (length, low, high) in [(262, 35, 60), (524, 70, 115)] {
            let keys = typing(&mut rng, &"a".repeat(length));
            let seconds = keys.iter().map(|key| key.gap_ms).sum::<u64>() / 1_000;
            assert!((low..=high).contains(&seconds), "{length} took {seconds} s");
        }
    }

    #[test]
    fn no_2_keys_follow_at_one_beat() {
        let keys = typing(
            &mut Rng::with_seed(7),
            "Hi Rhea, I would like to ask you something.",
        );
        let mut gaps: Vec<u64> = keys.iter().map(|key| key.gap_ms).collect();
        gaps.sort_unstable();
        gaps.dedup();
        assert!(gaps.len() > keys.len() / 2, "{gaps:?}");
    }

    #[test]
    fn a_line_break_is_typed_as_a_space() {
        let keys = typing(&mut Rng::with_seed(7), "Hi Rhea,\nthanks");
        let typed: String = keys.iter().map(|key| key.character).collect();
        assert_eq!(typed, "Hi Rhea, thanks");
    }

    #[test]
    fn the_mouse_ends_on_its_target() {
        let path = path(&mut Rng::with_seed(7));
        let last = path[path.len() - 1];
        assert!((last.along - 1.0).abs() < 1e-9, "{last:?}");
        assert!(last.aside.abs() < 1e-9, "{last:?}");
    }

    #[test]
    fn the_wheel_turns_as_far_as_it_was_asked() {
        for down in [1, 40, 300, 700] {
            let turns = wheel(&mut Rng::with_seed(7), down);
            let turned: i32 = turns.iter().map(|turn| turn.down).sum();
            assert_eq!(turned.unsigned_abs(), down);
        }
    }
}
