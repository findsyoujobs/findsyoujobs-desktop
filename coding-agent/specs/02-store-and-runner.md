# Step 2: the store and the runner

## 1. Outcome

The app keeps its data in 1 SQLite file that migrates itself, keeps secrets in the OS keychain, and runs every slow piece of work as a durable operation: queued, run in its lane, shown with its progress, cancellable, retryable, and still accounted for after a crash. A user sees it in the sidebar's run inbox, on the Activity screen and in Settings, Data. Every later step's slow work plugs into this runner.

## 2. Scope

**In.** The `store` crate (the database thread, migrations, the first 3 tables). The `runner` crate (lanes, priority, cancel, retry, crash recovery, progress events). The scheduler and its first schedule. Secrets in the keychain. The degraded boot. The flight recorder. The run inbox, the Activity screen and Settings, Data. Export and import. The risk record and the risk view. Pauses, learned caps and the limit ledgers. The sleep rules and the data folder.

**Out.** Every domain table: each lands in the migration of the step that first writes it, never earlier ([R2.3][R2.3]). The cost ledger: step 3. The AI lanes' kinds: steps 3 to 7.

## 3. What the old app teaches

| Read | What it holds |
|---|---|
| [`docs/internal/queueing.md`][queueing] | Lanes, who asked, the 2 queue choices, the default, what the runner does with threads. Old app D50 to D52, D73 |
| `sidecar/app/runner/runner.py` | Submit, cancel (queued at once, running only for polling kinds), boot recovery, the progress publish |
| `sidecar/app/runner/policy.py` | `DISPATCH_PRIORITY`: apply and linkedin_login 0, tailor and cover 1, draft and send 2, extract and discover 3, score 8, scan 9, everything else 5 |
| `sidecar/app/api/operations.py` | Retry: a new row with the old input; the failed row stays as the record |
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

**Tests to sort.** `test_runner.py`'s lane and priority tests are product rules: rewrite them here ([section 6][s6]). `test_db_migration.py`'s Alembic tests test how the Python code was built; leave them.

## 4. Requirements

