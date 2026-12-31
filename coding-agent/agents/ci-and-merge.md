# CI and merges

Read this file when you own CI, or when you merge. The code and its pull requests are in `findsyoujobs/findsyoujobs-desktop`, public, which this Mac's checkouts call the remote `public`. Report back in a few lines.

## CI

CI runs on each push to a pull request, on each merge group, and on each push to `build` or to a builder's branch. A merge group is the commit that GitHub's merge queue builds: `main`, the pull requests ahead, and this one. If it passes, that same commit becomes `main`, so a push to `main` runs no check again.

- **Required.** `main` requires 15 checks (GitHub's settings, 2026-12-31). The size job is not 1 of them, so [`size_check.py`](../../.github/scripts/size_check.py) turns red above 800 lines of product code and blocks nothing. The pull request from `build` to `main` has no limit.
- **A builder's branch.** The full gate is GitHub's run of [`ci.yml`](../../.github/workflows/ci.yml) on the pushed branch. On the Mac, a builder and the integrator run only the lint and the tests of [Before a push](builder.md#before-a-push), through the slot tool. GitHub runs the Rust and UI jobs on each push to a branch with no slash in its name, such as `boards-8`. Give the branch of a pull request a slash, such as `ci/cache`. Without one its jobs run twice, once for the push and once for the pull request.
- **Machines.** 1 run on a builder's branch uses 7 machines at most, 2 of them with macOS. Our organisation has GitHub's Enterprise plan (GitHub's API, 2026-12-31), which runs [500 jobs at once, 50 of them on macOS][limits]. They cost nothing, because the repo is public.
- **Compared.** A check that reads the change compares `HEAD` with `HEAD^1`, the `main` that GitHub merged the pull request into. So it judges the pull request's own change only. On a push to `build` it compares with the commit before the push, and on a builder's branch with the commit where the branch left `build`.
- **Skipped.** A job that a change can't affect skips its work and passes ([`scope.py`](../../.github/scripts/scope.py)).
- **The reach check.** The job `Each assertion in a changed Rust test runs` runs the tests of each changed crate a second time, with a mark at each assertion. It runs beside the `Rust` jobs, so none of them waits for it.
- **Kept.** Both Rust jobs start from dependencies that are already built. When a push to `main` changes them, [`cache.yml`](../../.github/workflows/cache.yml) builds them again for each operating system. The jobs build our own crates each time. The Linux jobs install their 139 Debian packages from the cache too, through [the action `debian-packages`](../../.github/actions/debian-packages/action.yml). On 2026-12-31 Ubuntu's mirror took up to 17 minutes to send them. A new machine image has other packages, so its first job downloads a new set.
- **The time limit.** `cargo-nextest` runs each Rust test in its own process. It ends a test after 5 minutes, names it, and runs the rest ([`.config/nextest.toml`](../../.config/nextest.toml)). For the same limit on your machine, install `cargo-nextest` and run `cargo nextest run`.
- **The order.** `cargo-nextest` starts the programs in the order of their names, so the migration proof `p22_migrations` started last. On Windows it then ran alone for 126 s while 3 of 4 processors had no test ([job 163920270730](https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/52945004627/job/163920270730)). Its `priority` in [`.config/nextest.toml`](../../.config/nextest.toml) now starts it first. Give one to any other test that still runs when the rest have ended.
- **The Windows disk.** On GitHub's Windows machines the tests write to `D:`, by the variable `TMP`. The tests took 453 to 483 s with their files on `C:` and 243 to 251 s with them on `D:` ([run 52928370102](https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/52928370102)). A disk in memory saved 5% on Linux and nothing on macOS, so those 2 keep their own temp folder.
- **Slow.** Mutation testing runs only on a pull request labelled `slow-checks`. The Kani proofs also run on merge groups and on `build`.
- **The app.** Each push to `build` also builds the macOS app, so nobody compiles it on the Mac ([how to install it](#the-installed-app)). While 1 build runs, only the newest push waits for the next.
- **Proof.** The `Proof` check reads the links to the video and the screenshots from a pull request's body. A push to `build` has no body, so the check judges that work on the pull request from `build` to `main`, before it reaches `main`.
- **Reruns.** A newer push cancels the older run of the same pull request or builder's branch, and no run of `build`. Only the `Proof` workflow reruns when the body changes. After a pull request changes its base branch, `Proof` fails until a push, or closing and reopening it, runs every check on the new base.
- **A chance failure.** Never rerun a test for a pass. It is [a defect](manager.md#the-loop).

A mutant is a small change that cargo-mutants or StrykerJS makes to the code, such as `true` for `false`, and a test should then fail. `mutation_check.py` fails a surviving mutant, a timeout, an ignored mutant and a run that skipped a changed file. To run it on the Mac, copy the 2 "No mutant" steps of [`ci.yml`](../../.github/workflows/ci.yml) with `$BASE` from `git merge-base public/main HEAD` and `$RUNNER_TEMP` from `mktemp -d`, and leave out `--in-place`. On macOS, the mutants of `run` and `main` in `crates/app` survive, because `crates/app/tests/start.rs` kills them on Linux only.

If no test can kill a mutant, rewrite the code so the mutant is gone. If that fails, name the mutant and its reason in `test_mutants_config.py` for Rust or `mutation_check.py` for the UI. Both need the verifier's countersign.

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

## Pull requests

`build` goes to `main` in 1 pull request for each verified chunk, after CI passes and the manager made a real run in the installed app. The queue squashes it.

1. Name each Linear issue it closes in the body, with `Closes`.
2. After the squash lands, check that its tree equals the tree of the commit you merged.
3. Record the squash in `build` with `git merge -s ours`, so that the next pull request holds only new work.

The body has the headings of `.github/pull_request_template.md`:

- `## Why` names each decision, linked to its ADR, with the options it beat.
- `## Tradeoffs` gives 1 line per new dependency: why, and what we'd write without it.
- `## Blast Radius` gives the risks and the rollback.
- `## Verification` links the video, a screenshot of each changed screen, the test seen failing first, the gates and the live runs. `proof_check.py` fails a product change with no video, or with no screenshot of a changed screen.
- A change to `.github/workflows/`, `.github/actions/`, `.github/scripts/`, `.claude/hooks/` or `.claude/settings.json` needs a line that starts with `Countersigned by the verifier:` and a URL.

[limits]: https://docs.github.com/en/actions/reference/limits#job-concurrency-limits-for-github-hosted-runners
