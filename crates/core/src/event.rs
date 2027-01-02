use findsyoujobs_store::ops::State;
use serde::Serialize;
use tokio::sync::broadcast::{Receiver, error::RecvError};

use crate::error::{CoreError, ErrorCode};
use crate::runner::OperationId;

/// The Tauri event that carries every core event to the window.
pub const CORE_EVENT: &str = "core-event";

/// A message from the core to the UI, tagged by `type`.
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type")]
pub enum Event {
    /// An operation is in a new state, or its run reports how far it is, from 0 to 1.
    #[serde(rename = "operation.changed")]
    OperationChanged {
        id: OperationId,
        kind: String,
        state: State,
        progress: Option<f32>,
        progress_note: Option<String>,
        error_code: Option<ErrorCode>,
    },
    /// The app looked for Google Chrome by itself, and `browser.status` has a new answer.
    #[serde(rename = "browser.status_changed")]
    BrowserStatusChanged,
    /// The row of an application stands in another place: its run began to wait for the candidate or goes on,
    /// or its 7 days ended. `applications.list` has it.
    #[serde(rename = "applications.changed")]
    ApplicationsChanged,
    /// A live page came, went or moved to another address. `browser.pages` names those that are left.
    #[serde(rename = "browser.pages_changed")]
    PagesChanged,
    /// The newest scan went on, and `scan.steps` has a new answer.
    #[serde(rename = "scan.changed")]
    ScanChanged,
    /// A chat has a new message, name, level or turn.
    #[serde(rename = "chat.changed")]
    ChatChanged { id: String },
    /// Something changed about the people who can refer the candidate, or about the account on their
    /// site. `referrals.list` has it all.
    #[serde(rename = "people.changed")]
    PeopleChanged,
    /// The user or an agent changed a setting, and `settings.get` has a new answer.
    #[serde(rename = "settings.changed")]
    SettingsChanged,
}

/// Waits until an operation has ended or waits for a hold, or until an event was missed.
pub(crate) async fn an_operation_ended(events: &mut Receiver<Event>) -> Result<(), CoreError> {
    loop {
        match events.recv().await {
            Ok(Event::OperationChanged {
                state: State::Queued | State::Running,
                ..
            }) => {}
            Ok(Event::OperationChanged { .. }) | Err(RecvError::Lagged(_)) => return Ok(()),
            Ok(_) => {}
            Err(RecvError::Closed) => {
                return Err(CoreError::new(ErrorCode::Cancelled, "the app closes"));
            }
        }
    }
}
