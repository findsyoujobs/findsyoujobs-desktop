//! What a run of a form did, does now and does next, as 1 list (`coding-agent/specs/ui.md`,
//! section 4.6).

use findsyoujobs_store::apply::{self, Answer, AnswerState, Run, Source, Step as Did};
use findsyoujobs_store::apply::{StepKind as DidKind, answers, of_application};
use findsyoujobs_store::documents::last_run;
use findsyoujobs_store::ops::State;
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::Serialize;

use super::{KIND, unsent};
use crate::applications::ApplicationInput;
use crate::dispatch::Ctx;
use crate::documents::is_going;
use crate::error::CoreError;

/// The steps of the newest try to fill and send the form of 1 application. A time is in milliseconds
/// since 1970, UTC.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct RunSteps {
    /// When the try ended, or null while it goes on.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub ended_at: Option<i64>,
    /// What it did, then what it does now, then what it does next. A step is done only once the code
    /// that did it said so, and a planned one is there only because the code will do it.
    pub steps: Vec<RunStep>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct RunStep {
    pub kind: StepKind,
    pub state: RunStepState,
    /// When it began, or null for a planned one.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub at: Option<i64>,
    /// The number of the form's page, for `page` alone.
    pub page: Option<u32>,
    /// What goes in each field of that page, in the order that the app fills them.
    pub fields: Vec<StepField>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    /// The app goes from the posting to its form.
    Opening,
    /// The form is on the screen.
    Opened,
    /// The app fills 1 page of the form.
    Page,
    /// The candidate took the page.
    Taken,
    HandedBack,
    /// The page showed a CAPTCHA.
    Puzzle,
    /// The app pressed Submit. This was the point of no return.
    Pressed,
    /// The form stayed open after the press.
    Refused,
    /// The page wants the code that its site mailed.
    CodeAsked,
    CodeTyped,
    /// A page whose fields the app does not know yet.
    NextPage,
    /// The app has not read yet whether another page comes before Submit.
    NextPageOrSubmit,
    /// The same, in a run that sends nothing.
    NextPageOrStop,
    /// The app will press Submit.
    Submit,
    /// The run will end where Submit is, and sends nothing.
    StopBeforeSubmit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RunStepState {
    Done,
    Now,
    /// It waits for the candidate or for a mail.
    Waiting,
    Planned,
}

/// 1 field of a page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct StepField {
    pub section: String,
    pub label: String,
    /// What goes in, or empty while the app has not decided.
    pub answer: String,
    /// Where the answer comes from, or null while the app has not decided.
    pub source: Option<Source>,
    pub state: FieldState,
    /// When the page held the answer.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = 0, max = 9_007_199_254_740_991_i64))
    )]
    pub filled_at: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum FieldState {
    Planned,
    /// A model writes the answer now.
    Writing,
    /// The answer goes in now.
    Typing,
    /// The page holds it, as the app read back.
    Filled,
    /// The app left it empty.
    Empty,
    Failed,
}

impl From<AnswerState> for FieldState {
    fn from(state: AnswerState) -> Self {
        match state {
            AnswerState::Planned => Self::Planned,
            AnswerState::Filled => Self::Filled,
            AnswerState::Empty => Self::Empty,
            AnswerState::Failed => Self::Failed,
        }
    }
}

/// Where the button under a page leads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Then {
    /// The app has not read it yet.
    #[default]
    Unknown,
    NextPage,
    Submit,
}

/// What a run does on the page that it fills, as the run itself says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ahead {
    pub page: u32,
    pub fields: Vec<StepField>,
    pub then: Then,
}

impl RunStep {
    fn of(kind: StepKind, state: RunStepState) -> Self {
        Self {
            kind,
            state,
            at: None,
            page: None,
            fields: Vec::new(),
        }
    }
}

impl From<DidKind> for StepKind {
    fn from(kind: DidKind) -> Self {
        match kind {
            DidKind::Opened => Self::Opened,
            DidKind::Page => Self::Page,
            DidKind::Taken => Self::Taken,
            DidKind::HandedBack => Self::HandedBack,
            DidKind::Puzzle => Self::Puzzle,
            DidKind::Pressed => Self::Pressed,
            DidKind::Refused => Self::Refused,
            DidKind::CodeAsked => Self::CodeAsked,
            DidKind::CodeTyped => Self::CodeTyped,
        }
    }
}

fn recorded(answers: &[Answer], page: Option<u32>) -> Vec<StepField> {
    let own = answers.iter().filter(|one| Some(one.page) == page);
    let fields = own.map(|one| StepField {
        section: one.section.clone(),
        label: one.label.clone(),
        answer: one.answer.clone(),
        source: Some(one.source),
        state: one.state.into(),
        filled_at: one.filled_at,
    });
    fields.collect()
}

/// A run that has not opened its form yet.
fn opening(at: Option<i64>, sends: bool) -> Vec<RunStep> {
    let begun = RunStep {
        at,
        ..RunStep::of(StepKind::Opening, RunStepState::Now)
    };
    let mut steps = vec![begun];
    steps.extend(rest(Then::NextPage, sends));
    steps
}

