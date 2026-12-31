# AGENTS.md: findsyoujobs

## Names

- The app, as the user sees it: "Finds you jobs". Inside a sentence: "finds you jobs". Never "FindsYouJobs" or "Finds You Jobs".
- Everything internal: `findsyoujobs`. The repo, packages, the bundle identifier (`com.findsyoujobs.app`), the data folder and every code identifier.
- "The old app": the app at `~/dev/finds-you-jobs`.
- Versions are semantic version tags: `v0.1.0`, then `v0.1.1`, `v0.1.2` and on, then `v0.2.0` and `v0.3.0`. `v0.1` alone means the whole v0.1 series. `v0.1.0` is the whole desktop app, for technical candidates who bring their own LLM key. `v0.1.1` adds the phone app, its sync, and a server we host for managed AI and managed job search ([design section 19.8](docs/design/product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011)). `v0.2.0` splits the modules and makes them open source for good. Write no other version labels and no phase names.

## What we build

A single-user desktop app that does a job seeker's application work for them. It finds jobs, scores each one against the user, tailors the resume and cover letter, applies through the employer's own form, asks for referrals on LinkedIn, and tracks every application. Casey, the in-app chat agent, can do anything the UI can. A phone companion lets the user triage jobs by swipe. Everything runs on the user's machine, with the user's own browser, LLM and accounts. `v0.1.0` needs no server of ours. From `v0.1.1` our server relays phone sync, end to end encrypted, and runs the managed version for candidates who pay us instead of bringing a key. Pairing on the same Wi-Fi works without it ([design section 18](docs/design/README.md#18-decisions-made)).

The old app's Applier submitted 0 of 8 real forms. Real submits on real forms is the test.

## What the maintainer cares about

[`VALUES.md`](VALUES.md) is the why. Restate it only word for word. If 2 goals conflict, the higher one wins:

1. **Loyal to the candidate.** Everything up to the submit is fair, and the rest of [`VALUES.md`](VALUES.md) binds.
2. **Reliable and honest.** Long work survives crashes, restarts and network loss. The user always sees what ran, what it cost and what it risks on their accounts.
3. **Fast.** Fast start, low idle cost. The UI answers at once for work the machine can do itself.
4. **Small.** A small download, few dependencies.

The user is job hunting under stress. The app feels like a quick, competent assistant: calm, no streaks, no pressure.

## Design rules

Before a technical choice, an ADR, or a UI or phone change, read [`agents/design-rules.md`](agents/design-rules.md).

## Read only what the task needs

1. Every session: [`VALUES.md`](VALUES.md) and the "Where things stand" section of [`talk.md`](talk.md). Read [`talk.md`](talk.md) Open only when a task names an Open item.
2. [`docs/design/README.md`](docs/design/README.md): the design's hub. Read it, then only the design file its table names for your area.
3. [`specs/README.md`](specs/README.md), then the spec for your step.
4. The ADRs in `coding-agent/adr/` and the files in `coding-agent/out-of-scope/` that touch your area.
5. The proof for your area, in the lab repo's `coding-agent/evidence/`. The lab repo, `findsyoujobs/findsyoujobs-lab`, is private and checked out at `~/dev/findsyoujobs-lab`. It holds every experiment, the submit ledger and the stale docs, with their full history.
6. [`docs/spec.md`](docs/spec.md): later work that has no Linear issue yet. Linear issues hold every other task ([build flow](agents/build-flow.md)).

Stale docs live in the lab repo's `archive/` folder. Read them only when the maintainer's message asks you to, and carry the fact you need into the design file for its area in the same pass. Research and measurements go in the lab repo's `coding-agent/evidence/`, 1 dated folder each, and this repo links them by URL.

Read a web page in a real browser, from screenshots. Most sites draw their text by script, so the HTML source or a plain fetch misses it. Scroll and click until the screenshots answer the question, then save them in the evidence folder.

## Build flow, board and pull requests

Before a build step, a board move or a pull request, read [`agents/build-flow.md`](agents/build-flow.md). When you coordinate the build, read [`agents/manager.md`](agents/manager.md) first.

## How I work

8 rules, in the order a task meets them. Specs cite them by number.

### 1. Write plainly

The project skill `unslop` is the full standard for all text. Invoke it before your first written reply in a session and before each doc edit.

Show proof of work in every doc and every reply. Each claim that work ran, passed or changed names its proof: a screenshot of anything a screen shows, the log line, the test output, or the file and line. A lab report embeds a redacted screenshot of each step. A step with no proof is written down as unproven.

Every reference is a link to the exact section or row: a section, an experiment, a source, a spec requirement or another doc. Long docs define their link targets at the end of the file, as `[label]: target`. Linkcheck rejects a label that matches the text it wraps.

**No fallbacks, and no legacy code. This rule matters most in this section.**

- Write the simplest code that works for every planned user journey. Think through each journey first.
- Write no fallback by default. A silent fallback hides the cause of a failure, and AI coding agents tend to write them. Every failure fails loud.
- Write no legacy flags and no deprecated symbols. The app has not launched, so breaking changes are fine and nothing needs backward compatibility.
- If feature A is revised to work like feature B, clean up the code as if the old feature A never existed.

### 2. Grill me

Before any plan, settle every fork you can settle by a run, with a prototype ([build flow](agents/build-flow.md)). Ask the maintainer the rest, in chat, until exactly 1 reading remains.

- Resolve the questions other answers depend on first. Ask independent questions together.
- Give your recommended answer with every question, and the fact behind it.
- Ask only real forks: product direction, money, sends or submits from the maintainer's accounts. Answer the rest from code, data or logs, and run every step an agent can run.
- Only the coordinator asks the maintainer. A worker follows pstack's `worker.md` word for word: it never asks, makes the choice it can undo, and says why.

Then list what breaks your plan, what it assumes, and what no test covers.

### 3. Map the code first

- Before a plan, ask `codegraph_explore` how the area works. For the old app, set `projectPath` to `~/dev/finds-you-jobs`.
- Before an edit, run `codegraph callers` and `codegraph impact` on the symbol. Every caller goes in the plan.
- After an edit, run the tests `codegraph affected` lists first, then the full suite.
- If the index is stale, read the file. If `.codegraph/` is missing, run `codegraph init -y`.

### 4. Plan first

Write a plan before any code or doc change: the goal, the files, the tests that prove it, the risks, the rollback.

- A spec task has its plan in the spec. If the code proves it wrong, fix the spec first.
- A routine edit inside an existing pattern: 3 bullets in chat, then build.
- A risky change (a migration, a new dependency, a license boundary, anything that sends or submits): plan in the spec, then wait for "go".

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

If we can't verify it, we don't build it. Since 2026-12-24 the build follows pstack's standard loop: build a feature, test its behaviour through the module's public interface, then prove it end to end on the real app. The edit hook `.claude/hooks/tdd_gate.py` is switched off, CI's `tdd_check.py` reports and does not block, and the mutation tests run only on a pull request labelled `slow-checks`. A bug still gets its failing test first.

1. List every edge case first. Write end-to-end tests with bad data and broken workflows: malformed input, a missing field, a step out of order, a crash between 2 steps.
2. Run each test and watch it fail for the right reason.
3. Write the smallest code that passes, then clean up with the test green.
4. Prove each new test: revert the fix, watch it fail, restore.

- For a bug, reproduce it first, and rerun the same reproduction after the fix.
- Before a refactor, pin current behaviour with a characterization test.
- Test the real thing: a real browser on fixture pages, the real core. A fake stands in only for a paid call in CI.
- The maintainer, 2026-12-30: "no using local copy to verify anything. always the real form. sure you can record your mistakes but never try to create your own test form."
- A form test on a real site clicks Submit and settles by reading. A run that stops before Submit is never a result.
- Write a step you can't verify down as unbuilt.
- If a failing test looks unrelated, prove it by running it on `main`.

The old app's tests are evidence. [`agents/old-app-and-licenses.md`](agents/old-app-and-licenses.md) says how to sort each one.

### 8. Fix it now

Fix a known defect in the code that ships today.

## Done means verified

1. Every gate in the done bar ([design section 19.2](docs/design/product-and-build.md#192-budgets-and-the-done-bar)) passes.
2. Each changed screen has a screenshot, and you looked at it.
3. A feature that touches a site ran on the real site, auto-submit included.
4. The pull request's `## Verification` links a video of the change running and a screenshot of each changed screen. A fresh agent that didn't write the change judges that proof ([build flow](agents/build-flow.md)). The maintainer watches only changed screens and the Applier gate's submit recordings.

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
- **Commits** carry 1 concern each and a DCO sign-off (`git commit -s`).

## The old app, writing and licenses

Before you read the old app, carry outside text or code, or write a spec or design doc, read [`agents/old-app-and-licenses.md`](agents/old-app-and-licenses.md).

## Session start and end

**Start.** Read [`talk.md`](talk.md) "Where things stand" and Linear's In Progress column. Run the gates on a clean tree: `python3 -m unittest discover .github/scripts`, `python3 .github/scripts/doclint.py` and `python3 .github/scripts/linkcheck.py`.

**End.** Leave nothing in chat that a fresh agent needs.

1. Commit every change with a clean build, and push.
2. Replace [`talk.md`](talk.md) "Where things stand" with the current state, under 3 KB: what changed, what's left, the exact next task. History goes in git.
3. Put each Linear issue in the right state.
4. Fix any spec the code proved wrong, in the same pass.

## Rules and what enforces them

pstack's `/correct` keeps this table. When the maintainer corrects an agent, that agent runs `/correct` on the mistake in the same session. It adds or tightens a row at the highest level that works, and proves the check fails on the real mistake. A ban needs the same mistake seen twice. An exception goes on its line with a reason. `rules_check.py` fails CI when a row names no enforcing file, or a hook or CI script enforces no row.

| Rule | Enforced by |
|---|---|
| Rule 1: the writing standard, in every doc and reply | `.claude/hooks/unslop.sh`, `.claude/hooks/unslop_stop.py`, `.github/scripts/doclint.py` |
| Rule 1: every reference links to its exact target | `.github/scripts/linkcheck.py` |
| Rule 7, reported and not blocking since 2026-12-24: a code change carries a test, written first. A renamed or empty test file, a helper with no test, and a test that loses assertions are not a test change. Deleting a test or an assertion with no code change fails. A test that keeps no assertion that can fail also fails, and so does a new skip that `skips.toml` does not name with its reason. An assertion that can never fail counts as none | `.claude/hooks/tdd_gate.py`, `.github/scripts/tdd_check.py`, `.github/scripts/skips.toml` |
| Rule 7: each assertion in a changed test runs. One under `if false` or after an early `return` never runs, so the test stays green whatever the code does | `.github/scripts/reach_check.py` |
| Ban B5: no constant condition in TypeScript, such as `if (false)`, and no Rust assertion on a constant, such as `assert!(true)`. [Pull request 17's second review](https://github.com/findsyoujobs/findsyoujobs/pull/17#issuecomment-7995213955) switched a test off with each | `Cargo.toml`, `lint/eslint.bans.mjs` |
| On a pull request labelled `slow-checks`, no mutant survives in the code it changes ([test plan section 3](docs/test.md#3-what-keeps-a-test-honest), rule 12). No exclusion hides a file that ships, and a run that skips a changed file fails | `.github/workflows/ci.yml`, `.github/scripts/mutation_check.py`, `.cargo/mutants.toml`, `.github/stryker.config.mjs`, `.github/scripts/test_mutants_config.py`, `ui/stryker.config.test.ts` |
| Every requirement has a proof, and every part of the app names its harm, properties, J tests and live gate ([test plan section 2.1](docs/test.md#21-the-parts)) | `.github/scripts/testmap.py` |
| No comments outside Comment Sicko's keep list. No ESLint directive turns off a ban rule or every rule, even with a reason | `.github/scripts/comment_check.py` |
| Ban B1: no silent failure. A result is used or returned, and a catch reads its error. The old app: `173aa7a`, `c241680`, `34b9ccd` | `Cargo.toml`, `lint/eslint.bans.mjs` |
| Ban B2: no sleep or timer as a wait. Wait on the event. The old app: `2685b00`, `6a78b5a`, `82a0be2`, `be32fb5`, `7dd20b4` | `clippy.toml`, `lint/eslint.bans.mjs` |
| Ban B3: no `useEffect` or `useLayoutEffect` in the UI. Derive the value while rendering, or act in the handler. The old app: `ca3607e`, `c241680` | `lint/eslint.bans.mjs` |
| Ban B4: the UI reaches the core only through `ui/src/api/client.ts`. No other file imports `@tauri-apps/api`, by `import` or by `import()`, by its name or by a path into `node_modules`, or names `__TAURI__` or `__TAURI_INTERNALS__`. No file loads a module by `require`, by an `import()` whose name is not a string literal, or by `import.meta.glob`. Exception: a test file may import `@tauri-apps/api`, because it fakes the core with that package's mocks. So only a test file may import a test file. A key built at run time, such as `window["__TAURI_" + "INTERNALS__"]`, reaches Tauri too. So a product file uses `window`, `globalThis` and `self` only before a dot or a string literal key. ESLint does not follow `window.window`, `document.defaultView`, `top` or `eval`. Review catches those, and the capability file lets them reach only `dispatch`, `listen` and `unlisten`. The old app: `808cf34`, `9bbb4dd`, `764f6e2`, `0a2e5f5` | `lint/eslint.bans.mjs` |
| No `unsafe` Rust, and the core's Clippy lints ([`verify.md` section 5](docs/verify.md#5-rules-that-stop-shortcuts), rule 6) | `Cargo.toml` |
| Every crate under `crates/`, and every other crate the workspace lists, such as `verify`, has `[lints] workspace = true`, so the bans and the `unsafe` rule reach it | `.github/scripts/crate_lints.py` |
| The Kani job passes only when Kani verified every `#[kani::proof]` function in `verify/src` and ran no other proof ([`verify.md` section 3](docs/verify.md#3-the-5-kinds-of-proof)) | `.github/scripts/kani_proofs.py` |
| Every ban fires on the past mistake behind it, kept in `lint/cases/` | `.github/scripts/lint_cases.py` |
| A product change shows a video, and a screenshot of each changed screen | `.github/scripts/proof_check.py` |
| After a pull request changes its base branch, every check runs again before it passes | `.github/scripts/base_check.py` |
| No agent makes a paid call or reads a key without the maintainer's word in chat. On 2026-12-23 an agent read the OpenRouter key and made paid calls. The hook runs only in Claude Code, so every delegate brief also carries the line "Make no paid call and read no key" | `.claude/hooks/no_paid_calls.py` |
| An agent's command leaves other agents' processes, files and git state alone. It kills no process by name, port or group, and it deletes or overwrites nothing outside its worktree, its scratch folder and its `mktemp -d` folders. On 2026-12-23 a `pkill -f` pattern from 1 agent matched every agent's test run. On 2026-12-24 an agent deleted a folder named `old` in the shared temporary folder that another session owned. The hook runs only in Claude Code | `.claude/hooks/own_checkout_only.py` |
| A pull request adds at most 800 lines of hand-written product code. The pull request from `build` to `main` has no limit, by the director's order of 2026-12-31: "One feature branch: go and build everything in that feature branch, and then merge it directly to main." Test files don't count, product code loads no test file, a Rust file that is not a test adds no `#[path]` and no `include!`, and no pull request adds a symlink. On 2026-12-23, 7 verified pull requests of 4,000 to 16,000 lines could not merge | `.github/scripts/size_check.py` |
| A CI job skips its work only when the change can't affect it. A path that `scope.py` does not list runs every job | `.github/scripts/scope.py`, `.github/workflows/ci.yml` |
| Each rule here names what enforces it | `.github/scripts/rules_check.py` |
| Every commit carries a DCO sign-off | `.github/workflows/repo.yml` |

## Stop and ask when

- A change needs destructive git operations.
- A test failure resists 3 fix attempts on the same path.
- Scope creeps past the task.
- A discovery contradicts the design ([`docs/design/`](docs/design/README.md)).
- A new dependency would tie the app to a hosted service or a commercial license.
- Anything would modify the old repo.
- An action sends, submits or spends from the maintainer's accounts.
