use std::io;
use std::sync::{Arc, Mutex};

use time::OffsetDateTime;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;

use crate::{Folder, Held, Kept, State, locked};

pub async fn listen(listener: TcpListener, acceptor: TlsAcceptor, state: Arc<Mutex<State>>) {
    while let Ok((stream, _)) = listener.accept().await {
        locked(&state).connections += 1;
        let (acceptor, state) = (acceptor.clone(), Arc::clone(&state));
        tokio::spawn(async move {
            let talked = talk(stream, acceptor, &state).await;
            if let Err(error) = talked.or_else(left) {
                eprintln!("a session with the fake mail server broke: {error}");
            }
        });
    }
}

/// A client may leave without a goodbye.
fn left(error: io::Error) -> io::Result<()> {
    match error.kind() {
        io::ErrorKind::UnexpectedEof => Ok(()),
        _ => Err(error),
    }
}

async fn talk(stream: TcpStream, tls: TlsAcceptor, state: &Mutex<State>) -> io::Result<()> {
    let mut stream = BufReader::new(tls.accept(stream).await?);
    stream.write_all(b"* OK the fake is ready\r\n").await?;
    stream.flush().await?;
    let mut opened = None;
    let mut line = String::new();
    while stream.read_line(&mut line).await? > 0 {
        let Some((tag, command)) = line.trim_end().split_once(' ') else {
            return Ok(());
        };
        let held = locked(state)
            .held
            .take_if(|held| command.contains(&held.command));
        if let Some(Held {
            reached, goes_on, ..
        }) = held
        {
            reached.send(()).unwrap_or_default();
            goes_on.await.unwrap_or_default();
        }
        let answer = {
            let mut state = locked(state);
            let logged = match command.starts_with("LOGIN ") {
                true => "LOGIN",
                false => command,
            };
            state.commands.push(logged.to_owned());
            let breaks_on = state.breaks_on.as_deref();
            match breaks_on.is_some_and(|text| command.contains(text)) {
                true => None,
                false => Some(answer(&state, &mut opened, command)),
            }
        };
        let Some((mut lines, end)) = answer else {
            return Ok(());
        };
        lines.extend(format!("{tag} {end}\r\n").into_bytes());
        stream.write_all(&lines).await?;
        stream.flush().await?;
        line.clear();
    }
    Ok(())
}

fn answer(state: &State, opened: &mut Option<String>, command: &str) -> (Vec<u8>, String) {
    let ok = |lines: String| (lines.into_bytes(), "OK done".to_owned());
    let no = |why: &str| (Vec::new(), format!("NO {why}"));
    let words: Vec<&str> = command.splitn(4, ' ').collect();
    let folder = |name: &Option<String>| {
        let name = name.as_deref()?;
        state.folders.iter().find(|folder| folder.name == name)
    };
    match words[..] {
        ["LOGIN", address, password] => match &state.refusal {
            Some(refusal) => no(refusal),
            None if quoted(address) == state.address && quoted(password) == state.password => {
                ok(String::new())
            }
            None => no("[AUTHENTICATIONFAILED] Invalid credentials"),
        },
        ["LIST", ..] => ok(state
            .folders
            .iter()
            .map(|folder| {
                format!(
                    "* LIST ({}) \"/\" \"{}\"\r\n",
                    folder.attributes, folder.name
                )
            })
            .collect()),
        ["EXAMINE", ..] => {
            let name = quoted(command.trim_start_matches("EXAMINE "));
            *opened = state.closed.is_none().then_some(name);
            match folder(opened) {
                Some(folder) => ok(format!(
                    "* {} EXISTS\r\n* OK [UIDVALIDITY {}] is valid\r\n",
                    folder.mails.len(),
                    folder.uid_validity
                )),
                None => no(state.closed.as_deref().unwrap_or("[NONEXISTENT] none")),
            }
        }
        ["UID", "SEARCH", by, value] => match folder(opened) {
            Some(folder) => ok(search(folder, by, value)),
            None => no("open a folder first"),
        },
        ["UID", "FETCH", uids, query] => match folder(opened) {
            Some(folder) => (fetch(folder, uids, query), "OK done".to_owned()),
            None => no("open a folder first"),
        },
        ["LOGOUT"] => ok("* BYE\r\n".to_owned()),
        _ => (Vec::new(), "BAD the fake does not know this".to_owned()),
    }
}

