//! What application forms ask that the resume does not say: the candidate's facts, and the questions
//! that only they can answer.

use rusqlite::{Connection, OptionalExtension, Row, named_params};
use serde_json::Value;

use crate::StoreError;

const FACTS: &str = "SELECT facts FROM applicant";
const SAVE: &str = "INSERT INTO applicant (id, facts) VALUES (1, ?1)
    ON CONFLICT (id) DO UPDATE SET facts = excluded.facts";
const ASK: &str = "INSERT INTO questions (key, label, country, is_legal, options, asked_at)
    VALUES (:key, :label, :country, :is_legal, :options, :now)
    ON CONFLICT (key) DO UPDATE SET label = excluded.label, options = excluded.options,
        asked_at = excluded.asked_at, answer = NULL, answered_at = NULL";
const ASKED_BY: &str = "INSERT OR IGNORE INTO question_applications VALUES (?1, ?2)";
const ANSWER: &str = "UPDATE questions SET answer = ?2, answered_at = ?3 WHERE key = ?1";
const FORGET: &str = "DELETE FROM questions
    WHERE country = ?1 AND is_legal = 1 AND answer IS NOT NULL";
const QUESTIONS: &str = "SELECT key, label, country, is_legal, options, answer,
        (SELECT json_group_array(application_id) FROM question_applications AS asked
            WHERE asked.key = questions.key) AS application_ids
    FROM questions ORDER BY answered_at IS NOT NULL, answered_at DESC, rowid";

pub(crate) const STATEMENTS: &[&str] = &[FACTS, SAVE, ASK, ASKED_BY, ANSWER, FORGET, QUESTIONS];

/// A question of a form that neither the app nor a model may answer.
#[derive(Clone, Debug)]
pub struct Question {
    /// The question's words and its country, so 2 forms that ask the same share it.
    pub key: String,
    /// The words of the form that asked it last.
    pub label: String,
    /// The country that the answer counts in, or `None` when it counts in 1 application alone.
    pub country: Option<String>,
    /// It may ask for a legal fact, so a new right to work there makes the answer old.
    pub is_legal: bool,
    /// A JSON list of the answers that form offers, which only the core reads.
    pub options: Value,
    /// `None` until the candidate answers.
    pub answer: Option<String>,
    /// The applications that asked it.
    pub application_ids: Vec<String>,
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
            ":country": question.country,
            ":is_legal": question.is_legal,
            ":options": question.options,
            ":now": now,
        },
    )?;
    let mut ids = question.application_ids.iter();
    ids.try_for_each(|id| db.execute(ASKED_BY, (&question.key, id)).map(drop))?;
    Ok(())
}

/// Keeps the candidate's answer. `false` says that no form asked this.
pub fn answer(db: &Connection, key: &str, answer: &str, now: i64) -> Result<bool, StoreError> {
    Ok(db.execute(ANSWER, (key, answer, now))? == 1)
}

/// Drops the answers to legal questions that count in `country`.
pub fn forget(db: &Connection, country: &str) -> Result<(), StoreError> {
    db.execute(FORGET, [country])?;
    Ok(())
}

/// Every question, the ones with no answer first.
pub fn questions(db: &Connection) -> Result<Vec<Question>, StoreError> {
    let mut query = db.prepare(QUESTIONS)?;
    let rows = query.query_map([], question)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn question(row: &Row<'_>) -> rusqlite::Result<Question> {
    let ids: Value = row.get("application_ids")?;
    let ids = ids.as_array().into_iter().flatten();
    Ok(Question {
        key: row.get("key")?,
        label: row.get("label")?,
        options: row.get("options")?,
        answer: row.get("answer")?,
        country: row.get("country")?,
        is_legal: row.get("is_legal")?,
        application_ids: ids.filter_map(|id| Some(id.as_str()?.to_owned())).collect(),
    })
}
