//! What ran, line by line. 1 line stands for 1 operation, for all scores of 1 request that ended the
//! same way, or for all checks of the mailbox by the schedule that did.

use std::fmt;

use rusqlite::types::{FromSql, FromSqlResult, ValueRef};
use rusqlite::{Connection, named_params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::StoreError;
use crate::ops::{RequestedBy, named};
use crate::usage::{Total, spend, total_row, totals};

macro_rules! line {
    () => {
        "CASE WHEN kind = 'score' THEN ifnull(batch_id, id)
            WHEN kind = 'mail_check' AND requested_by = 'schedule' THEN kind ELSE id END"
    };
}

macro_rules! end {
    () => {
        "iif(state IN ('queued', 'running', 'waiting'), 'working', state)"
    };
}

macro_rules! at {
    () => {
        "ifnull(started_at, created_at)"
    };
}

/// A form tells how its own run ended, because its operation fails when the form waits for an answer, and
/// a mail can prove the form later. It waits for the candidate only while nothing came after it.
macro_rules! form {
    () => {
        "(SELECT CASE
            WHEN run.status IN ('submitted', 'already_applied') THEN 'done'
            WHEN run.status IN ('submitting', 'unconfirmed') THEN 'not_confirmed'
            WHEN run.status = 'cancelled' THEN 'stopped'
            WHEN run.status = 'interrupted' THEN 'interrupted'
            WHEN run.code = 'stopped_before_submit' THEN 'tested'
            WHEN run.status = 'waiting_for_user' OR run.code IN
                ('captcha_shown', 'email_code_needed', 'account_needed', 'file_needed')
            THEN iif(EXISTS (SELECT 1 FROM applications AS a WHERE a.id = run.application_id
                    AND a.removed_at IS NULL AND a.archived_at IS NULL
                    AND a.stage IN ('queued', 'seeking_referral')
                    AND NOT EXISTS (SELECT 1 FROM apply_runs
                        WHERE application_id = a.id AND rowid > run.rowid)
                    AND NOT EXISTS (SELECT 1 FROM operations WHERE application_id = a.id
                        AND kind = 'apply' AND state IN ('queued', 'running', 'waiting'))),
                'needs_you', 'stopped')
            ELSE 'failed' END
        FROM apply_runs AS run WHERE run.operation_id = line ORDER BY run.rowid DESC LIMIT 1)"
    };
}

