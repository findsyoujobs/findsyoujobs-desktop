# Step 1: the skeleton

## 1. Outcome

A user installs a signed build, opens it, and sees the new UI's sidebar and a Settings screen where they pick the theme and the language, read the version, and update the app after saying yes. Behind it stand the pieces every later step plugs into: the Cargo workspace, the dispatcher, the type contract, the dev bridge, CI on 3 OSes, the budget checks and the release pipeline.

## 2. Scope

**In.** The workspace and its 2 first crates (`app`, `core`). The dispatcher with 1 action. The schema codegen. The UI shell (tokens, fonts, sidebar, Settings with Appearance and About, 13 languages). The dev bridge and the Playwright setup. CI. The budget tool. Single-instance, safe external links, the CSP. The signed release pipeline and the updater.

**Out.**

- Settings that need the database: step 2.
- Every other screen. A nav item appears in the step that builds its screen, so the sidebar never shows an item that leads nowhere (Decision taken by the agent).
- The CDP client: its first slice lands in step 7.

## 3. What the old app teaches

| Read | What it holds |
|---|---|
| `src-tauri/tauri.conf.json` | The window, the CSP, the bundle targets, the DMG layout, the NSIS images |
| `src-tauri/src/lib.rs` | `open_external`'s strict URL parse (its audit item F-H1), the single-instance guard, the macOS dock icon in dev |
| `.github/workflows/ci.yml` | The 3-OS matrix, the Linux WebKitGTK packages, the cargo cache keys |
| `.github/workflows/release.yml` | Signing and notarization: the keychain import, the 6 secrets, the stapling |
| [`docs/internal/apple-signing.md` sections 6][applesigning-6] to 11 | The signing runbook, and which key loss is permanent |
| [`docs/internal/auto-update.md` sections 3][autoupdate-3], 4 and 6 | What a signed updater costs, the positions for the rebuild, the traps paid for |
| `frontend/src/shell/theme.ts`, `LanguageSelect.tsx`, `i18n/` | Theme modes and the 13-language setup, with its coverage tests |

**Defects never to copy** (Fact, from those docs):

1. The manifest builder picked the macOS platform with `name.includes("aarch64")` and sent everything else to Intel. A rename would have pushed the Intel build to every Apple Silicon Mac ([`auto-update.md` section 4][autoupdate-4]).
2. A release check asserted `xcrun stapler validate` on the `.dmg`, which Tauri never staples. Both macOS legs died and the release went out with no macOS build ([`auto-update.md` section 6][autoupdate-6]).
3. `ship.sh` printed "done" when the release existed, even from an earlier failed run. Check the run's own conclusion ([`auto-update.md` section 6][autoupdate-6]).
4. The DMG's icon layout never applied, because Tauri drives Finder through AppleScript, which a headless runner can't run ([`auto-update.md` section 6][autoupdate-6]). Still unsolved there.

**Tests to sort** ([`AGENTS.md`][agents] rule 7): `frontend/src/i18n/localeCoverage.test.ts` and `keyResolution.test.ts` are product rules (every key in every locale). Write them fresh here. The sidecar health and handshake tests test how the Python code was built; leave them.

## 4. Requirements

