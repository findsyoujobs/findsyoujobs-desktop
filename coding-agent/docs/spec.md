# Later work with no issue yet

Linear, team SRI, is the permanent home of tasks ([build flow][build-flow]). Each build step's tasks are the `T` rows of its spec in [`specs/`][specs]. This file lists only later work that has no Linear issue yet. A row leaves this file when its issue exists.

## How the list is used

1. At session start, the coordinator runs `grep '^| [BD]' coding-agent/docs/spec.md` and checks each row's due event.
2. If a row is due, the coordinator opens 1 Linear issue for it and deletes the row.
3. If an agent finds new later work, it adds a row in the same pass, with its source.
4. A row never holds a question. Questions go in [design section 21][s21].

`B` is later work with no issue yet. `D` is a task deferred from the earlier task list, with no Linear issue yet. The "Due when" column names the event that makes the row due.

## v0.1.0

| ID | Step | Task | Depends on | Due when |
|---|---|---|---|---|
| B14 | 1 | Mutation testing in CI: cargo-mutants for Rust, StrykerJS for TypeScript ([design section 19.2][s19.2]) | Product code | Step 1's first Rust or TypeScript file |
| B2 | 2 | The laptop sleep test: the idle-sleep block and a scheduled wake, with the lid open and closed ([design section 17.3][s17.3]) | A MacBook | A MacBook is on hand |
| B3 | 2 | The idle-sleep block on Windows (`SetThreadExecutionState`) and Linux (`systemd-inhibit`), measured ([design section 10.4][s10.4]) | The Windows and Linux builds | Step 2 starts on those OSes |
| D126 | 10 | Mail through Google OAuth, part of T10.1 of [spec 10][10mail] | Step 9 | Step 10 starts |
| D127 | 10 | Mail through Microsoft Graph, part of T10.1 of [spec 10][10mail] | Step 9 | Step 10 starts |
| B11 | 10 | Google's written answer on whether an app that keeps Gmail data on the device needs the yearly security assessment ([design section 17.3][s17.3]) | The project's Google OAuth client | Before the Google verification request, in step 10 |

## v0.1.1

| ID | Task | Depends on | Due when |
|---|---|---|---|
| B6 | Workspaces: 1 per job search, up to 5, each with its own sources and settings. Create, clone, switch like a change of signed-in user, delete, and 1 limit ledger per outside account ([design section 13.3][s13.3]) | v0.1.0 ships | v0.1.0 ships |
| B17 | 1 click per board, or Casey, applies to every job above a set bar, with no scraping first and the app's documents, and each application lands in the tracker ([design section 13.4][s13.4]) | [X33][x33] with the maintainer's go, then [Q-BOARD-AGENT][q-board-agent] | v0.1.0 ships |
| B15 | The MCP door, local only: the app offers its actions as MCP tools for the candidate's own agent, through the 1 dispatcher. It starts with a 1-hour prototype of `list_jobs` in Claude Desktop and ChatGPT Desktop ([design section 10.3][s10.3], maintainer, 2026-12-20) | Step 13 | v0.1.0 ships |

## v0.2

| ID | Task | Depends on | Due when |
|---|---|---|---|
| B4 | Support for every Chromium browser: Edge, Brave, Arc, Opera, Vivaldi ([design section 11.3][s11.3]) | Step 9, the browser driver | v0.1 ships |
| B5 | The candidate's default browser as the app's browser, and a wait for a Chrome install when the default isn't Chromium ([design section 11.3][s11.3]) | B4 | B4 is done |
| B8 | A cookieless Apify actor for LinkedIn job discovery ([design section 4.3][s4.3]) | Step 12 | v0.1 ships |
| B10 | The LinkedIn crate moved to its own public repo, as a separate signed program, with the plugin host, its signature check and its signed releases, and the app's code made public, in the old repo or a new one, with no LinkedIn code or name ([design section 19.4][s19.4]) | Step 12 | v0.1 ships, or a takedown notice reaches the repo or the download files, whichever comes first |
| B7 | Voice input for Casey, with the per-OS on-device check ([Q-VOICE][s18] in design section 18) | Step 13 | v0.1 ships |
| B19 | Typing into more than 1 form at once: rerun [X31][x31] and [X32][x32] on real forms after v0.1's live testing, and ship it only if no site reads it ([design section 8.5][s8.5]) | v0.1's live Applier testing | v0.1 ships |
| B18 | Shared limits, opt-in: each install sends its limit observations with no name, email, IP, employer or job, and each release ships default caps from all of them ([design section 7.9][s7.9]) | A server of ours, an opt-in setting | v0.1 ships |

