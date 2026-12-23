# talk.md, the working channel

> Open items and live discussion only. Scribble inline in `<< >>` anywhere, and the agent reads the marks before touching code.
>
> Once an item is confirmed, the agent moves it to an ADR (`adr/`), a spec, the design ([`docs/design/`][design]) or code, and deletes it from this file. "Where things stand" stays under 3 KB. Older entries are in [`talk-history.md`](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/archive/evidence/2026-10-31-talk-history/talk-history.md).

## Where things stand

**2026-12-23, the build started.** The readiness audit read every tracked file. Its verdict was "not ready": the docs showed the stack as open after [ADR 0001](adr/0001-desktop-stack.md), and held duplicate copies. Pull request 3 cut the tracked text from 2.18 MB to 1.22 MB. The lab repo, `findsyoujobs/findsyoujobs-lab` at `~/dev/findsyoujobs-lab`, holds the last full copy of each file at commit `28ab337`.

**The plan.** [The step 1 plan](plans/2026-12-23-step-01-skeleton.md) has 10 rulings and 10 pull requests, P1.0 to P1.9. The coordinator is this T3 Code thread. Each pull request is 1 Linear issue, 1 worker in its own worktree, 1 Grok review and 1 fresh verifier, per the [build flow](agents/build-flow.md).

**Running now.** P1.0 (the specs follow the rulings, and the check holes close) and P1.1 (the workspace and an empty window, with CI on 3 OSes).

**Waits for the maintainer.**

- Rulings 8, 9 and 10 of the plan: React for the UI, the canvas wins over `specs/ui.md`, and the update check stays manual in v0.1.0.
- The shell and Settings screens of SRI-15 and SRI-22, in "In Review" since 2026-12-16. P1.6 builds them.
- The open questions of [design section 21](docs/design/README.md#21-open-questions). None blocks step 1.

**Conflicts found in later steps.** Linear SRI-30 (steps 2 to 8) and SRI-31 (steps 9 to 14) list each one. A step's plan settles its rows before that step's code starts.

**Next task.** Land P1.0 and P1.1, then start P1.2 (the rig), P1.3 (the dispatcher) and P1.7 (the budget tool).

## Open, I need your call

Every open question lives in [design section 21](docs/design/README.md#21-open-questions), each with its context and a recommendation. This file keeps no copy, so the 2 never disagree.

<!-- link targets -->
[design]: docs/design/README.md
