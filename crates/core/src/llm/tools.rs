//! The candidate's own `claude`, the command-line tool of Claude Code, signed in to a plan they already
//! pay for: where it is, who is signed in to it, and how the app runs it
//! (`coding-agent/specs/03-llm.md` section 5.1). Every command that this file writes is free. Only
//! `cli.rs` asks the tool for work.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder};
use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::Arc;

use findsyoujobs_store::new_id;
#[cfg(windows)]
use process_wrap::tokio::JobObject;
#[cfg(unix)]
use process_wrap::tokio::ProcessSession;
use process_wrap::tokio::{ChildWrapper, CommandWrap};
use serde::Deserialize;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{Mutex, RwLock};
use tokio_util::sync::CancellationToken;

use super::http::{REPLY_LIMIT, read_json, timeout, too_large};
use crate::clock::{Clock, Deadline, TimedOut};
use crate::error::{CoreError, ErrorCode};

pub(super) const PROGRAM: &str = "claude";
/// What the candidate types to sign in to their plan.
pub(super) const SIGN_IN: &str = "claude auth login";
/// Anthropic's own page on how to install it.
pub(super) const INSTALL_PAGE: &str = "https://code.claude.com/docs/en/setup";
pub(super) const SYSTEM_FILE: &str = "system.md";

/// If `claude` finds one of these, it pays by the key and not by the plan.
const KEYS: [&str; 2] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];

/// The shell can print a greeting first, so its `PATH` comes on the line after this one.
const NEXT_IS_THE_PATH: &str = "findsyoujobs-path";

/// Where the app looks for the tool, and what of it runs now.
pub struct Tools {
    looks: Looks,
    path: Mutex<Option<OsString>>,
    running: Arc<Running>,
}

enum Looks {
    In(OsString),
    /// An app that the Finder starts gets a `PATH` without the candidate's own folders, so the app
    /// asks their shell for it.
    #[cfg(unix)]
    WhereThisShellDoes(PathBuf),
}

/// The programs that run now. Each holds `programs` open for reading.
#[derive(Default)]
struct Running {
    quit: CancellationToken,
    programs: RwLock<()>,
}

impl Running {
    /// Does `work`, which runs a program. Once the app quits, this drops `work`, which ends the program.
    async fn unless_quit<T>(
        &self,
        work: impl Future<Output = Result<T, CoreError>>,
    ) -> Result<T, CoreError> {
        let _program = self.programs.read().await;
        tokio::select! {
            biased;
            () = self.quit.cancelled() => {
                Err(CoreError::new(ErrorCode::Cancelled, "the app quits"))
            }
            done = work => done,
        }
    }
}

impl Tools {
    pub fn of_this_computer() -> Self {
        #[cfg(unix)]
        return Self::of_shell(env::var_os("SHELL").unwrap_or("/bin/sh".into()).into());
        #[cfg(not(unix))]
        Self::in_folders(env::var_os("PATH").unwrap_or_default())
    }

    #[cfg(unix)]
    pub fn of_shell(shell: PathBuf) -> Self {
        Self::that(Looks::WhereThisShellDoes(shell))
    }

    pub fn in_folders(path: OsString) -> Self {
        Self::that(Looks::In(path))
    }

    fn that(looks: Looks) -> Self {
        Self {
            looks,
            path: Mutex::default(),
            running: Arc::default(),
        }
    }

    /// `claude`, or `None` when it is not on this computer. The shell is asked once, and again while the
    /// tool is not there, because its installer can add a folder.
    pub async fn find(&self, clock: &Clock) -> Result<Option<Installed>, CoreError> {
        let mut known = self.path.lock().await;
        let within = |path: &OsString| {
            Some(Installed {
                program: program(path)?,
                path: path.clone(),
                running: Arc::clone(&self.running),
            })
        };
        if let Some(found) = known.as_ref().and_then(within) {
            return Ok(Some(found));
        }
        let path = match &self.looks {
            Looks::In(path) => path.clone(),
            #[cfg(unix)]
            Looks::WhereThisShellDoes(shell) => {
                self.running.unless_quit(path_of(clock, shell)).await?
            }
        };
        Ok(within(known.insert(path)))
    }

    /// Ends each program that runs, with all it started, and starts no other. The app calls this when it
    /// quits, after it closed the store. So nothing keeps the end of the operation that asked, and the
    /// next start recovers it.
    pub async fn quit(&self) {
        self.running.quit.cancel();
        drop(self.running.programs.write().await);
    }
}

