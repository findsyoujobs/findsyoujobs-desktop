# The build flow, the tracker and pull requests

Read this file before a build step, a Linear move or a pull request. The maintainer chose these tools on 2026-12-14:

- **pstack**, Lauren Tan's skill stack, installed from its upstream marketplace `cursor/plugins` as `pstack@cursor-plugins`. It runs the work. This file wins only where it says so.
- **Linear** holds every task, in team `SRI`. Agents reach it through T3 Code's issue tracker connection, with T3's issue tools.
- **GitHub** holds the code and the pull requests. Linear's GitHub integration links each pull request to its issue by the issue id in the branch name.
- **This T3 Code thread** coordinates the build. Workers are T3 delegates, each in its own git worktree.

No other workflow skill pack runs in this repo. Matt Pocock's skills are off for this project. The project skill `unslop` stays, because it is the writing standard of [`AGENTS.md`](../AGENTS.md) rule 1.

## The flow for a build step

pstack's `poteto-mode` skill routes each task to a playbook. In Claude Code, read `docs/harness/claude-code.md` from the plugin folder once per session first. `~/.claude/rules/pstack-models.md`, written by `/setup-pstack` on 2026-12-23, sets each role's model. Every pstack skill below runs when its trigger comes, with no ask to the maintainer. The playbooks run in this order for a build step:

1. **Multi-phase plan.** The coordinator writes the step's plan file in `coding-agent/plans/`: 1 section per pull request, with its files, the change, the live check and the perf check. A fork that a run can settle gets a prototype first. The maintainer says "go" before code starts.
2. **Linear.** Each pull request in the plan becomes 1 Linear issue, linked to its plan section.
3. **Feature.** 1 worker per issue builds it test first (pstack `tdd`), in its own worktree. The first line of each worker's brief is `Read <pstack>/skills/poteto-mode/worker.md before anything else.`
4. **Verify.** The worker drives the real surface with the project skill `verify-findsyoujobs`, and records a video and a screenshot of each changed screen. Until that skill exists, the video comes from the rig's window recorder ([the test plan's section 6.2][t62]). The Applier verifies on a real form with a real submit. A screen change needs a screenshot on macOS, Windows and Linux. All build work runs on the maintainer's Mac. The Windows laptop, DESKTOP-NEIO1Q7, is a T3 linked environment used only to test and fix Windows builds.
5. **Review.** `/no-comments` runs on every diff. `interrogate` runs on a contested design before the pull request. For each pull request that changes code, the coordinator starts 1 Grok delegate through T3 Code. Grok reads the diff for the cheats of [the test plan's section 3][t3], rule 14. Each finding gets an answer on the pull request before the verifier's verdict.
6. **Opening a PR**, then **Babysit** until CI passes, then **Shipping**. In Shipping a fresh agent, never the author, watches the video, checks the screenshots against the issue, and reruns the proof live. The coordinator merges only after that agent passes it.

**When each pstack skill runs on its own:**

| Trigger | Skill |
|---|---|
| Step 1's last pull request, once the app launches | `/create-verification-skill` writes `.claude/skills/verify-findsyoujobs/`, with 1 feature file per part of [the test plan's section 2.1](../docs/test.md#21-the-parts) |
| The last merge of each build step | `/maintain-verification-skill`, then `/correct` with no argument |
| A step whose code a P property covers ([`verify.md`](../docs/verify.md)) | `/create-formal-verification-skill` for that property, and `/maintain-formal-verification-skill` after a later change to its files |
| The maintainer corrects an agent | `/correct` on that mistake, in the same session ([`AGENTS.md`](../AGENTS.md#rules-and-what-enforces-them)) |
| A measured number goes in a pull request | `/benchmark-checklist` |

pstack names 2 skills from `cursor-team-kit`, `deslop` and `control-ui`. That plugin has no Claude Code build, so these steps run without it.

## Screens

Every screen gets a design before its code. The design follows the 2a and 2b language of [the design artifact][design-artifact], with T3 Code and other desktop apps as the reference where the artifact draws nothing. Screen designs live in Claude Design canvases, which the maintainer opens, clicks through and comments on. Each batch of screens is 1 Linear issue in state "In Review", with a short test script: what to click and what to see. SRI-15 to SRI-22 are the batches, and SRI-23 is the clickable mockup. Only the maintainer moves it out. No code for a screen starts before that.

## Live submits during the build

The maintainer authorized on 2026-12-14 every development submit, with no ask per run. The scope is Forward Deployed Engineer, AI Engineer, Software Engineer with AI and similar roles, in the USA, India, Germany and Australia. Each submit uses the candidate facts and the applications mailbox of the lab, and each lands as 1 row in the [submit ledger](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/attempts.csv).

## Linear states

Linear's standard states: Backlog, Todo, In Progress, In Review, Done. An issue waits in "In Review" only for the maintainer's approval of a screen design, a plan, or a question in chat.

## Pull requests

1 branch and 1 pull request per Linear issue. The branch name carries the issue id. The body follows pstack's Opening a PR playbook, with the headings of `.github/pull_request_template.md`:

1. `## Why` names each decision, linked to its ADR, with the options it beat.
2. `## Tradeoffs` gives 1 line per new dependency: why, and what we'd write without it.
3. `## Blast Radius` gives the risks and the rollback.
4. `## Verification` links the video, a screenshot of each changed screen, the test seen failing first, the gates and the live runs. `proof_check.py` fails a product change whose section has no video, or no screenshot of a changed screen. It also fails a change to `.github/workflows/`, `.github/scripts/`, `.claude/hooks/` or `.claude/settings.json` until the body has a line that starts with `Countersigned by the verifier:` and a URL.

The coordinator merges a pull request after CI and the Shipping agent pass it. The maintainer reviews screen designs and plans, not code, and watches only changed screens and the Applier gate's submit recordings.

[design-artifact]: https://claude.ai/artifact/RWm5MRGuAYfeWUMbYAc1iK#artboard-9c0c4fe6d695
[t3]: ../docs/test.md#3-what-keeps-a-test-honest
[t62]: ../docs/test.md#62-the-driver
