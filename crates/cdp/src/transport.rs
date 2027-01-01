use std::ffi::OsStr;
use std::fmt;
use std::io;
use std::path::Path;
use std::process::{ExitStatus, Stdio};

use tokio::process::Child;

use crate::client::Client;
use crate::commands::target::SetDiscoverTargets;
use crate::error::CdpError;

/// A Chrome that the app started. Dropping it kills Chrome and its helpers.
pub struct Chrome {
    pub client: Client,
    pub child: Process,
}

/// Chrome's own process, which leads the process group of its helpers. Dropping it kills them all.
///
/// A helper ends by itself once Chrome is gone, but on a busy Mac that took minutes.
pub struct Process(Child);

impl Process {
    /// Returns once Chrome's own process is gone.
    pub async fn wait(&mut self) -> io::Result<ExitStatus> {
        self.0.wait().await
    }

    /// Kills Chrome and its helpers, and does not wait for their end.
    pub fn start_kill(&mut self) -> io::Result<()> {
        pipe::kill(&mut self.0)
    }

    /// Kills Chrome and its helpers, and returns once Chrome's own process is gone.
    pub async fn kill(&mut self) -> io::Result<()> {
        self.start_kill()?;
        self.wait().await.map(drop)
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if let Err(error) = self.start_kill() {
            eprintln!("Chrome or a helper of it may still run: {error}");
        }
    }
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

impl Chrome {
    /// Starts the Chrome at `program` with `flags` and a CDP pipe.
    ///
    /// On Windows it fails with [`LaunchError::NotStarted`], because the app has no pipe there yet.
    ///
    /// `stderr` receives what the shell and every Chrome process log. Starts take turns, because macOS
    /// makes a pipe first and hides it from child processes after. A Chrome that started in between would
    /// hold another Chrome's pipe open, and the app would not see that Chrome crash.
    pub fn start(
        program: &Path,
        flags: impl IntoIterator<Item = impl AsRef<OsStr>>,
        stderr: Stdio,
    ) -> Result<Self, LaunchError> {
        let (child, reads, writes) =
            pipe::spawn(program, flags, stderr).map_err(LaunchError::NotStarted)?;
        let client = Client::start(reads, writes);
        Ok(Self { client, child })
    }

    /// Turns target discovery on. It ends when Chrome answers or exits, so the caller bounds it with a
    /// deadline of its own.
    pub async fn answers(&mut self) -> Result<(), LaunchError> {
        let discover = SetDiscoverTargets { discover: true };
        match self.client.call(None, &discover).await {
            Ok(_) => Ok(()),
            Err(CdpError::BrowserCrashed { .. }) => {
                let status = self.child.wait().await.map_err(LaunchError::NotStarted)?;
                Err(LaunchError::Exited(status))
            }
            Err(error) => Err(LaunchError::NoAnswer(error)),
        }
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

    use super::Process;

    pub(super) fn spawn(
        _chrome: &Path,
        _flags: impl IntoIterator<Item = impl AsRef<OsStr>>,
        _stderr: Stdio,
    ) -> io::Result<(Process, Empty, Sink)> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "the app has no pipe to Chrome on Windows yet, by the step 9 plan's P9.1b",
        ))
    }

    pub(super) fn kill(chrome: &mut Child) -> io::Result<()> {
        chrome.start_kill()
    }
}

#[cfg(unix)]
mod pipe {
    use std::ffi::OsStr;
    use std::io;
    use std::path::Path;
    use std::process::Stdio;
    use std::sync::{Mutex, PoisonError};

    use nix::errno::Errno;
    use nix::sys::signal::{Signal, killpg};
    use nix::unistd::Pid;
    use tokio::net::unix::pipe::{Receiver, Sender};
    use tokio::process::{Child, Command};

    use super::Process;

    const HAND_OVER_THE_PIPE: &str = r#"exec "$0" "$@" 3<&0 4>&1 </dev/null >/dev/null"#;

    static LAUNCH: Mutex<()> = Mutex::new(());

    pub(super) fn spawn(
        chrome: &Path,
        flags: impl IntoIterator<Item = impl AsRef<OsStr>>,
        stderr: Stdio,
    ) -> io::Result<(Process, Receiver, Sender)> {
        let _my_turn = LAUNCH.lock().unwrap_or_else(PoisonError::into_inner);
        let (chrome_reads, app_writes) = io::pipe()?;
        let (app_reads, chrome_writes) = io::pipe()?;
        let chrome = Command::new("/bin/sh")
            .args(["-c", HAND_OVER_THE_PIPE])
            .arg(chrome)
            .arg("--remote-debugging-pipe")
            .args(flags)
            .stdin(chrome_reads)
            .stdout(chrome_writes)
            .stderr(stderr)
            .process_group(0)
            .spawn()?;
        Ok((
            Process(chrome),
            Receiver::from_owned_fd(app_reads.into())?,
            Sender::from_owned_fd(app_writes.into())?,
        ))
    }

    /// `killpg` gives ESRCH for a group with no process, and on macOS EPERM for a group whose processes have
    /// all ended.
    pub(super) fn kill(chrome: &mut Child) -> io::Result<()> {
        let Some(leader) = chrome.id() else {
            return Ok(());
        };
        let group = Pid::from_raw(i32::try_from(leader).map_err(io::Error::other)?);
        match killpg(group, Signal::SIGKILL) {
            Ok(()) | Err(Errno::ESRCH | Errno::EPERM) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}
