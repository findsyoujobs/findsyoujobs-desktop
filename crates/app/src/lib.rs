#[cfg(feature = "test-seams")]
pub mod seams;
#[cfg(unix)]
mod signals;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use findsyoujobs_core::apply;
use findsyoujobs_core::browser::{Frame, Screen};
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ACTIONS, Ctx, Dispatcher};
use findsyoujobs_core::error::{CoreError, ErrorCode};
use findsyoujobs_core::identity;
use findsyoujobs_core::mail;
use findsyoujobs_core::people;
use findsyoujobs_core::runner::dispatch_loop;
use findsyoujobs_core::scan;
use findsyoujobs_core::schedule;
use findsyoujobs_store::{Store, ops};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::ipc::{Channel, InvokeBody, InvokeResponseBody, Request};
use tauri::{
    App, AppHandle, Builder, Context, Emitter, Monitor, PhysicalSize, RunEvent, Runtime, State,
    WindowEvent,
};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, watch};

pub use findsyoujobs_core::event::CORE_EVENT;

pub mod instance;
pub mod look;
pub mod navigation;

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

#[tauri::command]
fn frames(dispatcher: State<'_, Dispatcher>, channel: Channel<InvokeResponseBody>) {
    tauri::async_runtime::spawn(forward_frames(dispatcher.frames(), channel));
}

