use std::ffi::OsStr;
use std::fmt;
use std::io;
use std::path::Path;
use std::process::{ExitStatus, Stdio};

use tokio::process::Child;

use crate::client::Client;
use crate::commands::target::SetDiscoverTargets;
use crate::error::CdpError;

/// A running Chrome. Dropping it kills Chrome.
pub struct Chrome {
    pub client: Client,
    pub child: Child,
}

/// Why Chrome did not start.
#[derive(Debug)]
pub enum LaunchError {
    /// The operating system refused the pipes or the process.
    NotStarted(io::Error),
    /// The process ended before Chrome's first answer. 126 and 127 are the shell's codes for a missing Chrome.
    Exited(ExitStatus),
    /// Chrome's first answer is not one the client can use, and Chrome is killed.
    NoAnswer(CdpError),
}

impl fmt::Display for LaunchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotStarted(error) => write!(formatter, "not_started: {error}"),
            Self::Exited(status) => write!(formatter, "exited: {status}"),
            Self::NoAnswer(error) => write!(formatter, "no_answer: {error}"),
        }
    }
}

impl std::error::Error for LaunchError {}

/// Starts the Chrome at `chrome` with `flags` and a CDP pipe, and turns target discovery on.
///
/// On Windows it fails with [`LaunchError::NotStarted`], because the app has no pipe there yet.
///
/// It ends when Chrome answers or exits, so the caller bounds it with a deadline of its own. Dropping
/// it at that deadline kills Chrome.
///
/// `stderr` receives what the shell and every Chrome process log. Launches take turns, because macOS
/// makes a pipe first and hides it from child processes after. A Chrome that started in between would
/// hold another Chrome's pipe open, and the app would not see that Chrome crash.
pub async fn launch(
    chrome: &Path,
    flags: impl IntoIterator<Item = impl AsRef<OsStr>>,
    stderr: Stdio,
) -> Result<Chrome, LaunchError> {
    let (mut child, reads, writes) =
        pipe::spawn(chrome, flags, stderr).map_err(LaunchError::NotStarted)?;
    let client = Client::start(reads, writes);
    let discover = SetDiscoverTargets { discover: true };
    match client.call(None, &discover).await {
        Ok(_) => Ok(Chrome { client, child }),
        Err(CdpError::BrowserCrashed { .. }) => {
            let status = child.wait().await.map_err(LaunchError::NotStarted)?;
            Err(LaunchError::Exited(status))
        }
        Err(error) => Err(LaunchError::NoAnswer(error)),
    }
}

#[cfg(windows)]
mod pipe {
    use std::ffi::OsStr;
    use std::io;
    use std::path::Path;
    use std::process::Stdio;

    use tokio::io::{Empty, Sink};
    use tokio::process::Child;

    pub(super) fn spawn(
        _chrome: &Path,
        _flags: impl IntoIterator<Item = impl AsRef<OsStr>>,
        _stderr: Stdio,
    ) -> io::Result<(Child, Empty, Sink)> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "the app has no pipe to Chrome on Windows yet, by the step 9 plan's P9.1b",
        ))
    }
}

#[cfg(unix)]
mod pipe {
    use std::ffi::OsStr;
    use std::io;
    use std::path::Path;
    use std::process::Stdio;
    use std::sync::{Mutex, PoisonError};

    use tokio::net::unix::pipe::{Receiver, Sender};
    use tokio::process::{Child, Command};

    const HAND_OVER_THE_PIPE: &str = r#"exec "$0" "$@" 3<&0 4>&1 </dev/null >/dev/null"#;

    static LAUNCH: Mutex<()> = Mutex::new(());

    pub(super) fn spawn(
        chrome: &Path,
        flags: impl IntoIterator<Item = impl AsRef<OsStr>>,
        stderr: Stdio,
    ) -> io::Result<(Child, Receiver, Sender)> {
        let _my_turn = LAUNCH.lock().unwrap_or_else(PoisonError::into_inner);
        let (chrome_reads, app_writes) = io::pipe()?;
        let (app_reads, chrome_writes) = io::pipe()?;
        let child = Command::new("/bin/sh")
            .args(["-c", HAND_OVER_THE_PIPE])
            .arg(chrome)
            .arg("--remote-debugging-pipe")
            .args(flags)
            .stdin(chrome_reads)
            .stdout(chrome_writes)
            .stderr(stderr)
            .kill_on_drop(true)
            .spawn()?;
        Ok((
            child,
            Receiver::from_owned_fd(app_reads.into())?,
            Sender::from_owned_fd(app_writes.into())?,
        ))
    }
}
