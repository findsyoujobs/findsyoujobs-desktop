//! What application forms ask that the resume does not say: the candidate's facts, and the questions
//! that only they can answer.

use std::collections::BTreeSet;

use rusqlite::types::Type;
use rusqlite::{Connection, Error, OptionalExtension, Params, Row};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::apply::Kind;
use crate::{StoreError, new_id};

const FACTS: &str = "SELECT facts FROM applicant";
const SAVE: &str = "INSERT INTO applicant (id, facts) VALUES (1, ?1)
    ON CONFLICT (id) DO UPDATE SET facts = excluded.facts";
const ADD: &str = "INSERT INTO questions (key, words, kind, nth, label, options, asked_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
const AGAIN: &str =
    "UPDATE questions SET label = ?2, options = ?3, asked_at = ?4, kind = ?5 WHERE key = ?1";
const ASKING: &str = "SELECT key, words, kind, nth, label, options, answer FROM questions
    WHERE words = ?1";
const ANSWER: &str = "UPDATE questions SET answer = ?2, answered_at = ?3 WHERE key = ?1";
const FORGET: &str = "UPDATE questions SET answer = NULL, answered_at = NULL WHERE key = ?1";
const ASKED: &str = "SELECT key, words, kind, nth, label, options, answer FROM questions
    WHERE key = ?1";
const QUESTIONS: &str = "SELECT key, words, kind, nth, label, options, answer FROM questions
    ORDER BY asked_at DESC, rowid";

pub(crate) const STATEMENTS: &[&str] = &[
    FACTS, SAVE, ADD, AGAIN, ASKING, ASKED, ANSWER, FORGET, QUESTIONS,
];

/// What a field of a form asks the candidate.
#[derive(Clone, Debug)]
pub struct Asking {
    /// What it asks, in 1 spelling for every form.
    pub words: String,
    /// The words of the form.
    pub label: String,
    pub kind: Kind,
    /// The answers it offers, or none when it takes any.
    pub options: Vec<String>,
    /// How many fields before it in the form ask the same words.
    pub nth: u32,
}

/// A question of a form that neither the app nor a model may answer. 2 forms that ask the same words
/// for the same kind of answer with the same list share it. A form that asks them twice has 2.
#[derive(Clone, Debug)]
pub struct Question {
    pub key: String,
    pub asking: Asking,
    /// An older version asked it and kept no kind of answer.
    pub is_of_any_kind: bool,
    /// The candidate's own answer, or `None` until they give one.
    pub answer: Option<String>,
}

impl Question {
    /// Whether a field asks this question. The order of the list is no matter.
    pub fn is_asked_by(&self, asking: &Asking) -> bool {
        let of = |one: &Asking| {
            let options: BTreeSet<_> = one.options.iter().cloned().collect();
            (one.words.clone(), one.nth, options)
        };
        of(&self.asking) == of(asking) && (self.is_of_any_kind || self.asking.kind == asking.kind)
    }
}

/// The candidate's facts, in a shape that only the core knows, or `None` before the first save.
pub fn facts<T: DeserializeOwned>(db: &Connection) -> Result<Option<T>, StoreError> {
    let read = |row: &Row<'_>| {
        serde_json::from_value(row.get(0)?)
            .map_err(|why| Error::FromSqlConversionFailure(0, Type::Text, why.into()))
    };
    Ok(db.query_row(FACTS, [], read).optional()?)
}

pub fn save(db: &Connection, facts: &Value) -> Result<(), StoreError> {
    db.execute(SAVE, [facts])?;
    Ok(())
}

/// Asks a question and gives its key. The answer that it has stays, because only the candidate
/// changes an answer.
pub fn ask(db: &Connection, asking: &Asking, now: i64) -> Result<String, StoreError> {
    let known = listed(db, ASKING, [&asking.words])?;
    let known = known.into_iter().find(|one| one.is_asked_by(asking));
    let (label, options) = (&asking.label, json!(asking.options));
    let kind = asking.kind.to_string();
    if let Some(Question { key, .. }) = known {
        db.execute(AGAIN, (&key, label, options, now, kind))?;
        return Ok(key);
    }
    let key = new_id();
    let of = (&key, &asking.words, kind, asking.nth, label, options, now);
    db.execute(ADD, of)?;
    Ok(key)
}

/// The question with this key, or `None` when no form asked it.
pub fn asked(db: &Connection, key: &str) -> Result<Option<Question>, StoreError> {
    Ok(listed(db, ASKED, [key])?.pop())
}

/// Keeps the candidate's answer. `false` says that no form asked this.
pub fn answer(db: &Connection, key: &str, answer: &str, now: i64) -> Result<bool, StoreError> {
    Ok(db.execute(ANSWER, (key, answer, now))? == 1)
}

/// Takes the answer back, so the question waits for one again.
pub fn forget_answer(db: &Connection, key: &str) -> Result<(), StoreError> {
    db.execute(FORGET, [key])?;
    Ok(())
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
    let options: Vec<String> = serde_json::from_value(row.get("options")?)
        .map_err(|why| Error::FromSqlConversionFailure(5, Type::Text, why.into()))?;
    let kind: Option<Kind> = row.get("kind")?;
    Ok(Question {
        key: row.get("key")?,
        is_of_any_kind: kind.is_none(),
        asking: Asking {
            words: row.get("words")?,
            kind: kind.unwrap_or(match options.is_empty() {
                true => Kind::Text,
                false => Kind::Choice,
            }),
            nth: row.get("nth")?,
            label: row.get("label")?,
            options,
        },
        answer: row.get("answer")?,
    })
}
