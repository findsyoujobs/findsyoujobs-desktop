//! The candidate's own `claude`, the command-line tool of Claude Code, signed in to a plan they already
//! pay for: where it is, who is signed in to it, and how the app runs it
//! (`coding-agent/specs/03-llm.md` section 5.1). Every command that this file writes is free. Only
//! `cli.rs` asks the tool for work.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder};
use std::io;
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
    /// next start recovers it.
    pub async fn quit(&self) {
        self.running.quit.cancel();
        self.running.turns.close();
        self.running.programs.close();
        self.running.programs.wait().await;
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
/// is asked for that path, gets the environment as the app has it. A caller that drops this stops the
/// program too, and [`end`] goes on without it.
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
    let program_ends = running.programs.spawn(end(child, id, folder, stop.clone()));
    let stop = stop.drop_guard();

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
    let heard = tokio::try_join!(tell, listen, complain);
    if heard.is_err() {
        drop(stop);
    }
    let ended = program_ends.await.map_err(io::Error::from).flatten();
    match heard {
        Ok(((), (), err)) => Ok(End::Quit(Quit {
            code: ended.map_err(broken)?.code(),
            err,
        })),
        Err(why) => {
            if let Err(error) = ended {
                eprintln!("{} did not end well: {error}", program.display());
            }
            match why {
                Stop::Said(said) => Ok(End::Said(said)),
                Stop::Failed(error) => Err(error),
            }
        }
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
/// once they ended, because Windows removes no folder that a process still runs in. What the program left
/// behind can live on, so the first wait is for the program alone. The second is for the whole job on
/// Windows. Elsewhere it is for the program, and the others were killed with it.
async fn end(
    mut child: Box<dyn ChildWrapper>,
    id: u32,
    folder: Folder,
    stop: CancellationToken,
) -> io::Result<ExitStatus> {
    let ran = async {
        tokio::try_join!(
            left::keep(&folder.record, &folder.path, id),
            child.inner_mut().wait()
        )
    };
    let kept = tokio::select! {
        biased;
        () = stop.cancelled() => Ok(()),
        ran = ran => ran.map(|_| ()),
    };
    if let Err(error) = child.start_kill()
        && !is_nobody_left(&error)
    {
        eprintln!("a command-line tool did not end: {error}");
    }
    let status = child.wait().await?;
    drop(folder);
    kept.map(|()| status)
}

/// `killpg` gives ESRCH for a group with no process, and on macOS EPERM for a group whose processes have
/// all ended. The app started the group as its own user, so EPERM says nothing else here.
fn is_nobody_left(error: &io::Error) -> bool {
    const ESRCH: i32 = 3;
    error.kind() == io::ErrorKind::PermissionDenied || error.raw_os_error() == Some(ESRCH)
}

/// A new folder that only the candidate can read, outside any project whose files a tool would read, and
/// the file that names it for the next app.
struct Folder {
    path: PathBuf,
    record: PathBuf,
}

impl Folder {
    fn new(records: &Path, system: Option<&str>) -> io::Result<Self> {
        let id = new_id();
        let folder = Self {
            path: env::temp_dir().join(format!("findsyoujobs-{id}")),
            record: records.join(id),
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
        if let Err(error) = left::remove(&self.record, &self.path) {
            eprintln!("the folder {} stays: {error}", self.path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::cell::Cell;
    use std::error::Error;
    use std::pin::{Pin, pin};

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

    #[tokio::test]
    async fn r3_4_the_folder_stays_until_all_that_the_tool_started_ended() -> Outcome {
        for is_stopped in [true, false] {
            let records = TempDir::new()?;
            let folder = Folder::new(records.path(), None)?;
            let path = folder.path.clone();
            let (program, _stderr) = spawn(&env::current_exe()?, |command| {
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
            if is_stopped {
                stop.cancel();
            }
            let mut ends = pin!(end(child, id, folder, stop));
            tokio::select! {
                biased;
                _ = &mut ends => return Err("it did not wait for the child of the tool".into()),
                () = is_awaited.notified() => {}
            }
            assert!(
                path.exists(),
                "the folder went before the child of the tool"
            );
            child_ends.notify_one();
            ends.await?;
            assert!(!path.exists(), "{} stays", path.display());
            assert_eq!(fs::read_dir(records.path())?.count(), 0);
        }
        Ok(())
    }

    /// A tool can end before the app wrote the file that names its folder. A file in the place of the
    /// folder is what no system removes as a folder.
    #[tokio::test]
    async fn r3_4_a_folder_that_stays_gets_a_record_if_it_had_none() -> Outcome {
        let records = TempDir::new()?;
        let folder = Folder::new(records.path(), None)?;
        let path = folder.path.clone();
        fs::remove_dir(&path)?;
        fs::write(&path, "")?;
        drop(folder);
        assert_eq!(fs::read_dir(records.path())?.count(), 1);

        fs::remove_file(&path)?;
        fs::create_dir(&path)?;
        left::clear(records.path()).await?;
        assert!(!path.exists(), "{} stays", path.display());
        assert_eq!(fs::read_dir(records.path())?.count(), 0);
        Ok(())
    }

    /// The store is closed by then, so a call that gets its turn in the quit can't read what it needs.
    #[tokio::test]
    async fn r2_42_a_call_that_waits_for_its_turn_ends_when_the_app_quits() -> Result<(), CoreError>
    {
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
        tools.quit().await;
        let ended = waits.now_or_never().and_then(Result::err);
        assert_eq!(ended.map(|error| error.code()), Some(ErrorCode::Cancelled));
        Ok(())
    }
}