| # | Requirement | Label, source |
|---|---|---|
| <a id="r2-1"></a>R2.1 | 1 dedicated thread owns the SQLite connection. Async code reaches it through a channel and never blocks the runtime | Requirement, [design section 19][brief] |
| <a id="r2-2"></a>R2.2 | Migrations are numbered `.sql` files run in order and tracked with `PRAGMA user_version`. A migration never changes after it merges | Requirement, [design section 19][brief] |
| <a id="r2-3"></a>R2.3 | A table lands in the migration of the step that first writes it. No table exists without a writer | Requirement, old app [`data-model.md` section 6.2][datamodel-6.2] |
| <a id="r2-4"></a>R2.4 | A debug build uses `<data>/dev/` as its data folder; a release build uses `<data>/` | Requirement, old app defect 6 |
| <a id="r2-5"></a>R2.5 | When the database's `user_version` is newer than the app knows, the app opens a screen that names both versions and changes nothing on disk | Requirement, old app defect 6 |
| <a id="r2-6"></a>R2.6 | Before it migrates, the app copies the database file to `<data>/backups/<old version>.sqlite`, keeping the last 3 | Decision taken by the agent: a bad migration on a user's only copy has no undo |
| <a id="r2-7"></a>R2.7 | Every slow, networked or paid piece of work is an operation row written before the work starts | Requirement, [design section 19][brief] |
| <a id="r2-8"></a>R2.8 | Each operation records who asked: `user`, `agent`, `schedule`, or `app` (work the app queued after another operation) | Requirement, [design section 19][brief]; old app [`queueing.md` section 4][queueing-4] |
| <a id="r2-9"></a>R2.9 | Cancel stops a queued operation at once and a running one within 2 s, for every kind. An irreversible action cancelled past its point of no return settles by reading ([design section 19.7, settle by reading][browser-5]) | Requirement |
| <a id="r2-10"></a>R2.10 | When the app starts and finds a `running` row, it marks it `interrupted`. The user can retry it. `queued` rows run again | Requirement, [design section 19][brief]; old app defect 1 |
| <a id="r2-11"></a>R2.11 | Retry writes a new row with the same input and `retry_of` set to the old row. A kind that can't be retried from Activity says where to retry it | Requirement, old app `operations.py` |
| <a id="r2-12"></a>R2.12 | A daily maintenance operation deletes finished operations older than the retention window (default 90 days) and log files older than theirs (default 30 days) | Requirement, old app S-C22, observability defaults |
| <a id="r2-13"></a>R2.13 | The runner picks the next operation by: the user's and the agent's requests first, then the kind's priority, then the oldest | Requirement, old app D50, [`queueing.md` section 4][queueing-4] |
| <a id="r2-14"></a>R2.14 | Each kind belongs to 1 lane, and a lane caps how many of its operations run at once. A lane's cap is never borrowed by another lane | Requirement, old app D50 to D52, D73 |
| <a id="r2-15"></a>R2.15 | A browser operation declares the origin and the account it touches. The runner admits 1 operation per origin, 1 per outside account such as LinkedIn, and at most 1 that types at a time ([step 9 R9.2][R9.2]) | Decision, maintainer, 2026-11-04, [design section 8.5][parallel] |
| <a id="r2-16"></a>R2.16 | Each change of an operation's state or progress reaches the UI as an `operation.changed` event within 100 ms | Requirement |
| <a id="r2-17"></a>R2.17 | The scheduler ticks every 60 s and queues each due schedule's work with `requested_by = schedule`. It never queues a kind already queued for the same subject | Requirement, Python scheduler |
| <a id="r2-18"></a>R2.18 | When 3 runs in a row end without a clean exit, and none ran 60 s healthy, the next run starts with the scheduler off and shows the degraded-boot banner with a Resume button | Requirement, old app D27, D40 |
| <a id="r2-19"></a>R2.19 | Secrets live in the OS keychain. The database holds only a masked hint. If the keychain is unavailable (a Linux machine with no Secret Service), the app says so in Settings and stores the secret in a key file readable only by the user, after the user says yes | Requirement, [design section 19][brief]; the fallback is a Decision taken by the agent |
| <a id="r2-20"></a>R2.20 | Each operation's spans and logs carry its id, and Activity shows an operation's timeline from them | Requirement, Python flight recorder |
| <a id="r2-21"></a>R2.21 | Logs hold no prompt text, resume text or message body unless the user turns on "Log message content" in Settings, Data. It's off by default | Requirement, old app `content_logging` |
| <a id="r2-22"></a>R2.22 | Timestamps are stored as INTEGER milliseconds since the Unix epoch, UTC, in columns ending `_at` | Decision taken by the agent: sortable, indexable, 1 format |
| <a id="r2-23"></a>R2.23 | Ids are UUIDv7 strings | Decision taken by the agent: time-ordered, as the old app used |
| <a id="r2-24"></a>R2.24 | Export writes 1 zip of all the candidate's data, with the parts of [design section 19.6][s19.6]. It holds no ATS password, LLM key or browser session | Decision, maintainer, [Q-EXPORT][q-export] |
| <a id="r2-25"></a>R2.25 | Import runs only on a clean install, restores every row, and then lists each account the candidate signs in to again. A malformed or newer-version zip is refused before anything is written | Decision, maintainer, [Q-EXPORT][q-export] |
| <a id="r2-26"></a>R2.26 | Each risk signal is 1 row: site, account, signal, time, the work it touched, the proof, the pause it caused and the time the pause ends. Every step that sees a signal writes it through `risk.record` | Decision, maintainer, [design section 7.8][s7.8] |
| <a id="r2-27"></a>R2.27 | The risk view lists each site and account with its signals, newest first. Signals the app cleared itself are listed too, with a count per site per week | Decision, maintainer, [design section 7.8][s7.8] |
| <a id="r2-28"></a>R2.28 | A risk signal pauses only the site and the kind of work it touches, for the time the site names, else the default of [design section 7.8][s7.8]. A repeat doubles the wait up to its ceiling. When the wait ends, the runner makes 1 read on the site and resumes only if the read is clean. A sign-out waits for the session to work again, and a LinkedIn checkpoint waits until the session check reads the session as working and the candidate clicks Continue on 1 prompt. Work on every other site keeps running | Decision, maintainer, [design section 7.8][s7.8] (Q-RISK-SIGNALS) |
| <a id="r2-29"></a>R2.29 | Every site and kind of work has a cap per hour, day and week. A risk setting with 3 positions sets the back-off after a signal at count N. Safest, the default: the learned cap drops to 80% of N, and after the pause the sending rate starts at the learned cap. Moderate: the learned cap drops to 90% of N, and the rate starts at the learned cap. No default position backs off more than 20% below N (maintainer, 2026-11-26). Most aggressive: the learned cap drops to N, the pause has no doubling, and the rate starts at the learned cap. In every position, each clean month raises the learned cap by 10%, never above the default, and no pause ends before the site's own time. The risk view shows each cap, the position and where the cap came from | Decision, maintainer, 2026-11-04, [design section 7.9][s7.9] |
| <a id="r2-30"></a>R2.30 | The limit counts live in 1 ledger per outside account, keyed by the account's own ID, outside every workspace's folder. They hold counts and times only | Decision, maintainer, [design section 13.3][ws] |
| <a id="r2-31"></a>R2.31 | While an operation runs or is ready to run now, the app blocks idle sleep (`PreventUserIdleSystemSleep` on macOS, `SetThreadExecutionState` on Windows, `systemd-inhibit` on Linux) and lets the display sleep. Work scheduled for later blocks nothing. A status line names what keeps the computer awake, with a Stop button. A setting picks always, only on power, or never, and always is the default | Decision, maintainer, [design section 10.4][s10.4] (Q-SLEEP) |
| <a id="r2-32"></a>R2.32 | When the computer wakes or the app starts, each schedule whose time passed runs once, not once per missed time. The app starts at login | Decision, maintainer, [design section 10.4][s10.4] |
| <a id="r2-33"></a>R2.33 | Sleep is a pause, never a failure. On wake, the runner waits for the network before it resumes. A deadline counts only time awake. A form open across a sleep reads its page again before it types, and a submit in flight at sleep is settled by reading | Decision, maintainer, [design section 10.4][s10.4] |
| <a id="r2-34"></a>R2.34 | The data folder is the OS user's own app data folder: `~/Library/Application Support` on macOS, `%APPDATA%` on Windows, and `$XDG_DATA_HOME` on Linux, with the app's folder made with mode `0700` on Linux. All of the workspace's data sits under 1 workspace folder inside it. The limit ledgers and the browser profile, if the app owns one, sit outside the workspace folder | Decision, maintainer, 2026-11-04, [design section 13.3][ws] |

