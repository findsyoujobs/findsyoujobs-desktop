use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, OnceLock, Weak};

use findsyoujobs_cdp::commands::browser::{Close, GetVersion, SetDownloadBehavior, Version};
use findsyoujobs_cdp::{Chrome, Client, LaunchError, Process};
use tokio::sync::{Mutex, MutexGuard, watch};

use super::held_back::{
    Gate, NO_CONNECTION_UNSEEN_BY_FETCH, REPORTS_UNSEEN_BY_FETCH, UNSEEN_BY_FETCH,
    WEB_SOCKETS_GO_NOWHERE,
};
use super::{BrowserError, Identity, Screen};
use crate::clock::{Clock, Deadline, TimedOut};

/// An older Chrome can draw a form without 1 of its rows, and then nobody sees the fields in that row (R9.9).
const OLDEST: [u32; 4] = [159, 0, 8154, 107];
const PROFILE_IN_USE: i32 = 21;
const NOT_FOUND_OR_NOT_A_PROGRAM: [i32; 2] = [126, 127];
/// The file in a profile's folder that says a site refused its headless Chrome. It goes when the profile does.
const REFUSED_HEADLESS: &str = "Refused Headless";
/// On macOS a Chrome links a copy of its program into a temporary folder and runs there. While 1 Chrome
/// removes its copy, another that starts can abort with "Library not loaded", the candidate's own too.
const COPY_OF_ITSELF: &str = "MacAppCodeSignClone";
/// A picture of the whole page takes its scroll bar away, and the bar comes back at the next change on the
/// page, such as a mouse press. The page's text breaks anew then, and what was under the mouse moves.
const SAME_LAYOUT_AFTER_A_PICTURE: &str = "--hide-scrollbars";
/// The candidate's keychain, and Google's updater, which Chrome starts 19 s after its own start and
/// which outlives it, stay out of a build for tests.
const LEAVES_THE_COMPUTER_ALONE: [&str; 2] = ["--use-mock-keychain", "--disable-updater-scheduler"];

/// The oldest version of Chrome that the app works with.
pub(super) fn oldest() -> String {
    OLDEST.map(|part| part.to_string()).join(".")
}

fn parts(version: &str) -> Option<[u32; 4]> {
    let parts = version.split('.').map(|part| part.parse().ok());
    parts.collect::<Option<Vec<u32>>>()?.try_into().ok()
}

/// Where Google's installer puts Chrome on this operating system, in the order the app looks.
pub fn installed_at() -> Vec<PathBuf> {
    let (folders, chrome): (Vec<PathBuf>, &str) = if cfg!(target_os = "macos") {
        (
            vec!["/Applications".into(), home().join("Applications")],
            "Google Chrome.app/Contents/MacOS/Google Chrome",
        )
    } else if cfg!(windows) {
        let named = ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"];
        let folders = named.iter().filter_map(std::env::var_os);
        (
            folders.map(PathBuf::from).collect(),
            "Google/Chrome/Application/chrome.exe",
        )
    } else {
        (
            vec!["/usr/bin".into(), "/opt/google/chrome".into()],
            "google-chrome",
        )
    };
    folders.iter().map(|folder| folder.join(chrome)).collect()
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
}

/// 1 folder of cookies and settings, and the Chrome that runs on it.
pub(super) struct Profile {
    chromes: Vec<PathBuf>,
    folder: PathBuf,
    log: PathBuf,
    pub clock: Arc<Clock>,
    pub display: OnceLock<Screen>,
    running: Mutex<Option<Arc<Running>>>,
    /// Held by what may start a Chrome, so no tab opens while the profile changes its identity.
    admission: Mutex<()>,
}

/// A Chrome that answered.
pub(super) struct Running {
    pub client: Client,
    pub version: String,
    pub gate: Option<Arc<Gate>>,
    pub identity: Identity,
    user_agent: String,
    child: Mutex<Process>,
    tabs: watch::Sender<usize>,
    /// How many tabs are open in it. The app gives a Chrome up that opens no tab, and then this is `None` for good.
    open: watch::Sender<Option<usize>>,
}

