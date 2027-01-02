# Verification: how each requirement is proved

This file says how each requirement of v0.1.0 and v0.1.1 is proved, and which file holds the proof. The end-to-end tests stay in [`test.md`][testplan]. This file adds the formal checks and the rules that stop a coding agent from skipping work. [`test.md` section 2.1][t21] lists every part of the app with its requirements, properties and J tests.

A **requirement** is a numbered row such as R5.7 in [`specs/`][specs]. A **J test** drives the built app through its screen ([`test.md` section 11][t11]). A **property** is a P row in [section 4][v4]: a statement that holds for every input, checked by a tool that tries all inputs up to a bound or every order of events in a model.

## Contents

1. [Rattle and AnTT][v1]
2. [What exists, and what this file adds][v2]
3. [The 5 kinds of proof][v3]
4. [The properties][v4]
5. [Rules that stop shortcuts][v5]
6. [The requirements, by capability][v6]
7. [What breaks this plan][v7]

## 1. Rattle and AnTT

**What they are.** Rattle is Anthropic's research language: "a Rust-like, dependently-typed language" whose proofs reach the x86 machine code ([the Rattle repo][rattle]). AnTT is "the dependent type theory and proof assistant in which contracts and proofs are written" (same page). A function carries `requires` and `ensures` clauses, and code that can't be proved does not build. The repo says it is for the age "when LLMs write most code" (same page).

**Why the app can't use them now.** Each reason is a quote from the repo, read on 2026-12-20.

