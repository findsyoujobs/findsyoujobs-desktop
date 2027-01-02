//! What a run of a form did, does now and does next, as 1 list (`coding-agent/specs/ui.md`,
//! section 4.6).

use findsyoujobs_store::apply::{
    self, Answer, AnswerState, PauseReason, Run, Source, Status, Step as Did,
};
use findsyoujobs_store::apply::{StepKind as DidKind, fields, of_application};
use findsyoujobs_store::documents::last_run;
use findsyoujobs_store::ops::State;
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::Serialize;

use super::{KIND, refusal, unsent};
use crate::applications::ApplicationInput;
use crate::dispatch::Ctx;
use crate::documents::is_going;
use crate::error::{CoreError, ErrorCode};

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
    /// Whether the app or the candidate pressed something that may have sent the form.
    pub may_be_out: bool,
    /// Why the app stops before it presses Submit, or null when it goes on.
    pub pause: Option<PauseReason>,
    /// What it did, then what it does now, then what it does next. A step is done only once the code
    /// that did it said so, and a planned one is there only because the code will do it. The step that an
    /// ended try was at says how it was left.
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
    /// A press of the candidate, the last "Continue" or a mailed code sent the form.
    Sent,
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
    /// A stop, a quit or a crash ended the run there.
    Stopped,
    /// The run ended there, because it could not go on.
    Failed,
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

impl From<&Answer> for StepField {
    fn from(answer: &Answer) -> Self {
        Self {
            section: answer.section.clone(),
            label: answer.label.clone(),
            answer: answer.answer.clone(),
            source: (!answer.is_undecided()).then_some(answer.source),
            state: answer.state.into(),
            filled_at: answer.filled_at,
        }
    }
}

fn came_up_to_submit(run: &Run) -> bool {
    let ends = [ErrorCode::NoSending, ErrorCode::StoppedBeforeSubmit];
    ends.iter().any(|end| run.code == Some(end.to_string()))
}

/// How a run leaves the step that it was at, or `Now` while it goes on.
fn left(run: &Run) -> RunStepState {
    match run.status {
        Status::Filling | Status::Submitting => RunStepState::Now,
        Status::Submitted | Status::AlreadyApplied => RunStepState::Done,
        _ if came_up_to_submit(run) => RunStepState::Done,
        Status::Cancelled | Status::Interrupted => RunStepState::Stopped,
        Status::WaitingForUser | Status::Unconfirmed => RunStepState::Waiting,
        Status::Failed | Status::Blocked | Status::NotSubmitted => RunStepState::Failed,
    }
}