## 5. Design

### 5.1 The store

`crates/store`:

- `Store::open(path) -> Result<Store, StoreError>` starts 1 OS thread that owns a `rusqlite::Connection` (bundled SQLite). Pragmas: `journal_mode=WAL`, `foreign_keys=ON`, `busy_timeout=5000`, `synchronous=NORMAL`.
- `store.call(|conn| -> Result<T>) -> impl Future<Output = Result<T>>` sends a closure over a channel and awaits a oneshot reply. Every query lives in `store` as a named function (`ops::enqueue`, `ops::claim_next`); no SQL anywhere else.
- A write transaction holds the thread for its whole length, so each transaction stays short: no network call and no LLM call inside 1.
- Migrations: `crates/store/migrations/NNNN_name.sql`, embedded with `include_str!`, applied in order inside 1 transaction each, `PRAGMA user_version = NNNN` last.

### 5.2 Migration 0001

```sql
CREATE TABLE operations (
  id             TEXT PRIMARY KEY,               -- UUIDv7
  kind           TEXT NOT NULL,
  state          TEXT NOT NULL CHECK (state IN ('queued','running','succeeded','failed','cancelled','interrupted')),
  requested_by   TEXT NOT NULL CHECK (requested_by IN ('user','agent','schedule','app')),
  -- What the operation is about. No foreign keys: the record outlives its subjects (Python data-model.md 6.1).
  job_id         TEXT,
  application_id TEXT,
  contact_id     TEXT,
  batch_id       TEXT,
  parent_id      TEXT,                           -- the operation that queued this one
  retry_of       TEXT,                           -- the row this one retries
  input          TEXT NOT NULL DEFAULT '{}',     -- JSON, read back whole
  result         TEXT,                           -- JSON, read back whole
  progress       REAL,                           -- 0 to 1, NULL when the kind can't tell
  progress_note  TEXT,                           -- an i18n key plus args, as JSON
  error_code     TEXT,
  error_detail   TEXT,
  created_at     INTEGER NOT NULL,
  started_at     INTEGER,
  finished_at    INTEGER
);
CREATE INDEX ix_operations_queue ON operations (state, requested_by, created_at);
CREATE INDEX ix_operations_kind ON operations (kind, created_at);
CREATE INDEX ix_operations_finished ON operations (finished_at);
CREATE INDEX ix_operations_job ON operations (job_id, kind);
CREATE INDEX ix_operations_application ON operations (application_id, kind);
CREATE INDEX ix_operations_contact ON operations (contact_id, kind);
CREATE INDEX ix_operations_batch ON operations (batch_id);
CREATE INDEX ix_operations_retry ON operations (retry_of);

CREATE TABLE schedules (
  id                TEXT PRIMARY KEY,
  kind              TEXT NOT NULL UNIQUE,
  interval_minutes  INTEGER NOT NULL CHECK (interval_minutes > 0),
  next_due_at       INTEGER NOT NULL,
  enabled           INTEGER NOT NULL CHECK (enabled IN (0,1)),
  last_operation_id TEXT
);

CREATE TABLE settings (
  id                        INTEGER PRIMARY KEY CHECK (id = 1),   -- 1 row
  operations_retention_days INTEGER NOT NULL DEFAULT 90,
  log_retention_days        INTEGER NOT NULL DEFAULT 30,
  log_message_content       INTEGER NOT NULL DEFAULT 0,
  ai_queue_mode             TEXT NOT NULL DEFAULT 'per_kind' CHECK (ai_queue_mode IN ('per_kind','shared'))
);
INSERT INTO settings (id) VALUES (1);

INSERT INTO schedules (id, kind, interval_minutes, next_due_at, enabled)
VALUES ('<a fixed UUIDv7 written in the file>', 'maintenance', 1440, 0, 1);
```

