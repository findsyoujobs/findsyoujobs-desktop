# The build flow

Read this file when you run the build. [The manager's loop](manager.md#the-loop) says who does what, and this file holds the tools and the steps.

- **pstack**, Lauren Tan's skill stack, runs the work, and the files in this folder win only where they say so. It is installed as `pstack@cursor-plugins` from its upstream marketplace `cursor/plugins`. No other workflow skill pack runs in this repo.
- **Linear** holds every task, in team `SRI`. Agents reach it through T3 Code's issue tools.
- **GitHub** holds the code and the pull requests, in [`findsyoujobs/findsyoujobs-desktop`](ci-and-merge.md).
- **Delegates** are T3 delegates, each in its own git worktree on the maintainer's Mac. The Windows laptop, DESKTOP-NEIO1Q7, is a T3 linked environment used only to test and fix Windows builds.

## The flow for a build step

pstack's `poteto-mode` skill routes each task to a playbook. In Claude Code, read `docs/harness/claude-code.md` from the plugin folder once per session first. `~/.claude/rules/pstack-models.md` sets each role's model.

1. **Plan.** The manager writes the step's plan file in `coding-agent/plans/`: 1 section per feature, with its files, the change, the live check and the perf check. A fork that a run can settle gets a prototype first. The manager gives the "go", and takes a question of [product direction or money](manager.md#when-to-go-to-the-director) to the director first.
2. **Linear.** The builder cuts its feature into Linear issues, as [the manager's loop](manager.md#the-loop) says.
3. **Build.** 1 builder per feature follows [`builder.md`](builder.md). The first line of each brief is `Read <pstack>/skills/poteto-mode/worker.md before anything else.` Each brief also carries "Make no paid call and read no key".
4. **Verify.** The manager starts [the verifier's model](manager.md#the-loop) through T3 Code for each of the 2 checks in [`verifier.md`](verifier.md). pstack's `interrogate` runs on a contested design before the code.
5. **Merge.** A delegate follows [`ci-and-merge.md`](ci-and-merge.md).

**When each pstack skill runs on its own**, with no ask to the maintainer:

| Trigger | Skill |
|---|---|
| The last merge of each build step | `maintain-verification-skill`, then `correct` with no argument |
| A step whose code a P property covers ([`verify.md`](../docs/verify.md)) | `create-formal-verification-skill` for that property, and `maintain-formal-verification-skill` after a later change to its files |
| The maintainer corrects an agent | `correct` on that mistake, in the same session. It adds or tightens a row of [the rules table](ci-and-merge.md#rules-and-what-enforces-them) at the highest level that works, and proves the check fails on the real mistake. A ban needs the same mistake seen twice. An exception goes on its line with a reason |
| A measured number goes in a pull request | `benchmark-checklist` |

pstack names 2 skills from `cursor-team-kit`, `deslop` and `control-ui`. That plugin has no Claude Code build, so these steps run without it.

## Screens

The maintainer approved every v0.1.0 screen on 2026-12-23 (SRI-15). They are in [1 Claude Design canvas][canvas], and [`specs/ui.md`](../specs/ui.md) carries it in words. In the lab repo, `coding-agent/canvas/2026-12-25/` holds its source, and `coding-agent/evidence/2026-12-27-ux-gaps/shots/` holds 262 board screenshots, such as `accounts-empty-canvas.png`. A new screen gets a canvas design, and the maintainer's approval, before its code.

A UX agent may improve a board, on the maintainer's word of 2026-12-31: "We are free to improve the design artifact too if the UX/UI agent feels so." The board changes first, in the canvas and in its screenshot, and the code then follows the board.

## Live submits during the build

The maintainer authorized on 2026-12-14 every development submit, with no ask per run. The scope is Forward Deployed Engineer, AI Engineer, Software Engineer with AI and similar roles, in the USA, India, Germany and Australia. Each submit uses the candidate facts and the applications mailbox of the lab, and each lands as 1 row in the [submit ledger](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/attempts.csv).

## Linear states

Linear's standard states: Backlog, Todo, In Progress, In Review, Done. The manager moves each issue as its work moves. An issue waits in "In Review" only for the maintainer's approval of a screen design, or a question in chat. Later work with no issue yet is a row of [`docs/spec.md`](../docs/spec.md).

[canvas]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r
