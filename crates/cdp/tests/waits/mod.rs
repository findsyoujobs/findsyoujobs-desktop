use std::error::Error;
use std::time::Duration;

use findsyoujobs_cdp::CdpError;
use tokio::time::timeout;

pub type Failure = Box<dyn Error>;

pub const MINUTE: Duration = Duration::from_secs(60);

#[allow(
    clippy::disallowed_methods,
    reason = "the wait is on the event, and an event that never comes fails the test instead of hanging it"
)]
pub async fn within<T>(limit: Duration, event: impl Future<Output = T>) -> Result<T, Failure> {
    let ended = timeout(limit, event).await;
    ended.map_err(|_| format!("the event did not come within {limit:?}").into())
}

pub async fn answer<T>(call: impl Future<Output = Result<T, CdpError>>) -> Result<T, Failure> {
    Ok(within(MINUTE, call).await??)
}

pub async fn failure<T>(
    call: impl Future<Output = Result<T, CdpError>>,
) -> Result<CdpError, Failure> {
    let ended = within(MINUTE, call).await?;
    ended.err().ok_or("the call succeeded".into())
}
