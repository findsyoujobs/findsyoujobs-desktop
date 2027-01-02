//! The app's only clock, and the only 2 ways to wait on time: [`Clock::until`] a due time, and
//! [`Clock::within`] a deadline (`coding-agent/adr/0004-the-clock-across-a-sleep.md`).

#[cfg(feature = "test-seams")]
mod seam;

use std::fmt;
use std::pin::pin;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use findsyoujobs_store::DueAt;
use tokio::sync::Notify;
use tokio::sync::futures::Notified;
use tokio::time::Instant;

#[cfg(feature = "test-seams")]
pub use seam::Seam;

const TIMER_SLACK: Duration = Duration::from_secs(1);

/// How long a wait on an event may last, in time awake. Each one is named here, with its reason.
///
/// ```compile_fail,E0423
/// let unnamed = findsyoujobs_core::clock::Deadline(std::time::Duration::from_millis(500));
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Deadline(Duration);

impl Deadline {
    /// A cancelled run gets this long to stop by itself before the runner aborts it.
    pub const CANCEL_ABORT: Self = Self(Duration::from_secs(2));

    /// From the start of a model call to its first byte. OpenAI's API sends no byte while a model
    /// reasons.
    pub const LLM_FIRST_BYTE: Self = Self(Duration::from_mins(5));

    /// Between 2 chunks of a model's reply. OpenRouter sends a comment line and Anthropic a `ping`
    /// while a model works.
    pub const LLM_IDLE: Self = Self(Duration::from_mins(1));

    /// A whole call to a model through a command-line tool, which can be silent while it thinks.
    pub const CLI_CALL: Self = Self(Duration::from_mins(10));

    /// A free command of a command-line tool, or the start of the user's own shell, which runs all of
    /// their start files.
    pub const CLI_STATUS: Self = Self(Duration::from_secs(30));

    /// How long a quit of the app waits for its command-line tools to end. macOS can hold a program that is
    /// new to it for seconds before a kill reaches it.
    pub const CLI_END: Self = Self(Duration::from_secs(5));

    /// From Chrome's start until it is ready for its first tab, before the app ends it and starts 1 more.
    /// In 1 night on 1 Mac, 2 of 12,482 starts stood still for good, and 12,352 of the 12,417 that answered
    /// took under 15 s.
    /// <https://github.com/findsyoujobs/findsyoujobs-lab/tree/main/coding-agent/evidence/2027-01-01-chrome-start-stuck>
    pub const BROWSER_STANDS_STILL: Self = Self(Duration::from_secs(15));

    /// From Chrome's first start until it is ready: the 15 s of a Chrome that stands still, and a minute for
    /// its end and the next one. A Chrome took up to 44.3 s on a Mac with a busy disk. On 24 machines that had
    /// not started Chrome before, 1 Chrome took 0.9 to 8.4 s, and 4 at once took up to 43.7 s.
    /// <https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/52983508443>
    pub const BROWSER_LAUNCH: Self = Self(Duration::from_secs(75));

    /// A new tab, or 1 read or act on a page.
    pub const PAGE_ACTION: Self = Self(Duration::from_secs(10));

    /// A page and everything it asks for.
    pub const PAGE_LOAD: Self = Self(Duration::from_secs(45));

    /// The end of the load of a job board's page, once the page arrived. 6 pages of Indeed took 1.3 to 4.0 s.
    pub const LOAD_END: Self = Self(Duration::from_secs(10));

    /// A PDF of a page the app wrote itself.
    pub const PDF_PRINT: Self = Self(Duration::from_secs(30));

    /// A page's answer once its script ended. A page that works answers in 1 ms.
    pub const SCRIPT_END: Self = Self(Duration::from_millis(500));

    /// An answer of Chrome itself, and the end of a tab or of an idle Chrome. A stuck tab took 0.5 s.
    pub const BROWSER_END: Self = Self(Duration::from_secs(1));

    /// How long a quit of the app waits for Chrome, which can be at its start. A start took 0.7 s at most,
    /// and 164 of 180 closes took under 1 s, 177 under 3 s.
    pub const BROWSER_QUIT: Self = Self(Duration::from_secs(3));

    /// A form's own work on what it got, such as reading a resume. Lever's took 4 s.
    pub const FORM_BUSY: Self = Self(Duration::from_secs(30));

    /// From the open of a list, or the last letter typed in one, to its options.
    pub const LIST_OPENS: Self = Self(Duration::from_secs(5));

    /// From the press on a cookie banner's button to the end of the banner.
    pub const BANNER_GOES: Self = Self(Duration::from_secs(2));

