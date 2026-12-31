use std::fs::{File, Permissions};
use std::io::{self, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use findsyoujobs_core::browser::{
    BrowserError, Host, Jar, MousePath, Page, PageError, Tab, TypingPlan, installed_at,
};
use findsyoujobs_core::clock::{Clock, Deadline};
use tempfile::TempDir;

use crate::crash_handler::end_crash_handlers;
use crate::site::Site;
use crate::waits::{Failure, MINUTE, within};

pub type Outcome = Result<(), Failure>;

/// A host on a data folder of its own. When it drops, it proves that every Chrome process is gone:
/// each one holds a log open, and a log ends when the last of them does.
pub struct Rig {
    host: Option<Host>,
    logs: Vec<Log>,
    pub site: Site,
    pub data: TempDir,
}

struct Log {
    path: PathBuf,
    held_open: Option<File>,
    ended: Receiver<io::Result<String>>,
}

impl Log {
    fn new(path: &Path) -> Result<Self, Failure> {
        let made = Command::new("mkfifo").arg(path).status()?;
        assert!(made.success(), "mkfifo: {made}");
        let held_open = File::options().read(true).write(true).open(path)?;
        let mut read = File::open(path)?;
        let (sender, ended) = mpsc::channel();
        thread::spawn(move || {
            let mut log = String::new();
            sender.send(read.read_to_string(&mut log).map(|_| log))
        });
        Ok(Self {
            path: path.to_owned(),
            held_open: Some(held_open),
            ended,
        })
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "the wait is on the end of the last process, and a process that stays fails the test instead of hanging it"
    )]
    fn wait_until_every_process_is_gone(&mut self) -> Result<String, Failure> {
        end_crash_handlers(&self.path)?;
        drop(self.held_open.take());
        Ok(self.ended.recv_timeout(MINUTE)??)
    }
}

/// On Linux, the program that `/usr/bin/google-chrome` starts. That script sends Chrome's log through `cat`,
/// which a kill of the group ends too, so its log can end while a Chrome process still runs.
fn chrome_itself() -> Vec<PathBuf> {
    if cfg!(target_os = "linux") {
        vec!["/opt/google/chrome/chrome".into()]
    } else {
        installed_at()
    }
}

impl Rig {
    /// The app's clock stands still, so none of its deadlines ends work that a busy computer does
    /// slowly.
    pub async fn start() -> Result<Self, Failure> {
        Self::with_clock(Clock::seam(0, 0).0).await
    }

    pub async fn with_clock(clock: Clock) -> Result<Self, Failure> {
        let data = TempDir::with_prefix("findsyoujobs-host-test-")?;
        Self::of(chrome_itself(), data, clock).await
    }

    /// Its Chrome takes the certificate of any server.
    pub async fn trusting_any_server() -> Result<Self, Failure> {
        let data = TempDir::with_prefix("findsyoujobs-host-test-")?;
        let mut chromes = chrome_itself().into_iter();
        let chrome = chromes.find(|chrome| chrome.exists());
        let chrome = chrome.ok_or("this computer has no Chrome")?;
        let trusting = data.path().join("trusting-chrome");
        let script = format!(
            "#!/bin/sh\nexec '{}' \"$@\" --ignore-certificate-errors\n",
            chrome.display()
        );
        std::fs::write(&trusting, script)?;
        std::fs::set_permissions(&trusting, Permissions::from_mode(0o755))?;
        Self::of(vec![trusting], data, Clock::seam(0, 0).0).await
    }

    async fn of(chrome: Vec<PathBuf>, data: TempDir, clock: Clock) -> Result<Self, Failure> {
        let logs = ["chrome.log", "chrome-pdf.log"].map(|name| Log::new(&data.path().join(name)));
        Ok(Self {
            host: Some(Host::new(chrome, data.path(), Arc::new(clock))),
            logs: logs.into_iter().collect::<Result<_, _>>()?,
            site: Site::start().await?,
            data,
        })
    }

