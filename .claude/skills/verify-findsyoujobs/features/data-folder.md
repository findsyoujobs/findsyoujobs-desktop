# The data folder

The app keeps everything it knows in 1 folder on the user's machine. While it runs, the folder holds the data file and 2 working files beside it. After a quit, only the data file is left, so a copy of that 1 file is a whole backup.

## Sub-features

- `data-created` creates the data folder and the file `findsyoujobs.sqlite` at the first start.
- `data-own-folder` works only in the folder it was started on.
- `data-quit-clean` leaves only `findsyoujobs.sqlite` after a quit.
- `data-reopened` opens the same data at the next start.

## How to get to it (user POV)

- Start the app. It creates the folder with no question.
- Quit the app. On macOS that is the app menu's Quit, a logout or a shutdown.

## Driving it with qa.py

Preconditions:

- A fresh launch. `<run>/data` is the app's data folder for this run.

- **Start on an empty folder.** Start the app. Run `qa.py launch`, then `ls <run>/data`. The folder holds `findsyoujobs.sqlite`, `findsyoujobs.sqlite-shm` and `findsyoujobs.sqlite-wal`.
- **Confirm the folder.** Ask the app where it works. Run `qa.py doctor --run <run>`. The line `ok    the app works on <run>/data` names this run's folder.
- **Change something.** Open Settings and pick a theme. Run `qa.py click --run <run> --role button --name "Settings"`, then `qa.py click --run <run> --role radio --name "Light"`.
- **Quit.** End the app the way a quit does. Run `qa.py quit --run <run>`. It prints `the app ended. the data folder holds: findsyoujobs.sqlite`, and nothing else in that list.
- **Start again.** Run `qa.py launch --run <run>`, then `qa.py shot --run <run> data-reopened`. The `.txt` file says `"theme": "light"`.

## Gotchas

- `qa.py quit` sends SIGTERM. The app treats it like the app menu's Quit, and the test `crates/app/tests/quit.rs` covers the other ways to quit.
- A list after `the data folder holds:` with a `-wal` or `-shm` file is a defect: the app quit without closing its data.
- When `findsyoujobs.sqlite` is damaged, the app ends with code 1, opens no window and changes nothing on disk. The message for that state is not built. [Requirement R2.5](../../../../coding-agent/specs/02-store-and-runner.md#r2-5) plans it.
- `qa.py cleanup` deletes the data folder. Read what you need from it first.
- The launcher passes the data folder to the app. Where the shipped app puts its folder is not driven here.