Later steps add columns to `settings` in their own migrations, 1 real column per setting the core reads. A UI-only preference stays in local storage ([`01-skeleton.md`][01skeleton] [R1.16][R1.16]).

### 5.3 The runner

`crates/runner`:

- `Runner::submit(kind, requested_by, subject, input) -> OperationId` inserts a `queued` row and wakes the dispatch loop. `submit_many` inserts a batch in 1 transaction.
- Each kind registers once: `KindSpec { name, lane, priority, retry: Generic | FromSurface(&'static str), run: fn(OpCtx, Value) -> BoxFuture<Result<Value, CoreError>> }`. `OpCtx` gives the run its id, a `CancellationToken`, a `progress(f32, note)` call and the core's handles.
- The dispatch loop wakes on a submit, a finish, a settings change, or every 5 s. It reads the queue with 1 query:

  ```sql
  SELECT id, kind, requested_by FROM operations WHERE state = 'queued'
  ORDER BY (requested_by IN ('user','agent')) DESC, <CASE kind priority>, created_at
  LIMIT 500;
  ```

  The `CASE` is generated from the registered kinds, so the priority table lives only in Rust ([R2.13][R2.13], [`AGENTS.md`][agents] 1 source of truth).
- For each row, it starts the operation if its lane has room and, for a browser kind, the admission rule of [R2.15][R2.15] lets it start: its origin and its account are free, and it doesn't type while another operation types. Starting sets `running` and `started_at` and spawns a tokio task.
- Lanes in this step: `maintenance` (cap 1). Each later step adds its kinds and lanes in its own spec. The AI lanes and their caps (old app D50, D51, D73) come in step 3: `ai_requests` 4, `ai_writing` 4, `scoring` (Parallel AI calls: 1 to 20, or unlimited; default 4). Step 11 adds `extract` (cap 1) with its kind.
- A run ends `succeeded` with its result, `failed` with an error code, or `cancelled`. Every end writes `finished_at` and emits `operation.changed`.
- `cancel(id)`: a queued row becomes `cancelled` in 1 statement. A running one gets its token cancelled; every `run` selects on the token at each await, and the runner marks it `cancelled` when the task returns. If the task hasn't returned 2 s after the cancel, the runner aborts it, marks it `cancelled` with `error_code = cancel_forced`, and logs that kind as a defect to fix ([R2.9][R2.9]).
- `recover()` at start: every `running` row becomes `interrupted` with `finished_at` set ([R2.10][R2.10]).
- `retry(id)`: allowed for `failed`, `cancelled` and `interrupted` rows of a `Generic` kind. It inserts a new row with the same kind, subject and input, `retry_of = id`, and `requested_by` of whoever clicked. A `FromSurface` kind returns `retry_from_surface` with the surface's i18n key.

