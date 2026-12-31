use std::error::Error;
use std::future::{Future, poll_fn};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use findsyoujobs_core::app::NoInput;
use findsyoujobs_core::clock::{Clock, Deadline, Seam, TimedOut};
use findsyoujobs_core::dispatch::{
    ActionSpec, Agent, Cost, Ctx, Dispatcher, Reversibility, json_call, schema,
};
use findsyoujobs_core::error::CoreError;
use findsyoujobs_store::{DueAt, Store};
use serde_json::json;
use tempfile::TempDir;
use tokio::time::advance;

type Outcome = Result<(), Box<dyn Error>>;

const START: i64 = 1_766_448_000_000;
const TICK: Duration = Duration::from_millis(1);
const TIMER_ROUNDS_UP: Duration = TICK;
const MOST_POLLS: usize = 1_000;
const ROUNDS: usize = 100;
const MINUTE: Duration = Duration::from_mins(1);
const HOUR: Duration = Duration::from_hours(1);
const DAY: Duration = Duration::from_hours(24);
const YEAR: Duration = Duration::from_hours(24 * 365);
const TEN_MINUTES: Deadline = Deadline::lasting(Duration::from_mins(10));

fn ms(span: Duration) -> i64 {
    span.as_millis() as i64
}

fn clock() -> (Clock, Seam) {
    Clock::seam(START, 0)
}

fn due_in(ahead: Duration, span: Duration) -> DueAt {
    DueAt::at(START + ms(ahead), span)
}

fn never() -> impl Future<Output = ()> + Send {
    poll_fn(|_| Poll::Pending)
}

struct Called(AtomicBool);

impl Wake for Called {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// A future polled as an executor polls it: once at first, then only after its waker was called.
/// So a wait that nobody wakes shows as not ended, and one that wakes itself without end fails its
/// test. Neither hangs a test.
struct Task<'a, T> {
    future: Pin<Box<dyn Future<Output = T> + Send + 'a>>,
    called: Arc<Called>,
}

impl<'a, T> Task<'a, T> {
    fn new(future: impl Future<Output = T> + Send + 'a) -> Self {
        Self {
            future: Box::pin(future),
            called: Arc::new(Called(AtomicBool::new(true))),
        }
    }

    fn ended(&mut self) -> Option<T> {
        let waker = Waker::from(Arc::clone(&self.called));
        let mut polls = 0;
        while self.called.0.swap(false, Ordering::SeqCst) {
            assert!(polls < MOST_POLLS, "the wait woke itself {polls} times");
            polls += 1;
            if let Poll::Ready(output) = self.future.as_mut().poll(&mut Context::from_waker(&waker))
            {
                return Some(output);
            }
        }
        None
    }

    fn woken(&self) -> bool {
        self.called.0.load(Ordering::SeqCst)
    }
}

async fn times(ctx: Ctx, _input: NoInput) -> Result<[i64; 2], CoreError> {
    Ok([ctx.clock.now(), ctx.clock.running()])
}

static TIMES: &[ActionSpec] = &[ActionSpec {
    name: "test.times",
    description: "Returns the wall time and the running time",
    cost: Cost::Free,
    reversibility: Reversibility::Read,
    autonomy: None,
    agent: Agent::AtEveryLevel,
    input_schema: schema::<NoInput>,
    output_schema: schema::<[i64; 2]>,
    call: |ctx, input| json_call(ctx, input, times),
}];

#[tokio::test]
async fn r2_22_every_action_reads_the_same_clock() -> Outcome {
    let folder = TempDir::new()?;
    let store = Arc::new(Store::open(folder.path())?);
    let (clock, seam) = Clock::seam(START, 7);
    let ctx = Ctx::new(PathBuf::new(), store, Arc::new(clock))?;
    let dispatcher = Dispatcher::start(TIMES, || ctx)?;
    for run in 0..2 {
        assert_eq!(
            dispatcher.dispatch("test.times", json!({})).await?,
            json!([START + run, 7 + run])
        );
        seam.run(TICK);
    }
    Ok(())
}

