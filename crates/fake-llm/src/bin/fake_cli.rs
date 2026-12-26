//! Acts as the command-line tool that its own file is named after. It plays the first run of
//! `<name>.json` beside it whose words `on` are all among its arguments, and adds what it was given
//! to `<name>.log`, 1 line of JSON per start.

use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, exit};
use std::{env, thread};

use serde::Deserialize;
use serde_json::json;

const GRANDCHILD: &str = "--be-a-grandchild-of";

#[derive(Deserialize)]
struct Play {
    #[serde(default)]
    on: Vec<String>,
    /// How many lines of standard input it reads. It reads to the end when this is left out.
    reads: Option<usize>,
    /// An address that this process connects to, and holds open for as long as it lives.
    alive: Option<String>,
    /// It says nothing until the other end of `alive` closes.
    #[serde(default)]
    waits: bool,
    /// The same for a child of this process.
    child: Option<String>,
    #[serde(default)]
    out: String,
    #[serde(default)]
    err: String,
    #[serde(default)]
    exit: i32,
    /// It never ends by itself.
    #[serde(default)]
    hangs: bool,
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut words = env::args_os();
    let me = PathBuf::from(words.next().ok_or("no name")?);
    let args: Vec<OsString> = words.collect();
    if let [flag, address] = args.as_slice()
        && flag == GRANDCHILD
    {
        let address = address.to_str().ok_or("no address")?;
        let _open = TcpStream::connect(address)?;
        println!("connected");
        hang();
    }

    let plays: Vec<Play> = serde_json::from_slice(&fs::read(me.with_extension("json"))?)?;
    let has = |word: &String| args.iter().any(|arg| arg == word.as_str());
    let play = plays
        .into_iter()
        .find(|play| play.on.iter().all(has))
        .ok_or("no run is for these arguments")?;
    log(&me, &args, &read(play.reads)?)?;
    let mut open = play.alive.map(TcpStream::connect).transpose()?;
    if let Some(address) = play.child {
        let mut child = Command::new(&me);
        let child = child.args([GRANDCHILD, &address]).stdout(Stdio::piped());
        let words = child.spawn()?.stdout.ok_or("the child has no output")?;
        BufReader::new(words).read_line(&mut String::new())?;
    }
    if let (true, Some(open)) = (play.waits, &mut open) {
        open.read_to_end(&mut Vec::new())?;
    }
    io::stdout().write_all(play.out.as_bytes())?;
    io::stdout().flush()?;
    io::stderr().write_all(play.err.as_bytes())?;
    if play.hangs {
        hang();
    }
    exit(play.exit)
}

fn hang() -> ! {
    loop {
        thread::park();
    }
}

fn read(lines: Option<usize>) -> io::Result<String> {
    let mut input = String::new();
    match lines {
        Some(lines) => {
            for _ in 0..lines {
                io::stdin().lock().read_line(&mut input)?;
            }
        }
        None => {
            io::stdin().lock().read_to_string(&mut input)?;
        }
    }
    Ok(input)
}

/// Who may read the folder, or `None` on a system that has no such number.
fn mode(folder: &Path) -> io::Result<Option<u32>> {
    #[cfg(unix)]
    return fs::metadata(folder).map(|folder| {
        Some(std::os::unix::fs::PermissionsExt::mode(&folder.permissions()) & 0o777)
    });
    #[cfg(not(unix))]
    fs::metadata(folder).map(|_| None)
}

fn log(me: &Path, args: &[OsString], input: &str) -> Result<(), Box<dyn Error>> {
    let folder = env::current_dir()?;
    let mut files = Vec::new();
    for file in fs::read_dir(&folder)? {
        let file = file?;
        files.push(json!([
            file.file_name().to_string_lossy(),
            fs::read_to_string(file.path())?
        ]));
    }
    let variables: Vec<_> = env::vars_os()
        .map(|(name, _)| name.to_string_lossy().into_owned())
        .collect();
    let args: Vec<_> = args.iter().map(|arg| arg.to_string_lossy()).collect();
    let entry = json!({
        "args": args,
        "input": input,
        "folder": folder,
        "mode": mode(&folder)?,
        "files": files,
        "variables": variables,
        "process": std::process::id(),
    });
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(me.with_extension("log"))?;
    log.write_all(format!("{entry}\n").as_bytes())?;
    Ok(())
}