### 5.4 The scheduler

A tokio task that ticks every 60 s:

1. Read the enabled schedules whose `next_due_at` is past.
2. For each, call the kind's planner (a function in that kind's crate) that returns the operations to submit, then set `next_due_at = now + interval` and `last_operation_id`.
3. A planner never submits an operation whose kind and subject already have a `queued` or `running` row ([R2.17][R2.17]).

Step 2's only schedule is `maintenance` (daily, on): it prunes operations and logs past their windows ([R2.12][R2.12]). Later steps add theirs, each seeded in its own migration with a stated default.

### 5.5 The degraded boot

`<data>/boot_history.json` holds the last 5 runs: `{ started_at, version, outcome }`, where `outcome` is `unknown` (written at start), `ran` (written after 60 s alive), or `clean` (written at a normal exit). It's a file, not a table, because the database may be the thing that crashes. When the last 3 outcomes are all `unknown`, the app starts with the scheduler off and shows the banner from old app D40: "Background work is paused. The app closed unexpectedly 3 times in a row, so this session started without it." with a Resume button (`scheduler.resume`).

### 5.6 Secrets

`crates/core/src/secrets.rs`, on the `keyring` crate: service `<app identifier>`, account `<name>` (for example `llm/anthropic`).

- `secrets.set`, `secrets.delete`: actions, cost Free, ReversibleWrite. The value goes to the keychain; the caller's table stores the masked hint (`sk-…4f2a`).
- `secrets::get(name)`: an internal function, never an action, so neither the UI nor the chat agent can read a secret back.
- If the keychain is unavailable, `secrets.set` returns `keychain_unavailable`. Settings, Data then offers "Store secrets in a protected file", which writes `<data>/secrets.json` with permissions 0600 (on Windows, an ACL for the user only) after the user's yes.

### 5.7 The flight recorder

`tracing` with a JSON-lines writer to `<data>/logs/YYYY-MM-DD.jsonl`, rolled daily. The runner opens a span per operation carrying `operation_id` and `kind`. `operations.timeline(id)` reads the day files between the row's `created_at` and `finished_at` and returns that operation's lines. Fields that may hold user text (prompts, resumes, messages) pass through 1 redaction function that drops them unless `log_message_content` is on ([R2.21][R2.21]).

### 5.8 Actions and events

| Action | Cost, reversibility | What it does |
|---|---|---|
| `operations.list` | Free, Read | Active operations, then finished ones newest first, paged |
| `operations.get` | Free, Read | 1 operation, with `retried_as` computed from `retry_of` |
| `operations.cancel` | Free, ReversibleWrite | [R2.9][R2.9] |
| `operations.retry` | Free, ReversibleWrite | [R2.11][R2.11]. Cost class of the retried kind is checked by the dispatcher |
| `operations.timeline` | Free, Read | [Section 5.7][s5.7] |
| `scheduler.status` | Free, Read | Whether the scheduler runs, and why not |
| `scheduler.resume` | Free, ReversibleWrite | Turns the scheduler on after a degraded boot |
| `settings.get`, `settings.update` | Free, Read / ReversibleWrite | The `settings` row |
| `secrets.set`, `secrets.delete` | Free, ReversibleWrite | [Section 5.6][s5.6] |
| `data.open_folder` | Free, Read | Opens the data folder in the OS file manager |
| `data.export`, `data.import` | Free, ReversibleWrite | [R2.24][R2.24], [R2.25][R2.25]. Each runs as an operation with progress |
| `risk.record` | Free, ReversibleWrite | [R2.26][R2.26] |
| `risk.list` | Free, Read | [R2.27][R2.27], filterable by site and account |
| `limits.list` | Free, Read | Each site's caps, their source and the current pause ([R2.29][R2.29]) |
| `awake.status`, `awake.stop` | Free, Read / ReversibleWrite | What keeps the computer awake, and the Stop button ([R2.31][R2.31]) |

