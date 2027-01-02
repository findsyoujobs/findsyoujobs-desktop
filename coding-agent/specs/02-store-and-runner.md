# Step 2: the store and the runner

## 1. Outcome

The app keeps its data in 1 SQLite file that migrates itself, keeps secrets in the OS keychain, and runs every slow piece of work as a durable operation: queued, run in its lane, shown with its progress, cancellable, retryable, and still accounted for after a crash or a sleep. A user sees it in the sidebar's run inbox, on Activity's Runs tab and in Settings, Privacy and data. Every later step's slow work plugs into this runner.

## 2. Scope

**In.** The `store` crate: the writer and reader threads, migrations, backups, and the close on every quit path. The runner, as a module of the core: lanes, priority, cancel, retry, crash recovery and progress events. The clock, the wake source of each OS, the scheduler and its first schedule. Secrets in the keychain. The degraded boot. The flight recorder. The run inbox, Activity's Runs tab, Settings, Privacy and data, and General's rows about running in the background. Export, and the import action. The data folder and moving it. The idle-sleep block, catch-up on wake, the network wait after a wake, and start at login. Deletes by age, counted in the app's running time. The [plan for step 2][plan] splits these into pull requests.

**Built with a later step.** Each of these needs a kind of work that step 2 doesn't have ([R2.3][R2.3], and the plan's [rulings][plan-rulings]):

- Casey's questions, [R2.35 to R2.37][R2.35], with step 3's first question for the candidate.
- Import's entry on onboarding, with step 4.
- Browser admission, [R2.15][R2.15], and the risk ledger, [R2.26 to R2.30][R2.26] with Activity's Risk tab, with step 9.
- The page reads and settles of [R2.33][R2.33], with step 11.
- The act key of [R2.43][R2.43] and the unsettled step of [R2.41][R2.41], with [the settle table][s5.3], `operations.check`, `operations.confirm`, "Not confirmed" in Runs and in the run inbox, Activity's Sends tab, and "Delete everything", which deletes `backups/` too, with step 11.

**Out.** Every domain table: each lands in the migration of the step that first writes it, never earlier ([R2.3][R2.3]). The cost ledger and Activity's Cost column: step 3. The AI lanes' kinds: steps 3 to 7.

## 3. What the old app teaches

| Read | What it holds |
|---|---|
| [`docs/internal/queueing.md`][queueing] | Lanes, who asked, the 2 queue choices, the default, what the runner does with threads. Old app D50 to D52, D73 |
| `sidecar/app/runner/runner.py` | Submit, cancel (queued at once, running only for polling kinds), boot recovery, the progress publish |
| `sidecar/app/runner/policy.py` | `DISPATCH_PRIORITY`: apply and linkedin_login 0, tailor and cover 1, draft and send 2, extract and discover 3, score 8, scan 9, everything else 5 |
| `sidecar/app/api/operations.py` | Retry: a new row with the old input, and the failed row stays as the record |
| `src-tauri/src/sidecar.rs` lines 36 to 52 | The crash-loop latch: the last 5 boot outcomes, 3 bad in a row starts the next run with the scheduler off, 60 s healthy resets it. Old app D27, D40 |
| `sidecar/app/scheduler/` and `seed.py` | The 60 s tick, the schedules table, what's seeded off and why |
| `sidecar/app/observability/` | Spans per operation in a local store, 30-day retention |
| [`docs/internal/data-model.md` sections 3.5][datamodel-3.5], 6.1, 6.9 | Why `operations` has no foreign keys, and that it grew without bound (old app S-C22) |

**Defects never to copy** (Fact):

1. Boot recovery marked an orphaned `running` row `failed` with a note (`runner.py` `recover`). The user couldn't tell a crash from a real failure. Here it's its own state, `interrupted`.
2. A running operation of most kinds couldn't be cancelled: a call blocked in an engine ran to its own timeout (`runner.py` `cancel`). Here every running operation stops within 2 s ([R2.9][R2.9]).
3. Retry recorded its link inside `result_ref` JSON (`operations.py` line 94), so "was this retried?" needed a JSON read. Here it's a column.
4. The operations table grew without bound (old app S-C22). Here a daily maintenance operation prunes it ([R2.12][R2.12]).
5. The runner read the saved Parallel AI calls only after the next Settings save ([`queueing.md` section 6][queueing-6]). Here settings apply from boot.
6. A feature branch's dev build migrated the user's real database forward, and every other build then failed at boot. Here a debug build uses its own data folder, and a database newer than the app is refused with a screen that says so ([R2.4][R2.4], [R2.5][R2.5]).
7. The scheduler woke every 60 s to look for due work. Here it waits for the earliest due time ([R2.17][R2.17]).

**Tests to sort.** `test_runner.py`'s lane and priority tests are product rules: rewrite them here ([section 6][s6]). `test_db_migration.py`'s Alembic tests test how the Python code was built, so leave them.

## 4. Requirements

