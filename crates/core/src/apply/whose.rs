//! Whom the headings of a form name. The candidate's own facts answer nothing under a heading until a model has
//! said that it names nobody else (R11.47 in `coding-agent/specs/11-applier.md`).

use serde_json::{Value, json};

use super::ask::{Answer, replied};
use super::contact::Heading;
use crate::error::CoreError;
use crate::runner::kinds::OpCtx;

const PROMPT: &str = include_str!("whose.md");
const NAMES_ANOTHER: [&str; 2] = ["another person", "a person or a job"];
const NAMES_NOBODY_ELSE: [&str; 3] = ["the employer's words", "the title of a job", "no person"];

/// Whether each of `headings` names another person, or can. One that the model says nothing of can.
pub(super) async fn name_another(
    run: &OpCtx,
    headings: &[Heading],
) -> Result<Vec<bool>, CoreError> {
    let asked = headings.iter().enumerate().map(|(at, heading)| {
        let mut asked = json!({ "id": at + 1 });
        for (name, text) in [("section", &heading.section), ("part_of", &heading.within)] {
            if !text.is_empty() {
                asked[name] = json!(text);
            }
        }
        asked
    });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r11_47_a_model_has_to_say_whether_a_heading_names_another_person() {
        for (answer, names) in [
            (json!("another person"), Ok(true)),
            (json!("a person or a job"), Ok(true)),
            (json!("the employer's words"), Ok(false)),
            (json!("the title of a job"), Ok(false)),
            (json!("no person"), Ok(false)),
        ] {
            assert_eq!(names_another(&answer), names, "{answer}");
        }
        for other in [
            Value::Null,
            json!(""),
            json!("No person."),
            json!("Asha"),
            json!(true),
        ] {
            assert!(names_another(&other).is_err(), "{other}");
        }
    }

    #[test]
    fn r11_47_the_prompt_holds_each_answer_that_the_app_takes() {
        for answer in NAMES_ANOTHER.iter().chain(&NAMES_NOBODY_ELSE) {
            assert!(PROMPT.contains(&format!("- \"{answer}\": ")), "{answer}");
        }
    }
}
