//! Whom the headings of a form name. The candidate's own facts answer nothing under a heading until a model has
//! said that it names nobody else (R11.47 in `coding-agent/specs/11-applier.md`).

use serde_json::{Value, json};

use super::ask::{Answer, replied};
use crate::error::CoreError;
use crate::runner::kinds::OpCtx;

#[cfg(test)]
mod answers_test;

const PROMPT: &str = include_str!("whose.md");
const NAMES_ANOTHER: [&str; 2] = ["another person", "a person or a job"];
const NAMES_NOBODY_ELSE: [&str; 3] = ["the employer's words", "the title of a job", "no person"];

/// Whether each of `headings` names another person, or can. One that the model says nothing of can.
pub(super) async fn name_another(run: &OpCtx, headings: &[String]) -> Result<Vec<bool>, CoreError> {
    let asked = headings.iter().enumerate();
    let asked = asked.map(|(at, heading)| json!({ "id": at + 1, "heading": heading }));
    let text = format!("=== HEADINGS ===\n{}", Value::from_iter(asked));
    let said = |_, answer: &Answer| names_another(&answer.answer).map(Some);
    let named = replied(run, PROMPT, text, headings.len(), false, said).await?;
    let named = (0..headings.len()).map(|at| named.get(&at).copied().unwrap_or(true));
    Ok(named.collect())
}

fn names_another(answer: &Value) -> Result<bool, String> {
    let said = answer.as_str().unwrap_or_default();
    match (
        NAMES_ANOTHER.contains(&said),
        NAMES_NOBODY_ELSE.contains(&said),
    ) {
        (false, false) => Err("it takes 1 of the 5 answers, word for word".to_owned()),
        (is_another, _) => Ok(is_another),
    }
}