| # | Requirement | Label, source |
|---|---|---|
| <a id="r2-1"></a>R2.1 | 1 writer thread owns the read-write SQLite connection, and 1 reader thread owns a read-only connection. Async code reaches each through a channel and never blocks the runtime | Requirement, [design section 19][brief]. The crate is rusqlite: Decision taken by the agent, measured ([ADR 0003][adr3]). The reader is a Decision taken by the agent: through 1 thread a read waited 182.7 ms behind a 100,000-row write, and on its own thread its p99 was 0.027 ms ([reader run][ev-reader]) |
| <a id="r2-2"></a>R2.2 | Migrations are numbered `.sql` files run in order, each in its own transaction with its `PRAGMA user_version`, so a failed migration leaves the database as it was. A migration never changes after it merges. A test prepares every SQL statement of the store against the latest schema | Requirement, [design section 19][brief]. The statement test is a Decision taken by the agent: a column that a query names and the schema lacks fails CI, never a candidate's run |
| <a id="r2-3"></a>R2.3 | A table lands in the migration of the step that first writes it. No table exists without a writer | Requirement, old app [`data-model.md` section 6.2][datamodel-6.2] |
| <a id="r2-4"></a>R2.4 | A debug build uses `<data>/dev/` as its data folder, and a release build uses `<data>/` | Requirement, old app defect 6 |
| <a id="r2-5"></a>R2.5 | When the database's `user_version` is newer than the app knows, the app opens a screen that names both versions and changes nothing on disk, also when a newer version crashed and left a `-wal` file. The app reads `user_version` from the files' bytes before SQLite opens them: the main file's header, and when a `-wal` exists, the newest committed frame of page 1 in it. A file that the app can't read as SQLite stops the open with `database_unreadable` and its own screen, and changes nothing on disk either | Requirement, old app defect 6. The bytes read is a Decision taken by the agent. When a `-wal` was left, a read-write open, a read-only open and an open with `SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE` each changed the folder ([newer-database run][ev-newer]). In 14 cases the bytes read matched SQLite's own read of a copy or refused, and every folder stayed byte for byte the same ([bytes run][ev-bytes]). On HFS+, it read a 5 GB database in at most 0.20 s, where the copy took up to 17.3 s ([cost run][ev-cost]) |
| <a id="r2-6"></a>R2.6 | Before it migrates, the app copies the database with `VACUUM INTO` under a temporary name, syncs it, and renames it to `<data>/backups/<old version>.sqlite`. It keeps the newest 3. Maintenance deletes a backup once the app's running time has grown by 30 days since it first saw the backup, and never the newest ([R2.44][R2.44]). If the copy fails, nothing migrates, and the app names the space the copy needs | Decision taken by the agent: a bad migration on a user's only copy has no undo. The temporary name is measured: `VACUUM INTO` onto a file left by an attempt that failed failed with "output file already exists" ([backup run][ev-retry]) |
| <a id="r2-7"></a>R2.7 | Every slow, networked or paid piece of work is an operation row written before the work starts | Requirement, [design section 19][brief] |
| <a id="r2-8"></a>R2.8 | Each operation records who asked: `user`, `agent`, `schedule`, or `app` (work the app queued after another operation). Activity names them "You", "Casey", "A schedule" and "Autopilot" | Requirement, [design section 19][brief], and old app [`queueing.md` section 4][queueing-4]. The names, [`ui.md` section 4.10][ui-activity] |
| <a id="r2-9"></a>R2.9 | Cancel stops a queued operation at once and a running one within 2 s, for every kind. A run that holds an unsettled step turns `unconfirmed` when cancelled and keeps its step, and only the events of [R2.41][R2.41] read it again ([design section 19.7, settle by reading][browser-5]) | Requirement |
| <a id="r2-10"></a>R2.10 | When the app starts and finds a `running` row with no unsettled step, it marks it `interrupted`. The user can retry it. `queued` rows run again, `waiting` rows keep waiting, and a `running` or `unconfirmed` row with an unsettled step follows [R2.41][R2.41] | Requirement, [design section 19][brief], and old app defect 1 |
| <a id="r2-11"></a>R2.11 | Retry writes a new row with the same input and `retry_of` set to the old row. A kind that can't be retried from Activity says where to retry it. A retry whose act key another row holds refuses with `act_key_taken` ([R2.43][R2.43]) | Requirement, old app `operations.py` |
| <a id="r2-12"></a>R2.12 | A daily maintenance operation deletes finished operations older than the "Runs" window and log files older than the "Step logs" window, both set in Settings, Privacy and data. "Runs" offers 30 days, 90 days (the default), 1 year or "For good". "Step logs" offers 7 days, 30 days (the default), 90 days or "For good". A run whose step log is gone keeps its times and how it ended. Age counts the app's running time ([R2.44][R2.44]). Maintenance never deletes a row in `unconfirmed`, a row that holds an unsettled step, or a `succeeded` row that holds an act key, whatever its age ([R2.43][R2.43]) | Requirement, old app S-C22. The choices, [`ui.md` section 4.11][ui-settings]. The keep rule is a Decision taken by the agent, the build coordinator's ruling on the third review. With maintenance free to delete those rows, the settle model landed 2 acts in 3,210 of 145,635 states ([act key model][ev-settle3]) |
| <a id="r2-13"></a>R2.13 | The runner picks the next operation by: the user's and the agent's requests first, then the kind's priority, then the oldest | Requirement, old app D50, [`queueing.md` section 4][queueing-4] |
| <a id="r2-14"></a>R2.14 | A run's lane follows its kind and who asked. 1 table in the store, `kind_lanes`, maps each kind and each value of `requested_by` to a lane, so a later step adds its kinds' rows in its own migration with no change to the schema. A lane caps how many of its operations run at once, and a lane's cap is never borrowed by another lane | Requirement, old app D50 to D52, D73. The table is a Decision taken by the agent, the build coordinator's ruling on the third review: step 3's plan puts a model kind that the candidate or Casey asked for in `ai_requests`, and the same kind from a schedule in its own lane ([step 3's R3.13][s3-r3-13]) |
| <a id="r2-15"></a>R2.15 | A browser operation declares the origin and the account it touches. The runner admits 1 operation per origin, 1 per outside account such as LinkedIn, and at most 1 that types at a time ([step 9 R9.2][R9.2]) | Decision, maintainer, 2026-11-04, [design section 8.5][parallel] |
| <a id="r2-16"></a>R2.16 | Each change of an operation's state or progress reaches the UI as an `operation.changed` event within 100 ms. Progress lives in the runner's memory and in that event, never in the store | Requirement. Progress outside the store is a Decision taken by the agent: each commit costs about 4 ms ([ADR 0003][adr3]) |
| <a id="r2-17"></a>R2.17 | The scheduler waits until the earliest enabled schedule's due time, and it wakes early when a schedule changes or the computer wakes. It queues each due schedule's work with `requested_by = schedule`, and it never queues a kind that already has a `queued`, `running` or `waiting` row for the same subject. A submit of an act whose key another row holds is refused by the index of [R2.43][R2.43], and the planner logs the refusal | Requirement, Python scheduler. The wait in place of a 60 s tick is a Decision taken by the agent under ban B2 |
| <a id="r2-18"></a>R2.18 | When 3 runs in a row end without a clean exit, and none ran 60 s healthy, the next run starts with the scheduler off and shows the degraded-boot banner with a Resume button | Requirement, old app D27, D40 |
| <a id="r2-19"></a>R2.19 | Secrets live only in the OS keychain: the macOS Keychain, the Windows Credential Manager, or a Secret Service on Linux. The database holds only a masked hint. If no keychain is available, the app still runs, and each save of a secret fails with `keychain_unavailable`, which names the cause and the fix where the save failed | Requirement, [design section 19][brief]. No second store is a Decision taken by the agent: [`AGENTS.md` rule 1][agents-r1] allows no fallback, and [`ui.md` section 4.11][ui-settings] says passwords live in the keychain, "never the app's database" |
| <a id="r2-20"></a>R2.20 | Each operation's spans and logs carry its id, and Activity shows an operation's timeline from them | Requirement, Python flight recorder |
| <a id="r2-21"></a>R2.21 | Logs never hold prompt text, resume text or message body. 1 redaction function drops every field marked as user text | Decision taken by the agent: the canvas draws no "Log message content" switch ([`ui.md` section 4.11][ui-settings]), and the canvas wins ([step 1 plan ruling 9][plan1-rulings]) |
| <a id="r2-22"></a>R2.22 | Timestamps are stored as INTEGER milliseconds since the Unix epoch, UTC, in columns ending `_at` | Decision taken by the agent: sortable, indexable, 1 format |
| <a id="r2-23"></a>R2.23 | Ids are UUIDv7 strings | Decision taken by the agent: time-ordered, as the old app used |
| <a id="r2-24"></a>R2.24 | Export writes 1 zip of all the candidate's data, with the parts of [design section 19.6][s19.6]. It holds no ATS password, LLM key or browser session | Decision, maintainer, [Q-EXPORT][q-export] |
| <a id="r2-25"></a>R2.25 | Import runs only on a clean install, restores every row, and then lists each account the candidate signs in to again. A malformed or newer-version zip is refused before anything is written. Its entry is 1 link on onboarding's first step | Decision, maintainer, [Q-EXPORT][q-export]. The entry is a Decision taken by the agent: the canvas draws no Import, and a clean install is a candidate in onboarding |
| <a id="r2-26"></a>R2.26 | Each risk signal is 1 row: site, account, signal, time, the work it touched, the proof, the pause it caused and the time the pause ends. Every step that sees a signal writes it through the internal function `risk::record` | Decision, maintainer, [design section 7.8][s7.8]. An internal function in place of an action is a Decision taken by the agent: no screen records a signal |
| <a id="r2-27"></a>R2.27 | The risk view lists each site and account with its signals, newest first. Signals the app cleared itself are listed too, with a count per site per week | Decision, maintainer, [design section 7.8][s7.8] |
| <a id="r2-28"></a>R2.28 | A risk signal pauses only the site and the kind of work it touches, for the time the site names, else the default of [design section 7.8][s7.8]. A repeat doubles the wait up to its ceiling. When the wait ends, the runner makes 1 read on the site and resumes only if the read is clean. A sign-out waits for the session to work again, and a LinkedIn checkpoint waits until the session check reads the session as working and the candidate clicks Continue on 1 prompt. Work on every other site keeps running | Decision, maintainer, [design section 7.8][s7.8] (Q-RISK-SIGNALS) |
| <a id="r2-29"></a>R2.29 | Every site and kind of work has a cap per hour, day and week. A risk setting with 3 positions sets the back-off after a signal at count N. Safest, the default: the learned cap drops to 80% of N, and after the pause the sending rate starts at the learned cap. Moderate: the learned cap drops to 90% of N, and the rate starts at the learned cap. No default position backs off more than 20% below N (maintainer, 2026-11-26). Most aggressive: the learned cap drops to N, the pause has no doubling, and the rate starts at the learned cap. In every position, each clean month raises the learned cap by 10%, never above the default, and no pause ends before the site's own time. The risk view shows each cap, the position and where the cap came from | Decision, maintainer, 2026-11-04, [design section 7.9][s7.9] |
| <a id="r2-30"></a>R2.30 | The limit counts live in 1 ledger per outside account, keyed by the account's own ID, outside every workspace's folder. They hold counts and times only | Decision, maintainer, [design section 13.3][ws] |
| <a id="r2-31"></a>R2.31 | While an operation runs or is ready to run now, the app blocks idle sleep (`PreventUserIdleSystemSleep` on macOS, `SetThreadExecutionState` on Windows, a logind inhibitor on Linux) and lets the display sleep. Work scheduled for later blocks nothing. A status line names what keeps the computer awake, with a button that ends the block. A setting picks always, only on power, or never, and always is the default | Decision, maintainer, [design section 10.4][s10.4] (Q-SLEEP) |
| <a id="r2-32"></a>R2.32 | When the computer wakes or the app starts, each schedule whose time passed runs once, not once per missed time. The app starts at login with its window hidden, unless the candidate turns off "Start when I log in" in Settings, General | Decision, maintainer, [design section 10.4][s10.4]. The switch, [`ui.md` section 4.11][ui-settings] |
| <a id="r2-33"></a>R2.33 | Sleep is a pause, never a failure. After a wake, the runner starts no run of a kind that needs the network until a TCP handshake to the host of the first such run succeeds, and that success fires the event `network.back`. A run that can't reach its host opens the same wait. A deadline counts only time awake. A form open across a sleep reads its page again before it types, and a submit in flight at sleep is settled by reading | Decision, maintainer, [design section 10.4][s10.4]. The wait in step 2 is a Decision taken by the agent, the build coordinator's ruling on the third review: scans and browser runs need it as much as model calls. Its probe times are step 3's ([step 3's ruling 15][s3-r15]) |
| <a id="r2-34"></a>R2.34 | The data folder is the OS user's own app data folder: `~/Library/Application Support` on macOS, `%APPDATA%` on Windows, and `$XDG_DATA_HOME` on Linux, with the app's folder at mode `0700` on macOS and Linux. A folder that already exists closes to every other user at the next start. All of the workspace's data sits under 1 workspace folder inside it. The limit ledgers and the browser profile, if the app owns one, sit outside the workspace folder | Decision, maintainer, 2026-11-04, [design section 13.3][ws] |
| <a id="r2-35"></a>R2.35 | A run that needs the candidate asks through the runner. Its row turns `waiting` with the question, holds no lane slot and no task, shows "Casey asked" in Activity, and stays in the inbox's Working group with a badge whose tooltip ends "Casey asked you" | Decision, maintainer, 2026-12-21, [R13.16][chat-r13-16]. The words, [`ui.md` sections 4.1][ui-4.1] and [4.10][ui-activity] |
| <a id="r2-36"></a>R2.36 | The question is a Casey message in the thread of that application, or of that company when no application exists, or in a thread of its own when the run has neither. A thread is unread while its newest Casey message is newer than its read time. Casey's bubble counts the unread threads, and the count is computed, never stored | Decision, maintainer, 2026-12-21, [R13.16][chat-r13-16]. The bubble, [`ui.md` section 4.8][ui-casey]. The computed count, [`AGENTS.md`][agents] 1 source of truth |
| <a id="r2-37"></a>R2.37 | The candidate's answer is stored as their message in the thread, and the run turns `queued` again in the same transaction. The run reads the answer and goes on from its own saved work | Decision taken by the agent: a retry is a new row ([R2.11][R2.11]), and an answer goes on with the same run |
| <a id="r2-38"></a>R2.38 | "Move it" in Settings, Privacy and data moves the whole data folder to a folder the candidate picks, while no other operation runs. The OS's app data folder then keeps only 1 file that names the new place. When that place is missing at start, the app writes nothing and shows "The data folder is gone" with "Try again" and "Change the data folder" | The canvas, [`ui.md` section 4.11][ui-settings] and the Usage error of [section 4.9][ui-usage]. The file that names the place is a Decision taken by the agent |
| <a id="r2-39"></a>R2.39 | While "Keep running when the window closes" is on, the default, closing the window leaves the core and its runs going. Quit stops everything | The canvas, [`ui.md` section 4.11][ui-settings]. The default is a Decision taken by the agent: "Start when I log in" opens the window hidden, so the scheduler must run with no window |
| <a id="r2-40"></a>R2.40 | A store job that panics rolls its transaction back, and its thread reopens its connection and answers `store_panicked`, as does a reply channel that closes. A run that panics ends `failed` with `run_panicked` and frees its lane, and a run that holds an unsettled step turns `unconfirmed` instead ([R2.41][R2.41]). No code holds a transaction or a lock across an await. The plan's [panic table][plan-panics] names what a caught panic leaves for each action that holds a transaction | Decision taken by the agent: a panic leaves no half-written row and no stuck lane ([prototype evidence][ev]) |
| <a id="r2-41"></a>R2.41 | Before an irreversible act, a run commits the act's name as its unsettled step, and that commit checks the act key again ([R2.43][R2.43]). From then on the row follows [the settle table][s5.3]. A settle read that proves the act happened ends the row `succeeded`, and a read that proves it did not ends it `failed`. Both clear the step in the transaction that stores the proof. Any other end of the read turns the row `unconfirmed` with its step kept, and only the app's start, the network's return, a mail that matches the act key and "Read the page again" queue the read again. A matching mail that comes while the read runs is kept, and the read's end queues 1 more read. A queued row with a step runs only its kind's settle read, never the act. The outcome lives only on the row, as its state, its step and its result, and only the runner writes it, in the transactions of the settle table. "I know it went in" ends the row `succeeded` on the candidate's word. No row ends `failed`, `cancelled` or `interrupted` while it holds a step. Until the step clears, Activity's "How it ended" reads "Not confirmed" | [Design section 5.7][d5.7], settle by reading, and [R11.26][R11.26]: "a submitted one never runs again". The settle table is a Decision taken by the agent. A search over every reachable state of 1 job with 2 requesters, maintenance, a kept mail and a kill broke none of its 4 checks in 105,177 states, with no rule outside the tables ([act key model][ev-settle3]). Under the rules this table replaced, 1,623 states landed 2 acts ([settle model][ev-settle]). The words, [`ui.md` section 6][ui-6] |
| <a id="r2-42"></a>R2.42 | Every way the app quits closes the store: the reader thread closes its connection, then the writer thread closes its own, and both threads end. The ways are Quit, the last window's close while "Keep running when the window closes" is off, a logout or a shutdown, SIGTERM, SIGINT and SIGHUP, an update's restart, and `data.move`, which closes the store before it opens the moved one. So a `-wal` file at start means that the app crashed or was killed | Decision taken by the agent. With the reader closed first, the close left only the main file. With the writer closed first, the `-wal` and the `-shm` stayed, and a process that exited with both connections open left a 12,392-byte `-wal` ([close run][ev-close]) |
| <a id="r2-43"></a>R2.43 | Every act that can't be undone, such as a submit, an invite or a message, carries an act key that its kind builds from the act's name and what it acts on, such as `submit:job:<job id>`. The store holds at most 1 row per act key in `queued`, `running`, `waiting`, `unconfirmed` or `succeeded`, through a unique index, never through a read before a write. A submit or a retry whose key another row holds fails that index and returns `act_key_taken` with that row's id and state, to a screen and to Casey alike. The transaction that commits the act's name as the row's step checks the key again. A row frees its key only when it ends `failed`, `cancelled` or `interrupted`, and a row that reached its act ends `failed` only by a read that proved the act did not happen. "Apply now", autopilot, a schedule and Casey all submit through `Runner::submit` | Decision taken by the agent, the build coordinator's ruling on the third review. Without the key, a second row queued before the first one's read proved it went in sent twice. With it, 0 of 105,177 states broke a check, and without it 118,575 of 1,069,778 states landed 2 acts ([act key model][ev-settle3]). On SQLite 3.53.4 the index refused each second row, also from 2 connections at once ([index run][ev-akidx]) |
| <a id="r2-44"></a>R2.44 | A delete by age never acts on 1 reading of the wall clock. The store keeps the app's running time, a counter that grows only by the awake time that `Instant` measures while the app runs. A finished row records the counter, and a step-log file or a backup gets it when maintenance first sees the file. A row or a file is past its window when the counter has grown by more than the window since then. In the worst case a run, a step log or a backup stays past its window by every hour the app was not running, and on macOS and Linux by every hour the computer slept. Nothing is ever deleted early | Decision taken by the agent, the build coordinator's ruling on the third review, measured. A clock set 1 year ahead, then back, deleted 91 runs, 31 step logs and 30 backups with 1 reading of the wall clock. Left ahead for 2 passes, the same jump deleted the same under 2 consistent passes. Running time deleted only what 1 day of running aged ([retention run][ev-rc]). On this Mac `Instant` counted 72.4% of the wall time since boot, so a 90-day window lasts about 124 days ([clock run][ev-clocks]) |
| <a id="r2-45"></a>R2.45 | The wall clock can move both ways. Each time the scheduler wakes, a schedule whose `next_due_at` sits more than 1 interval after `Clock::now()` first gets `now + interval`, and every `DueAt` sits at most its own span after now. So after a clock set back, every schedule runs within 1 interval. The clock seam moves the wall clock by a signed number of ms | Decision taken by the agent, the build coordinator's ruling on the third review. After a jump of 1 year ahead and back, a daily schedule did not run in the next 3 days, with its due time 8,712 hours ahead. With the rule it ran 24 hours after the set-back ([retention run][ev-rc]) |

## 5. Design

### 5.1 The store

`crates/store`, on rusqlite 0.44 with `bundled` and `cache` ([ADR 0003][adr3]). No other crate depends on rusqlite, so no SQL lives anywhere else.

- `Store::open(path) -> Result<Store, StoreError>` opens the file in this order:
  1. It makes the folder, or closes an existing one to every other user on macOS and Linux ([R2.34][R2.34]).
  2. It reads `user_version` from the files' bytes and opens no file for writing, because a newer version that crashed leaves its version in the `-wal` file, and the main file's header then names an older one ([R2.5][R2.5]). The version is the big-endian 4-byte number at offset 60 of the main file's 100-byte header. If `<db>-wal` exists, the read walks its frames as [the WAL format][sqlite-wal] defines them. A frame counts while its salts match the `-wal` header's and its checksum chain holds. The version is then the one in the newest frame of page 1 at or before the last commit frame that counts, and with no such frame, the main file's.
     - A version newer than the app's last migration returns `database_too_new` with both versions, and nothing else opens.
     - A main file of 1 to 99 bytes, a main file that doesn't start with "SQLite format 3", a missing or empty main file beside a `-wal` that holds a committed page 1, and a read error each return `database_unreadable` with what failed, and nothing else opens. SQLite itself reads the short file as version 0, and deletes that `-wal` on open.
     - A missing main file, or an empty one with no such `-wal`, is a new store at version 0.
  3. It opens the writer's connection and sets `journal_mode=WAL`, `foreign_keys=ON`, `busy_timeout=5000`, `synchronous=FULL`, `fullfsync=ON` and `checkpoint_fullfsync=ON`. `fullfsync` matters only on macOS, where plain `fsync` leaves the data in the drive's cache.
  4. An older version is backed up, then migrated ([R2.6][R2.6]).
  5. It starts the writer thread, which owns that connection, then opens a read-only connection and starts the reader thread, which owns it ([R2.1][R2.1]).