/// A tab that opened, until it drops.
pub(super) struct Open(Arc<Running>);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.open.send_modify(|open| {
            if let Some(open) = open {
                *open -= 1;
            }
        });
    }
}

/// A Chrome that stays open for as long as a tab needs it.
pub(super) struct InUse(
    pub Arc<Running>,
    #[expect(dead_code, reason = "it counts")] Busy,
);

impl InUse {
    pub fn new(running: &Arc<Running>) -> Self {
        Self(Arc::clone(running), running.busy())
    }
}

/// Counts as an open tab until it drops.
pub(super) struct Busy(watch::Sender<usize>);

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.send_modify(|tabs| *tabs -= 1);
    }
}

impl Running {
    pub fn busy(&self) -> Busy {
        self.tabs.send_modify(|tabs| *tabs += 1);
        Busy(self.tabs.clone())
    }

    /// Counts a tab that opened. A Chrome that the app gave up meanwhile gets none.
    pub fn opened(self: &Arc<Self>) -> Option<Open> {
        let is_counted = self.open.send_if_modified(|open| {
            if let Some(open) = open {
                *open += 1;
            }
            open.is_some()
        });
        is_counted.then(|| Open(Arc::clone(self)))
    }

    pub fn is_given_up(&self) -> bool {
        self.open.borrow().is_none()
    }

    fn can_load_a_page(&self, is_test_run: bool) -> bool {
        let is_fit = match &self.gate {
            Some(gate) => is_test_run && !gate.has_written(),
            None => !is_test_run,
        };
        is_fit && self.client.is_open()
    }

    /// Kills Chrome and its helpers, and returns once Chrome's own process is gone.
    pub async fn kill(&self) {
        if let Err(error) = self.child.lock().await.kill().await {
            eprintln!("Chrome ended before the app killed it: {error}");
        }
    }

    pub async fn answers(&self, clock: &Clock) -> bool {
        let version = self.client.call(None, &GetVersion {});
        matches!(
            clock.within(Deadline::BROWSER_END, version).await,
            Ok(Ok(_))
        )
    }

    /// Asks Chrome to close, and returns once its process is gone.
    async fn close(&self) {
        if let Err(error) = self.client.call(None, &Close {}).await {
            eprintln!("Chrome did not answer the app's close: {error}");
        }
        if let Err(error) = self.child.lock().await.wait().await {
            eprintln!("the app cannot tell whether Chrome closed: {error}");
        }
    }

    async fn force_close(&self) {
        eprintln!("close_forced: Chrome did not close in time, so the app killed it");
        self.kill().await;
    }

    async fn close_within(&self, clock: &Clock, deadline: Deadline) {
        if let Err(TimedOut) = clock.within(deadline, self.close()).await {
            self.force_close().await;
        }
    }
}

impl Profile {
    pub fn new(chromes: Vec<PathBuf>, data_dir: &Path, name: &str, clock: Arc<Clock>) -> Self {
        Self {
            chromes,
            folder: data_dir.join(name),
            log: data_dir.join(format!("{name}.log")),
            clock,
            display: OnceLock::new(),
            running: Mutex::default(),
            admission: Mutex::default(),
        }
    }

    /// The profile's Chrome, started when none runs that takes this tab.
    pub async fn use_chrome(self: &Arc<Self>, is_test_run: bool) -> Result<InUse, BrowserError> {
        let _admitted = self.admission.lock().await;
        let running = self.running.lock().await;
        let fit = running
            .as_ref()
            .filter(|running| running.can_load_a_page(is_test_run));
        if let Some(fit) = fit {
            return Ok(InUse::new(fit));
        }
        drop(running);
        let mut running = self.closed_after_its_tabs().await?;
        let started = self.start(self.identity()?, is_test_run).await?;
        Ok(self.keep(started, &mut running))
    }

