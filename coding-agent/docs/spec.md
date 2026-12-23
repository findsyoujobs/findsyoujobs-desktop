# All tasks, for now

This doc lists every task in 1 place, with each parent beside its children. It is short term: GitHub issues are the permanent home of tasks, and this doc goes away when each row has an issue. It is built from the 14 specs, the 136 GitHub issues and the old backlog rows.

## How the list is used

1. At session start, the agent runs `grep '^| B' coding-agent/docs/spec.md` and checks each row's due event, so a session never loads this whole doc.
2. If a row is due, the agent opens 1 issue with its version label, its step as the milestone, and a "blocked by" link to each issue it waits on. The agent then puts the issue number in the row.
3. If the agent finds new later work, it adds a row in the same pass, with its source.
4. A row never holds a question. Questions go in [`talk.md`][talk] Open.

## How to read the tables

- **ID.** `T` is a spec task, `D` is a deferred issue with its number, and `B` is later work with no issue yet.
- **Parent.** The step or version the task belongs to.
- **Status.** `added` means written down, with no requirement or test yet. `scoped` means a spec gives it a done check. Nothing is built, so no row has a later status today. The board columns map to your 6 statuses: added and scoped to Backlog, built to In progress, tested and review to In review, discarded to closed as `wontfix`.
- **Version.** "Not set" means no decision names a version.
- **Done check.** A `B` row has no done check yet, so this column holds the event that makes the row due. A `B` row's task text ends with its source.

## Still open

1. **The board cannot start.** The issues carry `needs-triage` or `needs-info`, and 0 carry `ready-for-agent`. No task can reach Ready until `/triage` runs.
2. **4 "answered" tasks are done in [design section 18][s18].** T6.1 ([Q-PROMPTS][q-prompts]), T11.1 ([Q-REFERRAL-WAIT][q-referral-wait]), T13.1 ([Q-VOICE][q-voice] only) and T14.1 ([Q-MOBILE-SYNC][q-mobile-sync]) wait for `/triage` to close them or move them.

## v0.1

### Step 1: A signed app opens a window with the sidebar, the theme, the language picker and an update check

Spec: [`specs/01-skeleton.md`][01skeleton].

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| T1.1 | Step 1 | #1 | v0.1 | scoped | The workspace, `crates/app`, `crates/core`, `ui/`; `pnpm dev` opens a window with the identifier and name from [R1.15][R1.15] | none | The window opens on macOS; `cargo test` and `tsc` pass; `pnpm dev` and the old app's `pnpm dev` run at once |
| T1.2 | Step 1 | #2 | v0.1 | scoped | The dispatcher, `ErrorCode`, `CoreError`, `app.info`, `app.ready`, the events channel, the `dispatch` Tauri command | T1.1 | The Rust unit tests in [section 6][t1-s6] for [R1.2][R1.2] to [R1.4][R1.4] pass, each seen failing first |
| T1.3 | Step 1 | #3 | v0.1 | scoped | `crates/schema`, `pnpm codegen`, `ui/src/api/` with both transports | T1.2 | Generated types compile; a changed output type breaks `tsc` until codegen runs |
| T1.4 | Step 1 | #4 | v0.1 | scoped | The UI shell: tokens, fonts, Casey and icons, the sidebar, Settings with Appearance and About, 13 locales, RTL | T1.3 | vitest locale tests pass; screenshots in light, dark and Arabic match [`ui.md`][ui] side by side with the design file |
| T1.5 | Step 1 | #5 | v0.1 | scoped | `crates/devbridge`, `pnpm dev:web`, the Playwright setup with screenshots and axe | T1.3 | `pnpm e2e` passes locally and its screenshots are looked at |
| T1.6 | Step 1 | #6 | v0.1 | scoped | CI per [section 5.7][t1-s5.7] | T1.5 | All jobs green on a push; a deliberate fmt error turns `rust` red |
| T1.7 | Step 1 | #7 | v0.1 | scoped | The budget tool and its CI job; the first measurement written to [`talk.md`][talk] | T1.6 | `budget.json` uploaded, and the first baseline recorded |
| T1.8 | Step 1 | #8 | v0.1 | scoped | Single-instance, `open_external`, the CSP | T1.2 | The [section 6][t1-s6] tests for [R1.8][R1.8] to [R1.11][R1.11] pass |
| T1.9 | Step 1 | #9 | v0.1 | scoped | The release pipeline, the updater keypair, the manifest builder, the About update flow | T1.6; maintainer sets 8 secrets | A tagged release produces a signed, notarized macOS build and the other 3 legs; the live update test passes on the maintainer's Mac |
| B14 | Step 1 | None | v0.1 | added | Mutation testing in CI: cargo-mutants for Rust, StrykerJS for TypeScript ([design.md 19.2][s19.2]) | Product code | Step 1's first Rust or TypeScript file |

### Step 2: Settings and secrets persist; queued work survives a crash and shows its progress

