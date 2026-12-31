# AGENTS.md: findsyoujobs

## Where a requirement comes from

An agent takes each requirement from the doc, the spec row or the canvas screenshot that its brief names (maintainer, 2026-12-31). The brief gives the task and the pointers.

- If the brief and a doc differ, the doc wins, and the agent says so in its report.
- The agent reports a requirement with no source as unsourced.

## Read only what the task needs

| Role | What it reads after this file |
|---|---|
| Builder | [`VALUES.md`](VALUES.md), [`agents/builder.md`](agents/builder.md), and the spec rows and canvas screenshots its brief names |
| Grok, the verifier | [`VALUES.md`](VALUES.md), [`agents/verifier.md`](agents/verifier.md), and the same rows and screenshots |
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

1. CI passes, and so does the done bar ([design section 19.2](docs/design/product-and-build.md#192-budgets-and-the-done-bar)). Skip its lines on the test hook, mutation testing and the Applier gate. [The rules table](#rules-and-what-enforces-them) and [the test plan's section 3](docs/test.md#3-what-keeps-a-test-honest), rule 16, replaced them.
2. Each changed screen has a screenshot, and you looked at it beside its canvas board.
3. A feature that touches a site ran on the real site, auto-submit included.
4. A video shows the change running, and [Grok](agents/verifier.md) judged the change and its proof.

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
- **Commits** carry 1 concern each and a DCO sign-off (`git commit -s`). Push each one as it lands, and leave nothing in chat that a fresh agent needs.

## Rules and what enforces them

`rules_check.py` fails CI when a row names no enforcing file, or a hook or CI script enforces no row. [The build flow](agents/build-flow.md#the-flow-for-a-build-step) says when pstack's `correct` changes a row.

| Rule | Enforced by |
|---|---|
| Rule 1: the writing standard, in every doc and reply | `.claude/hooks/unslop.sh`, `.claude/hooks/unslop_stop.py`, `.github/scripts/doclint.py` |
| Rule 1: every reference links to its exact target | `.github/scripts/linkcheck.py` |
| Rule 7, reported and not blocking since 2026-12-24: a code change carries a test, written first. A renamed or empty test file, a helper with no test, and a test that loses assertions are not a test change. Deleting a test or an assertion with no code change fails. A test that keeps no assertion that can fail also fails, and so does a new skip that `skips.toml` does not name with its reason. An assertion that can never fail counts as none | `.claude/hooks/tdd_gate.py`, `.github/scripts/tdd_check.py`, `.github/scripts/skips.toml` |
| Rule 7: each Rust test ends within 5 minutes in CI, and the failure names it. On 2026-12-31 a test with no limit held CI's Linux job for 129 minutes | `.config/nextest.toml`, `.github/scripts/test_workflows.py` |
| Rule 7: each assertion in a changed test runs. One under `if false` or after an early `return` never runs | `.github/scripts/reach_check.py` |
| Ban B5: no constant condition in TypeScript, such as `if (false)`, and no Rust assertion on a constant, such as `assert!(true)` | `Cargo.toml`, `lint/eslint.bans.mjs` |
| On a pull request labelled `slow-checks`, no mutant survives in the code it changes ([test plan section 3](docs/test.md#3-what-keeps-a-test-honest), rule 12). No exclusion hides a file that ships, and a run that skips a changed file fails | `.github/workflows/ci.yml`, `.github/scripts/mutation_check.py`, `.cargo/mutants.toml`, `.github/stryker.config.mjs`, `.github/scripts/test_mutants_config.py`, `ui/stryker.config.test.ts` |
| Every requirement has a proof, and every part of the app names its harm, properties, J tests and live gate ([test plan section 2.1](docs/test.md#21-the-parts)) | `.github/scripts/testmap.py` |
| No comments outside Comment Sicko's keep list. No ESLint directive turns off a ban rule or every rule, even with a reason | `.github/scripts/comment_check.py` |
| Ban B1: no silent failure. A result is used or returned, and a catch reads its error | `Cargo.toml`, `lint/eslint.bans.mjs` |
| Ban B2: no sleep or timer as a wait. Wait on the event. 2 of the old app's mistakes have no case: `be32fb5`, `7dd20b4` | `clippy.toml`, `lint/eslint.bans.mjs` |
| Ban B3: no `useEffect` or `useLayoutEffect` in the UI. Derive the value while rendering, or act in the handler | `lint/eslint.bans.mjs` |
| Ban B4: the UI reaches the core only through `ui/src/api/client.ts`. No other file imports `@tauri-apps/api`, by `import` or by `import()`, by its name or by a path into `node_modules`, or names `__TAURI__` or `__TAURI_INTERNALS__`. No file loads a module by `require`, by an `import()` whose name is not a string literal, or by `import.meta.glob`. Exception: a test file may import `@tauri-apps/api` to fake the core with its mocks, so only a test file may import a test file. A product file uses `window`, `globalThis` and `self` only before a dot or a string literal key, because a key built at run time reaches Tauri too. ESLint does not follow `window.window`, `document.defaultView`, `top` or `eval`. Review catches those, and the capability file lets them reach only `dispatch`, `listen` and `unlisten` | `lint/eslint.bans.mjs` |
| No `unsafe` Rust, and the core's Clippy lints ([`verify.md` section 5](docs/verify.md#5-rules-that-stop-shortcuts), rule 6) | `Cargo.toml` |
| Every crate under `crates/`, and every other crate the workspace lists, such as `verify`, has `[lints] workspace = true`, so the bans and the `unsafe` rule reach it | `.github/scripts/crate_lints.py` |
| The Kani job passes only when Kani verified every `#[kani::proof]` function in `verify/src` and ran no other proof ([`verify.md` section 3](docs/verify.md#3-the-5-kinds-of-proof)) | `.github/scripts/kani_proofs.py` |
| Every ban fires on the past mistake behind it, kept in `lint/cases/` in a file named by its commit or pull request | `.github/scripts/lint_cases.py` |
| A product change shows a video, and a screenshot of each changed screen | `.github/scripts/proof_check.py` |
| After a pull request changes its base branch, every check runs again before it passes | `.github/scripts/base_check.py` |
| No agent makes a paid call or reads a key without the maintainer's word in chat. The hook runs only in Claude Code, so every delegate brief also carries the line "Make no paid call and read no key" | `.claude/hooks/no_paid_calls.py` |
| An agent's command leaves other agents' processes, files and git state alone. It kills no process by name, port or group, and it deletes or overwrites nothing outside its worktree, its scratch folder and its `mktemp -d` folders. The hook runs only in Claude Code | `.claude/hooks/own_checkout_only.py` |
| A pull request adds at most 800 lines of hand-written product code. The pull request from `build` to `main` has no limit, by the director's order of 2026-12-31: "One feature branch: go and build everything in that feature branch, and then merge it directly to main." Test files don't count, product code loads no test file, a Rust file that is not a test adds no `#[path]` and no `include!`, and no pull request adds a symlink | `.github/scripts/size_check.py` |
| Only the crate `linkedin` knows LinkedIn ([R12.1](specs/12-linkedin-plugin.md#r12-1)). No other product file names it, except for the candidate's own profile link, the feature that builds the crate in, the list of job boards that the app can't read yet ([R5.39](specs/05-discovery.md#r5-39)), and the address whose mails the app reads. An app built without the crate holds no address of the site | `.github/scripts/site_name_check.py`, `.github/workflows/ci.yml` |
| A CI job skips its work only when the change can't affect it. A path that `scope.py` does not list runs every job | `.github/scripts/scope.py`, `.github/workflows/ci.yml` |
| Each rule here names what enforces it | `.github/scripts/rules_check.py` |
| Every commit carries a DCO sign-off | `.github/workflows/repo.yml` |

## Stop when

A worker stops and reports to the manager. The manager decides, or [goes to the maintainer](agents/manager.md#when-to-go-to-the-director).

- A change needs destructive git operations.
- A test failure resists 3 fix attempts on the same path.
- Scope creeps past the task.
- A discovery contradicts the design ([`docs/design/`](docs/design/README.md)).
- A new dependency would tie the app to a hosted service or a commercial license.
- Anything would modify the old repo.
- An action sends, submits or spends from the maintainer's accounts, and it is not an [authorized development submit](agents/build-flow.md#live-submits-during-the-build).
