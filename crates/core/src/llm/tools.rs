//! The candidate's own `claude`, the command-line tool of Claude Code, signed in to a plan they already
//! pay for: where it is, and who is signed in to it (`coding-agent/specs/03-llm.md` section 5.1). Every
//! command that this file writes is free, and none asks the tool for work.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder};
use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use findsyoujobs_store::new_id;
#[cfg(windows)]
use process_wrap::tokio::JobObject;
#[cfg(unix)]
use process_wrap::tokio::ProcessSession;
use process_wrap::tokio::{ChildWrapper, CommandWrap};
use serde::Deserialize;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::sync::Mutex;

use super::http::{REPLY_LIMIT, read_json, timeout, too_large};
use crate::clock::{Clock, Deadline, TimedOut};
use crate::error::{CoreError, ErrorCode};

const PROGRAM: &str = "claude";
/// If `claude` finds one of these, it pays by the key and not by the plan.
const KEYS: [&str; 2] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];

/// The shell can print a greeting first, so its `PATH` comes on the line after this one.
const NEXT_IS_THE_PATH: &str = "findsyoujobs-path";

/// Where the app looks for the tool.
pub struct Tools {
    looks: Looks,
    path: Mutex<Option<OsString>>,
}

enum Looks {
    In(OsString),
    /// An app that the Finder starts gets a `PATH` without the candidate's own folders, so the app
    /// asks their shell for it.
    #[cfg(unix)]
    WhereThisShellDoes(PathBuf),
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
            })
        };
        if let Some(found) = known.as_ref().and_then(within) {
            return Ok(Some(found));
        }
        let path = match &self.looks {
            Looks::In(path) => path.clone(),
            #[cfg(unix)]
            Looks::WhereThisShellDoes(shell) => path_of(clock, shell).await?,
        };
        Ok(within(known.insert(path)))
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
    let args = ["-ilc", &print];
    let mut is_next = false;
    let hear = |line: &[u8]| {
        if is_next {
            return Ok(ControlFlow::Break(line.to_vec()));
        }
        is_next = line == NEXT_IS_THE_PATH.as_bytes();
        Ok(ControlFlow::Continue(()))
    };
    let said = clock
        .within(Deadline::CLI_STATUS, run(shell, None, &args, hear))
        .await
        .map_err(|TimedOut| timeout("the shell did not name its folders before the deadline"))??;
    said.and_then(|path| String::from_utf8(path).ok())
        .map(OsString::from)
        .ok_or_else(|| unknown("the shell named no folders"))
}

/// `claude` on this computer.
#[derive(Clone)]
pub struct Installed {
    program: PathBuf,
    path: OsString,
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
        let mut out = Vec::new();
        let hear = |line: &[u8]| {
            out.extend_from_slice(line);
            out.push(b'\n');
            Ok(ControlFlow::<()>::Continue(()))
        };
        let args = ["auth", "status", "--json"];
        clock
            .within(
                Deadline::CLI_STATUS,
                run(&self.program, Some(&self.path), &args, hear),
            )
            .await
            .map_err(|TimedOut| timeout("claude did not end before the deadline"))??;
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
}

fn unknown(detail: &str) -> CoreError {
    CoreError::new(ErrorCode::UnknownReply, detail)
}

/// Why a program stops being heard before its output ends.
enum Stop<T> {
    Said(T),
    Failed(CoreError),
}

/// Runs a program until it ends, or until `hear` breaks at a line of its output, which is what this gives.
/// Everything it started ends with it.
async fn run<T>(
    program: &Path,
    path: Option<&OsStr>,
    args: &[&str],
    mut hear: impl FnMut(&[u8]) -> Result<ControlFlow<T>, CoreError>,
) -> Result<Option<T>, CoreError> {
    let broken = |error: io::Error| unknown(&format!("{} broke: {error}", program.display()));
    let folder = Folder::new().map_err(broken)?;
    let mut command = CommandWrap::with_new(program, |command| {
        command
            .args(args)
            .current_dir(&folder.0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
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
    let stdout = tree.child.stdout().take();
    let stdout = stdout.ok_or_else(|| unknown("a program started with no output"))?;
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
    let end = async {
        let ended = tree.end().await;
        ended.map_err(|error| Stop::Failed(broken(error)))
    };
    match tokio::try_join!(listen, end) {
        Ok(((), ())) => Ok(None),
        Err(Stop::Said(said)) => Ok(Some(said)),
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
    async fn end(&mut self) -> io::Result<()> {
        self.child.wait().await?;
        self.has_ended = true;
        self.kill();
        Ok(())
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
    fn new() -> io::Result<Self> {
        let folder = Self(env::temp_dir().join(format!("findsyoujobs-{}", new_id())));
        let mut builder = DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&folder.0)?;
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
