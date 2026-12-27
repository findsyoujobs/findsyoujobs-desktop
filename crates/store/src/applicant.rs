//! What application forms ask that the resume does not say: the candidate's facts, and the questions
//! that only they can answer.

use rusqlite::{Connection, OptionalExtension, Params, Row};
use serde_json::{Value, json};

use crate::{StoreError, new_id};

const FACTS: &str = "SELECT facts FROM applicant";
const SAVE: &str = "INSERT INTO applicant (id, facts) VALUES (1, ?1)
    ON CONFLICT (id) DO UPDATE SET facts = excluded.facts";
const ADD: &str = "INSERT INTO questions (key, words, label, options, asked_at)
    VALUES (?1, ?2, ?3, ?4, ?5)";
const AGAIN: &str = "UPDATE questions SET label = ?2, options = ?3, asked_at = ?4 WHERE key = ?1";
const ASKING: &str = "SELECT key, words, label, options, answer FROM questions WHERE words = ?1";
const ANSWER: &str = "UPDATE questions SET answer = ?2, answered_at = ?3 WHERE key = ?1";
const IS_ASKED: &str = "SELECT EXISTS (SELECT 1 FROM questions WHERE key = ?1)";
const QUESTIONS: &str = "SELECT key, words, label, options, answer FROM questions
    ORDER BY asked_at DESC, rowid";

pub(crate) const STATEMENTS: &[&str] =
    &[FACTS, SAVE, ADD, AGAIN, ASKING, IS_ASKED, ANSWER, QUESTIONS];

/// A question of a form that neither the app nor a model may answer. 2 forms that ask the same words
/// with the same list share it, and another list makes another question.
#[derive(Clone, Debug)]
pub struct Question {
    pub key: String,
    /// What it asks, in 1 spelling for every form.
    pub words: String,
    /// The words of the form that asked it last.
    pub label: String,
    /// A JSON list of the answers that form offers, which only the core reads.
    pub options: Value,
    /// `None` until the candidate answers.
    pub answer: Option<String>,
}

impl Question {
    /// Whether a form that asks `words` and offers `options`, in any order, asks this question.
    pub fn is(&self, words: &str, options: &[String]) -> bool {
        let own = self.options.as_array().into_iter().flatten();
        let own: Vec<&str> = own.filter_map(Value::as_str).collect();
        self.words == words
            && options.iter().all(|one| own.contains(&one.as_str()))
            && own
                .iter()
                .all(|one| options.iter().any(|other| other == one))
    }
}

/// The candidate's facts, which only the core reads, or `None` before the first save.
pub fn facts(db: &Connection) -> Result<Option<Value>, StoreError> {
    Ok(db.query_row(FACTS, [], |row| row.get(0)).optional()?)
}

pub fn save(db: &Connection, facts: &Value) -> Result<(), StoreError> {
    db.execute(SAVE, [facts])?;
    Ok(())
}

/// Asks a question and gives its key. The answer that it has stays, because only the candidate
/// changes an answer.
pub fn ask(
    db: &Connection,
    (words, label, options): (&str, &str, &[String]),
    now: i64,
) -> Result<String, StoreError> {
    let known = listed(db, ASKING, [words])?;
    let known = known.into_iter().find(|one| one.is(words, options));
    let options = json!(options);
    if let Some(Question { key, .. }) = known {
        db.execute(AGAIN, (&key, label, options, now))?;
        return Ok(key);
    }
    let key = new_id();
    db.execute(ADD, (&key, words, label, options, now))?;
    Ok(key)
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
    listed(db, QUESTIONS, [])
}

fn listed(db: &Connection, sql: &str, of: impl Params) -> Result<Vec<Question>, StoreError> {
    let mut query = db.prepare(sql)?;
    let rows = query.query_map(of, question)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(crate) fn question(row: &Row<'_>) -> rusqlite::Result<Question> {
    Ok(Question {
        key: row.get("key")?,
        words: row.get("words")?,
        label: row.get("label")?,
        options: row.get("options")?,
        answer: row.get("answer")?,
    })
}
