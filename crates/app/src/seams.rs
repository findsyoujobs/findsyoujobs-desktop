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
use findsyoujobs_core::dispatch::OpenLink;
use findsyoujobs_core::mail::Postbox;
use findsyoujobs_mail::oauth::App;
use findsyoujobs_mail::trust::Trust;

pub use findsyoujobs_core::seams::{CHROME, CLOCK, GOOGLE, LINKS, MAIL_AUTHORITY};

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

/// The clock seam. `start` is the value of `FINDSYOUJOBS_CLOCK`: the wall time in ms since 1970
/// that the app's clock stands at until a line of `lines` moves it. When the variable is unset,
/// the app keeps `real`. A wrong line ends the app, because the test that sent it means nothing.
pub fn clock(
    real: Clock,
    start: Option<OsString>,
    lines: impl BufRead + Send + 'static,
) -> Result<Clock, SeamError> {
    let Some(start) = start else {
        return Ok(real);
    };
    let Some(now_ms) = start.to_str().and_then(|ms| ms.parse().ok()) else {
        return Err(SeamError::NotATime(start));
    };
    let (clock, seam) = Clock::seam(now_ms, real.running());
    thread::spawn(move || {
        if let Err(error) = follow(&seam, lines) {
            eprintln!("{error}");
            process::exit(1);
        }
    });
    Ok(clock)
}

/// The mail seam. `file` is the value of `FINDSYOUJOBS_MAIL_AUTHORITY`: the certificate, as DER, of the
/// only authority whose mail server the app trusts. `google` is the value of `FINDSYOUJOBS_GOOGLE`: the
/// address of the program that stands in for Google, with a slash at its end.
pub fn postbox(file: &OsStr, google: Option<String>) -> Result<Postbox, Box<dyn error::Error>> {
    let postbox = Postbox::trusting(Trust::only(&fs::read(file)?)?);
    let Some(google) = google else {
        return Ok(postbox);
    };
    Ok(postbox.at_google(App {
        id: "an-app.apps.googleusercontent.com".to_owned(),
        secret: "an-app-secret".to_owned(),
        consent: format!("{google}o/oauth2/v2/auth").parse()?,
        tokens: format!("{google}token").parse()?,
        revoke: format!("{google}revoke").parse()?,
        api: format!("{google}gmail/v1/users/me/").parse()?,
    }))
}

/// The link seam. `listener` is the value of `FINDSYOUJOBS_LINKS`: the address of the program that
/// hears each link on a line of its own, in place of the user's browser.
pub fn links(listener: String) -> OpenLink {
    Arc::new(move |link| writeln!(TcpStream::connect(&listener)?, "{}", link.as_str()))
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