Spec: [`specs/02-store-and-runner.md`][02storeandrunner].

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| T2.1 | Step 2 | #10 | v0.1 | scoped | `crates/store`: the thread, `call`, migrations, backups, the debug data folder, the newer-database refusal; migration 0001 | Step 1 | The store tests in [section 6][t2-s6] pass, each seen failing first |
| T2.2 | Step 2 | #11 | v0.1 | scoped | `crates/runner`: submit, lanes, priority, cancel with the 2 s abort, recover, retry, events | T2.1 | The runner tests in [section 6][t2-s6] pass |
| T2.3 | Step 2 | #12 | v0.1 | scoped | The scheduler and the `maintenance` kind with its planner | T2.2 | The scheduler and maintenance tests pass |
| T2.4 | Step 2 | #13 | v0.1 | scoped | The degraded boot: boot history, the latch, `scheduler.status`, `scheduler.resume`, the banner | T2.3 | The boot-history test passes; the live force-quit test is recorded |
| T2.5 | Step 2 | #14 | v0.1 | scoped | Secrets on the keychain, the protected-file fallback, the 3-OS CI test with `gnome-keyring` on Linux | T2.1 | The secrets test passes on all 3 CI legs |
| T2.6 | Step 2 | #15 | v0.1 | scoped | The flight recorder, redaction, `operations.timeline` | T2.2 | The log tests pass |
| T2.7 | Step 2 | #16 | v0.1 | scoped | The activity panel, Settings, Data, the newer-database screen, all strings in 13 languages | T2.2 to T2.6 | Playwright screenshots of every state, looked at, axe clean |
| T2.8 | Step 2 | #134 | v0.1 | scoped | Export and import, with their screens | T2.7 | The export and import tests pass |
| T2.9 | Step 2 | #135 | v0.1 | scoped | The `risk_signals` table, `risk.record`, `risk.list`, the risk view | T2.7 | The risk tests pass; screenshots looked at, axe clean |
| T2.10 | Step 2 | #138 | v0.1 | scoped | Pauses, learned caps and the limit ledgers ([R2.28][R2.28] to [R2.30][R2.30]) | T2.9 | Their tests pass |
| T2.11 | Step 2 | #139 | v0.1 | scoped | The idle-sleep block, its status line and Stop, catch-up on wake, sleep as a pause, the data folder ([R2.31][R2.31] to [R2.34][R2.34]) | T2.2 | Their tests pass, the macOS live check recorded |
| D124 | Step 2 | #124 | Not set | added | export traces to the user's own OTLP collector | See the issue | See the issue |
| B2 | Step 2 | None | v0.1 | added | The laptop sleep test: the idle-sleep block and a scheduled wake, with the lid open and closed ([design.md 17.3][s17.3]) | A MacBook | A MacBook is on hand |
| B3 | Step 2 | None | v0.1 | added | The idle-sleep block on Windows (`SetThreadExecutionState`) and Linux (`systemd-inhibit`), measured ([design.md 10.4][s10.4]) | The Windows and Linux builds | Step 2 starts on those OSes |

### Step 3: The user connects an LLM, tests it, and sees every call's cost on the Usage screen

Spec: [`specs/03-llm.md`][03llm].

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| T3.1 | Step 3 | #17 | v0.1 | scoped | `crates/llm`: request and reply types, the 2 HTTP formats, the shared client, the mock-server tests | Step 2 | The HTTP tests in [section 6][t3-s6] pass |
| T3.2 | Step 3 | #18 | v0.1 | scoped | The 3 CLI engines with process-tree kill and cancel | T3.1 | The CLI tests pass on all 3 CI legs |
| T3.3 | Step 3 | #19 | v0.1 | scoped | Migration 0002, the ledger writes, cost resolution, `providers.toml` and `prices.toml` checked live on the task's day | T3.1 | The ledger tests pass; the closing comment lists each model and price with its source |
| T3.4 | Step 3 | #20 | v0.1 | scoped | Retries, the circuit, routing, the AI lanes and the 2 settings | T3.3 | The circuit, route and lane tests pass |
| T3.5 | Step 3 | #21 | v0.1 | scoped | The 7 actions and their events | T3.4 | `pnpm codegen` clean; dispatcher tests for each action |
| T3.6 | Step 3 | #22 | v0.1 | scoped | Settings, AI providers and the Usage screen, in 13 languages | T3.5 | Screenshots of every state, looked at, axe clean |
| T3.7 | Step 3 | #23 | v0.1 | scoped | The live check on the maintainer's machine | T3.6; `ready-for-human` | The ledger rows match the provider consoles |
| D125 | Step 3 | #125 | Not set | added | prune the llm_calls ledger | See the issue | See the issue |

### Step 4: A new user imports a resume and sets titles, places, salary and remote preference

