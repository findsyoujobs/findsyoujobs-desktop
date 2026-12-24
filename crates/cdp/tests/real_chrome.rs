#![cfg(unix)]

mod waits;

use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{self, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use findsyoujobs_cdp::commands::browser::{Close, GetVersion};
use findsyoujobs_cdp::commands::runtime::{CreateIsolatedWorld, Evaluate, ExecutionContextId};
use findsyoujobs_cdp::commands::target::{
    AttachToTarget, AttachedToTarget, BrowserContextId, CloseTarget, CreateBrowserContext,
    CreateTarget, DisposeBrowserContext, SetAutoAttach, TargetCreated, TargetDestroyed, TargetId,
};
use findsyoujobs_cdp::{
    CdpError, Chrome, Client, Command, Event, EventKind, LaunchError, SessionId, launch,
};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;
use tokio::task::JoinSet;
use tokio::{join, select};
use waits::{Failure, MINUTE, answer, failure, within};

type Outcome = Result<(), Failure>;

const CHROME: &str = if cfg!(target_os = "macos") {
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
} else {
    "/usr/bin/google-chrome"
};

const AT_ONCE: Duration = Duration::from_secs(1);
const FOREVER: &str = "new Promise(() => {})";

struct Profile {
    folder: PathBuf,
    stderr_ended: mpsc::Receiver<io::Result<String>>,
}

impl Profile {
    fn new() -> Result<(Self, Stdio), Failure> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "findsyoujobs-cdp-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let folder = std::env::temp_dir().join(name);
        fs::create_dir(&folder)?;
        let fifo = folder.join("stderr");
        let made = process::Command::new("mkfifo").arg(&fifo).status()?;
        assert!(made.success(), "mkfifo: {made}");
        let write = File::options().read(true).write(true).open(&fifo)?;
        let mut read = File::open(&fifo)?;
        let (ended, stderr_ended) = mpsc::channel();
        thread::spawn(move || {
            let mut log = String::new();
            ended.send(read.read_to_string(&mut log).map(|_| log))
        });
        let profile = Self {
            folder,
            stderr_ended,
        };
        Ok((profile, write.into()))
    }

    fn flags(&self) -> [String; 7] {
        [
            "--headless".into(),
            format!("--user-data-dir={}", self.folder.join("chrome").display()),
            "--no-first-run".into(),
            "--no-default-browser-check".into(),
            "--use-mock-keychain".into(),
            "--disable-renderer-backgrounding".into(),
            "about:blank".into(),
        ]
    }

    fn kill_what_an_exited_chrome_left(&self) -> Outcome {
        let mut pkill = process::Command::new("pkill");
        let ended = pkill
            .args(["-KILL", "-f"])
            .arg(self.folder.join("chrome"))
            .status()?;
        assert!(matches!(ended.code(), Some(0 | 1)), "pkill: {ended}");
        Ok(())
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "the wait is on the end of the last process, and a process that stays fails the test instead of hanging it"
    )]
    fn wait_until_every_process_is_gone(&self) -> Result<String, Failure> {
        Ok(self.stderr_ended.recv_timeout(MINUTE)??)
    }
}

struct Browser {
    chrome: Option<Chrome>,
    client: Client,
    profile: Profile,
}

struct Tab {
    target: TargetId,
    session: SessionId,
    world: ExecutionContextId,
}

impl Tab {
    fn forever(&self) -> Evaluate {
        Evaluate::new(self.world, FOREVER)
    }
}

impl Browser {
    async fn start() -> Result<Self, Failure> {
        let (profile, stderr) = Profile::new()?;
        let chrome = within(MINUTE, launch(Path::new(CHROME), &profile.flags(), stderr)).await??;
        Ok(Self {
            client: chrome.client.clone(),
            chrome: Some(chrome),
            profile,
        })
    }

    fn chrome(&mut self) -> Result<&mut Chrome, Failure> {
        self.chrome.as_mut().ok_or("Chrome is gone".into())
    }

    async fn ask<C: Command>(
        &self,
        session: Option<&SessionId>,
        command: &C,
    ) -> Result<C::Reply, Failure> {
        answer(self.client.call(session, command)).await
    }

    async fn open_tab(&self, context: Option<BrowserContextId>) -> Result<Tab, Failure> {
        let create = CreateTarget::new("about:blank", context);
        let target = self.ask(None, &create).await?.target_id;
        let attach = AttachToTarget::new(target.clone());
        let session = self.ask(None, &attach).await?.session_id;
        let world = CreateIsolatedWorld {
            frame_id: target.main_frame(),
            world_name: "findsyoujobs",
        };
        let world = self.ask(Some(&session), &world).await?.execution_context_id;
        Ok(Tab {
            target,
            session,
            world,
        })
    }

