#![cfg(unix)]

use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier, mpsc};
use std::thread;
use std::time::Duration;

use findsyoujobs::instance::{FirstInstance, Launch, claim, single};
use tauri::test::mock_builder;
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn Error>>;

#[expect(
    clippy::disallowed_methods,
    reason = "the wait is on the event, and a launch that never comes fails the test after 10 s instead of hanging it"
)]
fn arrived<T>(events: &mpsc::Receiver<T>) -> Result<T, mpsc::RecvTimeoutError> {
    events.recv_timeout(Duration::from_secs(10))
}

#[expect(
    clippy::disallowed_methods,
    reason = "a launch that does not wait has 300 ms to answer. A slow computer can only pass this check, never fail it"
)]
fn waits<T>(claiming: &mpsc::Receiver<T>) -> bool {
    claiming.recv_timeout(Duration::from_millis(300)).is_err()
}

fn first(folder: &Path) -> Result<FirstInstance, Box<dyn Error>> {
    match claim(folder)? {
        Launch::First(first) => Ok(first),
        Launch::Second => Err("the launch is second, not first".into()),
    }
}

fn is_second(folder: &Path) -> Result<bool, Box<dyn Error>> {
    Ok(matches!(claim(folder)?, Launch::Second))
}

fn hear(first: FirstInstance) -> mpsc::Receiver<()> {
    let (heard, hearing) = mpsc::channel();
    first.on_second_launch(move || assert!(heard.send(()).is_ok()));
    hearing
}

fn address(folder: &Path) -> std::io::Result<PathBuf> {
    fs::read_to_string(folder.join("instance.lock")).map(PathBuf::from)
}

#[test]
fn r1_8_the_first_hears_each_later_launch_even_one_that_came_while_it_was_starting() -> Outcome {
    let folder = TempDir::new()?;
    let starting = first(folder.path())?;
    assert!(is_second(folder.path())?);
    let hearing = hear(starting);
    arrived(&hearing)?;
    assert!(is_second(folder.path())?);
    arrived(&hearing)?;
    Ok(())
}

#[test]
fn r1_8_of_32_launches_at_once_exactly_1_is_first_and_it_hears_the_other_31() -> Outcome {
    const LAUNCHES: usize = 32;
    for round in 0..20 {
        let folder = TempDir::new()?;
        let together = Arc::new(Barrier::new(LAUNCHES));
        let launches: Vec<_> = (0..LAUNCHES)
            .map(|_| {
                let (folder, together) = (folder.path().to_owned(), Arc::clone(&together));
                thread::spawn(move || {
                    together.wait();
                    claim(&folder)
                })
            })
            .collect();
        let mut firsts = Vec::new();
        for launch in launches {
            let launch = launch.join().map_err(|_| "a launch panicked")?;
            if let Launch::First(first) = launch? {
                firsts.push(first);
            }
        }
        assert_eq!(firsts.len(), 1, "round {round}");
        let hearing = hear(firsts.remove(0));
        for _ in 1..LAUNCHES {
            arrived(&hearing)?;
        }
    }
    Ok(())
}

#[test]
fn r1_8_a_crash_that_left_every_file_behind_does_not_stop_the_next_launch() -> Outcome {
    let folder = TempDir::new()?;
    drop(first(folder.path())?);
    let address = address(folder.path())?;
    fs::remove_file(&address)?;
    drop(UnixListener::bind(&address)?);
    assert!(address.exists());
    let hearing = hear(first(folder.path())?);
    assert!(is_second(folder.path())?);
    arrived(&hearing)?;
    Ok(())
}

#[test]
fn r1_8_a_launch_while_the_first_is_ending_waits_for_the_end_and_is_first() -> Outcome {
    let folder = TempDir::new()?;
    let lock = folder.path().join("instance.lock");
    let ending = fs::File::create(&lock)?;
    ending.lock()?;
    fs::write(&lock, "/nowhere/findsyoujobs-gone.sock")?;
    let (claimed, claiming) = mpsc::channel();
    let path = folder.path().to_owned();
    thread::spawn(move || {
        claimed.send(claim(&path).map(|launch| matches!(launch, Launch::First(_))))
    });
    assert!(
        waits(&claiming),
        "the launch did not wait for the first to end"
    );
    drop(ending);
    assert!(arrived(&claiming)??);
    Ok(())
}

#[test]
fn r1_8_the_apps_of_2_data_folders_each_hear_only_their_own_second_launch() -> Outcome {
    let (one, other) = (TempDir::new()?, TempDir::new()?);
    let hearing_one = hear(first(one.path())?);
    let hearing_other = hear(first(other.path())?);
    assert!(is_second(one.path())?);
    arrived(&hearing_one)?;
    assert_eq!(hearing_other.try_recv(), Err(mpsc::TryRecvError::Empty));
    assert!(is_second(other.path())?);
    arrived(&hearing_other)?;
    Ok(())
}

#[test]
fn r1_8_an_address_that_names_another_file_leaves_that_file_alone() -> Outcome {
    let folder = TempDir::new()?;
    let resume = folder.path().join("resume.pdf");
    fs::write(&resume, "the candidate's resume")?;
    fs::write(
        folder.path().join("instance.lock"),
        resume.as_os_str().as_encoded_bytes(),
    )?;
    let _first = first(folder.path())?;
    assert_eq!(fs::read_to_string(&resume)?, "the candidate's resume");
    Ok(())
}

#[test]
fn r1_8_a_data_folder_that_can_not_be_made_fails_and_names_the_folder() -> Outcome {
    let blocker = TempDir::new()?;
    let file = blocker.path().join("file");
    fs::write(&file, "")?;
    let folder = file.join("data");
    let message = match single(mock_builder(), &folder) {
        Ok(_) => return Err("a launch claimed a folder that can not exist".into()),
        Err(error) => error.to_string(),
    };
    assert!(
        message.starts_with(&format!(
            "the app could not make its data folder {}: ",
            folder.display()
        )),
        "{message}"
    );
    Ok(())
}

#[test]
fn r1_8_the_first_launch_gets_its_app_and_a_second_gets_none() -> Outcome {
    let folder = TempDir::new()?;
    let first = single(mock_builder(), folder.path())?;
    assert!(first.is_some());
    assert!(single(mock_builder(), folder.path())?.is_none());
    Ok(())
}

#[test]
fn r2_34_the_first_launch_makes_a_data_folder_only_its_user_can_open() -> Outcome {
    let parent = TempDir::new()?;
    let folder = parent.path().join("data");
    assert!(!is_second(&folder)?);
    let mode = fs::metadata(&folder)?.permissions().mode();
    assert_eq!(mode & 0o777, 0o700, "{mode:o}");
    Ok(())
}
