use std::error::Error;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io};

use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::llm::Tools;
use serde_json::{Value, json};
use tempfile::TempDir;

pub type Outcome = Result<(), Box<dyn Error>>;

/// 2026-12-23 00:00:00 UTC.
pub const START: i64 = 1_797_984_000_000;
pub const SYSTEM: &str = "THE SYSTEM'S OWN WORDS";
pub const PROMPT: &str = "THE PROMPT'S OWN WORDS";

pub const CLAUDE: &str = "claude";
/// A folder of fake tools, the only one that the app looks in.
pub struct Folder(TempDir);

impl Folder {
    pub fn new() -> io::Result<Self> {
        TempDir::new().map(Self)
    }

    pub fn path(&self) -> &Path {
        self.0.path()
    }

    pub fn tools(&self) -> Tools {
        Tools::in_folders(OsString::from(self.path()))
    }

    /// Puts the tool `name` in the folder, or changes what it plays.
    pub fn install(&self, name: &str, plays: &Value) -> io::Result<()> {
        fs::write(self.path().join(format!("{name}.json")), plays.to_string())?;
        let program = self.program(name);
        if program.exists() {
            return Ok(());
        }
        let fake = env!("CARGO_BIN_EXE_fake_cli");
        #[cfg(unix)]
        std::os::unix::fs::symlink(fake, program)?;
        #[cfg(windows)]
        fs::copy(fake, program)?;
        Ok(())
    }

    fn program(&self, name: &str) -> PathBuf {
        self.path()
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    }

    /// What each start of the tool was given, the oldest first.
    pub fn log(&self, name: &str) -> Result<Vec<Value>, Box<dyn Error>> {
        let log = self.path().join(format!("{name}.log"));
        if !log.exists() {
            return Ok(Vec::new());
        }
        let text = fs::read_to_string(log)?;
        let whole = text
            .split_inclusive('\n')
            .filter(|line| line.ends_with('\n'));
        Ok(whole.map(serde_json::from_str).collect::<Result<_, _>>()?)
    }
}

pub fn has(start: &Value, word: &str) -> bool {
    let args = start["args"].as_array();
    args.is_some_and(|args| args.iter().any(|arg| arg == word))
}

/// The tools in 1 folder, on a clock that a test moves.
pub struct Rig {
    pub folder: Folder,
    pub clock: Clock,
    pub tools: Tools,
}

impl Rig {
    pub fn new() -> Result<Self, Box<dyn Error>> {
        let (clock, _) = Clock::seam(START, 0);
        let folder = Folder::new()?;
        Ok(Self {
            tools: folder.tools(),
            folder,
            clock,
        })
    }
}

/// Ends with `event`, or fails once 20 s pass, so an app that never brings it fails its test.
#[expect(
    clippy::disallowed_methods,
    reason = "a tool that never ends must fail its test and not hang it. A test that passes ends on the event"
)]
pub async fn soon<T>(event: impl Future<Output = T>) -> Result<T, Box<dyn Error>> {
    Ok(tokio::time::timeout(Duration::from_secs(20), event).await?)
}

/// The run of the free command that says who is signed in.
pub fn status(says: Value) -> Value {
    json!({ "on": ["auth", "status"], "out": says.to_string() })
}

pub fn signed_in() -> Value {
    status(json!({
        "loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty",
        "email": "someone@example.com", "subscriptionType": "pro",
    }))
}

pub fn signed_out() -> Value {
    let mut out = status(json!({ "loggedIn": false, "authMethod": "none" }));
    out["exit"] = json!(1);
    out
}

pub fn pays_by_key() -> Value {
    status(json!({ "loggedIn": true, "authMethod": "api_key" }))
}
