//! The end of a process group on macOS, where 1 kill of the group can miss a process of it. `SIGKILL` has
//! no effect on a process that is in the middle of an `exec`, which takes long for a program that is new
//! to macOS. A process that is just being born does not get it either.

use std::io;
use std::os::fd::AsFd;

use nix::errno::Errno;
use nix::libc::timespec;
use nix::sys::event::{EvFlags, EventFilter, FilterFlag, KEvent, Kqueue};
use tokio::io::Interest;
use tokio::io::unix::AsyncFd;

/// Runs `kill`, which kills the group, until no process of it runs. It runs again only after a process of
/// the group ended or began another program.
pub(super) async fn end(group: u32, mut kill: impl FnMut()) -> io::Result<()> {
    loop {
        let events = Kqueue::new()?;
        let members = members(group).await?;
        if members.is_empty() {
            return Ok(());
        }
        let mut are_watched = true;
        for member in members {
            are_watched &= watch(&events, member)?;
        }
        kill();
        if are_watched {
            #[expect(
                deprecated,
                reason = "its successor is unsafe, because a type can close the file under it. A borrowed file stays open"
            )]
            let changes = AsyncFd::with_interest(events.as_fd(), Interest::READABLE)?;
            changes.readable().await?.retain_ready();
        }
    }
}

/// Whether the process is still there to watch.
fn watch(events: &Kqueue, process: usize) -> io::Result<bool> {
    let change = KEvent::new(
        process,
        EventFilter::EVFILT_PROC,
        EvFlags::EV_ADD,
        FilterFlag::NOTE_EXIT | FilterFlag::NOTE_EXEC,
        0,
        0,
    );
    let at_once = timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    match events.kevent(&[change], &mut [], Some(at_once)) {
        Ok(_) => Ok(true),
        Err(Errno::ESRCH) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// The processes of the group that run. The system still lists a process that ends now, with an `E`, and
/// one that ended, with a `Z`, until its parent reads how.
async fn members(group: u32) -> io::Result<Vec<usize>> {
    let all = ps(&["-axo", "pgid=,pid=,stat="]).await?;
    let group = group.to_string();
    let members = all.lines().filter_map(|line| {
        let mut fields = line.split_whitespace();
        let (of, id, state) = (fields.next()?, fields.next()?, fields.next()?);
        (of == group && !state.contains(['E', 'Z'])).then(|| id.parse())
    });
    members.collect::<Result<_, _>>().map_err(io::Error::other)
}

pub(super) async fn ps(args: &[&str]) -> io::Result<String> {
    let ps = tokio::process::Command::new("/bin/ps")
        .args(args)
        .envs([("LC_ALL", "C"), ("TZ", "UTC")])
        .output()
        .await?;
    let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    match ps.stderr.is_empty() {
        true => Ok(said(&ps.stdout)),
        false => Err(io::Error::other(said(&ps.stderr))),
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::process::Stdio;

    use nix::sys::signal::{Signal, kill, killpg};
    use nix::unistd::Pid;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::process::{Child, ChildStdout, Command};

    use super::*;

    type Outcome = Result<(), Box<dyn Error>>;

    fn group_of(script: &str) -> io::Result<Child> {
        Command::new("/bin/sh")
            .args(["-c", script])
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
    }

    async fn line(out: &mut BufReader<ChildStdout>) -> io::Result<String> {
        let mut line = String::new();
        out.read_line(&mut line).await?;
        Ok(line.trim().to_owned())
    }

    /// The first kill does nothing here, as when it comes in the middle of an `exec`. The shell goes on to
    /// `cat` only after that kill, so only the end of its `exec` can bring the second.
    #[tokio::test]
    async fn r3_4_a_kill_that_an_exec_lost_comes_again_when_the_exec_ends() -> Outcome {
        let mut shell = group_of("read -r _; exec /bin/cat")?;
        let id = shell.id().ok_or("no number")?;
        let group = Pid::from_raw(id.try_into()?);
        let mut stdin = shell.stdin.take().ok_or("no input")?;
        let (lost, mut is_lost) = tokio::sync::mpsc::unbounded_channel();
        let mut kills = 0;
        let ends = end(id, || {
            kills += 1;
            if kills == 1 {
                assert!(lost.send(()).is_ok());
            } else {
                assert_eq!(killpg(group, Signal::SIGKILL), Ok(()));
            }
        });
        let goes_on = async {
            is_lost.recv().await.ok_or("no kill came")?;
            stdin.write_all(b"go\n").await?;
            Ok::<_, Box<dyn Error>>(())
        };
        let (ended, went_on) = tokio::join!(ends, goes_on);
        went_on?;
        ended?;
        assert_eq!(kills, 2);
        assert!(!shell.wait().await?.success());
        Ok(())
    }

    /// The first kill reaches only the shell here, as when its child is just being born.
    #[tokio::test]
    async fn r3_4_a_child_that_the_first_kill_missed_ends_too() -> Outcome {
        let mut shell = group_of("/bin/cat <&0 & echo $!; wait")?;
        let id = shell.id().ok_or("no number")?;
        let group = Pid::from_raw(id.try_into()?);
        let _stdin = shell.stdin.take();
        let mut out = BufReader::new(shell.stdout.take().ok_or("no output")?);
        let child = Pid::from_raw(line(&mut out).await?.parse()?);
        let mut kills = 0;
        let ends = end(id, || {
            kills += 1;
            let killed = match kills {
                1 => kill(group, Signal::SIGKILL),
                _ => killpg(group, Signal::SIGKILL),
            };
            assert_eq!(killed, Ok(()));
        });
        ends.await?;
        assert_eq!(kills, 2);
        assert_eq!(line(&mut out).await?, "", "the child {child} still runs");
        shell.wait().await?;
        Ok(())
    }

    #[tokio::test]
    async fn r3_4_a_group_that_ended_gets_no_kill() -> Outcome {
        let mut shell = group_of(":")?;
        let id = shell.id().ok_or("no number")?;
        shell.wait().await?;
        let mut kills = 0;
        end(id, || kills += 1).await?;
        assert_eq!(kills, 0);
        Ok(())
    }
}
