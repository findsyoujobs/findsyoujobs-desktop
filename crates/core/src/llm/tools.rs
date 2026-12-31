//! The candidate's own `claude`, the command-line tool of Claude Code, signed in to a plan they already
//! pay for: where it is, who is signed in to it, and how the app runs it
//! (`coding-agent/specs/03-llm.md` section 5.1). Every command that this file writes is free. Only
//! `cli.rs` asks the tool for work.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder};
use std::io;
use std::mem;
use std::ops::ControlFlow;
#[cfg(unix)]
use std::os::fd::OwnedFd;
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::Arc;
#[cfg(unix)]
use std::sync::PoisonError;

use findsyoujobs_store::new_id;
#[cfg(unix)]
use process_wrap::tokio::ProcessSession;
use process_wrap::tokio::{ChildWrapper, CommandWrap};
#[cfg(windows)]
use process_wrap::tokio::{JobObject, KillOnDrop};
use serde::Deserialize;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::{Mutex, Semaphore, SemaphorePermit};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use super::http::{REPLY_LIMIT, read_json, timeout, too_large};
use super::left;
use crate::clock::{Clock, Deadline, TimedOut};
use crate::error::{CoreError, ErrorCode};

pub(super) const PROGRAM: &str = "claude";
/// What the candidate types to sign in to their plan.
pub(super) const SIGN_IN: &str = "claude auth login";
/// Anthropic's own page on how to install it.
pub(super) const INSTALL_PAGE: &str = "https://code.claude.com/docs/en/setup";
pub(super) const SYSTEM_FILE: &str = "system.md";
/// How many calls 1 plan runs at once, for all the work in the app. Each is a process with its own memory.
pub(super) const MOST_AT_ONCE: u8 = 4;

/// Each names a key, which pays for every call, or an address that gets the calls in place of Anthropic. The
/// candidate who set one may mean that and not the plan, so the app refuses the plan and names the variable.
const OVERRIDES: [&str; 3] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_BASE_URL",
];

/// All that `claude` gets of the app's own environment, beside the `PATH`: who the candidate is and where
/// their files are, their language, their sign-in to the plan, and the way to the network that they set up.
/// The last 2 lines are for Windows. On macOS `claude` finds its sign-in only with `USER`.
const PASSED_ON: &str = "HOME USER LOGNAME SHELL TMPDIR TZ LANG LC_ALL LC_CTYPE
    CLAUDE_CONFIG_DIR CLAUDE_CODE_OAUTH_TOKEN CLAUDE_CODE_GIT_BASH_PATH
    HTTP_PROXY HTTPS_PROXY ALL_PROXY NO_PROXY http_proxy https_proxy all_proxy no_proxy
    NODE_EXTRA_CA_CERTS SSL_CERT_FILE SSL_CERT_DIR
    SystemRoot SystemDrive ComSpec PATHEXT TEMP TMP USERNAME USERPROFILE HOMEDRIVE HOMEPATH
    APPDATA LOCALAPPDATA ProgramData ProgramFiles";

const COMPLAINT_LIMIT: u64 = 1024 * 1024;

/// The shell can print a greeting first, so its `PATH` comes on the line after this one.
#[cfg(unix)]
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
    /// The app was started without this variable, which names the shell or the folders.
    NowhereWithout(&'static str),
}

/// The programs that run now. `programs` tracks each until all it started ended and its folder is gone. Each
/// has a file in `records` for the next start of the app.
struct Running {
    records: PathBuf,
    quit: CancellationToken,
    /// The app quits now, and leaves what still runs to its next start.
    leaves: CancellationToken,
    programs: TaskTracker,
    /// 1 for each call that a plan may run now.
    turns: Semaphore,
}