    /// Ends the profile's Chrome if it is `stuck`, which opened no tab in time. One that has an open tab stays.
    pub async fn give_up(&self, stuck: &Arc<Running>) {
        let mut running = self.running.lock().await;
        let is_stuck = |now: &mut Arc<Running>| Arc::ptr_eq(now, stuck);
        let has_no_tab = |open: &mut Option<usize>| open.take_if(|open| *open == 0).is_some();
        let gives_up =
            |now: &mut Arc<Running>| is_stuck(now) && now.open.send_if_modified(has_no_tab);
        if let Some(stuck) = running.take_if(gives_up) {
            eprintln!("Chrome opened no tab in time, so the app ends it and starts 1 more");
            stuck
                .close_within(&self.clock, Deadline::BROWSER_QUIT)
                .await;
        }
    }

    /// Lets the open tabs finish and opens no other one, then starts Chrome again in this identity. The profile has it
    /// from then on.
    pub async fn set_identity(self: &Arc<Self>, identity: Identity) -> Result<(), BrowserError> {
        let _no_new_tab = self.admission.lock().await;
        if self.identity()? == identity {
            return Ok(());
        }
        let mut running = self.closed_after_its_tabs().await?;
        let started = self.start(identity, false).await?;
        let refused_headless = self.folder.join(REFUSED_HEADLESS);
        let written = match identity {
            Identity::Headless => fs::remove_file(refused_headless),
            Identity::Chrome => fs::write(refused_headless, ""),
        };
        written.map_err(|error| failed(&error))?;
        self.keep(started, &mut running);
        Ok(())
    }