#[test]
fn r2_22_now_is_the_computers_wall_time_in_ms_since_1970() -> Outcome {
    let wall = || Ok::<_, Box<dyn Error>>(SystemTime::now().duration_since(UNIX_EPOCH)?);
    let clock = Clock::start(0);
    let before = ms(wall()?);
    let now = clock.now();
    assert!((before..=ms(wall()?)).contains(&now), "{now}");
    Ok(())
}

#[test]
fn r2_45_the_seam_starts_where_it_is_told_and_stands_still() {
    for start in [START, 0, -1, i64::MIN, i64::MAX] {
        let (clock, _seam) = Clock::seam(start, 0);
        assert_eq!((clock.now(), clock.now()), (start, start));
    }
}

#[test]
fn r2_45_a_clock_set_by_hand_moves_the_wall_time_both_ways_and_not_the_running_time() {
    for by in [ms(YEAR), -ms(YEAR), -ms(DAY), -1, 0] {
        let (clock, seam) = Clock::seam(START, 7);
        seam.move_wall(by);
        assert_eq!((clock.now(), clock.running()), (START + by, 7), "{by}");
        seam.move_wall(-by);
        assert_eq!((clock.now(), clock.running()), (START, 7), "{by}");
    }
}

#[test]
fn r2_44_running_time_grows_by_time_awake_and_never_by_a_sleep_or_a_set_clock() {
    let (clock, seam) = Clock::seam(START, 5_000);
    assert_eq!((clock.now(), clock.running()), (START, 5_000));
    seam.run(HOUR);
    let ran = 5_000 + ms(HOUR);
    assert_eq!((clock.now(), clock.running()), (START + ms(HOUR), ran));
    seam.sleep(DAY);
    assert_eq!(
        (clock.now(), clock.running()),
        (START + ms(HOUR + DAY), ran)
    );
    seam.move_wall(-ms(YEAR));
    assert_eq!(clock.running(), ran);
    seam.run(TICK);
    assert_eq!(
        (clock.now(), clock.running()),
        (START + ms(HOUR + DAY + TICK) - ms(YEAR), ran + 1)
    );
}

#[test]
fn r2_44_after_a_restart_running_time_goes_on_from_the_value_the_store_held() {
    let (before, seam) = Clock::seam(START, 0);
    seam.run(DAY);
    let (after, seam) = Clock::seam(before.now() + ms(YEAR), before.running());
    seam.run(HOUR);
    assert_eq!(after.running(), ms(DAY + HOUR));
}

#[tokio::test(start_paused = true)]
async fn r2_44_the_computers_running_time_is_the_held_value_plus_the_awake_time_since() {
    let clock = Clock::start(5_000);
    assert_eq!(clock.running(), 5_000);
    advance(Duration::from_secs(90)).await;
    assert_eq!(clock.running(), 95_000);
}

#[test]
fn r2_45_a_due_time_that_already_passed_ends_at_the_first_look() {
    let (clock, _seam) = clock();
    for at in [START, START - 1, START - ms(YEAR), i64::MIN] {
        let mut wait = Task::new(clock.until(DueAt::at(at, DAY)));
        assert_eq!(wait.ended(), Some(()), "{at}");
    }
}

#[test]
fn r2_45_a_wait_ends_when_the_wall_time_reaches_its_due_time_and_not_1_ms_before() {
    let (clock, seam) = clock();
    let mut wait = Task::new(clock.until(due_in(HOUR, DAY)));
    assert_eq!(wait.ended(), None);
    seam.run(HOUR - TICK);
    assert_eq!(wait.ended(), None);
    seam.run(TICK);
    assert_eq!(wait.ended(), Some(()));
}