/// What comes after the page that the app fills.
fn rest(then: Then, sends: bool) -> Vec<RunStep> {
    let last = match sends {
        true => StepKind::Submit,
        false => StepKind::StopBeforeSubmit,
    };
    let kinds = match (then, sends) {
        (Then::Unknown, true) => vec![StepKind::NextPageOrSubmit],
        (Then::Unknown, false) => vec![StepKind::NextPageOrStop],
        (Then::NextPage, _) => vec![StepKind::NextPage, last],
        (Then::Submit, _) => vec![last],
    };
    let planned = kinds.into_iter();
    planned
        .map(|kind| RunStep::of(kind, RunStepState::Planned))
        .collect()
}

/// The steps of `run`. `live` is what it says of the page that it fills, and whether the candidate has
/// that page. With `stops`, a run presses no Submit.
fn list(
    run: &Run,
    did: Vec<Did>,
    answers: Vec<Answer>,
    live: Option<(Ahead, bool)>,
    stops: bool,
) -> Vec<RunStep> {
    let is_live = run.ended_at.is_none();
    let sends = run.sends && !stops;
    if did.is_empty() {
        return match is_live {
            true => opening(Some(run.started_at), sends),
            false => Vec::new(),
        };
    }
    let kinds: Vec<_> = did.iter().map(|step| step.kind).collect();
    let after_press = |kind: &DidKind| {
        let goes_on = [DidKind::Refused, DidKind::CodeAsked, DidKind::CodeTyped];
        goes_on.contains(kind)
    };
    let pressed = kinds.iter().rposition(|kind| *kind == DidKind::Pressed);
    let may_be_out = pressed.is_some_and(|at| !kinds[at..].iter().any(after_press));
    let last = kinds.len() - 1;
    let page_now = kinds.iter().rposition(|kind| *kind == DidKind::Page);
    let waits = |kind| matches!(kind, DidKind::Taken | DidKind::Puzzle | DidKind::CodeAsked);
    let live = live.filter(|_| is_live);
    let mut steps = Vec::new();
    for (at, step) in did.into_iter().enumerate() {
        let is_page = Some(at) == page_now;
        let state = match kinds[last] {
            _ if !is_live => RunStepState::Done,
            DidKind::Taken | DidKind::Puzzle if is_page && !may_be_out => RunStepState::Waiting,
            DidKind::CodeAsked if is_page => RunStepState::Done,
            _ if is_page && !may_be_out => RunStepState::Now,
            kind if at == last && waits(kind) => RunStepState::Waiting,
            DidKind::Pressed if at == last => RunStepState::Now,
            _ => RunStepState::Done,
        };
        let own = live
            .as_ref()
            .filter(|(ahead, _)| Some(ahead.page) == step.page);
        let fields = match own {
            Some((ahead, is_taken)) => on_screen(ahead, *is_taken),
            None => recorded(&answers, step.page),
        };
        steps.push(RunStep {
            kind: step.kind.into(),
            state,
            at: Some(step.at),
            page: step.page,
            fields,
        });
    }
    if is_live && !may_be_out {
        let then = live.map_or(Then::Unknown, |(ahead, _)| ahead.then);
        steps.extend(rest(then, sends));
    }
    steps
}

/// The fields of the page on the screen. While the candidate has it, the app puts nothing in.
fn on_screen(ahead: &Ahead, is_taken: bool) -> Vec<StepField> {
    let mut fields = ahead.fields.clone();
    for field in &mut fields {
        if is_taken && matches!(field.state, FieldState::Writing | FieldState::Typing) {
            field.state = FieldState::Planned;
        }
    }
    fields
}

/// What the newest run of a form did, does now and does next.
pub async fn steps(ctx: Ctx, input: ApplicationInput) -> Result<RunSteps, CoreError> {
    let live = ctx.live.ahead(&input.id);
    let id = input.id;
    let read = move |db: &_| {
        let stops = unsent::refused(db)?.is_some();
        let going = last_run(db, &id, KIND)?.filter(is_going);
        let run = of_application(db, &id)?.into_iter().next();
        let begun = run.filter(|run| {
            let going = going.as_ref();
            going.is_none_or(|going| going.operation_id == run.operation_id)
        });
        let Some(run) = begun else {
            let runs = going.filter(|going| going.state == State::Running);
            let steps = runs.map(|going| opening(None, going.input["sends"] == true && !stops));
            return Ok((None, steps.unwrap_or_default()));
        };
        let (did, answers) = (apply::steps(db, &run.id)?, answers(db, &run.id)?);
        let steps = list(&run, did, answers, live, stops);
        Ok((run.ended_at, steps))
    };
    let (ended_at, steps) = ctx.store.read(read).await?;
    Ok(RunSteps { ended_at, steps })
}

#[cfg(test)]
mod list_test;