    pub fn host(&self) -> Result<&Host, Failure> {
        self.host.as_ref().ok_or("the host is gone".into())
    }

    pub async fn at(&self, jar: Jar, path: &str) -> Result<Tab, Failure> {
        let tab = within(MINUTE, self.host()?.open(jar)).await??;
        let url = self.site.url(path);
        let load = |page: Page| async move { page.navigate(&url).await };
        within(MINUTE, tab.run(Deadline::PAGE_LOAD, load)).await??;
        Ok(tab)
    }

    /// Waits for the last process of each Chrome that ended, while the host stays.
    pub async fn every_chrome_is_gone(&mut self) -> Result<(), Failure> {
        let logs = std::mem::take(&mut self.logs);
        let gone = tokio::task::spawn_blocking(move || {
            logs.into_iter().try_for_each(|mut log| {
                let gone = log.wait_until_every_process_is_gone();
                gone.map(drop).map_err(|error| error.to_string())
            })
        });
        Ok(gone.await??)
    }

    /// The process ids of the Chromes this test program started on the rig's profile named `name`.
    pub fn chromes(&self, name: &str) -> Result<Vec<String>, Failure> {
        let me = std::process::id().to_string();
        self.processes(name, |parent, _| parent == me)
    }

    /// The process ids of the helpers that hold the cookies and the connections of the profile named `name`.
    pub fn network_services(&self, name: &str) -> Result<Vec<String>, Failure> {
        self.processes(name, |_, command| {
            command.contains("=network.mojom.NetworkService ")
        })
    }

    fn processes(
        &self,
        name: &str,
        is_one: impl Fn(&str, &str) -> bool,
    ) -> Result<Vec<String>, Failure> {
        let listed = Command::new("ps")
            .args(["-axww", "-o", "pid=,ppid=,command="])
            .output()?;
        let folder = format!("--user-data-dir={} ", self.data.path().join(name).display());
        let listed = String::from_utf8(listed.stdout)?;
        let ours = listed.lines().filter(|line| line.contains(&folder));
        let ids = ours.filter_map(|line| {
            let mut fields = line.split_whitespace();
            let (id, parent) = (fields.next()?, fields.next()?);
            is_one(parent, line).then(|| id.to_owned())
        });
        Ok(ids.collect())
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        drop(self.host.take());
        for log in &mut self.logs {
            let gone = log.wait_until_every_process_is_gone();
            if !thread::panicking() {
                assert!(gone.is_ok(), "a Chrome process outlived its test: {gone:?}");
            }
        }
    }
}

/// Runs `action` with the app's own deadline. An error is printed at once, because the rig's own
/// failure to end Chrome would hide it.
pub async fn act<T, F>(tab: &Tab, action: impl FnOnce(Page) -> F) -> Result<T, Failure>
where
    F: Future<Output = Result<T, PageError>>,
{
    let done = within(MINUTE, tab.run(Deadline::PAGE_ACTION, action)).await?;
    Ok(done.inspect_err(|error| eprintln!("the act failed: {error:?}"))?)
}

pub async fn refused<T>(
    act: impl Future<Output = Result<T, BrowserError>>,
) -> Result<BrowserError, Failure> {
    let ended = within(MINUTE, act).await?;
    ended.err().ok_or("the act succeeded".into())
}

pub async fn read(tab: &Tab, expression: &str) -> Result<serde_json::Value, Failure> {
    act(tab, |page| async move { page.read(expression).await }).await
}

pub async fn click(tab: &Tab, selector: &str) -> Outcome {
    let click = |page: Page| async move {
        let node = page.find(selector).await?;
        page.click(&node, &path()).await
    };
    act(tab, click).await.map(drop)
}

pub fn path() -> MousePath {
    MousePath::straight(4, Duration::from_millis(5))
}

pub fn typed(text: &str) -> TypingPlan {
    TypingPlan::even(text, Duration::from_millis(5))
}
