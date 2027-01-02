# CI and merges

Read this file when you own CI, or when you merge. The code and its pull requests are in `findsyoujobs/findsyoujobs-desktop`, public, which this Mac's checkouts call the remote `public`. Report back in a few lines.

## CI

CI runs on each push to a pull request, on each merge group, and on each push to `build` or to a builder's branch. A merge group is the commit that GitHub's merge queue builds: `main`, the pull requests ahead, and this one. If it passes, that same commit becomes `main`, so a push to `main` runs no check again.

- **Required.** `main` requires 15 checks (GitHub's settings, 2026-12-31). The size job is not 1 of them, so [`size_check.py`](../../.github/scripts/size_check.py) turns red above 800 lines of product code and blocks nothing. The pull request from `build` to `main` has no limit.
- **The merge queue.** GitHub builds up to 5 merge groups at once, each with every check. The number is `max_entries_to_build` in the ruleset ["merge queue"][queue]. The CI owner raised it from 2 on 2026-12-31, because the third pull request in the queue started no check until the first had landed. To undo it, set "Build concurrency" back to 2 in that ruleset. If a check of a group fails, its pull request leaves the queue, and GitHub builds the groups behind it again. GitHub refuses a push to a branch in the queue, so take its pull request out first.
- **A builder's branch.** The full gate is GitHub's run of [`ci.yml`](../../.github/workflows/ci.yml) on the pushed branch. On the Mac, a builder and the integrator run only the lint and the tests of [Before a push](builder.md#before-a-push), through the slot tool. GitHub runs the Rust and UI jobs on each push to a branch with no slash in its name, such as `boards-8`. Give the branch of a pull request a slash, such as `ci/cache`. Without one its jobs run twice, once for the push and once for the pull request.
- **No machine of ours.** Every job runs on a machine of GitHub, because the repo is public and [any user can open a pull request that runs code on it][secure-use].
- **Machines.** 1 push to a builder's branch uses 8 machines at most, 3 of them with macOS. Our organisation has GitHub's Enterprise plan (GitHub's API, 2026-12-31), which runs [500 jobs at once, 50 of them on macOS][limits]. They cost nothing, because the repo is public.
- **Compared.** A check that reads the change compares `HEAD` with `HEAD^1`, the `main` that GitHub merged the pull request into. So it judges the pull request's own change only. On a push to `build` it compares with the commit before the push, and on a builder's branch with the commit where the branch left `build`. If the push makes `build` new, it compares with the commit where `build` left `main`.
- **Skipped.** A job that a change can't affect skips its work and passes ([`scope.py`](../../.github/scripts/scope.py)).
- **The reach check.** The job `Each assertion in a changed Rust test runs` runs each test program that holds a changed test a second time, with a mark at each assertion. It runs beside the `Rust` jobs, so none of them waits for it.
- **Kept.** Both Rust jobs start from dependencies that are already built. [`cache.yml`](../../.github/workflows/cache.yml) builds them again for each operating system when a push to `main` changes the dependencies, the root [`Cargo.toml`](../../Cargo.toml) with the build profile, or `cache.yml` itself. If a `Rust` job prints `Compiling serde`, the kept set doesn't fit the build, and the job builds everything. The jobs build our own crates each time. The Linux jobs install their 139 Debian packages from the cache too, through [the action `debian-packages`](../../.github/actions/debian-packages/action.yml). On 2026-12-31 Ubuntu's mirror took up to 17 minutes to send them. A new machine image has other packages, so its first job downloads a new set.
- **The newest Chrome.** GitHub's machine images hold an older one, 159.0.8154.58 on Ubuntu and 159.0.8154.59 on macOS on 2026-12-31. Before 159.0.8154.107, Chrome can lose a row of a form when the page arrives in 2 parts ([the cause][lost-row]). So each job that runs the Rust tests on Linux or macOS first installs Google's newest stable Chrome, through [the action `newest-chrome`](../../.github/actions/newest-chrome/action.yml). It prints the path and the version of the Chrome that the tests start, and it fails if that version is older than 159.0.8154.107. It takes 12 to 14 s on Linux and 36 to 38 s on macOS ([run 52998091240](https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/52998091240)). The action installs Google's file as root and checks no signature and no checksum. The manager accepted that on 2026-12-31, for 2 reasons. GitHub's machine images get the same file from the same address with no check either ([Ubuntu's script][image-ubuntu], and [Homebrew's recipe][image-macos], which the macOS script uses). And these jobs can only read the repo, and hold no secret. No test starts Chrome on Windows.
- **The time limit.** `cargo-nextest` runs each Rust test in its own process. It ends a test after 5 minutes, names it, and runs the rest ([`.config/nextest.toml`](../../.config/nextest.toml)). For the same limit on your machine, install `cargo-nextest` and run `cargo nextest run`.
- **The order.** `cargo-nextest` starts the programs in the order of their names, so the migration proof `p22_migrations` started last. On Windows it then ran alone for 126 s while 3 of 4 processors had no test ([job 163920270730](https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/52945004627/job/163920270730)). Its `priority` in [`.config/nextest.toml`](../../.config/nextest.toml) now starts it first. Give one to any other test that still runs when the rest have ended.
- **The Windows disk.** On GitHub's Windows machines the tests write to `D:`, by the variable `TMP`. The tests took 453 to 483 s with their files on `C:` and 243 to 251 s with them on `D:` ([run 52928370102](https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/52928370102)). A disk in memory saved 5% on Linux and nothing on macOS, so those 2 keep their own temp folder.
- **The Mac's graphics processor.** GitHub's Mac has a virtual graphics processor that hangs by chance. The page of a Chrome test then loads late or not at all. So a step of the `Rust` job turns it off with Chrome's own policy `HardwareAccelerationModeEnabled`, and Chrome draws without it. With the policy 1 of 3,727 pages took over 15 s ([run 52993689565](https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/52993689565)), and without it 56 of 3,316 ([run 52992219355](https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/52992219355)). The test `on_githubs_mac_chrome_draws_without_the_graphics_processor` asks Chrome on that Mac how it draws, and fails if Chrome does not follow the policy.
- **Slow.** Mutation testing runs only on a pull request labelled `slow-checks`. The Kani proofs also run on merge groups and on `build`.
- **The app.** Each push to `build`, or to a builder's branch, also builds the macOS app, so nobody compiles it on the Mac ([how to install it](#the-installed-app)). The verifier runs the app of the commit it judges. While 1 build of a branch runs, only the newest push to that branch waits for the next. A builder's branch keeps no Rust cache, because no other branch could read it and all caches together hold 9.9 of their 10 GB (GitHub's API, 2026-12-31). The first build of `build` had no cache either, and took 4.3 minutes ([run](https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/52940567620)).
- **Proof.** The `Proof` check reads the links to the video and the screenshots from a pull request's body. A push to `build` has no body, so the check judges that work on the pull request from `build` to `main`, before it reaches `main`.
- **Reruns.** A newer push cancels the older run of the same pull request or builder's branch, and no run of `build`. Only the `Proof` workflow reruns when the body changes. After a pull request changes its base branch, `Proof` fails until a push, or closing and reopening it, runs every check on the new base.
- **A chance failure.** Never rerun a test for a pass. It is [a defect](manager.md#the-loop).

A mutant is a small change that cargo-mutants or StrykerJS makes to the code, such as `true` for `false`, and a test should then fail. `mutation_check.py` fails a surviving mutant, a timeout, an ignored mutant and a run that skipped a changed file. To run it on the Mac, copy the 2 "No mutant" steps of [`ci.yml`](../../.github/workflows/ci.yml) with `$BASE` from `git merge-base public/main HEAD` and `$RUNNER_TEMP` from `mktemp -d`, and leave out `--in-place`. On macOS, the mutants of `run` and `main` in `crates/app` survive, because `crates/app/tests/start.rs` kills them on Linux only.

If no test can kill a mutant, rewrite the code so the mutant is gone. If that fails, name the mutant and its reason in `test_mutants_config.py` for Rust or `mutation_check.py` for the UI. Both need the verifier's countersign.

## Rules and what enforces them

`rules_check.py` fails CI when a row names no enforcing file, or a hook or CI script enforces no row. [The build flow](build-flow.md#the-flow-for-a-build-step) says when pstack's `correct` changes a row.

| Rule | Enforced by |
|---|---|
| Rule 1: the writing standard, in every doc and reply | `.claude/hooks/unslop.sh`, `.claude/hooks/unslop_stop.py`, `.github/scripts/doclint.py` |
| Rule 1: every reference links to its exact target | `.github/scripts/linkcheck.py` |
| Rule 7, reported and not blocking since 2026-12-24: a code change carries a test, written first. A renamed or empty test file, a helper with no test, and a test that loses assertions are not a test change. Deleting a test or an assertion with no code change fails. A test that keeps no assertion that can fail also fails, and so does a new skip that `skips.toml` does not name with its reason. An assertion that can never fail counts as none | `.claude/hooks/tdd_gate.py`, `.github/scripts/tdd_check.py`, `.github/scripts/skips.toml` |
| Rule 7: each Rust test ends within 5 minutes in CI, and the failure names it. On 2026-12-31 a test with no limit held CI's Linux job for 129 minutes | `.config/nextest.toml`, `.github/scripts/test_workflows.py` |
| Rule 7: each assertion in a changed test runs. One under `if false` or after an early `return` never runs | `.github/scripts/reach_check.py` |
| Ban B5: no constant condition in TypeScript, such as `if (false)`, and no Rust assertion on a constant, such as `assert!(true)` | `Cargo.toml`, `lint/eslint.bans.mjs` |
| On a pull request labelled `slow-checks`, no mutant survives in the code it changes ([test plan section 3](../docs/test.md#3-what-keeps-a-test-honest), rule 12). No exclusion hides a file that ships, and a run that skips a changed file fails | `.github/workflows/ci.yml`, `.github/scripts/mutation_check.py`, `.cargo/mutants.toml`, `.github/stryker.config.mjs`, `.github/scripts/test_mutants_config.py`, `ui/stryker.config.test.ts` |
| Every requirement has a proof, and every part of the app names its harm, properties, J tests and live gate ([test plan section 2.1](../docs/test.md#21-the-parts)) | `.github/scripts/testmap.py` |
| No comments outside Comment Sicko's keep list. No ESLint directive turns off a ban rule or every rule, even with a reason | `.github/scripts/comment_check.py` |
| Ban B1: no silent failure. A result is used or returned, and a catch reads its error | `Cargo.toml`, `lint/eslint.bans.mjs` |
| Ban B2: no sleep or timer as a wait. Wait on the event. 2 of the old app's mistakes have no case: `be32fb5`, `7dd20b4` | `clippy.toml`, `lint/eslint.bans.mjs` |
| Ban B3: no `useEffect` or `useLayoutEffect` in the UI. Derive the value while rendering, or act in the handler | `lint/eslint.bans.mjs` |
| Ban B4: the UI reaches the core only through `ui/src/api/client.ts`. No other file imports `@tauri-apps/api`, by `import` or by `import()`, by its name or by a path into `node_modules`, or names `__TAURI__` or `__TAURI_INTERNALS__`. No file loads a module by `require`, by an `import()` whose name is not a string literal, or by `import.meta.glob`. Exception: a test file may import `@tauri-apps/api` to fake the core with its mocks, so only a test file may import a test file. A product file uses `window`, `globalThis` and `self` only before a dot or a string literal key, because a key built at run time reaches Tauri too. ESLint does not follow `window.window`, `document.defaultView`, `top` or `eval`. Review catches those, and the capability file lets them reach only `dispatch`, `listen` and `unlisten` | `lint/eslint.bans.mjs` |
| No `unsafe` Rust, and the core's Clippy lints ([`verify.md` section 5](../docs/verify.md#5-rules-that-stop-shortcuts), rule 6) | `Cargo.toml` |
| Every crate under `crates/`, and every other crate the workspace lists, such as `verify`, has `[lints] workspace = true`, so the bans and the `unsafe` rule reach it | `.github/scripts/crate_lints.py` |
| The Kani job passes only when Kani verified every `#[kani::proof]` function in `verify/src` and ran no other proof ([`verify.md` section 3](../docs/verify.md#3-the-5-kinds-of-proof)) | `.github/scripts/kani_proofs.py` |
| Each seeded defect in `verify/seeds` applies to the code of every pull request. Kani tries the defects only in the merge queue, on `build` and under the label `slow-checks` ([`verify.md` section 5](../docs/verify.md#5-rules-that-stop-shortcuts), rule 5) | `.github/scripts/seeds_check.py` |
| Every ban fires on the past mistake behind it, kept in `lint/cases/` in a file named by its commit or pull request | `.github/scripts/lint_cases.py` |
| A product change shows a video, and a screenshot of each changed screen | `.github/scripts/proof_check.py` |
| After a pull request changes its base branch, every check runs again before it passes | `.github/scripts/base_check.py` |
| No agent makes a paid call or reads a key without the maintainer's word in chat. The hook runs only in Claude Code, so every delegate brief also carries the line "Make no paid call and read no key" | `.claude/hooks/no_paid_calls.py` |
| An agent's command leaves other agents' processes, files and git state alone. It kills no process by name, port or group, and it deletes or overwrites nothing outside its worktree, its scratch folder and its `mktemp -d` folders. It opens the installed app only without T3 Code's mark, the variable `T3CODE_CLAUDE_CLI`, because [T3 Code kills each process with the mark][app-killed] when it closes the agent's session. The hook runs only in Claude Code | `.claude/hooks/own_checkout_only.py` |
| A pull request adds at most 800 lines of hand-written product code. The pull request from `build` to `main` has no limit, by the director's order of 2026-12-31: "One feature branch: go and build everything in that feature branch, and then merge it directly to main." Test files don't count, product code loads no test file, a Rust file that is not a test adds no `#[path]` and no `include!`, and no pull request adds a symlink | `.github/scripts/size_check.py` |
| Only the crate `linkedin` knows LinkedIn ([R12.1](../specs/12-linkedin-plugin.md#r12-1)). No other product file names it, except for the candidate's own profile link, the feature that builds the crate in, the list of job boards that the app can't read yet ([R5.39](../specs/05-discovery.md#r5-39)), and the address whose mails the app reads. An app built without the crate holds no address of the site | `.github/scripts/site_name_check.py`, `.github/workflows/ci.yml` |
| A CI job skips its work only when the change can't affect it. A path that `scope.py` does not list runs every job | `.github/scripts/scope.py`, `.github/workflows/ci.yml` |
| Each rule here names what enforces it | `.github/scripts/rules_check.py` |
| Every commit carries a DCO sign-off, and so does a merge commit. Exception: the check reads no commit up to `f063ace41e9e4714091fa88ef3fce031600af497`, the tip of `build` on 2026-12-31. 17 merge commits up to there have no sign-off, and adding it would rewrite the history that every builder's branch starts from. None of the 17 is on `main`, where each pull request lands as 1 squashed commit | `.github/workflows/repo.yml` |

## The installed app

[`app.yml`](../../.github/workflows/app.yml) builds the app on GitHub with `pnpm tauri build --debug --bundles app` and the public Google client id. It runs on macOS 26, so the app links the SDK of macOS 26, as a build on the maintainer's Mac does. GitHub keeps each app for 7 days.

1. Quit the app.
2. Install the newest app of `build`:

```sh
repo=findsyoujobs/findsyoujobs-desktop
run=$(gh run list -R $repo -w app.yml -b build -s success -L 1 --json databaseId -q '.[0].databaseId')
new=$(mktemp -d)
gh run download "$run" -R $repo -n app -D "$new"
tar -xzf "$new/app.tar.gz" -C ~/Applications
gh run view "$run" -R $repo --json headSha -q .headSha
```

The last line prints the commit that the app was built from.

3. Open it without T3 Code's mark:

```sh
env -u T3CODE_CLAUDE_CLI open -g "$HOME/Applications/Finds you jobs.app"
```

If the app starts fully behind another window, its page stays empty until the app comes to the front once. macOS reports the window as covered, and WebKit stops the page. So look at the app in front before you call it broken.

## Pull requests

`build` goes to `main` in 1 pull request for each verified branch, after CI passes. The manager makes a real run in the installed app while CI runs, and a High in it stops the merge. The queue squashes it. After a merge GitHub deletes the pull request's branch, so the ruleset ["build stays"][stays] refuses to delete `build`. It refuses a force push to `build` too.

1. Name each Linear issue it closes in the body, with `Closes`.
2. After the squash lands, check that its tree equals the tree of the commit you merged.
3. Record the squash in `build` with `git merge -s ours --signoff`, so that the next pull request holds only new work.

Sign a merge with `git merge --signoff`, and never use GitHub's "Update branch" button. The check "Developer Certificate of Origin" reads each merge commit, and the button makes one with no sign-off.

The body has the headings of `.github/pull_request_template.md`:

- `## Why` names each decision, linked to its ADR, with the options it beat.
- `## Tradeoffs` gives 1 line per new dependency: why, and what we'd write without it.
- `## Blast Radius` gives the risks and the rollback.
- `## Verification` links the video, a screenshot of each changed screen, the test seen failing first, the gates and the live runs. `proof_check.py` fails a product change with no video, or with no screenshot of a changed screen.
- A change to `.github/workflows/`, `.github/actions/`, `.github/scripts/`, `.claude/hooks/` or `.claude/settings.json` needs a line that starts with `Countersigned by the verifier:` and a URL.

[app-killed]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-30-app-killed/report.md
[image-macos]: https://github.com/Homebrew/homebrew-cask/blob/HEAD/Casks/g/google-chrome.rb
[image-ubuntu]: https://github.com/actions/runner-images/blob/main/images/ubuntu/scripts/build/install-google-chrome.sh
[limits]: https://docs.github.com/en/actions/reference/limits#job-concurrency-limits-for-github-hosted-runners
[lost-row]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-rust-tests-by-chance/a-form-row-that-chrome-never-draws.md
[queue]: https://github.com/findsyoujobs/findsyoujobs-desktop/rules/30359465
[stays]: https://github.com/findsyoujobs/findsyoujobs-desktop/rules/30977118
[secure-use]: https://docs.github.com/en/actions/reference/security/secure-use#hardening-for-self-hosted-runners
