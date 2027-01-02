//! The test seams of `coding-agent/docs/test.md` section 6.1. They compile only under the
//! `test-seams` feature, so a release build holds none of this code.

use std::ffi::{OsStr, OsString};
use std::io::{self, BufRead, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use std::{error, fmt, fs, process, thread};

use findsyoujobs_core::browser::Host;
use findsyoujobs_core::clock::{Clock, Seam};
use findsyoujobs_core::dispatch::{OpenFolder, OpenLink};
use findsyoujobs_core::mail::Postbox;
use findsyoujobs_mail::oauth::App;
use findsyoujobs_mail::trust::Trust;
use tauri::Url;

pub use findsyoujobs_core::seams::{CHROME, CLOCK, GOOGLE, LINKS, MAIL_AUTHORITY, MICROSOFT};

#[derive(Debug)]
pub enum SeamError {
    NotATime(OsString),
    NotAClockLine(String),
    UnreadableLine(io::Error),
}

impl fmt::Display for SeamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotATime(value) => write!(
                f,
                "{CLOCK} is {value:?}, which is not a whole number of ms since 1970"
            ),
            Self::NotAClockLine(line) => write!(
                f,
                "{line:?} is no clock line, which is move, run or sleep and a number of ms"
            ),
            Self::UnreadableLine(error) => {
                write!(f, "a clock line could not be read: {error}")
            }
        }
    }
}

impl std::error::Error for SeamError {}

/// The start of the clock seam. `value` is the value of `FINDSYOUJOBS_CLOCK`, a wall time in ms since
/// 1970, and `None` when the variable is unset. The app reads it before it opens its store, so a start
/// it refuses changes nothing in the data folder.
pub fn start(value: Option<OsString>) -> Result<Option<i64>, SeamError> {
    let Some(value) = value else {
        return Ok(None);
    };
    match value.to_str().and_then(|ms| ms.parse().ok()) {
        Some(now_ms) => Ok(Some(now_ms)),
        None => Err(SeamError::NotATime(value)),
    }
}

/// The clock seam. The app's clock stands at `start` until a line of `lines` moves it. With no
/// `start`, the app keeps `real`. A wrong line ends the app, because the test that sent it means
/// nothing.
pub fn clock(real: Clock, start: Option<i64>, lines: impl BufRead + Send + 'static) -> Clock {
    let Some(now_ms) = start else {
        return real;
    };
    let (clock, seam) = Clock::seam(now_ms, real.running());
    thread::spawn(move || {
        if let Err(error) = follow(&seam, lines) {
            eprintln!("{error}");
            process::exit(1);
        }
    });
    clock
}

/// The mail seam. `file` is the value of `FINDSYOUJOBS_MAIL_AUTHORITY`: the certificate, as DER, of the
/// only authority whose mail server the app trusts. `google` and `microsoft` are the values of
/// `FINDSYOUJOBS_GOOGLE` and `FINDSYOUJOBS_MICROSOFT`: the address of the program that stands in for each.
pub fn postbox(
    file: &OsStr,
    google: Option<String>,
    microsoft: Option<String>,
) -> Result<Postbox, Box<dyn error::Error>> {
    let mut postbox = Postbox::trusting(Trust::only(&fs::read(file)?)?);
    if let Some(at) = google {
        let app = App::google("an-app.apps.googleusercontent.com", "an-app-secret")?;
        postbox = postbox.at_google(standing_in(&at, app)?);
    }
    if let Some(at) = microsoft {
        let app = App::microsoft("11112222-bbbb-3333-cccc-4444dddd5555")?;
        postbox = postbox.at_microsoft(standing_in(&at, app)?);
    }
    Ok(postbox)
}

/// `app` at the program that stands in for its provider, with the paths of the real one.
fn standing_in(at: &str, app: App) -> Result<App, Box<dyn error::Error>> {
    let at = Url::parse(at)?;
    let here = |mut real: Url| -> Result<Url, Box<dyn error::Error>> {
        real.set_host(at.host_str())?;
        real.set_port(at.port()).map_err(|()| "it has no port")?;
        Ok(real)
    };
    Ok(App {
        consent: here(app.consent)?,
        tokens: here(app.tokens)?,
        revoke: app.revoke.map(here).transpose()?,
        api: here(app.api)?,
        ..app
    })
}

/// The link seam. `listener` is the value of `FINDSYOUJOBS_LINKS`: the address of the program that
/// hears each link on a line of its own, in place of the user's browser.
pub fn links(listener: String) -> OpenLink {
    Arc::new(move |link| writeln!(TcpStream::connect(&listener)?, "{}", link.as_str()))
}

/// The same listener hears each folder that the app would show, as its path on a line of its own.
pub fn folders(listener: String) -> OpenFolder {
    Arc::new(move |folder| writeln!(TcpStream::connect(&listener)?, "{}", folder.display()))
}

/// The Chrome path seam. `chrome` is the value of `FINDSYOUJOBS_CHROME`: the only place where the app
/// looks for Google Chrome.
pub fn browser(chrome: OsString, data_folder: &Path, clock: &Arc<Clock>) -> Arc<Host> {
    let host = Host::new(vec![chrome.into()], data_folder, Arc::clone(clock));
    Arc::new(host)
}

/// Moves the clock by each line until the lines end: `move <ms>`, `run <ms>` or `sleep <ms>`.
pub fn follow(seam: &Seam, lines: impl BufRead) -> Result<(), SeamError> {
    for line in lines.lines() {
        let line = line.map_err(SeamError::UnreadableLine)?;
        if apply(seam, &line).is_none() {
            return Err(SeamError::NotAClockLine(line));
        }
    }
    Ok(())
}

fn apply(seam: &Seam, line: &str) -> Option<()> {
    let (verb, ms) = line.split_once(' ')?;
    match verb {
        "move" => seam.move_wall(ms.parse().ok()?),
        "run" => seam.run(Duration::from_millis(ms.parse().ok()?)),
        "sleep" => seam.sleep(Duration::from_millis(ms.parse().ok()?)),
        _ => return None,
    }
    Some(())
}