    async fn read(&self, tab: &Tab, expression: &str) -> Result<Value, Failure> {
        let evaluate = Evaluate::new(tab.world, expression);
        let evaluated = self.ask(Some(&tab.session), &evaluate).await?;
        Ok(evaluated.into_value()?)
    }

    async fn how_a_pending_call_ends<C: Command>(
        &self,
        session: &SessionId,
        command: &C,
        end: impl Future<Output = Outcome>,
        last_event: &str,
    ) -> Result<CdpError, Failure> {
        let mut events = self.client.events()?;
        let ((pending, ended_at), ended, reported_at) = join!(
            async {
                let pending = failure(self.client.call(Some(session), command)).await;
                (pending, Instant::now())
            },
            end,
            within(MINUTE, async {
                while events.recv().await?.method != last_event {}
                Ok::<_, RecvError>(Instant::now())
            })
        );
        ended?;
        let late = ended_at.saturating_duration_since(reported_at??);
        assert!(late < AT_ONCE, "{late:?} after {last_event}");
        pending
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        drop(self.chrome.take());
        let gone = self.profile.wait_until_every_process_is_gone();
        let removed = fs::remove_dir_all(&self.profile.folder);
        if !thread::panicking() {
            assert!(gone.is_ok(), "a Chrome process outlived its test: {gone:?}");
            assert!(removed.is_ok(), "{removed:?}");
        }
    }
}

async fn heard<E: EventKind>(
    events: &mut Receiver<Event>,
    wanted: impl Fn(&E) -> bool,
) -> Result<E, Failure> {
    within(MINUTE, async {
        loop {
            if let Some(event) = events.recv().await?.parse::<E>()?
                && wanted(&event)
            {
                return Ok(event);
            }
        }
    })
    .await?
}

#[derive(Serialize)]
struct Crash {}

impl Command for Crash {
    const METHOD: &'static str = "Page.crash";
    type Reply = Value;
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Detach<'a> {
    session_id: &'a SessionId,
}

impl Command for Detach<'_> {
    const METHOD: &'static str = "Target.detachFromTarget";
    type Reply = Value;
}

#[derive(Serialize)]
struct EnableRuntime {}

