# Verification: how each requirement is proved

This file says how each requirement of v0.1.0 and v0.1.1 is proved, and which file holds the proof. The end-to-end tests stay in [`test.md`][testplan]. This file adds the formal checks, the rules that stop a coding agent from skipping work, and 1 list of the app's requirements grouped by what the candidate can do.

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

- "Rattle only supports x86-64 Linux" ([Rattle's README][rattle-readme]). The app ships on macOS first, on Apple silicon and Intel.
- "Research preview. Not maintained and not accepting contributions", and "Please do not use either for production use cases" ([the Rattle repo][rattle]).
- It has no package manager: "We also don't have procedural macros, build scripts or a package manager" ([the Rattle guide][rattle-guide]). The app needs Tauri, SQLite and a CDP client from crates.io.
- Foreign code enters as an axiom: "one false axiom voids every guarantee, including memory safety" ([the threat model][rattle-threat]). The app's core calls SQLite, the OS keychain and Chrome.

**What the app takes from them.** A property is written before the code, as a contract a tool checks, and the coding agent can't merge code that breaks it. [Section 3][v3] gets that from tools that run on the app's own Rust today. Rattle itself runs as 1 experiment only, a proved copy of the link check P20 compared with the Rust function, and proves nothing about the shipped code ([`test.md` section 1.3][t13]). The README, read again on 2026-12-22, says "We currently only support x86-64 Linux with no glibc".

**When to look again (Hypothesis).** The v0.1.1 sync server is small, runs on Linux and only relays encrypted records. If Rattle leaves research preview and can open a socket, that server is the first part worth writing in it. Its guide says the library "can't start a process" and lists only "some system calls" ([the Rattle guide][rattle-guide]).

## 2. What exists, and what this file adds

Counts on 2026-12-20, from `python3 .github/scripts/testmap.py` and a count of rows:

- 315 requirement rows in specs 1 to 14.
- 301 J test rows in [`test.md`][testplan]. 17 more requirements are left to module tests in [its section 12][t12].
- [`test.md` section 3][t3] already locks the tests in a private repo, keeps the test author apart from the code author, seeds broken builds, and lints test code. [Design section 19.2][d192] runs mutation testing on changed code.

What was missing, and what this file adds:

1. **19 requirements had no proof**, mostly the screen review's new rows, such as R4.25's date picker and R12.23's reply labels. Each now has a J test row (J1.16, J4.17 to J4.20, J5.24 to J5.27, J7.18, J8.17, J11.31, J12.16 to J12.18).
2. **No check kept the links whole.** [`testmap.py`][testmap] now fails CI when a requirement has no proof, when a test or a property cites a requirement no spec holds, or when an id is listed twice. Its `--code` mode, for the test repo, fails when a J or P id has no test code or test code carries an id no doc lists.
3. **No formal checks.** [Section 4][v4] lists 27 properties, each with its tool and its file.
4. **Spec 14 still synced through Google Drive**, which the maintainer replaced with the sync server on 2026-12-14. Its rows R14.14 to R14.17 and the J14 rows now name the server.

## 3. The 5 kinds of proof

Each requirement gets the strongest kind that fits it. A requirement with a P row needs its property to pass and its J tests to pass.

| Kind | What it proves | Tool | Where its files live | When it runs |
|---|---|---|---|---|
| Type rule | A wrong program does not compile, such as code that logs a secret | The Rust compiler, and Clippy with the lints of [section 5][v5] | The app repo | Every build |
| Proof | A pure function is right for every input up to a stated size | [Kani][kani], a bounded model checker for Rust | `verify/src/pNN_*.rs` in the test repo | Each pull request, on the Linux runner |
| Model check | A protocol is right in every order of events: crashes, retries, duplicates, 2 routes | [Stateright][stateright], a model checker for Rust state machines | `verify/models/pNN_*.rs` in the test repo | Each pull request |
| Property test | Code with a database or a parser holds a rule over thousands of random inputs | `proptest` | `verify/props/pNN_*.rs` in the test repo | Each pull request, and 100 times more cases nightly |
| J test and live proof | The built app does it, read from outside the app | [`test.md`][testplan]'s rig, then the real site | `j/NN-<area>.spec.ts` in the test repo | Each pull request, and live before a feature counts as done |

**Why the model checks run on models.** A model is a small copy of a protocol, so the checker can try every order of events. A model can drift from the code. So each model check also records its traces, and a property test replays them against the real code in the same file.

**Why proofs and models live in the test repo.** The coding agent can't read or edit the test repo ([`test.md` section 3][t3], rule 1). So it can't weaken a proof's bound or delete a model's invariant to get a pull request through.

**Dependencies.** Each is a dev dependency, never shipped in the app. Kani: without it, a property test samples inputs and can miss the 1 address or salary that breaks a rule. Stateright: without it, the crash and retry orders would be hand-written cases, and an untried order is the bug. `proptest`: without it, each data path needs hand-written cases for every malformed input.

## 4. The properties

Each property holds for every input in its domain. The file column names the file in the test repo. A property marked v0.1.1 ships with the phone app.

| ID | Property | Requirements | Method | File |
|---|---|---|---|---|
| <a id="p1"></a>P1 | For every IPv4 and IPv6 address and every redirect chain up to 5 hops, a request leaves only for a public address | [R5.7][sp5-7] | Proof of the address check, and a property test of the redirect chain | `verify/src/p01_public_address.rs` |
| <a id="p2"></a>P2 | Every posting has exactly 1 identity: its canonical URL or the SHA-256 of its normalized description. Normalizing twice equals normalizing once | [R5.8][sp5-8] | Proof | `verify/src/p02_identity.rs` |
| <a id="p3"></a>P3 | No scan, in any order of scans, writes a job whose URL has a tombstone | [R5.14][sp5-14] | Property test | `verify/props/p03_tombstone.rs` |
| <a id="p4"></a>P4 | The salary filter hides a posting only when its stated yearly maximum, converted, is under the floor. A posting with no pay always passes | [R5.10][sp5-10], [R5.11][sp5-11] | Proof | `verify/src/p04_salary_filter.rs` |
| <a id="p5"></a>P5 | Each sort keeps the same jobs, is the same on every run for the same input, and flipping it reverses every job that has a value. Jobs with no value stay last in both orders | [R5.34][sp5-34] | Property test | `verify/props/p05_sort.rs` |
| <a id="p6"></a>P6 | For every filter, sort and search text, the list, the tab counts and the fold equal a plain SQL read of the same database | [R5.29][sp5-29], [R5.33][sp5-33] | Property test against SQLite | `verify/props/p06_list_query.rs` |
| <a id="p7"></a>P7 | With a crash at any step, every operation ends in exactly 1 of done, failed, cancelled or interrupted. None runs twice at once, and a retry is a new row | [R2.7][sp2-7], [R2.9][sp2-9], [R2.10][sp2-10], [R2.11][sp2-11] | Model check | `verify/models/p07_runner.rs` |
| <a id="p8"></a>P8 | A request from the candidate or Casey never waits behind the app's own backlog, and no lane runs more than its cap | [R2.13][sp2-13], [R2.14][sp2-14], [R3.14][sp3-14] | Model check | `verify/models/p08_lanes.rs` |
| <a id="p9"></a>P9 | With a crash between the submit click and its verify read, network loss, a retry or 2 tabs, the submit click happens at most once per application. An unconfirmed run verifies before any new click | [R9.7][sp9-7], [R9.8][sp9-8], [R11.16][sp11-16], [R11.28][sp11-28], [R11.31][sp11-31] | Model check | `verify/models/p09_submit_once.rs` |
| <a id="p10"></a>P10 | Each send is charged before the browser acts, the ledger never passes any cap per hour, day or week, and a refund needs proof the send did not land | [R2.29][sp2-29], [R2.30][sp2-30], [R12.5][sp12-5], [R12.6][sp12-6], [R12.10][sp12-10] | Model check | `verify/models/p10_send_caps.rs` |
| <a id="p11"></a>P11 | For every action, setting and requester, an irreversible action whose autopilot is off is refused unless the candidate asked. The dispatcher refuses to start when an irreversible action has no setting | [R1.4][sp1-4], [R11.23][sp11-23], [R12.17][sp12-17], [R13.6][sp13-6] | Proof over every combination | `verify/src/p11_autonomy.rs` |
| <a id="p12"></a>P12 | A secret can't be printed, serialized or written: its type has no `Debug`, `Display` or `Serialize` that shows the value. After a full J run, the data folder and the logs hold no secret's bytes | [R2.19][sp2-19], [R3.12][sp3-12], [R5.21][sp5-21] | Type rule, and a property test over the data folder | `verify/props/p12_secrets.rs` |
| <a id="p13"></a>P13 | Every LLM call, success or any failure, writes exactly 1 cost row | [R3.5][sp3-5], [R3.6][sp3-6] | Property test with injected failures | `verify/props/p13_cost_rows.rs` |
| <a id="p14"></a>P14 | A call makes at most 3 attempts, and 5 failed calls in a row open the provider's circuit | [R3.8][sp3-8], [R3.9][sp3-9] | Proof | `verify/src/p14_retry.rs` |
| <a id="p15"></a>P15 | Every number, employer, degree, date and title in a document the fact gate passes is in the sources, in all 13 languages. The only exception is R7.21's title swap, which never raises the level or changes the role | [R7.6][sp7-6], [R7.18][sp7-18], [R7.21][sp7-21] | Proof of the gate on bounded text, and a property test in 13 languages | `verify/src/p15_fact_gate.rs` |
| <a id="p16"></a>P16 | A document holds no hidden text and no metadata that names a tool | [R7.17][sp7-17], [R7.20][sp7-20] | Property test over rendered PDFs | `verify/props/p16_clean_documents.rs` |
| <a id="p17"></a>P17 | Over any sequence of forms, a question answered once is never asked again in v0.1.0, and the lookup order holds | [R11.33][sp11-33], [R11.36][sp11-36] | Property test of the answer store | `verify/props/p17_ask_once.rs` |
| <a id="p18"></a>P18 | For every combination of the 4 notice facts, the written answer states those facts and nothing more | [R11.37][sp11-37] | Proof | `verify/src/p18_notice.rs` |
| <a id="p19"></a>P19 | The fill plan leaves every hidden or honeypot-named field empty | [R11.6][sp11-6] | Proof of the field check, and the 140 captured forms | `verify/src/p19_honeypot.rs` |
| <a id="p20"></a>P20 | The app opens an outside link only for `http`, `https` or `mailto`, and renders a resume link only for those and `tel` | [R1.9][sp1-9], [R4.7][sp4-7] | Proof | `verify/src/p20_links.rs` |
| <a id="p21"></a>P21 | For every input file, the importer finishes inside its limits or fails with a coded reason, and never panics | [R4.1][sp4-1], [R4.2][sp4-2] | Property test, with fuzzed files | `verify/props/p21_importer.rs` |
| <a id="p22"></a>P22 | From every older schema with random rows, migration keeps every row and its backup. A newer schema is refused | [R2.2][sp2-2], [R2.5][sp2-5], [R2.6][sp2-6] | Property test | `verify/props/p22_migrations.rs` |
| <a id="p23"></a>P23 | After any sleep or stopped period, each missed schedule runs once, not once per missed time | [R2.32][sp2-32], [R2.33][sp2-33] | Proof | `verify/src/p23_catch_up.rs` |
| <a id="p24"></a>P24 | Mail access can't write: the mail client's type has no send, delete, move or flag call, and with mail off no connection opens | [R10.1][sp10-1], [R10.3][sp10-3] | Type rule, and a J test | `verify/props/p24_mail_read_only.rs` |
| <a id="p25"></a>P25 | A LinkedIn post that asks for a fee, moves to Telegram or WhatsApp only, or comes from a new or unrelated profile never becomes a job | [R12.24][sp12-24] | Property test | `verify/props/p25_post_screen.rs` |
| <a id="p26"></a>P26 | v0.1.1. With 2 routes, duplicates, reordering and retries, each swipe id applies at most once, and every swipe ends applied, stale or reported | [R14.8][sp14-8], [R14.9][sp14-9], [R14.16][sp14-16] | Model check | `verify/models/p26_sync_once.rs` |
| <a id="p27"></a>P27 | v0.1.1. Every byte the sync server stores is ciphertext under the pairing key. A revoked phone and an expired pairing code read nothing new, and a protocol mismatch is refused | [R14.3][sp14-3], [R14.4][sp14-4], [R14.10][sp14-10], [R14.17][sp14-17] | Property test, and a proof of the expiry check | `verify/props/p27_sync_server.rs` |

## 5. Rules that stop shortcuts

Each rule is a check that fails a pull request. None depends on an agent choosing to follow it.

1. **The test map.** [`testmap.py`][testmap] runs in the app repo's CI on every pull request. The test repo runs it with `--code`, so a documented test with no code, or test code with no row, fails.
2. **Locked tests, proofs and models.** Every J test, proof, model and property test lives in the test repo, which the coding agent's login can't read ([`test.md` section 3][t3], rules 1 and 2). A test changes only in its own pull request, which names the requirement that changed.
3. **Stated bounds.** Each proof's input domain and bound sit in its first comment, and the test lint fails a proof whose `kani::assume` lines differ from that comment. So a bound can't shrink in passing.
4. **No surviving mutant.** `cargo-mutants` runs on every file that a P property covers. A mutant that no test kills fails the build, with no exception. Other files keep the rule of [design section 19.2][d192].
5. **1 seeded defect per property.** The rig's broken builds ([J0.2][tj0]) gain 1 build per P row, such as a submit that clicks twice after a crash. Each must turn its property red.
6. **Lints in the core.** The core's crates set `#![forbid(unsafe_code)]` and deny these Clippy lints: `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `dbg_macro`, `let_underscore_must_use` and `allow_attributes_without_reason`. A silent fallback needs an `unwrap_or` or a swallowed error, and these lints make each one an error. They live in the root `Cargo.toml`, under `[workspace.lints]`, which every crate inherits.
7. **No skipped test.** The test lint fails a skip, an `#[ignore]` or a retry of a failed test ([`test.md` section 3][t3], rule 7).
8. **A step closes only when all its proofs pass.** A step's exit check ([`specs/README.md`][specs]) adds: every J test and every P property citing the step's requirements passes in CI, and the live proof ran ([`AGENTS.md` "Done means verified"][done]).

## 6. The requirements, by capability

This list groups the 315 requirement rows by what the candidate can do. Each row's J tests are in [`test.md` section 11][t11], under the step of the same number. The text of each requirement lives only in its spec.

| Capability | Version | Requirements | Properties |
|---|---|---|---|
| The window, the theme, updates, links and accessibility | v0.1.0 | R1.1 to R1.19 | P11, P20 |
| The store, operations, lanes, schedules and sleep | v0.1.0 | R2.1 to R2.18, R2.31 to R2.34 | P7, P8, P22, P23 |
| Secrets, logs, export and import | v0.1.0 | R2.19 to R2.25 | P12 |
| Risk signals and limits | v0.1.0 | R2.26 to R2.30 | P10 |
| AI providers and their costs | v0.1.0 | R3.1 to R3.18 | P13, P14 |
| Onboarding, the profile and what the candidate wants | v0.1.0 | R4.1 to R4.26 | P20, P21 |
| Finding jobs: sources, duplicates, filters and lifetimes | v0.1.0 | R5.1 to R5.29 | P1 to P4 |
| Finding jobs: employer pages first, company facts, the list query and sort | v0.1.0 | R5.30 to R5.34 | P5, P6 |
| Scoring and fit | v0.1.0 | R6.1 to R6.24 | None. Its J tests and the score-quality sheet prove it |
| Tailored resumes and cover letters | v0.1.0 | R7.1 to R7.21 | P15, P16 |
| Applications, notes, history and contacts | v0.1.0 | R8.1 to R8.21 | None |
| The browser host and the settle step | v0.1.0 | R9.1 to R9.10 | P9 |
| Mail | v0.1.0 | R10.1 to R10.16 | P24 |
| Applicant details and answers | v0.1.0 | R11.1 to R11.5, R11.29 to R11.37 | P17, P18 |
| Filling and submitting forms | v0.1.0 | R11.6 to R11.21, R11.26 to R11.28 | P9, P19 |
| Autopilot and notifications | v0.1.0 | R11.22 to R11.25 | P11 |
| LinkedIn referrals and posts | v0.1.0 | R12.1 to R12.24 | P10, P25 |
| Casey | v0.1.0 | R13.1 to R13.15 | P11 |
| The phone app and the sync server | v0.1.1 | R14.1 to R14.17 | P26, P27 |

**Decided for v0.1.1, with no requirement row yet.** Each needs rows, J tests and, where it fits, a property when v0.1.1's specs are grilled:

- Workspaces, 1 per country or work profile, each with its own answers and salary currency (the screen review, 2026-12-14 and 2026-12-20).
- CAR statements per job in the profile: challenge, action, result (2026-12-16).
- Asking a stale answer again, such as "Nobody I know works at Bosch", for a new role at that employer after a set time ([R11.36][sp11-36]).
- Chat titles named for a company and role, with its logo ([spec 13][spec13], Out).
- Other Chromium browsers than Chrome, waiting on the maintainer and a real-submit lab run.
- Guardrails on autopilot, considered from v0.1.1 (2026-12-14).

## 7. What breaks this plan

- **A model drifts from the code.** A Stateright model proves the model. The trace replay of [section 3][v3] catches drift only on the traces the checker found. Hypothesis: the J kill-seed runs of [`test.md`][testplan] catch the rest.
- **Kani's bound.** A proof covers inputs up to its bound, such as 64-byte strings. A bug that needs a longer input passes the proof. The property tests run longer inputs.
- **Kani on Apple silicon is unconfirmed.** Its install guide lists Linux and macOS, and the copies read on 2026-12-20 disagree on Apple silicon ([Kani's install guide][kani-install]). The proofs run on the Linux CI runner, so this matters only for a local run.
- **The sync server has no requirement for its own hosting**, such as who runs it, how long it keeps records and how a phone signs in. R14.14 and R14.17 cover only what it relays.
- **27 properties cover 64 of 315 requirements.** The other 251 depend on J tests alone, because they are about screens, sites or wording, where a proof has nothing to hold.

[testplan]: test.md
[t3]: test.md#3-what-keeps-a-test-honest
[t11]: test.md#11-the-catalogue
[t12]: test.md#12-left-to-module-tests
[tj0]: test.md#110-j0-the-rig
[d192]: design/product-and-build.md#192-budgets-and-the-done-bar
[specs]: ../specs/README.md
[spec13]: ../specs/13-chat-agent.md
[done]: ../AGENTS.md#done-means-verified
[testmap]: ../../.github/scripts/testmap.py
[rattle]: https://github.com/anthropics/rattle
[rattle-readme]: https://github.com/anthropics/rattle/blob/main/rattle/README.md
[rattle-guide]: https://github.com/anthropics/rattle/blob/main/rattle/docs/GUIDE.md
[rattle-threat]: https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md
[kani]: https://model-checking.github.io/kani/
[kani-install]: https://model-checking.github.io/kani/install-guide.html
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
[sp2-13]: ../specs/02-store-and-runner.md#r2-13
[sp2-14]: ../specs/02-store-and-runner.md#r2-14
[sp2-19]: ../specs/02-store-and-runner.md#r2-19
[sp2-29]: ../specs/02-store-and-runner.md#r2-29
[sp2-30]: ../specs/02-store-and-runner.md#r2-30
[sp2-32]: ../specs/02-store-and-runner.md#r2-32
[sp2-33]: ../specs/02-store-and-runner.md#r2-33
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
[sp13-6]: ../specs/13-chat-agent.md#r13-6
[sp14-3]: ../specs/14-mobile.md#r14-3
[sp14-4]: ../specs/14-mobile.md#r14-4
[sp14-8]: ../specs/14-mobile.md#r14-8
[sp14-9]: ../specs/14-mobile.md#r14-9
[sp14-10]: ../specs/14-mobile.md#r14-10
[sp14-16]: ../specs/14-mobile.md#r14-16
[sp14-17]: ../specs/14-mobile.md#r14-17
[t13]: test.md#13-formal-verification-of-the-shipped-code