/// Adds the dispatcher, its 2 commands, the event bridge and the app's windows to `builder`.
pub fn with_core<R: Runtime>(builder: Builder<R>, dispatcher: Dispatcher) -> Builder<R> {
    let (events, changes) = (dispatcher.subscribe(), dispatcher.subscribe());
    builder
        .manage(dispatcher)
        .invoke_handler(tauri::generate_handler![dispatch, frames])
        .setup(move |app| {
            tauri::async_runtime::spawn(forward_events(app.handle().clone(), events));
            navigation::open_windows(app)?;
            tauri::async_runtime::spawn(look::follow(app.handle().clone(), changes));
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

/// Sends each picture of the live page on screen to the window: the page's id in 4 bytes, the biggest
/// first, then the JPEG. A window that falls behind gets the newest one.
pub async fn forward_frames(
    mut frames: watch::Receiver<Option<Frame>>,
    channel: Channel<InvokeResponseBody>,
) {
    while frames.changed().await.is_ok() {
        let Some(frame) = frames.borrow_and_update().clone() else {
            continue;
        };
        let picture = [&frame.page.to_be_bytes()[..], &frame.jpeg].concat();
        if let Err(error) = channel.send(InvokeResponseBody::Raw(picture)) {
            eprintln!("the window takes no more pictures: {error}");
            return;
        }
    }
}

/// The app's data folder. A debug build works in `dev` inside it, so a run from the source never
/// touches the candidate's data.
pub fn data_folder() -> Result<PathBuf, Box<dyn Error>> {
    let folder = dirs::data_dir()
        .ok_or("the operating system names no data folder for this user")?
        .join(identity().data_folder);
    Ok(if cfg!(debug_assertions) {
        folder.join("dev")
    } else {
        folder
    })
}

/// Runs the app on its own data folder until it quits. If the app already runs, brings its window
/// forward and starts nothing.
pub fn run() -> Result<(), Box<dyn Error>> {
    let data_folder = data_folder()?;
    let Some(builder) = instance::single(Builder::default(), &data_folder)? else {
        eprintln!("the app already runs, so this launch ends");
        return Ok(());
    };
    start(
        builder,
        tauri::generate_context!(),
        &data_folder,
        main_display,
        |_| {},
    )
}

/// The candidate's main display. [GDK can name none][gdk], as it does on every Wayland desktop. Then it is the first
/// one listed.
///
/// [gdk]: https://docs.gtk.org/gdk3/method.Display.get_primary_monitor.html
pub fn main_display(app: &App) -> tauri::Result<Option<Monitor>> {
    let main = app.primary_monitor()?;
    if main.is_some() {
        return Ok(main);
    }
    Ok(app.available_monitors()?.into_iter().next())
}

/// Opens the store, starts the core, opens the window, then ends the tools and marks the operations that
/// the last app left running, and runs the queue. Every way the app quits ends in [`RunEvent::Exit`], which closes the store,
/// then ends the tools and the Chrome that run.
/// `main_display` is the function of that name, except on Tauri's mock runtime, which panics there. The answer comes
/// before the queue runs, because a scan may need it.
/// `before_launch` gets the built app before the event loop starts, the last point where a macOS
/// activation policy holds through the launch.
pub fn start<R: Runtime>(
    builder: Builder<R>,
    context: Context<R>,
    data_folder: &Path,
    main_display: impl FnOnce(&App<R>) -> tauri::Result<Option<Monitor>>,
    before_launch: impl FnOnce(&mut App<R>),
) -> Result<(), Box<dyn Error>> {
    #[cfg(unix)]
    let signals = tauri::async_runtime::block_on(async { signals::listen() })?;
    #[cfg(feature = "test-seams")]
    let clock_start = seams::start(std::env::var_os(seams::CLOCK))?;
    let store = Arc::new(Store::open(data_folder)?);
    let held_ms = tauri::async_runtime::block_on(store.read(ops::running_ms))?;
    let clock = Clock::start(held_ms);
    #[cfg(feature = "test-seams")]
    let clock = seams::clock(
        clock,
        clock_start,
        std::io::BufReader::new(std::io::stdin()),
    );
    let ctx = Ctx {
        downloads: dirs::download_dir(),
        ..Ctx::new(data_folder.to_owned(), Arc::clone(&store), Arc::new(clock))?
    };
    #[cfg(feature = "test-seams")]
    let ctx = match std::env::var_os(seams::MAIL_AUTHORITY) {
        Some(file) => Ctx {
            mail: Arc::new(seams::postbox(
                &file,
                std::env::var(seams::GOOGLE).ok(),
                std::env::var(seams::MICROSOFT).ok(),
            )?),
            ..ctx
        },
        None => ctx,
    };
    #[cfg(feature = "test-seams")]
    let ctx = match std::env::var(seams::LINKS) {
        Ok(listener) => Ctx {
            open_folder: seams::folders(listener.clone()),
            open_link: seams::links(listener),
            ..ctx
        },
        Err(_) => ctx,
    };
    #[cfg(feature = "test-seams")]
    let ctx = match std::env::var_os(seams::CHROME) {
        Some(chrome) => Ctx {
            browser: seams::browser(chrome, data_folder, &ctx.clock),
            ..ctx
        },
        None => ctx,
    };
    let dispatcher = Dispatcher::start(ACTIONS, || ctx.clone())?;
    let mut app = with_core(builder, dispatcher).build(context)?;
    if let Some(display) = main_display(&app)? {
        let PhysicalSize { width, height } = *display.size();
        let scale = display.scale_factor();
        ctx.browser.is_on(Screen {
            width,
            height,
            scale,
        });
    }
    before_launch(&mut app);
    tauri::async_runtime::block_on(async {
        ctx.tools.end_left().await;
        ctx.runner.recover().await?;
        scan::recover(&ctx).await?;
        apply::recover(&ctx).await
    })?;
    let (tools, browser) = (Arc::clone(&ctx.tools), Arc::clone(&ctx.browser));
    let clock = Arc::clone(&ctx.clock);
    tauri::async_runtime::spawn(mail::watch(ctx.clone()));
    tauri::async_runtime::spawn(schedule::watch(ctx.clone()));
    tauri::async_runtime::spawn(people::watch(ctx.clone()));
    tauri::async_runtime::spawn(dispatch_loop(ctx));
    #[cfg(unix)]
    tauri::async_runtime::spawn(signals::quit_on(signals, app.handle().clone()));
    app.run(move |_, event| match event {
        RunEvent::WindowEvent { event, .. } => wake_on_focus(&clock, &event),
        RunEvent::Exit => {
            if let Err(error) = store.close() {
                eprintln!("the store did not close: {error}");
            }
            tauri::async_runtime::block_on(async {
                tokio::join!(tools.quit(&clock), browser.close())
            });
        }
        _ => {}
    });
    Ok(())
}

/// Makes every wait on a due time look at the clock again when a window gets the focus. A timer stands
/// still while a Mac sleeps, so work that fell due in a sleep starts when the user comes back.
pub fn wake_on_focus(clock: &Clock, event: &WindowEvent) {
    if let WindowEvent::Focused(true) = event {
        clock.wake();
    }
}
