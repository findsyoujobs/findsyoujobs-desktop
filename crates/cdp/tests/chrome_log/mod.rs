use std::fs::{self, File};
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use crate::waits::{Failure, MINUTE};

/// The log of 1 Chrome. Each process of that Chrome holds it open, so it ends when the last of them does.
/// When it drops, it prints its last lines, which a test program shows only for a test that failed.
pub struct Log {
    path: PathBuf,
    text: Arc<Mutex<String>>,
    ended: Receiver<io::Result<()>>,
}

impl Log {
    /// The log at `path`, and the file that a Chrome writes it to.
    pub fn new(path: &Path) -> Result<(Self, File), Failure> {
        let made = Command::new("mkfifo").arg(path).status()?;
        assert!(made.success(), "mkfifo: {made}");
        let write = File::options().read(true).write(true).open(path)?;
        let mut lines = BufReader::new(File::open(path)?).lines();
        let text = Arc::new(Mutex::new(String::new()));
        let kept = Arc::clone(&text);
        let (sender, ended) = mpsc::channel();
        thread::spawn(move || {
            sender.send(lines.try_for_each(|line| {
                let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                kept.push_str(&line?);
                kept.push('\n');
                Ok(())
            }))
        });
        let path = path.to_owned();
        Ok((Self { path, text, ended }, write))
    }

    #[allow(
        clippy::disallowed_methods,
        reason = "the wait is on the end of the last process, and a process that stays fails the test instead of hanging it"
    )]
    pub fn wait_until_every_process_is_gone(&self) -> Result<String, Failure> {
        end_crash_handlers(&self.path)?;
        let ended = self.ended.recv_timeout(MINUTE);
        if ended.is_err() {
            eprintln!("These processes still run:\n{}", self.processes()?);
        }
        ended??;
        Ok(self.text())
    }

    /// Each process that names the log's folder, with its state. `U` is a wait in the kernel, where no kill reaches it.
    fn processes(&self) -> Result<String, Failure> {
        let folder = self.path.parent().ok_or("the log is in no folder")?;
        let folder = folder.display().to_string();
        let listed = Command::new("ps")
            .args(["-axww", "-o", "pid=,stat=,etime=,command="])
            .output()?;
        let listed = String::from_utf8_lossy(&listed.stdout);
        let ours: Vec<&str> = listed
            .lines()
            .filter(|line| line.contains(&folder))
            .collect();
        Ok(ours.join("\n"))
    }

    fn text(&self) -> String {
        let text = self.text.lock().unwrap_or_else(PoisonError::into_inner);
        text.clone()
    }
}

impl Drop for Log {
    fn drop(&mut self) {
        let text = self.text();
        let lines: Vec<&str> = text.lines().collect();
        let last = &lines[lines.len().saturating_sub(40)..];
        if !last.is_empty() {
            let last = last.join("\n");
            eprintln!("The last lines of {}:\n{last}", self.path.display());
        }
    }
}

/// Ends the crash handlers of the Chromes that log to `log`, once those Chromes ended.
///
/// On macOS each Chrome starts a crash handler, which has Chrome's log open and stays for up to a
/// minute or more after Chrome. So the end of the log would tell when the handler ends. A Chrome that
/// still runs starts its handler again.
///
/// `lsof` writes to a file, because macOS lets a process that starts at the same time inherit a pipe.
fn end_crash_handlers(log: &Path) -> Result<(), Failure> {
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