macro_rules! lines {
    () => {
        concat!(
            "(SELECT *, CASE WHEN state = 'working'
                THEN iif(EXISTS (SELECT 1 FROM operations WHERE ",
            line!(),
            " = line AND hold_id IN (SELECT id FROM llm_holds WHERE until_at IS NULL)),
                    'needs_you', 'working')
                ELSE ifnull(iif(kind = 'apply', ",
            form!(),
            ", NULL), CASE state WHEN 'succeeded' THEN 'done' WHEN 'cancelled' THEN 'stopped'
                    WHEN 'unconfirmed' THEN 'not_confirmed' ELSE state END) END AS ended
            FROM (SELECT ",
            line!(),
            " AS line, ",
            end!(),
            " AS state, requested_by, kind, count(*) AS runs, max(rowid) AS newest,
                    iif(kind = 'score', min(",
            at!(),
            "), max(",
            at!(),
            ")) AS at
                FROM operations
                WHERE :kinds IS NULL OR kind IN (SELECT value FROM json_each(:kinds))
                GROUP BY 1, 2, 3))
            WHERE :ended IS NULL OR ended IN (SELECT value FROM json_each(:ended))"
        )
    };
}

macro_rules! of_line {
    ($of:literal) => {
        concat!(
            "FROM operations WHERE ",
            line!(),
            " = ",
            $of,
            "line AND ",
            end!(),
            " = ",
            $of,
            "state AND requested_by = ",
            $of,
            "requested_by"
        )
    };
}

const COUNT: &str = concat!("SELECT count(*) FROM ", lines!());
const LIST: &str = concat!(
    "SELECT o.id, page.line, page.state, page.requested_by, page.kind, page.runs, page.at, page.ended,
        iif(a.removed_at IS NULL, a.id, NULL) AS application_id, job.title, job.company,
        (SELECT name FROM contacts WHERE id = CASE page.kind
            WHEN 'people_send' THEN (SELECT contact_id FROM referral_asks
                WHERE id = o.input ->> '$.ask_id')
            WHEN 'referral_reply' THEN (SELECT contact_id FROM replies WHERE id = o.input ->> '$.id')
            ELSE o.contact_id END) AS person,
        chat.id AS chat_id, chat.title AS chat,
        iif(page.kind = 'chat', 'user', page.requested_by) AS started_by,
        max(0, CASE WHEN page.state IN ('working', 'interrupted') THEN NULL
            WHEN page.kind = 'score' THEN (SELECT max(finished_at) - min(started_at) ",
    of_line!("page."),
    ") ELSE o.finished_at - o.started_at END) AS took_ms,
        iif(page.ended = 'done', NULL, ifnull((SELECT code FROM apply_runs
            WHERE operation_id = o.id ORDER BY rowid DESC LIMIT 1), o.error_code)) AS code
    FROM (SELECT * FROM ",
    lines!(),
    " ORDER BY at DESC, newest DESC LIMIT :limit OFFSET :offset) AS page
    JOIN operations AS o ON o.rowid = page.newest
    LEFT JOIN applications AS a ON a.id = o.application_id
    LEFT JOIN jobs AS job ON job.id = ifnull(o.job_id, a.job_id)
    LEFT JOIN chats AS chat ON page.kind = 'chat' AND chat.id = o.input ->> '$.chat_id'
    ORDER BY page.at DESC, page.newest DESC"
);

const USED: &str = concat!(
    "SELECT ",
    totals!(),
    " FROM llm_calls WHERE operation_id IN (SELECT id ",
    of_line!(":"),
    ")"
);

pub(crate) const STATEMENTS: &[&str] = &[COUNT, LIST, USED];

/// How a run ended, or where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(schemars::JsonSchema),
    schemars(rename = "RunEnd")
)]
#[serde(rename_all = "snake_case")]
pub enum Ended {
    /// It is queued, it runs, or it waits for what ends by itself.
    Working,
    /// Only the candidate can make it go on, such as with an answer to a form or with a new key.
    NeedsYou,
    /// A form that may have gone out, with nothing that proves it yet.
    NotConfirmed,
    /// A test run filled the form and stopped before Submit.
    Tested,
    /// It did its work. Of a form: the employer has it.
    Done,
    Stopped,
    /// The app closed while it ran.
    Interrupted,
    Failed,
}

impl fmt::Display for Ended {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

impl FromSql for Ended {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        named(value)
    }
}

/// 1 line of the list.
#[derive(Clone, Debug)]
pub struct Line {
    /// The id of its newest run.
    pub id: String,
    pub kind: String,
    /// How many runs it stands for.
    pub runs: u32,
    /// `None` once the candidate removed the application.
    pub application_id: Option<String>,
    pub title: Option<String>,
    pub company: Option<String>,
    pub person: Option<String>,
    pub chat_id: Option<String>,
    pub chat: Option<String>,
    pub started_by: RequestedBy,
    /// When the first of its scores started, or the newest of its mailbox checks. Before the start, when
    /// somebody asked for it.
    pub at: i64,
    /// `None` while it goes on, if it never started, and if the app closed while it ran.
    pub took_ms: Option<i64>,
    pub ended: Ended,
    /// Why it did not do its work, as the core's word for it.
    pub code: Option<String>,
    pub used: Total,
}

/// Which lines to list. `None` lists every one.
#[derive(Clone, Debug, Default)]
pub struct Filter {
    /// A JSON array of names.
    pub kinds: Option<Value>,
    pub ended: Option<Vec<Ended>>,
}

/// How many lines the filter lets through, and 1 page of them, the newest first.
pub fn list(
    db: &Connection,
    filter: &Filter,
    offset: u32,
    limit: u32,
) -> Result<(u32, Vec<Line>), StoreError> {
    let kinds = &filter.kinds;
    let ended = filter.ended.as_ref().map(|ended| json!(ended));
    let of = named_params! { ":kinds": kinds, ":ended": ended };
    let total = db.query_row(COUNT, of, |row| row.get(0))?;
    let of = named_params! {
        ":kinds": kinds, ":ended": ended, ":limit": limit, ":offset": offset,
    };
    let mut used = db.prepare(USED)?;
    let page = db
        .prepare(LIST)?
        .query_map(of, |row| {
            let line: String = row.get("line")?;
            let (state, requested_by): (String, String) =
                (row.get("state")?, row.get("requested_by")?);
            let of = named_params! {
                ":line": line, ":state": state, ":requested_by": requested_by,
            };
            Ok(Line {
                id: row.get("id")?,
                kind: row.get("kind")?,
                runs: row.get("runs")?,
                application_id: row.get("application_id")?,
                title: row.get("title")?,
                company: row.get("company")?,
                person: row.get("person")?,
                chat_id: row.get("chat_id")?,
                chat: row.get("chat")?,
                started_by: row.get("started_by")?,
                at: row.get("at")?,
                took_ms: row.get("took_ms")?,
                ended: row.get("ended")?,
                code: row.get("code")?,
                used: used.query_row(of, total_row)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok((total, page))
}
