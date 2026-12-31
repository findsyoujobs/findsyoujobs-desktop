use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Weak};

use findsyoujobs_cdp::commands::browser::{Close, GetVersion, SetDownloadBehavior, Version};
use findsyoujobs_cdp::{Chrome, Client, LaunchError, launch};
use tokio::process::Child;
use tokio::sync::{Mutex, watch};

use super::BrowserError;
use super::held_back::Gate;
use crate::clock::{Clock, Deadline, TimedOut};

const PROFILE_IN_USE: i32 = 21;
const NOT_FOUND_OR_NOT_A_PROGRAM: [i32; 2] = [126, 127];
/// On macOS a Chrome links a copy of its program into a temporary folder and runs there. While 1 Chrome
/// removes its copy, another that starts can abort with "Library not loaded", the candidate's own too.
const NO_COPY_OF_ITSELF: &str = "--disable-features=MacAppCodeSignClone";
/// A picture of the whole page takes its scroll bar away, and the bar comes back at the next change on the
/// page, such as a mouse press. The page's text breaks anew then, and what was under the mouse moves.
const SAME_LAYOUT_AFTER_A_PICTURE: &str = "--hide-scrollbars";
/// The candidate's keychain, and Google's updater, which Chrome starts 19 s after its own start and
/// which outlives it, stay out of a build for tests.
const LEAVES_THE_COMPUTER_ALONE: [&str; 2] = ["--use-mock-keychain", "--disable-updater-scheduler"];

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
    clock: Arc<Clock>,
    running: Mutex<Option<Arc<Running>>>,
}

/// A Chrome that answered.
pub(super) struct Running {
    pub client: Client,
    pub version: String,
    pub gate: Arc<Gate>,
    child: Mutex<Child>,
    tabs: watch::Sender<usize>,
}

/// Keeps a Chrome open for as long as a tab needs it.
pub(super) struct InUse(pub Arc<Running>);

impl InUse {
    pub fn new(running: &Arc<Running>) -> Self {
        running.tabs.send_modify(|tabs| *tabs += 1);
        Self(Arc::clone(running))
    }
}

impl Drop for InUse {
    fn drop(&mut self) {
        self.0.tabs.send_modify(|tabs| *tabs -= 1);
    }
}

impl Running {
    /// Kills Chrome, and returns once its process is gone.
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
}

impl Profile {
    pub fn new(chromes: Vec<PathBuf>, data_dir: &Path, name: &str, clock: Arc<Clock>) -> Self {
        Self {
            chromes,
            folder: data_dir.join(name),
            log: data_dir.join(format!("{name}.log")),
            clock,
            running: Mutex::default(),
        }
    }

    /// The profile's Chrome, started when it does not run.
    pub async fn use_chrome(self: &Arc<Self>) -> Result<InUse, BrowserError> {
        let mut running = self.running.lock().await;
        if let Some(running) = running.as_ref().filter(|running| running.client.is_open()) {
            return Ok(InUse::new(running));
        }
        let started = Arc::new(self.start().await?);
        let in_use = InUse::new(&started);
        tokio::spawn(close_when_idle(
            Arc::downgrade(self),
            Arc::downgrade(&started),
            started.tabs.subscribe(),
            Arc::clone(&self.clock),
        ));
        *running = Some(started);
        Ok(in_use)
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

    async fn start(&self) -> Result<Running, BrowserError> {
        let chrome = self.installed()?;
        let log = self.empty_log().map_err(|error| failed(&error))?;
        let start = async {
            let Chrome { client, child } = launch(chrome, self.flags(), log).await?;
            let refuse = SetDownloadBehavior::refuse(None);
            let refused = client.call(None, &refuse).await;
            refused.map_err(LaunchError::NoAnswer)?;
            let version = client.call(None, &GetVersion {}).await;
            let Version { product, .. } = version.map_err(LaunchError::NoAnswer)?;
            Ok(Running {
                client,
                version: product.split('/').next_back().unwrap_or_default().into(),
                gate: Arc::default(),
                child: Mutex::new(child),
                tabs: watch::Sender::new(0),
            })
        };
        match self.clock.within(Deadline::BROWSER_LAUNCH, start).await {
            Ok(started) => started.map_err(|error| self.why_no_start(&error)),
            Err(_) => Err(BrowserError::Deadline),
        }
    }

    fn flags(&self) -> Vec<String> {
        let mut flags = vec![
            "--headless".into(),
            format!("--user-data-dir={}", self.folder.display()),
            "--no-first-run".into(),
            "--no-default-browser-check".into(),
            "--disable-renderer-backgrounding".into(),
            SAME_LAYOUT_AFTER_A_PICTURE.into(),
            NO_COPY_OF_ITSELF.into(),
        ];
        if cfg!(any(debug_assertions, feature = "test-seams")) {
            flags.extend(LEAVES_THE_COMPUTER_ALONE.map(String::from));
        }
        flags.push("about:blank".into());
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
                    if let Err(TimedOut) = clock.within(Deadline::BROWSER_END, same.close()).await {
                        same.force_close().await;
                    }
                    eprintln!("Chrome closed after 5 minutes with no tab");
                    return;
                }
            }
        }
    }
}
