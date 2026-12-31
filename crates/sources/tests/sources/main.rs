use std::time::Duration;

use tokio::time::error::Elapsed;

mod board_edges;
mod boards;
mod canonical;
mod feeds;
mod filters;
mod http;
mod identity;
mod job_boards;
mod job_type;
mod open_boards;
mod place;
mod public_address;
mod salary;
mod server;
mod text;
mod trust;
mod workplace;

type Checked = Result<(), Box<dyn std::error::Error>>;

#[expect(
    clippy::disallowed_methods,
    reason = "the wait is on the read, and a read that never ends fails the test after its limit instead of hanging it"
)]
async fn within<T>(limit: Duration, read: impl Future<Output = T>) -> Result<T, Elapsed> {
    tokio::time::timeout(limit, read).await
}
