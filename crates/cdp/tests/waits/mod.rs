use std::error::Error;
use std::panic::Location;
use std::pin::pin;
use std::process::Command;
use std::time::Duration;

use findsyoujobs_cdp::CdpError;
use tokio::time::timeout;

pub type Failure = Box<dyn Error>;

pub const MINUTE: Duration = Duration::from_secs(60);

/// The end of `event`. An event that never comes is printed at once, because a rig that then fails to end Chrome
/// hides the test's own error. After a minute the test gives up on it, so what its Chromes do is printed too, while
/// they still run.
#[allow(
    clippy::disallowed_methods,
    reason = "the wait is on the event, and an event that never comes fails the test instead of hanging it"
)]
#[track_caller]
pub fn within<T>(
    limit: Duration,
    event: impl Future<Output = T>,
) -> impl Future<Output = Result<T, Failure>> {
    let line = Location::caller();
    async move {
        let mut event = pin!(event);
        let ended = timeout(limit, event.as_mut()).await;
        ended.map_err(|_| {
            let late = format!("the event at {line} did not come within {limit:?}");
            eprintln!("{late}");
            if limit == MINUTE {
                eprintln!("{}", what_the_chromes_do());
            }
            late.into()
        })
    }
}

fn what_the_chromes_do() -> String {
    let look = include_str!("look.sh");
    match Command::new("sh").args(["-c", look]).output() {
        Ok(seen) => String::from_utf8_lossy(&[seen.stdout, seen.stderr].concat()).into_owned(),
        Err(error) => format!("the look at the Chromes failed: {error}"),
    }
}

#[track_caller]
pub fn answer<T>(
    call: impl Future<Output = Result<T, CdpError>>,
) -> impl Future<Output = Result<T, Failure>> {
    let answered = within(MINUTE, call);
    async { Ok(answered.await??) }
}

#[track_caller]
pub fn failure<T>(
    call: impl Future<Output = Result<T, CdpError>>,
) -> impl Future<Output = Result<CdpError, Failure>> {
    let ended = within(MINUTE, call);
    async { ended.await?.err().ok_or("the call succeeded".into()) }
}