    async fn closed_after_its_tabs(
        &self,
    ) -> Result<MutexGuard<'_, Option<Arc<Running>>>, BrowserError> {
        let is_open = |running: &Arc<Running>| running.client.is_open();
        let open = self.running.lock().await.clone().filter(is_open);
        if let Some(open) = open {
            let mut tabs = open.tabs.subscribe();
            let finished =
                async { while *tabs.borrow_and_update() > 0 && tabs.changed().await.is_ok() {} };
            let finished = self.clock.within(Deadline::TABS_CLOSED, finished).await;
            finished.map_err(|_| BrowserError::Deadline)?;
        }
        let mut running = self.running.lock().await;
        if let Some(old) = running.take().filter(is_open) {
            old.close_within(&self.clock, Deadline::BROWSER_QUIT).await;
        }
        Ok(running)
    }

    fn identity(&self) -> Result<Identity, BrowserError> {
        match self.folder.join(REFUSED_HEADLESS).try_exists() {
            Ok(true) => Ok(Identity::Chrome),
            Ok(false) => Ok(Identity::Headless),
            Err(error) => Err(failed(&error)),
        }
    }

    fn keep(self: &Arc<Self>, started: Running, running: &mut Option<Arc<Running>>) -> InUse {
        let started = Arc::new(started);
        let in_use = InUse::new(&started);
        tokio::spawn(close_when_idle(
            Arc::downgrade(self),
            Arc::downgrade(&started),
            started.tabs.subscribe(),
            Arc::clone(&self.clock),
        ));
        *running = Some(started);
        in_use
    }

    /// Closes its Chrome, and returns once that is gone. At the deadline it kills a Chrome that still runs.
    /// One that still starts ends once the app is gone, because its pipe ends then.
    pub async fn close(&self) {
        let mut chrome = None;
        let closed = async {
            chrome = self.running.lock().await.take();
            if let Some(running) = &chrome {
                running.close().await;
            }
        };
        let closed = self.clock.within(Deadline::BROWSER_QUIT, closed).await;
        if closed.is_ok() {
            return;
        }
        match chrome {
            Some(running) => running.force_close().await,
            None => eprintln!("Chrome did not start in time, so the app did not close it"),
        }
    }

    /// Chrome's program, at the first place that has 1.
    pub fn installed(&self) -> Result<&Path, BrowserError> {
        let found = self.chromes.iter().find(|chrome| chrome.is_file());
        found.map(PathBuf::as_path).ok_or_else(|| self.missing())
    }

    /// Starts Chrome. The user agent of the candidate's own Chrome is that of a headless one that visits no site, so an
    /// update of Chrome can't leave the app with an old one.
    async fn start(&self, identity: Identity, is_test_run: bool) -> Result<Running, BrowserError> {
        let is_first = is_test_run && identity == Identity::Headless;
        let headless = self
            .launch(Identity::Headless, Vec::new(), is_first)
            .await?;
        if identity == Identity::Headless {
            return Ok(headless);
        }
        headless
            .close_within(&self.clock, Deadline::BROWSER_QUIT)
            .await;
        let display = self.display.get().ok_or(BrowserError::IdentityNotApplied {
            reason: "the computer named no main display".to_owned(),
        })?;
        let user_agent = headless.user_agent.replace("HeadlessChrome", "Chrome");
        let flags = display.flags(&user_agent);
        let chrome = self.launch(identity, flags, is_test_run).await?;
        if chrome.user_agent != user_agent {
            chrome
                .close_within(&self.clock, Deadline::BROWSER_QUIT)
                .await;
            let reason = format!("Chrome says it is {}", chrome.user_agent);
            return Err(BrowserError::IdentityNotApplied { reason });
        }
        Ok(chrome)
    }

    async fn launch(
        &self,
        identity: Identity,
        mut flags: Vec<String>,
        is_test_run: bool,
    ) -> Result<Running, BrowserError> {
        let program = self.installed()?;
        let (mut features_off, mut off) = (vec![COPY_OF_ITSELF], Vec::new());
        if identity == Identity::Chrome {
            off.push("AutomationControlled");
        }
        if is_test_run {
            features_off.push(REPORTS_UNSEEN_BY_FETCH);
            off.extend(UNSEEN_BY_FETCH);
            flags.extend(WEB_SOCKETS_GO_NOWHERE.map(String::from));
        }
        flags.push(format!("--disable-features={}", features_off.join(",")));
        if !off.is_empty() {
            flags.push(format!("--disable-blink-features={}", off.join(",")));
        }
        let flags: Vec<String> = self.flags().into_iter().chain(flags).collect();
        let start = || {
            let log = self.empty_log().map_err(LaunchError::NotStarted)?;
            Chrome::start(program, &flags, log)
        };
        let launch = async {
            let mut chrome = start()?;
            let limit = Deadline::BROWSER_STANDS_STILL;
            let first = ready(&mut chrome, is_test_run);
            let (version, gate) = match self.clock.within(limit, first).await {
                Ok(ready) => ready?,
                Err(TimedOut) => {
                    eprintln!(
                        "Chrome stood still at its start, so the app ends it and starts 1 more"
                    );
                    chrome.child.kill().await.map_err(LaunchError::NotStarted)?;
                    chrome = start()?;
                    ready(&mut chrome, is_test_run).await?
                }
            };
            Ok(Running {
                client: chrome.client,
                version: version
                    .product
                    .split('/')
                    .next_back()
                    .unwrap_or_default()
                    .into(),
                gate,
                identity,
                user_agent: version.user_agent,
                child: Mutex::new(chrome.child),
                tabs: watch::Sender::new(0),
                open: watch::Sender::new(Some(0)),
            })
        };
        let began = self.clock.running();
        let launched = self.clock.within(Deadline::BROWSER_LAUNCH, launch).await;
        let no_answer = |TimedOut| BrowserError::NoAnswer {
            waited_ms: self.clock.running() - began,
        };
        let running = launched
            .map_err(no_answer)?
            .map_err(|error| self.why_no_start(&error))?;
        let version = running.version.clone();
        let refusal = match parts(&version) {
            Some(parts) if parts >= OLDEST => return Ok(running),
            Some(_) => BrowserError::TooOld { version },
            None => failed(&format!("Chrome says that its version is {version:?}")),
        };
        running
            .close_within(&self.clock, Deadline::BROWSER_QUIT)
            .await;
        Err(refusal)
    }

    fn flags(&self) -> Vec<String> {
        let mut flags = vec![
            "about:blank".into(),
            "--headless".into(),
            format!("--user-data-dir={}", self.folder.display()),
            "--no-first-run".into(),
            "--no-default-browser-check".into(),
            "--disable-renderer-backgrounding".into(),
            SAME_LAYOUT_AFTER_A_PICTURE.into(),
        ];
        if cfg!(any(debug_assertions, feature = "test-seams")) {
            flags.extend(LEAVES_THE_COMPUTER_ALONE.map(String::from));
        }
        flags
    }

    fn empty_log(&self) -> io::Result<Stdio> {
        fs::create_dir_all(&self.folder)?;
        Ok(File::create(&self.log)?.into())
    }

    fn missing(&self) -> BrowserError {
        BrowserError::Missing {
            looked_at: self.chromes.clone(),
        }
    }

    fn why_no_start(&self, error: &LaunchError) -> BrowserError {
        let code = match error {
            LaunchError::Exited(status) => status.code(),
            LaunchError::NotStarted(_) | LaunchError::NoAnswer(_) => None,
        };
        match code {
            Some(PROFILE_IN_USE) => BrowserError::ProfileInUse,
            Some(code) if NOT_FOUND_OR_NOT_A_PROGRAM.contains(&code) => self.missing(),
            _ => failed(&format!("{error}. {}", self.last_words())),
        }
    }

    fn last_words(&self) -> String {
        match fs::read(&self.log) {
            Ok(log) => {
                let log = String::from_utf8_lossy(&log);
                let last = log.lines().rfind(|line| !line.trim().is_empty());
                last.unwrap_or("Chrome logged nothing").into()
            }
            Err(error) => format!("Chrome's log cannot be read: {error}"),
        }
    }
}

