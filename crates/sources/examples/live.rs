//! Reads real job boards and prints what each one lists.
//!
//! It runs by hand, because no test may use the network:
//! `cargo run -p findsyoujobs-sources --example live -- https://jobs.smartrecruiters.com/Freshworks`

use std::error::Error;

use findsyoujobs_sources::board::Board;
use findsyoujobs_sources::http::Http;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let http = Http::new()?;
    for link in std::env::args().skip(1) {
        let board = Board::find(&link).map_err(|broken| broken.to_string())?;
        let listing = board
            .list(&http)
            .await
            .map_err(|broken| broken.to_string())?;
        println!(
            "{}: {} jobs, {} not read, stopped by: {:?}",
            board.url,
            listing.postings.len(),
            listing.rejected.len(),
            listing.stopped_by
        );
        for posting in listing.postings.into_iter().take(3) {
            let job = board.detail(posting, &http).await?;
            println!(
                "  {} | {} | {} | {:?} | {} bytes of description",
                job.title,
                job.company,
                job.location_text,
                job.workplace,
                job.description.len()
            );
        }
    }
    Ok(())
}
