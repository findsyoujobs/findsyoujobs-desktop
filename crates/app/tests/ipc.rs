use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use findsyoujobs::{CORE_EVENT, forward_events, forward_frames, with_core};
use findsyoujobs_core::app::NoInput;
use findsyoujobs_core::browser::Frame;
use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{
    ACTIONS, ActionSpec, Agent, Cost, Ctx, Dispatcher, Reversibility, json_call, schema,
};
use findsyoujobs_core::error::CoreError;
use findsyoujobs_core::identity;
use findsyoujobs_store::Store;
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, Channel, InvokeBody, InvokeResponseBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::InvokeRequest;
use tauri::{App, Context, Listener, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tempfile::TempDir;
use tokio::sync::{broadcast, watch};

type Outcome = Result<(), Box<dyn Error>>;

const WAIT: Duration = Duration::from_secs(30);

#[expect(
    clippy::disallowed_methods,
    reason = "the wait is on the event, and a broken bridge fails the test after `WAIT` instead of hanging it"
)]
fn arrived<T>(events: &mpsc::Receiver<T>) -> Result<T, mpsc::RecvTimeoutError> {
    events.recv_timeout(WAIT)
}

const LOCAL: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

const ACL_MANIFESTS: &str = include_str!(concat!(env!("OUT_DIR"), "/acl-manifests.json"));

const LISTEN: &str = "plugin:event|listen";
const UNLISTEN: &str = "plugin:event|unlisten";

struct Running {
    app: App<MockRuntime>,
    store: Arc<Store>,
    _folder: TempDir,
}

impl Deref for Running {
    type Target = App<MockRuntime>;

    fn deref(&self) -> &App<MockRuntime> {
        &self.app
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Err(error) = self.store.close() {
            eprintln!("the test's store did not close: {error}");
        }
    }
}

fn start(
    actions: &'static [ActionSpec],
    context: Context<MockRuntime>,
) -> Result<Running, Box<dyn Error>> {
    let folder = TempDir::new()?;
    let store = Arc::new(Store::open(folder.path())?);
    let ctx = Ctx::new(
        PathBuf::from("data-dir-under-test"),
        Arc::clone(&store),
        Arc::new(Clock::start(0)),
    )?;
    let dispatcher = Dispatcher::start(actions, || ctx)?;
    Ok(Running {
        app: with_core(mock_builder(), dispatcher).build(context)?,
        store,
        _folder: folder,
    })
}

fn app_as_shipped() -> Result<Running, Box<dyn Error>> {
    start(ACTIONS, tauri::generate_context!(test = true))
}

fn shipped_window(app: &App<MockRuntime>) -> Result<WebviewWindow<MockRuntime>, Box<dyn Error>> {
    let windows = &app.config().app.windows;
    let [config] = windows.as_slice() else {
        return Err(format!("tauri.conf.json opens {} windows, not 1", windows.len()).into());
    };
    assert_eq!(config.label, "main");
    Ok(WebviewWindowBuilder::from_config(app, config)?.build()?)
}

fn listen_for_core_event() -> InvokeBody {
    InvokeBody::Json(json!({ "event": CORE_EVENT, "target": { "kind": "Any" }, "handler": 7 }))
}

fn refused_by_the_acl(answer: &Result<Value, Value>) -> bool {
    answer
        .as_ref()
        .err()
        .and_then(Value::as_str)
        .is_some_and(|message| message.contains("not allowed"))
}

fn every_plugin_command() -> Result<BTreeSet<String>, Box<dyn Error>> {
    let manifests: BTreeMap<String, Value> = serde_json::from_str(ACL_MANIFESTS)?;
    let mut commands = BTreeSet::new();
    for (key, manifest) in &manifests {
        let plugin = key.strip_prefix("core:").unwrap_or(key);
        let permissions = manifest["permissions"]
            .as_object()
            .ok_or(format!("{key} lists no permissions"))?;
        for permission in permissions.values() {
            let allowed = permission["commands"]["allow"]
                .as_array()
                .ok_or(format!("a permission of {key} allows no commands"))?;
            for command in allowed {
                let command = command
                    .as_str()
                    .ok_or(format!("{key} names a command that is not text"))?;
                commands.insert(format!("plugin:{plugin}|{command}"));
            }
        }
    }
    Ok(commands)
}