Event: `operation.changed { id, kind, state, progress, progress_note, error_code }`.

### 5.9 The UI

- **The run inbox.** At the bottom of the sidebar, in 2 groups: Working and Done ([`ui.md` section 4.1][ui-4.1]). A run that waits for the candidate stays in Working, and Casey asks in a thread ([`13-chat-agent.md` R13.16][chat-r13-16]). Each row names its kind, who asked and its progress, with Cancel or Retry. A done run leaves the inbox after 1 day.
- **Activity.** The screen that keeps every run, in 3 tabs: Runs, Sends and Risk. Runs lists running and queued operations first, then the finished ones newest first, each with its kind's name, who asked, its 3 times, its progress, and Cancel or Retry. A row opens the operation's timeline. Sends lists the actions the app can't take back. States per [`ui.md` section 5][ui-5].
- **Settings, Data.** The data folder with "Open folder"; "Keep finished work for" (days); "Keep logs for" (days); "Log message content" (off, with a 1-line warning that logs then hold resume and message text); and, only when the keychain is unavailable, the protected-file row from [section 5.6][s5.6].
- **Settings, Data, Export and Import.** Export picks a save location. Import shows what the zip holds, then the accounts to sign in to again.
- **Activity, Risk.** The risk view of [R2.27][R2.27], the third tab of Activity and not a Settings pane: Settings, Data links to it. A row with a screenshot opens it. A new pause shows a line in the status bar.
- **The degraded-boot banner** across the top of the window, with Resume.
- **The newer-database screen** ([R2.5][R2.5]): Casey (calm), "This data was saved by a newer version of Finds you jobs (database version N). This copy knows version M. Update the app to open it." and the Check for updates button from step 1.

## 6. Tests

