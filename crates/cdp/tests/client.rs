mod waits;

use std::collections::BTreeMap;
use std::pin::pin;
use std::time::Duration;

use findsyoujobs_cdp::commands::browser::{Close, GetVersion};
use findsyoujobs_cdp::commands::runtime::{Evaluate, Evaluated, ExecutionContextId};
use findsyoujobs_cdp::commands::target::{
    AttachToTarget, AttachedToTarget, BrowserContextId, CreateTarget, DetachedFromTarget,
    SetDiscoverTargets, TargetCreated, TargetDestroyed, TargetId,
};
use findsyoujobs_cdp::{CdpError, Client, Command, Event, EventKind, SessionId};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, duplex};
use tokio::join;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::Instant;
use waits::{Failure, MINUTE, answer, failure, within};

type Outcome = Result<(), Failure>;

const HOUR: Duration = Duration::from_secs(3600);
const AT_ONCE: Duration = Duration::from_secs(1);
const ROOMY: usize = 1 << 20;
const NARROW: usize = 64;
const RECORDING: &str = include_str!("recorded/chrome-159.jsonl");

#[derive(Deserialize)]
struct Step {
    step: String,
    messages: Vec<String>,
}

fn recorded(name: &str) -> Result<Vec<String>, Failure> {
    for line in RECORDING.lines() {
        let step: Step = serde_json::from_str(line)?;
        if step.step == name {
            return Ok(step.messages);
        }
    }
    Err(format!("the recording has no step {name}").into())
}

