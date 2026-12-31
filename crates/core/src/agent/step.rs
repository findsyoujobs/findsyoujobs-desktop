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
        let (state, code) = stands(work)?;
        let ended: String = work
            .iter()
            .map(|work| {
                let how = [&work.code, &work.detail].into_iter().flatten();
                let how: String = how.map(|how| format!(", {how}")).collect();
                format!("{} {} {}{how}\n", work.count, work.kind, work.state)
            })
            .collect();
        let before = match work.is_empty() {
            true => String::new(),
            false => {
                format!("What it queued has ended since:\n{ended}It returned before that:\n")
            }
        };
        let most = MOST_LETTERS.saturating_sub(before.chars().count());
        let text = before + &fitted(returned, most);
        Ok(Self {
            state,
            code,
            told: format!("returned]\n{}", cut(&text, MOST_LETTERS)),
        })
    }
}

/// How a step stands whose tool returned, by the work it queued.
pub(super) fn stands(work: &[Work]) -> Result<(StepState, Option<ErrorCode>), CoreError> {
    let is_going =
        |work: &Work| matches!(work.state, State::Queued | State::Running | State::Waiting);
    let is_stopped = |work: &Work| work.state == State::Cancelled;
    let broke =
        |work: &&Work| work.state != State::Succeeded && !is_going(work) && !is_stopped(work);
    if let Some(work) = work.iter().find(broke) {
        let code = work.code.as_deref();
        let code = code.map(|code| known("error_code", code)).transpose()?;
        return Ok((StepState::Failed, code));
    }
    let state = if work.iter().any(is_going) {
        StepState::Waiting
    } else if work.iter().any(is_stopped) {
        StepState::Stopped
    } else {
        StepState::Done
    };
    Ok((state, None))
}

/// A result in at most `most` characters if it can be: its long lists and texts end early, and its short fields stay.
fn fitted(result: &Value, most: usize) -> String {
    let mut text = result.to_string();
    let mut room = most;
    while text.chars().count() > most && room > 0 {
        text = shortened(result, room).to_string();
        room /= 2;
    }
    text
}

/// A value whose lists and texts each have at most `room` characters.
fn shortened(value: &Value, room: usize) -> Value {
    match value {
        Value::Object(fields) => {
            let fields = fields.iter();
            let short = fields.map(|(name, value)| (name.clone(), shortened(value, room)));
            Value::Object(short.collect())
        }
        Value::Array(items) => {
            let mut taken = 0;
            let fits = |item: &&Value| {
                taken += item.to_string().chars().count();
                taken <= room
            };
            let mut kept: Vec<_> = items.iter().take_while(fits).cloned().collect();
            let left = items.len() - kept.len();
            if left > 0 {
                kept.push(format!("{left} more are left out").into());
            }
            Value::Array(kept)
        }
        Value::String(text) => cut(text, room).into(),
        other => other.clone(),
    }
}

fn cut(text: &str, most: usize) -> String {
    const LEFT_OUT: &str = "... (the rest is left out)";
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let kept = text.chars().take(most.saturating_sub(LEFT_OUT.len()));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn work(state: State) -> Work {
        Work {
            kind: "score".to_owned(),
            state,
            count: 1,
            code: (state == State::Failed).then(|| "auth_failed".to_owned()),
            detail: None,
            usd: None,
        }
    }

    #[test]
    fn a_step_stands_as_the_work_that_it_queued() -> Result<(), CoreError> {
        use State::{Cancelled, Failed, Running, Succeeded};
        let cases: [(&[State], StepState); 7] = [
            (&[], StepState::Done),
            (&[Succeeded], StepState::Done),
            (&[Cancelled], StepState::Stopped),
            (&[Succeeded, Cancelled], StepState::Stopped),
            (&[Cancelled, Running], StepState::Waiting),
            (&[Cancelled, Running, Failed], StepState::Failed),
            (&[State::Interrupted], StepState::Failed),
        ];
        for (states, stood) in cases {
            let work: Vec<Work> = states.iter().copied().map(work).collect();
            let (state, code) = stands(&work)?;
            assert_eq!(state, stood, "{states:?}");
            let why = states.contains(&Failed).then_some(ErrorCode::AuthFailed);
            assert_eq!(code, why, "{states:?}");
        }
        Ok(())
    }
}
