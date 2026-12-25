//! The candidate's own command-line tools, each signed in to a plan they already pay for: where a
//! tool is, who is signed in to it, and how the app runs it (`coding-agent/specs/03-llm.md`
//! section 5.1). Every command that this file writes is free. Only `cli.rs` asks a tool for work.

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
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::Mutex;

use super::http::{REPLY_LIMIT, read_json, timeout, too_large};
use super::providers::CLAUDE_MODELS;
use crate::clock::{Clock, Deadline, TimedOut};
use crate::error::{CoreError, ErrorCode};

pub(super) const SYSTEM_FILE: &str = "system.md";

/// A tool that finds one of these pays by the key and not by the plan.
const KEYS: [&str; 8] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "OPENAI_API_KEY",
    "CODEX_API_KEY",
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
    "XAI_API_KEY",
    "GROK_API_KEY",
];

/// The shell can print a greeting first, so its `PATH` comes on the line after this one.
const NEXT_IS_THE_PATH: &str = "findsyoujobs-path";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Claude,
    Codex,
    Agy,
    Grok,
}

impl Tool {
    pub(super) fn program(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Agy => "agy",
            Self::Grok => "grok",
        }
    }

    /// What the candidate types to sign in to their plan.
    pub(super) fn sign_in(self) -> &'static str {
        match self {
            Self::Claude => "claude auth login",
            Self::Codex => "codex login",
            Self::Agy => "agy login",
            Self::Grok => "grok login",
        }
    }

    /// The maker's own page on how to install it.
    pub(super) fn install_page(self) -> &'static str {
        match self {
            Self::Claude => "https://code.claude.com/docs/en/setup",
            Self::Codex => "https://learn.chatgpt.com/docs/codex/cli",
            Self::Agy => "https://antigravity.google/docs/getting-started/?tab=cli",
            Self::Grok => "https://docs.grok.com/build/overview",
        }
    }
}

