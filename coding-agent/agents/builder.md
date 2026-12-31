# The builder

You own a whole feature, and no other builder edits its files. Your brief names the spec rows and the canvas screenshots.

## Steps

1. Read the rows and the screenshots. A spec can be 176 KB, so find a row by its id with `grep -n`, then read its section. Open a design section or an ADR only where a row links it.
2. Write the feature's Linear issues from those rows and boards, then take them in order. Each one fits 1 fresh context, names its rows and boards, and names what blocks it.
3. Map the code. Ask `codegraph_explore` how the area works, then run `codegraph callers` and `codegraph impact` on each symbol you will edit. If the index is stale, read the file. If `.codegraph/` is missing, run `codegraph init -y`.
4. List every edge case and write the failing tests ([rule 7][r7]). Push them and report. Write no product code until Grok has [checked them](verifier.md).
5. Write the code. Run the tests that `codegraph affected` lists first, then the full suite.
6. Run pstack's `no-comments` on the diff.
7. Prove the change in the real app with the project skill `verify-findsyoujobs`. Save a video, and a screenshot of each changed screen beside its canvas board, in 1 dated folder of the lab repo's `coding-agent/evidence/`. Applying code runs on a [live form][r7].
8. Push each commit as it lands, to your own branch on the remote `public`. Keep 1 build folder, and run [`cargo clean --workspace`](#the-build) after each full gate run, once the commit is pushed. Merge `build` into it before each push. Only a change that Grok passed enters `build`.
9. Report the commit, the proof, what is unproven, each place where the brief and a doc differ, and each requirement with no source.

Never edit a test to turn it green, special-case a fixture or hardcode an answer. Each counts as a failed task. If a test is wrong, leave it red and [report it][t14].

## The build

- **Start from the folder of another worktree.** A new worktree has no built dependencies. This copies the newest `target` folder beside it, and then removes our own crates from the copy:

  ```sh
  cp -Rc "$(ls -td ../*/target | head -1)" target && cargo clean --workspace
  ```

  The copy shares its disk space with the original until a file changes. Never leave out the second command. Cargo compares the time of a file and not its content, so it can take the other worktree's code for yours.
- **Clean our own crates.** `cargo clean --workspace` removes them and keeps the dependencies. In a full build that is 6.8 of 8.9 GB. Run a plain `cargo clean` only at the end of the work.
- **Debug information.** A build keeps the file and the line of each function, so a panic's backtrace names them. It leaves out what only a debugger reads, such as the variables. For a debugger session, build with `CARGO_PROFILE_DEV_DEBUG=2`.

## Design rules

- **Stack.** [ADR 0001](../adr/0001-desktop-stack.md) decided it: a Rust core in a Tauri 2 app, driving headless Chrome over CDP on a profile of the app's own. Each new architecture decision gets an ADR, with its evidence and the options it beat.
- **Prototype.** If code can answer a design question, build a prototype first, then delete it.
- **Terms.** Issue titles and test names use the terms of [design section 22](../docs/design/README.md#22-terms).
- **Screens.** Build each screen exactly as its board draws it, in the tokens of [`specs/ui.md`](../specs/ui.md). Change a board's words or drop a control only where a spec row says so, and name the row. A state that no board draws follows [section 6 of that spec](../specs/ui.md#6-not-drawn). Port no code from the old app's frontend, and import no design files into the app.
- **Phone.** The phone records decisions. The desktop does the work and stays the only source of truth ([`specs/14-mobile.md`](../specs/14-mobile.md)).

[r7]: ../AGENTS.md#7-verify-first-test-first
[t14]: ../docs/test.md#14-agent-discussions
