use std::error::Error;
use std::ffi::OsString;
use std::io::{self, BufRead, BufReader};
use std::process::{Command, Stdio};
use std::thread;

use tempfile::TempDir;

use super::real_window::Helper;

const SOCKET: &str = "findsyoujobs";
/// Weston listens on its socket before it loads this module.
const STANDS: &str = "desktop-shell.so";

/// A Linux desktop on Wayland, whose compositor draws on no screen.
pub struct Wayland {
    _compositor: Helper,
    folder: TempDir,
}

impl Wayland {
    pub fn start() -> Result<Self, Box<dyn Error>> {
        let folder = TempDir::new()?;
        let mut compositor = Helper(
            Command::new("weston")
                .args(["--backend=headless-backend.so", "--no-config"])
                .args(["--width=1920", "--height=1080", "--socket", SOCKET])
                .env("XDG_RUNTIME_DIR", folder.path())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|error| format!("Weston did not start: {error}"))?,
        );
        let log = compositor.0.stderr.take().ok_or("Weston has no stderr")?;
        let mut log = BufReader::new(log);
        let mut line = String::new();
        while !line.contains(STANDS) {
            line.clear();
            if log.read_line(&mut line)? == 0 {
                return Err("Weston ended before its desktop stood".into());
            }
        }
        thread::spawn(move || io::copy(&mut log, &mut io::stderr()));
        Ok(Self {
            _compositor: compositor,
            folder,
        })
    }

    pub fn env(&self) -> [(&'static str, OsString); 4] {
        [
            ("XDG_RUNTIME_DIR", self.folder.path().into()),
            ("WAYLAND_DISPLAY", SOCKET.into()),
            ("GDK_BACKEND", "wayland".into()),
            ("DBUS_SESSION_BUS_ADDRESS", "disabled:".into()),
        ]
    }
}