impl Command for EnableRuntime {
    const METHOD: &'static str = "Runtime.enable";
    type Reply = Value;
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EvaluateInAWorker {
    expression: &'static str,
    await_promise: bool,
}

const EVALUATE_IN_A_WORKER: EvaluateInAWorker = EvaluateInAWorker {
    expression: FOREVER,
    await_promise: true,
};

impl Command for EvaluateInAWorker {
    const METHOD: &'static str = "Runtime.evaluate";
    type Reply = Value;
}

#[tokio::test]
async fn a_launched_chrome_answers_over_the_pipe() -> Outcome {
    let browser = Browser::start().await?;
    let version = browser.ask(None, &GetVersion {}).await?;
    assert!(version.product.starts_with("Chrome/"), "{version:?}");
    let tab = browser.open_tab(None).await?;
    assert_eq!(browser.read(&tab, "6 * 7").await?, json!(42));
    Ok(())
}

#[tokio::test]
async fn long_and_broken_text_crosses_the_pipe_both_ways() -> Outcome {
    let browser = Browser::start().await?;
    let tab = browser.open_tab(None).await?;
    let long = "x".repeat(10_000_000);
    let length = browser.read(&tab, &format!("'{long}'.length")).await?;
    assert_eq!(length, json!(10_000_000));
    let text = browser.read(&tab, "'x'.repeat(10_000_000)").await?;
    assert!(text == json!(long));
    let cut = browser.read(&tab, "'Résumé 🚀🚀'.slice(0, -1)").await?;
    assert_eq!(cut, json!("Résumé 🚀\u{fffd}"));
    let nul = browser.read(&tab, "'a\0b'").await?;
    assert_eq!(nul, json!("a\0b"));
    Ok(())
}

#[tokio::test]
async fn chrome_still_answers_after_the_caller_gives_up_a_call_on_a_hung_page() -> Outcome {
    let browser = Browser::start().await?;
    let tab = browser.open_tab(None).await?;
    let hang = Evaluate::new(tab.world, "while (true) {}");
    let hung = browser.client.call(Some(&tab.session), &hang);
    assert!(within(AT_ONCE, hung).await.is_err());
    browser.ask(None, &GetVersion {}).await?;
    Ok(())
}

#[tokio::test]
async fn killing_chrome_fails_the_pending_and_later_calls_and_leaves_no_process() -> Outcome {
    let mut browser = Browser::start().await?;
    let mut events = browser.client.events()?;
    let tab = browser.open_tab(None).await?;
    let client = browser.client.clone();
    let forever = tab.forever();
    let mut pending = Box::pin(client.call(Some(&tab.session), &forever));
    select! {
        biased;
        early = &mut pending => return Err(format!("ended before the kill: {early:?}").into()),
        answer = browser.ask(None, &GetVersion {}) => { answer?; }
    }
    browser.chrome()?.child.start_kill()?;
    let pending = failure(pending).await?;
    assert!(
        matches!(pending, CdpError::BrowserCrashed { .. }),
        "{pending:?}"
    );
    let later = failure(client.call(None, &GetVersion {})).await?;
    assert!(
        matches!(later, CdpError::BrowserCrashed { .. }),
        "{later:?}"
    );
    let ended = within(MINUTE, async {
        loop {
            if let Err(ended) = events.recv().await {
                return ended;
            }
        }
    });
    assert_eq!(ended.await?, RecvError::Closed);
    Ok(())
}

#[tokio::test]
async fn a_chrome_that_exits_by_itself_fails_the_call_it_leaves_unanswered() -> Outcome {
    let mut browser = Browser::start().await?;
    browser.ask(None, &Close {}).await?;
    let unanswered = loop {
        let version = browser.client.call(None, &GetVersion {});
        if let Err(error) = within(MINUTE, version).await? {
            break error;
        }
    };
    assert!(
        matches!(unanswered, CdpError::BrowserCrashed { .. }),
        "{unanswered:?}"
    );
    within(MINUTE, browser.chrome()?.child.wait()).await??;
    browser.profile.kill_what_an_exited_chrome_left()
}

#[tokio::test]
async fn f12_a_crashed_tab_ends_its_calls_with_target_crashed() -> Outcome {
    let browser = Browser::start().await?;
    let tab = browser.open_tab(None).await?;
    let neighbour = browser.open_tab(None).await?;
    let crash = async {
        let crash = failure(browser.client.call(Some(&tab.session), &Crash {})).await?;
        assert_eq!(crash, CdpError::TargetCrashed);
        Ok(())
    };
    let ended = browser
        .how_a_pending_call_ends(
            &tab.session,
            &tab.forever(),
            crash,
            "Inspector.targetCrashed",
        )
        .await?;
    assert_eq!(ended, CdpError::TargetCrashed);
    let later = Evaluate::new(tab.world, "6 * 7");
    let later = failure(browser.client.call(Some(&tab.session), &later)).await?;
    assert_eq!(later, CdpError::TargetCrashed);
    assert_eq!(browser.read(&neighbour, "6 * 7").await?, json!(42));
    Ok(())
}

#[tokio::test]
async fn f12_a_closed_tab_ends_its_calls_with_target_detached() -> Outcome {
    let browser = Browser::start().await?;
    let tab = browser.open_tab(None).await?;
    let neighbour = browser.open_tab(None).await?;
    let close = async {
        let target_id = tab.target.clone();
        browser.ask(None, &CloseTarget { target_id }).await?;
        Ok(())
    };
    let ended = browser
        .how_a_pending_call_ends(
            &tab.session,
            &tab.forever(),
            close,
            "Target.targetDestroyed",
        )
        .await?;
    assert_eq!(ended, CdpError::TargetDetached);
    let later = Evaluate::new(tab.world, "6 * 7");
    let later = failure(browser.client.call(Some(&tab.session), &later)).await?;
    assert_eq!(later, CdpError::TargetDetached);
    assert_eq!(browser.read(&neighbour, "6 * 7").await?, json!(42));
    Ok(())
}

#[tokio::test]
async fn f12_a_detached_tab_ends_its_calls_with_target_detached() -> Outcome {
    let browser = Browser::start().await?;
    let tab = browser.open_tab(None).await?;
    let neighbour = browser.open_tab(None).await?;
    let detach = async {
        let session_id = &tab.session;
        browser.ask(None, &Detach { session_id }).await?;
        Ok(())
    };
    let ended = browser
        .how_a_pending_call_ends(
            &tab.session,
            &tab.forever(),
            detach,
            "Target.detachedFromTarget",
        )
        .await?;
    assert_eq!(ended, CdpError::TargetDetached);
    assert_eq!(browser.read(&neighbour, "6 * 7").await?, json!(42));
    Ok(())
}

#[tokio::test]
async fn a_disposed_browser_context_takes_its_tabs_with_it() -> Outcome {
    let browser = Browser::start().await?;
    let context = browser.ask(None, &CreateBrowserContext {}).await?;
    let context = context.browser_context_id;
    let tab = browser.open_tab(Some(context.clone())).await?;
    let neighbour = browser.open_tab(None).await?;
    let dispose = async {
        let browser_context_id = context;
        let dispose = DisposeBrowserContext { browser_context_id };
        browser.ask(None, &dispose).await?;
        Ok(())
    };
    let ended = browser
        .how_a_pending_call_ends(
            &tab.session,
            &tab.forever(),
            dispose,
            "Target.targetDestroyed",
        )
        .await?;
    assert_eq!(ended, CdpError::TargetDetached);
    assert_eq!(browser.read(&neighbour, "6 * 7").await?, json!(42));
    Ok(())
}

async fn open_worker(
    browser: &Browser,
    events: &mut Receiver<Event>,
    parent: &SessionId,
) -> Result<SessionId, Failure> {
    let auto_attach = SetAutoAttach::new(false);
    browser.ask(Some(parent), &auto_attach).await?;
    let worker = heard(events, |event: &AttachedToTarget| {
        event.target_info.kind == "worker"
    });
    Ok(worker.await?.session_id)
}

#[tokio::test]
async fn a_worker_that_stops_ends_its_calls_with_target_detached() -> Outcome {
    let browser = Browser::start().await?;
    let mut events = browser.client.events()?;
    let tab = browser.open_tab(None).await?;
    let start = "globalThis.worker = new Worker(URL.createObjectURL(new Blob([]))); 1";
    assert_eq!(browser.read(&tab, start).await?, json!(1));
    let worker = open_worker(&browser, &mut events, &tab.session).await?;
    let terminate = async {
        browser.read(&tab, "worker.terminate()").await?;
        Ok(())
    };
    let ended = browser
        .how_a_pending_call_ends(
            &worker,
            &EVALUATE_IN_A_WORKER,
            terminate,
            "Target.detachedFromTarget",
        )
        .await?;
    assert_eq!(ended, CdpError::TargetDetached);
    Ok(())
}

#[tokio::test]
async fn a_detached_tab_ends_the_calls_of_the_sessions_below_it() -> Outcome {
    let browser = Browser::start().await?;
    let mut events = browser.client.events()?;
    let tab = browser.open_tab(None).await?;
    let start = "const empty = 'URL.createObjectURL(new Blob([]))';
        const nested = new Blob([`globalThis.worker = new Worker(${empty})`]);
        globalThis.worker = new Worker(URL.createObjectURL(nested)); 1";
    assert_eq!(browser.read(&tab, start).await?, json!(1));
    let worker = open_worker(&browser, &mut events, &tab.session).await?;
    let nested = open_worker(&browser, &mut events, &worker).await?;
    let detach = async {
        let session_id = &tab.session;
        browser.ask(None, &Detach { session_id }).await?;
        Ok(())
    };
    let ended = browser
        .how_a_pending_call_ends(
            &nested,
            &EVALUATE_IN_A_WORKER,
            detach,
            "Target.detachedFromTarget",
        )
        .await?;
    assert_eq!(ended, CdpError::TargetDetached);
    Ok(())
}

#[tokio::test]
async fn a_denied_method_never_reaches_chrome() -> Outcome {
    let browser = Browser::start().await?;
    let mut events = browser.client.events()?;
    let tab = browser.open_tab(None).await?;
    let denied = browser.client.call(Some(&tab.session), &EnableRuntime {});
    assert_eq!(
        failure(denied).await?,
        CdpError::Denied {
            method: "Runtime.enable"
        }
    );
    assert_eq!(browser.read(&tab, "6 * 7").await?, json!(42));
    let mut methods = Vec::new();
    while let Ok(event) = events.try_recv() {
        methods.push(event.method);
    }
    assert!(methods.contains(&"Target.attachedToTarget".to_string()));
    assert!(
        !methods.iter().any(|method| method.starts_with("Runtime.")),
        "{methods:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_target_that_appears_and_goes_is_seen_twice_and_refuses_a_session() -> Outcome {
    let browser = Browser::start().await?;
    let mut events = browser.client.events()?;
    let create = CreateTarget::new("about:blank", None);
    let target_id = browser.ask(None, &create).await?.target_id;
    let close = CloseTarget {
        target_id: target_id.clone(),
    };
    browser.ask(None, &close).await?;
    heard(&mut events, |event: &TargetCreated| {
        event.target_info.target_id == target_id
    })
    .await?;
    heard(&mut events, |event: &TargetDestroyed| {
        event.target_id == target_id
    })
    .await?;
    let attach = AttachToTarget::new(target_id);
    let attached = failure(browser.client.call(None, &attach)).await?;
    assert!(
        matches!(&attached, CdpError::Refused { method: "Target.attachToTarget", message, .. }
            if message == "No target with given id found"),
        "{attached:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_launch_of_a_missing_chrome_fails_with_the_shells_exit_code() -> Outcome {
    let (profile, stderr) = Profile::new()?;
    let missing = profile.folder.join("no such Chrome");
    let launched = within(MINUTE, launch(&missing, &profile.flags(), stderr)).await?;
    let Err(LaunchError::Exited(status)) = launched else {
        return Err("a missing Chrome started".into());
    };
    assert!(matches!(status.code(), Some(126 | 127)), "{status}");
    let log = profile.wait_until_every_process_is_gone()?;
    assert!(log.contains("no such Chrome"), "{log}");
    fs::remove_dir_all(&profile.folder)?;
    Ok(())
}

#[tokio::test]
async fn a_program_that_never_answers_is_killed_when_its_caller_gives_up() -> Outcome {
    let (profile, stderr) = Profile::new()?;
    let silent = profile.folder.join("silent");
    fs::write(&silent, "#!/bin/sh\nexec tail -f /dev/null\n")?;
    fs::set_permissions(&silent, fs::Permissions::from_mode(0o700))?;
    let launched = within(AT_ONCE, launch(&silent, &profile.flags(), stderr)).await;
    assert!(launched.is_err());
    profile.wait_until_every_process_is_gone()?;
    fs::remove_dir_all(&profile.folder)?;
    Ok(())
}

#[tokio::test]
async fn a_chrome_that_ends_is_seen_at_once_while_a_helper_it_started_lives_on() -> Outcome {
    let (profile, stderr) = Profile::new()?;
    let program = profile.folder.join("leaves a helper");
    let helper = profile.folder.join("helper");
    let script = format!(
        "#!/bin/sh\ntail -f /dev/null 3<&- 4>&- &\necho $! > '{}'\nexit 3\n",
        helper.display()
    );
    fs::write(&program, script)?;
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700))?;
    let launched = within(MINUTE, launch(&program, &profile.flags(), stderr)).await;
    let helper = fs::read_to_string(&helper)?;
    let killed = process::Command::new("kill").arg(helper.trim()).status()?;
    assert!(killed.success(), "the helper had ended: {killed}");
    let Err(LaunchError::Exited(status)) = launched? else {
        return Err("a program that exits started".into());
    };
    assert_eq!(status.code(), Some(3));
    profile.wait_until_every_process_is_gone()?;
    fs::remove_dir_all(&profile.folder)?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 14)]