#[test]
fn r2_45_a_due_time_with_a_span_of_0_is_never_ahead() {
    let (clock, _seam) = clock();
    assert_eq!(
        Task::new(clock.until(due_in(HOUR, Duration::ZERO))).ended(),
        Some(())
    );
}

#[test]
fn r2_45_the_largest_due_time_and_span_wait_and_overflow_nothing() {
    let (clock, seam) = clock();
    let mut wait = Task::new(clock.until(DueAt::at(i64::MAX, Duration::MAX)));
    assert_eq!(wait.ended(), None);
    seam.run(YEAR);
    assert_eq!(wait.ended(), None);
    seam.run(Duration::from_millis(u64::MAX));
    assert_eq!((wait.ended(), clock.now()), (Some(()), i64::MAX));
}

#[tokio::test(start_paused = true)]
async fn r2_45_the_computers_timer_takes_the_largest_due_time() {
    let clock = Clock::start(0);
    let mut wait = Task::new(clock.until(DueAt::at(i64::MAX, Duration::MAX)));
    assert_eq!(wait.ended(), None);
}

#[test]
fn r2_32_a_due_time_that_passed_in_a_sleep_ends_at_the_wake() {
    let (clock, seam) = clock();
    let mut wait = Task::new(clock.until(due_in(HOUR, DAY)));
    assert_eq!(wait.ended(), None);
    seam.sleep(HOUR * 3);
    assert_eq!((wait.ended(), clock.running()), (Some(()), 0));
}

#[test]
fn r2_32_a_wake_before_the_due_time_only_looks_again_and_counts_the_sleep() {
    let (clock, seam) = clock();
    let mut wait = Task::new(clock.until(due_in(HOUR, DAY)));
    assert_eq!(wait.ended(), None);
    clock.wake();
    assert_eq!(wait.ended(), None);
    seam.sleep(MINUTE * 20);
    assert_eq!(wait.ended(), None);
    seam.run(MINUTE * 40 - TICK);
    assert_eq!(wait.ended(), None);
    seam.run(TICK);
    assert_eq!(wait.ended(), Some(()));
}

#[test]
fn r2_45_a_clock_set_past_a_due_time_ends_the_wait_at_the_next_wake() {
    let (clock, seam) = clock();
    let mut wait = Task::new(clock.until(due_in(HOUR, DAY)));
    assert_eq!(wait.ended(), None);
    seam.move_wall(ms(YEAR));
    assert_eq!(wait.ended(), None);
    clock.wake();
    assert_eq!(wait.ended(), Some(()));
}

#[test]
fn r2_45_a_clock_set_back_in_a_wait_holds_it_no_longer_than_its_span() {
    for (ahead, span) in [(MINUTE, MINUTE), (HOUR, DAY), (DAY, DAY)] {
        for set_back in [DAY, YEAR] {
            let (clock, seam) = clock();
            let mut wait = Task::new(clock.until(due_in(ahead, span)));
            assert_eq!(wait.ended(), None);
            seam.run(MINUTE / 6);
            seam.move_wall(-ms(set_back));
            seam.run(span - MINUTE / 6 - TICK);
            assert_eq!(wait.ended(), None, "{ahead:?} {span:?} {set_back:?}");
            seam.run(TICK);
            assert_eq!(wait.ended(), Some(()), "{ahead:?} {span:?} {set_back:?}");
        }
    }
}

#[test]
fn r2_45_a_wait_counts_its_span_from_its_own_start() {
    let (clock, seam) = clock();
    seam.run(YEAR);
    let mut wait = Task::new(clock.until(due_in(YEAR + DAY, DAY)));
    assert_eq!(wait.ended(), None);
    seam.run(DAY - TICK);
    assert_eq!(wait.ended(), None);
    seam.run(TICK);
    assert_eq!(wait.ended(), Some(()));
}

