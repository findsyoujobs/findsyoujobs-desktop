# Plan: step 2, the store and the runner

**What changes.** The app gets its database, its secrets, and the runner that every later step's slow work goes through. A run survives a crash, a restart and a sleep, and the candidate sees every run in the sidebar's run inbox and on Activity. The requirements are in [spec 02][spec02], and the tests are the J2 rows of [the test plan][j2].

Linear SRI-42 asked for 7 forks to be settled, and SRI-30 lists 2 open rows for step 2. Prototypes settled the crate picks, the backup, the newer-database check, the store's close, the reader connection, ban B2's holes, the clock across a sleep, the settle read, the act key, a clock set by hand and the delete by age ([prototype evidence][ev]). [ADR 0003][adr3] and [ADR 0004][adr4] record the crates and the clock. Pull request P2.0 writes the rulings into spec 02 and the test plan.

## Rulings

Every ruling is a Decision taken by the agent, with the fact behind it, and each can be undone until the pull request that builds it merges. A ruling marked as the build coordinator's comes from the coordinator's answer to the third review. The coordinator is an agent, so none of these is a decision of the maintainer.

| # | Fork | Ruling |
|---|---|---|
| 1 | The SQLite crate | rusqlite 0.44 with `bundled` and `cache` ([ADR 0003][adr3]). It adds 1,794,064 bytes to the stripped app against sqlx's 2,591,408, has 17 crates against 93, and builds clean in debug in 3.4 s against 9.6 s. Only `crates/store` depends on it, so no other crate can hold SQL. 1 writer thread owns the read-write connection, and 1 reader thread owns a read-only connection (ruling 30) |
| 2 | Durable commits | `synchronous=FULL` with `fullfsync=ON` and `checkpoint_fullfsync=ON`. On macOS only `F_FULLFSYNC` survives a power cut, and a queued row or an unsettled step must survive one. A commit then takes 4.121 ms at the median. Progress leaves the database, so no progress tick pays that cost ([R2.16][r2-16]) |
| 3 | Opening a database | The app reads `user_version` from the database's bytes before SQLite opens the file: the 4 bytes at offset 60 of the main file's header, and when a `-wal` file exists, the newest committed frame of page 1 in it, found by [the WAL format][sqlite-wal]'s salts and checksums. It opens no file for writing. A newer version stops the open there ([R2.5][r2-5]). A file that the app can't read as SQLite, such as a short file, a foreign file or an empty file beside a `-wal` that holds a page 1, stops it with `database_unreadable`. A newer app that crashed leaves its version in the `-wal`: the main file's header said 5, and SQLite read 9999 ([newer-database run][ev-newer]). In 14 cases, among them a `-wal` cut inside its last frame, a `-wal` with a bad checksum, a 0-byte file and a file that isn't SQLite, the bytes read matched SQLite's own read of a copy in 12, and every folder stayed byte for byte the same. The other 2, a 50-byte file and a 0-byte file beside a `-wal`, SQLite reads as version 0, and the app refuses both as damage ([bytes run][ev-bytes]). The first design read the version through SQLite from a copy of the 3 files in a temporary folder, and it needs as much free space as the 3 files. On HFS+, which can't clone a file, the copy took at most 0.19 s for a 100 MB database, 1.40 s for 1 GB and 17.3 s for 5 GB, in 3 runs each. The bytes read took at most 0.003 s, 0.019 s and 0.197 s, because it reads the main file's first 100 bytes and the `-wal`, 4 MB, 41 MB and 206 MB in those runs ([cost run][ev-cost]) |
| 4 | Migrations and backups | Numbered `.sql` files, each in its own transaction with its `user_version`. A migration with a syntax error left the version, the rows and the file's sha256 unchanged. Each pull request of step 2 adds its tables in its own numbered migration, so no merged migration changes ([R2.2][r2-2]). Before the first pending migration, the app backs the database up in 6 steps ([R2.6][r2-6]). It deletes a leftover `backups/N.sqlite.partial` and `backups/N.sqlite.partial-journal`, writes `VACUUM INTO 'backups/N.sqlite.partial'`, and syncs the file with `File::sync_all`, which calls `F_FULLFSYNC` on macOS. It then renames the file to `backups/N.sqlite` over any older copy, syncs the folder on macOS and Linux, and deletes all but the newest 3. N is the old `user_version`. `VACUUM INTO` onto a file left by an attempt that failed failed with "output file already exists", and over a partial file with "file is not a database". With the temporary name, the next start migrated, and its backup opened with all 100 rows ([backup run][ev-retry]). A copy needs free space equal to the database's used pages: a 547,631,104-byte database made a 543,764,480-byte copy in 0.66 s, 0.75 s and 0.65 s ([500 MB run][ev-500]). On a disk image with 4,652 KB free, a 13,074,432-byte database's copy failed with "database or disk is full". The app then deleted both partial files, migrated nothing, and the main file kept its hash ([full disk run][ev-full]). So a failed copy shows the card `backup_failed` with the bytes the copy needs. Maintenance deletes a backup 30 days after it was made, so no copy keeps runs long past the shortest "Runs" window. `data.move` moves `backups/` with the rest, and "Delete everything" deletes it in step 11 |
| 5 | The schema and the TypeScript types | The UI never reads a table. It reads action outputs, whose Rust types make `ui/src/api/types.ts` through step 1's codegen and its CI diff. Every SQL statement is a named constant in `crates/store`, and a test prepares each against a freshly migrated database. So a column that a query names and the schema lacks fails CI ([R2.2][r2-2]) |
| 6 | Where the runner lives | In `crates/core`, as the module `runner`. Kinds, actions and `CoreError` live in the core, so a runner crate would need a cycle or a trait to break one ([`AGENTS.md` rule 6][agents-r6]). [Design section 19.3][d19.3] says the same |
| 7 | The keychain crate | `keyring-core` 1 with the native store of each OS ([ADR 0003][adr3]). On Linux it adds 21 crates against 54 for `keyring` 4.2.0, because Tauri's `tao` already links the `dbus` crate it uses. It runs without `vendored`. Ruling 36 says what happens if its 1 owner stops |
| 8 | A computer with no keychain | The app runs, and each save of a secret fails with `keychain_unavailable`, which names the cause and the fix where the save failed. The protected file of [R2.19][r2-19] goes: [`AGENTS.md` rule 1][agents-r1] allows no fallback, and the canvas says passwords live in the keychain, "never the app's database". On Linux the prototype failed 3 ways: no session bus, no Secret Service, and a keyring with no unlocked collection. Each cause has its own fix text in [spec 02 section 5.6][s5.6] |
| 9 | Secret actions | No `secrets.set` or `secrets.delete` action. `secrets::set`, `secrets::get` and `secrets::delete` are internal functions, and each feature's own action stores its secret, such as step 3's `llm.providers.connect`. Step 2 holds no secret, and a generic action would let Casey overwrite any secret by name. A `Secret` type has no `Debug`, `Display` or `Serialize` that shows the value ([P12][vp12]) |
| 10 | The runner's wake, SRI-30 row 1 | The dispatch loop waits on 1 `Notify`, which a submit, a finish, a cancel, an answer, a settings change, a resume and the clock's wake signal each signal. No "every 5 s". Each time the loop wakes, for any reason, it reads the queue and compares each recorded due time with `Clock::now()`. Ruling 32 draws ban B2's line |
| 11 | The scheduler | It waits on `Clock::until` for the earliest enabled `next_due_at`, in place of a 60 s tick, and on a schedule change and the clock's wake signal. Each time it wakes, for any reason, it runs every schedule whose `next_due_at` is at or before `Clock::now()`. A due schedule sets `next_due_at` to now plus its interval, so a missed stretch runs once ([P23][vp23]). Before that, each wake gives a schedule whose `next_due_at` sits more than 1 interval after now the value now plus its interval, so after a clock set back every schedule runs within 1 interval (ruling 40) |
| 12 | The clock across a sleep | A due time is a wall time in the store. The runner and the scheduler compare each with `Clock::now()` every time they wake, for any reason, and an armed timer is only a hint to wake. Nothing depends on what a monotonic clock does in a sleep, because Rust's docs say "it is also not specified whether system suspends count as elapsed time or not" ([Rust's `Instant`][rust-instant]). On this Mac, `Instant` stood still for 227,737 s across 504 sleeps, so tokio's timer alone fires late by every second of sleep ([clock run][ev-clocks]). A deadline counts only time awake ([design section 10.4][d10.4]). When a deadline's timer fires, `Clock::within` checks for a sleep inside the wait: more than the deadline plus 1 s of wall time since the wait began, or the OS's last wake after it began and not after now. If it finds one, the wait starts again at its full length. So no deadline expires because of a sleep, and the awake time before a sleep counts again after it. The OS's last wake is needed because `Instant` counts sleep on Windows, so a sleep that ended before the timer fired leaves too little wall time to show ([ADR 0004][adr4]) |
| 13 | The clock seam | `FINDSYOUJOBS_CLOCK` sets the start time in a test build. The rig then writes lines on the app's standard input. `move <ms>` moves the wall time by a signed number of ms and leaves the awake time, as a clock set by hand. `run <ms>` moves both forward, as time that passes with the app running. `sleep <ms>` moves the wall time forward, records it as the OS's last wake, and fires the wake signal, leaving the awake time alone. It stays 1 of the 7 seams, and [J1.13][j1] checks that the release build ignores it |
| 14 | Crash safety | A run commits durably at each moment that [spec 02 section 5.3][s5.3] lists, such as the submit, the claim, the moment before an irreversible act, and the end, with what a kill right after each leaves. A kill never loses a queued row and never repeats an irreversible act. The next start queues the settle read by itself (ruling 35, [R2.41][r2-41]), and the act key refuses a second row for the same act (ruling 38). [P7][vp7]'s model kills at each moment, the SIGKILL test kills a child process, and [J11.12][j11] and [J12.8][j12] kill after a real submit and invite |
| 15 | A panic | Each store thread catches a job's panic, drops and reopens its connection, and answers `store_panicked`. SQLite rolls the open transaction back when the connection closes, and the prototype found no half-written row. The prototype's caller saw a closed reply channel, so `write` and `read` map a closed channel to `store_panicked` too. A run's panic ends it `failed` with `run_panicked` and frees its lane, and a run that holds an unsettled step turns `unconfirmed` instead (ruling 35). A transaction lives inside 1 store job, so no action holds one across an await, and Clippy's `await_holding_lock` fails a held lock. [The panic table][panics] says what a caught panic leaves for each action that holds a transaction ([R2.40][r2-40]) |
| 16 | Casey's threads, SRI-30 row 2 | The requirements go in spec 02 as [R2.35 to R2.37][r2-35], and step 3 builds them with its first question for the candidate, a refused key or a spend limit (`CaseyFailed`, `CaseyLimit` in [`ui.md` section 4.8][ui-casey]). Step 3 creates `chats` and `chat_messages` as [spec 13 section 5.2][s13-5.2] writes them, plus `operation_id`. No kind of step 2 asks anything, and [R2.3][r2-3] lets no table land without a writer. The unread count sits on Casey's bubble, as the canvas draws it, and not on a sidebar dot. 0002's state check lists `waiting` and `unconfirmed` now, because SQLite changes a check only by rebuilding the table |
| 17 | Settings names | "Settings, Data" becomes "Settings, Privacy and data" ([`ui.md` section 6][ui-notdrawn]) |
| 18 | How long things are kept | "Step logs" (7, 30 or 90 days, or "For good") and "Runs" (30 days, 90 days, 1 year, or "For good") land in step 2. "For good" is `NULL`. "Screenshots of a run" and "Jobs you trashed" land with the steps that first write them ([R2.12][r2-12]) |
| 19 | "Log message content" | The switch goes, because the canvas draws none. Logs never hold prompt, resume or message text ([R2.21][r2-21]) |
| 20 | Activity | Runs lands in step 2, Sends with step 11's first send, and Risk with step 9's first site read. "Who started it" reads "You", "Casey", "A schedule" or "Autopilot" for `user`, `agent`, `schedule` and `app`. "How it ended" maps queued and running to "Working", waiting to "Casey asked", succeeded to "Done", cancelled to "Stopped", interrupted to "Interrupted" and failed to "Failed". From step 11, a row that holds an unsettled step reads "Not confirmed" (ruling 35). The Cost column lands with step 3's cost ledger |
| 21 | Cancel and Retry | The canvas draws neither as a generic button. The run pane uses its drawn words: "Stop" while a run works and "Try again now" once it failed, stopped or was interrupted. A run of a kind that retries from its own screen shows that screen's buttons. A run that holds an unsettled step shows the buttons the canvas draws with "Nothing has proved this yet": "I know it went in" while its read waits or runs, and "Read the page again" beside it once a read ended with no answer ([spec 02 section 5.9][s5.9], ruling 35) |
| 22 | The run inbox | Working and Done, as drawn. From step 11, a third group, "Not confirmed", sits between them and holds every run that holds an unsettled step, for as long as it holds it, with the line "It may have gone in. Open it to check or confirm." in warn. The third group is the build coordinator's ruling, recorded in [`ui.md` section 6][ui-notdrawn]. A row opens that run in Activity. The empty inbox reads "Nothing is running.", and its "The first scan starts at 9:00." lands with step 5's scans |
| 23 | Screens the canvas doesn't draw | The degraded boot uses the sidebar's banner ([`ui.md` section 4.1][ui-sidebar]). The newer database, the unreadable database, the failed backup, the failed start and the missing data folder use the error card of [`ui.md` section 5][ui-states], alone in the window. The awake line sits under the inbox's Working label, "Keeping your Mac awake while 2 run", with "Let it sleep". The awake setting is a row in Settings, General |
| 24 | General's 2 switches | "Start when I log in" ([R2.32][r2-32]) and "Keep running when the window closes" ([R2.39][r2-39]) land in step 2. No other spec builds them, and the scheduler needs both to run its work on time |
| 25 | Privacy and data's other rows | "Move it" lands in step 2 ([R2.38][r2-38]), because step 2 owns the data folder. "Delete everything" is irreversible, so it lands in step 11 with `Caller` and the first `AutonomyRule`, as [spec 01 section 5.2][s01-dispatch] places them. It deletes `backups/` with the rest |
| 26 | Import | The canvas draws no Import, and [R2.25][r2-25] imports only into a clean install, which is a candidate in onboarding. So its entry is 1 link on onboarding's first step, which the canvas draws before step 4 builds it. Step 2 builds the action and its operation |
| 27 | The risk ledger | [R2.26 to R2.30][r2-26] and Activity's Risk tab land with step 9, the first step whose code reads a site ([R2.3][r2-3]). `risk.record` becomes the internal function `risk::record`, because no screen records a signal |
| 28 | Browser admission | [R2.15][r2-15] lands with step 9's first browser kind |
| 29 | The Windows data folder | `%APPDATA%`, as [R2.34][r2-34] says. `main` and P1.2's branch both use `dirs::data_dir()`, and P1.2 tests it |
| 30 | Reads beside a long write | Every read action goes to the reader thread's read-only connection, in WAL mode. Through 1 thread, a page read of 50 runs waited 19.0 ms behind 10,000 rows in 1 transaction and 182.7 ms behind 100,000 rows. On its own thread it served 2,507 and 15,360 reads during those writes, with a p99 of 0.025 ms and 0.027 ms and a maximum of 0.1 ms ([reader run][ev-reader]). A write job writes at most 10,000 rows in 1 transaction, so another write waits at most about 40 ms, the 36.3 ms that 10,000 rows took with reads beside them. An import is the 1 exception: it runs alone on a clean install, in 1 transaction, so a crash leaves the store empty ([R2.1][r2-1], [R2.25][r2-25]) |
| 31 | Blocking calls | Each blocking call outside the 2 store threads runs under `tokio::task::spawn_blocking`, never on a tokio worker or the UI thread. These are every `secrets` call, which is a D-Bus round trip on Linux and may wait for the candidate at a macOS keychain prompt, and the file work of export, import, the move, `operations.timeline` and the boot history. The blocking functions are private to their module, and the module's only public forms are `async fn`s that call `spawn_blocking`, so no async code can call a blocking one. The Linux and Windows wake listeners each own 1 OS thread, because each blocks for the app's whole life |
| 32 | Ban B2's line | A wait for work waits on its event. A timer fires only at a due time the app recorded first, through `Clock::until`, which takes only a `DueAt`. Only `crates/store` builds a `DueAt`, from a schedule's `next_due_at` or the boot history's `started_at`, and Rust tests build one through `DueAt::at`, which compiles only under `test-seams` ([R1.7][r1-7]). A wait on an event is bounded only by `Clock::within`, which takes a `Deadline`, 1 of the named constants in `clock.rs` with its reason, and returns `TimedOut`, which the caller must use. So `Clock::until(Clock::now() + 500)` doesn't compile, and neither does a bare number in `within`. `clippy.toml` adds every call that waits a fixed time to B2: `tokio::time::timeout`, `timeout_at`, `interval` and `interval_at`, `std::future::pending`, `futures::future::pending` and `futures_util::future::pending`, `std::thread::park_timeout`, `std::sync::mpsc::Receiver::recv_timeout`, `std::sync::Condvar::wait_timeout`, `wait_timeout_while` and `wait_timeout_ms`, and `dispatch2::DispatchQueue::after`. Clippy failed all 6 sleeps the old list let through, a `DueAt` built outside the store failed with E0603, and the clock's calls, each under 1 `#[expect]` with its reason, passed `-D warnings` ([lint run][ev-b2]) |
| 33 | The wake signal on each OS | [ADR 0004][adr4] decides it, with a pass condition and a second design for each OS. On macOS, `Clock::until` also arms a GCD wall-clock timer through `dispatch2`'s safe `DispatchQueue::after`, which `tao` already links. It runs on `gettimeofday`, so a due time that passed in a sleep fires after the wake, within GCD's leeway of a tenth of the wait and at most 60 s. On Linux, a thread listens for logind's `PrepareForSleep(false)` over the `dbus` crate that `tao` already links. On Windows, a thread reads `Win32_PowerManagementEvent` 7 and 18 through `wmi` 0.18.4 with its default features off, which adds 11 crates ([wmi run][ev-wmi]). On every OS, the window gaining focus also fires the wake signal, and that is the second design when an OS's own signal doesn't come. A deadline reads the OS's last wake: `kern.waketime` on macOS, which matched the last Wake line of `pmset -g log` within 1 s ([last wake run][ev-lastwake]), the listener's last `PrepareForSleep(false)` on Linux, and a `Microsoft-Windows-Kernel-Power` record in the System log on Windows. No OS needs `unsafe` in our crates, and each listener blocks on its event, so ban B2 holds |
| 34 | Proof of the wake | P2.9 proves each OS against 1 number: work due during a sleep starts within 60 s of the wake, the most that GCD's leeway allows, and a 10-minute deadline across the sleep doesn't expire. On this Mac, the wake probe arms a GCD wall-clock timer and a tokio timer for every minute of 24 hours and logs each fire, and its report joins the fires with the Wake lines of `pmset -g log`. It needs no `sudo`. In its first 25 minutes this Mac didn't sleep, because T3 Code runs `caffeinate -i` for its whole life. Awake, GCD's timers fired up to 59.5 s late and tokio's up to 18 ms late. So P2.9 runs the probe beside a test build until a lid close, or an idle sleep with T3 Code closed ([probe run][ev-probe]). Linux CI sends `PrepareForSleep(false)` on a private system bus. The Windows laptop `DESKTOP-NEIO1Q7` records `powercfg /a`, then sleeps once in each state it names, with a wake scheduled through `schtasks`, and `wevtutil` shows the Kernel-Power records at each wake. Every CI leg runs `Clock::within` across a seam sleep |
| 35 | The settle read | A run past its point of no return has 3 ways on. Its settle read proves the act happened, and the run ends done. The read proves the act did not happen, and only then is the act key free for a new row, whose `retry_of` names the first. Or the read can't tell, fails, panics, passes `Deadline::SETTLE_READ` or is cancelled, and the row turns `unconfirmed`, "Not confirmed" on screen, for as long as that lasts. While a row holds the act key, the unique index of ruling 38 refuses every second row for that act, from a button, a retry, a schedule, autopilot or Casey. Only 4 events queue the read again: the app's start, `network.back`, a mail that matches the act key, and "Read the page again". A matching mail that comes while the read runs is kept, and the read's end queues 1 more read, as the build coordinator ruled. [The settle table][settle] lists each state and event ([R2.41][r2-41]). The model of ruling 38 checks it. Under spec 02 as the second review read it, 1,623 states landed 2 acts ([settle model][ev-settle]). This agrees with [R11.26][r11-26]'s "a submitted one never runs again" and with [design section 5.7][d5.7]'s "Retry never sends twice". [J11.12][j11] kills 1 ms after the Submit click and keeps the fake ATS down. It is unbuilt, and the fake ATS is deleted. [J12.8][j12] kills after an invite and a message |
| 36 | `keyring-core`'s 1 owner | 1 owner, `brotskydotcom`, publishes `keyring-core`, all 3 stores and `dbus-secret-service`. The app's code behind it is about 20 lines in 3 functions of `secrets.rs`, and the prototype's was 18. If the owner stops, the crates keep working, because they call stable OS APIs. A swap touches only `secrets.rs`: on macOS `security-framework` 3.7 directly, which has 2 owners and 522,788,872 downloads, on Linux `dbus-secret-service` or the `secret-service` crate, and on Windows a copy of the 1,366-line store in our tree, because the Credential Manager calls in `windows-sys` need `unsafe` ([ADR 0003][adr3]) |
| 37 | Closing the store | Every way the app quits closes the store first: the reader thread closes its connection, then the writer thread closes its own, and both threads end ([R2.42][r2-42]). The order matters. With the reader closed first, the close left only the main file, in 0.001 s. With the writer closed first, the `-wal` and the `-shm` stayed, and a process that exited with both connections open left a 12,392-byte `-wal` ([close run][ev-close]). tao 0.38.0 turns macOS's `applicationWillTerminate` and Windows' `WM_ENDSESSION` into `Event::LoopDestroyed`, and tauri-runtime-wry 2.14.0 turns that into `RunEvent::Exit` ([tao's exit paths][ev-tao]). The app closes the store there. On Windows, tao calls `std::process::exit(0)` as soon as the callback returns, so the callback blocks until both store threads end. tao's source names no SIGTERM, SIGINT or SIGHUP, so the app turns them into the same exit through `tokio::signal::unix`. So a `-wal` at start means that the app crashed or was killed |
| 38 | The act key, the build coordinator's ruling | Every act that can't be undone, a submit, an invite or a message, carries an act key that its kind builds from the act's name and what it acts on, such as `submit:job:<job id>`. 1 unique index on `operations (act_key)` over `queued`, `running`, `waiting`, `unconfirmed` and `succeeded` lets at most 1 row hold a key, so no read before a write decides it ([R2.43][r2-43]). A second request for the key fails the index at its insert and returns `act_key_taken` with the holder's id and state, to the screen and to Casey alike. The transaction that commits the step checks the key again. A row frees its key only when it ends `failed`, `cancelled` or `interrupted`, and a row that reached its act ends `failed` only by a read that proved no act. "Apply now", autopilot, a schedule and Casey all go through `Runner::submit`. `waiting` holds the key too, because an answer turns a `waiting` row `queued`, and that write would fail the index if a second row had taken the key meanwhile. The search of [`settle_model3.py`][ev-settle3-src] covers 1 job with 2 requesters, maintenance, a kept mail, a question, cancels and kills, and no rule outside the tables. With up to 5 rows at once and 7 made, 0 of 105,177 states broke a check, and at most 1 act landed. The check in the step's commit refused 0 times, because the index refused every second row first. With the act key rule taken out, 118,575 of 1,069,778 states landed 2 acts, the shortest in 6 events: 2 submits, 2 claims and 2 acts ([act key model][ev-settle3]). On SQLite 3.53.4 the index refused each second row, and 2 connections that inserted 1 key at once 200 times wrote 1 row each time ([index run][ev-akidx]). The columns and the index land with step 11's first act |
| 39 | Maintenance's keep rule, the build coordinator's ruling | Maintenance never deletes a row in `unconfirmed`, a row that holds an unsettled step, a `succeeded` row that holds an act key, or the newest backup, whatever its age ([R2.12][r2-12]). The settle model of ruling 38 has maintenance as an actor. With the keep rule taken out, 3,210 of 145,635 states landed 2 acts, the shortest in 8 events: the act lands, a cancel leaves the row `unconfirmed`, maintenance deletes it, and a new submit acts ([act key model][ev-settle3]) |
| 40 | A clock set by hand, the build coordinator's ruling | A clock jump is a guess about time, and [`AGENTS.md`][agents-defaults] allows nothing irreversible from a guess. The test clock moves both ways (ruling 13). Each scheduler wake gives a schedule whose due time sits more than 1 interval ahead the value now plus its interval, and the store builds every `DueAt` at most 1 span ahead ([R2.45][r2-45]). Under the old rule, a daily schedule after a jump of 1 year ahead and back did not run in the next 3 days, with its due time 8,712 hours ahead, and after a set-back of 1 day it ran 48 hours later. Under the clamp it ran 24 hours after the set-back in both cases ([retention run][ev-rc]). [J2.31][j2] sets the clock back 1 day and [J2.32][j2] sets it 1 year ahead and back, each with a submit half done |
| 41 | A delete by age, the build coordinator's ruling | Every delete by age counts the app's running time and never 1 reading of the wall clock ([R2.44][r2-44]). `app_clock` holds a counter that grows by the awake time that `Instant` measures while the app runs. A finished row records it in `finished_running_ms`, and a step-log file or a backup gets it in `kept_files` when maintenance first sees the file. The prototype compared 3 designs against a SQLite file after 200 days of history. A clock set 1 year ahead, 1 pass, then set back: 1 reading of the wall clock deleted 91 runs, 31 step logs and 30 backups, and the other 2 deleted nothing. The same jump left in place for 2 passes a day apart: 2 consistent passes deleted the same 91, 31 and 30, because the second reading agreed with the first. Running time deleted only the 1 run, 1 step log and 1 backup that a day of running aged, in both cases and across a restart ([retention run][ev-rc]). So running time wins. Its worst case: nothing is deleted early, and a run, a step log or a backup stays past its window by every hour the app was not running, and on macOS and Linux by every hour the computer slept. On this Mac `Instant` counted 72.4% of the wall time since boot, so a 90-day window lasts about 124 days and a 30-day window about 41 days for an app that never quits ([clock run][ev-clocks]). Settings says so under "How long things are kept" |
| 42 | 1 store for 1 fact, the build coordinator's ruling | The outcome of an act lives only on its `operations` row: its state, `step`, `act_key` and result. No other table holds it, and only the runner writes it, in the transactions of [the settle table][settle]. [Spec 02 section 5.8][s5.8] names the calls a later step uses: `operations.get` and `operations.list` read it, `store::ops::holder(act_key)` finds the row for a key, `Runner::read_again(act_key, why)` is the only way to queue a read, step 10 calls it with `Mail(mail_id)` for a matching receipt, the kind's `settle` takes the matched mails as proof, and `operations.confirm` takes the candidate's word. `Deadline::SETTLE_READ` is 120 s, the settle window that the lab's form runner gave every real submit in the [submit ledger][ledger], and a read that passes it costs no second send. The step 9 plan in pull request 12 keeps its own table of `unconfirmed` outcomes in P9.6 and gives step 10 that table, so a comment on pull request 12 names its lines and the change |
| 43 | Lanes, the build coordinator's ruling | The lane follows the kind and who asked. `kind_lanes` maps each kind and each `requested_by` to a lane, and `lanes.rs` holds each lane's cap ([R2.14][r2-14]). Step 3 adds rows, such as `score` with `user` in `ai_requests` and `score` with `schedule` in `scoring`, in its own migration with no change to the schema, as [step 3's R3.13][s3-r3-13] needs. P2.4 creates `lanes.rs` with both of step 2's caps and the rows of step 2's 4 kinds in migration 0002, and no other step 2 pull request edits `lanes.rs`, so P2.6 and P2.8 still may be built side by side |
| 44 | The network wait after a wake, the build coordinator's ruling | Step 2 owns `network.back` ([R2.33][r2-33]). After a wake, and when a run reports that it can't reach its host, the dispatch loop starts no run of a kind marked `network` until a TCP handshake to the host of the first such run connects. The probe runs at once, then at recorded times 15 s, 30 s and 60 s after the wait opened, then every 5 minutes, and at each wake signal. Those times are step 3's, and the `network_wait` row holds the next one, so ban B2 holds. `Deadline::NETWORK_PROBE` is 5 s, 65 times the slowest of 35 handshakes from this Mac to 7 hosts the app calls, 76.2 ms ([handshake run][ev-tcp]). Scans from step 5, browser runs from step 9 and step 3's `network` hold wait on it. P2.15 builds it |

## The settle table

From step 11, a kind with an irreversible act registers `settle`, its settle read, and a row past its point of no return holds the act's name as its unsettled step. This table is the whole of what happens to such a row, and [spec 02 section 5.3][s5.3] holds the same table. Every write commits in 1 transaction. `Deadline::SETTLE_READ` is 120 s, the settle window that the lab's form runner gave every real submit in the [submit ledger][ledger]. A read that passes it costs no second send: the row turns `unconfirmed`, and the next read event reads again.

| State | Event | Next state | The row before | Committed after |
|---|---|---|---|---|
| `running`, before its act | The run reaches its point of no return | `running`, in its act | No step | The act's name as the step. The same transaction checks that no other row holds the act key in `queued`, `running`, `waiting`, `unconfirmed` or `succeeded`. If one does, the row ends `failed` with `act_key_taken` and never acts |
| `running`, in its act | The act's call returns, with any result | `running`, in its read | The step | Nothing |
| `running`, in its read | The read proves the act happened | `succeeded` | The step | The outcome with its proof, and the step cleared. The row keeps its act key, so no row can act on it again |
| `running`, in its read | The read proves the act did not happen | `failed`, with the read's code, such as `not_sent` | The step | The outcome with its proof, and the step cleared. The act key is free, so only now may "Try again now" or the kind's own retry rule write a new row, whose `retry_of` names this one |
| `running`, in its read | The read can't tell, fails, panics, or passes `Deadline::SETTLE_READ` | `unconfirmed`, or `queued` if a mail was kept | The step | `unconfirmed` and the read's code, with the step kept. If a matching mail came during the read, `queued` instead, for 1 more read. If this write panics too, the row stays `running` until the next start |
| `running`, in its read | A mail that matches the act key arrives | No change | The step | Nothing. The runner keeps the mail in memory for the read's end |
| `running` in its act or its read, or `queued` with its step | Cancel | `unconfirmed` | The step | `unconfirmed`, with the step kept: at once for a queued row, and for a running one once its task returns or the runner aborts it after `Deadline::CANCEL_ABORT` |
| `running`, in its act or its read | A kill | `running`, until the next start | The step | Nothing |
| `running` or `unconfirmed`, with its step | The app starts | `queued` | The step | `queued`, with the step kept |
| `unconfirmed` | `network.back`, a mail that matches the act key, or the candidate presses "Read the page again" | `queued` | The step | `queued`, with the step kept |
| `queued`, with its step | The runner claims it | `running`, in its read | The step | `running` and `started_at`. The runner calls the kind's `settle`, never its `run` |
| `queued`, `running` or `unconfirmed`, with its step | The candidate presses "I know it went in" | `succeeded` | The step | The candidate's word as the outcome, and the step cleared. The row keeps its act key. A read that ends after it finds no step and writes nothing |
| Any row that holds the act key | "Try again now", or the candidate, Casey, a schedule or autopilot submits the same act key | No change | Any | Nothing. The unique index refuses the new row, and the caller gets `act_key_taken` with the id and state of the row that holds the key |
| `unconfirmed`, any row with its step, or `succeeded` with an act key | Maintenance's pass | No change | Any | Nothing. Maintenance deletes none of these rows, whatever their age |

The words the candidate sees in each state are in [spec 02 section 5.9][s5.9] and [`ui.md` section 6][ui-notdrawn].

## Each act that can't be undone, and each delete, read as a builder

The coordinator asked for 3 questions on each: can 2 actors race, can a crash fall between its 2 steps, and can a clock or a retention rule undo its check. Each row names the rule that answers them and the pull request or step that builds it.

| Act or delete | 2 actors at once | A crash between its 2 steps | A clock jump or a retention rule |
|---|---|---|---|
| A submit, an invite or a message, from steps 11 and 12 | The unique index refuses the second insert, and the step's commit checks the key again (ruling 38) | Between the step's commit and the act, the next start queues the read, and only a read that proves no act frees the key. Between the act and the read, the read settles it ([the settle table][settle]) | No clock decides an act. Maintenance keeps every row that holds a step, an `unconfirmed` row and a `succeeded` row with an act key (ruling 39) |
| "Try again now" and a kind's own retry | The same index refuses a retry while any row holds the key | The new row commits whole or not at all | None |
| "I know it went in" against a running read | The writer thread runs 1 job at a time. A read that ends after the candidate's word finds no step and writes nothing | The word commits whole or not at all | None |
| A planner's submits, such as autopilot's, from step 11 | A held act key drops only that operation, and the planner's job commits the rest. A planner that let the refusal end its job would roll back every other job, then move its due time on, and so never queue them. [Spec 02 section 5.4][s5.4] rules it out, and the act key test proves it | The planner's job commits its submits and its `next_due_at` together | A clock set back can't hold a schedule back more than 1 interval (ruling 40) |
| Maintenance's delete of runs | 1 writer thread, and the keep rule sits in the delete's `WHERE`, so no read before the write decides it | 1 job per 10,000 rows rolls back whole ([the panic table][panics]) | Ages count running time, so a jump of the wall clock moves none (ruling 41) |
| Maintenance's delete of step logs and backups | Only maintenance deletes them, and it runs as 1 kind | A file deleted before its row leaves a row whose file is gone, and the next pass deletes it. A file made before a crash and never stamped gets its row at the next pass, so it stays longer, never shorter | Running time, and the newest backup stays at any age. `kept_files.path` is relative, so "Move it" keeps each file's age |
| A migration's backup | The open runs once, before any other writer | A `.partial` file and its rename, so a crash leaves the last whole backup | A count keeps the newest 3, with no clock |
| `data.import` | Import refuses a used install, so no runner row exists yet | 1 writer job for every table rolls back whole | Import carries `app_clock`, so the imported rows keep their ages and their act keys |
| "Delete everything", from step 11 | It runs as 1 operation | It deletes the data folder after the store closes | It deletes the rows that hold act keys, so its words say that the app then forgets which jobs it applied to (SRI-51) |

## Pull requests, in landing order

Each pull request is 1 Linear issue and 1 worker in its own worktree. A pull request starts when every pull request in its "After" column has merged. [The file table][files] decides which pull requests may be built side by side.

| ID | The change | Tasks | Requirements | J rows and properties | After |
|---|---|---|---|---|---|
| P2.0 | This plan, [ADR 0003][adr3], [ADR 0004][adr4], spec 02, the test plan, the P7 and P9 rows of `verify.md`, and the lines of design section 19.3, specs 03, 05 and 13, and `ui.md` that the rulings change | none | All of spec 02's text | None | none |
| P2.1 | `crates/store`: the writer and reader threads, `write` and `read`, the open order with the version read from the file's bytes, the pragmas, backups under a temporary name, migrations, the statement test, `store_panicked`, `database_unreadable`, `Store::close` on every quit path, the `0700` folder, the debug data folder, `DueAt`'s crate, and `settings.get` and `settings.update` with migration 0001 | T2.1 | [R2.1 to R2.6][r2-1], [R2.23][r2-23], [R2.34][r2-34]'s folder mode, [R2.40][r2-40]'s store half, [R2.42][r2-42] | [P22][vp22] | P1.6, P2.0 |
| P2.2 | Secrets on `keyring-core`, the `Secret` type, `keychain_unavailable` with its causes and fix texts, and CI's Linux legs with GNOME Keyring and with no session bus | T2.5 | [R2.19][r2-19] | [P12][vp12], its type rule | P1.6, P2.0 |
| P2.3 | The clock: `Clock::now`, `Clock::running`, `Clock::until` on tokio's timer with `DueAt` and its span, `Clock::within` with `Deadline`, `TimedOut` and its restart after a sleep, the wake signal, the clock seam with `move`, `run` and `sleep`, and ban B2's added paths with their lint cases | T2.12 | [R2.22][r2-22], [R2.33][r2-33]'s deadline, [R2.44][r2-44]'s clock, [R2.45][r2-45]'s `DueAt` | [J1.13][j1] | P2.1 |
| P2.4 | The runner, part 1: submit, kinds with their `network` flag, `kind_lanes` and `lanes.rs` with both of step 2's lanes, priority, the claim, the dispatch loop and its wake rule, the running time at each end, `operation.changed`, `operations.list`, `operations.get`, and migration 0002 with `kind_lanes` and `app_clock` | T2.2's submit, lanes, priority and events | [R2.7][r2-7], [R2.8][r2-8]'s column, [R2.13][r2-13], [R2.14][r2-14], [R2.16][r2-16], [R2.44][r2-44]'s counter | [P8][vp8] | P2.3 |
| P2.5 | The runner, part 2: `operations.cancel` with the 2 s abort, `recover`, `operations.retry`, `run_panicked`, and the SIGKILL test | T2.2's cancel, recovery, retry and panics | [R2.9 to R2.11][r2-9], [R2.40][r2-40]'s run half | [P7][vp7] | P2.4 |
| P2.6 | The scheduler with its clamp after a clock set back, the `maintenance` kind and its planner with deletes by running time and the keep rule, `kept_files`, backups past 30 days, the boot history and its latch, `scheduler.status`, `scheduler.resume`, and migration 0003 | T2.3, T2.4's latch | [R2.12][r2-12]'s deletes, [R2.17][r2-17], [R2.18][r2-18]'s latch, [R2.32][r2-32]'s catch-up at start, [R2.44][r2-44], [R2.45][r2-45] | [P23][vp23] | P2.5 |
| P2.7 | The flight recorder: day files, a span per run, redaction, `operations.timeline` | T2.6 | [R2.20][r2-20], [R2.21][r2-21] | None | P2.6 |
| P2.8 | `data.export` and `data.import` as operations, their refusal codes, and the crash between 2 tables | T2.8's actions | [R2.24][r2-24], [R2.25][r2-25]'s action | None | P2.4 |
| P2.9 | The wake signal on each OS: the GCD timer on macOS, the logind listener on Linux, the WMI listener on Windows, the window's focus as the second design, each OS's last wake for `Clock::within`, and the proofs of ruling 34 | T2.11's wake | [R2.32][r2-32]'s wake, [R2.33][r2-33]'s sleep inside a deadline | P23's wake case | P2.7 |
| P2.10 | The run inbox, Activity's Runs tab, the run pane and its step log | T2.7's inbox and Activity | The screens of [R2.8 to R2.11][r2-8], [R2.16][r2-16], [R2.20][r2-20] | [J2.12][j2], [J2.16][j2] | P2.7 |
| P2.11 | Settings, Privacy and data, the degraded-boot banner, the full-window error card with its 4 uses in step 2: the newer database, the unreadable database, the failed backup and the failed start, and the Export button | T2.4's banner, T2.7's settings and cards, T2.8's button | The screens of [R2.5][r2-5], [R2.6][r2-6], [R2.12][r2-12], [R2.18][r2-18], [R2.24][r2-24], [R2.40][r2-40] | [J2.1][j2], [J2.6][j2], [J2.7][j2] | P2.10, P2.8 |
| P2.12 | The idle-sleep block, the awake line, `awake.status`, `awake.stop`, the awake row in Settings, General, and migration 0004 | T2.11's block | [R2.31][r2-31] | None | P2.11 |
| P2.13 | "Start when I log in", "Keep running when the window closes", migration 0005, and a Windows logout with the app running on the laptop `DESKTOP-NEIO1Q7`, after which the next start finds no `-wal` | T2.11's login item and window | [R2.32][r2-32]'s login item, [R2.39][r2-39], [R2.42][r2-42]'s logout | [J2.23][j2], [J2.30][j2] | P2.12, P2.9 |
| P2.14 | "Move it" and the missing data folder | T2.14 | [R2.34][r2-34]'s place, [R2.38][r2-38] | [J2.25][j2], [J2.29][j2] | P2.13 |
| P2.15 | The network wait after a wake: the probe, `Deadline::NETWORK_PROBE`, `network_wait` and migration 0006, its `DueAt`, and `network.back` | T2.15 | [R2.33][r2-33]'s network wait | None | P2.14 |

Every pull request's own J row runs in the built app, so each waits for the kinds its J rows drive. J2.12 needs P2.6's maintenance schedule, and J2.16 needs a real kind's timeline from P2.6 and P2.7, because the test kinds sit behind `cfg(test)`. P1.6 creates the 13 language files that every error code and string needs ([R1.5][r1-5]), and P1.6 waits for P1.2 and P1.4, so every step 2 pull request waits for all 3.

### The files each pull request touches

2 pull requests may be built side by side only if no "After" path joins them and their files meet only in the files of rules 1 and 2:

1. A generated file is never merged by hand. Each pull request rebases on `main` before it merges and reruns `pnpm codegen`, which rewrites `ui/src/api/schema.json` and `ui/src/api/types.ts`. `Cargo.lock` is taken from `main` and rebuilt by `cargo check`.
2. A list file takes 1 entry per pull request. On a rebase, the pull request keeps `main`'s entries and adds its own again. The list files are the 13 files in `ui/src/i18n/locales/`, `ErrorCode` in `crates/core/src/error.rs`, `ACTIONS` and the handles of `Ctx` in `crates/core/src/dispatch.rs`, `KINDS` in `crates/core/src/runner/kinds.rs`, `MIGRATIONS` in `crates/store/src/migrate.rs`, the `DueAt` sources in `crates/store/src/due.rs`, the named deadlines in `crates/core/src/clock.rs`, the module lists in `crates/core/src/lib.rs`, `crates/store/src/lib.rs` and `verify/src/lib.rs`, the dependency lists in `Cargo.toml`, `crates/core/Cargo.toml` and `crates/app/Cargo.toml`, `clippy.toml`, `lint/cases/rust/src/lib.rs` and `.github/workflows/ci.yml`.
3. Every other file has 1 owner at a time. 2 pull requests that edit it have an "After" path between them, and the pull request that creates a file comes before each one that edits it.

If the list files counted, only P2.9 beside P2.10 and P2.9 beside P2.11 could run side by side, because every other pair adds to a list file that both share, most often the locale files. P1.6 names the UI's files, and if its names differ, each row keeps the same component.

| ID | Files it creates | Files it edits | List files it adds to |
|---|---|---|---|
| P2.0 | `coding-agent/plans/2026-12-23-step-02-store-and-runner.md`, `coding-agent/adr/0003-store-and-keychain.md`, `coding-agent/adr/0004-the-clock-across-a-sleep.md` | `coding-agent/specs/02-store-and-runner.md`, `coding-agent/specs/03-llm.md`, `coding-agent/specs/05-discovery.md`, `coding-agent/specs/13-chat-agent.md`, `coding-agent/specs/ui.md`, `coding-agent/docs/test.md`, `coding-agent/docs/verify.md`, `coding-agent/docs/design/product-and-build.md` | None |
| P2.1 | `crates/store/Cargo.toml`, `crates/store/src/lib.rs`, `crates/store/src/open.rs`, `crates/store/src/version.rs`, `crates/store/src/backup.rs`, `crates/store/src/migrate.rs`, `crates/store/src/threads.rs`, `crates/store/src/settings.rs`, `crates/store/migrations/0001_settings.sql`, `crates/store/tests/store.rs`, `crates/core/src/settings.rs`, `crates/core/tests/settings.rs`, `crates/app/tests/quit.rs`, `verify/props/p22_migrations.rs` | `crates/app/src/lib.rs` | Locales, `ErrorCode`, `ACTIONS`, `Ctx`, `crates/core/src/lib.rs`, `crates/core/Cargo.toml`, `crates/app/Cargo.toml`, `verify/src/lib.rs`, `ci.yml` |
| P2.2 | `crates/core/src/secrets.rs`, `crates/core/tests/secrets.rs`, `verify/props/p12_secrets.rs` | None | Locales, `ErrorCode`, `crates/core/src/lib.rs`, `crates/core/Cargo.toml`, `verify/src/lib.rs`, `ci.yml` |
| P2.3 | `crates/core/src/clock.rs`, `crates/core/tests/clock.rs`, `crates/store/src/due.rs`, `lint/cases/rust/src/b2_waits.rs` | `crates/app/src/seams.rs` | `Ctx`, `crates/core/src/lib.rs`, `crates/store/src/lib.rs`, `clippy.toml`, `lint/cases/rust/src/lib.rs` |
| P2.4 | `crates/core/src/runner/mod.rs`, `crates/core/src/runner/dispatch_loop.rs`, `crates/core/src/runner/kinds.rs`, `crates/core/src/runner/lanes.rs`, `crates/store/src/ops.rs`, `crates/store/migrations/0002_operations.sql`, `crates/core/tests/runner.rs`, `verify/models/p08_lanes.rs` | `crates/app/src/lib.rs` | Locales, `ErrorCode`, `ACTIONS`, `Ctx`, `MIGRATIONS`, `crates/core/src/lib.rs`, `crates/store/src/lib.rs`, `verify/src/lib.rs` |
| P2.5 | `crates/core/tests/runner_cancel.rs`, `crates/core/tests/runner_kill.rs`, `verify/models/p07_runner.rs` | `crates/core/src/runner/mod.rs`, `crates/core/src/runner/dispatch_loop.rs`, `crates/store/src/ops.rs` | Locales, `ErrorCode`, `ACTIONS`, `verify/src/lib.rs` |
| P2.6 | `crates/core/src/scheduler.rs`, `crates/core/src/maintenance.rs`, `crates/store/src/schedules.rs`, `crates/store/src/kept_files.rs`, `crates/store/src/boot_history.rs`, `crates/store/migrations/0003_schedules.sql`, `crates/core/tests/scheduler.rs`, `crates/core/tests/maintenance.rs`, `verify/src/p23_catch_up.rs` | `crates/app/src/lib.rs`, `crates/store/src/ops.rs`, `crates/store/src/backup.rs` | Locales, `ErrorCode`, `ACTIONS`, `Ctx`, `KINDS`, `MIGRATIONS`, `crates/store/src/due.rs`, `crates/core/src/lib.rs`, `crates/store/src/lib.rs`, `verify/src/lib.rs` |
| P2.7 | `crates/core/src/recorder.rs`, `crates/core/tests/recorder.rs` | `crates/app/src/lib.rs`, `crates/core/src/runner/dispatch_loop.rs` | `ACTIONS`, `crates/core/src/lib.rs`, `crates/core/Cargo.toml` |
| P2.8 | `crates/core/src/data.rs`, `crates/store/src/export.rs`, `crates/core/tests/data.rs` | None | Locales, `ErrorCode`, `ACTIONS`, `KINDS`, `crates/core/src/lib.rs`, `crates/store/src/lib.rs`, `crates/core/Cargo.toml` |
| P2.9 | `crates/core/src/clock/wake.rs`, `crates/core/src/clock/wake_macos.rs`, `crates/core/src/clock/wake_linux.rs`, `crates/core/src/clock/wake_windows.rs`, `crates/core/tests/wake.rs` | `crates/core/src/clock.rs`, `crates/app/src/lib.rs` | `crates/core/Cargo.toml`, `Cargo.toml`, `ci.yml` |
| P2.10 | `ui/src/activity/`, `ui/src/shell/RunInbox.tsx` | `ui/src/shell/Sidebar.tsx`, `ui/src/App.tsx` | Locales |
| P2.11 | `ui/src/settings/PrivacyData.tsx`, `ui/src/shell/ErrorCard.tsx`, `ui/src/shell/DegradedBanner.tsx` | `ui/src/shell/Sidebar.tsx`, `ui/src/App.tsx`, `ui/src/settings/Settings.tsx` | Locales |
| P2.12 | `crates/core/src/awake.rs`, `crates/store/migrations/0004_keep_awake.sql`, `crates/core/tests/awake.rs`, `ui/src/shell/AwakeLine.tsx` | `crates/core/src/runner/dispatch_loop.rs`, `crates/store/src/settings.rs`, `crates/core/src/settings.rs`, `ui/src/shell/Sidebar.tsx`, `ui/src/settings/General.tsx` | Locales, `ACTIONS`, `MIGRATIONS`, `crates/core/src/lib.rs`, `crates/core/Cargo.toml` |
| P2.13 | `crates/store/migrations/0005_keep_running.sql`, `crates/app/tests/window_close.rs` | `crates/app/src/lib.rs`, `crates/store/src/settings.rs`, `crates/core/src/settings.rs`, `ui/src/settings/General.tsx` | Locales, `MIGRATIONS`, `crates/app/Cargo.toml` |
| P2.14 | `crates/core/src/data_folder.rs`, `crates/core/tests/data_folder.rs` | `crates/app/src/lib.rs`, `crates/core/src/runner/dispatch_loop.rs`, `ui/src/settings/PrivacyData.tsx`, `ui/src/App.tsx` | Locales, `ErrorCode`, `ACTIONS`, `KINDS`, `crates/core/src/lib.rs` |
| P2.15 | `crates/core/src/runner/network.rs`, `crates/store/src/network_wait.rs`, `crates/store/migrations/0006_network_wait.sql`, `crates/core/tests/network_wait.rs` | `crates/core/src/runner/dispatch_loop.rs`, `crates/core/src/runner/mod.rs` | `MIGRATIONS`, `crates/store/src/due.rs`, `crates/core/src/clock.rs`, `crates/store/src/lib.rs` |

[`file_table.py`][ev-files-src] reads this table and the "After" column and checks rule 3 for every pair. Its run on this plan found 0 broken pairs. It lists the pairs that may be built side by side: P2.2 beside every other, P2.8 beside P2.5, P2.6, P2.7, P2.9 and P2.10, and P2.9 beside P2.10, P2.11 and P2.12. With P2.9 taken out of P2.13's "After" column, it failed on `crates/app/src/lib.rs`, and with P2.8 after P2.1 in place of P2.4, it failed because P2.4 creates `crates/core/src/runner/kinds.rs` ([file table run][ev-files]). The migration numbers follow the "After" chain P2.1, P2.4, P2.6, P2.12, P2.13 and P2.15, so no 2 pull requests take the same number, and step 3's first migration is 0007. `crates/core/src/runner/lanes.rs` has 1 owner, P2.4, which writes both of step 2's caps (ruling 43). After the third review the check still found 0 broken pairs. With `lanes.rs` added to the edits of both P2.6 and P2.8, it failed on that file ([third file table run][ev-files3]).

## What a caught panic leaves

[R2.40][r2-40] and step 1's reviews ask each action that holds a store transaction or a lock to say what a caught panic leaves behind. Each row's test lands in its pull request, with a test kind or a test job that panics at that point.

| Action or job | What it holds | What a caught panic leaves | Pull request |
|---|---|---|---|
| A writer job | The write transaction | SQLite rolls the transaction back when the thread drops the connection. The thread reopens it with the same pragmas, the caller gets `store_panicked`, and the next write succeeds | P2.1 |
| A reader job | A read transaction | The thread reopens the read-only connection, and the caller gets `store_panicked`. No row changes | P2.1 |
| `settings.update` | 1 writer job, then the OS login item from P2.13 | Before the commit, the row keeps its old values. After it, the login item stays as it was, and `settings.get` reads the login item from the OS, so the screen shows what holds | P2.1, P2.13 |
| The claim | 1 writer job: `running` and `started_at` | The claim rolls back, and the loop marks that row `failed` with `store_panicked` in a new job, so 1 bad row can't panic on every wake | P2.4 |
| A run's own code | Its tokio task | The task returns a `JoinError` whose `is_panic` is true. The row ends `failed` with `run_panicked`, and its lane slot frees. From step 11, a row that holds an unsettled step turns `unconfirmed` instead | P2.5, step 11 |
| The end of a run | 1 writer job: the final state | The loop frees the lane slot first, then writes `failed` with `store_panicked` in a new job. If that job panics too, the row stays `running`, and the next start's `recover` marks it `interrupted` | P2.5 |
| `operations.cancel` | 1 writer job for a queued row, or the token of a running one | A queued row stays `queued`, and the caller gets `store_panicked`. A running row's token is cancelled before any store call, so the run still stops | P2.5 |
| `operations.retry` | 1 writer job: the new row | No new row, the old row is unchanged, and the caller gets `store_panicked` | P2.5 |
| `recover` at start | 1 writer job | No row changes. The runner doesn't start, the window shows the failed-start card with `store_panicked`, and the next start runs `recover` again | P2.5, P2.11 |
| A planner | 1 writer job per due schedule: its submits and `next_due_at` | The job rolls back, so nothing is queued. The scheduler then moves that schedule's `next_due_at` on by its interval in a new job and logs the panic, so 1 bad planner can't loop | P2.6 |
| The boot history | The file, written under a temporary name and renamed | The file keeps its last whole version | P2.6 |
| `data.export` | Files, under `spawn_blocking` | A drop guard deletes the partial zip, and the run ends `failed` with `run_panicked` | P2.8 |
| `data.import` | 1 writer job for every table | The rollback leaves the store empty, and the import can run again | P2.8 |
| `data.move` | The copy into `<picked>/findsyoujobs`, marked by its `.moving` file | The old folder stays the data folder, and the next move deletes the marked copy first | P2.14 |
| `chats.answer`, from step 3 | 1 writer job: the message and `queued` | Neither commits, and the caller gets `store_panicked` | Step 3 |
| A settle read, from step 11 | 1 writer job: the outcome and the cleared step | The job rolls back, so the step stays set. The loop writes `unconfirmed` in a new job, and if that panics too, the row stays `running` and the next start queues its read. Nothing can start the act again | Step 11 |
| `operations.check`, `operations.confirm` and `Runner::read_again`, from step 10 and 11 | 1 writer job: `queued`, or the candidate's word and the cleared step | Neither commits, the row keeps its state and its step, and the caller gets `store_panicked`. The next start queues the read | Steps 10 and 11 |
| Maintenance's delete | 1 writer job per 10,000 rows | The job rolls back, so no row of that job goes, and the next pass deletes it. A row the keep rule names is never in a delete's `WHERE` | P2.6 |

No other code holds a transaction or a lock. The dispatch loop owns the runner's state and the idle-sleep block, and every other task reaches them by message.

## When each J row of step 2 runs

A J row runs from the first step that has the kind of work it drives. Until then, the Rust tests of [spec 02 section 6][s6] cover its requirement.

| Runs from | J rows | What it needs |
|---|---|---|
| Step 2 | J2.1, J2.6, J2.7, J2.12, J2.16, J2.23, J2.25, J2.29, J2.30 | Step 2's own kinds, the clock seam and the data folder seam. J2.25's checks of the ledgers and the browser profile join with steps 9 and 12, which make them |
| Step 3 | J2.9, J2.28 | The first secret, an API key, and the first question for the candidate |
| Step 4 | J2.10, J2.11 | Import's entry on onboarding |
| Step 5 | J2.2 to J2.5, J2.13, J2.17, J2.22 | Scans against a slow fake source, so a run lasts long enough to kill, cancel or keep the computer awake |
| Step 7 | J2.15 | Tailoring, the first kind that reads a resume |
| Step 9 | J2.18 | The first site read |
| Step 11 | J2.24, J2.31, J2.32, J2.33 | A fill and a submit. J2.31 and J2.32 set the clock by hand with a submit half done, and J2.33 sends 3 requests for 1 job. Until step 11, [spec 02 section 6][s6]'s clock and act key tests cover them with test kinds |
| Step 12 | J2.19, J2.20 | Invites |
| Step 13 | J2.14 | Casey starting work |
| The first release after v0.1.0 | J2.8 | A release to upgrade from |
| v0.1.1 | J2.21, J2.26, J2.27 | Workspaces |

## What later steps build from this plan

Each step below carries these items into its own plan. Each Linear issue holds a comment that lists them.

| Step | Linear | What it builds |
|---|---|---|
| 3 | SRI-43 | [R2.35 to R2.37][r2-35] and T2.13. `chats` and `chat_messages` as [spec 13 section 5.2][s13-5.2] writes them, plus `operation_id`, and the `chats` actions. The `network` hold waits on step 2's `network.back` and drops its own probe (ruling 44). Its kinds' rows in `kind_lanes`, 4 per kind, in its own migration (ruling 43). Its first migration is 0007. `llm_calls.retry_at` and `llm_holds.until_at` each become a `DueAt` with its span (ruling 40). Activity's Cost column. `secrets::set` in `llm.providers.connect`. J2.9 and J2.28 |
| 4 | SRI-45 | Import's link on onboarding's first step. J2.10 and J2.11 |
| 5 | SRI-46 | "The first scan starts at 9:00." in the empty inbox. A schedule holds only `interval_minutes`, so a scan at a time of day drifts after a late run and after a change of daylight saving time, and step 5 decides how a scan keeps its hour. Scans are `network` kinds. A job seen again must map to its first row, because the submit's act key names the job's id. J2.2 to J2.5, J2.13, J2.17 and J2.22 |
| 7 | SRI-48 | J2.15 |
| 9 | SRI-44 | [R2.15][r2-15], T2.9 and T2.10 with [R2.26 to R2.30][r2-26], Activity's Risk tab, J2.18, and J2.25's checks of the ledgers and the browser profile. Browser kinds are `network` kinds. R9.8's stored outcome is [R2.41][r2-41]'s `step` and `act_key` and the `unconfirmed` state on `operations`, and no other table holds it. `Host::settle` returns its answer and stores nothing (ruling 42) |
| 10 | SRI-50 | A receipt that matches an act key calls `Runner::read_again(act_key, Mail(mail_id))`, and the kind's `settle` takes the mail as its proof. Nothing outside [the settle table][settle] writes an outcome (ruling 42) |
| 11 | SRI-51 | [R2.43][r2-43]'s `act_key` and [R2.41][r2-41]'s `step` with their unique index, and [the settle table][settle]: the step's commit and its key check, `act_key_taken` with its words, `Deadline::SETTLE_READ`, `operations.check`, `operations.confirm`, `Runner::read_again`, and the 4 read events. The submit kind's act key, `submit:job:<job id>`. "Not confirmed" in Runs and as the run inbox's third group, with their words. The Sends tab. "Delete everything" with `backups/`, and its words say that the app then forgets which jobs it applied to. Reading the page again after a sleep. J2.24, J2.31, J2.32 and J2.33, and [J11.12][j11]'s read with no click |
| 12 | SRI-52 | The act keys of an invite and a message, such as `invite:contact:<contact id>`. J2.19, J2.20, and [J12.8][j12]'s read with no click |
| 13 | SRI-53 | The chat tables that step 3 creates, so migration 0011 creates only `nudges`. J2.14 |

## The boxes each pull request ticks

A pull request merges only with all of these ticked in its `## Verification`:

- [ ] Each new test was seen failing first, for the right reason, and the output is linked.
- [ ] Unit: `cargo test` and `vitest` pass on 3 OSes.
- [ ] Live: the J rows it names pass against the built app, with the window recording linked. A pull request with no J row links its Rust test output.
- [ ] Perf: `budget.json` is no more than 20% worse than `main`.
- [ ] A new crate gets 1 line: why, and what we'd write without it.
- [ ] 1 Grok review, with each finding answered.
- [ ] A fresh verifier's `PASS`, at the head commit. A pull request that edits a workflow or `clippy.toml` also carries the verifier's countersign.

## What breaks this plan

- **An OS's wake signal misses its 60 s.** P2.9 then fails its pass condition on that OS, and work due in a sleep there waits for the second design, the window gaining focus. On Windows in Modern Standby, Microsoft says the computer stays in S0 and the Desktop Activity Moderator stops desktop apps, and no Microsoft page says that `Win32_PowerManagementEvent` reaches them ([Modern Standby against S3][ms-s0]).
- **Windows logs no Kernel-Power record at the end of a Modern Standby.** A deadline that spans a standby that ended before its timer fired then counts the standby, and the run times out early. P2.9 reads the System log at each wake on the laptop ([ADR 0004][adr4]).
- **A step needs more than about 250 commits a second.** Each commit takes about 4 ms. The step then writes its rows in transactions of up to 10,000 rows, never in a loop of commits.
- **The rig can't reach a native file dialog on 1 OS.** Export picks a save place, and step 4's Import and resume upload pick a file.
- **The candidate runs the app for a few hours a week.** Running time then grows slowly, and runs, step logs and backups stay for many times their window (ruling 41). The disk cost is small, because a run row is about 1 KB, but Settings' line is the only place that says it.
- **A scan makes a second job row for a job already applied to.** The act key names the job's id, so it refuses a second submit only on the same job row. Step 5's duplicate check decides whether a job seen again is the same row (SRI-46).
- **"Delete everything" deletes the rows that hold act keys.** After it, the app no longer knows which jobs it applied to, so a scan that finds the same job can apply again. Step 11 builds the button, and its words must say so (SRI-51).
- **SQLite changes its file or WAL format.** The bytes read follows the format that rusqlite's bundled SQLite writes. Its 14 cases run against that SQLite in CI, so a rusqlite update that changes the format fails P2.1's test before it ships.

## What it assumes

- The maintainer's hands-off instruction of 2026-12-23 is the "go" that [`AGENTS.md` rule 4][agents-r4] asks for a migration and a new dependency.
- Step 1's P1.2, P1.4 and P1.6 merge before the pull requests that wait for them.
- The canvas draws Import's link before step 4 starts.
- This Mac sleeps at least once while P2.9 is open, by a lid close or by an idle sleep with T3 Code closed.
- The Windows laptop `DESKTOP-NEIO1Q7` is linked again for P2.9's live sleep. It answered "unreachable" while this plan was written.

## What no test covers after step 2

- A sleep on Linux. Hosted runners can't sleep, so CI sends logind's signal on a private bus.
- A Windows sleep on another machine than `DESKTOP-NEIO1Q7`, and Modern Standby if `powercfg /a` on that laptop names none. A deadline across a Modern Standby that ended before its timer fired is then untested.
- A power cut during a commit. `fullfsync` rests on SQLite's docs and Apple's `fcntl` manual.
- A power cut right after a backup's rename on Windows, where the standard library can't sync a folder.
- A kill of the real app in the middle of a run, until step 5. The SIGKILL test kills a child process of the runner instead.
- KWallet, and Secret Service builds other than GNOME Keyring.
- "Start when I log in" across a real OS login. P2.13 checks it once by hand.
- A Windows shutdown, which reaches the store's close through tao's `WM_ENDSESSION` as a logout does. P2.1's quit test covers the menu's Quit, the last window's close and SIGTERM, and P2.13 checks 1 logout on the laptop.
- A real change of the computer's clock. The seam's `move` stands in for it, because setting this Mac's clock needs `sudo`.
- A real network loss after a real sleep. The network wait's test uses a fake host and the seam's sleep.

[spec02]: ../specs/02-store-and-runner.md
[j1]: ../docs/test.md#111-step-1-the-skeleton
[j2]: ../docs/test.md#112-step-2-store-and-runner
[j11]: ../docs/test.md#1111-step-11-the-applier
[j12]: ../docs/test.md#1112-step-12-linkedin
[ev]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/README.md
[ev-retry]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/backup-retry.txt
[ev-500]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/backup-500mb.txt
[ev-full]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/backup-full-disk.txt
[ev-newer]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/newer-database.txt
[ev-bytes]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/newer-bytes-cases.txt
[ev-cost]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/newer-copy-cost.txt
[ev-close]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/store-close.txt
[ev-reader]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/reader-connection.txt
[ev-b2]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/b2-lint.txt
[ev-clocks]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/clocks-since-boot.txt
[ev-wmi]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/wmi-crates.txt
[ev-lastwake]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/wake-time-macos.txt
[ev-probe]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/wake-probe-macos.txt
[ev-settle]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/settle-model2.txt
[ev-settle3]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/settle-model3.txt
[ev-settle3-src]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/src/settle_model3.py
[ev-akidx]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/act-key-index.txt
[ev-rc]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/retention-clock.txt
[ev-tcp]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/tcp-handshakes.txt
[ev-files3]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/file-table-3.txt
[ev-tao]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/tao-exit.txt
[ledger]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md
[s3-r3-13]: https://github.com/findsyoujobs/findsyoujobs/blob/12290bdc04aaf61fe83f7a92b601405382ff3343/coding-agent/specs/03-llm.md#r3-13
[agents-defaults]: ../AGENTS.md#engineering-defaults
[ev-files]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/file-table.txt
[ev-files-src]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/src/file_table.py
[sqlite-wal]: https://www.sqlite.org/fileformat2.html#walformat
[rust-instant]: https://doc.rust-lang.org/std/time/struct.Instant.html
[ms-s0]: https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/modern-standby-vs-s3
[adr3]: ../adr/0003-store-and-keychain.md
[adr4]: ../adr/0004-the-clock-across-a-sleep.md
[agents-r1]: ../AGENTS.md#1-write-plainly
[agents-r4]: ../AGENTS.md#4-plan-first
[agents-r6]: ../AGENTS.md#6-keep-it-simple
[d5.7]: ../docs/design/applying.md#57-settle-every-submit-by-reading
[d10.4]: ../docs/design/product-and-build.md#104-when-the-computer-sleeps
[d19.3]: ../docs/design/product-and-build.md#193-options-for-a-desktop-build
[vp7]: ../docs/verify.md#p7
[vp8]: ../docs/verify.md#p8
[vp12]: ../docs/verify.md#p12
[vp22]: ../docs/verify.md#p22
[vp23]: ../docs/verify.md#p23
[panics]: #what-a-caught-panic-leaves
[settle]: #the-settle-table
[files]: #the-files-each-pull-request-touches
[s5.3]: ../specs/02-store-and-runner.md#53-the-runner
[s5.4]: ../specs/02-store-and-runner.md#54-the-clock-and-the-scheduler
[s5.6]: ../specs/02-store-and-runner.md#56-secrets
[s5.9]: ../specs/02-store-and-runner.md#59-the-ui
[s5.8]: ../specs/02-store-and-runner.md#58-actions-and-events
[s6]: ../specs/02-store-and-runner.md#6-tests
[s01-dispatch]: ../specs/01-skeleton.md#52-the-dispatcher
[s13-5.2]: ../specs/13-chat-agent.md#52-migration-0011
[r1-5]: ../specs/01-skeleton.md#r1-5
[r1-7]: ../specs/01-skeleton.md#r1-7
[r11-26]: ../specs/11-applier.md#r11-26
[ui-casey]: ../specs/ui.md#48-casey
[ui-notdrawn]: ../specs/ui.md#6-not-drawn
[ui-sidebar]: ../specs/ui.md#41-the-sidebar
[ui-states]: ../specs/ui.md#5-states-every-screen-shows
[r2-1]: ../specs/02-store-and-runner.md#r2-1
[r2-2]: ../specs/02-store-and-runner.md#r2-2
[r2-3]: ../specs/02-store-and-runner.md#r2-3
[r2-5]: ../specs/02-store-and-runner.md#r2-5
[r2-6]: ../specs/02-store-and-runner.md#r2-6
[r2-7]: ../specs/02-store-and-runner.md#r2-7
[r2-8]: ../specs/02-store-and-runner.md#r2-8
[r2-9]: ../specs/02-store-and-runner.md#r2-9
[r2-12]: ../specs/02-store-and-runner.md#r2-12
[r2-13]: ../specs/02-store-and-runner.md#r2-13
[r2-14]: ../specs/02-store-and-runner.md#r2-14
[r2-15]: ../specs/02-store-and-runner.md#r2-15
[r2-16]: ../specs/02-store-and-runner.md#r2-16
[r2-17]: ../specs/02-store-and-runner.md#r2-17
[r2-18]: ../specs/02-store-and-runner.md#r2-18
[r2-19]: ../specs/02-store-and-runner.md#r2-19
[r2-20]: ../specs/02-store-and-runner.md#r2-20
[r2-21]: ../specs/02-store-and-runner.md#r2-21
[r2-22]: ../specs/02-store-and-runner.md#r2-22
[r2-23]: ../specs/02-store-and-runner.md#r2-23
[r2-24]: ../specs/02-store-and-runner.md#r2-24
[r2-25]: ../specs/02-store-and-runner.md#r2-25
[r2-26]: ../specs/02-store-and-runner.md#r2-26
[r2-31]: ../specs/02-store-and-runner.md#r2-31
[r2-32]: ../specs/02-store-and-runner.md#r2-32
[r2-33]: ../specs/02-store-and-runner.md#r2-33
[r2-34]: ../specs/02-store-and-runner.md#r2-34
[r2-35]: ../specs/02-store-and-runner.md#r2-35
[r2-38]: ../specs/02-store-and-runner.md#r2-38
[r2-39]: ../specs/02-store-and-runner.md#r2-39
[r2-40]: ../specs/02-store-and-runner.md#r2-40
[r2-41]: ../specs/02-store-and-runner.md#r2-41
[r2-42]: ../specs/02-store-and-runner.md#r2-42
[r2-43]: ../specs/02-store-and-runner.md#r2-43
[r2-44]: ../specs/02-store-and-runner.md#r2-44
[r2-45]: ../specs/02-store-and-runner.md#r2-45