Spec: [`specs/04-onboarding.md`][04onboarding].

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| T4.1 | Step 4 | #24 | v0.1 | scoped | Spike: the PDF extractor. Build `fixtures/resumes/`: 20 resumes for fictional people, rendered by 5 tools (LaTeX `moderncv`, Word through LibreOffice, Google Docs export, a 2-column HTML print from Chrome, Pages), 4 each, with gold markdown written by hand. Score pure-Rust candidates (word positions and font sizes) and `pdfium-render` on heading, bullet and bold-line recall | Step 3 | `evidence/<date>-pdf-extractor/README.md` with the table; the choice recorded in [`talk.md`][talk] Decided |
| T4.2 | Step 4 | #25 | v0.1 | scoped | `crates/docs`: the 7 import paths, the safety limits, the PDF heuristics, the resume check | T4.1 | The import and check tests pass |
| T4.3 | Step 4 | #26 | v0.1 | scoped | Migration 0003, the resume and prefs actions | T4.2 | The store and action tests pass |
| T4.4 | Step 4 | #27 | v0.1 | scoped | The pickers: data carried with provenance, the index, metros, `contains`, the 2 suggest actions | Step 3 | The picker tests and the memory and latency test pass |
| T4.5 | Step 4 | #28 | v0.1 | scoped | The editor component and `resume.css`, ported with their round-trip tests | Step 3 | The vitest round-trip suite passes |
| T4.6 | Step 4 | #29 | v0.1 | scoped | My resume, the onboarding wizard, About's data credits; 13 languages | T4.3 to T4.5 | Screenshots of every state, looked at, axe clean |
| T4.7 | Step 4 | #30 | v0.1 | scoped | The live import of the maintainer's resume | T4.6; `ready-for-human` | The maintainer's comment on the issue |

### Step 5: Scheduled scans fill the Discover screen from 19 public sources, without duplicates

Spec: [`specs/05-discovery.md`][05discovery].

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| T5.1 | Step 5 | #31 | v0.1 | scoped | `crates/sources`: `Http` with the timeout, cap, user agents, SSRF guard, cool-down, page pause | Step 4 | The HTTP and SSRF tests pass |
| T5.2 | Step 5 | #32 | v0.1 | scoped | Record live fixtures for Workday, Brave and Apify (the maintainer's keys for the 2 keyed ones), redacted, with provenance | T5.1; `ready-for-human` for keys | Fixtures committed; no key in any file |
| T5.3 | Step 5 | #33 | v0.1 | scoped | The 11 ATS sources, each with its fixture test | T5.1 | 11 fixture tests pass |
| T5.4 | Step 5 | #34 | v0.1 | scoped | The 5 open boards, RSS, Brave, Apify | T5.2 | 8 fixture tests pass |
| T5.5 | Step 5 | #35 | v0.1 | scoped | Canonicalization, text hash, fingerprint, trust flags, salary parsing, workplace detection, filters | T5.1 | The unit tests pass |
| T5.6 | Step 5 | #36 | v0.1 | scoped | Migration 0004 with the registry seed; the scan operation; the scan schedule | T5.3 to T5.5 | The scan, dedupe and batch-size tests pass |
| T5.7 | Step 5 | #37 | v0.1 | scoped | Lifecycle in maintenance; liveness in the scan | T5.6 | The lifecycle and liveness tests pass |
| T5.8 | Step 5 | #38 | v0.1 | scoped | Add a job, add a link, duplicates, follow, delete forever | T5.6 | Their tests pass |
| T5.9 | Step 5 | #39 | v0.1 | scoped | Discover, Filters, Add a job, Settings, Job discovery, Usage, Discovery, the onboarding cadence; 13 languages | T5.6 to T5.8 | Screenshots of every state, looked at, axe clean |
| T5.11 | Step 5 | #140 | v0.1 | scoped | The boards table and its reader in real Chrome through the browser host ([R5.26][R5.26]) | Step 9 | Fixture tests pass; a live read of each row recorded, StepStone from a German address included |
| T5.12 | Step 5 | None | v0.1 | added | The commute: home address in the keychain, the Google directions page read on every system, a cache per office address, the car and public transport icons with the modal browser view, the Filters choice ([R5.38][R5.38]) | T5.6, T9.6 | The commute tests pass; the live commute test recorded on macOS and Windows |
| T5.10 | Step 5 | #40 | v0.1 | scoped | The live scan and its row on the comparison sheet | T5.9; `ready-for-human` | The comparison sheet row in [`talk.md`][talk] |

### Step 6: Every job on the board carries a score, its reasons and its gaps

Spec: [`specs/06-scoring.md`][06scoring].

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| T6.1 | Step 6 | #41 | v0.1 | scoped | [`talk.md`][talk] [Q-PROMPTS][q-prompts] answered; the scoring prompt and Jev text carried with provenance (career-ops `8369b40`, MIT, for the parts it marks) | Step 5 ([Q-PROMPTS][q-prompts] is answered) | Provenance lines in `THIRD_PARTY_NOTICES.md` |
| T6.2 | Step 6 | #42 | v0.1 | scoped | Keyword scoring and its parity test | Step 5 | The keyword tests pass |
| T6.3 | Step 6 | #43 | v0.1 | scoped | LLM scoring and its parser; Jev's client and builder | T6.1 | The parser and Jev tests pass |
| T6.4 | Step 6 | #44 | v0.1 | scoped | Migration 0005, the `score` kind, the planner, precedence, attempts, the major-edit rule | T6.2, T6.3 | The precedence, attempts and major-edit tests pass |
| T6.5 | Step 6 | #45 | v0.1 | scoped | Weights, presets, fits and gaps, `scoring.explain_cost` | T6.4 | The weights and fits tests pass |
| T6.6 | Step 6 | #46 | v0.1 | scoped | The prompts actions and Settings, Prompts | T6.4 | The prompts tests pass |
| T6.7 | Step 6 | #47 | v0.1 | scoped | The Discover score parts, the breakdown modal, Settings, Scoring, the onboarding question; 13 languages | T6.5, T6.6 | Screenshots of every state, looked at, axe clean |
| T6.8 | Step 6 | #48 | v0.1 | scoped | The bench run and its numbers in [`scoring.md`][scoring] and on the comparison sheet | T6.7; `ready-for-human` | The numbers committed with their run date |
| D123 | Step 6 | #123 | Not set | added | Laya scoring as a downloadable pack | See the issue | See the issue |