| # | Requirement | Label, source |
|---|---|---|
| <a id="r1-1"></a>R1.1 | The app is 1 process: the Tauri shell and the core in 1 binary | Requirement, [design section 19][brief] |
| <a id="r1-2"></a>R1.2 | The UI calls the core through exactly 1 Tauri command, `dispatch`, and hears it through Tauri events. No HTTP server ships | Requirement, [design section 19][brief] |
| <a id="r1-3"></a>R1.3 | Every action is 1 async function in `core`, listed once with its name, description, input and output schemas, cost class and reversibility | Requirement, [design section 19][brief], [design section 13.1][chatagent-1] |
| <a id="r1-4"></a>R1.4 | When the dispatcher starts, it refuses to start if an action marked irreversible has no autonomy rule | Requirement, [design section 13.1][chatagent-3] |
| <a id="r1-5"></a>R1.5 | Every failure crosses to the UI as an error code with an i18n string in all 13 languages | Requirement, [design section 19.7, coded errors][browser-6] |
| <a id="r1-6"></a>R1.6 | The UI's TypeScript types are generated from the core's schemas, and CI fails when the committed types differ from a fresh generation | Decision taken by the agent: 1 schema derive serves both the UI's types and the chat agent's tool schemas. A candidate until step 1's spec is re-grilled |
| <a id="r1-7"></a>R1.7 | The dev bridge exists only behind the `dev-bridge` feature in its own crate. CI fails when a release build's dependency tree contains it | Requirement, [design section 19][brief] done bar |
| <a id="r1-8"></a>R1.8 | When a second copy of the app starts, it focuses the first and exits | Requirement, old app behaviour |
| <a id="r1-9"></a>R1.9 | The app opens an external URL only when it parses as `http`, `https` or `mailto`, and only in the OS browser | Requirement, old app F-H1 |
| <a id="r1-10"></a>R1.10 | The CSP allows no remote script, style or font, and no connection except the core's own and the update check | Constraint, [`VALUES.md` item 7][values-items] |
| <a id="r1-11"></a>R1.11 | The app bundles its fonts and never fetches a font at run time | Constraint, [`ui.md` section 3.2][ui-3.2] |
| <a id="r1-12"></a>R1.12 | The update check runs only when the user asks. An update installs only after the user says yes. The updater verifies the signature before it writes anything | Constraint and Requirement, [`auto-update.md` section 4][autoupdate-4] |
| <a id="r1-13"></a>R1.13 | The update manifest maps each platform by an explicit table and fails the release on any artifact name it doesn't know | Requirement, Python trap 1 |
| <a id="r1-14"></a>R1.14 | A `.deb` or `.rpm` install never self-replaces. Its update check shows the release page link instead | Decision taken by the agent: `.deb` and `.rpm` can't self-replace ([`auto-update.md`][autoupdate] section 3.5); the AppImage can |
| <a id="r1-15"></a>R1.15 | The app's identifier, bundle name and data folder differ from the old app's, so both install side by side on 1 machine | Requirement, [design section 19][brief] "Running both apps". Values: the name the OS shows is "Finds you jobs" (bundle, Activity Monitor, Spotlight); the identifier is `com.findsyoujobs.app`; the data folder is `findsyoujobs` (maintainer, 2026-10-17) |
| <a id="r1-16"></a>R1.16 | Theme (light, dark, system), language and the sidebar's width live in the webview's local storage; the core never reads them | Decision taken by the agent: they're view state, and the old app kept the theme the same way |
| <a id="r1-17"></a>R1.17 | CI measures the macOS app size, the first frame, idle memory and idle CPU on every push to `main`, and fails a build more than 20% worse than the last release. No measure has a fixed target | Decision, maintainer ([Q-LAUNCH][q-launch], [design section 19.2][s19.2]) |
| <a id="r1-18"></a>R1.18 | Every screen state in this step passes axe-core with no WCAG 2.2 AA violation, in light, dark and Arabic | Requirement, [`ui.md` section 7][ui-7] |
| <a id="r1-19"></a>R1.19 | The theme picker reads Light, System, Dark, in that order, with a sun, a gear and a moon. System is the default. No screen shows a keyboard shortcut, and no settings page has a button that resets it to its defaults | Decision, maintainer, 2026-12-20, the screen review, round 4 |
| <a id="r1-20"></a>R1.20 | The words that name the computer follow the running system. macOS: "this Mac", "your Keychain", "Terminal", "Finder", "Macintosh HD". Windows: "this PC", "Windows Credential Manager", "PowerShell", "File Explorer", "Local Disk (C:)". Linux: "this computer", "your login keyring", "a terminal", "Files", "your home disk". No screen on Windows or Linux shows a macOS word | Decision, maintainer, 2026-12-20, the screen review, round 5 |

## 5. Design

### 5.1 The tree

```
Cargo.toml                 workspace: members = ["crates/*"]
crates/
  app/                     the Tauri binary (tauri.conf.json, capabilities/, icons/, build.rs)
  core/                    the dispatcher, actions, error codes, events
  devbridge/               feature-gated HTTP bridge for tests; never a dependency of app
  schema/                  a small binary that writes the action schemas as JSON
ui/                        Vite, React 19, TypeScript, Tailwind 4, i18next, Playwright
tools/budget/              the budget tool (a Rust binary, so it runs on 3 OSes)
package.json               pnpm 9 scripts that run everything from the root
```

Root scripts: `pnpm dev` (the Tauri window, UI on port 1520), `pnpm dev:web` (the dev bridge plus Vite on 1520, no window), `pnpm codegen`, `pnpm test` (cargo test plus vitest), `pnpm lint` (fmt check, clippy, tsc, the doc lint), `pnpm e2e` (Playwright on port 15211). Ports 1520 and 15211 avoid the old app's 1420 and 14211, so both dev setups run at once.

