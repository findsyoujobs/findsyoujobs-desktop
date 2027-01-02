//! A real Chrome with a profile of its own, and the proof that every process of it is gone.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use findsyoujobs_cdp::{Chrome, LaunchError};

use super::chrome_log::Log;
use super::waits::{Failure, MINUTE, within};

/// On Linux this is the program that `/usr/bin/google-chrome` starts. That script sends Chrome's log through
/// `cat`, which a kill of the group ends too, so its log can end while a Chrome process still runs.
pub const CHROME: &str = if cfg!(target_os = "macos") {
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
} else {
    "/opt/google/chrome/chrome"
};

/// How long the app waits too, before it starts a second Chrome.
const STANDS_STILL: Duration = Duration::from_secs(15);

/// A Chrome that answers, and its profile. 2 of 12,482 starts of Chrome on a Mac stood still for good, so this ends
/// such a Chrome and starts 1 more, as the app does.
pub async fn started() -> Result<(Profile, Chrome), Failure> {
    let program = Path::new(CHROME);
    let (profile, stderr) = Profile::new()?;
    let flags = profile.flags();
    if let Ok(chrome) = within(STANDS_STILL, launch(program, &flags, stderr)).await {
        return Ok((profile, chrome?));
    }
    profile.log.wait_until_every_process_is_gone()?;
    fs::remove_dir_all(&profile.folder)?;
    let (profile, stderr) = Profile::new()?;
    let flags = profile.flags();
    let chrome = within(MINUTE, launch(program, &flags, stderr)).await??;
    Ok((profile, chrome))
}

/// Starts `program` and returns once it answers.
pub async fn launch(
    program: &Path,
    flags: impl IntoIterator<Item = impl AsRef<OsStr>>,
    stderr: Stdio,
) -> Result<Chrome, LaunchError> {
    let mut chrome = Chrome::start(program, flags, stderr)?;
    chrome.answers().await?;
    Ok(chrome)
}

pub struct Profile {
    pub folder: PathBuf,
    pub log: Log,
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
        let (log, write) = Log::new(&folder.join("stderr"))?;
        Ok((Self { folder, log }, write.into()))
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
}