- **The backup**, before the first pending migration, where N is the old `user_version`:
  1. It deletes a leftover `backups/N.sqlite.partial` and `backups/N.sqlite.partial-journal`.
  2. It writes `VACUUM INTO 'backups/N.sqlite.partial'`, and syncs the file with `File::sync_all`, which calls `F_FULLFSYNC` on macOS.
  3. It renames the file to `backups/N.sqlite`, over any copy that an attempt that failed left, and syncs the folder on macOS and Linux.
  4. It deletes all but the newest 3 backups.
  5. If a step fails, such as on a full disk, it deletes both partial files, migrates nothing, and returns `backup_failed` with the bytes the copy needs: the database's page count less its free pages, times the page size. The window shows the failed-backup card of [section 5.9][s5.9].
- `store.write(|conn| -> Result<T>)` and `store.read(|conn| -> Result<T>)` each send a closure over a channel to their thread and await a oneshot reply. A reply channel that closes maps to `store_panicked`. Every read action uses `read`, so a long write never holds a screen's read. Every query lives in `store` as a named function (`ops::enqueue`, `ops::claim_next`), and every SQL string is a named constant. A test prepares each constant against a freshly migrated database ([R2.2][R2.2]).
- A write transaction holds the writer thread for its whole length, so each transaction stays short: no network call and no LLM call inside 1. A step that writes many rows writes them in transactions of at most 10,000 rows, since each commit costs about 4 ms, and 10,000 rows took 36.3 ms with reads beside them ([reader run][ev-reader]). An import is the 1 exception: it runs alone on a clean install, in 1 transaction ([R2.25][R2.25]).
- Each thread runs each job inside `catch_unwind`. After a panic it drops its connection, which rolls the open transaction back, opens it again with the same pragmas, and answers the caller `store_panicked` ([R2.40][R2.40]).
- `Store::close` sends the reader thread its close and waits for the thread to end, then does the same for the writer. The writer's connection is then the last one, so SQLite checkpoints the `-wal` into the main file and deletes the `-wal` and the `-shm` ([R2.42][R2.42]). [Section 5.12][s5.12] lists the quit paths that call it.
- Migrations: `crates/store/migrations/NNNN_name.sql`, embedded with `include_str!`, applied in order inside 1 transaction each, `PRAGMA user_version = NNNN` last. Only the last pending migration commits with `synchronous=FULL`, which writes the whole log to the disk. The ones before it commit with `synchronous=NORMAL` and don't wait. A power cut before the last commit leaves the store at the version of an earlier commit, and the next start migrates from there.
- The UI never reads a table. It reads action outputs, whose Rust types generate `ui/src/api/types.ts` through step 1's codegen, and CI fails when the generated file differs ([spec 01 section 5.3][s01-types]).

### 5.2 Step 2's migrations

Each pull request of step 2 adds the tables it writes as the next migration, so no merged migration changes ([R2.2][R2.2], [R2.3][R2.3]). The plan's [pull request table][plan-prs] names the order.

```sql
-- 0001, with the store: the settings row
CREATE TABLE settings (
  id                        INTEGER PRIMARY KEY CHECK (id = 1),
  operations_retention_days INTEGER DEFAULT 90 CHECK (operations_retention_days IS NULL OR operations_retention_days IN (30, 90, 365)),
  log_retention_days        INTEGER DEFAULT 30 CHECK (log_retention_days IS NULL OR log_retention_days IN (7, 30, 90))
);
INSERT INTO settings (id) VALUES (1);

-- 0002, with the shell: the theme and the language
ALTER TABLE settings ADD COLUMN language TEXT NOT NULL DEFAULT 'en' CHECK (language IN ('en', 'de', 'es', 'fr', 'hi', 'it', 'ja', 'nl', 'pl', 'pt', 'ru', 'zh', 'ar'));
ALTER TABLE settings ADD COLUMN theme TEXT NOT NULL DEFAULT 'system' CHECK (theme IN ('light', 'system', 'dark'));

-- 0003, with the runner
CREATE TABLE operations (
  id             TEXT PRIMARY KEY,
  kind           TEXT NOT NULL,
  state          TEXT NOT NULL CHECK (state IN ('queued','running','waiting','unconfirmed','succeeded','failed','cancelled','interrupted')),
  requested_by   TEXT NOT NULL CHECK (requested_by IN ('user','agent','schedule','app')),
  job_id         TEXT,
  application_id TEXT,
  contact_id     TEXT,
  batch_id       TEXT,
  parent_id      TEXT,
  retry_of       TEXT,
  input          TEXT NOT NULL DEFAULT '{}',
  result         TEXT,
  error_code     TEXT,
  error_detail   TEXT,
  created_at     INTEGER NOT NULL,
  started_at     INTEGER,
  finished_at    INTEGER,
  finished_running_ms INTEGER
);
CREATE INDEX ix_operations_queue ON operations (state, requested_by, created_at);
CREATE INDEX ix_operations_kind ON operations (kind, created_at);
CREATE INDEX ix_operations_finished ON operations (finished_at);
CREATE INDEX ix_operations_job ON operations (job_id, kind);
CREATE INDEX ix_operations_application ON operations (application_id, kind);
CREATE INDEX ix_operations_contact ON operations (contact_id, kind);
CREATE INDEX ix_operations_batch ON operations (batch_id);
CREATE INDEX ix_operations_retry ON operations (retry_of);
CREATE INDEX ix_operations_kept ON operations (finished_running_ms);

CREATE TABLE kind_lanes (
  kind         TEXT NOT NULL,
  requested_by TEXT NOT NULL CHECK (requested_by IN ('user','agent','schedule','app')),
  lane         TEXT NOT NULL,
  PRIMARY KEY (kind, requested_by)
) WITHOUT ROWID;
WITH k(kind, lane) AS (VALUES ('maintenance','maintenance'), ('data_export','data'), ('data_import','data'), ('data_move','data')),
     r(requested_by) AS (VALUES ('user'), ('agent'), ('schedule'), ('app'))
INSERT INTO kind_lanes (kind, requested_by, lane) SELECT k.kind, r.requested_by, k.lane FROM k, r;

CREATE TABLE app_clock (
  id         INTEGER PRIMARY KEY CHECK (id = 1),
  running_ms INTEGER NOT NULL
);
INSERT INTO app_clock (id, running_ms) VALUES (1, 0);

-- the next free number, with the scheduler
CREATE TABLE schedules (
  id                TEXT PRIMARY KEY,
  kind              TEXT NOT NULL UNIQUE,
  interval_minutes  INTEGER NOT NULL CHECK (interval_minutes > 0),
  next_due_at       INTEGER NOT NULL,
  enabled           INTEGER NOT NULL CHECK (enabled IN (0,1)),
  last_operation_id TEXT
);
INSERT INTO schedules (id, kind, interval_minutes, next_due_at, enabled)
VALUES ('<a fixed UUIDv7 written in the file>', 'maintenance', 1440, 0, 1);

CREATE TABLE kept_files (
  path       TEXT PRIMARY KEY,
  running_ms INTEGER NOT NULL
);

-- 0005, with the idle-sleep block
ALTER TABLE settings ADD COLUMN keep_awake TEXT NOT NULL DEFAULT 'always' CHECK (keep_awake IN ('always','on_power','never'));

-- 0006, with the app's life
ALTER TABLE settings ADD COLUMN keep_running_when_closed INTEGER NOT NULL DEFAULT 1 CHECK (keep_running_when_closed IN (0,1));

-- 0007, with the network wait
CREATE TABLE network_wait (
  id            INTEGER PRIMARY KEY CHECK (id = 1),
  host          TEXT NOT NULL,
  opened_at     INTEGER NOT NULL,
  next_probe_at INTEGER NOT NULL
);

-- with step 11's first act, in step 11's migration
ALTER TABLE operations ADD COLUMN act_key TEXT;
ALTER TABLE operations ADD COLUMN step TEXT;
CREATE UNIQUE INDEX ux_operations_act_key ON operations (act_key)
  WHERE act_key IS NOT NULL AND state IN ('queued','running','waiting','unconfirmed','succeeded');
```

A `NULL` retention means "For good". `operations` has no foreign keys, because the record outlives its subjects (old app [`data-model.md` section 6.1][datamodel-6.1]). The state check lists `waiting` and `unconfirmed` from the start, because SQLite changes a check only by rebuilding the table. Step 3 writes the first `waiting` row, and step 11 the first `unconfirmed` one, with `act_key`, `step` and their index as written above ([R2.43][R2.43]). `finished_running_ms`, `app_clock` and `kept_files` hold the app's running time ([R2.44][R2.44]). `kind_lanes` maps each kind and each requester to its lane, and each later step inserts its kinds' rows in its own migration ([R2.14][R2.14]). `network_wait` holds 1 row while the network wait is open ([R2.33][R2.33]). "Start when I log in" has no column, because the OS's login item is its 1 source of truth.

Later steps add columns to `settings` in their own migrations, 1 real column per setting the core reads, such as step 3's `ai_queue_mode`. The language and the theme have a column each ([`01-skeleton.md`][01skeleton] [R1.16][R1.16]). A stored word that the core doesn't know returns `store_failed`, never a default.

### 5.3 The runner

`crates/core/src/runner/`. It lives in the core, because kinds, actions and `CoreError` live there, and a crate of its own would need a cycle.

- `Runner::submit(kind, requested_by, subject, input) -> Result<OperationId, CoreError>` inserts a `queued` row, commits it, and then signals the dispatch loop. It is the 1 path for every requester: a button, Casey, a schedule and autopilot ([`AGENTS.md`][agents] 1 path per action). `submit_many` inserts a batch in 1 transaction. A kind with no row in `kind_lanes` for that requester returns `no_lane`, and a test checks that every registered kind has its 4 rows. From step 11, the kind builds the row's act key, and a submit whose key another row holds fails the unique index and returns `act_key_taken` with that row's id and state ([R2.43][R2.43]).
- Each kind registers once: `KindSpec { name, priority, network: bool, retry: Generic | FromSurface(&'static str), run: fn(OpCtx, Value) -> BoxFuture<Result<Value, CoreError>> }`. `network` says that the kind's runs wait for `network.back` after a wake ([R2.33][R2.33]). `OpCtx` gives the run its id, a `CancellationToken`, a `progress(f32, note)` call and the core's handles. From step 11, a kind with an irreversible act also registers `act_key: fn(&Value) -> ActKey` and `settle`, its settle read, with the same shape as `run`, whose output is `sent`, `not_sent` or `unconfirmed` ([R9.7][R9.7]).
- The dispatch loop owns the runner's state and waits on 1 `tokio::sync::Notify`. A submit, a finish, a settings change, `scheduler.resume` and the clock's wake signal each signal it, and step 3 adds an answer. A cancel does not, because it makes no operation ready to start. A cancelled run's finish does. It never wakes on a timer ([section 5.4][s5.4]). Each time it wakes, for any reason, it looks at the queue. While a lane has room, 1 writer job picks that lane's next operation with this query and claims it:

  ```sql
  SELECT o.id FROM operations AS o JOIN kind_lanes AS l USING (kind, requested_by)
  LEFT JOIN json_each(?2) AS p ON p.key = o.kind
  WHERE o.state = 'queued' AND l.lane = ?1
  ORDER BY o.requested_by IN ('user', 'agent') DESC, p.value, o.rowid LIMIT 1;
  ```

  `?2` is a JSON object of each registered kind's priority, so the priority table lives only in Rust ([R2.13][R2.13], [`AGENTS.md`][agents] 1 source of truth). The query reads 1 lane at a time, because 500 rows of a full lane would hide an idle lane's rows. It sorts by `rowid`, because a clock set back gives a newer row an older `created_at`.
