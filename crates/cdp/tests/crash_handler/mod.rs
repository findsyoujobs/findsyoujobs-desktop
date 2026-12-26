use std::fs::{self, File};
use std::path::Path;
use std::process::Command;

use crate::waits::Failure;

/// Ends the crash handlers of the Chromes that log to `log`, once those Chromes ended.
///
/// On macOS each Chrome starts a crash handler, which has Chrome's log open and stays for up to a
/// minute or more after Chrome. So the end of the log would tell when the handler ends. A Chrome that
/// still runs starts its handler again.
///
/// `lsof` writes to a file, because macOS lets a process that starts at the same time inherit a pipe.
pub fn end_crash_handlers(log: &Path) -> Result<(), Failure> {
    if !cfg!(target_os = "macos") {
        return Ok(());
    }
    let open = log.with_extension("lsof");
    Command::new("lsof")
        .args(["-n", "-P", "-w", "-a", "-c", "chrome_crashpad"])
        .args(["-d", "2", "-F", "pn"])
        .stdout(File::create(&open)?)
        .status()?;
    let open = fs::read_to_string(open)?;
    let its_log = format!("n{}", log.canonicalize()?.display());
    let mut handler = None;
    for line in open.lines() {
        if let Some(pid) = line.strip_prefix('p') {
            handler = Some(pid);
        } else if line == its_log
            && let Some(pid) = handler
        {
            Command::new("kill").args(["-KILL", pid]).status()?;
        }
    }
    Ok(())
}