fn quoted(word: &str) -> String {
    word.trim_matches('"')
        .replace("\\\"", "\"")
        .replace("\\\\", "\\")
}

fn date(mail: &Kept) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(mail.received_at.div_euclid(1_000))
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

/// `n:*` always finds the last mail, below `n` too, as every real server does.
fn search(folder: &Folder, by: &str, value: &str) -> String {
    let last = folder.mails.last().map_or(0, |mail| mail.uid);
    let is_found = |mail: &&Kept| match by {
        "UID" => {
            let first = value.split(':').next().and_then(|uid| uid.parse().ok());
            mail.uid >= first.unwrap_or(u32::MAX).min(last)
        }
        _ => written(value).is_some_and(|since| {
            let at = date(mail);
            (at.year(), u8::from(at.month()), at.day()) >= since
        }),
    };
    let found = folder.mails.iter().filter(is_found);
    let uids: String = found.map(|mail| format!(" {}", mail.uid)).collect();
    format!("* SEARCH{uids}\r\n")
}

const MONTHS: &str = "JanFebMarAprMayJunJulAugSepOctNovDec";

fn written(day: &str) -> Option<(i32, u8, u8)> {
    let mut parts = day.split('-');
    let date = parts.next()?.parse().ok()?;
    let month = MONTHS.find(parts.next()?)? / 3 + 1;
    Some((parts.next()?.parse().ok()?, u8::try_from(month).ok()?, date))
}

fn fetch(folder: &Folder, uids: &str, query: &str) -> Vec<u8> {
    let uids: Vec<u32> = uids.split(',').filter_map(|uid| uid.parse().ok()).collect();
    let mut lines = Vec::new();
    for (place, mail) in (1..).zip(&folder.mails) {
        if !uids.contains(&mail.uid) {
            continue;
        }
        let (part, body) = match query.contains("HEADER.FIELDS") {
            true => (
                "BODY[HEADER.FIELDS (FROM SUBJECT MESSAGE-ID)]",
                head(&mail.raw),
            ),
            false => ("BODY[]<0>", mail.raw.clone()),
        };
        let at = date(mail);
        let month = &at.month().to_string()[..3];
        let day = format!("{:02}-{month}-{}", at.day(), at.year());
        let time = format!("{:02}:{:02}:{:02}", at.hour(), at.minute(), at.second());
        let start = format!(
            "* {place} FETCH (UID {} INTERNALDATE \"{day} {time} +0000\" {part} {{{}}}\r\n",
            mail.uid,
            body.len()
        );
        lines.extend(start.into_bytes());
        lines.extend(body);
        lines.extend(b")\r\n");
    }
    lines
}

/// The lines that a reader asked for, each with the lines that continue it.
fn head(raw: &[u8]) -> Vec<u8> {
    let mut lines = Vec::new();
    let mut is_asked = false;
    for line in raw.split_inclusive(|byte| *byte == b'\n') {
        if line.trim_ascii().is_empty() {
            break;
        }
        if !line.starts_with(b" ") && !line.starts_with(b"\t") {
            let name = line.split(|byte| *byte == b':').next().unwrap_or_default();
            let asked: [&[u8]; 3] = [b"from", b"subject", b"message-id"];
            is_asked = asked.contains(&name.to_ascii_lowercase().as_slice());
        }
        if is_asked {
            lines.extend(line);
        }
    }
    lines.extend(b"\r\n");
    lines
}