- For each row, it starts the operation if its lane has room. From step 9, a browser kind also needs the admission rule of [R2.15][R2.15]: its origin and its account are free, and it doesn't type while another operation types. Starting commits `running` and `started_at`, then spawns a tokio task.
- Lanes in this step: `maintenance` (cap 1) and `data` (cap 1), for export, import and the folder move. `crates/core/src/runner/lanes.rs` holds each lane's cap, and `kind_lanes` holds each kind's lane for each requester ([R2.14][R2.14]). Each later step adds its lanes to `lanes.rs` and its kinds' rows to `kind_lanes` in its own migration. The AI lanes and their caps (old app D50, D51, D73) come in step 3: `ai_requests` 4, `ai_writing` 4, and `scoring`, whose cap is 1 to 20 Parallel AI calls or unlimited, 4 by default. Step 11 adds `extract` (cap 1) with its kind.
- Progress lives in the runner's memory. `OpCtx::progress` keeps it there and emits `operation.changed` itself, because the loop can be waiting for a long write ([R2.16][R2.16]).
- A run ends `succeeded` with its result, `failed` with an error code, or `cancelled`. From step 11, a run that holds an unsettled step ends as the settle table below says. The end commits the state, `finished_at`, `finished_running_ms` and the result or error in 1 transaction, with the app's running time in `app_clock`, then emits `operation.changed` ([R2.44][R2.44]).
- A task that panics returns a `JoinError` whose `is_panic` is true. The loop marks its row `failed` with `run_panicked` and frees its lane slot, and from step 11 a row that holds an unsettled step turns `unconfirmed` instead ([R2.40][R2.40]). If the store refuses the write of a run's end, the loop marks the row `failed` with the store's error code in a second write. If the store refuses that too, the row stays `running` until the next start's `recover`. The loop holds no `std::sync::Mutex`, so no lock is left poisoned, and Clippy's `await_holding_lock` fails any code that holds a lock across an await.
- `cancel(id)`: a queued or a waiting row becomes `cancelled` in 1 transaction. A running one gets its token cancelled before any store call, so a long write never delays it. The runner keeps the cancel in memory until the row ends or the store refuses the cancel, so a row that the store claims meanwhile ends without its run. A cancel of a turn reaches the work it queued in the same 2 ways, and a turn that saves its last words hears it only if they are not saved ([spec 13 section 5.1](13-chat-agent.md#51-the-loop), item 5). Any other row stays as it is, and `operations.cancel` returns it. Every `run` selects on the token at each await, and the runner marks it `cancelled` when the task returns, whatever it returns. The same transaction ends the work that it queued and that did not start, so a run has no write of its own to wait for after a cancel. A run that returned before the cancel keeps its own end. If the task hasn't returned 2 s after the cancel, the runner drops it at its await, marks it `cancelled` with `error_code = cancel_forced`, and logs that kind as a defect to fix ([R2.9][R2.9]). From step 11, a row that holds an unsettled step turns `unconfirmed` in place of `cancelled` and keeps its step, as the settle table below says.
- `cancel_all(kind)` stops every operation of 1 kind, in the same 2 ways. It tells the running ones before any store call, and 1 write then ends the queued and the waiting ones. The runner keeps the cancel in memory until that write ends or the store refuses it, so a row of the kind that the store claims meanwhile ends without its run. An operation of the kind that is queued after the call runs ([R2.9][R2.9]).
- `recover()` at start: every `running` row with no unsettled step becomes `interrupted` with `finished_at` set ([R2.10][R2.10]). From step 11, a `running` or `unconfirmed` row with an unsettled step becomes `queued` again and keeps its step. The loop runs only its kind's `settle` for it, never `run`, with no click from the candidate ([R2.41][R2.41]). `scan::recover` then queues a scan that the end of the app cut short 1 more time ([step 5 section 5.6][s5-built]).
- `retry(id)`: allowed for `failed`, `cancelled` and `interrupted` rows of a `Generic` kind. It inserts a new row through `Runner::submit` with the same kind, subject and input, `retry_of = id`, and `requested_by` of whoever clicked. A row in any other state returns `not_retryable`. A `FromSurface` kind returns `retry_from_surface` with the surface's i18n key. From step 11, a retry whose act key another row holds returns `act_key_taken`.
- **The network wait** ([R2.33][R2.33]). After each wake signal, and when a run reports that it can't reach its host, the loop claims no run of a `network` kind. When such a run is next in line, the loop writes the 1 `network_wait` row with that run's host and `next_probe_at`, and probes: a TCP handshake to the host, bounded by `Clock::within` with `Deadline::NETWORK_PROBE` of 5 s, 65 times the slowest of 35 handshakes from the maintainer's Mac to 7 hosts the app calls ([handshake run][ev-tcp]). It probes at once, then at each `next_probe_at`, 15 s, 30 s and 60 s after the wait opened and then every 5 minutes, and at each wake signal. The first handshake that connects deletes the row and fires `network.back`, which signals the dispatch loop. Scans from step 5, browser runs from step 9 and step 3's `network` hold all wait on this 1 event, and step 11's settle table queues a read on it.

**The settle table.** From step 11, a kind with an irreversible act registers `settle`, its settle read, and a row past its point of no return holds the act's name as its unsettled step. This table is the whole of what happens to such a row ([R2.41][R2.41]), and [the plan][plan-settle] holds the same table. Every write commits in 1 transaction. `Deadline::SETTLE_READ` is 120 s, the settle window that the lab's form runner gave every real submit in the [submit ledger][ledger]. A read that passes it costs no second send: the row turns `unconfirmed`, and the next read event reads again.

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

The words the candidate sees in each state are in [section 5.9][s5.9].

**What survives a kill.** Every commit but those of the migrations ([section 5.1][s5.1]) runs with `fullfsync`, so a committed row survives a crash and a power cut. [P7][verify-p7]'s model kills the app after each moment below, and the SIGKILL test of [section 6][s6] kills a real process.

| Moment | What commits, in 1 transaction | A kill right after it |
|---|---|---|
| Submit | The `queued` row, with its act key from step 11, before `submit` returns | The row runs after the restart, and its key still refuses a second row |
| Claim | `running` and `started_at`, before the task starts | `recover` marks it `interrupted`, which frees its act key because it never acted, and its retry is a new row |
| A step's own work | The kind's own rows, in short transactions | The retry reads them and skips the done work, as a scan skips a job it already has |
| Before an irreversible act, from step 11 | The act's name as the unsettled step | `recover` turns the row `queued` again with its step, and the row runs only its kind's settle read, with no click ([R2.41][R2.41]) |
| During the act or its settle read, from step 11 | Nothing new | The step is still set, so the next start queues the read, never the act |
| The settle read's end, from step 11 | The outcome with the step cleared, or `unconfirmed` with the step kept | A cleared row is final. An `unconfirmed` row is queued for its read at the next start |
| A question, from step 3 | `waiting` and the Casey message | It stays `waiting` ([R2.35][R2.35]) |
| The answer, from step 3 | The candidate's message and `queued` | It runs after the restart ([R2.37][R2.37]) |
| The end | The final state, `finished_at`, `finished_running_ms`, and the result or error | Nothing is left to do |

### 5.4 The clock and the scheduler

`crates/core/src/clock.rs` holds the app's only clock ([ADR 0004][adr4]).

- `Clock::now()` returns the wall time as milliseconds since the Unix epoch, UTC ([R2.22][R2.22]). The wall time can move both ways, because the candidate or the OS can set the clock ([R2.45][R2.45]).
- `Clock::running()` returns the app's running time in ms: the value that `app_clock` held when the store opened, plus the awake time that `Instant` measured since. It never moves when the wall clock is set. On macOS and Linux it stands still while the computer sleeps, and on Windows it counts the sleep. Every delete by age reads it, and never `Clock::now()` ([R2.44][R2.44]).
- `Clock::until(at: DueAt)` returns once `Clock::now()` reaches `at`. Each time its timer fires or the wake signal comes, it compares `Clock::now()` with `at` and waits again while `at` is still ahead, so a timer only tells it when to look. A `DueAt` is a due time the app recorded first, with its span. Only `crates/store` builds one: from a schedule's `next_due_at` with its interval, from the boot history's `started_at` with its 60 s, and from `network_wait.next_probe_at` with its probe step. `until` waits at most that span of time awake, so a clock set back before the wait or during it never holds the wait longer than its span ([R2.45][R2.45]). Rust tests build one through `DueAt::at`, which compiles only under the `test-seams` feature ([R1.7][R1.7]).
- `Clock::within(limit: Deadline, event)` returns the event's output, or `TimedOut` when the deadline passes first. A `Deadline` is 1 of the named constants in `clock.rs`, each with its reason, such as `Deadline::CANCEL_ABORT` of 2 s and, from step 11, `Deadline::SETTLE_READ` of 120 s. A deadline counts only time awake ([R2.33][R2.33]). When its timer fires, `within` checks for a sleep inside the wait, and if it finds one, the wait starts again at its full length. It finds one if more than the deadline plus 1 s of wall time passed since the wait began, or if the OS's last wake, in the table below, came after the wait began and not after `Clock::now()`. A last wake after now means someone set the clock back since. So no deadline expires because of a sleep, whatever `Instant` does in a sleep, and the awake time before a sleep counts again after it ([ADR 0004][adr4]).

**Where ban B2 draws the line.** `clippy.toml` bans `std::thread::sleep`, `tokio::time::sleep` and `tokio::time::sleep_until` with the message "ban B2: a fixed wait hides a race. Wait on the event or the condition. A deliberate human pace calls the pacing function only". The rule:

1. A wait for work waits on its event: a `Notify`, a channel, a task's end, or the OS's own notice.
2. A timer fires only at a due time the app records first: a schedule's `next_due_at` in the store, the boot history's 60 s mark ([section 5.5][s5.5]), or the network wait's `next_probe_at`. `Clock::until` is that timer, and it takes only a `DueAt`, so `Clock::until(Clock::now() + 500)` doesn't compile. It calls `tokio::time::sleep_until` under 1 `#[expect(clippy::disallowed_methods, reason = ...)]`, and on macOS `dispatch2::DispatchQueue::after` under a second.
3. A wait on an event is bounded only by `Clock::within`, on the same timer under the same `#[expect]`, and its `TimedOut` fails loud, as cancel's 2 s abort does.
4. `clippy.toml` also bans under B2 every call that waits a fixed time: `tokio::time::timeout`, `timeout_at`, `interval` and `interval_at`, `std::future::pending`, `futures::future::pending` and `futures_util::future::pending`, `std::thread::park_timeout`, `std::sync::mpsc::Receiver::recv_timeout`, `std::sync::Condvar::wait_timeout`, `wait_timeout_while` and `wait_timeout_ms`, and `dispatch2::DispatchQueue::after`. A lint case for each proves the ban fires, and a `compile_fail` doctest proves that no crate but `crates/store` can build a `DueAt` ([lint run][ev-b2]).

**Sleep and the clock.** Every due time is a wall time in the store. The dispatch loop and the scheduler compare each with `Clock::now()` every time they wake, for any reason, so a timer that fires late or never only delays the look. When the computer wakes with nothing else to do, each OS fires the clock's 1 wake signal from its own source, which [ADR 0004][adr4] decides:

| OS | The wake signal | The OS's last wake, for `Clock::within` |
|---|---|---|
| macOS | A GCD wall-clock timer through `dispatch2`'s `DispatchQueue::after`, which each `Clock::until` arms beside tokio's timer | `kern.waketime`, read with `sysctl -n kern.waketime` when a deadline's timer fires |
| Linux | logind's `PrepareForSleep(false)` over the `dbus` crate | The wall time at which the listener last saw `PrepareForSleep(false)` |
| Windows | `Win32_PowerManagementEvent` 7 or 18, read through `wmi` | A record from the source `Microsoft-Windows-Kernel-Power` in the System log newer than the wait's start, read with `wevtutil` when a deadline's timer fires |

On every OS, the window gaining focus also fires the wake signal, and every submit wakes the scheduler and the dispatch loop. The Linux and Windows listeners each own 1 OS thread and block on their next event with no time-out. The reads of `sysctl` and `wevtutil` run under `spawn_blocking`.

**The clock seam.** A test build with `FINDSYOUJOBS_CLOCK=<ms since the epoch>` starts its clock there and reads lines from standard input. `move <ms>` moves the wall time by a signed number of ms, as a clock set by hand, and the awake time stands still. `run <ms>` moves the wall time and the awake time forward together, as time that passes with the app running. `sleep <ms>` moves the wall time forward, records the new wall time as the OS's last wake, and fires the wake signal, and the awake time stands still. The release build ignores all 3 ([J1.13][t-j1]).

**The scheduler** is 1 tokio task:

1. It reads the earliest `next_due_at` of the enabled schedules and waits on `Clock::until` for it, on a schedule change, or on the clock's wake signal, whichever comes first.
2. Each time it wakes, for any reason, it first gives each schedule whose `next_due_at` sits more than 1 interval after `Clock::now()` the value `now + interval`, in 1 transaction ([R2.45][R2.45]). It then calls the planner of each schedule whose `next_due_at` is at or before `Clock::now()`. A planner is a function in that kind's code that returns the operations to submit. The scheduler then sets `next_due_at = now + interval` and `last_operation_id`. A schedule due 3 times while the computer slept runs once ([R2.32][R2.32], [P23][verify-p23]). A planner that panics leaves nothing queued, and the scheduler moves that schedule's `next_due_at` on by its interval and logs the panic, so 1 bad planner can't loop.
3. A planner never submits an operation whose kind and subject already have a `queued` or `running` row ([R2.17][R2.17]). From step 11, a planner's submit that returns `act_key_taken` drops only that operation. SQLite undoes only the refused insert, so the job commits the planner's other operations and its `next_due_at` ([R2.43][R2.43]).

Step 2's only schedule is `maintenance` (daily, on). It deletes operations and step logs past their windows ([R2.12][R2.12]) and backups past 30 days ([R2.6][R2.6]), each by the app's running time ([R2.44][R2.44]). It first gives each file in `logs/` and `backups/` that has no row in `kept_files` a row with the running time of this pass, so a file's window starts when maintenance first sees it. `kept_files.path` is relative to the data folder, so "Move it" keeps each file's age. Maintenance deletes a file, then its row, and it deletes a row whose file is gone. Export and import carry `app_clock` with the rows, so an imported row keeps its age. It never deletes a row in `unconfirmed`, a row that holds an unsettled step, a `succeeded` row that holds an act key, or the newest backup. Later steps add theirs, each seeded in its own migration with a stated default.

### 5.5 The degraded boot

`<data>/boot_history.json` holds the last 5 runs: `{ started_at, version, outcome }`, where `outcome` is `unknown` (written at start), `ran` (written after 60 s alive), or `clean` (written at a normal exit). It's a file, not a table, because the database may be the thing that crashes. `crates/store`'s `boot_history` module reads and writes the file, and each write goes to a temporary name and renames, so a kill leaves the last whole file. The 60 s mark is `started_at` plus 60 s, a `DueAt` that module builds, and `Clock::until` waits for it. When the last 3 outcomes are all `unknown`, the app starts with the scheduler off and shows the banner of [section 5.9][s5.9] with Resume (`scheduler.resume`).

### 5.6 Secrets

`crates/core/src/secrets.rs`, on `keyring-core` 1 with the native store of each OS ([ADR 0003][adr3]). The service is the app's identifier, `com.findsyoujobs.app`, with `.dev` added in a debug build ([R2.4][R2.4]). A test build with the data folder seam adds that folder's name, so 2 J tests never share an entry. The account is the secret's name, such as `llm/anthropic`.

- `secrets::set(name, Secret)`, `secrets::get(name) -> Secret` and `secrets::delete(name)` are internal functions, never actions. The action of the feature that owns a secret calls them and stores the masked hint (`sk-…4f2a`) in its own row, such as step 3's `llm.providers.connect`. So neither a screen nor Casey can read a secret back or overwrite one by name.
- `Secret` wraps the value. It has no `Debug`, `Display`, `Serialize` or `Clone` that shows the value, and it hands the value only to the call that sends it ([P12][verify-p12]).
- Every keychain call blocks. On Linux it is a D-Bus round trip, and on macOS the keychain may show a prompt and wait for the candidate. So the blocking functions are private to `secrets.rs`, and its only public functions are `async fn`s that run them under `tokio::task::spawn_blocking`.
- If the keychain fails, the call returns `keychain_unavailable` with its cause. The screen that saved the secret shows the error state of [`ui.md` section 5][ui-5]: what failed, then the fix for that cause. The app writes the secret nowhere else ([R2.19][R2.19]).

| Cause | The fix the screen shows |
|---|---|
| `no_session_bus` | "Start Finds you jobs from your desktop session, then save again." |
| `no_secret_service` | "Install GNOME Keyring or KWallet, then sign in again." |
| `keyring_locked` | "Your keyring is locked. Open it with your login password in Passwords and Keys, then save again." |
| The OS's own message, on macOS and Windows | The message as the OS wrote it, then "Save again." |

### 5.7 The flight recorder

`tracing` with a JSON-lines writer to `<data>/logs/YYYY-MM-DD.jsonl`, rolled daily. The runner opens a span per operation carrying `operation_id` and `kind`. `operations.timeline(id)` reads the day files between the row's `created_at` and `finished_at` and returns that operation's lines. Fields that may hold user text (prompts, resumes, messages) pass through 1 redaction function that drops them ([R2.21][R2.21]).

### 5.8 Actions and events

| Action | Cost, reversibility | What it does |
|---|---|---|
| `operations.list` | Free, Read | Active operations, then finished ones newest first, paged. A running one carries its progress from the runner's memory |
| `operations.get` | Free, Read | 1 operation, with `retried_as` computed from `retry_of` |
| `operations.cancel` | Free, ReversibleWrite | [R2.9][R2.9] |
| `operations.retry` | Free, ReversibleWrite | [R2.11][R2.11]. Cost class of the retried kind is checked by the dispatcher |
| `operations.timeline` | Free, Read | [Section 5.7][s5.7] |
| `scheduler.status` | Free, Read | Whether the scheduler runs, and why not |
| `scheduler.resume` | Free, ReversibleWrite | Turns the scheduler on after a degraded boot |
| `settings.get` | Free, Read | The `settings` row, and whether the app starts at login, read from the OS |
| `settings.update` | Free, ReversibleWrite | The `settings` row, and the OS's login item |
| `data.open_folder` | Free, Read | Opens the data folder in the OS file manager |
| `data.export` | Free, ReversibleWrite | [R2.24][R2.24]. Runs as an operation with progress |
| `data.import` | Free, ReversibleWrite | [R2.25][R2.25]. Runs as an operation with progress |
| `data.move` | Free, ReversibleWrite | [R2.38][R2.38]. Runs as an operation with progress |
| `awake.status` | Free, Read | What keeps the computer awake ([R2.31][R2.31]) |
| `awake.stop` | Free, ReversibleWrite | Ends the block until the next operation starts |

Step 13 adds `chats.list` and `chats.read` ([spec 13 section 5.3][s13-5.3]), and the first run that asks adds `chats.answer` ([section 5.10][s5.10]). Step 9 adds `risk.list` ([R2.27][R2.27]) and `limits.list`, each site's caps, their source and the current pause ([R2.29][R2.29]). Step 11 adds `operations.check` (Free, ReversibleWrite), which queues the settle read of an `unconfirmed` row and never its act, and `operations.confirm` (Free, ReversibleWrite), which ends a row that holds an unsettled step `succeeded` on the candidate's word ([R2.41][R2.41]).

**Where the outcome of an act lives.** The run of a form or of an ask ends with its operation. What became of the act is on a row of its own, which outlives the operation and which a receipt can still change:

| The act | Its row | Who settles it |
|---|---|---|
| A form | `apply_runs`: `status`, `evidence_from`, `evidence`, `code`, `ended_at` | The run reads the page. Later a receipt mail or the candidate's word with `apply.settle` settles it ([step 11][s11-settle]) |
| An invite or a message | `referral_asks`: `state`, `why`, `reads`, `settled_at` | The run reads the site again, at most 3 times ([step 12][s12-settle]) |

`sends.list` (Free, Read) reads both in 1 list ([section 5.13][s5.13]). An earlier version of this section said "The outcome of an act lives only on its `operations` row". Steps 11 and 12 were built the other way, and real submits run on that code.

Event: `operation.changed { id, kind, state, progress, progress_note, error_code }`. Step 13 adds `chat.changed { id }`, and the window reads the chat and the unread count again.

### 5.9 The UI

The canvas draws these screens, and [`ui.md`][ui] holds its words. Where the canvas draws nothing, each rule below is a Decision taken by the agent, from the plan's [rulings][plan-rulings].

- **The run inbox** ([`ui.md` section 4.1][ui-4.1]). At the bottom of the sidebar, in 2 groups: Working (queued, running and waiting runs) and Done (runs that ended in the last day). From step 11 a third group, "Not confirmed", sits between them and holds every run that holds an unsettled step, for as long as it holds it, whatever its age ([`ui.md` section 6][ui-6]). Each row has its kind's icon, its title, a line with who asked and its progress, and a badge pill when it waits. A row opens that run in Activity. The empty inbox reads "Nothing is running.", and step 5 adds "The first scan starts at 9:00." At 1024 px the inbox is the button "Runs: 3 working" with an 8 px dot, and from step 11 "Runs: 3 working, 1 not confirmed".
- **Activity, Runs** ([`ui.md` section 4.10][ui-activity]). The tab "Runs" with the filters "Kind: All" and "How it ended: All", the note "2,306 runs · kept for 90 days", and the columns "What ran", "Who started it", "Started", "Took" and "How it ended". Step 3 adds "Cost". "How it ended" reads "Working" for queued and running, "Casey asked" for waiting, "Done" for succeeded, "Stopped" for cancelled, "Interrupted" and "Failed", in the canvas's tones. From step 11, a row that holds an unsettled step reads "Not confirmed" in warn ([`ui.md` section 6][ui-6]). Paging reads "1 to 10 of 2,306" with "Older" and "Newer".
- **The run pane.** The facts "Started by", "Queued", "Started", "Finished" and "Waited, then ran", the step log with "8 of 21 steps", and the foot "Step logs are kept for 30 days, the run itself for 90. Change both in Settings, Privacy and data." Its buttons are "Stop" while the run works and "Try again now" once it failed, stopped or was interrupted. A `FromSurface` kind shows its own screen's buttons. A finished export adds "Reveal in Finder", in the words of the running system ([R1.20][R1.20]). From step 11, a run past its point of no return shows the words of the table at the end of this section.
- **Settings, Privacy and data** ([`ui.md` section 4.11][ui-settings]). "Your data folder" with its path, its size and its count of runs, "Reveal in Finder" and "Move it" ([R2.38][R2.38]). "What leaves this Mac", as drawn. "How long things are kept" with "Step logs" and "Runs" ([R2.12][R2.12]), and under them the line "Counted in time the app was running, so a wrong clock never deletes anything early." ([R2.44][R2.44], [`ui.md` section 6][ui-6]). "Take it or erase it" with "Export everything". "Screenshots of a run" and "Jobs you trashed" come with the steps that first keep them, and "Delete everything" with step 11's first autonomy rule.
- **Settings, General.** "Start when I log in" ([R2.32][R2.32]) and "Keep running when the window closes" ([R2.39][R2.39]), as drawn. Under them, the row "Keep the computer awake while work runs" with "Always", "Only on power" and "Never" ([R2.31][R2.31]).
- **The awake line.** Under the inbox's Working label, while the block holds: "Keeping your Mac awake while 2 run", with "Let it sleep" (`awake.stop`).
- **The degraded-boot banner**, the sidebar's banner of [`ui.md` section 4.1][ui-4.1]: "**Background work is paused.** The app closed unexpectedly 3 times in a row, so this session started without it.", with "Resume" (primary) and "Show details", which opens Activity.
- **The newer-database card** ([R2.5][R2.5]), the error state of [`ui.md` section 5][ui-5], alone in the window: "This data was saved by a newer version of Finds you jobs (database version N). This copy knows version M." with "Check for updates" from step 1.
- **The unreadable-database card** ([R2.5][R2.5]), the same layout: "Finds you jobs can't read its data." and "The file at <path> is not a database this app can open, and nothing was changed. Put back a copy from the backups folder, or move the file away to start fresh, then press Try again.", with "Try again", "Reveal in Finder" in the words of the running system, and the code `database_unreadable · <what failed>`.
- **The failed-backup card** ([R2.6][R2.6]), the same layout: "There is no room to back up your data before this update." and "Free 523 MB on the disk that holds your data folder, then press Try again.", where 523 MB is the size `backup_failed` names, with "Try again" and the code `backup_failed · <the error SQLite gave>`.
- **The failed start** ([R2.40][R2.40]), the same layout, when `recover` panics at start: "Finds you jobs couldn't start its work." and "Quit and open the app again.", with "Quit" and the code `store_panicked`.
- **The missing-folder card** ([R2.38][R2.38]), the same layout: "The data folder is gone" and "The disk Jobs SSD is not plugged in. Plug it back in and press Try again.", with "Try again", "Change the data folder" and the code `data_folder_missing · <path>`.

**A run past its point of no return**, from step 11 ([R2.41][R2.41]). The canvas draws the tones, the note boxes and the buttons. The lines that say what the app does next are a Decision taken by the agent, implied by the canvas ([`ui.md` section 6][ui-6]).

| The row | "How it ended" | The note box | The line under it | Buttons |
|---|---|---|---|---|
| Queued or running, with its step | "Not confirmed", warn | "Nothing has proved this yet", warn | "The app is checking whether it went in. It never sends this twice." | "I know it went in" |
| `unconfirmed` | "Not confirmed", warn | "Nothing has proved this yet", warn | "The app reads the page again when it starts, when the network comes back, and when a mail about it arrives. It never sends this twice." | "Read the page again" and "I know it went in" |
| `succeeded` by a read | "Done" | "Sent and confirmed", `good` | What proved it, such as "The confirmation page proved it." | The kind's own, such as "Open the application" and "See what went out" |
| `succeeded` on the candidate's word | "Done" | "You said it went in", `good` | "No read proved it. The app counts it as sent." | The kind's own, as above |
| `failed` by a read | "Failed" | "Not sent", `mute` | "A read proved this did not go out. You can send it again." | "Try again now", or the buttons of the kind's own screen |

An `unconfirmed` run's pane lists "What the app has read since" with its count of reads, as drawn.

**A run in the inbox's "Not confirmed" group**, from step 11. Its row has its kind's icon and title, and the line "It may have gone in. Open it to check or confirm." in warn. The row opens the run pane above. This group is the build coordinator's ruling on the third review ([`ui.md` section 6][ui-6]).

**A request refused by its act key** ([R2.43][R2.43]), from step 11. The button that asked, or Casey's reply, shows the words for the state of the row that holds the key, with "Open the run", which opens that row in Activity:

| The row that holds the key | The words |
|---|---|
| Queued, running or waiting, with no step | "This is already in progress." |
| Queued or running with its step, or `unconfirmed` | "This may have gone in already, and the app never sends it twice." |
| `succeeded` | "This already went in." |

### 5.10 Casey's questions, built with step 3

- `OpCtx::ask(thread, question)` commits the row's `waiting` state and the Casey message in 1 transaction, then ends the task, so the run holds no lane slot ([R2.35][R2.35]).
- Step 13 creates `chats` and `chat_messages` as [spec 13 section 5.2][s13-5.2] writes them. `chat_messages` holds `operation_id`, so a question names its run. The candidate's messages have `role` `user`. The steps that first ask about a company or an application add `company_id` and `application_id`.
- Unread is computed: a chat is unread when its newest `casey` message is newer than `read_at` ([R2.36][R2.36]).
- `chats.list` (Free, Read) lists the threads with their unread state. `chats.read` (Free, ReversibleWrite) sets `read_at`. `chats.answer` (Free, ReversibleWrite) stores the answer and turns the run `queued` in 1 transaction, then signals the dispatch loop ([R2.37][R2.37]).

### 5.11 The data folder

- The folder is `findsyoujobs` in the OS's app data folder ([R2.34][R2.34]), or `findsyoujobs/dev` in a debug build ([R2.4][R2.4]).
- `data.move` refuses with `runs_working` while any other operation is queued or running, and the runner starts no other operation until it ends ([R2.38][R2.38]). It then moves the folder in 6 steps:
  1. If `<picked>/findsyoujobs` exists with no `.moving` file in it, the move refuses with `data_folder_exists` and writes nothing. If it holds `.moving`, a move that a kill stopped left it, and the move deletes it.
  2. It makes `<picked>/findsyoujobs` and writes `.moving` in it, naming the old folder.
  3. It copies the database with `VACUUM INTO` and every other file as it is, `backups/` included, and compares each file's size and hash.
  4. It writes `location.json` naming the new place into the OS's app data folder, under a temporary name and a rename.
  5. It opens the store there.
  6. It deletes the old folder, then `.moving`.
- A kill before step 4 leaves the app on the old folder, and the next move deletes the marked copy. A kill after step 4 leaves `.moving` in the new folder, and the next start deletes the old folder it names, then `.moving`.
- At start, a `location.json` whose place is missing shows the missing-folder card and writes nothing. "Change the data folder" picks a folder that holds the app's data and rewrites `location.json`.

### 5.12 Sleep and the app's life

- **The idle-sleep block.** On macOS and Windows, `keepawake` 0.6.1, which adds 5 and 4 crates. On Linux, logind's `Inhibit` call over the `dbus` crate that Tauri already links, because `keepawake` calls logind through zbus and adds 37 crates there ([prototype evidence][ev]). The block holds while any run works or is queued to run now, under the `keep_awake` setting ([R2.31][R2.31]).
- **The wake signal.** Each OS's source is the one [ADR 0004][adr4] decides: a GCD wall-clock timer on macOS, logind's `PrepareForSleep(false)` over the `dbus` crate on Linux, and `Win32_PowerManagementEvent` 7 and 18 through `wmi` on Windows. None needs `unsafe` in our crates. Each wake signals `Clock::until`, the scheduler and the dispatch loop ([section 5.4][s5.4]). The window gaining focus fires the same signal on every OS. Work due during a sleep starts within 60 s of the wake, and ADR 0004 names the pull request and the runner that prove it on each OS.
- **Start at login.** `tauri-plugin-autostart` registers the login item, and the app starts with its window hidden ([R2.32][R2.32]).
- **Closing the window.** With `keep_running_when_closed` on, closing the window hides it and the core runs on. Reopening the app shows the window again. With it off, closing the window quits ([R2.39][R2.39]).
- **Quitting** ([R2.42][R2.42]). tao 0.38.0 turns macOS's `applicationWillTerminate` and Windows' `WM_ENDSESSION` into `Event::LoopDestroyed`, and tauri-runtime-wry 2.14.0 turns that into `RunEvent::Exit`, which also follows Quit and the last window's close ([tao's exit paths][ev-tao]). The app calls `Store::close` inside that callback and returns only when both store threads have ended. On Windows the callback must block, because tao calls `std::process::exit(0)` as soon as it returns. tao's source names no SIGTERM, SIGINT or SIGHUP, so on macOS and Linux a task waits on `tokio::signal::unix` for them and asks Tauri to exit the same way. An update's restart and `data.move` call `Store::close` before they go on.

