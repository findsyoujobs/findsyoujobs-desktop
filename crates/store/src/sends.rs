//! What went out under the candidate's name: each form past its submit, and each invite and message
//! past its click. A form is not confirmed while its run has a time in `submitted_at` and no proof, as
//! [`crate::apply`] keeps it.

use std::fmt;

use rusqlite::types::{FromSql, FromSqlResult, ValueRef};
use rusqlite::{Connection, named_params};
use serde::{Deserialize, Serialize};

use crate::StoreError;
use crate::apply::{EvidenceFrom, Status};
use crate::ops::{RequestedBy, named};
use crate::people::NotAsked;

macro_rules! sends {
    () => {
        "(SELECT run.id, run.application_id, NULL AS contact_id, 'submit' AS action,
            CASE WHEN did.run_id IS NULL THEN NULL
                WHEN did.taken_at IS NULL OR did.taken_at < coalesce(run.submitted_at, did.pressed_at)
                    THEN operation.requested_by
                WHEN did.pressed_at = coalesce(run.submitted_at, did.pressed_at) THEN NULL
                ELSE 'user' END AS started_by,
            coalesce(run.submitted_at, did.last_at, run.started_at) AS sent_at, run.ended_at AS settled_at,
            CASE WHEN run.status IN ('submitted', 'already_applied') THEN 'sent'
                WHEN run.submitted_at IS NULL OR run.evidence_from = 'user' THEN 'not_sent'
                ELSE 'not_confirmed' END AS settled,
            run.status, run.evidence_from, run.evidence AS words, run.code, NULL AS why, NULL AS accepted_at
        FROM apply_runs AS run LEFT JOIN operations AS operation ON operation.id = run.operation_id
        LEFT JOIN (SELECT run_id, max(at) FILTER (WHERE kind = 'pressed') AS pressed_at,
                max(at) FILTER (WHERE kind = 'taken') AS taken_at,
                max(at) FILTER (WHERE kind IN ('page', 'pressed', 'taken')) AS last_at
            FROM run_steps GROUP BY run_id) AS did ON did.run_id = run.id
        WHERE run.submitted_at IS NOT NULL OR run.status = 'not_submitted'
            OR run.ended_at IS NOT NULL AND did.pressed_at IS NOT NULL
        UNION ALL
        SELECT ask.id, ask.application_id, ask.contact_id,
            CASE WHEN ask.kind = 'message' THEN 'message' WHEN ask.text = '' THEN 'invite'
                ELSE 'invite_with_note' END,
            'app', ask.sent_at, ask.settled_at,
            CASE WHEN ask.state = 'not_sent' THEN 'not_sent'
                WHEN ask.state = 'sent' OR ask.kind = 'invite' AND contact.accepted_at IS NOT NULL THEN 'sent'
                ELSE 'not_confirmed' END,
            NULL, NULL, '', NULL, ask.why, iif(ask.kind = 'invite', contact.accepted_at, NULL)
        FROM referral_asks AS ask JOIN contacts AS contact ON contact.id = ask.contact_id
        WHERE ask.sent_at IS NOT NULL) AS send
        WHERE (:action IS NULL OR action = :action) AND (:settled IS NULL OR settled = :settled)"
    };
}

const COUNT: &str = concat!("SELECT count(*) FROM ", sends!());
const LIST: &str = concat!(
    "SELECT page.id, iif(application.removed_at IS NULL, application.id, NULL) AS application_id,
        job.title, job.company, contact.name AS person, action, started_by, sent_at, page.settled_at,
        settled, page.status, evidence_from, words, code, why, page.accepted_at
    FROM (SELECT * FROM ",
    sends!(),
    " ORDER BY sent_at DESC, id DESC LIMIT :limit OFFSET :offset) AS page
    JOIN applications AS application ON application.id = page.application_id
    JOIN jobs AS job ON job.id = application.job_id
    LEFT JOIN contacts AS contact ON contact.id = page.contact_id
    ORDER BY sent_at DESC, page.id DESC"
);

pub(crate) const STATEMENTS: &[&str] = &[COUNT, LIST];

/// What went out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "SendAction")
)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// The form of an application.
    Submit,
    /// A connection invite with the ask in its note.
    InviteWithNote,
    /// A connection invite with no note.
    Invite,
    Message,
}

/// What became of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Settled {
    /// It is proven that the other side has it.
    Sent,
    /// It may have gone out, and nothing proves it yet. The app never sends it again.
    NotConfirmed,
    /// It is proven that the other side does not have it.
    NotSent,
}

macro_rules! stored_by_name {
    ($($name:ty),*) => {$(
        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.serialize(formatter)
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                named(value)
            }
        }
    )*};
}

stored_by_name!(Action, Settled);

/// 1 act that the app or the candidate cannot take back.
#[derive(Clone, Debug)]
pub struct Send {
    pub id: String,
    /// `None` once the candidate removed the application.
    pub application_id: Option<String>,
    pub title: String,
    pub company: String,
    /// Who an invite or a message went to.
    pub person: Option<String>,
    pub action: Action,
    /// The candidate for a press of theirs, and else who asked for the run. `None` if the run is not kept any
    /// more, or if it does not say whose press sent the form.
    pub started_by: Option<RequestedBy>,
    pub sent_at: i64,
    pub settled_at: Option<i64>,
    pub settled: Settled,
    /// How a form ended. `None` for an invite and for a message.
    pub status: Option<Status>,
    /// Who says what became of a form.
    pub evidence_from: Option<EvidenceFrom>,
    /// The page's own words, or the subject of the mail. Empty if the app has no such words.
    pub words: String,
    /// Why a form is not proven, as the core's word for it.
    pub code: Option<String>,
    /// Why an invite or a message did not go out.
    pub why: Option<NotAsked>,
    /// When the person accepted an invite.
    pub accepted_at: Option<i64>,
}

/// Which of them to list. `None` lists every one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Filter {
    pub action: Option<Action>,
    pub settled: Option<Settled>,
}

/// How many the filter lets through, and 1 page of them, the newest first.
pub fn list(
    db: &Connection,
    filter: Filter,
    offset: u32,
    limit: u32,
) -> Result<(u32, Vec<Send>), StoreError> {
    let action = filter.action.map(|action| action.to_string());
    let settled = filter.settled.map(|settled| settled.to_string());
    let of = named_params! { ":action": action, ":settled": settled };
    let total = db.query_row(COUNT, of, |row| row.get(0))?;
    let of = named_params! {
        ":action": action, ":settled": settled, ":limit": limit, ":offset": offset,
    };
    let page = db
        .prepare(LIST)?
        .query_map(of, |row| {
            Ok(Send {
                id: row.get("id")?,
                application_id: row.get("application_id")?,
                title: row.get("title")?,
                company: row.get("company")?,
                person: row.get("person")?,
                action: row.get("action")?,
                started_by: row.get("started_by")?,
                sent_at: row.get("sent_at")?,
                settled_at: row.get("settled_at")?,
                settled: row.get("settled")?,
                status: row.get("status")?,
                evidence_from: row.get("evidence_from")?,
                words: row.get("words")?,
                code: row.get("code")?,
                why: row.get("why")?,
                accepted_at: row.get("accepted_at")?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok((total, page))
}
