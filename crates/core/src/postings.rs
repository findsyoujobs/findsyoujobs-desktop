//! The text of a posting that a scan left on its board, because the job misses the user's search
//! (`coding-agent/specs/05-discovery.md`, R5.10).

use findsyoujobs_sources::board::Board;
use findsyoujobs_store::jobs as rows;

use crate::boards::InChrome;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::jobs::{self, Job, JobInput};
use crate::places;
use crate::scan::{is_silent, refresh, scanned};
use crate::search;

/// The job with its text, which the app reads from the job's own board when it keeps none. What the board says of the
/// job now can bring it into the list. When the page gives no text, the app keeps why.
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
        let board = job.board_url.clone().unwrap_or_default();
        let posting = search::posting(job)?;
        let now = ctx.clock.now();
        let index = places::index().await?;
        let read = match InChrome::at(&ctx, &board) {
            Some(mut board) => {
                board.look_up(&posting, index, now);
                board.detail(posting, &ctx).await
            }
            None => Board::find(&board)?.read_again(posting, &ctx.http).await,
        };
        let read = match read {
            Err(silent) if is_silent(&silent) => return Err(silent.into()),
            Ok(posting) if posting.description.trim().is_empty() => {
                let detail = "the board has no text of the posting";
                Err(CoreError::new(ErrorCode::PostingEmpty, detail))
            }
            read => read.map_err(CoreError::from),
        };
        if let Err(unread) = &read {
            let (id, why) = (id.clone(), unread.code().to_string());
            let keep = move |db: &_| rows::text_failed(db, &id, &why);
            ctx.store.write(keep).await?;
        }
        let mut posting = read?;
        posting.company = company;
        let keep = move |db: &_| {
            refresh(db, &scanned(posting, false, now), now)?;
            rows::page_read(db, url.as_deref(), now, None)?;
            Ok(search::check(db, index, Some(&id)))
        };
        ctx.store.write(keep).await??;
    }
    jobs::get(ctx, input).await
}
