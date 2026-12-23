use std::error::Error;

use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::identity;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Builder, Emitter, Runtime, State};
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;

/// The Tauri event that carries every core event to the window.
pub const CORE_EVENT: &str = "core-event";

#[derive(Deserialize)]
struct Call {
    name: String,
    input: Value,
}

#[tauri::command]
async fn dispatch(
    dispatcher: State<'_, Dispatcher>,
    request: Request<'_>,
) -> Result<Value, CoreError> {
    let InvokeBody::Json(body @ Value::Object(_)) = request.body() else {
        return Err(CoreError::new(
            ErrorCode::InvalidInput,
            "the call must be a JSON object with a name and an input",
        ));
    };
    let call = Call::deserialize(body)
        .map_err(|error| CoreError::new(ErrorCode::InvalidInput, error.to_string()))?;
    dispatcher.dispatch(&call.name, call.input).await
}

/// Adds the dispatcher, its 1 command and the event bridge to `builder`.
pub fn with_core<R: Runtime>(builder: Builder<R>, dispatcher: Dispatcher) -> Builder<R> {
    let events = dispatcher.subscribe();
    builder
        .manage(dispatcher)
        .invoke_handler(tauri::generate_handler![dispatch])
        .setup(move |app| {
            tauri::async_runtime::spawn(forward_events(app.handle().clone(), events));
            Ok(())
        })
}

/// Sends each event from `events` to the window as [`CORE_EVENT`], until the core closes the channel.
pub async fn forward_events<R: Runtime, T: Serialize + Clone>(
    app: AppHandle<R>,
    mut events: broadcast::Receiver<T>,
) {
    loop {
        match events.recv().await {
            Ok(event) => {
                if let Err(error) = app.emit(CORE_EVENT, event) {
                    eprintln!("the window missed a core event: {error}");
                }
            }
            Err(RecvError::Lagged(missed)) => {
                eprintln!("the window fell behind and missed {missed} core events");
            }
            Err(RecvError::Closed) => return,
        }
    }
}

/// Starts the core, then opens the window. The dispatcher exists before the window does.
pub fn run() -> Result<(), Box<dyn Error>> {
    let data_dir = dirs::data_dir()
        .ok_or("the operating system names no data folder for this user")?
        .join(identity().data_folder);
    let dispatcher = Dispatcher::start(ACTIONS, || Ctx::new(data_dir))?;
    with_core(Builder::default(), dispatcher).run(tauri::generate_context!())?;
    Ok(())
}
