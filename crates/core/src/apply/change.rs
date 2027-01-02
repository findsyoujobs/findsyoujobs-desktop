//! What the candidate tells the app to put in a field while a run fills the form
//! (`coding-agent/specs/11-applier.md`, R11.48).

use findsyoujobs_cdp::page::Driver;
use findsyoujobs_store::apply::{self, ChangeState, Run};
use findsyoujobs_store::{Connection, StoreError};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast::error::RecvError;

use crate::clock::Deadline;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

const LONGEST_ANSWER: usize = 2_000;

/// The input of `apply.change`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ChangeField {
    /// The application whose form the app fills now.
    pub id: String,
    /// The label of the field, as `apply.steps` has it.
    pub label: String,
    /// The section of the field, as `apply.steps` has it. Only 2 fields with the same label need it.
    #[serde(default)]
    pub section: Option<String>,
    /// What goes in. For a list, the words of the option. For a box, Yes or No.
    pub answer: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ChangedField {
    pub stands: ChangeStands,
}

/// What became of a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ChangeStands {
    /// The form holds the new answer.
    InForm,
    /// The field takes no such answer, so it keeps the one it had.
    NotOffered,
    /// The app puts it in before it presses Submit. It is busy with another answer, or the candidate has the page.
    Waits,
    /// Somebody pressed Submit before, so the form is on its way without it.
    OnItsWay,
    /// The app fills another page of the form now.
    PageIsDone,
    NoSuchField,
    /// More than 1 field of the page has this label.
    SeveralFields,
    /// No run fills the form now.
    NoRun,
}

enum Asked {
    /// The run and the section of the field.
    Takes(String, String),
    No(ChangeStands),
}

fn ask(db: &Connection, input: &ChangeField, now: i64) -> Result<Asked, StoreError> {
    let Some(run) = newest(db, &input.id)?.filter(|run| run.ended_at.is_none()) else {
        return Ok(Asked::No(ChangeStands::NoRun));
    };
    let answers = apply::answers(db, &run.id)?;
    let last = answers.iter().map(|one| one.page).max();
    let is_it = |section: &String, label: &String| {
        *label == input.label && input.section.as_ref().is_none_or(|own| own == section)
    };
    let named: Vec<_> = answers
        .iter()
        .filter(|one| is_it(&one.section, &one.label))
        .collect();
    let on_page: Vec<_> = named.iter().filter(|one| Some(one.page) == last).collect();
    let field = match on_page.as_slice() {
        [field] => field,
        [] if named.is_empty() => return Ok(Asked::No(ChangeStands::NoSuchField)),
        [] => return Ok(Asked::No(ChangeStands::PageIsDone)),
        _ => return Ok(Asked::No(ChangeStands::SeveralFields)),
    };
    let to = (field.section.as_str(), field.label.as_str());
    Ok(
        match apply::change(db, &run.id, to, input.answer.trim(), now)? {
            true => Asked::Takes(run.id, field.section.clone()),
            false => Asked::No(ChangeStands::OnItsWay),
        },
    )
}

fn newest(db: &Connection, application_id: &str) -> Result<Option<Run>, StoreError> {
    Ok(apply::of_application(db, application_id)?
        .into_iter()
        .next())
}

/// Puts another answer in a field of the form that the app fills now. The app presses Submit only once the
/// form has it. It waits for that, unless the candidate has the page.
pub async fn change(ctx: Ctx, input: ChangeField) -> Result<ChangedField, CoreError> {
    let answer = input.answer.trim();
    if answer.is_empty() || answer.chars().count() > LONGEST_ANSWER {
        let detail = format!("an answer has 1 to {LONGEST_ANSWER} characters");
        return Err(CoreError::new(ErrorCode::InvalidInput, detail));
    }
    let (id, label, now) = (input.id.clone(), input.label.clone(), ctx.clock.now());
    let mut events = ctx.events.subscribe();
    let asked = ctx.store.write(move |db| ask(db, &input, now)).await?;
    let (run_id, section) = match asked {
        Asked::Takes(run_id, section) => (run_id, section),
        Asked::No(stands) => return Ok(ChangedField { stands }),
    };
    ctx.live.goes_up_to_the_pause_again(&id).await?;
    let stands = async {
        loop {
            let (run_id, section, label) = (run_id.clone(), section.clone(), label.clone());
            let read = move |db: &_| {
                let run = apply::get(db, &run_id)?;
                Ok((run, apply::change_state(db, &run_id, (&section, &label))?))
            };
            let (run, state) = ctx.store.read(read).await?;
            let is_over = run.as_ref().is_none_or(|run| run.ended_at.is_some());
            let is_out = run.is_some_and(|run| run.submitted_at.is_some());
            match state {
                Some(ChangeState::InForm) => return Ok(ChangeStands::InForm),
                Some(ChangeState::NotOffered) => return Ok(ChangeStands::NotOffered),
                _ if is_out => return Ok(ChangeStands::OnItsWay),
                _ if is_over || ctx.live.driver(&id) == Some(Driver::Candidate) => {
                    return Ok(ChangeStands::Waits);
                }
                _ => {}
            }
            if matches!(events.recv().await, Err(RecvError::Closed)) {
                return Ok(ChangeStands::Waits);
            }
        }
    };
    let stands = ctx.clock.within(Deadline::CHANGE_GOES_IN, stands).await;
    let stands = stands.unwrap_or(Ok::<_, CoreError>(ChangeStands::Waits))?;
    Ok(ChangedField { stands })
}