#[test]
fn r2_45_a_clock_set_ahead_and_back_changes_no_due_time() {
    let (clock, seam) = clock();
    let mut wait = Task::new(clock.until(due_in(HOUR, DAY)));
    assert_eq!(wait.ended(), None);
    seam.move_wall(ms(YEAR));
    seam.move_wall(-ms(YEAR));
    seam.run(HOUR - TICK);
    assert_eq!(wait.ended(), None);
    seam.run(TICK);
    assert_eq!(wait.ended(), Some(()));
}

#[test]
fn r2_45_a_due_time_recorded_further_ahead_than_its_span_waits_1_span() {
    let (clock, seam) = clock();
    let mut wait = Task::new(clock.until(due_in(YEAR, DAY)));
    assert_eq!(wait.ended(), None);
    seam.run(DAY - TICK);
    assert_eq!(wait.ended(), None);
    seam.run(TICK);
    assert_eq!(wait.ended(), Some(()));
}

#[test]
fn r2_45_2_waits_due_at_the_same_instant_both_end_and_a_later_one_goes_on() {
    let (clock, seam) = clock();
    let mut waits =
        [HOUR, HOUR, HOUR + TICK].map(|ahead| Task::new(clock.until(due_in(ahead, DAY))));
    let mut ended = || waits.each_mut().map(|wait| wait.ended().is_some());
    assert_eq!(ended(), [false, false, false]);
    seam.run(HOUR);
    assert_eq!(ended(), [true, true, false]);
    seam.run(TICK);
    assert!(ended()[2]);
}

#[test]
fn r2_45_a_wait_cancelled_before_it_is_due_wakes_nobody_and_leaves_the_others() {
    let (clock, seam) = clock();
    let mut cancelled = Task::new(clock.until(due_in(HOUR, DAY)));
    let mut kept = Task::new(clock.until(due_in(HOUR, DAY)));
    assert_eq!((cancelled.ended(), kept.ended()), (None, None));
    let called = Arc::clone(&cancelled.called);
    drop(cancelled);
    seam.run(HOUR);
    assert!(!called.0.load(Ordering::SeqCst));
    assert_eq!(kept.ended(), Some(()));
}

#[tokio::test]
async fn r2_45_a_due_time_read_back_after_a_restart_keeps_its_wall_time() -> Outcome {
    const TABLE: &[&str] = &["CREATE TABLE due (at_ms INTEGER NOT NULL);"];
    let folder = TempDir::new()?;
    let (clock, seam) = clock();
    let next_due_at = clock.now() + ms(DAY);
    let store = Store::open_with(folder.path(), TABLE)?;
    store
        .write(move |db| Ok(db.execute("INSERT INTO due VALUES (?1)", [next_due_at])?))
        .await?;
    store.close()?;
    seam.run(HOUR);

    let (clock, seam) = Clock::seam(clock.now() + ms(HOUR * 5), clock.running());
    let store = Store::open_with(folder.path(), TABLE)?;
    let due = store
        .read(|db| {
            Ok(DueAt::at(
                db.query_row("SELECT at_ms FROM due", [], |row| row.get(0))?,
                DAY,
            ))
        })
        .await?;
    let mut wait = Task::new(clock.until(due));
    assert_eq!(wait.ended(), None);
    seam.run(HOUR * 18 - TICK);
    assert_eq!(wait.ended(), None);
    seam.run(TICK);
    assert_eq!((wait.ended(), clock.now()), (Some(()), next_due_at));
    Ok(())
}