### 5.13 Activity: the plan for Runs and Sends

Status on 2027-01-02: branch 1, `activity-sends`, and branch 2, `activity-runs`, are built: the screen Activity with the tabs Runs and Sends. The branches after them are a plan. Together they build the tabs Runs and Sends of [`ui.md` section 4.10][ui-activity]. The tab Risk stays with T2.9, and the run inbox stays with T2.7. Each choice below with no source is a Decision taken by the agent.

**The goal.** The candidate opens 1 screen and reads what went out under their name, what proved it, what ran and what it cost. The screen asks nothing and sends no notification, and its nav item has no count. What needs the candidate stays where it is today: on the card and under "Applications" in the sidebar.

**What exists, and what is missing.**

| What the screen shows | What holds it today | What is missing |
|---|---|---|
| Each submit: when, how it settled, what proved it | `apply_runs`: `submitted_at`, `status`, `evidence_from`, `evidence`, `code`, `clicks` | Nothing since branch 1. `sends.list` reads them over all applications |
| Each invite and message | `referral_asks`: `kind`, `text`, `state`, `why`, `reads`, `sent_at`, `settled_at` | Nothing since branch 1. The same read |
| Each run: kind, who asked, times, end | `operations` | Nothing since branch 2. `runs.list` adds its job, company, person or chat |
| The cost of a run | `llm_calls`, by `operation_id` | Nothing since branch 2. `runs.list` adds them up for each line |
| "Kept for 90 days" | The setting `operations_retention_days`, 90 by default | The kind `maintenance`. Nothing deletes a run today, so the note would be false |
| The step log | Nothing. The progress of a run is an event that nobody stores | The log of [section 5.7][s5.7] and `operations.timeline` |
| "Read the page again" | Nothing. After its run, the app reads the mailbox and never the page | A read of the page after the run ended. This plan does not build it |

