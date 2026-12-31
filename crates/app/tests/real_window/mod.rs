use std::error::Error;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use tauri::{App, Context, Wry};

/// This limit ends a test that hangs. About 11 minutes after a Windows machine of GitHub starts, its
/// Storage Service reads the disk for up to 52 s, and no window opens in that time.
/// <https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/52969713196>
pub const HANG: Duration = Duration::from_mins(3);

/// The app's own context with its window hidden.
pub fn unseen_context() -> Context<Wry> {
    let mut context = tauri::generate_context!(test = true);
    for window in &mut context.config_mut().app.windows {
        window.visible = false;
        window.focus = false;
    }
    context
}

pub fn keep_out_of_the_dock(_app: &mut App) {
    #[cfg(target_os = "macos")]
    _app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
}

pub struct Helper(pub Child);

impl Drop for Helper {
    fn drop(&mut self) {
        if let Err(error) = self.0.kill().and_then(|()| self.0.wait()) {
            eprintln!("a helper process still runs: {error}");
        }
    }
}

/// On Linux the child draws on its own X server, so the test needs no desktop. It gets no session
/// bus. systemd starts the desktop portal of that bus without this server's `DISPLAY`, so the portal
/// never answers, and GTK holds the app's start for 35 s.
pub struct Screen(Option<(Helper, String)>);

impl Screen {
    pub fn start() -> Result<Self, Box<dyn Error>> {
        if !cfg!(target_os = "linux") {
            return Ok(Self(None));
        }
        let mut server = Helper(
            Command::new("Xvfb")
                .args(["-displayfd", "1"])
                .stdout(Stdio::piped())
                .spawn()
                .map_err(|error| format!("Xvfb did not start: {error}"))?,
        );
        let mut number = String::new();
        let output = server.0.stdout.take().ok_or("Xvfb has no stdout")?;
        BufReader::new(output).read_line(&mut number)?;
        Ok(Self(Some((server, format!(":{}", number.trim())))))
    }

    pub fn env(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().flat_map(|(_, name)| {
            [
                ("DISPLAY", name.as_str()),
                ("DBUS_SESSION_BUS_ADDRESS", "disabled:"),
            ]
        })
    }
}
