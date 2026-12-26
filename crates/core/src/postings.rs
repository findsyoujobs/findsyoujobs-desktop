//! The text of a posting that a scan left on its board, because the job misses the user's search
//! (`coding-agent/specs/05-discovery.md`, R5.10).

use findsyoujobs_sources::board::Board;
use findsyoujobs_store::jobs as rows;

use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::jobs::{self, Job, JobInput};
use crate::places;
use crate::scan::{refresh, scanned};
use crate::search;

/// The job with its text, which the app reads from the job's own board when it keeps none. What the board says of the
/// job now can bring it into the list.
pub async fn read(ctx: Ctx, input: JobInput) -> Result<Job, CoreError> {
    let id = input.id.clone();
    let found = ctx.store.read(move |db| rows::found(db, Some(&id)));
    let found = found.await?.pop();
    if let Some(job) = found.filter(|job| job.description.is_empty()) {
        let (id, company, url) = (
            job.id.clone(),
            job.company.clone(),
            job.canonical_url.clone(),
        );
        let board = Board::find(job.board_url.as_deref().unwrap_or_default())?;
        let posting = search::posting(job)?;
        let mut posting = board.read_again(posting, &ctx.http).await?;
        if posting.description.trim().is_empty() {
            let detail = "the board has no text of the posting";
            return Err(CoreError::new(ErrorCode::PostingEmpty, detail));
        }
        posting.company = company;
        let (index, now) = (places::index().await?, ctx.clock.now());
        let keep = move |db: &_| {
            refresh(db, &scanned(posting, false, now), now)?;
            rows::page_read(db, url.as_deref(), now, None)?;
            Ok(search::check(db, index, Some(&id)))
        };
        ctx.store.write(keep).await??;
    }
    jobs::get(ctx, input).await
}
