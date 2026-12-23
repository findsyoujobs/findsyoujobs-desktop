# Specs: the build, 1 step at a time

The build runs as 16 steps ([design section 20][s20]). Steps 1 to 13 are v0.1.0, and steps 14 to 16 are v0.1.1. Steps 1 to 14 each have 1 spec here, and steps 15 and 16 have none yet. The specs build the stack of [ADR 0001][adr1]: a Rust core in a Tauri 2 app, driving headless Chrome over CDP. A spec says what the step ships, what the old app teaches about it, the requirements, the design, the tests that prove it, and the task list. When a step starts, the coordinator writes its plan from the spec, and each pull request in the plan becomes 1 Linear issue ([build flow][build-flow]).

| Step | Spec | Ends with something a user can run |
|---|---|---|
| 1 | [`01-skeleton.md`][01skeleton] | A signed app opens a window with the sidebar, the theme, the language picker and an update check |
| 2 | [`02-store-and-runner.md`][02storeandrunner] | Settings and secrets persist. Queued work survives a crash and shows its progress. Export and import work, and the risk view lists every signal |
| 3 | [`03-llm.md`][03llm] | The user connects an LLM, tests it, and sees every call's cost on the Usage screen |
| 4 | [`04-onboarding.md`][04onboarding] | A new user imports a resume and sets titles, places, salary and remote preference |
| 5 | [`05-discovery.md`][05discovery] | Scheduled scans fill the Discover screen from public sources, without duplicates |
| 6 | [`06-scoring.md`][06scoring] | Every job on the Discover screen carries a score, its reasons and its gaps |
| 7 | [`07-tailoring.md`][07tailoring] | Applying to a job writes a tailored resume, and a cover letter when the form requires one, edited in 1 preview and exported to PDF |
| 8 | [`08-tracker.md`][08tracker] | The Applications screen tracks every card, with notes, history and referral drafts |
| 9 | [`09-browser.md`][09browser] | The app drives headless Chrome on its own profile, on a lane, streams it into the window, and survives every failure in the suite |
| 10 | [`10-mail.md`][10mail] | With consent, the app reads ATS mail, ties each message to its application, moves its stage, and reads job alerts |
| 11 | [`11-applier.md`][11applier] | Autopilot fills and submits real applications, accounts and verification included |
| 12 | [`12-linkedin-plugin.md`][12linkedinplugin] | An opted-in user finds people at a company and sends paced referral asks |
| 13 | [`13-chat-agent.md`][13chatagent] | Casey runs any UI action and drives the browser, inside the user's autonomy settings |
| 14 | [`14-mobile.md`][14mobile] | The phone shows new jobs as cards. Swipes sync back over the same Wi-Fi or through our end to end encrypted relay, in v0.1.1 |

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
- **The old app** is "the old app", at `~/dev/finds-you-jobs`. A path like `sidecar/app/runner/policy.py` is a path there. Its decisions are cited as "old app D53" (its [`docs/internal/talk.md`][old-talk], Decided).

## What the old app had

Each spec's section 3 lists the old app's files to read for its step and the defects never to copy. The inventory of the old app's capabilities, each marked keep, redesign, replace, defer or delete, is in [the lab's copy of this file][capabilities].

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
[adr1]: ../adr/0001-desktop-stack.md
[agents]: ../AGENTS.md
[build-flow]: ../agents/build-flow.md#the-flow-for-a-build-step
[capabilities]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/28ab337/coding-agent/specs/README.md#capability-inventory
[old-talk]: ../../../finds-you-jobs/docs/internal/talk.md
[chatagent-1]: ../docs/design/product-and-build.md#131-casey-the-chat-agent
[s19.1]: ../docs/design/product-and-build.md#191-rules-that-hold-under-any-architecture
[s20]: ../docs/design/README.md#20-the-build-order
