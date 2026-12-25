use findsyoujobs_sources::board::Board;
use findsyoujobs_store::ops;
use findsyoujobs_store::sources::{self, Source};
use serde::{Deserialize, Serialize};

use crate::app::{NoInput, NoOutput};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::scan::{self, ScanReport};

/// The board that `sources.follow` or `sources.unfollow` is about: any link into it.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Follow {
    pub url: String,
}

/// The output of `sources.follow`.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FollowedBoard {
    /// The bare link of the board, with no query and no job.
    pub url: String,
    /// The kind of job board, such as `greenhouse`.
    pub source: String,
}

/// The output of `sources.list`: the job boards the candidate follows, the oldest first.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Sources {
    pub sources: Vec<FollowedSource>,
}

/// A job board the candidate follows, and what the last scan got from it.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FollowedSource {
    pub url: String,
    /// The kind of job board, such as `greenhouse`.
    pub source: String,
    /// The company's name in its own postings, or null until the app has 1 of its jobs.
    pub company: Option<String>,
    /// Null when the last finished scan did not include this board.
    pub last_read: Option<LastRead>,
}

/// What the last finished scan got from 1 job board.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LastRead {
    /// Milliseconds since 1970, UTC.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_u64))
    )]
    pub at: i64,
    /// How many jobs the board listed.
    pub jobs: u32,
    /// How many new jobs the app left out, because they miss what the user looks for.
    pub not_wanted: u32,
    /// Why the app did not read the whole board, or null when it did.
    pub failure: Option<ErrorCode>,
}

pub async fn follow(ctx: Ctx, input: Follow) -> Result<FollowedBoard, CoreError> {
    let board = Board::find(&input.url)?;
    let source = Source {
        url: board.url,
        source: board.source.name.to_owned(),
    };
    let (kept, now) = (source.clone(), ctx.clock.now());
    ctx.store
        .write(move |db| sources::follow(db, &kept, now))
        .await?;
    Ok(FollowedBoard {
        url: source.url,
        source: source.source,
    })
}

pub async fn unfollow(ctx: Ctx, input: Follow) -> Result<NoOutput, CoreError> {
    let board = Board::find(&input.url)?;
    ctx.store
        .write(move |db| sources::unfollow(db, &board.url))
        .await?;
    Ok(NoOutput {})
}

pub async fn list(ctx: Ctx, _input: NoInput) -> Result<Sources, CoreError> {
    let read = |db: &_| Ok((sources::followed(db)?, ops::last_result(db, scan::KIND)?));
    let (followed, last) = ctx.store.read(read).await?;
    let last: Option<(i64, ScanReport)> = last
        .map(|(at, result)| serde_json::from_value(result).map(|report| (at, report)))
        .transpose()
        .map_err(|error| CoreError::new(ErrorCode::InvalidOutput, error.to_string()))?;
    let last_read = |url: &str| {
        let (at, report) = last.as_ref()?;
        let board = report.boards.iter().find(|board| board.url == url)?;
        Some(LastRead {
            at: *at,
            jobs: board.fetched,
            not_wanted: board.not_wanted(),
            failure: board.failure.as_ref().map(|failure| failure.code),
        })
    };
    let sources = followed
        .into_iter()
        .map(|followed| FollowedSource {
            last_read: last_read(&followed.source.url),
            url: followed.source.url,
            source: followed.source.source,
            company: followed.company,
        })
        .collect();
    Ok(Sources { sources })
}