/// A folder that is not absolute depends on where the app started, so nothing in it is run.
fn program(path: &OsStr) -> Option<PathBuf> {
    let names: &[&str] = match cfg!(windows) {
        true => &["claude.exe", "claude.cmd"],
        false => &[PROGRAM],
    };
    env::split_paths(path)
        .filter(|folder| folder.is_absolute())
        .flat_map(|folder| names.iter().map(move |name| folder.join(name)))
        .find(|program| can_run(program))
}

fn can_run(program: &Path) -> bool {
    fs::metadata(program).is_ok_and(|file| {
        #[cfg(unix)]
        let is_runnable = std::os::unix::fs::PermissionsExt::mode(&file.permissions()) & 0o111 != 0;
        #[cfg(not(unix))]
        let is_runnable = true;
        file.is_file() && is_runnable
    })
}

#[cfg(unix)]
async fn path_of(clock: &Clock, shell: &Path) -> Result<OsString, CoreError> {
    let print = format!("printf '\\n%s\\n' {NEXT_IS_THE_PATH}; /usr/bin/printenv PATH");
    let start = Start {
        args: vec!["-ilc".to_owned(), print],
        ..Start::default()
    };
    let mut is_next = false;
    let hear = |line: &[u8]| {
        if is_next {
            return Ok(ControlFlow::Break(line.to_vec()));
        }
        is_next = line == NEXT_IS_THE_PATH.as_bytes();
        Ok(ControlFlow::Continue(()))
    };
    let said = clock
        .within(Deadline::CLI_STATUS, run(shell, None, start, hear))
        .await
        .map_err(|TimedOut| timeout("the shell did not name its folders before the deadline"))??;
    let path = match said {
        End::Said(path) => String::from_utf8(path).ok(),
        End::Quit(_) => None,
    };
    path.map(OsString::from)
        .ok_or_else(|| unknown("the shell named no folders"))
}

/// `claude` on this computer.
#[derive(Clone)]
pub struct Installed {
    program: PathBuf,
    path: OsString,
    running: Arc<Running>,
}

/// Who is signed in to the tool.
pub(super) enum SignIn {
    Nobody,
    /// Someone who pays for each call, by an API key.
    PaysPerCall,
    Plan {
        account: Option<String>,
        plan: Option<String>,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    logged_in: bool,
    auth_method: String,
    email: Option<String>,
    subscription_type: Option<String>,
}

impl Installed {
    pub(super) async fn sign_in(&self, clock: &Clock) -> Result<SignIn, CoreError> {
        let start = Start {
            args: ["auth", "status", "--json"].map(str::to_owned).into(),
            ..Start::default()
        };
        let mut out = Vec::new();
        let hear = |line: &[u8]| {
            out.extend_from_slice(line);
            out.push(b'\n');
            Ok(ControlFlow::<()>::Continue(()))
        };
        self.within(clock, Deadline::CLI_STATUS, start, hear)
            .await?;
        let status: Status = read_json(&out, "claude's sign-in")?;
        Ok(match status.auth_method.as_str() {
            _ if !status.logged_in => SignIn::Nobody,
            "claude.ai" | "oauth_token" => SignIn::Plan {
                account: status.email,
                plan: status.subscription_type,
            },
            _ => SignIn::PaysPerCall,
        })
    }

