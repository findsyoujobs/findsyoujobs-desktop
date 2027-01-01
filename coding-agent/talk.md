# talk.md, the working channel

> Open items and live discussion only. Scribble inline in `<< >>` anywhere, and the agent reads the marks before touching code.
>
> Once an item is confirmed, the agent moves it to an ADR (`adr/`), a spec, the design ([`docs/design/`][design]) or code, and deletes it from this file. "Where things stand" stays under 3 KB. Older entries are in [`talk-history.md`](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/archive/evidence/2026-10-31-talk-history/talk-history.md).

## Where things stand

Written 2027-01-01, 21:30 IST. The process is in [the manager's loop](agents/manager.md#the-loop). The retro of this day is in the lab repo, `coding-agent/evidence/2027-01-01-retro/`.

**On `main`** (`c665226be`, pull request 156). Onboarding, Discover with the job boards, scoring, the tailored resume, Applications, the live view with Stop and Take control, Casey with its changes and their undo, the mailbox by Google sign-in, Referrals through LinkedIn, Usage and Settings. The installed app is built from the same code, `build` at `c88841a3e`. Asking for referrals is off in it, and no mailbox is connected.

**Real applications.** The installed app tried 20 employers. 5 were sent, 6 are not confirmed, 1 had an application already, and 8 did not go out. Only 1 receipt mail was read. Real applications are paused until `apply-upload-finished` and the repair "whose is it" are in the installed app.

**In the queue.** 157 (2 test repairs), then `apply-whole-questions`.

**With a verifier.** `apply-upload-finished`, `remove-stops-first`, `scan-writes-next`, `boards-13-one-silent-job`, `ux-words`, `rows-3-groups`.

**In repair.** `apply-ask-once` with `apply-true-facts`: a model says whose fact a form asks for, in place of lists of words. `linkedin-right-person`, then `linkedin-limits`. `live-plan-core`, then `row-split-view`, the director's split view. `mail-read-again`: a mail outside the picked folder went to the model.

**Not built.** The cover letter, Activity with Runs and Sends, Build my profile, adding a job by its link, the commute, and the updater.

**The exact next task.** Merge each branch that passes, install the app, and restart the batch of real applications with 1 form that is read back before the press.

## Open, I need your call

Every open question lives in [design section 21](docs/design/README.md#21-open-questions), each with its context and a recommendation. This file keeps no copy, so the 2 never disagree.

<!-- link targets -->
[design]: docs/design/README.md