### Step 7: Applying to a job writes a tailored resume and a cover letter, edited in 1 preview and exported to PDF

Spec: [`specs/07-tailoring.md`][07tailoring].

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| T7.1 | Step 7 | #49 | v0.1 | scoped | The tailor and cover prompts carried per [Q-PROMPTS][q-prompts], with provenance | Step 6 | Provenance lines committed |
| T7.2 | Step 7 | #50 | v0.1 | scoped | Migration 0006, `jobs.apply` with priority, the computed document state | Step 6 | The apply and priority tests pass |
| T7.3 | Step 7 | #51 | v0.1 | scoped | The `tailor` and `cover` operations: liveness check, prompt build, parse, location fix, supersede | T7.1, T7.2 | The parser, location, liveness and supersede tests pass |
| T7.4 | Step 7 | #52 | v0.1 | scoped | The Rust renderer and the round-trip test against the TS `domToMarkdown` | Step 4 | The round-trip test passes on every fixture |
| T7.5 | Step 7 | #53 | v0.1 | scoped | `crates/cdp` first slice and `crates/browser` with the `pdf` profile and its deadline; browser discovery on 3 OSes | Step 2 | The PDF, deadline, denylist and missing-browser tests pass on 3 CI legs |
| T7.6 | Step 7 | #54 | v0.1 | scoped | The 8 actions, export with the save dialog | T7.3 to T7.5 | Dispatcher tests for each action |
| T7.7 | Step 7 | #55 | v0.1 | scoped | The Discover apply buttons, the document view, the guidance dialog, Settings, Documents; 13 languages | T7.6 | Screenshots of every state, looked at, axe clean |
| T7.9 | Step 7 | None | v0.1 | added | The company brief: the `research` kind, its 2 switches, the brief on the job's page ([R7.25][r7-25-spec]) | T7.3 | J7.22 passes |
| T7.8 | Step 7 | #56 | v0.1 | scoped | The live check on 3 real jobs | T7.7; `ready-for-human` | The maintainer's comment on the issue |

### Step 8: The Applications screen tracks every card, with notes, history and referral drafts

Spec: [`specs/08-tracker.md`][08tracker].

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| T8.1 | Step 8 | #57 | v0.1 | scoped | Migration 0007; the applications actions, events, archive, purge, unsave | Step 7 | The application tests pass |
| T8.2 | Step 8 | #58 | v0.1 | scoped | Add application with uploads; content-addressed storage | T8.1 | The upload tests pass |
| T8.3 | Step 8 | #59 | v0.1 | scoped | Contacts, audience tags, the People stages, aging, referral candidates | T8.1 | The contact and aging tests pass |
| T8.4 | Step 8 | #60 | v0.1 | scoped | The draft prompt and playbooks carried per [Q-PROMPTS][q-prompts]; the `draft` operation; messages and templates | T8.3, step 6's T6.1 | The draft and message tests pass |
| T8.5 | Step 8 | #61 | v0.1 | scoped | The Applications screen, the card detail, Add application, Deleted applications | T8.1, T8.2 | Screenshots of every state, looked at, axe clean |
| T8.6 | Step 8 | #62 | v0.1 | scoped | The People screen, the composer, Settings, Networking, the drafts Apply with referral starts; 13 languages | T8.3, T8.4 | Screenshots of every state, looked at, axe clean |
| T8.7 | Step 8 | #63 | v0.1 | scoped | The live check | T8.5, T8.6; `ready-for-human` | The maintainer's comment on the issue |

### Step 9: The app drives the user's Chrome on a lane, streams it into the window, and survives every failure in the suite

Spec: [`specs/09-browser.md`][09browser].

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| T9.1 | Step 9 | #64 | v0.1 | scoped | [`talk.md`][talk] [Q-APPLY-PARALLEL][q-apply-parallel] and [Q-STACK][q-stack] answered | Step 8 | Both in Decided |
| T9.2 | Step 9 | #65 | v0.1 | scoped | `cdp`: the commands and helpers in [section 5.1][t9-s5.1], with unit tests against recorded protocol traffic | Step 8 | Unit tests pass |
| T9.3 | Step 9 | #66 | v0.1 | scoped | The host: profiles, contexts, lanes, deadlines, crash events, the reaper, coded errors, admission | T9.2 | F1, F2, F5, F6, F8, F9 pass |
| T9.4 | Step 9 | #67 | v0.1 | scoped | The launch: browser discovery, the user agent fix, coherent window geometry, the pipe and the Windows fallback | T9.2 | The [R9.3][R9.3] test passes on 3 OSes |
| T9.5 | Step 9 | #68 | v0.1 | scoped | `settle` with the fixture inbox | T9.3 | F3, F4 pass |
| T9.6 | Step 9 | #69 | v0.1 | scoped | The screencast, the view, take-over and input forwarding | T9.3 | The view tests pass; screenshots looked at |
| T9.7 | Step 9 | #70 | v0.1 | scoped | F7, F10, F11 and the idle budget in CI | T9.3 to T9.6 | All pass on macOS and Linux |
| T9.8 | Step 9 | #71 | v0.1 | scoped | Settings, Data's profile list, the missing-browser states; 13 languages | T9.6, T9.1 | Screenshots, axe clean |