- "We currently only support x86-64 Linux with no glibc" ([Rattle's README][rattle-readme], read on 2026-12-22). The app ships on macOS, Windows and Linux with glibc.
- "Research preview. Not maintained and not accepting contributions", and "Please do not use either for production use cases" ([the Rattle repo][rattle]).
- It has no package manager: "We also don't have procedural macros, build scripts or a package manager" ([the Rattle guide][rattle-guide]). The app needs Tauri, SQLite and a CDP client from crates.io.
- Foreign code enters as an axiom: "one false axiom voids every guarantee, including memory safety" ([the threat model][rattle-threat]). The app's core calls SQLite, the OS keychain and Chrome.

**What the app takes from them.** A property is written before the code, as a contract a tool checks, and the coding agent can't merge code that breaks it. [Section 3][v3] gets that from tools that run on the app's own Rust today.

**1 Rattle experiment, not a required layer.** The code agent writes a Rattle copy of the link check, [P20][p20], proves it, and compares it with the Rust function on 100,000 random inputs on a hosted Linux runner. The run records its build time and Actions minutes. It answers whether Rattle can serve as a proved reference in this project's CI. It proves nothing about the shipped code, so no pull request waits on it.

**When to look again (Hypothesis).** The v0.1.1 sync server is small, runs on Linux and only relays encrypted records. If Rattle leaves research preview and can open a socket, that server is the first part worth writing in it. Its guide says the library "can't start a process" and lists only "some system calls" ([the Rattle guide][rattle-guide]).

## 2. What exists, and what this file adds

[`test.md`][testplan] holds the J tests, the rig and the 16 rules that keep a test honest ([`test.md` section 3][t3]). This file adds the P properties of [section 4][v4] and the CI rules of [section 5][v5]. [`testmap.py`][testmap] fails CI when a requirement has no proof, when a test or a property cites a requirement no spec holds, or when an id is listed twice.

## 3. The 5 kinds of proof

Each requirement gets the strongest kind that fits it. A requirement with a P row needs its property to pass and its J tests to pass.

| Kind | What it proves | Tool | Where its files live | When it runs |
|---|---|---|---|---|
| Type rule | A wrong program does not compile, such as code that logs a secret | The Rust compiler, and Clippy with the lints of [section 5][v5] | The app repo | Every build |
| Proof | A pure function is right for every input up to a stated size | [Kani][kani], a bounded model checker for Rust | `verify/src/pNN_*.rs` | Each pull request, on the Linux runner |
| Model check | A protocol is right in every order of events: crashes, retries, duplicates, 2 routes | [Stateright][stateright], a model checker for Rust state machines | `verify/models/pNN_*.rs` | Each pull request |
| Property test | Code with a database or a parser holds a rule over thousands of random inputs | `proptest` | `verify/props/pNN_*.rs` | Each pull request, and 100 times more cases nightly |
| J test and live proof | The built app does it, read from outside the app | [`test.md`][testplan]'s rig, then the real site | `j/NN-<area>.spec.ts` | Each pull request, and live before a feature counts as done |

**Why the model checks run on models.** A model is a small copy of a protocol, so the checker can try every order of events. A model can drift from the code. So each model check also records its traces, and a property test replays them against the real code in the same file.

**Why a proof can't be weakened in passing.** Proofs and models live in the app repo beside the code. A change to an existing proof, bound or invariant loosens a gate, so it needs the verifier's countersign ([`test.md` section 3][t3], rule 1). Rule 3 below also fails a bound that shrinks without its comment.

**Dependencies.** Each is a dev dependency, never shipped in the app. Kani: without it, a property test samples inputs and can miss the 1 address or salary that breaks a rule. Stateright: without it, the crash and retry orders would be hand-written cases, and an untried order is the bug. `proptest`: without it, each data path needs hand-written cases for every malformed input.

## 4. The properties

Each property holds for every input in its domain. The file column names the file in the app repo. A property marked v0.1.1 ships with the phone app.

| ID | Property | Requirements | Method | File |
|---|---|---|---|---|
| <a id="p1"></a>P1 | For every IPv4 and IPv6 address and every redirect chain up to 5 hops, a request leaves only for a public address | [R5.7][sp5-7] | Proof of the address check, and a property test of the redirect chain | `verify/src/p01_public_address.rs` |
| <a id="p2"></a>P2 | Every posting has exactly 1 identity: its canonical URL or the SHA-256 of its normalized description. Normalizing twice equals normalizing once | [R5.8][sp5-8] | Proof | `verify/src/p02_identity.rs` |
| <a id="p3"></a>P3 | No scan, in any order of scans, writes a job whose URL has a tombstone | [R5.14][sp5-14] | Property test | `verify/props/p03_tombstone.rs` |
| <a id="p4"></a>P4 | The salary filter hides a posting only when its stated yearly maximum, converted, is under the floor. A posting with no pay always passes | [R5.10][sp5-10], [R5.11][sp5-11] | Proof | `verify/src/p04_salary_filter.rs` |
| <a id="p5"></a>P5 | Each sort keeps the same jobs, is the same on every run for the same input, and flipping it reverses every job that has a value. Jobs with no value stay last in both orders | [R5.34][sp5-34] | Property test | `verify/props/p05_sort.rs` |
| <a id="p6"></a>P6 | For every filter, sort and search text, the list, the tab counts and the fold equal a plain SQL read of the same database | [R5.29][sp5-29], [R5.33][sp5-33] | Property test against SQLite | `verify/props/p06_list_query.rs` |
| <a id="p7"></a>P7 | With a crash at any step, every operation ends in exactly 1 of done, failed, cancelled or interrupted, or from step 11 rests in Not confirmed until a read or the candidate settles it. None runs twice at once, and a retry is a new row | [R2.7][sp2-7], [R2.9][sp2-9], [R2.10][sp2-10], [R2.11][sp2-11] | Model check | `verify/models/p07_runner.rs` |
| <a id="p8"></a>P8 | A request from the candidate or Casey never waits behind the app's own backlog, and no lane runs more than its cap | [R2.13][sp2-13], [R2.14][sp2-14], [R3.14][sp3-14] | Model check | `verify/models/p08_lanes.rs` |
| <a id="p9"></a>P9 | With a crash between the submit click and its verify read, network loss, a retry, 2 tabs, 2 requesters for 1 job, or maintenance, the submit lands at most once per application, and a second click follows only a read that proved the first did not land. An unconfirmed run verifies before any new click. The model holds no rule outside the tables, and with the act key's index taken out it finds a double submit | [R2.41][sp2-41], [R2.43][sp2-43], [R2.12][sp2-12], [R9.7][sp9-7], [R9.8][sp9-8], [R11.16][sp11-16], [R11.28][sp11-28], [R11.31][sp11-31] | Model check | `verify/models/p09_submit_once.rs` |
| <a id="p10"></a>P10 | Each send is charged right before each click that can send it, the ledger never passes any cap per hour, day or week, and a refund needs proof the send did not land | [R2.29][sp2-29], [R2.30][sp2-30], [R12.5][sp12-5], [R12.6][sp12-6], [R12.10][sp12-10] | Model check | `verify/models/p10_send_caps.rs` |
| <a id="p11"></a>P11 | For every action, setting and requester, an irreversible action whose autopilot is off is refused unless the candidate asked. A chat's level only narrows that, and below Autopilot it refuses every irreversible action. The 1 exception is an action that stops by itself before it sends, which runs at No sending. The dispatcher refuses to start when an irreversible action has no setting | [R1.4][sp1-4], [R11.23][sp11-23], [R12.17][sp12-17], [R13.6][sp13-6], [R13.18][sp13-18] | Proof over every combination | `verify/src/p11_autonomy.rs` |
| <a id="p12"></a>P12 | A secret can't be printed, serialized or written: its type has no `Debug`, `Display` or `Serialize` that shows the value. After a full J run, the data folder and the logs hold no secret's bytes | [R2.19][sp2-19], [R3.12][sp3-12], [R5.21][sp5-21] | Type rule, and a property test over the data folder | `verify/props/p12_secrets.rs` |
| <a id="p13"></a>P13 | Every request sent to a provider and every command started writes exactly 1 ledger row, committed in state `sent` before the request leaves, whether the call succeeds, fails, or the app dies between send and reply. The next start settles each row still `sent`. A call refused before it is sent writes none | [R3.5][sp3-5], [R3.6][sp3-6] | Property test with injected failures and an injected crash at each step | `verify/props/p13_cost_rows.rs` |
| <a id="p14"></a>P14 | A call makes at most 3 attempts, and 5 failed calls in a row open the provider's circuit | [R3.8][sp3-8], [R3.9][sp3-9] | Proof | `verify/src/p14_retry.rs` |
| <a id="p15"></a>P15 | Every number, employer, degree, date and title in a document the fact gate passes is in the sources, in all 13 languages. The only exception is R7.21's title swap, which never raises the level or changes the role | [R7.6][sp7-6], [R7.18][sp7-18], [R7.21][sp7-21] | Proof of the gate on bounded text, and a property test in 13 languages | `verify/src/p15_fact_gate.rs` |
| <a id="p16"></a>P16 | A document holds no hidden text and no metadata that names a tool | [R7.17][sp7-17], [R7.20][sp7-20] | Property test over rendered PDFs | `verify/props/p16_clean_documents.rs` |
| <a id="p17"></a>P17 | Over any sequence of forms, a question answered once is never asked again in v0.1.0, and the lookup order holds | [R11.33][sp11-33], [R11.36][sp11-36] | Property test of the answer store | `verify/props/p17_ask_once.rs` |
| <a id="p18"></a>P18 | For every combination of the 4 notice facts, the written answer states those facts and nothing more | [R11.37][sp11-37] | Proof | `verify/src/p18_notice.rs` |
| <a id="p19"></a>P19 | The fill plan leaves every hidden or honeypot-named field empty | [R11.6][sp11-6] | Proof of the field check, and the 140 captured forms | `verify/src/p19_honeypot.rs` |
| <a id="p20"></a>P20 | The app opens an outside link only for `http`, `https` or `mailto`, and renders a resume link only for those and `tel` | [R1.9][sp1-9], [R4.7][sp4-7] | Proof | `verify/src/p20_links.rs` |
| <a id="p21"></a>P21 | For every input file, the importer finishes inside its limits or fails with a coded reason, and never panics | [R4.1][sp4-1], [R4.2][sp4-2] | Property test, with fuzzed files | `verify/props/p21_importer.rs` |
| <a id="p22"></a>P22 | From every older schema with random rows, migration keeps every row and its backup, except a setting that a migration sets on purpose. A newer schema is refused | [R2.2][sp2-2], [R2.5][sp2-5], [R2.6][sp2-6] | Property test | `verify/props/p22_migrations.rs` |
| <a id="p23"></a>P23 | After any sleep or stopped period, each missed schedule runs once, not once per missed time | [R2.32][sp2-32], [R2.33][sp2-33] | Proof | `verify/src/p23_catch_up.rs` |
| <a id="p24"></a>P24 | Mail access can't write: the mail client's type has no send, delete, move or flag call, and with mail off no connection opens | [R10.1][sp10-1], [R10.3][sp10-3] | Type rule, and a J test | `verify/props/p24_mail_read_only.rs` |
| <a id="p25"></a>P25 | A LinkedIn post that asks for a fee, moves to Telegram or WhatsApp only, or comes from a new or unrelated profile never becomes a job | [R12.24][sp12-24] | Property test | `verify/props/p25_post_screen.rs` |
| <a id="p26"></a>P26 | v0.1.1. With 2 routes, duplicates, reordering and retries, each swipe id applies at most once, and every swipe ends applied, stale or reported | [R14.8][sp14-8], [R14.9][sp14-9], [R14.16][sp14-16] | Model check | `verify/models/p26_sync_once.rs` |
| <a id="p27"></a>P27 | v0.1.1. Every byte the sync server stores is ciphertext under the pairing key. A revoked phone and an expired pairing code read nothing new, and a protocol mismatch is refused | [R14.3][sp14-3], [R14.4][sp14-4], [R14.10][sp14-10], [R14.17][sp14-17] | Property test, and a proof of the expiry check | `verify/props/p27_sync_server.rs` |

## 5. Rules that stop shortcuts

Each rule is a check that fails a pull request. None depends on an agent choosing to follow it.

1. **The test map.** [`testmap.py`][testmap] runs in the app repo's CI on every pull request, without `--code` today, because no test code exists yet. Step 1's first product code adds the `--code` run to CI. Then a documented test with no code, or test code with no row, fails.
2. **Named test changes.** A commit that changes an existing J test, proof, model or property test names the requirement and the reason, and merges only with the verifier's countersign ([`test.md` section 3][t3], rules 1 and 2). [`proof_check.py`][proofcheck] fails a pull request that changes a workflow, a CI script, a hook or `.claude/settings.json` until its body has a line that starts with `Countersigned by the verifier:` and a URL.
3. **Stated bounds.** Each proof's input domain and bound sit in its first comment, and the test lint fails a proof whose `kani::assume` lines differ from that comment. So a bound can't shrink in passing.
4. **No surviving mutant.** On each pull request, the Linux jobs of [`ci.yml`][ci-kani] run `cargo-mutants` on the Rust lines the diff changes, and StrykerJS on the changed files under `ui/src`. A mutant that no test kills fails the build. [`mutation_check.py`][mutationcheck] reads each mutant's outcome, and also fails a timeout, an ignored mutant and a run that skipped a changed file. In a file that a P property covers, that holds with no exception. A test fails a line in [`.cargo/mutants.toml`][mutants-toml] that hides such a file or any file that ships, and [`.github/stryker.config.mjs`][stryker-config] hides no source file. In other changed code, the rule of [design section 19.2][d192] holds: a mutant that can't matter is named with its reason in the check that refuses it, which needs the verifier's countersign ([`test.md` section 3][t3], rules 1 and 12). A run over every file that a P property covers, changed or not, waits for [P1.9][plan-p19].
5. **At least 1 seeded defect per property.** Each P row has at least 1 seeded defect, such as a submit that clicks twice after a crash, and each defect must turn its property red. Kani checks the source code, not a built app, so a proof's defect is a patch in `verify/seeds/`, and its file name starts with its property, such as `p11_`. Each assertion in a proof starts its message with the property, such as `P11:`. The Kani job in [`ci.yml`][ci-kani] applies each patch, and it passes only if the proof then fails on assertions of that property and on no other check. The other P rows take their defect from the rig's broken builds ([J0.2][tj0]).
6. **Lints in the core.** The core's crates set `#![forbid(unsafe_code)]` and deny these Clippy lints: `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `dbg_macro`, `let_underscore_must_use` and `allow_attributes_without_reason`. A silent fallback needs an `unwrap_or` or a swallowed error, and these lints make each one an error. They live in the root `Cargo.toml`, under `[workspace.lints]`. A crate inherits them only when its own `Cargo.toml` holds `[lints] workspace = true`, so CI must fail each product crate whose `Cargo.toml` lacks that line. Step 1 adds that check.
7. **No skipped test.** [`tdd_check.py`][tddcheck] fails a change that adds a skip, an `#[ignore]`, a `cfg` that is never true or an exit as a test's first statement, unless [`skips.toml`][skips] names the line and its reason. The test lint fails a retry of a failed test ([`test.md` section 3][t3], rule 7).
8. **A step closes only when all its proofs pass.** A step's exit check ([`specs/README.md`][specs]) adds: every J test and every P property citing the step's requirements passes in CI, and the live proof ran ([`AGENTS.md` "Done means verified"][done]).

## 6. The requirements, by capability

[`test.md` section 2.1][t21] groups the requirement rows by part of the app, with each part's properties and J tests. The text of each requirement lives only in its spec.

**Decided for v0.1.1, with no requirement row yet.** Each needs rows, J tests and, where it fits, a property when v0.1.1's specs are grilled:

- Workspaces, 1 per country or work profile, each with its own answers and salary currency (the screen review, 2026-12-14 and 2026-12-20).
- CAR statements per job in the profile: challenge, action, result (2026-12-16).
- Asking a stale answer again, such as "Nobody I know works at Bosch", for a new role at that employer after a set time ([R11.36][sp11-36]).
- Chat titles named for a company and role, with its logo ([spec 13][spec13], Out).
- Other Chromium browsers than Chrome, waiting on the maintainer and a real-submit lab run.
- Guardrails on autopilot, considered from v0.1.1 (2026-12-14).

## 7. What breaks this plan

- **A model drifts from the code.** A Stateright model proves the model. The trace replay of [section 3][v3] catches drift only on the traces the checker found. Hypothesis: the J kill-seed runs of [`test.md`][testplan] catch the rest.
- **Kani's bound.** A proof covers inputs up to its bound, such as 64-byte strings. A bug that needs a longer input passes the proof. The property tests run longer inputs. For P11, the R1.4 unit tests cover tables longer than its bound of 4 actions, with the unguarded irreversible action 6th and last of 40.
- **A Kani release can break a proof run.** Kani 0.68.0 crashed inside its own compiler on P11, at the `catch_unwind` intrinsic ([Kani issue 4813][kani-4813]). Kani 0.69.0 fixed it, so CI pins 0.69.0 and installs it as [Kani's install guide][kani-install] says. Kani 0.69.0 also proved P11 on an Apple silicon Mac on 2026-12-23 ([the lab run][lab-p13]).
- **The sync server has no requirement for its own hosting**, such as who runs it, how long it keeps records and how a phone signs in. R14.14 and R14.17 cover only what it relays.
- **27 properties cover 64 of 315 requirements.** The other 251 depend on J tests alone, because they are about screens, sites or wording, where a proof has nothing to hold.
- **The TDD hook sees a code write only through Claude Code's edit tools.** [`tdd_gate.py`][tddgate] blocks an Edit, Write, MultiEdit or NotebookEdit of code until a test file was edited and the tests ran. Each gap below names the gate that catches it:
  - The hook does not run on Bash, so `printf x >> crates/core/src/lib.rs` writes code with no test. [`tdd_check.py`][tddcheck] fails a pull request that changes code with no test change.
  - The hook does not read the test, and it counts any command that names a test runner as a test run. An empty test file and a green run open a cycle, and so does `echo cargo test OK`. [`tdd_check.py`][tddcheck] reads the diff: a test change counts only when it adds a line to a file with a test in it and removes no more assertions than it adds. So a renamed or empty test file, a helper with no test and a removed assertion fail it, and so does a change that only deletes tests. An assertion that can never fail, such as `assert!(true)`, counts as none. It can't see a test with no assertion, or an assertion that always holds for a reason the text does not show, such as `assert!(x.len() >= 0)`. A surviving mutant in changed code fails the build, and the verifier checks the red run that `## Verification` links ([build flow][flow-pr]).
  - The hook counts any file under a tests folder as a test, such as `tests/fixture.json`, and it does not gate a crate's `.toml` or `.sql`. [`tdd_check.py`][tddcheck] counts only code under a tests folder as a test, and it treats a crate's `.toml` and `.sql` as code.

[testplan]: test.md
[t3]: test.md#3-what-keeps-a-test-honest
[t11]: test.md#11-the-catalogue
[t21]: test.md#21-the-parts
[p20]: #p20
[tj0]: test.md#110-j0-the-rig
[d192]: design/product-and-build.md#192-budgets-and-the-done-bar
[specs]: ../specs/README.md
[spec13]: ../specs/13-chat-agent.md
[done]: ../AGENTS.md#done-means-verified
[testmap]: ../../.github/scripts/testmap.py
[proofcheck]: ../../.github/scripts/proof_check.py
[tddgate]: ../../.claude/hooks/tdd_gate.py
[tddcheck]: ../../.github/scripts/tdd_check.py
[mutationcheck]: ../../.github/scripts/mutation_check.py
[skips]: ../../.github/scripts/skips.toml
[mutants-toml]: ../../.cargo/mutants.toml
[stryker-config]: ../../.github/stryker.config.mjs
[flow-pr]: ../agents/ci-and-merge.md#pull-requests
[plan-p19]: ../plans/2026-12-23-step-01-skeleton.md#pull-requests-in-landing-order
[rattle]: https://github.com/anthropics/rattle
[rattle-readme]: https://github.com/anthropics/rattle/blob/main/rattle/README.md
[rattle-guide]: https://github.com/anthropics/rattle/blob/main/rattle/docs/GUIDE.md
[rattle-threat]: https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md
[kani]: https://model-checking.github.io/kani/
[kani-install]: https://model-checking.github.io/kani/install-guide.html
[kani-4813]: https://github.com/model-checking/kani/issues/4813
[ci-kani]: ../../.github/workflows/ci.yml
[lab-p13]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-p1-3-dispatcher/README.md
[stateright]: https://docs.rs/stateright
[v1]: #1-rattle-and-antt
[v2]: #2-what-exists-and-what-this-file-adds
[v3]: #3-the-5-kinds-of-proof
[v4]: #4-the-properties
[v5]: #5-rules-that-stop-shortcuts
[v6]: #6-the-requirements-by-capability
[v7]: #7-what-breaks-this-plan
[sp1-4]: ../specs/01-skeleton.md#r1-4
[sp1-9]: ../specs/01-skeleton.md#r1-9
[sp2-2]: ../specs/02-store-and-runner.md#r2-2
[sp2-5]: ../specs/02-store-and-runner.md#r2-5
[sp2-6]: ../specs/02-store-and-runner.md#r2-6
[sp2-7]: ../specs/02-store-and-runner.md#r2-7
[sp2-9]: ../specs/02-store-and-runner.md#r2-9
[sp2-10]: ../specs/02-store-and-runner.md#r2-10
[sp2-11]: ../specs/02-store-and-runner.md#r2-11
[sp2-12]: ../specs/02-store-and-runner.md#r2-12
[sp2-13]: ../specs/02-store-and-runner.md#r2-13
[sp2-14]: ../specs/02-store-and-runner.md#r2-14
[sp2-19]: ../specs/02-store-and-runner.md#r2-19
[sp2-29]: ../specs/02-store-and-runner.md#r2-29
[sp2-30]: ../specs/02-store-and-runner.md#r2-30
[sp2-32]: ../specs/02-store-and-runner.md#r2-32
[sp2-33]: ../specs/02-store-and-runner.md#r2-33
[sp2-41]: ../specs/02-store-and-runner.md#r2-41
[sp2-43]: ../specs/02-store-and-runner.md#r2-43
[sp3-5]: ../specs/03-llm.md#r3-5
[sp3-6]: ../specs/03-llm.md#r3-6
[sp3-8]: ../specs/03-llm.md#r3-8
[sp3-9]: ../specs/03-llm.md#r3-9
[sp3-12]: ../specs/03-llm.md#r3-12
[sp3-14]: ../specs/03-llm.md#r3-14
[sp4-1]: ../specs/04-onboarding.md#r4-1
[sp4-2]: ../specs/04-onboarding.md#r4-2
[sp4-7]: ../specs/04-onboarding.md#r4-7
[sp5-7]: ../specs/05-discovery.md#r5-7
[sp5-8]: ../specs/05-discovery.md#r5-8
[sp5-10]: ../specs/05-discovery.md#r5-10
[sp5-11]: ../specs/05-discovery.md#r5-11
[sp5-14]: ../specs/05-discovery.md#r5-14
[sp5-21]: ../specs/05-discovery.md#r5-21
[sp5-29]: ../specs/05-discovery.md#r5-29
[sp5-33]: ../specs/05-discovery.md#r5-33
[sp5-34]: ../specs/05-discovery.md#r5-34
[sp7-6]: ../specs/07-tailoring.md#r7-6
[sp7-17]: ../specs/07-tailoring.md#r7-17
[sp7-18]: ../specs/07-tailoring.md#r7-18
[sp7-20]: ../specs/07-tailoring.md#r7-20
[sp7-21]: ../specs/07-tailoring.md#r7-21
[sp9-7]: ../specs/09-browser.md#r9-7
[sp9-8]: ../specs/09-browser.md#r9-8
[sp10-1]: ../specs/10-mail.md#r10-1
[sp10-3]: ../specs/10-mail.md#r10-3
[sp11-6]: ../specs/11-applier.md#r11-6
[sp11-16]: ../specs/11-applier.md#r11-16
[sp11-23]: ../specs/11-applier.md#r11-23
[sp11-28]: ../specs/11-applier.md#r11-28
[sp11-31]: ../specs/11-applier.md#r11-31
[sp11-33]: ../specs/11-applier.md#r11-33
[sp11-36]: ../specs/11-applier.md#r11-36
[sp11-37]: ../specs/11-applier.md#r11-37
[sp12-5]: ../specs/12-linkedin-plugin.md#r12-5
[sp12-6]: ../specs/12-linkedin-plugin.md#r12-6
[sp12-10]: ../specs/12-linkedin-plugin.md#r12-10
[sp12-17]: ../specs/12-linkedin-plugin.md#r12-17
[sp12-24]: ../specs/12-linkedin-plugin.md#r12-24
[sp13-18]: ../specs/13-chat-agent.md#r13-18
[sp13-6]: ../specs/13-chat-agent.md#r13-6
[sp14-3]: ../specs/14-mobile.md#r14-3
[sp14-4]: ../specs/14-mobile.md#r14-4
[sp14-8]: ../specs/14-mobile.md#r14-8
[sp14-9]: ../specs/14-mobile.md#r14-9
[sp14-10]: ../specs/14-mobile.md#r14-10
[sp14-16]: ../specs/14-mobile.md#r14-16
[sp14-17]: ../specs/14-mobile.md#r14-17
