# talk.md, the working channel

> Open items and live discussion only. Scribble inline in `<< >>` anywhere, and the agent reads the marks before touching code.
>
> Once an item is confirmed, the agent moves it to an ADR (`adr/`), a spec, the design ([`docs/design/`][design]) or code, and deletes it from this file. "Where things stand" stays under 3 KB. Older entries are in [`talk-history.md`](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/archive/evidence/2026-10-31-talk-history/talk-history.md).

## Where things stand

**2026-12-23, a clean repo.** This repo started on 2026-12-23 from the finalized docs, specs, ADR, build rules, CI, lint and pstack setup. The private lab, `findsyoujobs/findsyoujobs-lab` at `~/dev/findsyoujobs-lab`, holds the history, every experiment and the submit ledger. Both repos sit in the organization `findsyoujobs`, under the enterprise trial `srini404`, which gives private repos branch protection. This repo goes public after v0.1.1 ([test plan section 4.3](docs/test.md#43-v01-the-paid-months)).

**Plan A.** The tests live in this repo, the agents use the maintainer's own login on the MacBook Pro, and a verifier that didn't write a change decides its merge ([test plan section 4.1](docs/test.md#41-logins-and-machines)). Branch protection on `main` requires the 7 CI checks, each posted by GitHub Actions only. Linear's GitHub app is installed. The Mac mini waits for v0.1.1.

**The build is ready to start.** [ADR 0001](adr/0001-desktop-stack.md) picks a Rust core in Tauri 2 driving headless Chrome over CDP. Each pstack skill has a trigger in the [build flow](agents/build-flow.md).

**Open for the maintainer** ([design section 21](docs/design/README.md#21-open-questions)): Q-PLAN-NAMES, Q-MANAGED-PHONE, Q-REFERRAL-FRIEND, Q-SPEND-CAP, Q-STUDENT, Q-REGISTRY, Q-X37-RESEND, Q-APPLIER-GATE, Q-GATE-SCOPE, and Q-PRICE at the v0.1.1 launch.

**Blocked on the maintainer:** the 9 screen design issues SRI-15 to SRI-23 sit in "In Review" since 2026-12-16. Step 1 builds the shell of SRI-15, so its screen code waits for that approval ([build flow](agents/build-flow.md#screens)).

**Next prompt:** a read-only audit of build readiness, then "Read talk.md, then write the step 1 plan."

## Open, I need your call

Every open question lives in [design section 21](docs/design/README.md#21-open-questions), each with its context and a recommendation. This file keeps no copy, so the 2 never disagree.

<!-- link targets -->
[design]: docs/design/README.md
