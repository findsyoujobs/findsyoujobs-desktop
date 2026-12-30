//! 1 step of a turn: the tool that Casey called, and what came of it.

use findsyoujobs_store::ops::{self, State, Work};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::broadcast::error::RecvError;

use super::chats::StepState;
use super::reply::Call;
use crate::error::{CoreError, ErrorCode};
use crate::event::Event;
use crate::runner::kinds::OpCtx;
use crate::settings::known;

/// The most characters of a tool's result that the chat keeps and the model reads.
const MOST_LETTERS: usize = 6_000;

/// The body of a `tool` message.
#[derive(Serialize, Deserialize)]
pub(super) struct Ran {
    /// What Casey said it does.
    pub say: String,
    pub call: Call,
    /// None while the tool runs, and for good when the turn stopped before the tool ended.
    pub outcome: Option<Outcome>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Outcome {
    pub state: StepState,
    /// Why it failed.
    pub code: Option<ErrorCode>,
    /// What the model reads of it.
    pub told: String,
}

impl Ran {
    pub fn read(body: &str) -> Result<Self, CoreError> {
        serde_json::from_str(body).map_err(|error| {
            let detail = format!("the stored step of a turn is broken: {error}");
            CoreError::new(ErrorCode::StoreFailed, detail)
        })
    }

    pub fn body(&self) -> Result<String, CoreError> {
        serde_json::to_string(self)
            .map_err(|error| CoreError::new(ErrorCode::InvalidOutput, error.to_string()))
    }
}

impl Outcome {
    /// How a call ended: what the action returned, and how the work it queued ended.
    pub fn of(returned: &Result<Value, CoreError>, work: &[Work]) -> Result<Self, CoreError> {
        let returned = match returned {
            Ok(returned) => returned,
            Err(error) => {
                return Ok(Self {
                    state: StepState::Failed,
                    code: Some(error.code()),
                    told: format!("failed] {}: {}", error.code(), error.detail()),
                });
            }
        };
        let broke = |work: &&Work| !matches!(work.state, State::Succeeded | State::Waiting);
        let (state, code) = match work.iter().find(broke) {
            Some(work) => (StepState::Failed, work.code.as_deref()),
            None if work.iter().any(|work| work.state == State::Waiting) => {
                (StepState::Waiting, None)
            }
            None => (StepState::Done, None),
        };
        let ended: String = work
            .iter()
            .map(|work| {
                let how = [&work.code, &work.detail].into_iter().flatten();
                let how: String = how.map(|how| format!(", {how}")).collect();
                format!("{} {} {}{how}\n", work.count, work.kind, work.state)
            })
            .collect();
        let text = match work.is_empty() {
            true => returned.to_string(),
            false => format!(
                "What it queued has ended since:\n{ended}It returned before that:\n{returned}"
            ),
        };
        Ok(Self {
            state,
            code: code.map(|code| known("error_code", code)).transpose()?,
            told: format!("returned]\n{}", cut(text)),
        })
    }
}

fn cut(text: String) -> String {
    const LEFT_OUT: &str = "... (the rest is left out)";
    if text.chars().count() <= MOST_LETTERS {
        return text;
    }
    let kept = text.chars().take(MOST_LETTERS - LEFT_OUT.len());
    kept.collect::<String>() + LEFT_OUT
}

/// Waits until nothing that this turn queued after `mark` is queued or runs, and returns how it ended.
/// Work that waits for a hold can wait for days, so the turn goes on without it.
pub(super) async fn settled(run: &OpCtx, mark: i64) -> Result<Vec<Work>, CoreError> {
    loop {
        let mut events = run.core.events.subscribe();
        let turn = run.id.clone();
        let work = run
            .core
            .store
            .read(move |db| ops::work_of(db, &turn, mark))
            .await?;
        if !work
            .iter()
            .any(|work| matches!(work.state, State::Queued | State::Running))
        {
            return Ok(work);
        }
        loop {
            match events.recv().await {
                Ok(Event::OperationChanged {
                    state: State::Queued | State::Running,
                    ..
                }) => {}
                Ok(Event::OperationChanged { .. }) | Err(RecvError::Lagged(_)) => break,
                Ok(_) => {}
                Err(RecvError::Closed) => {
                    return Err(CoreError::new(ErrorCode::Cancelled, "the app closes"));
                }
            }
        }
    }
}
