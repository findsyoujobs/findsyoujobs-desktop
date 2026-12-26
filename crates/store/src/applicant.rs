//! What application forms ask that the resume does not say: the candidate's facts, and the questions
//! that only they can answer.

use rusqlite::{Connection, OptionalExtension, Row, named_params};
use serde_json::Value;

use crate::StoreError;

const FACTS: &str = "SELECT facts FROM applicant";
const SAVE: &str = "INSERT INTO applicant (id, facts) VALUES (1, ?1)
    ON CONFLICT (id) DO UPDATE SET facts = excluded.facts";
const ASK: &str = "INSERT INTO questions (key, label, options, asked_at)
    VALUES (:key, :label, :options, :now)
    ON CONFLICT (key) DO UPDATE SET label = excluded.label, options = excluded.options,
        asked_at = excluded.asked_at,
        answer = NULL, answered_at = NULL";
const ANSWER: &str = "UPDATE questions SET answer = ?2, answered_at = ?3 WHERE key = ?1";
const IS_ASKED: &str = "SELECT EXISTS (SELECT 1 FROM questions WHERE key = ?1)";
const QUESTIONS: &str = "SELECT key, label, options, answer FROM questions
    ORDER BY asked_at DESC, rowid";

pub(crate) const STATEMENTS: &[&str] = &[FACTS, SAVE, ASK, IS_ASKED, ANSWER, QUESTIONS];

/// A question of a form that neither the app nor a model may answer.
#[derive(Clone, Debug)]
pub struct Question {
    /// The question's words in 1 form, so 2 forms that ask the same share it.
    pub key: String,
    /// The words of the form that asked it last.
    pub label: String,
    /// A JSON list of the answers that form offers, which only the core reads.
    pub options: Value,
    /// `None` until the candidate answers.
    pub answer: Option<String>,
}

/// The candidate's facts, which only the core reads, or `None` before the first save.
pub fn facts(db: &Connection) -> Result<Option<Value>, StoreError> {
    Ok(db.query_row(FACTS, [], |row| row.get(0)).optional()?)
}

pub fn save(db: &Connection, facts: &Value) -> Result<(), StoreError> {
    db.execute(SAVE, [facts])?;
    Ok(())
}

/// Asks a question again, and forgets the answer that did not fit.
pub fn ask(db: &Connection, question: &Question, now: i64) -> Result<(), StoreError> {
    db.execute(
        ASK,
        named_params! {
            ":key": question.key,
            ":label": question.label,
            ":options": question.options,
            ":now": now,
        },
    )?;
    Ok(())
}

/// Whether a form asked this.
pub fn is_asked(db: &Connection, key: &str) -> Result<bool, StoreError> {
    Ok(db.query_row(IS_ASKED, [key], |row| row.get(0))?)
}

/// Keeps the candidate's answer. `false` says that no form asked this.
pub fn answer(db: &Connection, key: &str, answer: &str, now: i64) -> Result<bool, StoreError> {
    Ok(db.execute(ANSWER, (key, answer, now))? == 1)
}

/// Every question, the ones of the newest form first. An answer moves none of them.
pub fn questions(db: &Connection) -> Result<Vec<Question>, StoreError> {
    let mut query = db.prepare(QUESTIONS)?;
    let rows = query.query_map([], question)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(crate) fn question(row: &Row<'_>) -> rusqlite::Result<Question> {
    Ok(Question {
        key: row.get("key")?,
        label: row.get("label")?,
        options: row.get("options")?,
        answer: row.get("answer")?,
    })
}