### 5.2 The dispatcher

```rust
// crates/core/src/dispatch.rs
pub struct ActionSpec {
    pub name: &'static str,                 // "app.info"
    pub description: &'static str,          // the chat agent's tool description
    pub cost: Cost,                         // Free | LlmSpend | LinkedInMeter | Application
    pub reversibility: Reversibility,       // Read | ReversibleWrite | Irreversible
    pub input_schema: fn() -> schemars::Schema,
    pub output_schema: fn() -> schemars::Schema,
    pub call: fn(Ctx, serde_json::Value) -> BoxFuture<'static, Result<serde_json::Value, CoreError>>,
}

pub static ACTIONS: &[ActionSpec] = &[ /* 1 entry per action, kept sorted by name */ ];

pub enum Caller { User, Agent, Schedule }

pub async fn dispatch(ctx: Ctx, caller: Caller, name: &str, input: Value) -> Result<Value, CoreError>;
```

- `dispatch` looks the name up, checks autonomy for the caller (from step 11 on; the startup check [R1.4][R1.4] runs from today), deserializes the input, runs the call, and serializes the output. An unknown name is `CoreError { code: UnknownAction }`.
- `Ctx` carries the handles later steps add (the store, the runner, the event sender). In step 1 it holds the event sender and the app's version and data folder.
- Plain function pointers in a static table: 1 dispatcher, no trait ([`AGENTS.md`][agents] rule 6).
- `CoreError { code: ErrorCode, detail: String }`. `ErrorCode` is an enum serialized in snake_case; `detail` goes to the log, never to a screen. The UI shows `t("error." + code)`.

**Step 1's 1 action:** `app.info`, cost Free, reversibility Read. Output: `{ version, data_dir, os, arch, build: "release" | "debug" }`. The About pane renders it.

**Events.** `core` owns 1 `tokio::sync::broadcast::Sender<Event>`. `Event` is a serde enum tagged `type` (`operation.progress` from step 2). `app` forwards each event to the window with `emit`; `devbridge` streams the same events as server-sent events.

### 5.3 The type contract

