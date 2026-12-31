# Plan: step 1, the skeleton

**What changes.** The repo gets its first product code: a signed Tauri 2 app with a Rust core that opens a window with the sidebar and Settings. Before any screen, it gets the test rig that drives the real window, so every later pull request is proved the way a candidate would use it. The requirements are in [spec 01][spec01], and the tests are the J0 and J1 rows of [the test plan][j1].

The audit of 2026-12-23 found conflicts between spec 01, the test plan and the screens canvas. Linear SRI-29 lists them. This plan settles each one, and pull request P1.0 writes the rulings into spec 01 and the test plan.

## Rulings

Rulings 1 to 7 are the coordinator's, made from the docs, and can be undone. The maintainer approved rulings 8, 9 and 10 and the screens on 2026-12-23.

| # | Conflict | Ruling |
|---|---|---|
| 1 | Spec 01 tests screens with Playwright through a dev bridge. The test plan says every J test drives the real window through the OS accessibility API | The test plan wins, as its [section 6.1][t61] says. Step 1 builds no dev bridge and no Playwright setup. T1.5 becomes the rig. Vitest stays for unit tests of UI logic |
| 2 | Which code runs the driver's 8 verbs: xa11y, verbs written by hand, or Tauri's WebDriver tool | P1.2 measures the 3 candidates on the empty app of P1.1, on macOS, Windows and Linux hosted runners, and records the pick in ADR 0002. The lab already drove a Tauri window with xa11y on all 3 |
| 3 | J1.1 expects 5 nav items in step 1. Spec 01 shows a nav item only once its screen exists | Spec 01 wins. J1.1 checks the bottom row and Settings in step 1, and each later step's J rows add that step's nav item |
| 4 | J1.4, the second launch, is automated in the test plan and manual in spec 01 | Automated, by the rig's `launch` verb |
| 5 | J1.17 opens screens of later steps | Step 1 checks the words of [R1.20][r1-20] on its own screens. Each later step's J rows check its own |
| 6 | R1.7 names the dev bridge | R1.7 now says: the 7 test seams compile only under the `test-seams` feature, and J1.13 proves the release build ignores them |
| 7 | The test plan makes a second model block a merge. The build flow has no such step | T3 Code offers Grok as a delegate. Each code pull request gets 1 Grok review before the verifier's verdict. P1.0 adds the step to the build flow |
| 8 | The UI framework. ADR 0001 names none | Decision (maintainer, 2026-12-23): React 19, TypeScript, Vite and Tailwind 4, as spec 01 has them. ADR 0002 records it with the driver |
| 9 | Settings in step 1. Spec 01 has "Appearance" and "About". The canvas has "General", with theme and language, and "About" | Decision (maintainer, 2026-12-23): the canvas wins wherever it and `specs/ui.md` disagree, and it is the source for every user flow and screen. Linear SRI-24 syncs `specs/ui.md` to it |
| 10 | The update check. R1.12 checks only when the candidate asks. The canvas draws a picker with "Install them for me" | Decision (maintainer, 2026-12-23): keep R1.12 in v0.1.0, with 1 "Check for updates" button. [`VALUES.md`][values] item 7 lets nothing leave the machine without an opt-in |

## Pull requests, in landing order

Each pull request is 1 Linear issue and 1 worker in its own worktree. P1.0 and P1.1 start at once. Each other pull request waits only for the ones named in "After".