async fn no_chrome_inherits_the_pipe_of_a_chrome_that_starts_at_the_same_time() -> Outcome {
    let (profile, stderr) = Profile::new()?;
    let program = profile.folder.join("lists its open files");
    fs::write(&program, "#!/bin/sh\nexec ls /dev/fd >&2\n")?;
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700))?;
    let first = profile.folder.join("alone");
    let log = File::create(&first)?.into();
    let launched = within(MINUTE, launch(&program, ["--test"], log)).await?;
    assert!(matches!(launched, Err(LaunchError::Exited(_))));
    let alone = fs::read_to_string(&first)?;
    assert!(!alone.is_empty());

    for _ in 0..20 {
        let mut together = JoinSet::new();
        for number in 0..20 {
            let program = program.clone();
            let log = profile.folder.join(number.to_string());
            together.spawn(async move {
                let stderr = File::create(&log)?.into();
                let launched = within(MINUTE, launch(&program, ["--test"], stderr)).await;
                let failed = launched
                    .map_err(|late| io::Error::other(late.to_string()))?
                    .err();
                assert!(matches!(failed, Some(LaunchError::Exited(_))), "{failed:?}");
                fs::read_to_string(&log)
            });
        }
        for open_files in together.join_all().await {
            assert_eq!(open_files?.lines().count(), alone.lines().count());
        }
    }
    drop(stderr);
    fs::remove_dir_all(&profile.folder)?;
    Ok(())
}

#[test]
fn every_launch_failure_reads_as_its_code_and_its_details() {
    let silent = CdpError::TargetCrashed;
    for (failure, text) in [
        (
            LaunchError::NotStarted(io::Error::other("why")),
            "not_started: why",
        ),
        (
            LaunchError::Exited(ExitStatus::from_raw(21 << 8)),
            "exited: exit status: 21",
        ),
        (LaunchError::NoAnswer(silent), "no_answer: target_crashed"),
    ] {
        assert_eq!(failure.to_string(), text);
    }
}