### Step 10: With consent, the app reads ATS mail and ties each message to its application

Spec: [`specs/10-mail.md`][10mail].

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| T10.1 | Step 10 | #72 | v0.1 | scoped | Pick the OAuth, IMAP and MIME crates with their dependency notes; `crates/mail` connects to GreenMail in CI, and Google and Microsoft sign-in work | Step 9 | A CI test logs in and lists folders; the OAuth tests pass |
| T10.2 | Step 10 | #73 | v0.1 | scoped | Record 20 ATS mails from the maintainer's inbox (Workday activation, Greenhouse, Lever and Ashby receipts, rejections, interview invites, 1 offer, 3 non-English), with names, addresses and links replaced; committed as `fixtures/mail/*.eml` with provenance | T10.1; `ready-for-human` | Fixtures committed; a grep finds no real address |
| T10.3 | Step 10 | #74 | v0.1 | scoped | Migration 0008, the check with high-water marks, extraction, the kinds tables, the purge | T10.2 | The check, extraction and purge tests pass |
| T10.4 | Step 10 | #75 | v0.1 | scoped | Correlation, stage moves from mail, receipt settling | T10.3 | The correlation and settle tests pass |
| T10.5 | Step 10 | #76 | v0.1 | scoped | `wait_for_verification` | T10.3 | The wait test passes |
| T10.6 | Step 10 | #77 | v0.1 | scoped | LLM classification behind its switch; redaction | T10.3 | Their tests pass |
| T10.7 | Step 10 | #78 | v0.1 | scoped | Settings, Data, Mail, the consent screen, the card's mail section; 13 languages | T10.4 | Screenshots, axe clean |
| T10.8 | Step 10 | #79 | v0.1 | scoped | The live 30-day read on the maintainer's inbox | T10.7; `ready-for-human` | The maintainer's comment |
| T10.9 | Step 10 | #136 | v0.1 | scoped | Job alert mails as a source | T10.4 | The alert tests pass |
| D126 | Step 10 | #126 | v0.1 | scoped | Mail through Google OAuth, part of T10.1 | Step 9 | The OAuth tests pass |
| D127 | Step 10 | #127 | v0.1 | scoped | Mail through Microsoft Graph, part of T10.1 | Step 9 | The OAuth tests pass |
| B11 | Step 10 | None | v0.1 | added | Google's written answer on whether an app that keeps Gmail data on the device needs the yearly security assessment ([design.md 17.3][s17.3]) | The project's Google OAuth client | Before the Google verification request, in step 10 |

### Step 11: Autopilot fills and submits real applications, accounts and verification included

Spec: [`specs/11-applier.md`][11applier].

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| T11.1 | Step 11 | #80 | v0.1 | scoped | [`talk.md`][talk] [Q-REFERRAL-WAIT][q-referral-wait] answered | Step 10 | In Decided |
| T11.2 | Step 11 | #81 | v0.1 | scoped | Migration 0009; applicant details, `extract` (its prompt per [Q-PROMPTS][q-prompts]), the location rule | Step 10 | The applicant tests pass |
| T11.3 | Step 11 | #82 | v0.1 | scoped | `observe` with its provenance notes; `classify` | T11.2 | The classification tests pass |
| T11.4 | Step 11 | #83 | v0.1 | scoped | The 140 forms carried as fixtures; `rules.toml` carried; the code pass; `act` handlers with read-back | T11.3 | The 140-form gate at 135, the React test, the upload tests |
| T11.5 | Step 11 | #84 | v0.1 | scoped | The model pass with source checks, the replay engine for CI, the 2 passes and their order test | T11.4 | The 137 gate and the order test pass |
| T11.6 | Step 11 | #85 | v0.1 | scoped | The `apply` operation: liveness, documents, pages, clean fill, review mode, screenshots, resume after restart | T11.5 | The operation tests pass |
| T11.7 | Step 11 | #86 | v0.1 | scoped | Submit with settle and the 3-step verify read | T11.6 | The settle tests pass |
| T11.8 | Step 11 | #87 | v0.1 | scoped | The benchmark binary, run live; the reach table on the comparison sheet | T11.6; permission for live sites | `results.json` and the README committed |
| T11.9 | Step 11 | #88 | v0.1 | scoped | Accounts: the Workday driver, the ledger, verification through mail | T11.7 | The Workday fixture test passes |
| T11.10 | Step 11 | #89 | v0.1 | scoped | 1 live Workday tenant from posting URL to filled form with no human step, the ledger and the mailbox agreeing | T11.9; `ready-for-human` | Recorded on the issue |
| T11.11 | Step 11 | #90 | v0.1 | scoped | iCIMS, Oracle Recruiting Cloud, SuccessFactors, Taleo: each crossed once live and measured, then a driver and a fixture each | T11.10; `ready-for-human` | 4 fixture tests and 4 measurements |
| T11.12 | Step 11 | #91 | v0.1 | scoped | The CAPTCHA policy as ruled; the email draft | T11.1, T11.6 | Their tests pass |
| T11.13 | Step 11 | #92 | v0.1 | scoped | The tick's apply half, the autonomy rule, notifications, the runs panel | T11.7 | Their tests pass |
| T11.14 | Step 11 | #93 | v0.1 | scoped | Settings, Applying, the card's apply states, the runs panel, notifications; 13 languages | T11.13 | Screenshots, axe clean |
| T11.15 | Step 11 | #94 | v0.1 | scoped | The autopilot day on fixtures in nightly CI | T11.13 | Green nightly |
| T11.16 | Step 11 | #95 | v0.1 | scoped | Live proof: 1 real submitted application per family (6), then the live autopilot week | T11.14; `ready-for-human` | Each evidence chain recorded; the week's numbers on the comparison sheet |

