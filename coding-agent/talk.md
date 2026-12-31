# talk.md, the working channel

> Open items and live discussion only. Scribble inline in `<< >>` anywhere, and the agent reads the marks before touching code.
>
> Once an item is confirmed, the agent moves it to an ADR (`adr/`), a spec, the design ([`docs/design/`][design]) or code, and deletes it from this file. "Where things stand" stays under 3 KB. Older entries are in [`talk-history.md`](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/archive/evidence/2026-10-31-talk-history/talk-history.md).

## Where things stand

Written 2026-12-31, 11:55 IST. The process is in [the manager's loop](agents/manager.md#the-loop).

**On `main`.** The shell, onboarding, discovery of the boards with a public feed, scoring, the tailored resume, the Applications board, the live view's first slice, the mailbox sign-in at Google, and the Greenhouse applying path. 1 real application sent from the installed app and confirmed by its receipt mail: NICE, on 2026-12-31 at 07:56 IST.

**The branch `build`.** An integrator is merging every finished branch into `build` in 9 groups: the Rust test fixes, live view slices 2 and 3, 5 Greenhouse branches, choice boxes, 3 location branches, boards 1 to 4, the mailbox branches, Casey 1 to 5, and the 4 answer branches. Group 1 is pushed. Pull requests 62, 63 and 64 close once `build` holds them.

**Running.** 1 builder each on LinkedIn (spec 12), Casey (spec 13), the boards (the 5 Indian boards with Chrome's identity are next), Lever forms, and choice boxes. The CI owner has 6 tasks, the Rust build cache first.

**Not built.** Autopilot, Activity, Sends, Risk and Privacy, Build my profile, the cover letter, the scoring methods and flags, add a job by paste, Sources, the commute, the updater.

**Known defects.**

- The installed app has no mailbox connected, so a Greenhouse code is not read by the app yet.
- JazzHR forms stop at a CAPTCHA.
- `apply-wrong-fact-answers` failed Grok's round 2 on 3 cases.
- 3 tests fail by chance on a loaded machine. The CI owner has them.
- CI compiles all Rust from nothing, 17 to 23 minutes a run.

**The exact next task.** When `build` holds all 9 groups: install the app from it on the real data, connect the applications mailbox in the app by Google sign-in, and send 1 Greenhouse application where the app reads the mailed code itself. Then open the pull request from `build` to `main`.

## Open, I need your call

Every open question lives in [design section 21](docs/design/README.md#21-open-questions), each with its context and a recommendation. This file keeps no copy, so the 2 never disagree.

<!-- link targets -->
[design]: docs/design/README.md
