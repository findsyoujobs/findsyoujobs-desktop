# ADR 0005: The model client

Status: Decision taken by the agent, 2026-12-23, in [the step 3 plan][plan]. It can be undone.

## Decision

The app calls models through a module of the core, `crates/core/src/llm/`, with a client written by hand on `reqwest` 0.13.5. The client uses `rustls` with its `ring` provider, the same features as step 1's updater plugin, `tauri-plugin-updater` 2.14.1. It speaks 2 wire formats, Anthropic Messages and OpenAI's `/chat/completions`, and streams every call. The command `claude` runs as a child process. `codex`, `agy` and `grok` do not run, because no maker of them documents a way to switch off every tool ([spec 03 section 5.1][s03-5.1]).

The phrase "the `llm` crate" in [ADR 0001][adr1] means this module. A module and no crate, because `complete` needs the runner, the store, the clock and the keychain, which all live in the core.

## Why

2 prototypes were linked into the release app at commit 8a23e4e on an Apple M4 Pro with Rust 1.100.1 ([prototype runs][ev]):

| What was measured | Hand-written on `reqwest` | `genai` 0.7.7 |
|---|---|---|
| Bytes added to the stripped app, beside the updater | 222,608 | 2,758,256 |
| Bytes added with no updater | 2,648,088 | 5,186,328 |
| Crates added beside the updater, on macOS | `tokio-macros`, for the prototype's test code only | `genai`, `tokio-macros` and 18 more |
| Clean release build at 4 jobs | 14.6 s | 43.5 s |
| Clean debug build at 4 jobs | 9.0 s | 17.9 s |

The base app is 6,882,824 bytes stripped, and the updater adds 3,129,504 ([sizes][ev-size], [counts][ev-counts], [build times][ev-j4]). The updater already brings `reqwest`, `hyper` and `rustls`, so the hand-written client costs little beyond its own code. `genai` covers about 15 providers this app doesn't ship, and adds signing for Amazon's model service behind a feature.

The hand-written client ran against OpenRouter on both formats. It streamed, cancelled, hit its idle limit, and read OpenRouter's `usage.cost`, which matched the list price exactly. Its 13 requests cost $0.00024965 ([run log][ev-run]). That is values 3 and 4 of [`VALUES.md`][values]: a smaller download and fewer dependencies, with no lost feature.

## What this closes

This ADR answers the client fork of Linear SRI-43 and replaces "the `llm` crate" of [spec 03][spec03] with the module.

## Risks

- `rustls` 0.23.49 marks `ring`'s provider deprecated, with "no support for post-quantum algorithms". The other provider, `aws-lc-rs`, builds C code. A post-quantum need means that switch.
- Each provider's quirks live in our code. The live suite and the weekly drift check of [the test plan][j0] catch a changed reply shape.
- If step 1's updater ever leaves, the client carries `reqwest`'s 2,648,088 bytes alone.

[plan]: ../plans/2026-12-23-step-03-llm.md
[adr1]: 0001-desktop-stack.md
[spec03]: ../specs/03-llm.md
[s03-5.1]: ../specs/03-llm.md#51-the-module
[values]: ../VALUES.md
[j0]: ../docs/test.md#j0
[ev]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/README.md
[ev-size]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/app-size.txt
[ev-counts]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/crate-counts.txt
[ev-j4]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/compile-times-j4.txt
[ev-run]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/live-run.txt
