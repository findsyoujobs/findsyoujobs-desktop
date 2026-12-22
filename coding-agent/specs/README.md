# Specs: the build, 1 step at a time

The build runs as 14 steps ([design section 20][s20]). Each step has 1 spec here. The specs are drafts written for plan "Tauri + React + Rust" ([design section 11.6][plans]). No plan is chosen, so each spec is grilled again when its step starts, and its crate, event and file names change with the plan. A spec says what the step ships, what the old app teaches about it, the requirements, the design, the tests that prove it, and the task list. Each task becomes 1 issue on the task board ([`AGENTS.md`][agents], "The task board").

| Step | Spec | Ends with something a user can run |
|---|---|---|
| 1 | [`01-skeleton.md`][01skeleton] | A signed app opens a window with the sidebar, the theme, the language picker and an update check |
| 2 | [`02-store-and-runner.md`][02storeandrunner] | Settings and secrets persist; queued work survives a crash and shows its progress; export and import work; the risk view lists every signal |
| 3 | [`03-llm.md`][03llm] | The user connects an LLM, tests it, and sees every call's cost on the Usage screen |
| 4 | [`04-onboarding.md`][04onboarding] | A new user imports a resume and sets titles, places, salary and remote preference |
| 5 | [`05-discovery.md`][05discovery] | Scheduled scans fill the Discover screen from 19 public sources, without duplicates |
| 6 | [`06-scoring.md`][06scoring] | Every job on the Discover screen carries a score, its reasons and its gaps |
| 7 | [`07-tailoring.md`][07tailoring] | Applying to a job writes a tailored resume and a cover letter, edited in 1 preview and exported to PDF |
| 8 | [`08-tracker.md`][08tracker] | The Applications screen tracks every card, with notes, history and referral drafts |
| 9 | [`09-browser.md`][09browser] | The app drives the user's Chrome on a lane, streams it into the window, and survives every failure in the suite |
| 10 | [`10-mail.md`][10mail] | With consent, the app reads ATS mail, ties each message to its application, moves its stage, and reads job alerts |
| 11 | [`11-applier.md`][11applier] | Autopilot fills and submits real applications, accounts and verification included |
| 12 | [`12-linkedin-plugin.md`][12linkedinplugin] | An opted-in user finds people at a company and sends paced referral asks |
| 13 | [`13-chat-agent.md`][13chatagent] | Casey runs any UI action and drives the browser, inside the user's autonomy settings |
| 14 | [`14-mobile.md`][14mobile] | The phone shows new jobs as cards; swipes sync back over the same Wi-Fi or through our end to end encrypted relay, in v0.1.1 |

A step starts when the step before it passes its exit check. Inside a step, tasks run in the order of their "Depends on" column.

## How a spec is shaped

Every spec has these sections, in this order. A section that has nothing to say for a step says so in 1 line.

1. **Outcome.** What the user can do when the step is done, and what it unblocks.
2. **Scope.** In, and out. "Out" names the step that owns each item, or the deferred issue.
3. **What the old app teaches.** The files and docs to read in `~/dev/finds-you-jobs`, what each one holds, and the defects never to copy. Its tests are sorted per [`AGENTS.md`][agents] rule 7.
4. **Requirements.** Numbered `R<step>.<n>`. Each carries its label (Constraint, Requirement or Decision) and, when it isn't new, its source. Written as "When X, the app does Y" where a condition exists.
5. **Design.** Crates and files, types, SQL, actions, events, UI. Enough that 2 agents would build the same thing.
6. **Tests.** Each test names the requirement it proves. Unit, integration, end-to-end (Playwright, with screenshots), failure tests, live proof.
7. **Tasks.** Numbered `T<step>.<n>`: the outcome, what it depends on, and its done check. 1 task fits 1 agent session.
8. **Exit check.** The list that closes the step.

## Conventions every spec uses

- **Action.** 1 async function in `core`, called through the dispatcher ([design section 19.1][s19.1]). Named `area.verb` (`jobs.apply`, `scan.run`). Each declares its input and output types, its cost class and its reversibility ([design section 13.1][chatagent-1]).
- **Event.** A message from the core to the UI, named `area.happened` (`operation.progress`). Carried by Tauri events, and by the dev bridge's event stream in tests.
- **Operation.** A row in `operations` for any work that takes more than a moment, calls a network, or spends money ([`02-store-and-runner.md`][02storeandrunner]).
- **Error code.** Every failure that reaches the UI is a code with an i18n string in all 13 languages. A raw error string never reaches a screen.
- **Migration.** A numbered `.sql` file under `crates/store/migrations/`, applied in order, tracked by `PRAGMA user_version`. Never edited after it merges.
- **Fixture.** Recorded input under `fixtures/<area>/`, with a `PROVENANCE.md` line naming where it came from and when.
- **The old app** is "the old app", at `~/dev/finds-you-jobs`. A path like `sidecar/app/runner/policy.py` is a path there. Its decisions are cited as "old app D53" (its [`docs/internal/talk.md`][talk], Decided).

## Board labels