    /// From a page's load to the moment its scripts have all they asked for. On 15 live forms it took
    /// 4.2 s at most.
    pub const FORM_QUIET: Self = Self(Duration::from_secs(20));

    /// A resume's way to the form's server.
    pub const UPLOAD: Self = Self(Duration::from_mins(1));

    /// From the last answer that a page got to the moment it has nothing more to send. In 10 recorded
    /// uploads on Ashby, 2 requests began at most 2.04 s apart, and the answer to the first one came in
    /// that time. So each pause was shorter than 2.04 s, and this leaves half of that as room.
    pub const PAGE_RESTS: Self = Self(Duration::from_secs(3));

    /// The same after a failed request, which a page may send again after a pause of its own.
    pub const PAGE_RETRIES: Self = Self(Duration::from_secs(5));

    /// From a page's load, or a press of its Next, to the fields that its script draws.
    pub const FORM_SHOWS: Self = Self(Duration::from_secs(20));

    /// From a click that Casey makes to what the page shows of it.
    pub const PAGE_CHANGES: Self = Self(Duration::from_secs(5));

    /// From the submit click to the words that say what became of it.
    pub const SUBMIT_ANSWER: Self = Self(Duration::from_mins(1));

    /// The live view says how many pictures came in a second, so it counts them for 1.
    pub const PICTURES_COUNTED: Self = Self(Duration::from_secs(1));

    /// How long an application waits for the resume that the app writes for it.
    pub const RESUME_WRITTEN: Self = Self(Duration::from_mins(10));

    /// How long an application that comes back waits for the end of the writing that the app stopped. The
    /// runner drops a run 2 s after its Stop, and then the store keeps the end.
    pub const STOP_SAVED: Self = Self(Duration::from_secs(15));

    /// How long Chrome stays open with no page of the app in it.
    pub const BROWSER_IDLE: Self = Self(Duration::from_mins(5));

    /// How long a new Chrome waits for the other pages of the app to close. One can be the page of a whole
    /// run, whose budget this is (`coding-agent/specs/11-applier.md`, section 5.3).
    pub const TABS_CLOSED: Self = Self(Duration::from_mins(20));

    /// 1 answer of a mail server. A search through a full mailbox takes the longest.
    pub const MAIL_ANSWER: Self = Self(Duration::from_mins(1));

    /// How long a sign-in at a mail provider waits for the candidate, who may have to find a password
    /// or a phone first.
    pub const MAIL_SIGN_IN: Self = Self(Duration::from_mins(10));

    /// From the moment an employer sends a code or a link by mail to its arrival.
    pub const MAIL_CODE: Self = Self(Duration::from_mins(3));

    /// How long the page of a form stays open for the candidate to type the code that its site mailed.
    /// It is the budget of a whole run (`coding-agent/specs/11-applier.md`, section 5.3).
    pub const CODE_TYPED: Self = Self(Duration::from_mins(20));

    /// From a click or a load to what a script of a people site draws.
    pub const SITE_SHOWS: Self = Self(Duration::from_secs(20));

    /// How long the sign-in page of a people site waits for the candidate, who may have to find a password
    /// or a phone first.
    pub const SITE_SIGN_IN: Self = Self(Duration::from_mins(15));

    /// This deadline, and the time a paced act takes by its own plan.
    #[must_use]
    pub const fn plus(self, pace: Duration) -> Self {
        Self(self.0.saturating_add(pace))
    }

    /// What is left of this deadline.
    #[must_use]
    pub const fn minus(self, passed: Duration) -> Self {
        Self(self.0.saturating_sub(passed))
    }

    /// The wall time at which this deadline passes for a wait that starts at `now`.
    pub fn after(self, now: i64) -> i64 {
        now.saturating_add_unsigned(u64::try_from(self.0.as_millis()).unwrap_or(u64::MAX))
    }

    /// A deadline for a Rust test.
    #[cfg(feature = "test-seams")]
    pub const fn lasting(span: Duration) -> Self {
        Self(span)
    }
}

/// The deadline passed before the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimedOut;

impl fmt::Display for TimedOut {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the deadline passed before the event")
    }
}

impl std::error::Error for TimedOut {}

/// The wall time, the app's running time, and every wait on either.
pub struct Clock {
    source: Source,
    held_ms: i64,
    wake: Arc<Notify>,
}

impl Clock {
    /// The computer's clock. `held_ms` is the running time the store held when it opened.
    pub fn start(held_ms: i64) -> Self {
        Self {
            source: Source::Computer {
                started: Instant::now(),
            },
            held_ms,
            wake: Arc::default(),
        }
    }

