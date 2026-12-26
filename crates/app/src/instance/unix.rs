use std::ffi::OsString;
use std::fmt;
use std::fs::{self, File, TryLockError};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread;

use findsyoujobs_store::make_folder;

/// Why a launch could not tell if it is the first: what it tried, on which path, and the error.
#[derive(Debug)]
pub struct ClaimError {
    tried: &'static str,
    path: PathBuf,
    error: io::Error,
}

impl fmt::Display for ClaimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.tried, self.path.display(), self.error)
    }
}

impl std::error::Error for ClaimError {}

fn failed(tried: &'static str, path: &Path) -> impl FnOnce(io::Error) -> ClaimError {
    let path = path.to_path_buf();
    move |error| ClaimError { tried, path, error }
}

/// Whether this launch is the first on its data folder.
pub enum Launch {
    First(FirstInstance),
    Second,
}

/// The first launch on a data folder. The folder is its own until this value drops or the
/// process ends, however it ends.
pub struct FirstInstance {
    running: File,
    launches: UnixListener,
}

impl FirstInstance {
    /// Calls `hear` on a new thread for each second launch, those before this call included.
    pub fn on_second_launch(self, hear: impl Fn() + Send + 'static) {
        thread::spawn(move || {
            let Self { running, launches } = self;
            for launch in launches.incoming() {
                match launch {
                    Ok(_) => hear(),
                    Err(error) => eprintln!("a second launch was not heard: {error}"),
                }
            }
            drop(running);
        });
    }
}

/// Claims `data_folder` for this launch, or tells the launch that has it to come forward.
///
/// The first launch holds a lock on `instance.lock` until its process ends, and the file names
/// the socket it listens on. The system drops the lock of a crashed process, so a crash leaves
/// nothing to clean up. A lock on `starting.lock` lets 1 launch at a time decide, so a second
/// launch waits until the first listens. A held lock with a dead socket means the first is
/// ending, so the launch waits for that end and takes its place.
pub fn claim(data_folder: &Path) -> Result<Launch, ClaimError> {
    make_folder(data_folder).map_err(failed(
        "the app could not make its data folder",
        data_folder,
    ))?;
    let starting_path = data_folder.join("starting.lock");
    let _starting = open(&starting_path)
        .and_then(|file| file.lock().map(|()| file))
        .map_err(failed("the app could not lock", &starting_path))?;

    let running_path = data_folder.join("instance.lock");
    let not_locked = failed("the app could not lock", &running_path);
    let mut running = match open(&running_path) {
        Ok(file) => file,
        Err(error) => return Err(not_locked(error)),
    };
    match running.try_lock() {
        Ok(()) => {}
        Err(TryLockError::Error(error)) => return Err(not_locked(error)),
        Err(TryLockError::WouldBlock) => {
            let mut address = Vec::new();
            running
                .read_to_end(&mut address)
                .map_err(failed("the app could not read", &running_path))?;
            let address = PathBuf::from(OsString::from_vec(address));
            match UnixStream::connect(&address) {
                Ok(_) => return Ok(Launch::Second),
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::NotFound | ErrorKind::ConnectionRefused
                    ) =>
                {
                    running.lock().map_err(not_locked)?;
                }
                Err(error) => {
                    return Err(failed(
                        "the app is already running and could not be reached at",
                        &address,
                    )(error));
                }
            }
        }
    }

    let address = socket(data_folder);
    let launches = listen(&address).map_err(failed("the app could not listen on", &address))?;
    running
        .set_len(0)
        .and_then(|()| running.write_all(address.as_os_str().as_bytes()))
        .map_err(failed("the app could not write", &running_path))?;
    Ok(Launch::First(FirstInstance { running, launches }))
}

fn open(path: &Path) -> io::Result<File> {
    File::options()
        .read(true)
        .append(true)
        .create(true)
        .open(path)
}

/// A socket's path holds at most 104 bytes on macOS, too few for some data folders.
fn socket(data_folder: &Path) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    data_folder.hash(&mut hasher);
    std::env::temp_dir().join(format!("findsyoujobs-{:016x}.sock", hasher.finish()))
}

fn listen(address: &Path) -> io::Result<UnixListener> {
    match fs::remove_file(address) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => UnixListener::bind(address),
    }
}