fn event_in(step: &str, method: &str) -> Result<String, Failure> {
    recorded(step)?
        .into_iter()
        .find(|raw| raw.starts_with(&format!(r#"{{"method":"{method}""#)))
        .ok_or_else(|| format!("{step} holds no {method}").into())
}

fn reply_in(step: &str, call: &Value) -> Result<String, Failure> {
    recorded(step)?
        .iter()
        .find_map(|raw| as_reply_to(raw, call))
        .ok_or_else(|| format!("{step} holds no reply").into())
}

fn as_reply_to(raw: &str, call: &Value) -> Option<String> {
    let (_, rest) = raw.strip_prefix(r#"{"id":"#)?.split_once(',')?;
    Some(format!(r#"{{"id":{},{rest}"#, call["id"]))
}

struct Wire {
    from_client: BufReader<DuplexStream>,
    to_client: DuplexStream,
}

fn connect(capacity: usize) -> (Client, Wire) {
    let (client_reads, to_client) = duplex(capacity);
    let (client_writes, from_client) = duplex(capacity);
    let wire = Wire {
        from_client: BufReader::new(from_client),
        to_client,
    };
    (Client::start(client_reads, client_writes), wire)
}

impl Wire {
    async fn next_call(&mut self) -> Result<Value, Failure> {
        let mut message = Vec::new();
        within(MINUTE, self.from_client.read_until(0, &mut message)).await??;
        assert_eq!(message.pop(), Some(0), "a call ends with a NUL byte");
        Ok(serde_json::from_slice(&message)?)
    }

    async fn write(&mut self, bytes: &[u8]) -> Outcome {
        Ok(within(MINUTE, self.to_client.write_all(bytes)).await??)
    }

    async fn send(&mut self, raw: &str) -> Outcome {
        self.write(&[raw.as_bytes(), &[0]].concat()).await
    }

    async fn answer(&mut self, step: &str) -> Result<Value, Failure> {
        let call = self.next_call().await?;
        for raw in recorded(step)? {
            self.send(&as_reply_to(&raw, &call).unwrap_or(raw)).await?;
        }
        Ok(call)
    }
}

async fn open_tab(
    client: &Client,
    wire: &mut Wire,
    tab: &str,
) -> Result<(TargetId, SessionId), Failure> {
    let create = CreateTarget::new("about:blank", None);
    let step = format!("create {tab}");
    let (created, call) = join!(answer(client.call(None, &create)), wire.answer(&step));
    call?;
    let target = created?.target_id;
    let attach = AttachToTarget::new(target.clone());
    let step = format!("attach {tab}");
    let (attached, call) = join!(answer(client.call(None, &attach)), wire.answer(&step));
    call?;
    Ok((target, attached?.session_id))
}

fn evaluate(expression: &str) -> Evaluate {
    Evaluate::new(ExecutionContextId(2), expression)
}

async fn evaluated(step: &str) -> Result<Result<Value, CdpError>, Failure> {
    let (client, mut wire) = connect(ROOMY);
    let command = evaluate("the recorded expression");
    let (reply, call) = join!(
        within(MINUTE, client.call(None, &command)),
        wire.answer(step)
    );
    call?;
    Ok(reply?.and_then(Evaluated::into_value))
}

async fn next_event(events: &mut Receiver<Event>) -> Result<Event, Failure> {
    Ok(within(MINUTE, events.recv()).await??)
}

async fn closed(events: &mut Receiver<Event>) -> Result<bool, Failure> {
    Ok(within(MINUTE, events.recv()).await?.err() == Some(RecvError::Closed))
}

async fn heard<E: EventKind>(events: &mut Receiver<Event>) -> Result<E, Failure> {
    loop {
        if let Some(found) = next_event(events).await?.parse::<E>()? {
            return Ok(found);
        }
    }
}

fn crashed(error: &CdpError) -> bool {
    matches!(error, CdpError::BrowserCrashed { .. })
}

fn bad_message(error: &CdpError) -> bool {
    matches!(error, CdpError::BadMessage { .. })
}

#[tokio::test(start_paused = true)]
async fn a_reply_answers_its_call() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let (version, call) = join!(
        answer(client.call(None, &GetVersion {})),
        wire.answer("version")
    );
    assert_eq!(
        call?,
        json!({ "id": 1, "method": "Browser.getVersion", "params": {} })
    );
    let version = version?;
    assert_eq!(version.product, "Chrome/159.0.8154.113");
    assert!(version.user_agent.contains("HeadlessChrome/159.0.0.0"));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_call_on_a_session_names_the_session() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let (_, session) = open_tab(&client, &mut wire, "the first tab").await?;
    let command = evaluate("6*7");
    let (answer, call) = join!(
        answer(client.call(Some(&session), &command)),
        wire.answer("6*7")
    );
    assert_eq!(
        call?,
        json!({
            "id": 3,
            "method": "Runtime.evaluate",
            "sessionId": "7AA00A8C7C706CD963D1EB5EB83626FB",
            "params": { "contextId": 2, "expression": "6*7", "returnByValue": true, "awaitPromise": true },
        })
    );
    assert_eq!(answer?.into_value()?, json!(42));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn the_events_between_a_call_and_its_reply_reach_the_listeners_in_order() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let mut events = client.events()?;
    let discover = SetDiscoverTargets { discover: true };
    let (reply, call) = join!(
        answer(client.call(None, &discover)),
        wire.answer("discover")
    );
    assert_eq!(call?["params"], json!({ "discover": true }));
    reply?;
    let first: TargetCreated = heard(&mut events).await?;
    let second: TargetCreated = heard(&mut events).await?;
    assert_eq!(first.target_info.kind, "browser_ui");
    assert_eq!(second.target_info.kind, "page");
    assert_eq!(second.target_info.url, "about:blank");
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn an_event_keeps_its_method_its_session_and_its_params() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let mut events = client.events()?;
    wire.send(&event_in("close", "Inspector.detached")?).await?;
    let event = next_event(&mut events).await?;
    assert_eq!(event.method, "Inspector.detached");
    assert_eq!(
        event.session,
        Some(SessionId("47280F8D9B4BCEC8690ACEF7DF0064FA".into()))
    );
    assert_eq!(event.params.get(), r#"{"reason":"Render process gone."}"#);
    assert!(event.parse::<TargetCreated>()?.is_none());
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn replies_that_come_out_of_order_reach_their_own_calls() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let create = CreateTarget::new("about:blank", None);
    let (version, created, wired) = join!(
        answer(client.call(None, &GetVersion {})),
        answer(client.call(None, &create)),
        async {
            let (first, second) = (wire.next_call().await?, wire.next_call().await?);
            assert_eq!(first["method"], "Browser.getVersion");
            assert_eq!(second["method"], "Target.createTarget");
            wire.send(&reply_in("create the first tab", &second)?)
                .await?;
            wire.send(&reply_in("version", &first)?).await
        }
    );
    wired?;
    assert_eq!(version?.product, "Chrome/159.0.8154.113");
    assert_eq!(
        created?.target_id,
        TargetId("7BAA0464897BAD8F2813D23D253DC990".into())
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_reply_to_no_known_call_changes_nothing() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let (version, wired) = join!(answer(client.call(None, &GetVersion {})), async {
        let call = wire.next_call().await?;
        wire.send(&reply_in("6*7", &json!({ "id": 999 }))?).await?;
        wire.send(&reply_in("version", &call)?).await
    });
    wired?;
    assert_eq!(version?.product, "Chrome/159.0.8154.113");
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_call_waits_for_as_long_as_its_caller_does() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let command = evaluate("6*7");
    let mut call = pin!(client.call(None, &command));
    assert!(within(HOUR, &mut call).await.is_err());
    let (answer, wired) = join!(answer(call), wire.answer("6*7"));
    wired?;
    assert_eq!(answer?.into_value()?, json!(42));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_late_reply_to_a_call_its_caller_gave_up_changes_nothing() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let command = evaluate("6*7");
    let late = within(AT_ONCE, client.call(None, &command)).await;
    assert!(late.is_err());
    let late_call = wire.next_call().await?;
    wire.send(&reply_in("6*7", &late_call)?).await?;
    let (version, call) = join!(
        answer(client.call(None, &GetVersion {})),
        wire.answer("version")
    );
    call?;
    assert_eq!(version?.product, "Chrome/159.0.8154.113");
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_message_split_across_many_reads_arrives_whole() -> Outcome {
    let (client, mut wire) = connect(7);
    let (version, call) = join!(
        answer(client.call(None, &GetVersion {})),
        wire.answer("version")
    );
    call?;
    assert_eq!(version?.product, "Chrome/159.0.8154.113");
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn two_messages_in_one_read_both_arrive() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let command = evaluate("6*7");
    let (version, answer, wired) = join!(
        answer(client.call(None, &GetVersion {})),
        answer(client.call(None, &command)),
        async {
            let (first, second) = (wire.next_call().await?, wire.next_call().await?);
            let both = [reply_in("version", &first)?, reply_in("6*7", &second)?];
            wire.send(&both.join("\0")).await
        }
    );
    wired?;
    assert_eq!(version?.product, "Chrome/159.0.8154.113");
    assert_eq!(answer?.into_value()?, json!(42));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_10_mb_reply_arrives_whole() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let text = "x".repeat(10_000_000);
    let command = evaluate("a long text");
    let (answer, wired) = join!(answer(client.call(None, &command)), async {
        let id = &wire.next_call().await?["id"];
        let result = json!({ "result": { "type": "string", "value": text } });
        wire.send(&json!({ "id": id, "result": result }).to_string())
            .await
    });
    wired?;
    assert!(answer?.into_value()? == json!(text));
    Ok(())
}

async fn a_message_that_ends_the_client(message: &[u8]) -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let mut events = client.events()?;
    let started = Instant::now();
    let command = evaluate("6*7");
    let (version, answer, wired) = join!(
        failure(client.call(None, &GetVersion {})),
        failure(client.call(None, &command)),
        async {
            wire.next_call().await?;
            wire.next_call().await?;
            wire.write(message).await?;
            wire.send("").await
        }
    );
    wired?;
    assert!(bad_message(&version?));
    assert!(bad_message(&answer?));
    let next = failure(client.call(None, &GetVersion {})).await?;
    assert!(bad_message(&next), "{next:?}");
    assert!(client.events().is_err_and(|error| bad_message(&error)));
    assert!(closed(&mut events).await?);
    assert!(started.elapsed() < AT_ONCE);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn invalid_json_fails_every_pending_call_and_ends_the_client() -> Outcome {
    a_message_that_ends_the_client(br#"{"id":1,"result":"#).await
}

#[tokio::test(start_paused = true)]
async fn invalid_utf_8_fails_every_pending_call_and_ends_the_client() -> Outcome {
    a_message_that_ends_the_client(b"{\"id\":1,\"result\":{\"a\":\"\xff\"}}").await
}

#[tokio::test(start_paused = true)]
async fn an_error_that_names_no_call_fails_every_pending_call_and_ends_the_client() -> Outcome {
    for raw in recorded("send broken JSON")? {
        a_message_that_ends_the_client(raw.as_bytes()).await?;
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_reply_with_no_result_and_no_error_ends_the_client() -> Outcome {
    a_message_that_ends_the_client(br#"{"id":1}"#).await
}

#[tokio::test(start_paused = true)]
async fn a_session_event_that_names_no_session_ends_the_client() -> Outcome {
    a_message_that_ends_the_client(br#"{"method":"Target.detachedFromTarget","params":{}}"#)
        .await?;
    a_message_that_ends_the_client(br#"{"method":"Inspector.targetCrashed","params":{}}"#).await
}

#[tokio::test(start_paused = true)]
async fn a_closed_pipe_fails_every_pending_and_later_call_with_browser_crashed() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let mut events = client.events()?;
    let (_, session) = open_tab(&client, &mut wire, "the first tab").await?;
    let started = Instant::now();
    let command = evaluate("6*7");
    let last = event_in("close it at once", "Target.targetDestroyed")?;
    let (on_the_tab, on_the_browser, wired) = join!(
        failure(client.call(Some(&session), &command)),
        failure(client.call(None, &GetVersion {})),
        async move {
            wire.next_call().await?;
            wire.next_call().await?;
            wire.send(&last).await
        }
    );
    wired?;
    assert!(crashed(&on_the_tab?));
    assert!(crashed(&on_the_browser?));
    let later = failure(client.call(None, &GetVersion {})).await?;
    assert!(crashed(&later), "{later:?}");
    assert!(client.events().is_err_and(|error| crashed(&error)));
    heard::<TargetDestroyed>(&mut events).await?;
    assert!(closed(&mut events).await?);
    assert!(started.elapsed() < AT_ONCE);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_message_the_closing_pipe_cuts_short_answers_nothing() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let (version, wired) = join!(failure(client.call(None, &GetVersion {})), async move {
        let call = wire.next_call().await?;
        let cut = reply_in("version", &call)?;
        wire.write(cut.as_bytes()).await
    });
    wired?;
    assert!(crashed(&version?));
    Ok(())
}

async fn the_end_of_the_third_tab(ending: &[&str]) -> Result<CdpError, Failure> {
    let (client, mut wire) = connect(ROOMY);
    let (_, ended) = open_tab(&client, &mut wire, "the third tab").await?;
    let (_, neighbour) = open_tab(&client, &mut wire, "the first tab").await?;
    let started = Instant::now();
    let command = evaluate("6*7");
    let (on_the_tab, on_the_neighbour, on_the_browser, wired) = join!(
        failure(client.call(Some(&ended), &command)),
        answer(client.call(Some(&neighbour), &command)),
        answer(client.call(None, &GetVersion {})),
        async {
            wire.next_call().await?;
            let neighbour = wire.next_call().await?;
            let browser = wire.next_call().await?;
            for method in ending {
                wire.send(&event_in("close", method)?).await?;
            }
            wire.send(&reply_in("6*7", &neighbour)?).await?;
            wire.send(&reply_in("version", &browser)?).await
        }
    );
    wired?;
    assert_eq!(on_the_neighbour?.into_value()?, json!(42));
    assert_eq!(on_the_browser?.product, "Chrome/159.0.8154.113");
    assert!(started.elapsed() < AT_ONCE);
    on_the_tab
}

#[tokio::test(start_paused = true)]
async fn a_closed_tab_ends_its_own_calls_with_the_first_event_chrome_sends() -> Outcome {
    let close = ["Target.detachedFromTarget", "Target.targetDestroyed"];
    assert_eq!(
        the_end_of_the_third_tab(&close).await?,
        CdpError::TargetDetached
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_destroyed_target_ends_the_calls_of_its_sessions() -> Outcome {
    assert_eq!(
        the_end_of_the_third_tab(&["Target.targetDestroyed"]).await?,
        CdpError::TargetDestroyed
    );
    Ok(())
}

async fn a_session_chrome_opens(
    wire: &mut Wire,
    events: &mut Receiver<Event>,
    step: &str,
    under: &SessionId,
) -> Result<SessionId, Failure> {
    let raw = event_in(step, "Target.attachedToTarget")?;
    let on_the_wire: Value = serde_json::from_str(&raw)?;
    assert_eq!(on_the_wire["sessionId"], json!(under));
    wire.send(&raw).await?;
    let attached: AttachedToTarget = heard(events).await?;
    assert_eq!(
        on_the_wire["params"]["sessionId"],
        json!(attached.session_id)
    );
    assert_eq!(attached.target_info.kind, "worker");
    Ok(attached.session_id)
}

#[tokio::test(start_paused = true)]
async fn a_detached_tab_ends_the_calls_of_the_sessions_below_it() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let (_, tab) = open_tab(&client, &mut wire, "the tab with workers").await?;
    let (_, neighbour) = open_tab(&client, &mut wire, "the first tab").await?;
    let mut events = client.events()?;
    let below_the_tab = "auto-attach below the tab";
    let worker = a_session_chrome_opens(&mut wire, &mut events, below_the_tab, &tab).await?;
    let below_the_worker = "auto-attach below the worker";
    let nested = a_session_chrome_opens(&mut wire, &mut events, below_the_worker, &worker).await?;
    let started = Instant::now();
    let command = evaluate("6*7");
    let (on_the_worker, on_the_nested, on_the_neighbour, wired) = join!(
        failure(client.call(Some(&worker), &command)),
        failure(client.call(Some(&nested), &command)),
        answer(client.call(Some(&neighbour), &command)),
        async {
            wire.next_call().await?;
            wire.next_call().await?;
            let neighbour = wire.next_call().await?;
            let detach = "detach the tab with workers";
            assert_eq!(
                recorded(detach)?
                    .iter()
                    .filter(|raw| raw.contains("Target.detachedFromTarget"))
                    .count(),
                1,
                "Chrome names only the tab's session when it detaches a tab"
            );
            wire.send(&event_in(detach, "Target.detachedFromTarget")?)
                .await?;
            wire.send(&reply_in("6*7", &neighbour)?).await
        }
    );
    wired?;
    assert_eq!(on_the_worker?, CdpError::TargetDetached);
    assert_eq!(on_the_nested?, CdpError::TargetDetached);
    assert_eq!(on_the_neighbour?.into_value()?, json!(42));
    let detached: DetachedFromTarget = heard(&mut events).await?;
    assert_eq!(detached.session_id, tab);
    assert!(started.elapsed() < AT_ONCE);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_tab_in_a_context_names_the_context() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let context = BrowserContextId("F0D6D3C655693BEA9491EBE35DD26DA0".into());
    let create = CreateTarget::new("about:blank", Some(context));
    let (created, call) = join!(
        answer(client.call(None, &create)),
        wire.answer("create the tab with workers")
    );
    assert_eq!(
        call?,
        json!({
            "id": 1,
            "method": "Target.createTarget",
            "params": {
                "url": "about:blank",
                "background": true,
                "newWindow": true,
                "browserContextId": "F0D6D3C655693BEA9491EBE35DD26DA0",
            },
        })
    );
    assert_eq!(created?.target_id.0, "970468B5BE0C12CEEDEA6D82A1605FD9");
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_crashed_tab_ends_its_pending_and_later_calls_and_ignores_their_late_replies() -> Outcome
{
    let (client, mut wire) = connect(ROOMY);
    let (_, session) = open_tab(&client, &mut wire, "the first tab").await?;
    let (_, neighbour) = open_tab(&client, &mut wire, "the second tab").await?;
    let started = Instant::now();
    let command = evaluate("6*7");
    let (pending, on_the_neighbour, wired) = join!(
        failure(client.call(Some(&session), &command)),
        answer(client.call(Some(&neighbour), &command)),
        async {
            let pending = wire.next_call().await?;
            let neighbour = wire.next_call().await?;
            for raw in recorded("crash")? {
                wire.send(&raw).await?;
            }
            wire.send(&reply_in("navigate the crashed tab", &pending)?)
                .await?;
            wire.send(&reply_in("6*7", &neighbour)?).await
        }
    );
    wired?;
    assert_eq!(pending?, CdpError::TargetCrashed);
    assert_eq!(on_the_neighbour?.into_value()?, json!(42));
    let later = failure(client.call(Some(&session), &command)).await?;
    assert_eq!(later, CdpError::TargetCrashed);
    assert!(started.elapsed() < AT_ONCE);
    let (version, call) = join!(
        answer(client.call(None, &GetVersion {})),
        wire.answer("version")
    );
    assert_eq!(call?["method"], "Browser.getVersion");
    version?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_call_on_a_session_chrome_no_longer_knows_fails_with_target_detached() -> Outcome {
    assert_eq!(
        evaluated("no such session").await?,
        Err(CdpError::TargetDetached)
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_call_chrome_refuses_names_its_method_and_chromes_reason() -> Outcome {
    assert_eq!(
        evaluated("no such context").await?,
        Err(CdpError::Refused {
            method: "Runtime.evaluate",
            code: -32000,
            message: "Cannot find context with specified id".into(),
        })
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_result_of_the_wrong_shape_fails_only_its_own_call() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let deep = format!("{}{}", "[".repeat(500), "]".repeat(500));
    let deep = format!(r#"{{"id":2,"result":{{"result":{{"value":{deep}}}}}}}"#);
    let command = evaluate("a deep value");
    let (wrong, too_deep, wired) = join!(
        failure(client.call(None, &GetVersion {})),
        failure(client.call(None, &command)),
        async {
            let first = wire.next_call().await?;
            wire.next_call().await?;
            wire.send(&reply_in("6*7", &first)?).await?;
            wire.send(&deep).await
        }
    );
    wired?;
    for (failed, method) in [
        (wrong?, "Browser.getVersion"),
        (too_deep?, "Runtime.evaluate"),
    ] {
        assert!(
            matches!(&failed, CdpError::BadReply { method: named, .. } if *named == method),
            "{failed:?}"
        );
    }
    let (version, call) = join!(
        answer(client.call(None, &GetVersion {})),
        wire.answer("version")
    );
    call?;
    version?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn half_an_emoji_arrives_as_the_replacement_character() -> Outcome {
    assert_eq!(
        evaluated("half an emoji").await?,
        Ok(json!("café \u{fffd}"))
    );
    assert_eq!(evaluated("an emoji").await?, Ok(json!("🚀")));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn only_a_lone_surrogate_is_replaced() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let command = evaluate("texts");
    let (answer, wired) = join!(answer(client.call(None, &command)), async {
        wire.next_call().await?;
        let texts = concat!(
            r#"["\ud83d🚀","\ude80\ud83d","\ud83dx","\ud83d\n","\ud83d\\","#,
            r#""\\ud83d","\\\ud83d","éé\"\ude80\ude80","🚀","􏿿\udc00"]"#
        );
        wire.send(&format!(
            r#"{{"id":1,"result":{{"result":{{"value":{texts}}}}}}}"#
        ))
        .await
    });
    wired?;
    assert_eq!(
        answer?.into_value()?,
        json!([
            "\u{fffd}🚀",
            "\u{fffd}\u{fffd}",
            "\u{fffd}x",
            "\u{fffd}\n",
            "\u{fffd}\\",
            "\\ud83d",
            "\\\u{fffd}",
            "éé\"\u{fffd}\u{fffd}",
            "🚀",
            "\u{10ffff}\u{fffd}\u{e000}"
        ])
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn an_expression_that_throws_fails_with_what_it_threw() -> Outcome {
    for (step, thrown) in [
        (
            "throw an Error",
            "Uncaught: Error: no\n    at <anonymous>:1:7",
        ),
        ("throw a string", "Uncaught: \"no\""),
    ] {
        assert_eq!(
            evaluated(step).await?,
            Err(CdpError::Threw {
                thrown: thrown.into()
            })
        );
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_value_json_cannot_hold_fails_with_its_name() -> Outcome {
    assert_eq!(
        evaluated("NaN").await?,
        Err(CdpError::NotJson {
            value: "NaN".into()
        })
    );
    assert_eq!(evaluated("undefined").await?, Ok(Value::Null));
    Ok(())
}

#[derive(Serialize)]
struct EnableRuntime {}

impl Command for EnableRuntime {
    const METHOD: &'static str = "Runtime.enable";
    type Reply = Value;
}

#[tokio::test(start_paused = true)]
async fn a_denied_method_never_reaches_the_pipe() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let (_, session) = open_tab(&client, &mut wire, "the first tab").await?;
    let denied = CdpError::Denied {
        method: "Runtime.enable",
    };
    let on_the_tab = failure(client.call(Some(&session), &EnableRuntime {})).await?;
    assert_eq!(on_the_tab, denied);
    let on_the_browser = failure(client.call(None, &EnableRuntime {})).await?;
    assert_eq!(on_the_browser, denied);
    let (version, call) = join!(
        answer(client.call(None, &GetVersion {})),
        wire.answer("version")
    );
    assert_eq!(call?["method"], "Browser.getVersion");
    version?;
    Ok(())
}

#[derive(Serialize)]
struct UnnamedKeys {
    keys: BTreeMap<(u8, u8), u8>,
}

impl Command for UnnamedKeys {
    const METHOD: &'static str = "Test.unnamedKeys";
    type Reply = Value;
}

#[tokio::test(start_paused = true)]
async fn params_that_are_not_json_fail_before_the_pipe() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let keys = BTreeMap::from([((1, 2), 3)]);
    let refused = failure(client.call(None, &UnnamedKeys { keys })).await?;
    assert!(
        matches!(
            &refused,
            CdpError::BadParams {
                method: "Test.unnamedKeys",
                ..
            }
        ),
        "{refused:?}"
    );
    let (version, call) = join!(
        answer(client.call(None, &GetVersion {})),
        wire.answer("version")
    );
    assert_eq!(call?["method"], "Browser.getVersion");
    version?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_nul_in_a_param_does_not_cut_the_message() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let command = evaluate("'a\0b'");
    let (answer, call) = join!(answer(client.call(None, &command)), wire.answer("6*7"));
    assert_eq!(call?["params"]["expression"], "'a\0b'");
    answer?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_call_given_up_during_a_write_leaves_the_pipe_readable_and_the_next_one_unwritten()
-> Outcome {
    let (client, mut wire) = connect(NARROW);
    let long = "x".repeat(10_000);
    for expression in [&long, "6*7"] {
        let command = evaluate(expression);
        let late = within(AT_ONCE, client.call(None, &command)).await;
        assert!(late.is_err());
    }
    let (closed, wired) = join!(answer(client.call(None, &Close {})), async {
        let written = wire.next_call().await?;
        assert_eq!(written["params"]["expression"], long);
        let call = wire.answer("detach").await?;
        assert_eq!(call["method"], "Browser.close");
        Ok::<_, Failure>(())
    });
    wired?;
    closed?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn the_client_reads_while_a_write_waits() -> Outcome {
    let (client, mut wire) = connect(NARROW);
    let mut events = client.events()?;
    let command = evaluate(&"x".repeat(10_000));
    let (answer, wired) = join!(answer(client.call(None, &command)), async {
        for raw in recorded("create the first tab")? {
            if !raw.starts_with(r#"{"id""#) {
                wire.send(&raw).await?;
            }
        }
        heard::<TargetCreated>(&mut events).await?;
        wire.answer("6*7").await
    });
    wired?;
    assert_eq!(answer?.into_value()?, json!(42));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_failed_write_fails_its_own_call_and_the_replies_on_their_way_still_arrive() -> Outcome {
    let (client, wire) = connect(ROOMY);
    let Wire {
        from_client,
        mut to_client,
    } = wire;
    let started = Instant::now();
    let command = evaluate("6*7");
    let (answer, unwritten) = join!(answer(client.call(None, &command)), async {
        let mut from_client = from_client;
        within(MINUTE, from_client.read_until(0, &mut Vec::new())).await??;
        drop(from_client);
        let unwritten = failure(client.call(None, &GetVersion {})).await?;
        let reply = reply_in("6*7", &json!({ "id": 1 }))? + "\0";
        within(MINUTE, to_client.write_all(reply.as_bytes())).await??;
        Ok::<_, Failure>(unwritten)
    });
    let unwritten = unwritten?;
    assert!(crashed(&unwritten), "{unwritten:?}");
    assert_eq!(answer?.into_value()?, json!(42));
    assert!(started.elapsed() < AT_ONCE);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_target_that_appears_and_goes_before_anyone_attaches_leaves_2_events() -> Outcome {
    let (client, mut wire) = connect(ROOMY);
    let mut events = client.events()?;
    for step in ["create a tab", "close it at once"] {
        for raw in recorded(step)? {
            wire.send(&raw).await?;
        }
    }
    let created: TargetCreated = heard(&mut events).await?;
    let destroyed: TargetDestroyed = heard(&mut events).await?;
    assert_eq!(created.target_info.target_id, destroyed.target_id);
    let attach = AttachToTarget::new(destroyed.target_id);
    let (attached, call) = join!(
        failure(client.call(None, &attach)),
        wire.answer("no such target")
    );
    call?;
    assert_eq!(
        attached?,
        CdpError::Refused {
            method: "Target.attachToTarget",
            code: -32602,
            message: "No target with given id found".into(),
        }
    );
    Ok(())
}

#[test]
fn every_failure_reads_as_its_code_and_its_details() {
    let method = "Browser.getVersion";
    let cause = || "why".to_string();
    for (failure, text) in [
        (
            CdpError::Denied { method },
            "denied: Browser.getVersion is on the denylist",
        ),
        (
            CdpError::BadParams {
                method,
                cause: cause(),
            },
            "bad_params: Browser.getVersion: why",
        ),
        (
            CdpError::BrowserCrashed { cause: cause() },
            "browser_crashed: why",
        ),
        (CdpError::BadMessage { cause: cause() }, "bad_message: why"),
        (CdpError::TargetCrashed, "target_crashed"),
        (CdpError::TargetDetached, "target_detached"),
        (CdpError::TargetDestroyed, "target_destroyed"),
        (
            CdpError::Refused {
                method,
                code: -32000,
                message: cause(),
            },
            "refused: Browser.getVersion: why (-32000)",
        ),
        (
            CdpError::BadReply {
                method,
                cause: cause(),
            },
            "bad_reply: Browser.getVersion: why",
        ),
        (CdpError::Threw { thrown: cause() }, "threw: why"),
        (CdpError::NotJson { value: cause() }, "not_json: why"),
    ] {
        assert_eq!(failure.to_string(), text);
    }
}