/// A run that has not opened its form.
fn opening(at: Option<i64>, state: RunStepState, sends: bool) -> Vec<RunStep> {
    let mut steps = vec![RunStep {
        at,
        ..RunStep::of(StepKind::Opening, state)
    }];
    if state == RunStepState::Now {
        steps.extend(rest(Then::NextPage, sends));
    }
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

/// The steps of `run`. `live` is what it says of the page that it fills, or `None` once it let that page
/// go. With `stops`, a run presses no Submit.
fn list(
    run: &Run,
    did: &[Did],
    answers: &[Answer],
    live: Option<Ahead>,
    stops: bool,
) -> Vec<RunStep> {
    let (left, sends) = (left(run), run.sends && !stops);
    let is_live = left == RunStepState::Now;
    let is_theirs = run.status == Status::Filling && run.submitted_at.is_some();
    let live = live.filter(|_| is_live);
    let Some(last) = did.last().map(|step| step.kind) else {
        return opening(Some(run.started_at), left, sends);
    };
    let newest = |kind| did.iter().rposition(|step| step.kind == kind);
    let (page, pressed) = (newest(DidKind::Page), newest(DidKind::Pressed));
    let goes_on = [DidKind::Refused, DidKind::CodeAsked, DidKind::CodeTyped];
    let pressed = pressed.filter(|&at| {
        let after = &did[at..];
        !after.iter().any(|step| goes_on.contains(&step.kind))
    });
    let has_next = live.as_ref().map(|ahead| ahead.then) == Some(Then::NextPage);
    let is_turning = has_next && run.status == Status::Submitting && last == DidKind::Page;
    let may_be_out = pressed.is_some() || !is_turning && run.submitted_at.is_some();
    let may_have_sent = newest(DidKind::HandedBack).max(newest(DidKind::CodeTyped));
    let own = pressed.or(run.submitted_at.and(may_have_sent).max(page));
    let waits = [DidKind::Taken, DidKind::Puzzle, DidKind::CodeAsked].contains(&last);
    let has_page = pressed.is_none() && last != DidKind::CodeAsked;
    let is_at = |at: usize| match waits {
        true => at == did.len() - 1 || has_page && Some(at) == page,
        false => Some(at) == own,
    };
    let steps = did.iter().enumerate().map(|(at, step)| RunStep {
        kind: step.kind.into(),
        state: match is_at(at) {
            false => RunStepState::Done,
            true if is_live && (waits || is_theirs) => RunStepState::Waiting,
            true => left,
        },
        at: Some(step.at),
        page: step.page,
        fields: match &live {
            Some(ahead) if Some(ahead.page) == step.page => ahead.fields.clone(),
            _ => {
                let own = answers.iter().filter(|one| Some(one.page) == step.page);
                own.map(StepField::from).collect()
            }
        },
    });
    let mut steps: Vec<_> = steps.collect();
    if page.is_none() && !waits && left != RunStepState::Done {
        steps.push(RunStep {
            at: did.last().map(|step| step.at),
            page: Some(1),
            ..RunStep::of(StepKind::Page, left)
        });
    }
    let has_it = matches!(run.status, Status::Submitted | Status::AlreadyApplied);
    if has_it && pressed.is_none() && run.submitted_at.is_some() {
        steps.push(RunStep {
            at: run.submitted_at,
            ..RunStep::of(StepKind::Sent, RunStepState::Done)
        });
    }
    let has_let_go = live.is_none() && page.is_some();
    if is_live && !may_be_out && !has_let_go {
        steps.extend(rest(live.map_or(Then::Unknown, |ahead| ahead.then), sends));
    }
    steps
}

/// What the newest run of a form did, does now and does next.
pub async fn steps(ctx: Ctx, input: ApplicationInput) -> Result<RunSteps, CoreError> {
    let live = ctx.live.ahead(&input.id);
    let id = input.id.clone();
    let read = move |db: &_| {
        if matches!(refusal(db, &id)?, Some((ErrorCode::UnknownApplication, _))) {
            return Ok(None);
        }
        let (stops, pause) = (unsent::refused(db)?.is_some(), apply::pause_of(db, &id)?);
        let going = last_run(db, &id, KIND)?.filter(is_going);
        let run = of_application(db, &id)?.into_iter().next();
        let begun = run.filter(|run| {
            let going = going.as_ref();
            going.is_none_or(|going| going.operation_id == run.operation_id)
        });
        let Some(run) = begun else {
            let runs = going.filter(|going| going.state == State::Running);
            let steps = runs.map(|going| {
                let sends = going.input["sends"] == true && !stops;
                opening(None, RunStepState::Now, sends)
            });
            return Ok(Some(RunSteps {
                ended_at: None,
                may_be_out: false,
                pause,
                steps: steps.unwrap_or_default(),
            }));
        };
        let (did, fields) = (apply::steps(db, &run.id)?, fields(db, &run.id)?);
        Ok(Some(RunSteps {
            ended_at: run.ended_at,
            may_be_out: run.submitted_at.is_some(),
            pause,
            steps: list(&run, &did, &fields, live, stops),
        }))
    };
    let unknown = || CoreError::new(ErrorCode::UnknownApplication, input.id);
    ctx.store.read(read).await?.ok_or_else(unknown)
}

#[cfg(test)]
mod list_test;