    /// Runs the tool until it ends, or until `hear` breaks at a line of its output. Everything it
    /// started ends with it.
    pub(super) async fn within<T>(
        &self,
        clock: &Clock,
        limit: Deadline,
        start: Start,
        hear: impl FnMut(&[u8]) -> Result<ControlFlow<T>, CoreError>,
    ) -> Result<End<T>, CoreError> {
        let ended = async {
            clock
                .within(limit, run(&self.program, Some(&self.path), start, hear))
                .await
                .map_err(|TimedOut| timeout("claude did not end before the deadline"))?
        };
        self.running.unless_quit(ended).await
    }
}

fn unknown(detail: &str) -> CoreError {
    CoreError::new(ErrorCode::UnknownReply, detail)
}

/// What a program is started with.
#[derive(Default)]
pub(super) struct Start {
    pub args: Vec<String>,
    /// What [`SYSTEM_FILE`] holds, in the empty folder that the program starts in.
    pub system: Option<String>,
    pub input: String,
}

pub(super) enum End<T> {
    Said(T),
    Quit(Quit),
}

/// How a program ended by itself.
pub(super) struct Quit {
    pub code: Option<i32>,
    err: String,
}

impl Quit {
    /// The last thing it complained about.
    pub fn complaint(&self) -> &str {
        let lines = self.err.lines().map(str::trim);
        lines
            .rev()
            .find(|line| !line.is_empty())
            .unwrap_or("nothing")
    }
}

/// Why a program stops being heard before its output ends.
enum Stop<T> {
    Said(T),
    Failed(CoreError),
}

async fn run<T>(
    program: &Path,
    path: Option<&OsStr>,
    start: Start,
    mut hear: impl FnMut(&[u8]) -> Result<ControlFlow<T>, CoreError>,
) -> Result<End<T>, CoreError> {
    let broken = |error: io::Error| unknown(&format!("{} broke: {error}", program.display()));
    let folder = Folder::new(start.system.as_deref()).map_err(broken)?;
    let mut command = CommandWrap::with_new(program, |command| {
        command
            .args(&start.args)
            .current_dir(&folder.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(path) = path {
            command.env("PATH", path);
        }
        for key in KEYS {
            command.env_remove(key);
        }
    });
    #[cfg(unix)]
    command.wrap(ProcessSession);
    #[cfg(windows)]
    command.wrap(JobObject);
    let mut tree = Tree {
        child: command.spawn().map_err(broken)?,
        has_ended: false,
    };
    let pipes = (
        tree.child.stdin().take(),
        tree.child.stdout().take(),
        tree.child.stderr().take(),
    );
    let (Some(mut stdin), Some(stdout), Some(mut stderr)) = pipes else {
        return Err(unknown("a program started with no pipes"));
    };

    let tell = async {
        if let Err(error) = stdin.write_all(start.input.as_bytes()).await {
            eprintln!("{} did not read its input: {error}", program.display());
        }
        drop(stdin);
        Ok(())
    };
    let listen = async {
        let limit = u64::try_from(REPLY_LIMIT).unwrap_or(u64::MAX);
        let mut lines = BufReader::new(stdout.take(limit.saturating_add(1)));
        let (mut line, mut size) = (Vec::new(), 0);
        loop {
            line.clear();
            let read = lines.read_until(b'\n', &mut line).await;
            size += match read.map_err(|error| Stop::Failed(broken(error)))? {
                0 => return Ok(()),
                read => read,
            };
            if size > REPLY_LIMIT {
                return Err(Stop::Failed(too_large()));
            }
            if let ControlFlow::Break(said) = hear(line.trim_ascii_end()).map_err(Stop::Failed)? {
                return Err(Stop::Said(said));
            }
        }
    };
    let complain = async {
        let mut words = Vec::new();
        let read = stderr.read_to_end(&mut words).await;
        read.map_err(|error| Stop::Failed(broken(error)))?;
        Ok(String::from_utf8_lossy(&words).into_owned())
    };
    let end = async {
        let ended = tree.end().await;
        ended.map_err(|error| Stop::Failed(broken(error)))
    };
    match tokio::try_join!(tell, listen, complain, end) {
        Ok(((), (), err, status)) => Ok(End::Quit(Quit {
            code: status.code(),
            err,
        })),
        Err(Stop::Said(said)) => Ok(End::Said(said)),
        Err(Stop::Failed(error)) => Err(error),
    }
}

/// A program and everything it started. They end with this value.
struct Tree {
    child: Box<dyn ChildWrapper>,
    has_ended: bool,
}

impl Tree {
    /// Waits until the program ends by itself, and then ends what it started and left behind. Such a
    /// process can hold the program's output open for as long as it lives.
    async fn end(&mut self) -> io::Result<ExitStatus> {
        let status = self.child.wait().await?;
        self.has_ended = true;
        self.kill();
        Ok(status)
    }

    fn kill(&mut self) {
        if let Err(error) = self.child.start_kill()
            && !is_nobody_left(&error)
        {
            eprintln!("a command-line tool did not end: {error}");
        }
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        if !self.has_ended {
            self.kill();
        }
    }
}

/// `killpg` gives ESRCH for a group with no process, and on macOS EPERM for a group whose processes have
/// all ended. The app started the group as its own user, so EPERM says nothing else here.
fn is_nobody_left(error: &io::Error) -> bool {
    const ESRCH: i32 = 3;
    error.kind() == io::ErrorKind::PermissionDenied || error.raw_os_error() == Some(ESRCH)
}

/// A new folder that only the candidate can read, outside any project whose files a tool would read.
struct Folder(PathBuf);

impl Folder {
    fn new(system: Option<&str>) -> io::Result<Self> {
        let folder = Self(env::temp_dir().join(format!("findsyoujobs-{}", new_id())));
        let mut builder = DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&folder.0)?;
        if let Some(system) = system {
            fs::write(folder.0.join(SYSTEM_FILE), system)?;
        }
        Ok(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("the folder {} stays: {error}", self.0.display());
        }
    }
}