#[test]
fn r1_2_the_window_may_listen_for_core_event_and_stop_listening() -> Outcome {
    let app = app_as_shipped()?;
    let window = shipped_window(&app)?;
    let listening = send(&window, LISTEN, listen_for_core_event())?;
    let event_id = listening
        .as_ref()
        .ok()
        .and_then(Value::as_u64)
        .ok_or(format!("listen answered {listening:?}"))?;
    assert_eq!(
        send(
            &window,
            UNLISTEN,
            InvokeBody::Json(json!({ "event": CORE_EVENT, "eventId": event_id }))
        )?,
        Ok(Value::Null)
    );
    Ok(())
}

#[test]
fn r1_2_the_window_may_call_dispatch_and_no_plugin_command_but_listen_and_unlisten() -> Outcome {
    let app = app_as_shipped()?;
    let window = shipped_window(&app)?;
    assert!(call(&window, json!({ "name": "app.info", "input": {} }))?.is_ok());
    let commands = every_plugin_command()?;
    assert!(commands.contains(LISTEN) && commands.contains(UNLISTEN));
    for command in commands {
        if command == LISTEN || command == UNLISTEN {
            continue;
        }
        let answer = send(&window, &command, InvokeBody::Json(json!({})))?;
        assert!(refused_by_the_acl(&answer), "{command} answered {answer:?}");
    }
    Ok(())
}

#[test]
fn r1_2_no_other_window_may_listen_and_no_remote_page_may_listen_or_dispatch() -> Outcome {
    let app = app_as_shipped()?;
    let other = WebviewWindowBuilder::new(&*app, "other", WebviewUrl::default()).build()?;
    assert!(refused_by_the_acl(&send(
        &other,
        LISTEN,
        listen_for_core_event()
    )?));
    let window = shipped_window(&app)?;
    for (cmd, body) in [
        (LISTEN, listen_for_core_event()),
        (
            "dispatch",
            InvokeBody::Json(json!({ "name": "app.info", "input": {} })),
        ),
    ] {
        let answer = send_from(&window, "https://example.com", cmd, body)?;
        assert!(refused_by_the_acl(&answer), "{cmd} answered {answer:?}");
    }
    Ok(())
}

#[expect(clippy::panic, reason = "the test needs an action that panics")]
async fn breaks(_ctx: Ctx, _input: NoInput) -> Result<bool, CoreError> {
    panic!("the test action broke")
}

static WITH_A_PANICKING_ACTION: &[ActionSpec] = &[ActionSpec {
    name: "test.breaks",
    description: "Panics",
    cost: Cost::Free,
    reversibility: Reversibility::Read,
    autonomy: None,
    agent: Agent::AtEveryLevel,
    input_schema: schema::<NoInput>,
    output_schema: schema::<bool>,
    call: |ctx, input| json_call(ctx, input, breaks),
}];

fn app_with_core() -> Result<Running, Box<dyn Error>> {
    app_with(ACTIONS)
}

fn app_with(actions: &'static [ActionSpec]) -> Result<Running, Box<dyn Error>> {
    start(actions, mock_context(noop_assets()))
}

fn invoke(app: &Running, body: Value) -> Result<Result<Value, Value>, Box<dyn Error>> {
    call(&main_window(app)?, body)
}

fn main_window(app: &App<MockRuntime>) -> Result<WebviewWindow<MockRuntime>, Box<dyn Error>> {
    Ok(WebviewWindowBuilder::new(app, "main", WebviewUrl::default()).build()?)
}

fn call(
    window: &WebviewWindow<MockRuntime>,
    body: Value,
) -> Result<Result<Value, Value>, Box<dyn Error>> {
    send(window, "dispatch", InvokeBody::Json(body))
}

fn send(
    window: &WebviewWindow<MockRuntime>,
    cmd: &str,
    body: InvokeBody,
) -> Result<Result<Value, Value>, Box<dyn Error>> {
    send_from(window, LOCAL, cmd, body)
}

