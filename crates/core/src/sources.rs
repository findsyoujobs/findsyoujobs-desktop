use findsyoujobs_sources::board::Board;
use findsyoujobs_store::sources::{self, Source};
use serde::{Deserialize, Serialize};

use crate::dispatch::Ctx;
use crate::error::CoreError;

/// The input of `sources.follow`: any link into a job board.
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

pub async fn follow(ctx: Ctx, input: Follow) -> Result<FollowedBoard, CoreError> {
    let board = Board::find(&input.url)?;
    let source = Source {
        url: board.url,
        source: board.source.name.to_owned(),
    };
    let kept = source.clone();
    let now = ctx.clock.now();
    ctx.store
        .write(move |db| sources::follow(db, &kept, now))
        .await?;
    Ok(FollowedBoard {
        url: source.url,
        source: source.source,
    })
}