The triage labels and their meanings are in [`agents/triage-labels.md`](../agents/triage-labels.md). These are the ones the specs name:

| Label | Meaning |
|---|---|
| `step-01` to `step-14` | The build step |
| `spike` | Measures something before the code that depends on it |
| `ready-for-human` | Needs the maintainer's hands (a secret, an account, a live run on their accounts) |
| `needs-info` | Waits on a [`talk.md`][talk] Open item, named in the issue |
| `v0.2`, `v0.3` | Out of v0.1. A deferred task's title starts with "Deferred:", and its body names the trigger that brings it back |

## Capability inventory

Every capability the old app has, sorted. The count it was sorted from (Fact, read 2026-10-17 at `b8d05a4`): 122 API routes in `sidecar/app/api/`, 17 operation kinds in `sidecar/app/registry/operations.py` `default_operation_registry`, and 57 screen and modal files in `frontend/src/surfaces/` and `popups/`. **Keep** means the same user outcome, rebuilt. **Redesign** means the outcome stays and the way changes. **Replace** means another mechanism does the job. **Defer** means an issue titled "Deferred: ..." that names its trigger. **Delete** means it goes, with the reason.

| Capability | Disposition | Step | Python source |
|---|---|---|---|
| Sidecar spawn, handshake, health poll, watchdog, shutdown | Delete: 1 process has nothing to supervise | 1 | `src-tauri/src/sidecar.rs`, `sidecar/app/lifecycle.py`, `watchdog.py` |
| Loopback HTTP API and its token | Replace: Tauri commands through the dispatcher | 1 | `sidecar/app/api/`, `auth.py` |
| Single-instance guard | Keep | 1 | `tauri-plugin-single-instance` in `src-tauri/Cargo.toml` |
| Opening an external URL safely | Keep | 1 | `open_external` in `src-tauri/src/lib.rs` |
| Update check | Redesign: the signed updater, with consent | 1 | `frontend/src/shell/updater.ts` |
| Theme (light, dark, system) and language picker | Keep | 1 | `frontend/src/shell/theme.ts`, `LanguageSelect.tsx` |
| Dev seeding routes and the Dev surface | Replace: the dev bridge and fixtures | 1 | `/api/dev/*`, `frontend/src/surfaces/Dev.tsx` |
| Durable operation queue, lanes, priorities, cancel, retry | Keep | 2 | `sidecar/app/runner/`, `registry/operations.py` |
| Scheduler and schedules | Keep | 2 | `sidecar/app/scheduler/`, `seed.py` |
| Degraded boot after 3 bad runs, the banner, scheduler resume | Keep | 2 | Old app D27, D40; `DegradedBootBanner.tsx` |
| Secrets sealed with Fernet in SQLite | Replace: the OS keychain | 2 | `sidecar/app/security.py` |
| Settings store (`user_preferences`, `ui_state`) | Redesign: real columns for what's queried | 2 | `sidecar/app/db/models.py` |
| Flight recorder (spans per operation) | Keep: local tracing | 2 | `sidecar/app/observability/` |
| OTLP export to the user's endpoint | Defer: no row in "What ships"; trigger: a user asks to ship traces to their own collector | 2 | `observability/setup.py` |
| Event-loop lag monitor | Delete: a Python event-loop problem | 2 | `observability/loop_lag.py` |
| HTTP engines, CLI engines, routing per kind, model picker | Keep | 3 | `sidecar/app/registry/engines*.py`, `engine_config.py` |
| Circuit breaker per provider | Keep | 3 | `sidecar/app/runner/circuit.py` |
| Prompt overrides with a test run | Keep | 3 | `prompt_overrides.py`, `PromptTuningModal.tsx` |
| Cost ledger and cost totals | Keep | 3 | `operations.usage`, `/api/cost/totals` |
| Usage screen (spend, analytics, discovery report) | Redesign: the new Usage screen | 3, 5 | `frontend/src/surfaces/Analytics.tsx` |
| Resume import (PDF, DOCX, ODT, RTF, Pages) | Keep | 4 | `sidecar/app/doc_extract.py`, `pdf_markdown.py` |
| Resume check (a flat upload warns) | Keep | 4 | `sidecar/app/resume_check.py` |
| Application profile extraction | Keep | 4 | `extract` operation, `master_profiles.application_profile` |
| Place picker (GeoNames) and title picker (O*NET) | Keep | 4 | `sidecar/modules/geo/`, `titles/`; [`place-picker.md`][placepicker] |
| 19 public sources and the portals registry | Keep | 5 | `sidecar/modules/scraper/` |
| Follow a company | Keep | 5 | [`watch-company.md`][watchcompany], `/api/discovery/watchlist` |
| Search-source keys (Brave, Apify) | Keep | 5 | `/api/discovery/credentials` |
| Dedupe by URL, text hash and fingerprint; the duplicate prompt | Keep | 5 | `scraper/canonical.py`, `fingerprint.py`, `job_duplicates` |
| Add a job by link or by pasted text | Keep | 5 | [`url-less-jobs.md`][urllessjobs], `/api/jobs/preview`, `/api/jobs` |
| Trust flags | Keep | 5 | `scraper/quality.py` |
| Trash, tombstones, expiry | Keep | 5 | `cleanup_trash` operation |
| Liveness checks | Keep | 5 | `registry/liveness.py`, `scraper/liveness.py` |
| LLM, Jev and keyword scoring; factors; weights; precedence; stale mark | Keep | 6 | `sidecar/modules/scorer/`, [`score-storage.md`][scorestorage] |
| "Explain this one" and the explain cost | Keep | 6 | `/api/jobs/{id}/explain`, `/api/scoring/explain-cost` |
| Laya scoring | Defer: failed its gate ([`scoring.md` section 3][scoring-3]); trigger: L1 passes | 6 | [`scoring.md`][scoring] |
| Tailored resume and cover letter, guidance, regenerate | Keep, without the approve step | 7 | `sidecar/modules/tailorer/`, `coverletterer/` |
| WYSIWYG resume editor | Keep | 7 | `MarkdownEditor.tsx`, `mdHtml.ts` |
| PDF export | Keep, on our CDP client | 7 | `registry/pdf.py` |
| Applications screen, priority, intent, notes, activity, archive | Keep | 8 | `Tracker.tsx`, `applications`, `application_events` |
| Manual application with uploaded documents | Keep | 8 | `/api/applications/manual`, `documents` |
| Contacts and referral drafts | Keep | 8 | `networker/`, `/api/contacts`, `draft` |
| Browser host, lanes, deadlines, screencast view | Redesign: our CDP client | 9 | `sidecar/app/browser/`, `BrowserSurface.tsx` |
| Chromium download through Playwright | Replace: the user's installed browser ([`talk.md`][talk] [Q-STACK][q-stack]) | 9 | `/api/system/install-browser`, `BrowserDownload.tsx` |
| Mail reading | Keep, new in product | 10 | [`mail-access.md`][mailaccess], `tools/inbox.py` |
| The Applier: fill, review, submit, attest, run history | Redesign: the 2 fill passes, accounts, mail, CAPTCHA policy | 11 | `sidecar/packages/jobapplier/`, `registry/apply_op.py` |
| Applicant details and work authorization | Keep | 11 | `ApplicantDetails.tsx`, old app D57, D58, D66 |
| Autopilot switches and the 30-minute tick | Keep | 11, 12 | `registry/autonomy.py`, `autopilot_op.py` |
| Notifications | Keep, new in product | 11 | Old app backlog S-C75 |
| LinkedIn login, caps, risk, search, discover, send, contact sync, view page | Redesign: the signed plugin | 12 | `sidecar/packages/referral_outreach/`, `registry/linkedin_op.py` |
| Company resolution cache | Keep | 12 | `company_resolutions`, `registry/company_anchor.py` |
| Exception router | Keep | 12 | `registry/exception_router.py` |
| Chat agent, its cards and browser tools | Redesign: dispatcher actions as tools | 13 | `sidecar/app/chat/`, `api/browser_tools.py` |
| Mobile companion | Keep, new in product | 14 | [`mobile-companion.md`][mobilecompanion], the old `finds-you-jobs-mobile` repo, now `findsyoujobs-mobile` |

