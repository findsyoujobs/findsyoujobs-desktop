//! Everything that went out under the candidate's name, and what proves it
//! (`coding-agent/specs/02-store-and-runner.md`, section 5.13).

use findsyoujobs_store::apply::{EvidenceFrom, Status};
use findsyoujobs_store::ops::RequestedBy;
use findsyoujobs_store::people::NotAsked;
use findsyoujobs_store::sends::{self, Action, Filter, Settled};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::settings::known;

const PAGE: u8 = 50;

/// The input of `sends.list`. A filter that is left out lets everything through.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SendsInput {
    pub action: Option<Action>,
    pub settled: Option<Settled>,
    /// How many to skip.
    pub offset: Option<u32>,
    /// The most to return, 50 if left out.
    pub limit: Option<u8>,
}

/// 1 page of what went out, the newest first.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Sends {
    /// How many the filters let through, on all pages.
    pub total: u32,
    /// The name of the site that the invites and the messages went to, if the app has one.
    pub site: Option<String>,
    pub sends: Vec<SentAct>,
}

/// 1 form, invite or message that went out or may have. Nobody can take it back.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct SentAct {
    pub id: String,
    pub action: Action,
    /// The application it belongs to, or null once the user removed it.
    pub application_id: Option<String>,
    /// The title of the job.
    pub title: String,
    pub company: String,
    /// Who an invite or a message went to.
    pub person: Option<String>,
    /// Who started it. A form that the user sent by hand in the app's browser is theirs. It is null
    /// when the app does not know whose press it was, or not any more.
    pub started_by: Option<RequestedBy>,
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub sent_at: i64,
    pub settled: Settled,
    /// When that was settled, or null while the app still looks.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub settled_at: Option<i64>,
    /// How a form ended, or null for an invite and for a message.
    pub status: Option<Status>,
    /// Who says what became of a form.
    pub evidence_from: Option<EvidenceFrom>,
    /// What the page said of the form, word for word or as the address it led to, or the subject of the
    /// mail that proves it. Empty if neither says anything.
    pub words: String,
    /// Why a form is not proven or did not go in.
    pub code: Option<ErrorCode>,
    /// Why an invite or a message did not go out.
    pub why: Option<NotAsked>,
    /// When the person accepted an invite.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub accepted_at: Option<i64>,
}

pub async fn list(ctx: Ctx, input: SendsInput) -> Result<Sends, CoreError> {
    let filter = Filter {
        action: input.action,
        settled: input.settled,
    };
    let (offset, limit) = (
        input.offset.unwrap_or(0),
        u32::from(input.limit.unwrap_or(PAGE)),
    );
    let read = move |db: &_| sends::list(db, filter, offset, limit);
    let (total, rows) = ctx.store.read(read).await?;
    let sends = rows.into_iter().map(|send| {
        let code = send.code.as_deref();
        Ok(SentAct {
            code: code.map(|code| known("code", code)).transpose()?,
            id: send.id,
            action: send.action,
            application_id: send.application_id,
            title: send.title,
            company: send.company,
            person: send.person,
            started_by: send.started_by,
            sent_at: send.sent_at,
            settled: send.settled,
            settled_at: send.settled_at,
            status: send.status,
            evidence_from: send.evidence_from,
            words: send.words,
            why: send.why,
            accepted_at: send.accepted_at,
        })
    });
    Ok(Sends {
        total,
        site: ctx.people.as_ref().map(|site| site.name.to_owned()),
        sends: sends.collect::<Result<_, CoreError>>()?,
    })
}
