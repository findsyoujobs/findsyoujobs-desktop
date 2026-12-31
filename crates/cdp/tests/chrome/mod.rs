//! A real Chrome with a profile of its own, and the proof that every process of it is gone.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::{self, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread;

use super::crash_handler::end_crash_handlers;
use super::waits::{Failure, MINUTE};

/// On Linux this is the program that `/usr/bin/google-chrome` starts. That script sends Chrome's log through
/// `cat`, which a kill of the group ends too, so its log can end while a Chrome process still runs.
pub const CHROME: &str = if cfg!(target_os = "macos") {
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
} else {
    "/opt/google/chrome/chrome"
};

pub struct Profile {
    pub folder: PathBuf,
    stderr_ended: mpsc::Receiver<io::Result<String>>,
}

impl Profile {
    pub fn new() -> Result<(Self, Stdio), Failure> {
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

    /// Chrome starts Google's updater 19 s after its own start. The updater outlives Chrome and has its
    /// log open, so these tests turn it off.
    pub fn flags(&self) -> [String; 9] {
        [
            "--headless".into(),
            format!("--user-data-dir={}", self.folder.join("chrome").display()),
            "--no-first-run".into(),
            "--no-default-browser-check".into(),
            "--use-mock-keychain".into(),
            "--disable-renderer-backgrounding".into(),
            "--disable-features=MacAppCodeSignClone".into(),
            "--disable-updater-scheduler".into(),
            "about:blank".into(),
        ]
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "the wait is on the end of the last process, and a process that stays fails the test instead of hanging it"
    )]
    pub fn wait_until_every_process_is_gone(&self) -> Result<String, Failure> {
        end_crash_handlers(&self.folder.join("stderr"))?;
        Ok(self.stderr_ended.recv_timeout(MINUTE)??)
    }
}