### Step 12: An opted-in user finds people at a company and sends paced referral asks

Spec: [`specs/12-linkedin-plugin.md`][12linkedinplugin].

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| T12.1 | Step 12 | #96 | v0.1 | scoped | `crates/linkedin` behind its build feature, the message path, the `browser` path, both CI checks | Step 11 | The boundary tests pass |
| T12.3 | Step 12 | #98 | v0.1 | scoped | Migration 0010 and the core's actions | T12.1 | Dispatcher tests for each action |
| T12.4 | Step 12 | #99 | v0.1 | scoped | Crate: `session`, `voyager`, `human`, `pacing` with the pause rules, carried with provenance | T12.1 | The crate's unit tests pass |
| T12.5 | Step 12 | #100 | v0.1 | scoped | Crate: `company`, `discover` | T12.4 | Their fixture tests pass |
| T12.6 | Step 12 | #101 | v0.1 | scoped | Crate: `send` with settle; the core's messages wiring | T12.4 | The settle tests pass |
| T12.7 | Step 12 | #102 | v0.1 | scoped | Crate: `sync`, `jobs` (both tiers); the stale-contact archive | T12.4 | Their tests pass |
| T12.8 | Step 12 | #103 | v0.1 | scoped | The router; the banner; notifications | T12.6 | The router tests pass |
| T12.9 | Step 12 | #104 | v0.1 | scoped | Crate: `apply_link`, with step 11's Applier taking the link | T12.6 | The offsite-link test passes |
| T12.10 | Step 12 | #105 | v0.1 | scoped | Crate: Easy Apply on the 2 fill passes | T12.9 | The Easy Apply fixture test passes |
| T12.11 | Step 12 | #106 | v0.1 | scoped | The tick's outreach half and the autonomy rules | T12.6 | The tick tests pass |
| T12.12 | Step 12 | #107 | v0.1 | scoped | Settings, Networking, People's LinkedIn parts, Discover's LinkedIn source; 13 languages | T12.3 to T12.11 | Screenshots, axe clean |
| T12.13 | Step 12 | #108 | v0.1 | scoped | The live runs | T12.12; `ready-for-human` | Each run recorded on its issue |

### Step 13: Casey runs any UI action and drives the browser, inside the user's autonomy settings

Spec: [`specs/13-chat-agent.md`][13chatagent].

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| T13.1 | Step 13 | #109 | v0.1 | scoped | [`talk.md`][talk] [Q-VOICE][q-voice] answered, and Q-RESEARCH answered on 2026-12-22; the chat prompt carried per [Q-PROMPTS][q-prompts] | Step 12 | In Decided |
| T13.2 | Step 13 | #110 | v0.1 | scoped | Migration 0011; the agent flags on every action; the loop with the fake engine | T13.1 | The loop and tool-list tests pass |
| T13.3 | Step 13 | #111 | v0.1 | scoped | Plan cards, confirmation cards, the autonomy path | T13.2 | Their tests pass |
| T13.4 | Step 13 | #112 | v0.1 | scoped | The browser tools and their OK rules | T13.2 | Their tests pass |
| T13.5 | Step 13 | #113 | v0.1 | scoped | The Casey bubble, window, chat list, cards, nudges; 13 languages | T13.3, T13.4 | Screenshots, axe clean |
| T13.7 | Step 13 | #115 | v0.1 | scoped | The live turn | T13.5; `ready-for-human` | Recorded on the issue |

### Step 14: The phone shows new jobs as cards; swipes sync back over the LAN

