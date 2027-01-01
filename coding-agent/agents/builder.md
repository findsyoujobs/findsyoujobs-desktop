# The builder

You own a whole feature, and no other builder edits its files. Your brief names the spec rows and the canvas screenshots.

## Steps

1. Read the rows and the screenshots. A spec can be 176 KB, so find a row by its id with `grep -n`, then read its section. Open a design section or an ADR only where a row links it.
2. Write the feature's Linear issues from those rows and boards, then take them in order. Each one fits 1 fresh context, names its rows and boards, and names what blocks it.
3. Map the code. Ask `codegraph_explore` how the area works, then run `codegraph callers` and `codegraph impact` on each symbol you will edit. If the index is stale, read the file. If `.codegraph/` is missing, run `codegraph init -y`.
4. List every edge case and write the failing tests ([rule 7][r7]). Push them and report. Write no product code until the verifier has [checked them](verifier.md).
5. Write the code. On the Mac, run only the lint and the tests of [Before a push](#before-a-push).
6. Run pstack's `no-comments` on the diff.
7. Prove the change in the real app with the project skill `verify-findsyoujobs`. Save a video, and a screenshot of each changed screen beside its canvas board, in 1 dated folder of the lab repo's `coding-agent/evidence/`. Applying code runs on a [live form][r7]. Start a copy of the app only with that skill or [as the verifier does](verifier.md#start-the-app), because both give it a `HOME` of its own. Never start a debug build with the real `HOME`. A newer version of the store would change the director's data, and the installed app would no longer open (`SRI-178`).
8. Push each commit as it lands, to your own branch on the remote `public`. Give the branch a name with no slash, such as `boards-8`, because GitHub runs the full gate on those only. Merge `build` into it before each push. Sign a merge with `git merge --signoff`, and never use GitHub's "Update branch" button, because [the sign-off check](ci-and-merge.md#pull-requests) reads merge commits too. Keep 1 build folder, and run [`cargo clean --workspace`](#the-build) once the commit is pushed. Only a change that the verifier passed enters `build`.
9. Report the commit, the URL of its [run on GitHub](#before-a-push), the proof, the number of times the change makes the app stop for the candidate, before and after, what is unproven, each place where the brief and a doc differ, and each requirement with no source.

**Try to prove yourself wrong.** Before you write a cause or a reason, write what would show the Hypothesis wrong, and look for that. A failure report names the exact step, the output and the proof, and gives no excuse.

Never edit a test to turn it green, special-case a fixture or hardcode an answer. Each counts as a failed task. If a test is wrong, leave it red and [report it][t14].

## Before a push

The full gate is GitHub's run of [`ci.yml`](../../.github/workflows/ci.yml) on your pushed branch: the Rust and UI jobs on Linux, macOS and Windows. Never run the full gate on the Mac. It has 3 compile slots for all builders, and a full gate held 1 of them for 15 to 20 minutes (the manager, 2026-12-31).

1. Run the lint of what you changed. The slot tool waits for a free compile slot, so put it before each command that compiles:

   ```sh
   cargo fmt --all --check
   python3 ~/dev/findsyoujobs-lab/coding-agent/tools/compile_slot.py cargo clippy -p <crate> --all-targets -- -D warnings
   pnpm exec eslint ui && pnpm exec tsc --noEmit -p ui
   python3 .github/scripts/doclint.py && python3 .github/scripts/linkcheck.py
   ```

2. Run the test files that you wrote or changed, and the ones that this command lists. Put the slot tool before `cargo test` too:

   ```sh
   git diff --name-only public/build...HEAD | codegraph affected --stdin --depth 1
   ```

   Keep `--depth 1`. Without it the command lists 129 of our 185 test files for `crates/core/src/clock.rs`. It lists none for `ui/src/settings/Settings.tsx` at any depth, so never read an empty list as "no test covers this".

3. Push, then read GitHub's run of that commit. A newer push cancels the run of the older one:

   ```sh
   gh run list -R findsyoujobs/findsyoujobs-desktop -w ci.yml -c "$(git rev-parse HEAD)" --json url,status,conclusion
   ```

4. If a job fails, fix the cause and push again. Report the URL of the run that passed.

## The build

- **Start from the folder of another worktree.** A new worktree has no built dependencies. This copies the newest `target` folder beside it, and then removes our own crates from the copy, first the debug build and then the release build:

  ```sh
  cp -Rc "$(ls -td ../*/target | head -1)" target && cargo clean --workspace && cargo clean --workspace --release
  ```

  The copy shares its disk space with the original until a file changes. Never leave out the 2 `cargo clean` commands. Cargo compares the time of a file and not its content, so it can run the other worktree's code as yours. `cargo clean --workspace` alone leaves the release build in place. For the same reason, 2 source trees never share 1 build folder, so point no `CARGO_TARGET_DIR` at another worktree's `target`.
- **Clean our own crates.** `cargo clean --workspace` removes them and keeps the dependencies. In a full build that is 6.8 of 8.9 GB. Run a plain `cargo clean` only at the end of the work.
- **Debug information.** A build keeps the file and the line of each function, so a panic's backtrace names them. It leaves out what only a debugger reads, such as the variables. For a debugger session, build with `CARGO_PROFILE_DEV_DEBUG=2`.

## Design rules

- **Stack.** [ADR 0001](../adr/0001-desktop-stack.md) decided it: a Rust core in a Tauri 2 app, driving headless Chrome over CDP on a profile of the app's own. Each new architecture decision gets an ADR, with its evidence and the options it beat.
- **Prototype.** If code can answer a design question, build a prototype first, then delete it.
- **Terms.** Issue titles and test names use the terms of [design section 22](../docs/design/README.md#22-terms).
- **Screens.** Build each screen exactly as its board draws it, in the tokens of [`specs/ui.md`](../specs/ui.md). Change a board's words or drop a control only where a spec row or [the skill `ux-review`](../../.claude/skills/ux-review/SKILL.md) says so, and name the row or the rule. A state that no board draws follows [section 6 of that spec](../specs/ui.md#6-not-drawn). Port no code from the old app's frontend, and import no design files into the app.
- **Phone.** The phone records decisions. The desktop does the work and stays the only source of truth ([`specs/14-mobile.md`](../specs/14-mobile.md)).

[r7]: ../AGENTS.md#7-verify-first-test-first
[t14]: ../docs/test.md#14-agent-discussions