**1 line can stand for many runs.** A QA run counted 1,820 operations after 1 first scan, and 1,815 of them scored 1 job each ([the count][ev-activity]). With 10 lines a page, they would put an application 180 pages down. The mailbox check adds 144 a day. So Runs shows these lines:

- The scores of 1 request are 1 line for each way they ended, such as "Score jobs", "Jobs: 245", "Done" and "Score jobs", "Jobs: 1,570", "Stopped". They share a `batch_id`. Scores that the candidate asked for 1 by 1 while the request ran are a line of their own, because "Who started it" differs.
- The mailbox checks that the schedule starts are 1 line for each way they ended, with their number and the time of the newest.
- Every other run is a line of its own. Forms share a `batch_id` too, and each form is its own line.

2 indexes make it fast: 1 on `operations` over that grouping, and 1 on `apply_runs.operation_id`. On 48,840 made-up operations of 90 days, which are 5,942 lines, a page with its count and its costs took 40 ms of processor time ([the measurements][ev-runs]). Without the index, a grouping by day took over 1 s on the clock of a busy Mac ([the first measurement][ev-activity]).

**The 2 actions.** Both are Free and Read, and Casey has them at every level, so it can answer "What did you send today?".

| Action | Input | What it answers with |
|---|---|---|
| `sends.list` | `action`, `settled`, `offset`, `limit` | `total`, and for each act: what it was, the job, the company, the person, who started it, when, how it settled, and its proof |
| `runs.list` | `kinds`, `ended`, `offset`, `limit` | `total`, and for each line: the kind, the number of runs, its job, company, person or chat, who asked, when it started, how long it took, how it ended, the error code, and what its model calls used |

`operations.list` stays as it is, because Discover reads single scans from it.

**Sends, line by line.** An act is in Sends once it passed its point of no return. That is a form with `submitted_at`, or an ask with `sent_at`. A test run and a stopped ask are not in it. An application that the candidate removed stays in it.

| The store says | "Settled" | "What proved it" |
|---|---|---|
| A form `submitted`, evidence from the page | "Sent" | The words of the page |
| A form `submitted`, evidence from a mail | "Sent" | The subject of the receipt mail |
| A form `submitted`, evidence from the candidate | "Sent" | "You said it went in." |
| A form `submitting` or `unconfirmed` | "Not confirmed" | "No receipt yet." The branch `apply-checks-receipt` adds the time of the last look, in the words of the card |
| A form `already_applied` | "Not sent" | "The employer already had an application from you." |
| A form `not_submitted` or `blocked` | "Not sent" | The words of the page, or the words of its code |
| An ask `sent` | "Sent" | The site showed it, and the time of that read |
| An ask `sending` or `unconfirmed` | "Not confirmed" | The words that Referrals has for it |
| An ask `not_sent` | "Not sent" | The words that Referrals has for its reason |

"Who started it" comes from the form's operation. If `clicks` is 0, the candidate had the page, and it reads "You". Each ask reads "Autopilot", because no action sends 1 ask by hand.

**Runs, how it ended.** An application's line reads its form, never its operation. A form that stops at a question ends its operation as `failed`, and a mail can confirm a form after its operation failed.

| The store says | "How it ended" | Tone |
|---|---|---|
| Queued, running, or waiting for a limit that ends by itself | "Working" | `acc` |
| Waiting for something only the candidate can end, such as a refused key | "Needs you" | warn |
| A form that waits for an answer, or whose page wants a person | "Needs you" | warn |
| The same form, once a later run of it started, or once the candidate removed, archived or moved the application | "Stopped" | `mute` |
| A form past Submit with no proof, once its operation ended | "Not confirmed" | `mute` |
| A test run of a form | "Test run ended" | `mute` |
| `succeeded`, or a form that the employer has | "Done" | `good` |
| `cancelled`, `interrupted` | "Stopped", "Interrupted" | `mute` |
| `failed`, or a form that did not go in | "Failed" | `bad` |

- "Started" has the time of the first score of a request, and of the newest check of the mailbox. A run that has not started shows when somebody asked for it. The lines stand in the order of that time.
- "Took" stays empty until the run ends, because no timer may move it (ban B2). It also stays empty for an interrupted run. The app writes that end at its next start, so the time between would count the hours in which the app was closed.
- "Cost" reuses the words of Usage: dollars, "On your plan" or "Not known". A run with no model call has an empty cell, and so has a run whose only call is still on its way. If 1 call has no known cost and no call has a price, both screens read "Not known". Usage read "$0.00" for 1 such call beside 1 call on a plan.
- An answer of Casey reads "You", because the candidate asked. Its operation says `agent`, which gives it the lane of Casey.
- A failed line has the words of its error under its name.
- The filter "Kind" has the groups Discover, Applications, Referrals, Mailbox, Casey and AI models. Job titles from the resume are in Discover. "How it ended" has Working, Done and "Did not finish", the board's word for all the rest.

**The pane.** A press on a line opens it at the right, as the boards draw it. It has the facts, the note and at most 2 buttons. The first opens the application, the referral, the chat or Discover. The second is "Stop" while the run works, and "Try again" for an ended run that `operations.retry` takes, which today is a scan and the sorting of mail. The word that a form went in stays on the card, so the candidate answers it in 1 place.

**Hints.** The words of a button's effect go in its hint, such as "Runs the same scan again." The pill "Not confirmed" has the hint "The app never sends it twice." An error and a proof stay on the screen.

**Where this plan differs from a board or from this spec.**

| The board or the spec | This plan | Why |
|---|---|---|
| The number of runs in the tab, in the note and in the paging | In the tab and in the paging. The tab of a filtered list has none, because the paging has the number that matches | The note only repeats it ([`ux-review`][ux-review] section 1, question 2). "Kept for 90 days" comes with branch 4, when it is true |
| "Casey answered" | "Casey's answer" | The line also stands for an answer that Casey still writes, and for one that failed |
| "Casey asked" | "Needs you" | Casey posts no such question today, and the sidebar and the cards say "Needs you" |
| "Not confirmed" in warn | `mute` | The app looks for the receipt by itself. The branch `apply-checks-receipt` makes it grey on the card |
| "Read the page again" and "I know it went in" in the pane | "Open the application" | The app has no such read, and the card has the other button |
| The tabs "Runs", "Sends" and "Risk" | "Runs" and "Sends" | Risk comes with T2.9 |
| "Sends" says "61 actions · all kept" | No such note | The paging has the number. Each list keeps every act, and a note about it asks the candidate nothing |
| The time with its seconds | The day and the minute | No other screen shows seconds, and the order of the lines says which act came first |

**The branches.** They go in this order, and each one leaves `main` whole. The sizes are estimates. They count Rust, TypeScript, SQL and the 13 language files, and no tests, docs or generated types.

| # | Branch | What the candidate gets | Product lines |
|---|---|---|---|
| 1 | `activity-sends` | "Activity" in the nav, with the list of everything that went out: filters, paging, and the states empty, loading and error. A press on a line opens the application or Referrals | 690 |
| 2 | `activity-runs` | The tabs, and Runs with its filters, its paging and the cost. 1 migration with 2 indexes | 720 |
| 3 | `activity-pane` | The pane on both tabs, with "Stop" and "Try again". From here a press on a line opens the pane | 550 |
| 4 | `activity-kept` | `maintenance` deletes runs past 90 days of running time ([R2.12][R2.12], [R2.44][R2.44]), and the note says so. It keeps the operation of each form in Sends, which holds who started it | 350 |
| 5 | `activity-steps` | The step log of a run ([R2.20][R2.20]), from a small table | Not sized |

Sends comes first because it answers the question that matters most, what went out under the candidate's name. It also needs no migration. The history of a card says "Autopilot" for the app's own work from branch 1 on, the word of [R2.8][R2.8].

Branch 5 waits for its own "go". The manager decided its shape on 2027-01-01: a small table with 1 row a step, and no `tracing`. The steps of an application come from the table that the branch `live-plan-core` stores, so that no second copy of them exists.

**The tests.** Each one fails before its code exists. Each branch adds its J rows to [`docs/test.md`][test-j2].

| Branch | Test | Kind |
|---|---|---|
| 1 | Each row of the Sends table above, from a store that holds it. A form that never reached Submit, a test run and a stopped ask are absent. A removed application is present | Rust integration |
| 1 | 2 acts in the same millisecond, and 21 acts on 3 pages: no act is missing and none shows twice | Rust integration |
| 1 | A form whose operation is gone still lists | Rust integration |
| 1 | `unconfirmed` turns to "Sent" on the open screen when the receipt comes, with no press | UI, and the app with the fake mailbox |
| 1, 2 | A list that can't be read says so, and the lines already on the screen stay. Page 2 of a list that shrank shows its last page | UI |
| 2 | 1,815 scores of 1 batch and 1 form: 2 lines for the scores by how they ended, and the form on page 1. 2 forms of 1 batch are 2 lines | Rust integration |
| 2 | A form that waits for an answer reads "Needs you". A form that a mail confirmed after its operation failed reads "Done", and the filter "Done" finds it | Rust integration |
| 2 | The cost of a line equals the sum of its rows in `llm_calls`. A call with no known cost never reads $0.00 | Rust integration |
| 2 | You, Casey, a schedule and the app each name who asked (J2.14, J13.7) | Rust integration, UI |
| 3 | "Stop" ends a run of each kind. "Try again" shows only where `operations.retry` takes the run, and 2 presses queue 1 run | UI, Rust integration |
| 3 | The keyboard opens a line, moves into the pane, closes it with Esc and lands on the same line | UI |
| 4 | The row "Maintenance" of [section 6][s6], and a form of 91 days still says who started it in Sends | Rust integration |
| All | English, German and Arabic at 1280 by 800 and at 1024 by 680, light and dark: no cut word, axe clean, each state beside its board | UI, and pictures of the app |

Each branch also measures its query in the built app, on the 48,840 operations of the measurement above. The bar is 100 ms from the press to the lines. Runs took 14 to 34 ms at the median of 7 presses, and 134 ms at most ([the measurements][ev-runs]).

**What can break it.**

- **The list changes while it is open.** A new run moves every line down. The list reads itself again on `operation.changed` and `people.changed`, and the open page keeps its offset.
- **1,815 scores end within minutes, and each sends an event.** The store of the screen reads again only after the read before it ended, as Usage does.
- **The index costs a write on each change of a state.** The writes for the scoring of 1,800 jobs took 0.14 s of processor time without the index and 0.19 to 0.30 s with it ([the measurements][ev-runs]).
- **Assumed, and not measured:** a slower computer.

