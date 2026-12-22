# ADR 0001: The desktop stack

Status: Decided by the maintainer, 2026-12-14.

## Decision

v0.1.0 is a Rust core in a Tauri 2 app. The Applier drives headless Google Chrome over CDP (the Chrome DevTools Protocol), and the app draws Chrome's screencast frames in its own window. The app uses this setup:

- The app reads a form through its accessibility tree (P2 of [design section 5.8][s5.8]).
- It clicks and types with CDP input, with human-shaped mouse paths and keys.
- It runs Chrome on a profile of its own, fresh at install (AR1 of [design section 12][s12]).
- Each step that calls a model goes through the `llm` crate. The candidate picks the provider and model per kind of work, and the Applier is one more kind ([spec 03 R3.7][r3-7]).

An Electron build is a later option, measured against this one. It is not part of v0.1.0.

## Why

The maintainer ended the architecture tests on 2026-12-14. The evidence is method M3b of the submit-methods lab, taken from [`attempts.csv`][attempts] on 2026-12-14:

- 363 attempts ran in the Tauri shell, all with the setup above.
- 212 submitted, 112 were not sent, 33 were unconfirmed and 6 were refused.

The Chrome, Electron and wry shells also sent forms ([submit-methods.md][submit-methods]). Tauri won on size and idle cost, which are values 3 and 4 of [`VALUES.md`][values].

## What this closes

This ADR answers Q-STACK, Q-WINDOW, Q-PROFILE, Q-VIEW and Q-INPUT of [design section 21][s21]. It replaces the Decision "No architecture is chosen until every architecture test has run" of [design section 18.1][s18.1].

## Risks

- Tauri draws the UI in the OS webview: WKWebView on macOS, WebView2 on Windows and WebKitGTK on Linux. Every screen needs a screenshot test on each OS.
- Headless Chrome is easier for a site to detect than headed Chrome. Under [identity is an arm][submit-methods], the Applier presents Chrome's own signature only after a site blocks it.

[s5.8]: ../docs/design/applying.md#58-how-other-agents-see-a-form-and-act-on-it
[s12]: ../docs/design/browser-and-safety.md#12-the-14-browser-architectures
[s18.1]: ../docs/design/README.md#181-decisions-the-maintainer-made
[s21]: ../docs/design/README.md#21-open-questions
[r3-7]: ../specs/03-llm.md#r3-7
[attempts]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/attempts.csv
[submit-methods]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md
[values]: ../VALUES.md