## v0.3

| ID | Task | Depends on | Due when |
|---|---|---|---|
| B1 | An opt-in scheduled wake: a setting asks once for the admin password, and a root helper wakes the computer for scheduled work ([design section 10.4][s10.4] item 4) | B2 | B2 shows that a scheduled wake runs work on a laptop |
| B13 | Shared appliers: anonymized, opt-in fill logs to a server of ours, and appliers every app downloads ([design section 18][s18]) | A server, an anonymizer with its test | v0.2 ships |
| B16 | Agent skills: the candidate's own workflow, written as an Agent Skill that calls the MCP tools ([design section 10.3][s10.3]) | B15 | B15 is done |

## No version set

| ID | Step | Task | Depends on | Due when |
|---|---|---|---|---|
| D124 | 2 | Export traces to the user's own OTLP collector (Linear SRI-11) | Step 2 | A user asks to send traces to their own collector |
| D125 | 3 | Prune the `llm_calls` ledger ([spec 03 section 5.3][03llm-5.3]) | Step 3 | Any install's ledger passes 1 million rows |
| D123 | 6 | Laya scoring as a downloadable pack ([spec 06][06scoring]) | Step 6 | Trigger L1 of spec 06 |
| D128 | 14 | Phone companion: settings sync both ways | Step 14 | A user asks for it after using the deck |
| D129 | 14 | Phone companion: swipe up to seek a referral | Step 14 | A user asks for it after using the deck |
| D130 | 14 | Phone companion: undo a keep after generation started | Step 14 | A user asks for it after using the deck |
| D131 | 14 | Phone companion: push notifications | Step 14 | A user asks for it after using the deck |
| D132 | 14 | Phone companion: apply on swipe | Step 14 | A user asks for it after using the deck |
| B12 | None | [X11][x11]: LinkedIn signed in over a VPN ([design section 17.3][s17.3]) | The maintainer | The maintainer asks for it |

The wishes with no version are in [`dream.md`][dream]. They are not tasks yet.

<!-- link targets -->
[build-flow]: ../agents/build-flow.md
[specs]: ../specs/README.md
[10mail]: ../specs/10-mail.md
[06scoring]: ../specs/06-scoring.md
[03llm-5.3]: ../specs/03-llm.md#53-migration-0002
[x31]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-parallel-apply/README.md
[x32]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-parallel-apply/README.md#x32-what-a-page-can-see-of-10-tabs-at-once
[s8.5]: design/browser-and-safety.md#85-many-forms-at-once-in-1-profile
[dream]: dream.md
[q-board-agent]: design/README.md#21-open-questions
[s21]: design/README.md#21-open-questions
[s10.3]: design/product-and-build.md#103-the-candidates-own-key-subscription-agent-and-workflow
[s10.4]: design/product-and-build.md#104-when-the-computer-sleeps
[s11.3]: design/product-and-build.md#113-chrome-its-version-and-its-updates
[s13.3]: design/product-and-build.md#133-workspaces-in-v011
[s13.4]: design/product-and-build.md#134-casey-on-any-job-board-with-a-general-browser-loop
[s17.3]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#173-tests-not-run-and-what-each-needs
[s18]: design/README.md#18-decisions-made
[s19.2]: design/product-and-build.md#192-budgets-and-the-done-bar
[s7.9]: design/browser-and-safety.md#79-limits-learned-respected-and-shared
[s19.4]: design/product-and-build.md#194-the-linkedin-module
[s4.3]: design/finding-jobs.md#43-linkedin-as-a-source
[x11]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#141-the-experiments
[x33]: design/product-and-build.md#134-casey-on-any-job-board-with-a-general-browser-loop
