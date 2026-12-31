//! The plan that Casey shows before it spends, and how each step of it stands (R13.5).

use findsyoujobs_store::chats::{CardState, Message};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::chats::StepState;
use super::reply::Step;
use super::tools::tool;
use crate::dispatch::{ActionSpec, Cost, Reversibility};
use crate::error::{CoreError, ErrorCode};
use crate::llm::Kind;

/// What Casey does in 1 turn, in order.
#[derive(Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Plan {
    pub steps: Vec<PlanStep>,
}

#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct PlanStep {
    pub text: String,
    pub tool: String,
    /// The work it gives to a model, which says what it likely costs, or null when no model works on it.
    pub work: Option<Kind>,
    /// Whether it sends something that nobody can take back.
    pub sends: bool,
    pub state: StepState,
    /// What it cost in US dollars, once it ended, or null when the app does not know.
    pub usd: Option<f64>,
}

impl PlanStep {
    fn of(text: &str, action: &ActionSpec, state: StepState) -> Self {
        Self {
            text: text.to_owned(),
            tool: action.name.to_owned(),
            work: action.cost.work(),
            sends: action.reversibility == Reversibility::Irreversible,
            state,
            usd: None,
        }
    }
}

/// The steps that Casey is about to take. The error says which one names no tool of Casey's.
pub(super) fn ahead(steps: &[Step]) -> Result<Vec<PlanStep>, String> {
    let step = |step: &Step| match tool(&step.tool) {
        Some(action) => Ok(PlanStep::of(&step.step, action, StepState::Todo)),
        None => Err(format!("the plan names {:?}, which is no tool", step.tool)),
    };
    steps.iter().map(step).collect()
}

impl Plan {
    /// The plan that a message shows, or an empty one.
    pub(super) fn of(message: &Message) -> Result<Self, CoreError> {
        let Some((card, _)) = &message.card else {
            return Ok(Self::default());
        };
        Self::deserialize(card).map_err(|error| {
            let detail = format!("the stored plan of a turn is broken: {error}");
            CoreError::new(ErrorCode::StoreFailed, detail)
        })
    }

    /// The plan as the model reads it.
    pub(super) fn told(&self) -> String {
        let steps = self.steps.iter().map(|step| {
            let state = json!(step.state);
            let state = state.as_str().unwrap_or_default();
            format!("\n- {} ({}): {state}", step.text, step.tool)
        });
        let steps: String = steps.collect();
        format!("[Your plan, as the user sees it now]{steps}")
    }

    /// Puts the steps of a new plan in place of those that have not started.
    pub(super) fn take(&mut self, ahead: Vec<PlanStep>) {
        if !ahead.is_empty() {
            self.steps.retain(|step| step.state != StepState::Todo);
            self.steps.extend(ahead);
        }
    }

    /// Starts the step that a call does. A call that spends and is in no plan becomes a step here.
    pub(super) fn start(&mut self, say: &str, name: &str) {
        let is_next = |step: &PlanStep| step.state == StepState::Todo && step.tool == name;
        if let Some(step) = self.steps.iter_mut().find(|step| is_next(step)) {
            step.state = StepState::Running;
        } else if let Some(action) = tool(name).filter(|action| action.cost != Cost::Free) {
            let started = |step: &PlanStep| step.state != StepState::Todo;
            let at = self.steps.iter().filter(|step| started(step)).count();
            let step = PlanStep::of(say, action, StepState::Running);
            self.steps.insert(at, step);
        }
    }

    /// Ends the step that runs.
    pub(super) fn end(&mut self, state: StepState, usd: Option<f64>) {
        let mut steps = self.steps.iter_mut();
        if let Some(step) = steps.find(|step| step.state == StepState::Running) {
            (step.state, step.usd) = (state, usd);
        }
    }

    /// Brings the steps whose work waited to how that work stands now. Their cost counts no call made
    /// since, so it goes.
    pub(super) fn settle(&mut self, state: StepState) {
        let waited = |step: &&mut PlanStep| step.state == StepState::Waiting;
        for step in self.steps.iter_mut().filter(waited) {
            (step.state, step.usd) = (state, None);
        }
    }

    /// The card of the plan, or none when the turn has no plan.
    pub(super) fn card(&self) -> Option<(Value, CardState)> {
        let is_done = self.steps.iter().all(|step| step.state == StepState::Done);
        let state = if is_done {
            CardState::Done
        } else {
            CardState::Open
        };
        (!self.steps.is_empty()).then(|| (json!(self), state))
    }
}
