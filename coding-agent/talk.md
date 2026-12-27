# talk.md, the working channel

> Open items and live discussion only. Scribble inline in `<< >>` anywhere, and the agent reads the marks before touching code.
>
> Once an item is confirmed, the agent moves it to an ADR (`adr/`), a spec, the design ([`docs/design/`][design]) or code, and deletes it from this file. "Where things stand" stays under 3 KB. Older entries are in [`talk-history.md`](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/archive/evidence/2026-10-31-talk-history/talk-history.md).

## Where things stand

**2026-12-27, paused at the maintainer's word.** `main` is at `3775ddc`, and the launched app is that build. No agent runs, no pull request is open and the merge queue is empty. [The click record][clicks] shows every screen.

**In the launched app.** Claude Code is connected on the maintainer's plan, with 4 model calls at $0.00. 1 application, for Snowflake, waits for 3 answers on work authorization. Its card says "Resume ready" and "Queued" and does not say what it waits for. The applications branch fixes that.

**Branches on `public`, none merged. Resume in this order.**

1. `feat/apply-answers-on-main` at `f9976010`: applications say what they need and go on after the last answer. The builder reports 12 fix items done. It holds migrations 30 to 32. Next: a blind verifier with a countersign of `features/applications.md`, then a pull request. The verifier's brief must cover a folder at version 29 with 1 run that waits for 3 answers.
2. `wip/score-cap-paused` at `d1dfa37e`: the price on the Score bar is a cap the run keeps. Half done. 1 test fails, `r3_6_no_job_that_waits_starts_a_call_once_the_plan_is_used_up`, 8 against 12. Next: find that cause, run the gates, then a blind verifier. The parent `feat/score-exactly-what-the-bar-named` at `4f1efccc` failed only on the price.
3. `feat/scan-on-a-schedule` at `cbc059ea`: a scan every hour, 4 hours, day, on each app open, or never. The builder reports all gates pass but the reach check, which did not finish. It adds a migration 0030, which must take the next free number. Next: the reach check, a blind verifier, a pull request.
4. `fix/sri-83-gate-a` to `-d`: the answer gate. It invents 0 legal facts in 251 forms and pauses 46% of 928 forms. `main` still lets an AI model answer a legal question, so this is the most important hole. Next: rebase on the applications branch, ask place, relocation and right to work 1 time in onboarding, then verify.

**Not built.** [The gap report][gaps] ranks 28 gaps. After the 4 branches: the email code from the mailbox, the live page view, taking control of a stopped form, then autopilot.

**Follow-ups filed.** SRI-98, 99, 103, 104, 105 and 106.

**Waits for the maintainer.** None blocks the build: the first real form submit (SRI-73), the first read of a real mailbox (SRI-72), and the registration of the app with Google and Microsoft.

**Next task.** Start the blind verifier for `feat/apply-answers-on-main`.

## Open, I need your call

Every open question lives in [design section 21](docs/design/README.md#21-open-questions), each with its context and a recommendation. This file keeps no copy, so the 2 never disagree.

<!-- link targets -->
[design]: docs/design/README.md
[clicks]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-27-visible-app-clicks/README.md
[gaps]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-27-ux-gaps/gaps.md