#[test]
fn r2_45_a_clock_another_thread_moves_between_2_looks_loses_no_wait() -> Outcome {
    let moves: [fn(&Seam); 2] = [|seam| seam.run(HOUR), |seam| seam.sleep(HOUR)];
    let enough_to_stop_some_in_a_look = 4 * thread::available_parallelism()?.get();
    for round in 0..ROUNDS {
        let (clock, seam) = clock();
        let (looking, moved) = (AtomicUsize::new(0), AtomicBool::new(false));
        let last_before_the_move = || {
            let mut last = Task::new(clock.until(due_in(HOUR, DAY)));
            let ended = last.ended();
            looking.fetch_add(1, Ordering::SeqCst);
            assert_eq!(ended, None);
            while !moved.load(Ordering::SeqCst) {
                let mut next = Task::new(clock.until(due_in(HOUR, DAY)));
                if next.ended().is_some() {
                    break;
                }
                last = next;
            }
            last
        };
        let lasts = thread::scope(|threads| {
            let lookers: Vec<_> = (0..enough_to_stop_some_in_a_look)
                .map(|_| threads.spawn(last_before_the_move))
                .collect();
            while looking.load(Ordering::SeqCst) < lookers.len() {
                thread::yield_now();
            }
            moves[round % 2](&seam);
            moved.store(true, Ordering::SeqCst);
            lookers.into_iter().map(|looker| looker.join()).collect()
        });
        let lasts: Result<Vec<_>, _> = lasts;
        for mut last in lasts.map_err(|_| "a looker panicked")? {
            assert_eq!(last.ended(), Some(()), "round {round}");
        }
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn r2_45_the_computers_timer_ends_a_wait_after_its_span_awake() {
    let clock = Clock::start(0);
    let mut wait = Task::new(clock.until(DueAt::at(clock.now() + ms(YEAR), HOUR)));
    assert_eq!(wait.ended(), None);
    advance(HOUR - TICK).await;
    assert!(!wait.woken(), "the timer woke the wait before its span");
    assert_eq!(wait.ended(), None);
    advance(TICK + TIMER_ROUNDS_UP).await;
    assert_eq!(wait.ended(), Some(()));
}

#[test]
fn r2_32_the_wake_signal_reaches_every_wait_taken_before_it_and_none_taken_after() {
    let signals: [fn(&Clock, &Seam); 2] = [|clock, _| clock.wake(), |_, seam| seam.sleep(TICK)];
    for signal in signals {
        let (clock, seam) = clock();
        let mut polled = Task::new(clock.woken());
        assert_eq!(polled.ended(), None);
        let mut unpolled = Task::new(clock.woken());
        signal(&clock, &seam);
        let mut late = Task::new(clock.woken());
        assert_eq!(
            (polled.ended(), unpolled.ended(), late.ended()),
            (Some(()), Some(()), None)
        );
    }
}

#[test]
fn r2_32_time_that_passes_and_a_clock_set_by_hand_fire_no_wake_signal() {
    let (clock, seam) = clock();
    let mut woken = Task::new(clock.woken());
    assert_eq!(woken.ended(), None);
    seam.run(YEAR);
    seam.move_wall(ms(YEAR));
    seam.move_wall(-ms(YEAR));
    assert_eq!(woken.ended(), None);
}

#[test]
fn r2_45_the_seam_tells_of_each_wait_that_begins_and_of_nothing_else() -> Outcome {
    let (clock, seam) = clock();
    let mut waits = seam.waits();
    assert!(!waits.has_changed()?);
    let mut first = Task::new(clock.within(TEN_MINUTES, never()));
    assert_eq!(first.ended(), None);
    assert!(waits.has_changed()?);
    waits.mark_unchanged();
    assert_eq!(first.ended(), None);
    seam.run(MINUTE);
    assert_eq!(first.ended(), None);
    assert!(!waits.has_changed()?);
    let mut second = Task::new(clock.until(due_in(HOUR, HOUR)));
    assert_eq!(second.ended(), None);
    assert!(waits.has_changed()?);
    Ok(())
}

#[test]
fn r2_33_an_event_before_the_deadline_gives_its_output() {
    let (clock, seam) = clock();
    let mut at_once = Task::new(clock.within(TEN_MINUTES, async { 7 }));
    assert_eq!(at_once.ended(), Some(Ok(7)));
    let event = clock.until(due_in(MINUTE * 10 - TICK, DAY));
    let mut later = Task::new(clock.within(TEN_MINUTES, event));
    assert_eq!(later.ended(), None);
    seam.run(MINUTE * 10 - TICK);
    assert_eq!(later.ended(), Some(Ok(())));
}

#[test]
fn r2_33_with_no_sleep_a_10_minute_deadline_times_out_at_10_minutes() {
    let (clock, seam) = clock();
    let mut wait = Task::new(clock.within(TEN_MINUTES, never()));
    assert_eq!(wait.ended(), None);
    seam.run(MINUTE * 10 - TICK);
    clock.wake();
    assert_eq!(wait.ended(), None);
    seam.run(TICK);
    assert_eq!(wait.ended(), Some(Err(TimedOut)));
}

#[test]
fn r2_33_time_run_far_past_a_deadline_times_it_out() {
    let (clock, seam) = clock();
    let mut wait = Task::new(clock.within(TEN_MINUTES, never()));
    assert_eq!(wait.ended(), None);
    seam.run(YEAR);
    assert_eq!(wait.ended(), Some(Err(TimedOut)));
}

#[test]
fn r2_33_an_event_at_the_same_instant_as_the_deadline_wins() {
    let (clock, seam) = clock();
    let event = clock.until(due_in(MINUTE * 10, DAY));
    let mut wait = Task::new(clock.within(TEN_MINUTES, event));
    assert_eq!(wait.ended(), None);
    seam.run(MINUTE * 10);
    assert_eq!(wait.ended(), Some(Ok(())));
}

#[test]
fn r2_33_a_deadline_of_0_takes_only_an_event_that_is_ready() {
    let (clock, _seam) = clock();
    let now = Deadline::lasting(Duration::ZERO);
    let mut looks = 0;
    let looked_at_once = poll_fn(|_| {
        looks += 1;
        assert_eq!(looks, 1, "the wait went on after its deadline");
        Poll::<()>::Pending
    });
    assert_eq!(
        Task::new(clock.within(now, looked_at_once)).ended(),
        Some(Err(TimedOut))
    );
    assert_eq!(
        Task::new(clock.within(now, async { 7 })).ended(),
        Some(Ok(7))
    );
}

#[test]
fn r2_33_a_sleep_in_a_deadline_starts_its_wait_again_at_its_full_length() {
    let half_a_second = Duration::from_millis(500);
    for slept in [HOUR, half_a_second] {
        let (clock, seam) = clock();
        let mut wait = Task::new(clock.within(TEN_MINUTES, never()));
        assert_eq!(wait.ended(), None);
        seam.run(MINUTE * 5);
        seam.sleep(slept);
        assert_eq!(wait.ended(), None, "{slept:?}");
        seam.run(MINUTE * 5);
        assert_eq!(wait.ended(), None, "{slept:?}");
        seam.run(MINUTE * 10 - TICK);
        assert_eq!(wait.ended(), None, "{slept:?}");
        seam.run(TICK);
        assert_eq!(wait.ended(), Some(Err(TimedOut)), "{slept:?}");
    }
}

#[test]
fn r2_33_an_event_after_a_sleep_past_the_deadline_still_gives_its_output() {
    let (clock, seam) = clock();
    let event = clock.until(due_in(HOUR + MINUTE * 15, DAY));
    let mut wait = Task::new(clock.within(TEN_MINUTES, event));
    assert_eq!(wait.ended(), None);
    seam.sleep(HOUR);
    seam.run(MINUTE * 10);
    assert_eq!(wait.ended(), None);
    seam.run(MINUTE * 5);
    assert_eq!(wait.ended(), Some(Ok(())));
}

#[test]
fn r2_33_a_wake_starts_a_deadline_again_when_less_wall_time_than_the_deadline_passed() {
    let (clock, seam) = clock();
    let mut wait = Task::new(clock.within(TEN_MINUTES, never()));
    assert_eq!(wait.ended(), None);
    seam.sleep(MINUTE * 5);
    seam.move_wall(-ms(MINUTE * 6));
    seam.run(MINUTE * 10);
    assert_eq!((wait.ended(), clock.now()), (None, START + ms(MINUTE * 9)));
    seam.run(MINUTE * 10);
    assert_eq!(wait.ended(), Some(Err(TimedOut)));
}

#[test]
fn r2_33_a_wake_before_the_wait_began_starts_nothing_again() {
    for awake_since in [Duration::ZERO, TICK, HOUR] {
        let (clock, seam) = clock();
        seam.sleep(HOUR);
        seam.run(awake_since);
        let mut wait = Task::new(clock.within(TEN_MINUTES, never()));
        assert_eq!(wait.ended(), None);
        seam.run(MINUTE * 10);
        assert_eq!(wait.ended(), Some(Err(TimedOut)), "{awake_since:?}");
    }
}

#[test]
fn r2_33_a_clock_set_back_after_a_wake_holds_no_deadline_open() {
    let (clock, seam) = clock();
    seam.sleep(HOUR);
    seam.move_wall(-ms(DAY));
    let mut wait = Task::new(clock.within(TEN_MINUTES, never()));
    assert_eq!(wait.ended(), None);
    seam.run(MINUTE * 10);
    assert_eq!(wait.ended(), Some(Err(TimedOut)));
}

#[test]
fn r2_33_a_clock_set_back_in_a_deadline_changes_nothing() {
    for set_back in [TICK, DAY, YEAR] {
        let (clock, seam) = clock();
        let mut wait = Task::new(clock.within(TEN_MINUTES, never()));
        assert_eq!(wait.ended(), None);
        seam.move_wall(-ms(set_back));
        seam.run(MINUTE * 10 - TICK);
        assert_eq!(wait.ended(), None, "{set_back:?}");
        seam.run(TICK);
        assert_eq!(wait.ended(), Some(Err(TimedOut)), "{set_back:?}");
    }
}

#[test]
fn r2_33_a_clock_set_ahead_by_more_than_1_s_starts_a_deadline_again_once() {
    for (ahead, again) in [(1_000, false), (1_001, true), (ms(YEAR), true)] {
        let (clock, seam) = clock();
        let mut wait = Task::new(clock.within(TEN_MINUTES, never()));
        assert_eq!(wait.ended(), None);
        seam.move_wall(ahead);
        seam.run(MINUTE * 10);
        let first = wait.ended();
        assert_eq!(first.is_none(), again, "{ahead}");
        if again {
            seam.run(MINUTE * 10);
            assert_eq!(wait.ended(), Some(Err(TimedOut)), "{ahead}");
        }
    }
}

#[test]
fn r2_33_each_sleep_in_a_deadline_starts_it_again() {
    let (clock, seam) = clock();
    let mut wait = Task::new(clock.within(TEN_MINUTES, never()));
    assert_eq!(wait.ended(), None);
    for _ in 0..3 {
        seam.run(MINUTE * 9);
        seam.sleep(DAY);
        seam.run(MINUTE);
        assert_eq!(wait.ended(), None);
    }
    seam.run(MINUTE * 10);
    assert_eq!(wait.ended(), Some(Err(TimedOut)));
}

#[tokio::test(start_paused = true)]
async fn r2_33_a_cancelled_run_has_2_s_on_the_computers_clock() {
    let clock = Clock::start(0);
    let mut wait = Task::new(clock.within(Deadline::CANCEL_ABORT, never()));
    assert_eq!(wait.ended(), None);
    advance(Duration::from_secs(2) - TICK).await;
    assert!(!wait.woken(), "the timer woke the wait before its deadline");
    assert_eq!(wait.ended(), None);
    advance(TICK + TIMER_ROUNDS_UP).await;
    assert_eq!(wait.ended(), Some(Err(TimedOut)));
}

#[test]
fn r2_33_a_deadline_that_passed_says_so() {
    let error: Box<dyn Error> = Box::new(TimedOut);
    assert_eq!(error.to_string(), "the deadline passed before the event");
}
