# talk.md, the working channel

> Open items and live discussion only. Scribble inline in `<< >>` anywhere, and the agent reads the marks before touching code.
>
> Once an item is confirmed, the agent moves it to an ADR (`adr/`), a spec, the design ([`docs/design/`][design]) or code, and deletes it from this file. "Where things stand" stays under 3 KB. Older entries are in [`talk-history.md`](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/archive/evidence/2026-10-31-talk-history/talk-history.md).

## Where things stand

**2026-12-27, `main` at `1c1cfcc`.** The launched app is this build. Real clicks opened every screen: [the click record][clicks]. The app holds 1,056 jobs and shows 872.

**Built and merged.** Onboarding, Discover with 4 boards, the place rule with its 4 states, "Left out" with its reason and "Bring it back", My resume, Applications as an empty list, Usage, and Settings with 6 sections. AI models has 1 box per company. Claude Code on a plan works under Anthropic, and every company has an API key row. Pull requests 40 to 45 landed these.

**Built, not merged.**

- Scoring of the jobs in sight: branch `feat/score-what-is-in-sight`. Its verifier is running.
- Applications that go on after the user answers: branch `feat/apply-goes-on-after-answers-on-main`. Its verifier found 3 defects, and the fix is in work as `feat/apply-answers-per-form`.
- Places a link names (SRI-102): branch `fix/sri-102-places`. Its verifier found 8 real London jobs left out, and the fix is in work.
- The answer gate (SRI-83): branches `fix/sri-83-gate-a` to `-d`. It invents 0 legal facts in 251 forms and pauses 46% of 928 forms. It stays out until onboarding asks place, relocation and right to work 1 time.

**Migrations.** `main` holds 1 to 28. Applications take 29 and 30. SRI-102 takes the next free number when it merges.

**Not built.** [The gap report][gaps] ranks 28 gaps in 53 planned screens. The order after the 3 branches above: a scan on a schedule, the email code from the mailbox, the live page view, taking control of a stopped form, then autopilot.

**Waits for the maintainer.** None blocks the build.

- The first Connect press in AI models. It sends 1 real prompt on the maintainer's plan (SRI-74).
- The first real form submit (SRI-73) and the first read of a real mailbox (SRI-72).
- The registration of the app with Google and Microsoft, for mail sign-in.

**Follow-ups filed.** SRI-98, SRI-99 and SRI-103.

**Next task.** Merge scoring when its verifier passes. Verify the 2 fixes in work, then merge applications first and SRI-102 second.

## Open, I need your call

Every open question lives in [design section 21](docs/design/README.md#21-open-questions), each with its context and a recommendation. This file keeps no copy, so the 2 never disagree.

<!-- link targets -->
[design]: docs/design/README.md
[clicks]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-27-visible-app-clicks/README.md
[gaps]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-27-ux-gaps/gaps.md