fn send_from(
    window: &WebviewWindow<MockRuntime>,
    origin: &str,
    cmd: &str,
    body: InvokeBody,
) -> Result<Result<Value, Value>, Box<dyn Error>> {
    let request = InvokeRequest {
        cmd: cmd.into(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: origin.parse()?,
        body,
        headers: Default::default(),
        invoke_key: INVOKE_KEY.into(),
    };
    Ok(match get_ipc_response(window, request) {
        Ok(response) => Ok(response.deserialize::<Value>()?),
        Err(error) => Err(error),
    })
}

fn listen(app: &App<MockRuntime>) -> mpsc::Receiver<Value> {
    let (heard, hearing) = mpsc::channel();
    app.listen(CORE_EVENT, move |event| {
        let payload = serde_json::from_str::<Value>(event.payload());
        assert!(payload.is_ok(), "{}", event.payload());
        assert!(heard.send(payload.unwrap_or_default()).is_ok());
    });
    hearing
}

#[test]
fn r1_2_the_window_calls_app_info_through_the_1_dispatch_command() -> Outcome {
    let info = invoke(
        &app_with_core()?,
        json!({ "name": "app.info", "input": {} }),
    )?;
    let info = info.as_ref().ok();
    assert_eq!(
        info.and_then(|info| info.get("version")),
        Some(&json!(identity().version))
    );
    assert_eq!(
        info.and_then(|info| info.get("data_dir")),
        Some(&json!("data-dir-under-test"))
    );
    Ok(())
}

#[test]
fn r1_3_the_window_calls_app_ready_and_gets_an_empty_object() -> Outcome {
    let app = app_with_core()?;
    let window = main_window(&app)?;
    let ready = json!({ "name": "app.ready", "input": {} });
    assert_eq!(call(&window, ready.clone())?, Ok(json!({})));
    assert_eq!(call(&window, ready)?, Ok(json!({})));
    Ok(())
}

#[test]
fn r1_5_a_failure_crosses_to_the_window_as_its_code_and_detail() -> Outcome {
    assert_eq!(
        invoke(
            &app_with_core()?,
            json!({ "name": "app.nothing", "input": {} })
        )?,
        Err(json!({ "code": "unknown_action", "detail": "app.nothing" }))
    );
    Ok(())
}

#[test]
fn r1_9_a_javascript_link_from_the_window_crosses_as_link_refused() -> Outcome {
    assert_eq!(
        invoke(
            &app_with_core()?,
            json!({ "name": "app.open_external", "input": { "url": "javascript:alert(1)" } })
        )?,
        Err(json!({
            "code": "link_refused",
            "detail": "the scheme javascript is not http, https or mailto"
        }))
    );
    Ok(())
}

#[test]
fn r1_5_an_unknown_action_name_of_100_000_characters_crosses_cut_to_200() -> Outcome {
    assert_eq!(
        invoke(
            &app_with_core()?,
            json!({ "name": "x".repeat(100_000), "input": {} })
        )?,
        Err(json!({
            "code": "unknown_action",
            "detail": format!("{}... (cut from 100000 characters)", "x".repeat(200))
        }))
    );
    Ok(())
}

#[test]
fn r1_5_malformed_input_from_the_window_crosses_as_invalid_input() -> Outcome {
    let refused = invoke(
        &app_with_core()?,
        json!({ "name": "app.info", "input": ["verbose"] }),
    )?;
    assert_eq!(
        refused.err().and_then(|error| error.get("code").cloned()),
        Some(json!("invalid_input"))
    );
    Ok(())
}

#[test]
fn r1_5_a_panic_in_an_action_reaches_the_window_as_action_panicked() -> Outcome {
    assert_eq!(
        invoke(
            &app_with(WITH_A_PANICKING_ACTION)?,
            json!({ "name": "test.breaks", "input": {} })
        )?,
        Err(json!({
            "code": "action_panicked",
            "detail": "test.breaks panicked: the test action broke"
        }))
    );
    Ok(())
}

#[test]
fn r1_5_a_call_with_no_input_crosses_as_invalid_input() -> Outcome {
    assert_eq!(
        invoke(&app_with_core()?, json!({ "name": "app.ready" }))?,
        Err(json!({ "code": "invalid_input", "detail": "missing field `input`" }))
    );
    Ok(())
}

#[test]
fn r1_5_a_call_with_no_name_crosses_as_invalid_input() -> Outcome {
    assert_eq!(
        invoke(&app_with_core()?, json!({ "input": {} }))?,
        Err(json!({ "code": "invalid_input", "detail": "missing field `name`" }))
    );
    Ok(())
}

#[test]
fn r1_5_a_name_that_is_not_text_crosses_as_invalid_input() -> Outcome {
    let refused = invoke(&app_with_core()?, json!({ "name": 5, "input": {} }))?;
    assert_eq!(
        refused.err().and_then(|error| error.get("code").cloned()),
        Some(json!("invalid_input"))
    );
    Ok(())
}

#[test]
fn r1_5_a_call_body_that_is_not_an_object_crosses_as_invalid_input() -> Outcome {
    let app = app_with_core()?;
    let window = main_window(&app)?;
    for body in [
        InvokeBody::Json(json!(["app.info", {}])),
        InvokeBody::Json(json!("app.info")),
        InvokeBody::Raw(b"app.info".to_vec()),
    ] {
        assert_eq!(
            send(&window, "dispatch", body)?,
            Err(json!({
                "code": "invalid_input",
                "detail": "the call must be a JSON object with a name and an input"
            }))
        );
    }
    Ok(())
}

#[test]
fn r1_2_an_event_the_core_sends_reaches_the_window_as_core_event() -> Outcome {
    let app = mock_builder().build(mock_context(noop_assets()))?;
    let hearing = listen(&app);
    let (core, events) = broadcast::channel(4);
    tauri::async_runtime::spawn(forward_events(app.handle().clone(), events));
    core.send(json!({ "type": "test.happened", "n": 1 }))?;
    assert_eq!(
        arrived(&hearing)?,
        json!({ "type": "test.happened", "n": 1 })
    );
    Ok(())
}

#[test]
fn r1_2_events_reach_the_window_in_the_order_the_core_sent_them() -> Outcome {
    let app = mock_builder().build(mock_context(noop_assets()))?;
    let hearing = listen(&app);
    let (core, events) = broadcast::channel(8);
    tauri::async_runtime::spawn(forward_events(app.handle().clone(), events));
    for n in 1..=5 {
        core.send(json!({ "type": "test.happened", "n": n }))?;
    }
    for n in 1..=5 {
        assert_eq!(
            arrived(&hearing)?,
            json!({ "type": "test.happened", "n": n })
        );
    }
    Ok(())
}

#[test]
fn r1_2_after_the_window_falls_behind_the_bridge_forwards_the_newer_events() -> Outcome {
    let app = mock_builder().build(mock_context(noop_assets()))?;
    let hearing = listen(&app);
    let (core, events) = broadcast::channel(2);
    for n in 1..=3 {
        core.send(json!({ "type": "test.happened", "n": n }))?;
    }
    tauri::async_runtime::spawn(forward_events(app.handle().clone(), events));
    assert_eq!(
        arrived(&hearing)?,
        json!({ "type": "test.happened", "n": 2 })
    );
    assert_eq!(
        arrived(&hearing)?,
        json!({ "type": "test.happened", "n": 3 })
    );
    core.send(json!({ "type": "test.happened", "n": 4 }))?;
    assert_eq!(
        arrived(&hearing)?,
        json!({ "type": "test.happened", "n": 4 })
    );
    Ok(())
}

#[test]
fn r1_2_the_bridge_stops_when_the_core_closes_its_channel() -> Outcome {
    let app = mock_builder().build(mock_context(noop_assets()))?;
    let (core, events) = broadcast::channel::<Value>(2);
    let (stopped, stopping) = mpsc::channel();
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        forward_events(handle, events).await;
        assert!(stopped.send(()).is_ok());
    });
    drop(core);
    arrived(&stopping)?;
    Ok(())
}