**The rollback.** Branches 1 to 3 add reads and change no row, so a revert is enough. An index that stays behind harms nothing. Branch 4 deletes rows, and no revert brings them back, so it ships last of the 4 and only after its keep rule is proven.

## 6. Tests

| Test | Kind | Proves |
|---|---|---|
| A fresh folder migrates to the latest version, and reopening runs nothing. A test migration that fails leaves `user_version`, the rows and the file's hash unchanged. Every named statement prepares against the latest schema, and a test that renames a column fails it | Rust integration | [R2.2][R2.2] |
| The bytes read in 14 folder states: a checkpointed database at an older and at a newer version, the `-wal` and `-shm` that a newer version killed with `abort` leaves, that `-wal` alone, that `-wal` cut inside its last frame, cut to its header and cut inside its header, a bad checksum in page 1's frame and in the last frame, a bad `-wal` magic number, an empty file, an empty file beside that `-wal`, a 50-byte file, and a file that isn't SQLite. Each version matches SQLite's own read of a copy, or the open refuses with `database_unreadable` where the case is damage. A newer version returns `database_too_new`. In every state, every file's bytes are unchanged, and no file is added | Rust integration, 3-OS CI | [R2.5][R2.5] |
| After 10,000 writes and reads, `Store::close` leaves only the main file, with no `-wal` and no `-shm`. Quit from the menu, the last window's close with "Keep running when the window closes" off, and SIGTERM on macOS and Linux each leave the same | Rust integration, `crates/app/tests/quit.rs`, 3-OS CI | [R2.42][R2.42] |
| Migrating writes `backups/<old version>.sqlite` through a `.partial` file and a rename, and the copy opens and holds the old rows. A migration that fails leaves its backup, and the next open makes a fresh backup over it and migrates. A leftover `.partial` and its `-journal` are deleted first. A 4th backup keeps the newest 3. On a disk image too small for the copy, the open returns `backup_failed` with the bytes needed, deletes both partial files, migrates nothing, and leaves the main file's hash unchanged | Rust integration, the disk image on macOS and Linux CI | [R2.6][R2.6] |
| A debug build's data folder ends in `dev` | Rust unit | [R2.4][R2.4] |
| 1,000 concurrent `store.write` and `store.read` calls from 50 tasks finish with no `database is locked` error. While a 100,000-row write holds its transaction, a read through `store.read` finishes and sees none of its rows | Rust integration | [R2.1][R2.1] |
| A test kind panics inside a store transaction: its row is absent, the run ends `failed` with `store_panicked`, and the next store call succeeds. A read job that panics answers `store_panicked`, and the next read succeeds. A caller whose reply channel closes gets `store_panicked`. A test kind panics in its own code: the run ends `failed` with `run_panicked`, and the next queued run in its lane starts. Each row of the plan's [panic table][plan-panics] has its test in its pull request | Rust integration, test kinds behind `cfg(test)` | [R2.40][R2.40] |
| Lanes: 10 queued `test.sleep` operations in a lane of cap 2 never run more than 2 at once, by a probe's count. A test kind with 2 `kind_lanes` rows runs in lane A when the candidate asks and in lane B when a schedule asks. Every registered kind has its 4 rows, every lane in `kind_lanes` has a cap in `lanes.rs`, and a submit with no row returns `no_lane` | Rust integration, test kinds behind `cfg(test)` | [R2.14][R2.14] |
| Priority: a `user` operation submitted after 5 queued `schedule` operations in the same lane starts first | Rust integration | [R2.13][R2.13] |
| Cancel: a queued operation is cancelled at once, and a running one returns within 2 s. A kind that ignores its token is aborted at 2 s and marked `cancel_forced` | Rust integration | [R2.9][R2.9] |
| Cancel an operation, or the turn that queued it, while a long write holds the store: the run that goes on stops before that write ends, and a run whose claim came first does not begin. A cancel that the store refused stops no later run, also when its caller has left | Rust integration | [R2.9][R2.9] |
| Cancel every operation of a kind while a long write holds the store: the runs of that kind stop before that write ends, a run whose claim came first does not begin, and another kind goes on. After 2 such cancels, the first one's end leaves the second in force. A kind that is asked again runs, also after a cancel that the store refused | Rust integration | [R2.9][R2.9] |
| Crash recovery: kill a child test process with `SIGKILL` while 1 operation runs and 2 are queued, then restart. 1 is `interrupted`, and 2 run | Rust integration | [R2.10][R2.10] |
| The runner's model: a kill after each moment of [section 5.3][s5.3] leaves every row in 1 final state or queued, and none runs twice at once | Model check | [P7][verify-p7] |
| Retry writes a new row with `retry_of`, and `operations.get` on the old row shows `retried_as` | Rust integration | [R2.11][R2.11] |
| Maintenance, with ages in running time moved by the seam's `run`: it deletes a 91-day-old finished operation and keeps a 91-day-old running one and an 89-day-old finished one. It deletes a 31-day-old log file, and with "For good" it deletes nothing. It deletes a 31-day-old backup, keeps a 29-day-old one, and keeps the newest backup at any age. It keeps a 91-day-old `unconfirmed` row with its step, a 91-day-old `queued` row with its step, and a 91-day-old `succeeded` row with an act key. A file that has no `kept_files` row gets one and stays | Rust integration with the test clock | [R2.12][R2.12], [R2.6][R2.6], [R2.44][R2.44] |
| A delete by age and a clock set by hand, after 100 days of history made with `run`: `move` 1 year ahead, a maintenance pass, `move` back, a pass. Then `move` 1 year ahead, 2 passes a day apart, `move` back. Then a restart inside the jump. Each case deletes only what the running time aged, which is nothing in the first case, and `Clock::running()` never moves with `move` | Rust integration with the test clock | [R2.44][R2.44] |
| `operation.changed` reaches a subscriber within 100 ms of a state change, at the p99 of 200 changes, and a progress call writes no row | Rust integration | [R2.16][R2.16] |
| The scheduler queues a due schedule once, and not again while its operation is queued. A schedule due in 1 hour runs when the test clock passes it, and not before. A submit after a due time passed runs the due schedule. A planner that panics queues nothing and moves its `next_due_at` on by its interval | Rust integration with the test clock | [R2.17][R2.17] |
| A clock set back: a daily schedule that just ran, then `move -1 day`, runs within 24 hours of the set-back. `move` 1 year ahead, a wake, then `move` back: the schedule runs within 24 hours of the set-back, and no `DueAt` the store builds sits more than its span ahead. The boot history's 60 s mark after `move -1 day` falls within 60 s | Rust integration with the test clock | [R2.45][R2.45] |
| Each path that ban B2 bans fails Clippy with B2's message in a lint case, and a `compile_fail` doctest proves that no crate but `crates/store` builds a `DueAt` | Lint case and doctest | [R2.17][R2.17] |
| Boot history with 3 `unknown` outcomes starts the scheduler off, and a run alive 60 s writes `ran` | Rust unit | [R2.18][R2.18] |
| Secrets: set, then read back through `secrets::get`, then delete, on macOS, Windows and Linux CI (Linux with `gnome-keyring` unlocked under `dbus-run-session`). On Linux with no session bus, with no Secret Service, and with a keyring never unlocked, each save returns `keychain_unavailable` with its cause, and no file in the data folder holds the value | Rust integration, 3-OS CI | [R2.19][R2.19] |
| A log line from a run holds no field marked as user text | Rust unit | [R2.21][R2.21] |
| The run inbox, Activity's Runs tab and its pane, Settings, Privacy and data, General's 3 rows, the degraded banner, the newer-database card, the unreadable-database card and the missing-folder card. Light, dark, Arabic, axe | J tests through the rig: [J2.1][t-j2], [J2.6][t-j2], [J2.7][t-j2], [J2.12][t-j2], [J2.16][t-j2], [J2.29][t-j2], [J2.30][t-j2] | [`ui.md` section 5][ui-5] |
| Export a filled store, import it into an empty one, and compare every row. The zip holds no secret (a planted password, key and session string are each absent) | Rust integration | [R2.24][R2.24], [R2.25][R2.25] |
| Import refuses a truncated zip, a zip with a missing table, a newer-version zip, and a store that already holds data, and writes nothing in each case | Rust integration | [R2.25][R2.25] |
| A crash between 2 tables of an import leaves the store empty, and the import can run again | Rust integration | [R2.25][R2.25] |
| `risk::record` refuses a row with no site or no signal. A cleared signal stays listed, and the weekly count per site is right across a week boundary | Rust integration with the test clock | [R2.26][R2.26], [R2.27][R2.27] |
| The risk view with 0 signals, a pause and a cleared signal. Light, dark, Arabic, axe | J test through the rig: [J2.18][t-j2] | [R2.27][R2.27] |
| A throttle on 1 site pauses only that site's kind, and another site's work runs. The pause ends at the site's time after 1 clean read, and a repeat doubles the wait. A checkpoint ends when the session check reads the session as working and the candidate clicks Continue | Rust integration with the test clock | [R2.28][R2.28] |
| The worked example of [design section 7.9][s7.9]: a signal at 90 sets the cap to 72. The rate resumes at 36 and reaches 72 on day 14. After 4 clean months the cap is 100, never above it | Rust unit with the test clock | [R2.29][R2.29] |
| 2 workspace folders send against 1 LinkedIn account ID and share 1 ledger. Deleting a workspace folder leaves the ledger | Rust integration | [R2.30][R2.30] |
| A queued operation takes the idle-sleep block, and its end releases it. A scheduled one takes none, and the setting "never" takes none. On macOS `pmset -g assertions` lists the block while it runs, and on Linux `systemd-inhibit --list` does | Rust integration, macOS and Linux CI | [R2.31][R2.31] |
| The test clock sleeps through 3 schedule periods: each schedule runs once. A seam sleep in the middle of a 10-minute deadline starts its wait again, and the deadline doesn't time out. With no sleep, it times out at 10 minutes. A seam wake recorded after the wait began starts the wait again, even when less wall time than the deadline passed | Rust integration with the test clock | [R2.32][R2.32], [R2.33][R2.33] |
| The network wait: a test kind marked `network` against a fake host that refuses connections. After a seam sleep, the run stays queued, the `network_wait` row names the host, and probes run at the wake and at 15 s, 30 s and 60 s with `run`. When the fake accepts, the next probe fires `network.back`, deletes the row, and the run starts. A test kind with no `network` flag runs at once after the wake. A run that reports its host unreachable opens the same wait | Rust integration with the test clock | [R2.33][R2.33] |
| On Linux CI, a private system bus on which the test owns `org.freedesktop.login1` sends `PrepareForSleep(false)`. A `Clock::until` whose due time passed returns within 1 s, and the listener records the OS's last wake. On every CI leg, focusing the window fires the wake signal, and a `Clock::until` whose due time passed returns within 1 s | Rust integration, 3-OS CI | [R2.32][R2.32], [R2.33][R2.33] |
| On Linux CI the app's folder has mode `0700`, and the ledger and the workspace folder are separate paths | Rust integration, Linux CI | [R2.34][R2.34] |
| A run asks. Its row is `waiting` and holds no lane slot, and a restart leaves it `waiting`. The thread is unread until `chats.read`, and the answer turns the run `queued` in the same transaction | Rust integration, from step 3 | [R2.35][R2.35], [R2.36][R2.36], [R2.37][R2.37] |
| `data.move` with a run working refuses with `runs_working`. A picked folder that already holds `findsyoujobs` refuses with `data_folder_exists`. A kill during the copy leaves the app on the old folder, and the next move deletes the marked copy and succeeds. A kill after `location.json` leaves the app on the new folder, and the next start deletes the old one. A moved folder opens with every row and its backups | Rust integration | [R2.38][R2.38] |
| A test kind with an irreversible act against a fake site that counts each act. Killed after its unsettled commit, the row turns `queued` with its step at the next start, runs only the kind's settle read, and the counter stays at 1. Killed again during the read, the next start queues the same read. A read that fails, panics, passes `Deadline::SETTLE_READ` or is cancelled turns the row `unconfirmed` with its step. A matching mail during the read queues 1 more read at its end. While the row holds its act key, "Try again now", a planner and a submit of the same act key each return `act_key_taken`, and the counter stays at 1. A read that proves "not sent" ends the row `failed`, and only then does a retry act once more, as a new row whose `retry_of` names it. "I know it went in" ends the row `succeeded`, and a read that ends after it writes nothing | Rust integration, from step 11 | [R2.41][R2.41] |
| The settle model: every state that 1 job with 2 requesters can reach under each event of the settle table, with maintenance, a kept mail, kills and panics, and no rule outside the tables. At most 1 act lands, the acts never outnumber 1 plus the reads that proved "not sent", no final row holds a step, and after a start every row with a step is queued. With the act key's index taken out, the model finds 2 acts | Model check, from step 11 | [R2.41][R2.41], [R2.43][R2.43], [P9][verify-p9] |
| The act key, on the real store: "Apply now" and autopilot submit 1 job, and the second gets `act_key_taken` with the first row's id and state. A second row after the first `succeeded`, after "I know it went in", while the first waits for the candidate and while it is `unconfirmed` each get `act_key_taken`. After a row ends `failed` by a read that proved "not sent", a new row is written. 2 tasks submit the same key at once 200 times, and each time 1 row is written. Casey's tool call gets the same code. A planner that submits 3 act keys, 1 of them held, queues the other 2 and moves its `next_due_at`. The fake site counts 1 act in each case | Rust integration, from step 11 | [R2.43][R2.43] |
| Live: on the maintainer's Mac, quit the app mid-operation from the Dock's Force Quit 3 times. The 4th launch shows the banner, and Resume works | live | [R2.18][R2.18] |
| Live: on the maintainer's Mac, a test build runs a schedule due every minute and a 10-minute deadline beside the wake probe, until the Mac sleeps by a lid close or an idle sleep with T3 Code closed. A report joins both logs with the Wake lines of `pmset -g log`. Each schedule that fell due in a sleep runs once, within 60 s of the wake, the deadline doesn't expire, and `kern.waketime` matches the Wake line. It needs no `sudo` | live | [R2.32][R2.32], [R2.33][R2.33] |
| Live: on the Windows laptop, `powercfg /a` lists its sleep states. In each state it lists, schedule a wake with `schtasks` and "Wake the computer to run this task", then sleep it with a schedule due and a 10-minute deadline running. On wake the schedule runs once, within 60 s of the wake, the deadline doesn't expire, and `wevtutil` shows a Kernel-Power record at the wake, with a recording | live | [R2.32][R2.32], [R2.33][R2.33] |

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T2.1 | `crates/store`: the writer and reader threads, `write` and `read`, the open order with the version read from the files' bytes, `database_unreadable`, `Store::close` on every quit path, migrations, backups under a temporary name, the statement test, `store_panicked`, the debug data folder, the newer-database refusal, migration 0001, and `settings.get`, `settings.update` | Step 1 | The store tests in [section 6][s6] pass, each seen failing first |
| T2.2 | The runner in `crates/core`: submit, lanes with `kind_lanes`, priority, cancel with the 2 s abort, recover, retry, `run_panicked`, events, the running time at each end, and migration 0003 | T2.1, T2.12 | The runner tests in [section 6][s6] pass, and the P7 and P8 models hold |
| T2.3 | The scheduler with its clamp after a clock set back, and the `maintenance` kind with its planner, which deletes by running time, keeps what the keep rule names, and also deletes old backups. Migration 0004 | T2.2 | The scheduler, maintenance and clock tests pass, and the P23 proof holds |
| T2.4 | The degraded boot: boot history, the latch, `scheduler.status`, `scheduler.resume`, the banner | T2.3 | The boot-history test passes, and the live force-quit test is recorded |
| T2.5 | Secrets on `keyring-core`, the `Secret` type, `keychain_unavailable` with its causes, and the 3-OS CI test with a Linux leg that has no session bus | T2.1 | The secrets test passes on all 3 CI legs |
| T2.6 | The flight recorder, redaction, `operations.timeline` | T2.2 | The log tests pass |
| T2.7 | The run inbox, Activity's Runs tab and its pane, Settings, Privacy and data, the newer-database, unreadable-database, failed-backup and failed-start cards, all strings in 13 languages | T2.2 to T2.6 | J screenshots of every state, looked at, axe clean |
| T2.8 | Export and the import action. Import's entry comes with step 4 | T2.2 | The export and import tests pass |
| T2.9 | The `risk_signals` table, `risk::record`, `risk.list`, Activity's Risk tab, with step 9 | Step 9's first site read | The risk tests pass, and the screenshots are looked at and axe clean |
| T2.10 | Pauses, learned caps and the limit ledgers ([R2.28][R2.28] to [R2.30][R2.30]), with step 9 | T2.9 | Their tests pass |
| T2.11 | The idle-sleep block and its line, the wake source of each OS from [ADR 0004][adr4], catch-up on wake, "Start when I log in", "Keep running when the window closes", and migrations 0005 and 0006 | T2.3, T2.7 | Their tests pass, and the live sleeps on the Mac and the Windows laptop are recorded, each with its work started within 60 s of its wake |
| T2.12 | The clock: `Clock::now`, `Clock::running`, `Clock::until` with `DueAt` and its span, `Clock::within` with `Deadline` and its restart after a sleep, the clock seam with `move`, `run` and `sleep`, and ban B2's added paths with their lint cases | Step 1's rig, T2.1 | The clock tests and the lint case pass, and J1.13 covers the seam |
| T2.13 | Casey's questions: `waiting`, the 2 chat tables, the `chats` actions, Casey's unread count, with step 3 | Step 3's first question | The question tests pass, and J2.28 passes |
| T2.14 | Moving the data folder and the missing-folder card | T2.7 | The move tests pass, and J2.25 and J2.29 pass |
| T2.15 | The network wait after a wake: the `network` flag on a kind, the probe, `network_wait` and migration 0007, and `network.back` | T2.11 | The network wait test passes |
| T2.16 | Activity's tabs Runs and Sends, in the branches of [section 5.13][s5.13] | T2.2, and the branch `apply-checks-receipt` in `main` | The tests of [section 5.13][s5.13] pass, and each state has a picture of the app beside its board |