| ID | The change | After | Waits for the maintainer |
|---|---|---|---|
| P1.0 | Spec 01, the test plan's J1 rows and the build flow follow the rulings above. The check holes of SRI-29 close: a README under `tests/` no longer counts as a test, a workflow edit needs the verifier's countersign, and `.sql` and `.toml` are gated | none | No |
| P1.1 | T1.1. The Cargo workspace, `crates/app`, `crates/core`, `ui/`. An empty window with the name and identifier of [R1.15][r1-15]. CI: fmt, Clippy with the workspace bans, ESLint with the bans, `cargo test`, `tsc`, on 3 OSes. A check fails a product crate with no `[lints] workspace = true` | none | No |
| P1.2 | The rig. The 8 verbs on 3 OSes, ADR 0002, the data folder and network seams, the window recorder, checks I1, I2, I3 and I8, and rig rows J0.1, J0.5, J0.6, J0.8, J0.9. A J job on 3 OSes, added to branch protection | P1.1 | No |
| P1.3 | T1.2. The dispatcher, `ErrorCode`, `CoreError`, `app.info`, `app.ready`, the events channel. P11 as a Kani proof with its seeded defect, and the Kani job | P1.1 | No |
| P1.4 | T1.3. `crates/schema`, `pnpm codegen`, the typed UI client over Tauri's `invoke` | P1.3 | No |
| P1.5 | T1.8. Single instance, `open_external`, the CSP. P20 as a Kani proof, J0.10, J1.4, J1.5, J1.6 | P1.2, P1.3 | No |
| P1.6 | T1.4. The shell: tokens, fonts, icons, Casey, the sidebar, Settings, 13 languages, right-to-left. J1.1 to J1.3, J1.14 to J1.17, and screen monitor layers 1 and 2 | P1.2, P1.4 | No. It also waits for SRI-24, the sync of `specs/ui.md` to the canvas |
| P1.7 | T1.7. The budget tool, its CI job and the first `budget.json`. J1.12 | P1.2 | No |
| P1.8 | T1.9. The release pipeline, the updater, the About update flow. J1.7 to J1.11, J1.13 | P1.6, P1.7 | No. The coordinator sets the 8 secrets from the Developer ID certificate in this Mac's keychain and creates the public repo `findsyoujobs-releases` |
| P1.9 | cargo-mutants on every file a P property covers, changed or not, in each pull request ([test plan section 3][t3-rule12], rule 12). The coverage records with J0.14, `testmap.py --code`, and `/create-verification-skill`. SRI-54 already runs cargo-mutants and StrykerJS on the code each pull request changes | P1.6 | No |

## The boxes each pull request ticks

A pull request merges only with all of these ticked in its `## Verification`:

- [ ] Each new test was seen failing first, for the right reason, and the output is linked.
- [ ] Unit: `cargo test` and `vitest` pass on 3 OSes.
- [ ] Live: the J rows it names pass against the built app, with the window recording linked. A pull request with no screen links the J report.
- [ ] Perf: from P1.7 on, `budget.json` is no more than 20% worse than `main`. Before P1.7, the pull request records the release build's size.
- [ ] 1 Grok review, with each finding answered.
- [ ] A fresh verifier's `PASS`, at the head commit.

## What breaks this plan

- **The driver can't do a verb on 1 OS.** The lab found that xa11y can't read a paragraph's text on Linux and can't type into a background window on macOS. P1.2's measurement decides whether a verb is written by hand for that OS.
- **Hosted macOS runners can't grant the accessibility permission.** The lab's 3 OS run passed on hosted runners. If a runner image changes that, the macOS J job has no other machine in CI, because the public repo never gets a self-hosted runner ([test plan section 2.2](../docs/test.md#22-the-layers-of-proof-for-1-change)).
- **The enterprise trial ends 30 days after it started.** Branch protection on a private repo ends with it, before v0.1.1.
- **1 login.** The verifier's verdict is a rule the coordinator follows. GitHub enforces only the CI checks.

## What it assumes

- The maintainer's "go" of 2026-12-23 covers every pull request of this plan.
- Step 1 builds no nightly workflow, so the nightly rows J0.2, J0.4 and J0.7 run nowhere yet.

## What no test covers after step 1

- The DMG's icon layout, unsolved in the old app.
- An update across 2 real releases on a Mac that never ran a dev build. P1.8 runs it once by hand, with a recording.

[spec01]: ../specs/01-skeleton.md
[j1]: ../docs/test.md#111-step-1-the-skeleton
[t61]: ../docs/test.md#61-the-test-contract
[t3-rule12]: ../docs/test.md#3-what-keeps-a-test-honest
[r1-15]: ../specs/01-skeleton.md#r1-15
[r1-20]: ../specs/01-skeleton.md#r1-20
[values]: ../VALUES.md#what-we-stand-for