#[test]
fn the_window_opens_its_way_for_pictures_and_no_other_shape_of_it() -> Outcome {
    let app = app_as_shipped()?;
    let window = shipped_window(&app)?;
    let opened = send(
        &window,
        "frames",
        InvokeBody::Json(json!({ "channel": "__CHANNEL__:3" })),
    )?;
    assert_eq!(opened, Ok(Value::Null));
    let refused = send(&window, "frames", InvokeBody::Json(json!({ "channel": 3 })))?;
    assert!(refused.is_err(), "{refused:?}");
    Ok(())
}

#[test]
fn a_picture_reaches_the_window_as_its_page_and_its_jpeg() -> Outcome {
    let (sent, got) = mpsc::channel();
    let channel = Channel::new(move |body| {
        let InvokeResponseBody::Raw(bytes) = body else {
            return Err(std::io::Error::other("a picture came as JSON").into());
        };
        sent.send(bytes)
            .map_err(|error| std::io::Error::other(error).into())
    });
    let (frames, watched) = watch::channel(None);
    tauri::async_runtime::spawn(forward_frames(watched, channel));
    frames.send_replace(None);
    frames.send_replace(Some(Frame {
        page: 258,
        jpeg: Arc::from(&b"\xff\xd8 a page"[..]),
    }));
    assert_eq!(arrived(&got)?, b"\0\0\x01\x02\xff\xd8 a page");
    drop(frames);
    assert!(arrived(&got).is_err(), "a picture nobody sent");
    Ok(())
}