Spec: [`specs/14-mobile.md`][14mobile].

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| T14.1 | Step 14 | #116 | v0.1 | scoped | [`talk.md`][talk] [Q-MOBILE-SYNC][q-mobile-sync] answered | Step 13 | In Decided |
| T14.2 | Step 14 | #117 | v0.1 | scoped | `crates/companion_protocol` (MIT) | T14.1 | Types compile in both licences' builds |
| T14.3 | Step 14 | #118 | v0.1 | scoped | `crates/companion`: listener, certificate, mDNS, pairing, sync; migration 0012 | T14.2 | The desktop tests pass |
| T14.4 | Step 14 | #119 | v0.1 | scoped | Settings, Data's Phone companion; 13 languages | T14.3 | Screenshots, axe clean |
| T14.5 | Step 14 | #120 | v0.1 | scoped | The phone app in `findsyoujobs-mobile`: pairing, deck, offline queue, report, demo mode | T14.2 | The mobile tests pass on both simulators |
| T14.6 | Step 14 | #121 | v0.1 | scoped | TestFlight and an APK on the release host | T14.5; `ready-for-human` (Apple and Google accounts) | Installable builds |
| T14.7 | Step 14 | #122 | v0.1 | scoped | The live sync on the maintainer's phone; the "Deferred:" issues for the old app design's other parts (#128 to #132) updated with what the live use found | T14.6; `ready-for-human` | Recorded; #128 to #132 current |
| T14.8 | Step 14 | #137 | v0.1.1 | scoped | Sync through our end to end encrypted relay, on both the desktop and the phone ([R14.14][r14-14-task]). Until 2026-12-22 this row said "Sync through a Google Drive folder" | T14.3, T14.5 | The relay tests pass; a live sync away from home is recorded |
| D128 | Step 14 | #128 | Not set | added | phone companion, settings sync both ways | See the issue | See the issue |
| D129 | Step 14 | #129 | Not set | added | phone companion, swipe up to seek a referral | See the issue | See the issue |
| D130 | Step 14 | #130 | Not set | added | phone companion, undo a keep after generation started | See the issue | See the issue |
| D131 | Step 14 | #131 | Not set | added | phone companion, push notifications | See the issue | See the issue |
| D132 | Step 14 | #132 | Not set | added | phone companion, apply on swipe | See the issue | See the issue |

