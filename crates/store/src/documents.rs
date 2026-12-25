//! The tailored resume of each application, and the older ones it replaced.

use rusqlite::{Connection, OptionalExtension, Row, named_params};
use serde_json::Value;

use crate::applications::{EventKind, write_change};
use crate::ops::{RequestedBy, State};
use crate::{StoreError, new_id};

macro_rules! document {
    () => {
        "SELECT id, application_id, operation_id, markdown, notes, guidance, model, resume_markdown,
            resume_version, superseded_by IS NOT NULL AS is_superseded, created_at, edited_at,
            (SELECT iif(count(*) = count(cost_usd), sum(cost_usd), NULL) FROM llm_calls
                WHERE operation_id = documents.operation_id) AS cost_usd
        FROM documents"
    };
}

const SUPERSEDE: &str = "UPDATE documents SET superseded_by = ?2
    WHERE application_id = ?1 AND superseded_by IS NULL";
const INSERT: &str = "INSERT INTO documents (id, application_id, operation_id, markdown, notes,
        guidance, model, resume_markdown, resume_version, created_at)
    VALUES (:id, :application_id, :operation_id, :markdown, :notes, :guidance, :model,
        :resume_markdown, :resume_version, :now)";
const NEWEST: &str = concat!(
    document!(),
    " WHERE application_id = ?1 AND superseded_by IS NULL"
);
const GET: &str = concat!(document!(), " WHERE id = ?1");
const EDIT: &str = "UPDATE documents SET markdown = ?2, edited_at = ?3
    WHERE id = ?1 AND markdown <> ?2 RETURNING application_id";
const LAST_RUN: &str = "SELECT id, state, error_code, input,
        (SELECT findings FROM held_back WHERE operation_id = operations.id) AS findings
    FROM operations WHERE application_id = ?1 AND kind = ?2 ORDER BY rowid DESC LIMIT 1";
const HOLD_BACK: &str = "INSERT INTO held_back (operation_id, findings) VALUES (?1, ?2)";

pub(crate) const STATEMENTS: &[&str] = &[SUPERSEDE, INSERT, NEWEST, GET, EDIT, LAST_RUN, HOLD_BACK];

/// A tailored resume that passed every check.
#[derive(Clone, Debug)]
pub struct Written {
    pub application_id: String,
    /// The operation that wrote it.
    pub operation_id: String,
    pub markdown: String,
    /// A JSON list of strings, which only the core reads.
    pub notes: Value,
    /// What the candidate asked of it.
    pub guidance: String,
    pub model: String,
    /// The candidate's own resume as it was then.
    pub resume_markdown: String,
    pub resume_version: u32,
}

/// A tailored resume the app keeps.
#[derive(Clone, Debug)]
pub struct Document {
    pub id: String,
    pub written: Written,
    /// A newer one took its place.
    pub is_superseded: bool,
    /// What its model calls cost in US dollars, or `None` when the cost of 1 is not known.
    pub cost_usd: Option<f64>,
    /// Milliseconds since the Unix epoch, as every time in this table.
    pub created_at: i64,
    pub edited_at: Option<i64>,
}

/// The newest operation that was to write a document for an application.
#[derive(Clone, Debug)]
pub struct Run {
    pub operation_id: String,
    pub state: State,
    pub error_code: Option<String>,
    /// What it was asked, which only the core reads.
    pub input: Value,
    /// A JSON list of why it was held back, which only the core reads.
    pub findings: Option<Value>,
}

/// Keeps a tailored resume in the place of the one before it, and returns its id.
pub fn write(
    db: &Connection,
    new: &Written,
    made_by: RequestedBy,
    now: i64,
) -> Result<String, StoreError> {
    let id = new_id();
    db.execute(SUPERSEDE, (&new.application_id, &id))?;
    db.execute(
        INSERT,
        named_params! {
            ":id": id,
            ":application_id": new.application_id,
            ":operation_id": new.operation_id,
            ":markdown": new.markdown,
            ":notes": new.notes,
            ":guidance": new.guidance,
            ":model": new.model,
            ":resume_markdown": new.resume_markdown,
            ":resume_version": new.resume_version,
            ":now": now,
        },
    )?;
    write_change(
        db,
        &new.application_id,
        EventKind::ResumeWritten,
        made_by,
        now,
    )?;
    Ok(id)
}

/// The newest tailored resume of an application.
pub fn newest(db: &Connection, application_id: &str) -> Result<Option<Document>, StoreError> {
    let newest = db.query_row(NEWEST, [application_id], document);
    Ok(newest.optional()?)
}

pub fn get(db: &Connection, id: &str) -> Result<Option<Document>, StoreError> {
    Ok(db.query_row(GET, [id], document).optional()?)
}

/// Replaces the text of a tailored resume. The same text changes nothing.
pub fn edit(
    db: &Connection,
    id: &str,
    markdown: &str,
    made_by: RequestedBy,
    now: i64,
) -> Result<(), StoreError> {
    let edited = db.query_row(EDIT, (id, markdown, now), |row| row.get(0));
    let edited: Option<String> = edited.optional()?;
    match edited {
        Some(application_id) => {
            write_change(db, &application_id, EventKind::ResumeEdited, made_by, now)
        }
        None => Ok(()),
    }
}

/// The newest operation of `kind` for an application.
pub fn last_run(
    db: &Connection,
    application_id: &str,
    kind: &str,
) -> Result<Option<Run>, StoreError> {
    let last = db.query_row(LAST_RUN, (application_id, kind), |row| {
        Ok(Run {
            operation_id: row.get("id")?,
            state: row.get("state")?,
            error_code: row.get("error_code")?,
            input: row.get("input")?,
            findings: row.get("findings")?,
        })
    });
    Ok(last.optional()?)
}

/// Keeps why an operation's document was held back.
pub fn hold_back(db: &Connection, operation_id: &str, findings: &Value) -> Result<(), StoreError> {
    db.execute(HOLD_BACK, (operation_id, findings))?;
    Ok(())
}

fn document(row: &Row<'_>) -> rusqlite::Result<Document> {
    Ok(Document {
        id: row.get("id")?,
        written: Written {
            application_id: row.get("application_id")?,
            operation_id: row.get("operation_id")?,
            markdown: row.get("markdown")?,
            notes: row.get("notes")?,
            guidance: row.get("guidance")?,
            model: row.get("model")?,
            resume_markdown: row.get("resume_markdown")?,
            resume_version: row.get("resume_version")?,
        },
        is_superseded: row.get("is_superseded")?,
        cost_usd: row.get("cost_usd")?,
        created_at: row.get("created_at")?,
        edited_at: row.get("edited_at")?,
    })
}