1. `crates/schema` collects `ACTIONS`, writes `ui/src/api/schema.json` (each action's name and input and output schemas) and the `Event` and `ErrorCode` schemas.
2. `json-schema-to-typescript` turns it into `ui/src/api/types.ts`.
3. `ui/src/api/client.ts` exposes `call<A extends ActionName>(name: A, input: Input<A>): Promise<Output<A>>` and `on(eventType, handler)`.
4. The transport picks itself once at startup: inside Tauri it uses `invoke("dispatch")` and `listen`; in a plain browser it posts to the dev bridge and reads its event stream. These 2 transports are the 1 place the UI branches on where it runs.
5. CI runs `pnpm codegen` and fails on any diff.

### 5.4 The dev bridge

`crates/devbridge` is a binary that builds a `Ctx`, binds `127.0.0.1:15212`, and serves 2 routes: `POST /dispatch` (body `{ action, input }`) and `GET /events` (server-sent events). It calls the same `dispatch` as the Tauri command, with `Caller::User`. It also serves test-only routes that seed state (from step 2: `POST /test/reset`, which points the core at a fresh temp data folder). Its HTTP library is axum (dev-only; it never reaches a release build). CI checks: `cargo tree -p app -e normal` must not list `devbridge` or `axum`.

### 5.5 The UI shell

- Tokens exactly as [`ui.md` section 3][ui-3], as CSS variables on `:root` and `:root[data-theme="dark"]`, mapped into Tailwind 4's `@theme`. No component writes a raw color.
- Fonts from `@fontsource/plus-jakarta-sans` and `@fontsource/fredoka` (both OFL 1.1), bundled. `THIRD_PARTY_NOTICES.md` lists them.
- The sidebar per [`ui.md` section 4.1][ui-4.1]: logo and wordmark with the hover motion, collapse button, drag handle with the snap rule, and the bottom row with Settings. Usage joins that row in step 3. In step 1 the nav list is empty, and the run inbox and My resume aren't shown (they arrive in steps 2 and 4). v0.1.1 adds the workspace's name to the bottom row ([design section 13.3][ws]). Until 2026-12-22 this item described an account button, which the screen review's round 2 replaced.
- The Casey drawing and the icon set as 2 components ([`ui.md` section 3.4][ui-3.4]).
- Settings per [`ui.md` section 4.4][ui-4.4], showing the App group with 2 items:
  - **Appearance**: Theme (Light, Dark, System) and Language (13, each in its own name).
  - **About**: the version and build from `app.info`; "Check for updates"; the license line. The link to the source appears from v0.2, when the code goes public ([design section 19.4][s19.4]).
- i18n: `i18next` with 1 file per language under `ui/src/i18n/locales/`. English is the source; every key exists in all 13 files. Arabic sets `dir="rtl"` on `<html>`, and every style uses logical properties.

### 5.6 The updater

1. "Check for updates" calls the updater plugin's check against the manifest URL in this repo's GitHub Releases. The repo will be public, so no login is needed (maintainer, 2026-10-20). Changed 2026-10-30: the repo stays private through v0.1 ([design.md section 19.4][s19.4]), so this anonymous check gets no manifest until v0.2. Changed 2026-11-03: v0.1's builds are public and its code private. CI publishes the installers and this manifest to a public place that holds no code, and the check reads it there ([Q-TEST-BUILDS][q-test-builds]). The place is the public repo `findsyoujobs-releases`, which holds release files and a README, never code (Decision, maintainer, 2026-11-04, [design.md section 19.4][s19.4]).
2. If a newer version exists, the pane shows its version and notes and an "Install and restart" button.
3. Only that click downloads, verifies the signature, installs and restarts.
4. A `.deb` or `.rpm` install shows "A newer version is out" and the release page link ([R1.14][R1.14]). The app learns its package type from a build-time constant set by each bundle target.

A new Ed25519 keypair signs updates; it's separate from the old app's (that one is the old app's trust root). The private key and its password live as the repo secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and the maintainer keeps an offline backup: losing it strands every install ([`apple-signing.md` section 11][applesigning-11] there).

### 5.7 CI

`.github/workflows/ci.yml`, on every push and pull request:

| Job | Runs on | Steps |
|---|---|---|
| rust | ubuntu-22.04, macos-15, windows-latest | `cargo fmt --check` (Linux), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` |
| ui | ubuntu-22.04 | `pnpm codegen` then `git diff --exit-code`, `tsc --noEmit`, `vitest run` |
| e2e | ubuntu-22.04 | build `devbridge`, start it and Vite, `playwright test`, upload the screenshots |
| release-tree | ubuntu-22.04 | `cargo tree -p app -e normal` has no `devbridge` and no `axum` |
| budget | macos-15 | build the release `.app`, run `tools/budget`, upload `budget.json` |

The repository checks in `repo.yml` (doc lint, license, DCO) stay as they are.

### 5.8 The budget tool

`tools/budget` launches the release binary 5 times and, on each run:

1. records the launch time, then reads the first-frame stamp the app writes to stdout when started with `FYJ_MEASURE=1` (the UI calls `app.ready` on its second animation frame; the core prints `READY_EPOCH_MS`);
2. after 30 s idle, reads the physical footprint of the app process and of each WebKit process it started (macOS: `footprint`; Linux: `/proc/<pid>/smaps_rollup`; Windows: the working set);
3. reads idle CPU over those 30 s.

It writes the median of the 4 warm runs to `budget.json` and compares each number with the last release's `budget.json`. A number more than 20% worse fails the build. No measure has a fixed target ([design.md section 11.1][s11.1], [Q-LAUNCH][q-launch]). The first measurement (T1.7) goes to [`talk.md`][talk] as the first baseline.

`app.ready` is a real action (cost Free, Read). It does nothing but the stamp when `FYJ_MEASURE` is unset, and it's how the e2e suite knows the UI has painted.

### 5.9 The release pipeline

`.github/workflows/release.yml`, on a pushed tag `v*`:

1. Build on macos-15 (Apple Silicon), macos-15-intel, windows-latest and ubuntu-22.04.
2. On macOS: import the Developer ID certificate into a temp keychain, sign, notarize with the App Store Connect API key, staple the `.app`. Check only what's been seen to pass: `codesign --verify --deep --strict` on the `.app` and `spctl --assess` on the `.app` (Python trap 2).
3. Build the updater artifacts and their `.sig` files.
4. Write the manifest with an explicit artifact-name-to-platform table. An unknown name fails the run ([R1.13][R1.13]).
5. Publish the installers, their `.sig` files and the manifest as a GitHub Release of `findsyoujobs-releases`, with a token scoped to that repo only.
6. A final job reads the run's own conclusion and fails if any leg failed (Python trap 3).

Secrets (the maintainer sets them; same names as the old repo): `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `KEYCHAIN_PASSWORD`, `APPLE_API_KEY`, `APPLE_API_ISSUER`, `APPLE_API_KEY_CONTENT`, plus the 2 updater secrets above.

## 6. Tests

| Test | Kind | Proves |
|---|---|---|
| `dispatch` returns `app.info`'s output; an unknown name returns `unknown_action` | Rust unit | [R1.2][R1.2], [R1.3][R1.3] |
| Every `ActionSpec` has a non-empty description and schemas that compile; names are unique and sorted | Rust unit | [R1.3][R1.3] |
| A test action marked Irreversible with no autonomy rule makes `Dispatcher::start` fail | Rust unit | [R1.4][R1.4] |
| Every `ErrorCode` variant has a key in all 13 locale files | vitest | [R1.5][R1.5] |
| Every UI string key exists in all 13 locale files, and no component holds a literal user-facing string (a lint over JSX text nodes) | vitest | [R1.5][R1.5], [`ui.md` section 7][ui-7] |
| `pnpm codegen` produces no diff | CI | [R1.6][R1.6] |
| `cargo tree -p app -e normal` holds no `devbridge` or `axum` | CI | [R1.7][R1.7] |
| `open_external` accepts `https://a.b/c` and `mailto:x@y.z`; refuses `javascript:`, `file:`, a URL with spaces, and an empty string | Rust unit | [R1.9][R1.9] |
| The built app's CSP has no remote source; no network request leaves for a font host while Settings renders (Playwright request log) | Rust unit, Playwright | [R1.10][R1.10], [R1.11][R1.11] |
| The manifest builder maps the 6 known artifact names and fails on an unknown one | Rust unit (in `tools/`) | [R1.13][R1.13] |
| Settings, Appearance and About: screenshots in light, dark and Arabic; theme and language survive a reload; the sidebar collapses, drags and snaps per [`ui.md` section 4.1][ui-4.1] | Playwright | [R1.16][R1.16], [`ui.md`][ui] |
| axe-core on each screenshot state | Playwright | [R1.18][R1.18] |
| Clicking "Check for updates" against a local manifest server with a newer signed version shows it; nothing downloads until "Install and restart" | Playwright through the dev bridge, with a stubbed update endpoint | [R1.12][R1.12] |
| A second launch focuses the first window | manual on macOS, recorded in the task's closing comment with a screen recording | [R1.8][R1.8] |
| The budget tool writes all 4 numbers for the release `.app` | CI | [R1.17][R1.17] |
| Live: install release N on a real Mac, publish N+1, update from About, and the app restarts on N+1 with its data intact, and reads its keychain items with no keychain dialog (old app S-R6: an item's access list is bound to the binary that wrote it) | live, maintainer's Mac | [R1.12][R1.12] |
| Live: a clean macOS user account launches the release build and opens every screen of the step. `log stream --predicate 'subsystem == "com.apple.TCC"'` shows no request but the ones the app names, so no Photos or Media Library dialog appears (old app S-C51: its first scan raised both, and WKWebView is the leading suspect) | live, maintainer's Mac | [R1.10][R1.10] |

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T1.1 | The workspace, `crates/app`, `crates/core`, `ui/`; `pnpm dev` opens a window with the identifier and name from [R1.15][R1.15] | none | The window opens on macOS; `cargo test` and `tsc` pass; `pnpm dev` and the old app's `pnpm dev` run at once |
| T1.2 | The dispatcher, `ErrorCode`, `CoreError`, `app.info`, `app.ready`, the events channel, the `dispatch` Tauri command | T1.1 | The Rust unit tests in [section 6][s6] for [R1.2][R1.2] to [R1.4][R1.4] pass, each seen failing first |
| T1.3 | `crates/schema`, `pnpm codegen`, `ui/src/api/` with both transports | T1.2 | Generated types compile; a changed output type breaks `tsc` until codegen runs |
| T1.4 | The UI shell: tokens, fonts, Casey and icons, the sidebar, Settings with Appearance and About, 13 locales, RTL | T1.3 | vitest locale tests pass; screenshots in light, dark and Arabic match [`ui.md`][ui] side by side with the design file |
| T1.5 | `crates/devbridge`, `pnpm dev:web`, the Playwright setup with screenshots and axe | T1.3 | `pnpm e2e` passes locally and its screenshots are looked at |
| T1.6 | CI per [section 5.7][s5.7] | T1.5 | All jobs green on a push; a deliberate fmt error turns `rust` red |
| T1.7 | The budget tool and its CI job; the first measurement written to [`talk.md`][talk] | T1.6 | `budget.json` uploaded, and the first baseline recorded |
| T1.8 | Single-instance, `open_external`, the CSP | T1.2 | The [section 6][s6] tests for [R1.8][R1.8] to [R1.11][R1.11] pass |
| T1.9 | The release pipeline, the updater keypair, the manifest builder, the About update flow | T1.6; maintainer sets 8 secrets | A tagged release produces a signed, notarized macOS build and the other 3 legs; the live update test passes on the maintainer's Mac |

## 8. Exit check

1. Every test in [section 6][s6] passes, each new one seen failing first.
2. CI is green on all 3 OSes, with the release-tree check.
3. `budget.json` exists, and CI compares each build with the baseline.
4. A signed, notarized macOS build opens on a Mac that never ran a dev build, and it updates to the next release only after the user's yes.
5. `/ponytail-review` has run over the step's diff, with its findings fixed.
6. [`talk.md`][talk] "Where things stand" names step 2, task T2.1, as next.

<!-- link targets -->
[R1.10]: 01-skeleton.md#r1-10
[s19.2]: ../docs/design/product-and-build.md#192-budgets-and-the-done-bar
[ws]: ../docs/design/product-and-build.md#133-workspaces-in-v011
[R1.11]: 01-skeleton.md#r1-11
[R1.15]: 01-skeleton.md#r1-15
[R1.12]: 01-skeleton.md#r1-12
[R1.13]: 01-skeleton.md#r1-13
[R1.14]: 01-skeleton.md#r1-14
[R1.16]: 01-skeleton.md#r1-16
[R1.17]: 01-skeleton.md#r1-17
[R1.18]: 01-skeleton.md#r1-18
[R1.2]: 01-skeleton.md#r1-2
[R1.3]: 01-skeleton.md#r1-3
[R1.4]: 01-skeleton.md#r1-4
[R1.5]: 01-skeleton.md#r1-5
[R1.6]: 01-skeleton.md#r1-6
[R1.7]: 01-skeleton.md#r1-7
[R1.8]: 01-skeleton.md#r1-8
[R1.9]: 01-skeleton.md#r1-9
[agents]: ../AGENTS.md
[applesigning-11]: ../../../finds-you-jobs/docs/internal/apple-signing.md#11-care-and-feeding
[applesigning-6]: ../../../finds-you-jobs/docs/internal/apple-signing.md#6-step-5-claude-terminal-import-verify-export
[autoupdate]: ../../../finds-you-jobs/docs/internal/auto-update.md
[autoupdate-3]: ../../../finds-you-jobs/docs/internal/auto-update.md#3-what-unattended-updating-actually-costs
[autoupdate-4]: ../../../finds-you-jobs/docs/internal/auto-update.md#4-positions-for-the-rebuild
[autoupdate-6]: ../../../finds-you-jobs/docs/internal/auto-update.md#6-traps-already-paid-for
[brief]: ../docs/design/product-and-build.md#19-the-build
[browser-6]: ../docs/design/product-and-build.md#1975-coded-errors
[chatagent-1]: ../docs/design/product-and-build.md#131-casey-the-chat-agent
[chatagent-3]: ../docs/design/product-and-build.md#131-casey-the-chat-agent
[q-launch]: ../docs/design/README.md#18-decisions-made
[q-test-builds]: ../docs/design/product-and-build.md#194-the-linkedin-module
[s11.1]: ../docs/design/product-and-build.md#111-the-ui-stacks
[s19.4]: ../docs/design/product-and-build.md#194-the-linkedin-module
[s5.7]: #57-ci
[s6]: #6-tests
[talk]: ../talk.md
[ui]: ui.md
[ui-3]: ui.md#3-tokens
[ui-3.2]: ui.md#32-type
[ui-3.4]: ui.md#34-icons-and-casey
[ui-4.1]: ui.md#41-the-sidebar
[ui-4.4]: ui.md#44-settings
[ui-7]: ui.md#7-accessibility-and-language
[values-items]: ../VALUES.md#what-we-stand-for