| Test | Kind | Proves |
|---|---|---|
| A fresh folder migrates to the latest version; reopening runs nothing; a test migration that fails leaves `user_version` and the data untouched | Rust integration | [R2.2][R2.2] |
| Opening a database with `user_version` 9999 returns `database_too_new` and writes nothing (file hash unchanged) | Rust integration | [R2.5][R2.5] |
| Migrating copies the old file to `backups/`; a 4th migration keeps 3 copies | Rust integration | [R2.6][R2.6] |
| A debug build's data folder ends in `dev` | Rust unit | [R2.4][R2.4] |
| 1,000 concurrent `store.call` reads and writes from 50 tasks finish with no `database is locked` error | Rust integration | [R2.1][R2.1] |
| Lanes: 10 queued `test.sleep` operations in a lane of cap 2 never run more than 2 at once (a probe counts) | Rust integration, test kind behind `cfg(test)` | [R2.14][R2.14] |
| Priority: a `user` operation submitted after 5 queued `schedule` operations in the same lane starts first | Rust integration | [R2.13][R2.13] |
| Cancel: a queued operation is cancelled at once; a running one returns within 2 s; a kind that ignores its token is aborted at 2 s and marked `cancel_forced` | Rust integration | [R2.9][R2.9] |
| Crash recovery: kill the process (a child test process, `SIGKILL`) with 1 running and 2 queued; restart; 1 is `interrupted`, 2 run | Rust integration | [R2.10][R2.10] |
| Retry writes a new row with `retry_of`; `operations.get` on the old row shows `retried_as` | Rust integration | [R2.11][R2.11] |
| Maintenance deletes a 91-day-old finished operation, keeps a 91-day-old running one and an 89-day-old finished one; deletes a 31-day-old log file | Rust integration with a fake clock | [R2.12][R2.12] |
| `operation.changed` reaches a subscriber within 100 ms of a state change (p99 over 200 changes) | Rust integration | [R2.16][R2.16] |
| The scheduler queues a due schedule once, and not again while its operation is queued | Rust integration with a fake clock | [R2.17][R2.17] |
| Boot history with 3 `unknown` outcomes starts the scheduler off; a run alive 60 s writes `ran` | Rust unit | [R2.18][R2.18] |
| Secrets: set, then read back through `secrets::get`, then delete, on macOS, Windows and Linux CI (Linux with `gnome-keyring` under `dbus-run-session`); with no Secret Service, `keychain_unavailable` | Rust integration, 3-OS CI | [R2.19][R2.19] |
| A log line from a run with `log_message_content` off holds no field marked as user text | Rust unit | [R2.21][R2.21] |
| The run inbox and Activity's Runs tab: running, queued, failed with Retry, cancelled, interrupted, empty; Settings, Data; the degraded banner; the newer-database screen. Light, dark, Arabic, axe | Playwright through the dev bridge | [`ui.md` section 5][ui-5] |
| Export a filled store, import it into an empty one, and compare every row. The zip holds no secret (a planted password, key and session string are each absent) | Rust integration | [R2.24][R2.24], [R2.25][R2.25] |
| Import refuses a truncated zip, a zip with a missing table, a newer-version zip, and a store that already holds data, and writes nothing in each case | Rust integration | [R2.25][R2.25] |
| A crash between 2 tables of an import leaves the store empty, and the import can run again | Rust integration | [R2.25][R2.25] |
| `risk.record` refuses a row with no site or no signal. A cleared signal stays listed, and the weekly count per site is right across a week boundary | Rust integration with a fake clock | [R2.26][R2.26], [R2.27][R2.27] |
| The Export and Import screens and the risk view with 0 signals, a pause and a cleared signal. Light, dark, Arabic, axe | Playwright through the dev bridge | [R2.25][R2.25], [R2.27][R2.27] |
| A throttle on 1 site pauses only that site's kind; another site's work runs; the pause ends at the site's time after 1 clean read; a repeat doubles the wait; a checkpoint ends when the session check reads the session as working and the candidate clicks Continue | Rust integration with a fake clock | [R2.28][R2.28] |
| The worked example of [design section 7.9][s7.9]: a signal at 90 sets the cap to 72; the rate resumes at 36 and reaches 72 on day 14; after 4 clean months the cap is 100, never above it | Rust unit with a fake clock | [R2.29][R2.29] |
| 2 workspace folders send against 1 LinkedIn account ID and share 1 ledger; deleting a workspace folder leaves the ledger | Rust integration | [R2.30][R2.30] |
| A queued operation takes the idle-sleep block and its end releases it; a scheduled one takes none; the setting "never" takes none; on macOS `pmset -g assertions` lists the block while it runs | Rust integration, macOS live check | [R2.31][R2.31] |
| A fake clock jumps 3 schedule periods: each schedule runs once. A sleep mid-deadline doesn't count toward it. On wake with no network, nothing resumes until it returns | Rust integration with a fake clock | [R2.32][R2.32], [R2.33][R2.33] |
| On Linux CI the app's folder has mode `0700`; the ledger and the workspace folder are separate paths | Rust integration, Linux CI | [R2.34][R2.34] |
| Live: on the maintainer's Mac, quit the app mid-operation from the Dock's Force Quit 3 times; the 4th launch shows the banner, Resume works | live | [R2.18][R2.18] |

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T2.1 | `crates/store`: the thread, `call`, migrations, backups, the debug data folder, the newer-database refusal; migration 0001 | Step 1 | The store tests in [section 6][s6] pass, each seen failing first |
| T2.2 | `crates/runner`: submit, lanes, priority, cancel with the 2 s abort, recover, retry, events | T2.1 | The runner tests in [section 6][s6] pass |
| T2.3 | The scheduler and the `maintenance` kind with its planner | T2.2 | The scheduler and maintenance tests pass |
| T2.4 | The degraded boot: boot history, the latch, `scheduler.status`, `scheduler.resume`, the banner | T2.3 | The boot-history test passes; the live force-quit test is recorded |
| T2.5 | Secrets on the keychain, the protected-file fallback, the 3-OS CI test with `gnome-keyring` on Linux | T2.1 | The secrets test passes on all 3 CI legs |
| T2.6 | The flight recorder, redaction, `operations.timeline` | T2.2 | The log tests pass |
| T2.7 | The run inbox, Activity's Runs tab, Settings, Data, the newer-database screen, all strings in 13 languages | T2.2 to T2.6 | Playwright screenshots of every state, looked at, axe clean |
| T2.8 | Export and import, with their screens | T2.7 | The export and import tests pass |
| T2.9 | The `risk_signals` table, `risk.record`, `risk.list`, Activity's Risk tab | T2.7 | The risk tests pass; screenshots looked at, axe clean |
| T2.10 | Pauses, learned caps and the limit ledgers ([R2.28][R2.28] to [R2.30][R2.30]) | T2.9 | Their tests pass |
| T2.11 | The idle-sleep block, the status line and Stop, catch-up on wake, sleep as a pause, the data folder ([R2.31][R2.31] to [R2.34][R2.34]) | T2.2 | Their tests pass, the macOS live check recorded |