    /// The wall time in milliseconds since 1970, UTC. It can move both ways, because the candidate
    /// or the OS can set the clock.
    pub fn now(&self) -> i64 {
        self.source.read().wall_ms
    }

    /// The app's running time in milliseconds: the value the store held, plus the time `Instant`
    /// measured since. A clock set by hand never moves it. It stands still while the computer
    /// sleeps on macOS and Linux, and on Windows it counts the sleep.
    pub fn running(&self) -> i64 {
        self.held_ms + ms(self.source.read().awake)
    }

    /// Fires the wake signal: the computer woke, or the wall clock may have passed a due time.
    pub fn wake(&self) {
        self.wake.notify_waiters();
    }

    /// Ends at the first wake signal after this call. Take it before you look at a due time, so a
    /// signal that comes during the look still counts.
    pub fn woken(&self) -> Notified<'_> {
        self.wake.notified()
    }

    /// How much time of this clock has passed since `moment`.
    pub fn since(&self, moment: Instant) -> Duration {
        match &self.source {
            Source::Computer { .. } => moment.elapsed(),
            #[cfg(feature = "test-seams")]
            Source::Seam(time) => time.since(moment),
        }
    }

    /// Ends once [`Clock::now`] reaches `due`. A timer or the wake signal only tells it to look
    /// again. If the clock is set back during the wait, it ends after the span of `due`, awake.
    pub async fn until(&self, due: DueAt) {
        let began = self.source.read().awake;
        loop {
            let woken = self.woken();
            let Reading { wall_ms, awake } = self.source.read();
            let remaining = due.remaining(wall_ms, awake - began);
            if remaining.is_zero() {
                return;
            }
            tokio::select! {
                _ = self.source.reaches(awake + remaining) => {}
                () = woken => {}
            }
        }
    }

    /// The output of `event`, or [`TimedOut`] once `limit` passes first. Only time awake counts:
    /// after a sleep inside the wait, `limit` starts again at its full length.
    pub async fn within<T>(
        &self,
        limit: Deadline,
        event: impl Future<Output = T>,
    ) -> Result<T, TimedOut> {
        let mut event = pin!(event);
        let mut began = self.source.read();
        loop {
            let ended = tokio::select! {
                biased;
                output = &mut event => return Ok(output),
                ended = self.source.reaches(began.awake + limit.0) => ended,
            };
            if !self.slept(limit, began.wall_ms, ended.wall_ms) {
                return Err(TimedOut);
            }
            began = ended;
        }
    }

    fn slept(&self, limit: Deadline, began_ms: i64, ended_ms: i64) -> bool {
        let latest = began_ms.saturating_add(ms(limit.0 + TIMER_SLACK));
        let woke_inside = |woke_ms| began_ms < woke_ms && woke_ms <= ended_ms;
        ended_ms > latest || self.source.last_wake_ms().is_some_and(woke_inside)
    }
}

struct Reading {
    wall_ms: i64,
    awake: Duration,
}

enum Source {
    Computer {
        started: Instant,
    },
    #[cfg(feature = "test-seams")]
    Seam(Arc<seam::Time>),
}

impl Source {
    fn read(&self) -> Reading {
        match self {
            Self::Computer { started } => Reading {
                wall_ms: epoch_ms(SystemTime::now()),
                awake: started.elapsed(),
            },
            #[cfg(feature = "test-seams")]
            Self::Seam(time) => time.read(),
        }
    }

    async fn reaches(&self, awake: Duration) -> Reading {
        match self {
            Self::Computer { started } => {
                #[expect(
                    clippy::disallowed_methods,
                    reason = "ban B2: the app's 1 timer. It fires at a recorded due time or a named deadline"
                )]
                tokio::time::sleep_until(*started + awake).await;
                self.read()
            }
            #[cfg(feature = "test-seams")]
            Self::Seam(time) => time.reaches(awake).await,
        }
    }

    fn last_wake_ms(&self) -> Option<i64> {
        match self {
            Self::Computer { .. } => None,
            #[cfg(feature = "test-seams")]
            Self::Seam(time) => time.last_wake_ms(),
        }
    }
}

fn ms(span: Duration) -> i64 {
    i64::try_from(span.as_millis()).unwrap_or(i64::MAX)
}

fn epoch_ms(time: SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => ms(after),
        Err(before) => -ms(before.duration()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r2_22_a_computer_set_before_1970_reads_a_negative_time() {
        let before = UNIX_EPOCH - Duration::from_millis(1_500);
        assert_eq!(epoch_ms(before), -1_500);
    }
}
