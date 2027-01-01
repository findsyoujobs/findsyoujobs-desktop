# AGENTS.md: findsyoujobs

## Where a requirement comes from

An agent takes each requirement from the doc, the spec row or the canvas screenshot that its brief names (maintainer, 2026-12-31). The brief gives the task and the pointers.

- If the brief and a doc differ, the doc wins, and the agent says so in its report.
- The agent reports a requirement with no source as unsourced.

## Read only what the task needs

| Role | What it reads after this file |
|---|---|
| Builder | [`VALUES.md`](VALUES.md), [`agents/builder.md`](agents/builder.md), and the spec rows and canvas screenshots its brief names |
| The verifier | [`VALUES.md`](VALUES.md), [`agents/verifier.md`](agents/verifier.md), and the same rows and screenshots |
| CI owner, and the integrator, who merges | [`agents/ci-and-merge.md`](agents/ci-and-merge.md) |
| Manager | [`VALUES.md`](VALUES.md), "Where things stand" in [`talk.md`](talk.md), [`agents/manager.md`](agents/manager.md) and [`agents/build-flow.md`](agents/build-flow.md) |
| Anyone who researches, writes a spec or a design doc, reads the old app, or carries outside code | [`VALUES.md`](VALUES.md) and [`agents/research-and-docs.md`](agents/research-and-docs.md) |

Open anything else only at the section that a row, a doc or the brief points to:

- [`docs/design/README.md`](docs/design/README.md) is the design's hub. It names the file for each area, and holds the decisions and the terms.
- [`specs/README.md`](specs/README.md) lists the build steps and the conventions every spec uses.
- `coding-agent/adr/` holds the architecture decisions, and `coding-agent/out-of-scope/` what the app never does.
- The lab repo, `findsyoujobs/findsyoujobs-lab`, is private and checked out at `~/dev/findsyoujobs-lab`. It holds the canvas, and every experiment and proof in `coding-agent/evidence/`.

## Names

- The app, as the user sees it: "Finds you jobs". Inside a sentence: "finds you jobs". Never "FindsYouJobs" or "Finds You Jobs".
- Everything internal: `findsyoujobs`. The repo, packages, the bundle identifier (`com.findsyoujobs.app`), the data folder and every code identifier.
- "The old app": the app at `~/dev/finds-you-jobs`.
- The maintainer is the person who owns the product, also called the director. The manager is the agent that runs the build, called the coordinator in older docs.
- Versions are semantic version tags, such as `v0.1.2`. `v0.1` alone means the whole v0.1 series. `v0.1.0` is the whole desktop app, for technical candidates who bring their own LLM key. `v0.1.1` adds the phone app, its sync, and a server we host for managed AI and managed job search ([design section 19.8](docs/design/product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011)). `v0.2.0` splits the modules and makes them open source for good. Write no other version labels and no phase names.

## What we build

A single-user desktop app that does a job seeker's application work for them. It finds jobs, scores each one against the user, tailors the resume and cover letter, applies through the employer's own form, asks for referrals on LinkedIn, and tracks every application. Casey, the in-app chat agent, can do anything the UI can. Everything runs on the user's machine, with the user's own browser, LLM and accounts, and `v0.1.0` needs no server of ours.

The old app's Applier submitted 0 of 8 real forms. Real submits on real forms are the test.

## What the maintainer cares about

[`VALUES.md`](VALUES.md) is the why. Restate it only word for word. If 2 goals conflict, the higher one wins:

1. **Loyal to the candidate.** Everything up to the submit is fair, and the rest of [`VALUES.md`](VALUES.md) binds.
2. **Reliable and honest.** Long work survives crashes, restarts and network loss. The user always sees what ran, what it cost and what it risks on their accounts.
3. **Fast.** Fast start, low idle cost. The UI answers at once for work the machine can do itself.
4. **Small.** A small download, few dependencies.

The user is job hunting under stress. The app feels like a quick, competent assistant: calm, no streaks, no pressure.

**The app does not interrupt the candidate.** After the setup, a run that goes well needs no input from them. They can watch it and stop it at any time. The director, 2026-12-31: "what a human needs is not interruption, not seeking attention. That's the whole point of this app." So: <!-- voice-ok -->

- Each question, dialog and notification is a cost. Before you build one, show that the app can't get the answer from the resume, the saved facts, the mailbox or the page.
- The app asks a question once and saves the answer for every later form.
- A run that has to stop holds up no other run, and says in 1 sentence what it needs.

## How I work

Specs cite these 8 rules by number.

### 1. Write plainly

The project skill `unslop` is the full standard for all text. Invoke it before your first written reply in a session and before each doc edit.

Show proof of work in every doc and every reply. Each claim that work ran, passed or changed names its proof: a screenshot of anything a screen shows, the log line, the test output, or the file and line. A step with no proof is written down as unproven.

Every reference is a link to the exact section or row. Long docs define their link targets at the end of the file, as `[label]: target`.

**No fallbacks, and no legacy code.**

- Write the simplest code that works for every planned user journey. Think through each journey first.
- Write no fallback by default. A silent fallback hides the cause of a failure. Every failure fails loud.
- Write no legacy flags and no deprecated symbols. The app has not launched, so nothing needs backward compatibility.
- If feature A is revised to work like feature B, clean up the code as if the old feature A never existed.

### 2. Settle every fork