## 8. Exit check

1. Every test in [section 6][s6] passes on CI, the secrets test on all 3 OSes.
2. The live force-quit test is recorded in T2.4's closing comment.
3. The budgets still hold (step 1's CI job).
4. A fresh agent passed each of the step's pull requests in the Shipping step of the [build flow][buildflow].
5. [`talk.md`][talk] names step 3, task T3.1, as next.

<!-- link targets -->
[01skeleton]: 01-skeleton.md
[R1.16]: 01-skeleton.md#r1-16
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
[R2.21]: 02-store-and-runner.md#r2-21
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
[R9.2]: 09-browser.md#r9-2
[R2.3]: 02-store-and-runner.md#r2-3
[R2.4]: 02-store-and-runner.md#r2-4
[R2.5]: 02-store-and-runner.md#r2-5
[R2.6]: 02-store-and-runner.md#r2-6
[R2.9]: 02-store-and-runner.md#r2-9
[agents]: ../AGENTS.md
[brief]: ../docs/design/product-and-build.md#19-the-build
[browser-5]: ../docs/design/product-and-build.md#1974-settle-by-reading
[datamodel-3.5]: ../../../finds-you-jobs/docs/internal/data-model.md#35-orchestration-the-queue-and-the-timers
[datamodel-6.2]: ../../../finds-you-jobs/docs/internal/data-model.md#62-2-tables-have-no-writer-gap-s-n11-was-5
[q-export]: ../docs/design/README.md#18-decisions-made
[queueing]: ../../../finds-you-jobs/docs/internal/queueing.md
[queueing-4]: ../../../finds-you-jobs/docs/internal/queueing.md#4-who-asked-for-it
[queueing-6]: ../../../finds-you-jobs/docs/internal/queueing.md#6-what-changes-besides-the-lanes
[s19.6]: ../docs/design/product-and-build.md#196-export-and-import
[s5.6]: #56-secrets
[s5.7]: #57-the-flight-recorder
[s6]: #6-tests
[s7.8]: ../docs/design/browser-and-safety.md#78-risk-signals-and-pauses
[s7.9]: ../docs/design/browser-and-safety.md#79-limits-learned-respected-and-shared
[s10.4]: ../docs/design/product-and-build.md#104-when-the-computer-sleeps
[ws]: ../docs/design/product-and-build.md#133-workspaces-in-v011
[parallel]: ../docs/design/browser-and-safety.md#85-many-forms-at-once-in-1-profile
[talk]: ../talk.md#where-things-stand
[buildflow]: ../agents/build-flow.md
[R2.15]: 02-store-and-runner.md#r2-15
[ui-4.1]: ui.md#41-the-sidebar
[ui-5]: ui.md#5-states-every-screen-shows
[chat-r13-16]: 13-chat-agent.md#r13-16