## v0.2

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| B4 | v0.2 | None | v0.2 | added | Support for every Chromium browser: Edge, Brave, Arc, Opera, Vivaldi ([design.md 11.3][s11.3]) | Step 9, the browser driver | v0.1 ships |
| B5 | v0.2 | None | v0.2 | added | The candidate's default browser as the app's browser, and a wait for a Chrome install when the default isn't Chromium ([design.md 11.3][s11.3]) | B4 | B4 is done |
| B6 | v0.1.1 | None | v0.1.1 | added | Workspaces: 1 per job search, up to 5, each with its own sources and settings. Create, clone, switch like a change of signed-in user, delete, and 1 limit ledger per outside account ([design.md 13.3][s13.3]) | v0.1 ships | v0.1 ships |
| B20 | v0.1.1 | SRI-25 | v0.1.1 | added | Hover a tailored resume line to see the master line it came from ([R7.24][R7.24]) | Step 7 | v0.1.0 ships |
| B8 | v0.2 | None | v0.2 | added | A cookieless Apify actor for LinkedIn job discovery ([design.md 4.3][s4.3]) | Step 12 | v0.1 ships |
| B9 | v0.1.1 | None | v0.1.1 | done in design | Phone sync away from home goes through our relay in v0.1.1, with no account (T14.8). This row said "An optional account server for phone sync, for paid users" in v0.2 ([design.md 13.2][s13.2]) | Step 14 | T14.8 is done |
| B10 | v0.2 | None | v0.2 | added | The LinkedIn crate moved to its own public repo, as a separate signed program, with the plugin host, its signature check and its signed releases (issue #97), and the app's code made public, in the old repo or a new one, with no LinkedIn code or name ([design.md 19.4][s19.4]) | Step 12 | v0.1 ships, or a takedown notice reaches the repo or the download files, whichever comes first |
| B17 | v0.1.1 | None | v0.1.1 | added | 1 click per board, or Casey, applies to every job above a set bar, with no scraping first and the app's documents, and each application lands in the tracker ([design.md 13.4][s13.4]) | [X33][x33] with the maintainer's go, then [Q-BOARD-AGENT][q-board-agent] | v0.1 ships |
| B7 | v0.2 | #114 | v0.2 | added | Voice input for Casey, with the per-OS on-device check ([design.md 18][s18], [Q-VOICE][q-voice]) | Step 13 | v0.1 ships |
| B19 | v0.2 | None | v0.2 | added | Typing into more than 1 form at once: rerun [X31][x31] and [X32][x32] on real forms after v0.1's live testing, and ship it only if no site reads it ([design.md 8.5][s8.5]) | v0.1's live Applier testing | v0.1 ships |
| B18 | v0.2 | None | v0.2 | added | Shared limits, opt-in: each install sends its limit observations with no name, email, IP, employer or job, and each release ships default caps from all of them ([design.md 7.9][s7.9]) | A server of ours, an opt-in setting | v0.1 ships |

## v0.3

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| B1 | v0.3 | None | v0.3 | added | An opt-in scheduled wake: a setting asks once for the admin password, and a root helper wakes the computer for scheduled work ([design.md 10.4][s10.4] item 4) | B2 | B2 shows that a scheduled wake runs work on a laptop |
| B13 | v0.3 | None | v0.3 | added | Shared appliers: anonymized, opt-in fill logs to a server of ours, and appliers every app downloads ([design.md 18][s18]) | A server, an anonymizer with its test | v0.2 ships |
| B15 | v0.1.1 | None | v0.1.1 | added | The MCP door, local only: the app offers its actions as MCP tools for the candidate's own agent, through the 1 dispatcher. It starts with a 1-hour prototype of `list_jobs` in Claude Desktop and ChatGPT Desktop ([design.md 10.3][s10.3], maintainer, 2026-12-20) | Step 13 | v0.1.0 ships |
| B16 | v0.3 | None | v0.3 | added | Agent skills: the candidate's own workflow, written as an Agent Skill that calls the MCP tools ([design.md 10.3][s10.3]) | B15 | B15 is done |

## No version set

| ID | Parent | Issue | Version | Status | Task | Depends on | Done check |
|---|---|---|---|---|---|---|---|
| B12 | Not set | None | Not set | added | [X11][x11]: LinkedIn signed in over a VPN ([design.md 17.3][s17.3]) | The maintainer | The maintainer asks for it |

The wishes with no version are in [`dream.md`][dream]. They are not tasks yet.

<!-- link targets -->
[01skeleton]: ../specs/01-skeleton.md
[02storeandrunner]: ../specs/02-store-and-runner.md
[03llm]: ../specs/03-llm.md
[04onboarding]: ../specs/04-onboarding.md
[05discovery]: ../specs/05-discovery.md
[06scoring]: ../specs/06-scoring.md
[07tailoring]: ../specs/07-tailoring.md
[08tracker]: ../specs/08-tracker.md
[09browser]: ../specs/09-browser.md
[10mail]: ../specs/10-mail.md
[11applier]: ../specs/11-applier.md
[12linkedinplugin]: ../specs/12-linkedin-plugin.md
[13chatagent]: ../specs/13-chat-agent.md
[14mobile]: ../specs/14-mobile.md
[R1.11]: ../specs/01-skeleton.md#r1-11
[R5.26]: ../specs/05-discovery.md#r5-26
[R2.28]: ../specs/02-store-and-runner.md#r2-28
[R2.30]: ../specs/02-store-and-runner.md#r2-30
[R2.31]: ../specs/02-store-and-runner.md#r2-31
[R2.34]: ../specs/02-store-and-runner.md#r2-34
[x31]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-parallel-apply/README.md
[x32]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-parallel-apply/README.md#x32-what-a-page-can-see-of-10-tabs-at-once
[s8.5]: design/browser-and-safety.md#85-many-forms-at-once-in-1-profile
[R1.15]: ../specs/01-skeleton.md#r1-15
[R1.2]: ../specs/01-skeleton.md#r1-2
[R1.4]: ../specs/01-skeleton.md#r1-4
[R1.8]: ../specs/01-skeleton.md#r1-8
[R9.3]: ../specs/09-browser.md#r9-3
[dream]: dream.md
[q-apply-parallel]: design/README.md#18-decisions-made
[q-board-agent]: design/README.md#21-open-questions
[q-mobile-sync]: design/README.md#18-decisions-made
[q-prompts]: design/README.md#18-decisions-made
[q-referral-wait]: design/README.md#18-decisions-made
[q-stack]: design/README.md#21-open-questions
[q-voice]: design/README.md#18-decisions-made
[s10.3]: design/product-and-build.md#103-the-candidates-own-key-subscription-agent-and-workflow
[s10.4]: design/product-and-build.md#104-when-the-computer-sleeps
[s11.3]: design/product-and-build.md#113-chrome-its-version-and-its-updates
[s13.2]: design/product-and-build.md#132-the-phone-companion
[s13.3]: design/product-and-build.md#133-workspaces-in-v011
[s13.4]: design/product-and-build.md#134-casey-on-any-job-board-with-a-general-browser-loop
[s17.3]: design/evidence.md#173-tests-not-run-and-what-each-needs
[s18]: design/README.md#18-decisions-made
[s19.2]: design/product-and-build.md#192-budgets-and-the-done-bar
[s7.9]: design/browser-and-safety.md#79-limits-learned-respected-and-shared
[s19.4]: design/product-and-build.md#194-the-linkedin-module
[s4.3]: design/finding-jobs.md#43-linkedin-as-a-source
[scoring]: ../../../finds-you-jobs/docs/internal/scoring.md
[t1-s5.7]: ../specs/01-skeleton.md#57-ci
[t1-s6]: ../specs/01-skeleton.md#6-tests
[t2-s6]: ../specs/02-store-and-runner.md#6-tests
[t3-s6]: ../specs/03-llm.md#6-tests
[t9-s5.1]: ../specs/09-browser.md#51-cdp-additions
[talk]: ../talk.md
[ui]: ../specs/ui.md
[x11]: design/evidence.md#141-the-experiments
[x33]: design/product-and-build.md#134-casey-on-any-job-board-with-a-general-browser-loop
[R5.38]: ../specs/05-discovery.md#r5-38
[R7.24]: ../specs/07-tailoring.md#r7-24
[r14-14-task]: ../specs/14-mobile.md#r14-14
[r7-25-spec]: ../specs/07-tailoring.md#r7-25
