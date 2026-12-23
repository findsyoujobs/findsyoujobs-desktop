# talk.md, the working channel

> Open items and live discussion only. Scribble inline in `<< >>` anywhere, and the agent reads the marks before touching code.
>
> Once an item is confirmed, the agent moves it to an ADR (`adr/`), a spec, the design ([`docs/design/`][design]) or code, and deletes it from this file. "Where things stand" stays under 3 KB. Older entries are in [`talk-history.md`](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/archive/evidence/2026-10-31-talk-history/talk-history.md).

## Where things stand

**2026-12-23, a clean repo.** This repo, `findsyoujobs/findsyoujobs`, started on 2026-12-23 from 1 commit of the finalized docs, specs, ADR, build rules, CI, lint and pstack setup. The old repo is now the private lab, `findsyoujobs/findsyoujobs-lab`, at `~/dev/findsyoujobs-lab`, with the full history, every experiment, the submit ledger and the stale docs. The design docs link the lab's proof by URL ([`AGENTS.md`](AGENTS.md#read-only-what-the-task-needs)).

**Why the move.** GitHub refused the maintainer's card and PayPal for Pro, so private repos had no branch protection. The organization `findsyoujobs` goes under the enterprise trial `srini404` for 30 days. v0.1.0 is planned for 2026-12-30 and v0.1.1 by 2027-01-13, and this repo goes public after v0.1.1 ([test plan section 4.3](docs/test.md#43-v01-the-paid-months)).

**The build is ready to start.** [ADR 0001](adr/0001-desktop-stack.md) picks a Rust core in Tauri 2 driving headless Chrome over CDP, with secrets in the OS keychain. CI fails an empty part in [test plan section 2.1](docs/test.md#21-the-parts), an added comment, a ban that stops firing on its old-app case (B1 silent failure, B2 sleep as a wait, B3 `useEffect`), a product change with no video, and a rule with no enforcer ([`AGENTS.md`](AGENTS.md#rules-and-what-enforces-them)). Each pstack skill has a trigger in the [build flow](agents/build-flow.md).

**Plan A, 2026-12-23.** The maintainer chose the conventional pstack setup: the tests live in this repo, the agents use the maintainer's own login on the MacBook Pro, and a verifier that didn't write a change decides its merge ([test plan section 4.1](docs/test.md#41-logins-and-machines)). The hidden test repo, the bot login and the GitHub App are dropped. The Mac mini waits for v0.1.1. Branch protection on `main` requires the 7 CI checks, each posted by GitHub Actions only. Linear's GitHub app is installed on the organization.

**Open for the maintainer** ([design section 21](docs/design/README.md#21-open-questions)): Q-PLAN-NAMES, Q-MANAGED-PHONE, Q-REFERRAL-FRIEND, Q-SPEND-CAP, Q-STUDENT, Q-REGISTRY, Q-X37-RESEND, Q-APPLIER-GATE, Q-GATE-SCOPE, and Q-PRICE at the v0.1.1 launch.

**Next prompt:** "Read talk.md, then write the step 1 plan."

## Open, I need your call

Every open question lives in [design section 21](docs/design/README.md#21-open-questions), each with its context and a recommendation. This file keeps no copy, so the 2 never disagree.

<!-- link targets -->
[design]: docs/design/README.md