## 8. Exit check

1. Every test in [section 6][s6] that step 2 builds passes on CI, the secrets test on all 3 OSes.
2. The J rows that run from step 2 pass, as the plan's [J row table][plan-j] lists them.
3. The live force-quit test is recorded in T2.4's closing comment, and the 2 live sleep tests in T2.11's.
4. The budgets still hold (step 1's CI job).
5. A fresh agent passed each of the step's pull requests in the Shipping step of the [build flow][buildflow].
6. [`talk.md`][talk] names step 3, task T3.1, as next.

<!-- link targets -->
[01skeleton]: 01-skeleton.md
[R1.16]: 01-skeleton.md#r1-16
[R1.20]: 01-skeleton.md#r1-20
[R1.7]: 01-skeleton.md#r1-7
[R11.26]: 11-applier.md#r11-26
[s13-5.2]: 13-chat-agent.md#52-the-tables
[s13-5.3]: 13-chat-agent.md#53-actions
[s11-settle]: 11-applier.md#54-actions
[s12-settle]: 12-linkedin-plugin.md#54-operations-and-the-plan
[s01-types]: 01-skeleton.md#53-the-type-contract
[R2.1]: 02-store-and-runner.md#r2-1
[R2.10]: 02-store-and-runner.md#r2-10
[R2.11]: 02-store-and-runner.md#r2-11
[R2.12]: 02-store-and-runner.md#r2-12
[R2.13]: 02-store-and-runner.md#r2-13
[R2.14]: 02-store-and-runner.md#r2-14
[R2.16]: 02-store-and-runner.md#r2-16
[R2.17]: 02-store-and-runner.md#r2-17
[R2.18]: 02-store-and-runner.md#r2-18
[R2.19]: 02-store-and-runner.md#r2-19
[R2.2]: 02-store-and-runner.md#r2-2
[R2.20]: 02-store-and-runner.md#r2-20
[R2.8]: 02-store-and-runner.md#r2-8
[R2.21]: 02-store-and-runner.md#r2-21
[R2.22]: 02-store-and-runner.md#r2-22
[R2.24]: 02-store-and-runner.md#r2-24
[R2.25]: 02-store-and-runner.md#r2-25
[R2.26]: 02-store-and-runner.md#r2-26
[R2.27]: 02-store-and-runner.md#r2-27
[R2.28]: 02-store-and-runner.md#r2-28
[R2.29]: 02-store-and-runner.md#r2-29
[R2.30]: 02-store-and-runner.md#r2-30
[R2.31]: 02-store-and-runner.md#r2-31
[R2.32]: 02-store-and-runner.md#r2-32
[R2.33]: 02-store-and-runner.md#r2-33
[R2.34]: 02-store-and-runner.md#r2-34
[R2.35]: 02-store-and-runner.md#r2-35
[R2.36]: 02-store-and-runner.md#r2-36
[R2.37]: 02-store-and-runner.md#r2-37
[R2.38]: 02-store-and-runner.md#r2-38
[R2.39]: 02-store-and-runner.md#r2-39
[R2.40]: 02-store-and-runner.md#r2-40
[R2.41]: 02-store-and-runner.md#r2-41
[R2.42]: 02-store-and-runner.md#r2-42
[R2.43]: 02-store-and-runner.md#r2-43
[R2.44]: 02-store-and-runner.md#r2-44
[R2.45]: 02-store-and-runner.md#r2-45
[ev-settle3]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/settle-model3.txt
[ev-akidx]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/act-key-index.txt
[ev-rc]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/retention-clock.txt
[ev-clocks]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/clocks-since-boot.txt
[ev-tao]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/tao-exit.txt
[ev-tcp]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/tcp-handshakes.txt
[ledger]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md
[s3-r3-13]: https://github.com/findsyoujobs/findsyoujobs/blob/12290bdc04aaf61fe83f7a92b601405382ff3343/coding-agent/specs/03-llm.md#r3-13
[s3-r15]: https://github.com/findsyoujobs/findsyoujobs/blob/12290bdc04aaf61fe83f7a92b601405382ff3343/coding-agent/plans/2026-12-23-step-03-llm.md#rulings
[R9.7]: 09-browser.md#r9-7
[R9.2]: 09-browser.md#r9-2
[R2.3]: 02-store-and-runner.md#r2-3
[R2.4]: 02-store-and-runner.md#r2-4
[R2.5]: 02-store-and-runner.md#r2-5
[R2.6]: 02-store-and-runner.md#r2-6
[R2.9]: 02-store-and-runner.md#r2-9
[adr3]: ../adr/0003-store-and-keychain.md
[adr4]: ../adr/0004-the-clock-across-a-sleep.md
[agents]: ../AGENTS.md
[agents-r1]: ../AGENTS.md#1-write-plainly
[brief]: ../docs/design/product-and-build.md#19-the-build
[browser-5]: ../docs/design/product-and-build.md#1974-settle-by-reading
[d5.7]: ../docs/design/applying.md#57-settle-every-submit-by-reading
[datamodel-3.5]: ../../../finds-you-jobs/docs/internal/data-model.md#35-orchestration-the-queue-and-the-timers
[datamodel-6.1]: ../../../finds-you-jobs/docs/internal/data-model.md#61-no-foreign-key-on-operations-deliberately-holds
[datamodel-6.2]: ../../../finds-you-jobs/docs/internal/data-model.md#62-2-tables-have-no-writer-gap-s-n11-was-5
[ev]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/README.md
[ev-b2]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/b2-lint.txt
[ev-newer]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/newer-database.txt
[ev-reader]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/reader-connection.txt
[ev-retry]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/backup-retry.txt
[ev-settle]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/settle-model2.txt
[ev-bytes]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/newer-bytes-cases.txt
[ev-cost]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/newer-copy-cost.txt
[ev-close]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/store-close.txt
[sqlite-wal]: https://www.sqlite.org/fileformat2.html#walformat
[plan]: ../plans/2026-12-23-step-02-store-and-runner.md
[plan-rulings]: ../plans/2026-12-23-step-02-store-and-runner.md#rulings
[plan-prs]: ../plans/2026-12-23-step-02-store-and-runner.md#pull-requests-in-landing-order
[plan-j]: ../plans/2026-12-23-step-02-store-and-runner.md#when-each-j-row-of-step-2-runs
[plan-panics]: ../plans/2026-12-23-step-02-store-and-runner.md#what-a-caught-panic-leaves
[plan-settle]: ../plans/2026-12-23-step-02-store-and-runner.md#the-settle-table
[plan1-rulings]: ../plans/2026-12-23-step-01-skeleton.md#rulings
[q-export]: ../docs/design/README.md#18-decisions-made
[queueing]: ../../../finds-you-jobs/docs/internal/queueing.md
[queueing-4]: ../../../finds-you-jobs/docs/internal/queueing.md#4-who-asked-for-it
[queueing-6]: ../../../finds-you-jobs/docs/internal/queueing.md#6-what-changes-besides-the-lanes
[s19.6]: ../docs/design/product-and-build.md#196-export-and-import
[s5.3]: #53-the-runner
[s5.4]: #54-the-clock-and-the-scheduler
[s5.5]: #55-the-degraded-boot
[s5.7]: #57-the-flight-recorder
[s5.9]: #59-the-ui
[s5.1]: #51-the-store
[s5.10]: #510-caseys-questions-built-with-step-3
[s5.12]: #512-sleep-and-the-apps-life
[s5.13]: #513-activity-the-plan-for-runs-and-sends
[ev-activity]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2027-01-01-activity-plan/README.md
[ev-runs]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2027-01-02-activity-runs/README.md
[ux-review]: ../../.claude/skills/ux-review/SKILL.md
[test-j2]: ../docs/test.md#112-step-2-store-and-runner
[s6]: #6-tests
[s7.8]: ../docs/design/browser-and-safety.md#78-risk-signals-and-pauses
[s7.9]: ../docs/design/browser-and-safety.md#79-limits-learned-respected-and-shared
[s10.4]: ../docs/design/product-and-build.md#104-when-the-computer-sleeps
[t-j1]: ../docs/test.md#111-step-1-the-skeleton
[t-j2]: ../docs/test.md#112-step-2-store-and-runner
[verify-p7]: ../docs/verify.md#p7
[verify-p9]: ../docs/verify.md#p9
[verify-p12]: ../docs/verify.md#p12
[verify-p23]: ../docs/verify.md#p23
[ws]: ../docs/design/product-and-build.md#133-workspaces-in-v011
[parallel]: ../docs/design/browser-and-safety.md#85-many-forms-at-once-in-1-profile
[talk]: ../talk.md#where-things-stand
[buildflow]: ../agents/build-flow.md
[R2.15]: 02-store-and-runner.md#r2-15
[ui]: ui.md
[ui-4.1]: ui.md#41-the-sidebar
[ui-5]: ui.md#5-states-every-screen-shows
[ui-6]: ui.md#6-not-drawn
[ui-activity]: ui.md#410-activity
[ui-casey]: ui.md#48-casey
[ui-settings]: ui.md#411-settings
[ui-usage]: ui.md#49-usage
[chat-r13-16]: 13-chat-agent.md#r13-16
[s5-built]: 05-discovery.md#56-the-ui