<!-- link targets -->
[01skeleton]: 01-skeleton.md
[02storeandrunner]: 02-store-and-runner.md
[03llm]: 03-llm.md
[04onboarding]: 04-onboarding.md
[05discovery]: 05-discovery.md
[06scoring]: 06-scoring.md
[07tailoring]: 07-tailoring.md
[08tracker]: 08-tracker.md
[09browser]: 09-browser.md
[10mail]: 10-mail.md
[11applier]: 11-applier.md
[12linkedinplugin]: 12-linkedin-plugin.md
[13chatagent]: 13-chat-agent.md
[14mobile]: 14-mobile.md
[agents]: ../AGENTS.md
[chatagent-1]: ../docs/design/product-and-build.md#131-casey-the-chat-agent
[mailaccess]: ../../../finds-you-jobs/docs/internal/mail-access.md
[mobilecompanion]: ../../../finds-you-jobs/docs/internal/mobile-companion.md
[placepicker]: ../../../finds-you-jobs/docs/internal/place-picker.md
[q-stack]: ../docs/design/README.md#21-open-questions
[plans]: ../docs/design/product-and-build.md#116-the-plans
[s19.1]: ../docs/design/product-and-build.md#191-rules-that-hold-under-any-architecture
[s20]: ../docs/design/README.md#20-the-build-order
[scorestorage]: ../../../finds-you-jobs/docs/internal/score-storage.md
[scoring]: ../../../finds-you-jobs/docs/internal/scoring.md
[scoring-3]: ../../../finds-you-jobs/docs/internal/scoring.md#3-what-the-bench-measured
[talk]: ../talk.md
[urllessjobs]: ../../../finds-you-jobs/docs/internal/url-less-jobs.md
[watchcompany]: ../../../finds-you-jobs/docs/internal/watch-company.md