/// Asks a Chrome that just started for all that the app needs before its first tab.
async fn ready(
    chrome: &mut Chrome,
    is_test_run: bool,
) -> Result<(Version, Option<Arc<Gate>>), LaunchError> {
    chrome.answers().await?;
    let client = &chrome.client;
    let refuse = SetDownloadBehavior::refuse(None);
    let refused = client.call(None, &refuse).await;
    refused.map_err(LaunchError::NoAnswer)?;
    let version = client.call(None, &GetVersion {}).await;
    let version = version.map_err(LaunchError::NoAnswer)?;
    let gate = match is_test_run {
        true => {
            client.run_first(NO_CONNECTION_UNSEEN_BY_FETCH);
            Some(Gate::of(client).await.map_err(LaunchError::NoAnswer)?)
        }
        false => None,
    };
    Ok((version, gate))
}

fn failed(reason: &impl ToString) -> BrowserError {
    BrowserError::LaunchFailed {
        reason: reason.to_string(),
    }
}

async fn close_when_idle(
    profile: Weak<Profile>,
    started: Weak<Running>,
    mut tabs: watch::Receiver<usize>,
    clock: Arc<Clock>,
) {
    while tabs.wait_for(|tabs| *tabs == 0).await.is_ok() {
        let used = async { tabs.wait_for(|tabs| *tabs > 0).await.map(drop) };
        match clock.within(Deadline::BROWSER_IDLE, used).await {
            Ok(Ok(())) => {}
            Ok(Err(_)) => return,
            Err(_) => {
                let (Some(profile), Some(started)) = (profile.upgrade(), started.upgrade()) else {
                    return;
                };
                let mut running = profile.running.lock().await;
                let idle = *started.tabs.borrow() == 0;
                if idle && let Some(same) = running.take_if(|now| Arc::ptr_eq(now, &started)) {
                    same.close_within(&clock, Deadline::BROWSER_END).await;
                    eprintln!("Chrome closed after 5 minutes with no tab");
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r9_9_a_version_has_4_numbers_and_an_older_one_is_lower() {
        for (version, is_new_enough) in [
            ("99.0.9999.999", false),
            ("159.0.8154.59", false),
            ("159.0.8154.106", false),
            ("159.0.8154.107", true),
            ("159.0.8154.113", true),
            ("159.0.8155.1", true),
            ("160.0.8101.0", true),
        ] {
            let parts = parts(version);
            assert_eq!(
                parts.map(|parts| parts >= OLDEST),
                Some(is_new_enough),
                "{version}"
            );
        }
        for unread in [
            "",
            "159",
            "159.0.8154",
            "159.0.8154.107.1",
            "159.0.8154.x",
            "-1.0.0.0",
        ] {
            assert_eq!(parts(unread), None, "{unread}");
        }
        assert_eq!(oldest(), "159.0.8154.107");
    }
}