Settle a fork by a run, or from code, data or logs. Do every step an agent can do. A worker follows pstack's `worker.md` word for word: it never asks, makes the choice it can undo, and says why. Only the manager asks the maintainer. Say what breaks your plan, what it assumes, and what no test covers.

### 3. Map the code first

Before an edit, find every caller of the symbol with `codegraph`, and put each one in the plan ([the commands](agents/builder.md#steps)).

### 4. Plan first

Write a plan before any code or doc change: the goal, the files, the tests that prove it, the risks, the rollback.

- A spec task has its plan in the spec. If the code proves it wrong, fix the spec first.
- A routine edit inside an existing pattern: 3 bullets in chat, then build.
- A risky change (a migration, a new dependency, a license boundary, anything that sends or submits): plan in the spec, then wait for the manager's "go".

### 5. Analyse every problem the same way

Every bug and every defect gets the 7-step analysis in [`agents/problem-analysis.md`](agents/problem-analysis.md).

### 6. Keep it simple

Correct, safe, holds under real load, tested, fast, lean: in that order.

- Prefer the smallest complete change, and the fix that deletes code.
- 1 implementation means no trait or interface. Build an abstraction when the second case lands.
- The standard library first, a small dependency second, a big one last.
- Every claim about a defect names a concrete case: this input, this wrong result.
- Before you call code unused, search the whole tree, tests and config included.

### 7. Verify first, test first

If we can't verify it, we don't build it.

1. List every edge case first. Write end-to-end tests with bad data and broken workflows: malformed input, a missing field, a step out of order, a crash between 2 steps.
2. Run each test and watch it fail for the right reason.
3. Write the smallest code that passes, then clean up with the test green.
4. Prove each new test: revert the fix, watch it fail, restore.

- For a bug, reproduce it first, and rerun the same reproduction after the fix.
- Before a refactor, pin current behaviour with a characterization test.
- Test the real thing: the real core and a real browser. A fake stands in only for a paid call in CI.
- Verify applying code on an employer's live form. The run clicks Submit and settles by reading. A run that stops before Submit is never a result. The next run takes a job at another company.
- No agent writes a form of its own. A recorded mistake is a capture of the real form, kept with its source. The maintainer, 2026-12-30: "no using local copy to verify anything. always the real form. sure you can record your mistakes but never try to create your own test form."
- Write a step you can't verify down as unbuilt.
- If a failing test looks unrelated, prove it by running it on `main`.
- The old app's tests are evidence. [Sort each one](agents/research-and-docs.md#sorting-the-old-apps-tests).

### 8. Fix it now

Fix a known defect in the code that ships today. A worker fixes the ones in its own files, and reports any other in 1 line.

## Done means verified

1. CI passes, and so does the done bar ([design section 19.2](docs/design/product-and-build.md#192-budgets-and-the-done-bar)). Skip its lines on the test hook, mutation testing and the Applier gate. [The rules table](agents/ci-and-merge.md#rules-and-what-enforces-them) and [the test plan's section 3](docs/test.md#3-what-keeps-a-test-honest), rule 16, replaced them.
2. Each changed screen has a screenshot, and you looked at it beside its canvas board. A change to a text, a button, a dialog or a question of the app follows [the skill `ux-review`](../.claude/skills/ux-review/SKILL.md).
3. A feature that touches a site ran on the real site, auto-submit included.
4. A video shows the change running, and [the verifier](agents/verifier.md) used the change in the app and judged its proof.

## Engineering defaults

Specs cite these by name.

- **1 path per action.** The UI, Casey and the tests call the same action. Autonomy settings are enforced on that path only.
- **1 source of truth.** A derived value is computed, never stored beside its source.
- **Boring schema.** A value that's filtered, sorted, joined or counted gets its own indexed field. A blob holds only payload read back whole.
- **Async-first.** Slow work runs off the UI thread.
- **Nothing irreversible from a guess.** A submit, invite or DM names its point of no return and settles by reading ([design section 5.7](docs/design/applying.md#57-settle-every-submit-by-reading)).
- **Surgical changes.** Touch only what the task needs. Remove what your change orphaned. Mention old dead code.
- **No comments.** Rename, extract or type the code until it says why. Only pstack Comment Sicko's keep list stays: a license header, a doc comment on a public API, an outside constraint with its link, and a lint suppression with its reason.
- **Dependencies** get 1 line each in the PR: why, and what we'd write without it.
- **Commits** carry 1 concern each and a DCO sign-off (`git commit -s`, and `git merge --signoff` for a merge). Push each one as it lands, and leave nothing in chat that a fresh agent needs.
- **Checks.** [The rules table](agents/ci-and-merge.md#rules-and-what-enforces-them) names the hook or the CI check behind each rule, the bans B1 to B5 on code included. No hook stops you outside Claude Code, so there too make no paid call, read no key, and leave other agents' processes, files and git state alone.

## Stop when

A worker stops and reports to the manager. The manager decides, or [goes to the maintainer](agents/manager.md#when-to-go-to-the-director).

- A change needs destructive git operations.
- A test failure resists 3 fix attempts on the same path.
- Scope creeps past the task.
- A discovery contradicts the design ([`docs/design/`](docs/design/README.md)).
- A new dependency would tie the app to a hosted service or a commercial license.
- Anything would modify the old repo.
- An action sends, submits or spends from the maintainer's accounts, and it is not an [authorized development submit](agents/build-flow.md#live-submits-during-the-build).
