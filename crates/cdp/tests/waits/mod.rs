use std::error::Error;
use std::panic::Location;
use std::time::Duration;

use findsyoujobs_cdp::CdpError;
use tokio::time::timeout;

pub type Failure = Box<dyn Error>;

pub const MINUTE: Duration = Duration::from_secs(60);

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
        let ended = timeout(limit, event).await;
        ended.map_err(|_| format!("the event at {line} did not come within {limit:?}").into())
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