/// Where the app looks for the tools.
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
        Self {
            looks: Looks::WhereThisShellDoes(shell),
            path: Mutex::default(),
        }
    }

    pub fn in_folders(path: OsString) -> Self {
        Self {
            looks: Looks::In(path),
            path: Mutex::default(),
        }
    }

    /// The tool, or `None` when it is not on this computer. The shell is asked once, and again for a
    /// tool that is not there, because its installer can add a folder.
    pub async fn find(&self, clock: &Clock, tool: Tool) -> Result<Option<Installed>, CoreError> {
        let mut known = self.path.lock().await;
        let within = |path: &OsString| {
            let program = program(tool.program(), path)?;
            let path = path.clone();
            Some(Installed {
                tool,
                program,
                path,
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
fn program(name: &str, path: &OsStr) -> Option<PathBuf> {
    let names = match cfg!(windows) {
        true => vec![format!("{name}.exe"), format!("{name}.cmd")],
        false => vec![name.to_owned()],
    };
    env::split_paths(path)
        .filter(|folder| folder.is_absolute())
        .flat_map(|folder| {
            names
                .iter()
                .map(move |name| folder.join(name))
                .collect::<Vec<_>>()
        })
        .find(|program| program.is_file())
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

/// A tool on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub(super) tool: Tool,
    program: PathBuf,
    path: OsString,
}

/// Who is signed in to a tool.
#[derive(Debug, PartialEq, Eq)]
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
struct ClaudeStatus {
    logged_in: bool,
    auth_method: String,
    email: Option<String>,
    subscription_type: Option<String>,
}

#[derive(Deserialize)]
struct CodexModels {
    models: Vec<CodexModel>,
}

#[derive(Deserialize)]
struct CodexModel {
    slug: String,
    visibility: String,
}

impl Installed {
    /// Asks the tool's own free command. No command of `agy` or `grok` names the account.
    pub(super) async fn sign_in(&self, clock: &Clock) -> Result<SignIn, CoreError> {
        let named = |value: &Value| value.as_str().map(str::to_owned);
        let plan = SignIn::Plan {
            account: None,
            plan: None,
        };
        match self.tool {
            Tool::Claude => {
                let quit = self.ask(clock, &["auth", "status", "--json"]).await?;
                let status: ClaudeStatus = read_json(&quit.out, "claude's sign-in")?;
                Ok(match status.auth_method.as_str() {
                    _ if !status.logged_in => SignIn::Nobody,
                    "claude.ai" | "oauth_token" => SignIn::Plan {
                        account: status.email,
                        plan: status.subscription_type,
                    },
                    _ => SignIn::PaysPerCall,
                })
            }
            Tool::Codex => {
                let params = json!({ "refreshToken": false });
                let answer = self.ask_codex(clock, "account/read", params).await?;
                let account = answer["result"].get("account");
                let account = account.ok_or_else(|| unknown("codex names no account"))?;
                Ok(match account["type"].as_str() {
                    _ if account.is_null() => SignIn::Nobody,
                    Some("chatgpt") => SignIn::Plan {
                        account: named(&account["email"]),
                        plan: named(&account["planType"]),
                    },
                    _ => SignIn::PaysPerCall,
                })
            }
            Tool::Agy => {
                let quit = self.ask(clock, &["models"]).await?;
                match (quit.code, quit.says("sign in")) {
                    (Some(0), _) if !first_words(&quit.out, '\t').is_empty() => Ok(plan),
                    (_, true) => Ok(SignIn::Nobody),
                    _ => Err(quit.unknown("agy")),
                }
            }
            Tool::Grok => {
                let quit = self.ask(clock, &["models"]).await?;
                if quit.says("You are logged in") {
                    Ok(plan)
                } else if quit.says("You are not authenticated") {
                    Ok(SignIn::Nobody)
                } else if quit.says("You are authenticated") {
                    Ok(SignIn::PaysPerCall)
                } else {
                    Err(quit.unknown("grok"))
                }
            }
        }
    }

    /// The models that the account may use. `claude` has no command that lists them, so its list is
    /// the app's own.
    pub(super) async fn models(&self, clock: &Clock) -> Result<Vec<String>, CoreError> {
        Ok(match self.tool {
            Tool::Claude => CLAUDE_MODELS
                .iter()
                .map(|&model| model.to_owned())
                .collect(),
            Tool::Codex => {
                let quit = self.ask(clock, &["debug", "models"]).await?;
                let list: CodexModels = read_json(&quit.out, "codex's list of models")?;
                let shown = list.models.into_iter();
                let shown = shown.filter(|model| model.visibility == "list");
                shown.map(|model| model.slug).collect()
            }
            Tool::Agy => first_words(&self.ask(clock, &["models"]).await?.out, '\t'),
            Tool::Grok => {
                let quit = self.ask(clock, &["models"]).await?;
                let listed = String::from_utf8_lossy(&quit.out);
                let listed = listed.lines().filter_map(|line| {
                    let line = line.trim_start();
                    line.strip_prefix("* ").or(line.strip_prefix("- "))
                });
                let names = listed.filter_map(|line| line.split_whitespace().next());
                names.map(str::to_owned).collect()
            }
        })
    }

    /// When a plan that is used up serves again, in ms since 1970. `None` when it is not used up, or
    /// when the tool has no command that says so.
    pub(super) async fn resets_at(&self, clock: &Clock) -> Result<Option<i64>, CoreError> {
        match self.tool {
            Tool::Codex => {
                let answer = self
                    .ask_codex(clock, "account/rateLimits/read", json!({}))
                    .await?;
                let limits = &answer["result"]["rateLimits"];
                let windows = [&limits["primary"], &limits["secondary"]].into_iter();
                let full = windows.filter(|window| window["usedPercent"].as_f64() >= Some(100.0));
                Ok(full.filter_map(|window| seconds(&window["resetsAt"])).max())
            }
            Tool::Agy => {
                let quit = self.ask(clock, &["usage", "--json"]).await?;
                let usage: Value = read_json(&quit.out, "agy's usage")?;
                let groups = usage["command"]["data"]["groups"].as_array();
                let shares = groups
                    .into_iter()
                    .flatten()
                    .filter_map(|group| group["buckets"].as_array())
                    .flatten()
                    .filter(|share| share["remaining_fraction"].as_f64() == Some(0.0));
                let resets = shares.filter_map(|share| {
                    let time = OffsetDateTime::parse(share["reset_time"].as_str()?, &Rfc3339);
                    Some(time.ok()?.unix_timestamp() * 1_000)
                });
                Ok(resets.max())
            }
            Tool::Claude | Tool::Grok => Ok(None),
        }
    }

    /// Runs a free command to its end.
    pub(super) async fn ask(&self, clock: &Clock, args: &[&str]) -> Result<Quit, CoreError> {
        let start = Start {
            args: args.iter().map(|&arg| arg.to_owned()).collect(),
            ..Start::default()
        };
        let mut out = Vec::new();
        let hear = |line: &[u8]| {
            out.extend_from_slice(line);
            out.push(b'\n');
            Ok(ControlFlow::<()>::Continue(()))
        };
        let end = self
            .within(clock, Deadline::CLI_STATUS, start, hear)
            .await?;
        match end {
            End::Quit(quit) => Ok(Quit { out, ..quit }),
            End::Said(()) => Err(unknown("a free command was stopped")),
        }
    }

    /// Asks the server inside `codex`, which reads no token of the candidate's to the app. It answers
    /// only while its standard input stays open.
    async fn ask_codex(
        &self,
        clock: &Clock,
        method: &str,
        params: Value,
    ) -> Result<Value, CoreError> {
        let client = json!({ "name": "findsyoujobs", "version": env!("CARGO_PKG_VERSION") });
        let messages = [
            json!({ "id": 0, "method": "initialize", "params": { "clientInfo": client } }),
            json!({ "method": "initialized" }),
            json!({ "id": 1, "method": method, "params": params }),
        ];
        let start = Start {
            args: vec!["app-server".to_owned()],
            input: messages.map(|message| format!("{message}\n")).concat(),
            stays_open: true,
            ..Start::default()
        };
        let hear = |line: &[u8]| {
            let message: Value = read_json(line, "codex's answer")?;
            Ok(match message["id"] == 1 {
                true => ControlFlow::Break(message),
                false => ControlFlow::Continue(()),
            })
        };
        match self
            .within(clock, Deadline::CLI_STATUS, start, hear)
            .await?
        {
            End::Said(answer) => Ok(answer),
            End::Quit(quit) => Err(quit.unknown("codex")),
        }
    }

    /// Runs the tool until it ends, or until `hear` breaks at a line of its output. If the app stops
    /// it first, everything it started stops too.
    pub(super) async fn within<T>(
        &self,
        clock: &Clock,
        limit: Deadline,
        start: Start,
        hear: impl FnMut(&[u8]) -> Result<ControlFlow<T>, CoreError>,
    ) -> Result<End<T>, CoreError> {
        let ended = clock.within(limit, run(&self.program, Some(&self.path), start, hear));
        ended.await.map_err(|TimedOut| {
            let name = self.tool.program();
            timeout(&format!("{name} did not end before the deadline"))
        })?
    }
}

fn seconds(value: &Value) -> Option<i64> {
    value.as_i64()?.checked_mul(1_000)
}

fn first_words(out: &[u8], end: char) -> Vec<String> {
    let out = String::from_utf8_lossy(out);
    let lines = out.lines().filter_map(|line| line.split_once(end));
    lines.map(|(word, _)| word.to_owned()).collect()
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
    /// Whether its standard input stays open after `input`.
    pub stays_open: bool,
}

pub(super) enum End<T> {
    Said(T),
    Quit(Quit),
}

/// How a program ended by itself.
pub(super) struct Quit {
    pub code: Option<i32>,
    out: Vec<u8>,
    err: String,
}

impl Quit {
    fn says(&self, words: &str) -> bool {
        self.err.contains(words) || String::from_utf8_lossy(&self.out).contains(words)
    }

    /// The last thing it complained about.
    pub fn complaint(&self) -> &str {
        let lines = self.err.lines().map(str::trim);
        lines
            .rev()
            .find(|line| !line.is_empty())
            .unwrap_or("nothing")
    }

    fn unknown(&self, name: &str) -> CoreError {
        let (code, words) = (self.code, self.complaint());
        unknown(&format!("{name} ended with {code:?} and said: {words}"))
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
        Ok(start.stays_open.then_some(stdin))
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
    let err = match tokio::try_join!(tell, listen, complain) {
        Ok((_, (), err)) => err,
        Err(Stop::Said(said)) => return Ok(End::Said(said)),
        Err(Stop::Failed(error)) => return Err(error),
    };
    let status = tree.child.wait().await.map_err(broken)?;
    tree.has_ended = true;
    Ok(End::Quit(Quit {
        code: status.code(),
        out: Vec::new(),
        err,
    }))
}

/// A program and everything it started. They end with this value.
struct Tree {
    child: Box<dyn ChildWrapper>,
    has_ended: bool,
}

impl Drop for Tree {
    fn drop(&mut self) {
        if !self.has_ended
            && let Err(error) = self.child.start_kill()
        {
            eprintln!("a command-line tool ended before the app ended it: {error}");
        }
    }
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