impl Running {
    /// Does `work`, which runs a program. Once the app quits, this drops `work`, which ends the program.
    async fn unless_quit<T>(
        &self,
        work: impl Future<Output = Result<T, CoreError>>,
    ) -> Result<T, CoreError> {
        let _program = self.programs.token();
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
    pub fn of_this_computer(data_folder: &Path) -> Self {
        let name = if cfg!(unix) { "SHELL" } else { "PATH" };
        let looks = match env::var_os(name) {
            #[cfg(unix)]
            Some(shell) => Looks::WhereThisShellDoes(shell.into()),
            #[cfg(not(unix))]
            Some(path) => Looks::In(path),
            None => Looks::NowhereWithout(name),
        };
        Self::that(looks, data_folder)
    }

    #[cfg(unix)]
    pub fn of_shell(shell: PathBuf, data_folder: &Path) -> Self {
        Self::that(Looks::WhereThisShellDoes(shell), data_folder)
    }

    pub fn in_folders(path: OsString, data_folder: &Path) -> Self {
        Self::that(Looks::In(path), data_folder)
    }

    fn that(looks: Looks, data_folder: &Path) -> Self {
        Self {
            looks,
            path: Mutex::default(),
            running: Arc::new(Running {
                records: data_folder.join("tools"),
                quit: CancellationToken::new(),
                leaves: CancellationToken::new(),
                programs: TaskTracker::new(),
                turns: Semaphore::new(MOST_AT_ONCE.into()),
            }),
        }
    }

    /// Ends each program that an app before this one left running. The app calls this when it starts,
    /// before it runs a program of its own.
    pub async fn end_left(&self) {
        if let Err(error) = left::clear(&self.running.records).await {
            eprintln!("the app did not look for what the last one left: {error}");
        }
    }

    /// `claude`, or `None` when it is not on this computer. The shell is asked once, and again while the
    /// tool is not there, because its installer can add a folder.
    #[cfg_attr(windows, expect(unused_variables, reason = "no shell is asked there"))]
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
                let path = path_of(clock, shell, &self.running);
                self.running.unless_quit(path).await?
            }
            Looks::NowhereWithout(name) => {
                let why = format!("no {name} variable says where to look for {PROGRAM}");
                return Err(unknown(&why));
            }
        };
        Ok(within(known.insert(path)))
    }

    /// Ends each program that runs, with all it started, and starts no other. The app calls this when it
    /// quits, after it closed the store. So nothing keeps the end of the operation that asked, and the
    /// next start recovers it. A program that does not end before the deadline keeps its folder and its
    /// record, and the next start ends it.
    pub async fn quit(&self, clock: &Clock) {
        self.running.quit.cancel();
        self.running.turns.close();
        self.running.programs.close();
        let ended = self.running.programs.wait();
        if let Err(TimedOut) = clock.within(Deadline::CLI_END, ended).await {
            self.running.leaves.cancel();
            self.running.programs.wait().await;
        }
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
async fn path_of(clock: &Clock, shell: &Path, running: &Running) -> Result<OsString, CoreError> {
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
        .within(Deadline::CLI_STATUS, run(shell, None, running, start, hear))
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
    /// The app was started with this variable of [`OVERRIDES`].
    Overridden(&'static str),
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
    /// Waits for a turn, which a call has until it drops this.
    pub(super) async fn turn(&self) -> Result<SemaphorePermit<'_>, CoreError> {
        let turn = self.running.turns.acquire().await;
        turn.map_err(|closed| {
            CoreError::new(ErrorCode::Cancelled, format!("the app quits: {closed}"))
        })
    }

    pub(super) async fn sign_in(&self, clock: &Clock) -> Result<SignIn, CoreError> {
        let is_set = |name: &&str| env::var_os(name).is_some_and(|value| !value.is_empty());
        if let Some(name) = OVERRIDES.into_iter().find(is_set) {
            return Ok(SignIn::Overridden(name));
        }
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
            let run = run(&self.program, Some(&self.path), &self.running, start, hear);
            clock
                .within(limit, run)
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

/// Runs a program. `claude` gets a `path` and only what [`PASSED_ON`] names. The candidate's own shell, which
/// is asked for that path, gets the environment as the app has it. Once this ends or is dropped, [`end`]
/// stops the program behind it. So nothing that happens then can lose an answer that came.
async fn run<T>(
    program: &Path,
    path: Option<&OsStr>,
    running: &Running,
    start: Start,
    mut hear: impl FnMut(&[u8]) -> Result<ControlFlow<T>, CoreError>,
) -> Result<End<T>, CoreError> {
    let broken = |error: io::Error| unknown(&format!("{} broke: {error}", program.display()));
    let folder = Folder::new(&running.records, start.system.as_deref()).map_err(broken)?;
    let started = spawn(program, |command| {
        command
            .args(&start.args)
            .current_dir(&folder.path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        if let Some(path) = path {
            let kept = PASSED_ON.split_whitespace();
            let kept = kept.filter_map(|name| Some((name, env::var_os(name)?)));
            command.env_clear().envs(kept).env("PATH", path);
        }
    });
    let (mut child, stderr) = started.map_err(broken)?;
    let started = (child.id(), child.stdin().take(), child.stdout().take());
    let (Some(id), Some(mut stdin), Some(stdout)) = started else {
        return Err(unknown("a program started with no number or no pipes"));
    };
    let stop = CancellationToken::new();
    let program_ends =
        running
            .programs
            .spawn(end(child, id, folder, stop.clone(), running.leaves.clone()));
    let _stop = stop.drop_guard();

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
        let (mut words, mut stderr) = (Vec::new(), stderr.take(COMPLAINT_LIMIT + 1));
        let read = stderr.read_to_end(&mut words).await;
        read.map_err(|error| Stop::Failed(broken(error)))?;
        if stderr.limit() == 0 {
            let why = format!("its errors are larger than {COMPLAINT_LIMIT} bytes");
            return Err(Stop::Failed(CoreError::new(ErrorCode::ReplyTooLarge, why)));
        }
        Ok(String::from_utf8_lossy(&words).into_owned())
    };
    match tokio::try_join!(tell, listen, complain) {
        Ok(((), (), err)) => {
            let ended = program_ends.await.map_err(io::Error::from).flatten();
            Ok(End::Quit(Quit {
                code: ended.map_err(broken)?.code(),
                err,
            }))
        }
        Err(Stop::Said(said)) => Ok(End::Said(said)),
        Err(Stop::Failed(error)) => Err(error),
    }
}

/// Runs a program beside a small shell in the same process group. That shell reads from the program's
/// standard error, a socket whose other end only the app holds. If the app ends in any way, also by a kill,
/// the system closes that end, and the shell kills the group. The round brackets make the shell no child of
/// the program.
#[cfg(unix)]
const BESIDE_ITS_WATCH: &str =
    r#"( { read -r _; kill -KILL 0; } <&2 >/dev/null & ) && exec "$0" "$@""#;

/// A start holds this from its first socket to its last. macOS makes a socket or a pipe first and hides it
/// from child processes after, so a program that started in between would hold it open.
#[cfg(unix)]
static START: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Starts a program that ends with the app, and gives its standard error.
#[cfg(unix)]
fn spawn(
    program: &Path,
    set_up: impl FnOnce(&mut Command),
) -> io::Result<(Box<dyn ChildWrapper>, tokio::net::UnixStream)> {
    let _my_turn = START.lock().unwrap_or_else(PoisonError::into_inner);
    let (ours, theirs) = UnixStream::pair()?;
    let mut command = CommandWrap::with_new("/bin/sh", |command| {
        command.args(["-c", BESIDE_ITS_WATCH]).arg(program);
        command.stderr(OwnedFd::from(theirs));
        set_up(command);
    });
    let child = command.wrap(ProcessSession).spawn()?;
    ours.set_nonblocking(true)?;
    Ok((child, tokio::net::UnixStream::from_std(ours)?))
}

/// Starts a program that ends with the app, and gives its standard error. Only the app holds the job
/// object, and Windows ends every process of the job once the last handle to it closes.
#[cfg(windows)]
fn spawn(
    program: &Path,
    set_up: impl FnOnce(&mut Command),
) -> io::Result<(Box<dyn ChildWrapper>, tokio::process::ChildStderr)> {
    let mut command = CommandWrap::with_new(program, |command| {
        command.stderr(Stdio::piped());
        set_up(command);
    });
    let mut child = command.wrap(KillOnDrop).wrap(JobObject).spawn()?;
    let stderr = child.stderr().take();
    let stderr = stderr.ok_or_else(|| io::Error::other("it has no standard error"))?;
    Ok((child, stderr))
}

/// Waits until a program ends by itself, or until `stop`. Then ends all it started, and removes its folder
/// once they ended, because Windows removes no folder that a process still runs in. If the app `leaves`
/// first, the folder and its record stay for the next start.
async fn end(
    mut child: Box<dyn ChildWrapper>,
    id: u32,
    folder: Folder,
    stop: CancellationToken,
    leaves: CancellationToken,
) -> io::Result<ExitStatus> {
    let is_not_kept = CancellationToken::new();
    let keep = async {
        let kept = left::keep(&folder.record, id).await;
        if kept.is_err() {
            is_not_kept.cancel();
        }
        kept
    };
    let finish = async {
        tokio::select! {
            () = stop.cancelled() => {}
            () = is_not_kept.cancelled() => {}
            ended = child.inner_mut().wait() => { ended?; }
        }
        end_all(&mut child, id).await
    };
    let ended = tokio::select! {
        biased;
        () = leaves.cancelled() => None,
        ended = async { tokio::join!(keep, finish) } => Some(ended),
    };
    let ended = match ended {
        Some((kept, status)) => {
            drop(folder);
            kept.and(status)
        }
        None => {
            mem::forget(folder);
            Err(io::Error::other("it still ran when the app quit"))
        }
    };
    if let Err(error) = &ended
        && stop.is_cancelled()
    {
        eprintln!("a command-line tool did not end well: {error}");
    }
    ended
}

/// Ends a program and what it started or left behind. On Windows the wait is for the whole job. On Linux it
/// is for the program, and 1 kill reaches the whole group.
async fn end_all(
    child: &mut Box<dyn ChildWrapper>,
    #[cfg_attr(
        not(target_os = "macos"),
        expect(unused_variables, reason = "1 kill is enough")
    )]
    id: u32,
) -> io::Result<ExitStatus> {
    kill(child);
    #[cfg(target_os = "macos")]
    if let Err(error) = super::group::end(id, || kill(child)).await {
        eprintln!("the app does not know if all that a tool started ended: {error}");
    }
    child.wait().await
}

fn kill(child: &mut Box<dyn ChildWrapper>) {
    if let Err(error) = child.start_kill()
        && !is_nobody_left(&error)
    {
        eprintln!("a command-line tool did not end: {error}");
    }
}

/// `killpg` gives ESRCH for a group with no process, and on macOS EPERM for a group whose processes have
/// all ended. The app started the group as its own user, so EPERM says nothing else here.
pub(super) fn is_nobody_left(error: &io::Error) -> bool {
    const ESRCH: i32 = 3;
    error.kind() == io::ErrorKind::PermissionDenied || error.raw_os_error() == Some(ESRCH)
}

/// A new folder that only the candidate can read, outside any project whose files a tool would read, and
/// its record, the file that leads the next app to it. The record is there before the folder.
struct Folder {
    path: PathBuf,
    record: PathBuf,
}

impl Folder {
    fn new(records: &Path, system: Option<&str>) -> io::Result<Self> {
        let record = records.join(new_id());
        left::begin(&record)?;
        let folder = Self {
            path: left::folder(&record),
            record,
        };
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut DirBuilder::new(), 0o700)
            .create(&folder.path)?;
        #[cfg(windows)]
        DirBuilder::new().create(&folder.path)?;
        if let Some(system) = system {
            fs::write(folder.path.join(SYSTEM_FILE), system)?;
        }
        Ok(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(error) = left::remove(&self.record) {
            eprintln!("{error}");
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::cell::Cell;
    use std::error::Error;
    use std::pin::{Pin, pin};
    use std::time::Duration;

    use futures_util::FutureExt;
    use tempfile::TempDir;
    use tokio::sync::Notify;

    use super::*;

    type Outcome = Result<(), Box<dyn Error>>;

    /// The moment in which another start does harm is too short to hit, so this looks at what keeps every
    /// other start out of it.
    #[cfg(unix)]
    #[tokio::test]
    async fn r3_4_no_tool_starts_in_the_middle_of_the_start_of_another() -> io::Result<()> {
        let is_alone = Cell::new(false);
        let set_up = |command: &mut Command| {
            command.args(["-c", ":"]);
            is_alone.set(START.try_lock().is_err());
        };
        let (mut child, _stderr) = spawn(Path::new("/bin/sh"), set_up)?;
        child.wait().await?;
        assert!(is_alone.get());
        Ok(())
    }

    /// A program whose child lives on after the kill, until the test ends it.
    #[derive(Debug)]
    struct Outlived {
        program: Box<dyn ChildWrapper>,
        is_awaited: Arc<Notify>,
        child_ends: Arc<Notify>,
    }

    impl ChildWrapper for Outlived {
        fn inner(&self) -> &dyn ChildWrapper {
            self.program.as_ref()
        }

        fn inner_mut(&mut self) -> &mut dyn ChildWrapper {
            self.program.as_mut()
        }

        fn into_inner(self: Box<Self>) -> Box<dyn ChildWrapper> {
            self.program
        }

        fn wait(&mut self) -> Pin<Box<dyn Future<Output = io::Result<ExitStatus>> + Send + '_>> {
            Box::pin(async {
                self.is_awaited.notify_one();
                self.child_ends.notified().await;
                self.program.wait().await
            })
        }
    }

    /// The end of an [`Outlived`] program that a folder in `records` belongs to.
    struct Ending {
        ends: Pin<Box<dyn Future<Output = io::Result<ExitStatus>> + Send>>,
        path: PathBuf,
        stop: CancellationToken,
        is_awaited: Arc<Notify>,
        child_ends: Arc<Notify>,
        _stderr: Box<dyn Send>,
    }

    impl Ending {
        fn new(records: &Path, leaves: CancellationToken) -> Result<Self, Box<dyn Error>> {
            let folder = Folder::new(records, None)?;
            let path = folder.path.clone();
            let (program, stderr) = spawn(&env::current_exe()?, |command| {
                command.arg("--list").stdout(Stdio::null());
            })?;
            let id = program.id().ok_or("it has no number")?;
            let (is_awaited, child_ends) = (Arc::<Notify>::default(), Arc::<Notify>::default());
            let child = Box::new(Outlived {
                program,
                is_awaited: Arc::clone(&is_awaited),
                child_ends: Arc::clone(&child_ends),
            });
            let stop = CancellationToken::new();
            Ok(Self {
                ends: Box::pin(end(child, id, folder, stop.clone(), leaves)),
                path,
                stop,
                is_awaited,
                child_ends,
                _stderr: Box::new(stderr),
            })
        }
    }

    #[tokio::test]
    async fn r3_4_the_folder_stays_until_all_that_the_tool_started_ended() -> Outcome {
        for is_stopped in [true, false] {
            let records = TempDir::new()?;
            let mut ending = Ending::new(records.path(), CancellationToken::new())?;
            if is_stopped {
                ending.stop.cancel();
            }
            tokio::select! {
                biased;
                _ = &mut ending.ends => return Err("it did not wait for the child of the tool".into()),
                () = ending.is_awaited.notified() => {}
            }
            let path = &ending.path;
            assert!(path.exists(), "the folder went before the child");
            ending.child_ends.notify_one();
            ending.ends.await?;
            assert!(!path.exists(), "{} stays", path.display());
            assert_eq!(fs::read_dir(records.path())?.count(), 0);
        }
        Ok(())
    }

    /// A process that hangs in the system ends by no kill.
    #[tokio::test]
    async fn r2_42_a_quit_leaves_a_tool_that_does_not_end_to_the_next_start() -> Outcome {
        let data = TempDir::new()?;
        let tools = Tools::in_folders(OsString::new(), data.path());
        let running = &tools.running;
        let ending = Ending::new(&running.records, running.leaves.clone())?;
        ending.stop.cancel();
        let ended = running.programs.spawn(ending.ends);
        ending.is_awaited.notified().await;

        let (clock, seam) = Clock::seam(0, 0);
        let mut quits = pin!(tools.quit(&clock));
        assert!(quits.as_mut().now_or_never().is_none(), "it did not wait");
        seam.run(Duration::from_secs(4));
        assert!(quits.as_mut().now_or_never().is_none(), "it gave up early");
        seam.run(Duration::from_secs(1));
        quits.await;
        assert!(ended.await?.is_err());
        assert!(ending.path.exists(), "the folder went before the tool");
        assert_eq!(fs::read_dir(&running.records)?.count(), 1);

        tools.end_left().await;
        assert!(!ending.path.exists(), "{} stays", ending.path.display());
        assert_eq!(fs::read_dir(&running.records)?.count(), 0);
        Ok(())
    }

    /// A call can be about to start its tool when the quit begins.
    #[tokio::test]
    async fn r2_42_a_quit_waits_for_a_call_that_has_no_tool_yet() -> Outcome {
        let tools = Tools::in_folders(OsString::new(), Path::new(""));
        let (clock, _seam) = Clock::seam(0, 0);
        let starts = Notify::new();
        let work = async {
            starts.notified().await;
            Ok(())
        };
        let mut call = pin!(tools.running.unless_quit(work));
        assert!(call.as_mut().now_or_never().is_none());
        let mut quits = pin!(tools.quit(&clock));
        assert!(quits.as_mut().now_or_never().is_none(), "it did not wait");
        let ended = call.await.map_err(|error| error.code());
        assert_eq!(ended, Err(ErrorCode::Cancelled));
        quits.await;
        Ok(())
    }

    /// A cancel or a deadline that comes while the tool ends would throw away an answer that is paid for.
    #[cfg(unix)]
    #[tokio::test]
    async fn r3_4_an_answer_comes_before_the_end_of_its_tool() -> Outcome {
        let data = TempDir::new()?;
        let tools = Tools::in_folders(OsString::new(), data.path());
        let start = Start {
            args: ["-c", "echo answer; exec /bin/sleep 60"]
                .map(str::to_owned)
                .into(),
            ..Start::default()
        };
        let hear = |line: &[u8]| Ok(ControlFlow::Break(line.to_vec()));
        let said = run(Path::new("/bin/sh"), None, &tools.running, start, hear).await?;
        assert_eq!(tools.running.programs.len(), 1, "it waited for the tool");
        assert!(matches!(said, End::Said(line) if line == b"answer"));
        tools.quit(&Clock::start(0)).await;
        assert_eq!(fs::read_dir(&tools.running.records)?.count(), 0);
        Ok(())
    }

    /// The app is killed right after it wrote the prompt, so nothing of it runs any more.
    #[tokio::test]
    async fn r3_4_a_folder_has_its_record_before_it_holds_the_prompt() -> Outcome {
        let records = TempDir::new()?;
        let folder = Folder::new(records.path(), Some("a prompt"))?;
        let path = folder.path.clone();
        mem::forget(folder);
        assert!(path.join(SYSTEM_FILE).exists());
        left::clear(records.path()).await?;
        assert!(!path.exists(), "{} stays", path.display());
        assert_eq!(fs::read_dir(records.path())?.count(), 0);
        Ok(())
    }

    /// Without the record nothing leads the next app to the tool, so the tool ends at once.
    #[cfg(unix)]
    #[tokio::test]
    async fn r3_4_a_tool_whose_record_can_not_be_written_ends() -> Outcome {
        let data = TempDir::new()?;
        let records = data.path().join("tools");
        let folder = Folder::new(&records, None)?;
        fs::remove_dir_all(&records)?;
        fs::write(&records, "a file")?;
        let (child, _stderr) = spawn(Path::new("/bin/sleep"), |command| {
            command.arg("60");
        })?;
        let id = child.id().ok_or("it has no number")?;
        let path = folder.path.clone();
        let (stop, leaves) = (CancellationToken::new(), CancellationToken::new());
        let ends = end(child, id, folder, stop, leaves);
        let clock = Clock::start(0);
        let ended = clock.within(Deadline::CLI_END, ends).await;
        assert!(ended.map_err(|TimedOut| "it runs on")?.is_err());
        assert!(!path.exists(), "{} stays", path.display());
        Ok(())
    }

    /// A program that the first kill does not reach.
    #[cfg(target_os = "macos")]
    #[derive(Debug)]
    struct Missed {
        program: Box<dyn ChildWrapper>,
        is_missed: bool,
    }

    #[cfg(target_os = "macos")]
    impl ChildWrapper for Missed {
        fn inner(&self) -> &dyn ChildWrapper {
            self.program.as_ref()
        }

        fn inner_mut(&mut self) -> &mut dyn ChildWrapper {
            self.program.as_mut()
        }

        fn into_inner(self: Box<Self>) -> Box<dyn ChildWrapper> {
            self.program
        }

        fn start_kill(&mut self) -> io::Result<()> {
            match mem::replace(&mut self.is_missed, true) {
                true => self.program.start_kill(),
                false => Ok(()),
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn r3_4_a_tool_that_the_first_kill_missed_ends() -> Outcome {
        let (mut program, _stderr) = spawn(Path::new("/bin/cat"), |command| {
            command.stdin(Stdio::piped());
        })?;
        let _stdin = program.stdin().take();
        let id = program.id().ok_or("it has no number")?;
        let mut child: Box<dyn ChildWrapper> = Box::new(Missed {
            program,
            is_missed: false,
        });
        let clock = Clock::start(0);
        let ended = clock
            .within(Deadline::CLI_END, end_all(&mut child, id))
            .await;
        kill(&mut child);
        assert!(!ended.map_err(|TimedOut| "it runs on")??.success());
        Ok(())
    }

    /// The moment in which a kill cuts a write is too short to hit. A file that was open before the write
    /// still holds the old record, so the new one was whole when it took the name.
    #[cfg(unix)]
    #[tokio::test]
    async fn r3_4_a_new_record_takes_the_place_of_the_old_one_whole() -> Outcome {
        let records = TempDir::new()?;
        let record = records.path().join("a-call");
        left::begin(&record)?;
        let old = fs::File::open(&record)?;
        left::keep(&record, std::process::id()).await?;
        assert_eq!(io::read_to_string(old)?, "null");
        assert!(fs::read_to_string(&record)?.contains("started"));
        assert_eq!(fs::read_dir(records.path())?.count(), 1);
        Ok(())
    }

    /// The store is closed by then, so a call that gets its turn in the quit can't read what it needs.
    #[tokio::test]
    async fn r2_42_a_call_that_waits_for_its_turn_ends_when_the_app_quits() -> Result<(), CoreError>
    {
        let (clock, _seam) = Clock::seam(0, 0);
        let tools = Tools::in_folders(OsString::new(), Path::new(""));
        let installed = Installed {
            program: PathBuf::new(),
            path: OsString::new(),
            running: Arc::clone(&tools.running),
        };
        let mut turns = Vec::new();
        for _ in 0..MOST_AT_ONCE {
            turns.push(installed.turn().await?);
        }
        let mut waits = pin!(installed.turn());
        assert!(waits.as_mut().now_or_never().is_none(), "it had a turn");
        tools.quit(&clock).await;
        let ended = waits.now_or_never().and_then(Result::err);
        assert_eq!(ended.map(|error| error.code()), Some(ErrorCode::Cancelled));
        Ok(())
    }
}
