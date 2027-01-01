//! Casey's nudge: 1 line about the user's search beside the bubble, at most 1 a day (R13.13).

use findsyoujobs_store::jobs::{self, Query, Tab};
use findsyoujobs_store::{Connection, StoreError, nudges as rows};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::Serialize;

use crate::app::NoInput;
use crate::dispatch::Ctx;
use crate::error::CoreError;
use crate::jobs::{JobQuery, after_first_scan, query};

/// The lowest score of a great fit, as `ui/src/discover/Score.tsx` colours it.
const GREAT: u8 = 85;

/// What Casey says, and what a press on it opens.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Nudge {
    /// An employer asks for an interview or a test, or makes an offer.
    Reply {
        application_id: String,
        company: String,
    },
    /// A new job fits the user's resume.
    GreatFit {
        job_id: String,
        title: String,
        company: String,
        score: u8,
    },
    /// How many jobs are new since yesterday.
    NewJobs { number: u32 },
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct TodaysNudge {
    /// Null when the user had 1 today, or when nothing came.
    pub nudge: Option<Nudge>,
}

/// The nudge of today, which counts as shown from now on.
pub async fn next(ctx: Ctx, _input: NoInput) -> Result<TodaysNudge, CoreError> {
    let now = ctx.clock.now();
    let new = JobQuery {
        tab: Some(Tab::New),
        ..JobQuery::default()
    };
    let new = query(new, now).await?;
    let find = move |db: &_| {
        if rows::has_today(db, now)? {
            return Ok(None);
        }
        let Some((kind, key, nudge)) = best(db, new, now)? else {
            return Ok(None);
        };
        rows::keep(db, kind, &key, now)?;
        Ok(Some(nudge))
    };
    let nudge = ctx.store.write(find).await?;
    Ok(TodaysNudge { nudge })
}

type Found = (&'static str, String, Nudge);

/// The best news that no nudge told yet, with its kind and its key: a reply, then a great fit, then the new jobs.
fn best(db: &Connection, mut new: Query, now: i64) -> Result<Option<Found>, StoreError> {
    for reply in rows::replies(db, new.new_since)? {
        if !rows::has(db, "reply", &reply.mail_id)? {
            let nudge = Nudge::Reply {
                application_id: reply.application_id,
                company: reply.company,
            };
            return Ok(Some(("reply", reply.mail_id, nudge)));
        }
    }
    for job in jobs::list(db, &new)?.1 {
        let score = job.score.filter(|_| !job.is_score_old).unwrap_or_default();
        if score >= GREAT && !rows::has(db, "great_fit", &job.id)? {
            let nudge = Nudge::GreatFit {
                job_id: job.id.clone(),
                title: job.title,
                company: job.company,
                score,
            };
            return Ok(Some(("great_fit", job.id, nudge)));
        }
    }
    if let Some(last) = rows::last(db, "new_jobs")? {
        new.new_since = new.new_since.max(last + 1);
    }
    let number = jobs::list(db, &after_first_scan(db, new)?)?.0.new;
    Ok((number > 0).then(|| ("new_jobs", now.to_string(), Nudge::NewJobs { number })))
}
