//! Everything that the app ran, what it was about, how it ended and what it cost
//! (`coding-agent/specs/02-store-and-runner.md`, section 5.13).

use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::runs::{self, Ended, Filter};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::settings::known;
use crate::usage::Used;

const PAGE: u8 = 50;

/// What a run does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RunKind {
    /// Casey answers the user.
    Chat,
    Scan,
    Score,
    Tailor,
    Apply,
    LlmTest,
    /// Asks a model which job titles the resume fits.
    Titles,
    MailCheck,
    /// Asks a model what 1 mail says.
    Mail,
    PeopleSignIn,
    /// Looks whether the site still takes the sign-in.
    PeopleCheck,
    PeopleFind,
    PeopleSend,
    /// Reads who answered on the site.
    PeopleRead,
    ReferralPitch,
    ReferralReply,
}

/// The input of `runs.list`. A filter that is left out lets everything through.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RunsInput {
    pub kinds: Option<Vec<RunKind>>,
    pub ended: Option<Vec<Ended>>,
    /// How many to skip.
    pub offset: Option<u32>,
    /// The most to return, 50 if left out.
    pub limit: Option<u8>,
}

/// 1 page of what ran, the newest first.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Runs {
    /// How many lines the filters let through, on all pages.
    pub total: u32,
    /// The name of the site that the referrals work on, if the app has one.
    pub site: Option<String>,
    pub lines: Vec<RunLine>,
}

/// 1 run, or many runs that did the same and ended the same way: the scores of 1 request, and the checks
/// of the mailbox that the schedule starts.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct RunLine {
    /// The id of its newest run, for `operations.get`.
    pub id: String,
    pub kind: RunKind,
    /// How many runs it stands for.
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub runs: u32,
    /// Its application, or null if it has none or the user removed it.
    pub application_id: Option<String>,
    /// The title of its job. Of many runs, the job of the newest.
    pub title: Option<String>,
    pub company: Option<String>,
    /// Who an ask or a reply is about.
    pub person: Option<String>,
    pub chat_id: Option<String>,
    /// The title of its chat.
    pub chat: Option<String>,
    /// An answer of Casey is the work of the user who asked.
    pub started_by: RequestedBy,
    /// When it started, or when somebody asked for it while it has not started. Many scores give the time
    /// of the first, and many checks of the mailbox the time of the newest.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub at: i64,
    /// From its start to its end. It is null while it goes on, if it never started, and if the app closed
    /// while it ran.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub took_ms: Option<i64>,
    pub ended: Ended,
    /// Why it did not do its work.
    pub code: Option<ErrorCode>,
    /// What its model calls used and cost.
    pub used: Used,
}

pub async fn list(ctx: Ctx, input: RunsInput) -> Result<Runs, CoreError> {
    let (offset, limit) = (
        input.offset.unwrap_or(0),
        u32::from(input.limit.unwrap_or(PAGE)),
    );
    let filter = Filter {
        kinds: input.kinds.map(|kinds| json!(kinds)),
        ended: input.ended,
    };
    let read = move |db: &_| runs::list(db, &filter, offset, limit);
    let (total, rows) = ctx.store.read(read).await?;
    let lines = rows.into_iter().map(|line| {
        let code = line.code.as_deref();
        Ok(RunLine {
            kind: known("kind", &line.kind)?,
            code: code.map(|code| known("code", code)).transpose()?,
            id: line.id,
            runs: line.runs,
            application_id: line.application_id,
            title: line.title,
            company: line.company,
            person: line.person,
            chat_id: line.chat_id,
            chat: line.chat,
            started_by: line.started_by,
            at: line.at,
            took_ms: line.took_ms,
            ended: line.ended,
            used: line.used.into(),
        })
    });
    Ok(Runs {
        total,
        site: ctx.people.as_ref().map(|site| site.name.to_owned()),
        lines: lines.collect::<Result<_, CoreError>>()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::kinds::KINDS;

    #[test]
    fn every_kind_that_the_app_runs_has_a_name_here() -> Result<(), CoreError> {
        for kind in KINDS {
            known::<RunKind>("kind", kind.name)?;
        }
        Ok(())
    }
}
