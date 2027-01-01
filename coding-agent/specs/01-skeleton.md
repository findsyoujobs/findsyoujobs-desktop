# Step 1: the skeleton

## 1. Outcome

A user installs a signed build, opens it, and sees the new UI's sidebar and a Settings screen where they pick the theme and the language, read the version, and update the app after saying yes. Behind it stand the pieces every later step plugs into: the Cargo workspace, the dispatcher, the type contract, the test rig, CI on 3 OSes, the budget checks and the release pipeline.

## 2. Scope

**In.** The workspace and its 2 first crates (`crates/app` and `crates/core`). The dispatcher with 5 actions. The schema codegen. The UI shell (tokens, fonts, sidebar, Settings with General and About, 13 languages). The rig that drives the real window ([section 5.4][s5.4]). CI. The budget tool. Single-instance, safe external links, the CSP. The signed release pipeline and the updater.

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
| <a id="r1-7"></a>R1.7 | The 7 test seams of [the test plan's section 6.1][t61] compile only under the `test-seams` feature. [J1.13][j1] proves that the release build ignores all 7 | Requirement, [design section 19][brief] done bar, and ruling 6 of [the step 1 plan][rulings] |
| <a id="r1-8"></a>R1.8 | When a second copy of the app starts, it focuses the first and exits | Requirement, old app behaviour |
| <a id="r1-9"></a>R1.9 | The app opens an external URL only when it parses as `http`, `https` or `mailto`, and only in the OS browser | Requirement, old app F-H1 |
| <a id="r1-10"></a>R1.10 | The CSP allows no remote script, style or font, and no connection except the core's own and the update check | Constraint, [`VALUES.md` item 7][values-items] |
| <a id="r1-11"></a>R1.11 | The app bundles its fonts and never fetches a font at run time | Constraint, [`ui.md` section 3.2][ui-3.2] |
| <a id="r1-12"></a>R1.12 | The update check runs only when the user asks. An update installs only after the user says yes. The updater verifies the signature before it writes anything | Constraint and Requirement, [`auto-update.md` section 4][autoupdate-4], and ruling 10 of [the step 1 plan][rulings] |
| <a id="r1-13"></a>R1.13 | The update manifest maps each platform by an explicit table and fails the release on any artifact name it doesn't know | Requirement, Python trap 1 |
| <a id="r1-14"></a>R1.14 | A `.deb` or `.rpm` install never self-replaces. Its update check shows the release page link instead | Decision taken by the agent: `.deb` and `.rpm` can't self-replace ([`auto-update.md`][autoupdate] section 3.5); the AppImage can |
| <a id="r1-15"></a>R1.15 | The app's identifier, bundle name and data folder differ from the old app's, so both install side by side on 1 machine | Requirement, [design section 19][brief] "Running both apps". Values: the name the OS shows is "Finds you jobs" (bundle, Activity Monitor, Spotlight); the identifier is `com.findsyoujobs.app`; the data folder is `findsyoujobs` (maintainer, 2026-10-17) |
| <a id="r1-16"></a>R1.16 | The core holds the theme (light, system, dark) and the language. The UI reads and writes them through `settings.get` and `settings.update`, and keeps no copy in local storage. The store keeps each in its own column of the `settings` row, so both survive a relaunch. The defaults are English and system. The core opens the page with both in its address, and gives the window that theme and its background, so the title bar and the window's first frame already have the kept look. After each change the core sends `settings.changed`, also for a change by Casey or by Undo. The page and the window then read the settings again and show the new look at once ([SRI-176](https://linear.app/srini404/issue/SRI-176)) | Decision taken by the build coordinator in P1.6's brief, 2026-12-23: every setting takes the 1 path of every other action ([`AGENTS.md`][agents], Engineering defaults) |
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
  schema/                  a small binary that writes the action schemas as JSON
ui/                        Vite, React 19, TypeScript, Tailwind 4, i18next, Vitest
tools/budget/              the budget tool (a Rust binary, so it runs on 3 OSes)
package.json               pnpm 9 scripts that run everything from the root
```

The maintainer chose React 19, TypeScript, Vite and Tailwind 4 for `ui/` on 2026-12-23, in ruling 8 of [the step 1 plan][rulings].

Root scripts: `pnpm dev` (the Tauri window, UI on port 1520), `pnpm codegen`, `pnpm test` (cargo test plus vitest), `pnpm lint` (fmt check, clippy, tsc, the doc lint). Port 1520 avoids the old app's 1420, so both dev setups run at once.

### 5.2 The dispatcher

```rust
// crates/core/src/dispatch.rs
pub struct ActionSpec {
    pub name: &'static str,                 // "app.info"
    pub description: &'static str,          // the chat agent's tool description
    pub cost: Cost,                         // Free | LlmSpend | LinkedInMeter | Application
    pub reversibility: Reversibility,       // Read | ReversibleWrite | Irreversible
    pub autonomy: Option<AutonomyRule>,     // the autopilot switch an irreversible action needs
    pub agent: Agent,                       // whether Casey may call it, and at which levels of a chat
    #[cfg(feature = "schema")]
    pub input_schema: fn() -> schemars::Schema,
    #[cfg(feature = "schema")]
    pub output_schema: fn() -> schemars::Schema,
    pub call: fn(Ctx, serde_json::Value) -> BoxFuture<Result<serde_json::Value, CoreError>>,
}

pub static ACTIONS: &[ActionSpec] = &[ /* 1 entry per action, kept sorted by name */ ];

impl Dispatcher {
    pub fn start(actions: &'static [ActionSpec], ctx: impl FnOnce() -> Ctx) -> Result<Self, NoAutonomyRule>;
    pub async fn dispatch(&self, name: &str, input: Value) -> Result<Value, CoreError>;
}
```

- `Dispatcher::start` fails when an irreversible action's `autonomy` is `None`, and the error names that action ([R1.4][R1.4]). The app shows no window then. `start` calls `ctx` only after the check passes, so a refused start builds no context. P11 proves the check through `start` itself ([`verify.md`][verify-p11]). Kani can't build a `Ctx`, because the event channel takes a std mutex. So the proof's `ctx` closure asserts that the table passed, then ends the path.
- `dispatch` looks the name up, deserializes the input, runs the call and serializes the output. An unknown name is `UnknownAction`. An input that is not a JSON object, lacks a field or adds one is `InvalidInput`. The Tauri command reads the call's raw body, so a call with no `name` or no `input`, or a body that is not a JSON object, is `InvalidInput` too.
- `Ctx` names who calls, as `Caller { User, Agent(Turn) }`. `Dispatcher::dispatch` is the user's way in. Casey calls the same function under it, `dispatch::call`, with a `Ctx` that names the turn. `call` checks a call of Casey's against the action's `agent` flag, the chat's level and the autopilot switch, in the pure function `refusal` ([R13.6][sp13-6], [R13.18][sp13-18]). `AutonomyRule` has 1 variant, `ApplyOnItsOwn`, from step 11.
- `Ctx` carries the handles later steps add, such as the store and the runner. In step 1 it holds the event sender, the data folder and the call that hands a link to the OS. Step 2 adds the store.
- Plain function pointers in a static table: 1 dispatcher, no trait ([`AGENTS.md`][agents] rule 6).
- `CoreError { code: ErrorCode, detail: String }`. Its fields are private, so only `CoreError::new` builds one. `ErrorCode` is an enum serialized in snake_case. Step 1 has 6 codes: `unknown_action`, `invalid_input`, `invalid_output`, `action_panicked`, `link_refused` and `link_not_opened`. `dispatch` catches a panic in an action and returns `action_panicked` with the action's name and the panic message, so the window gets an answer. `CoreError::new` keeps the first 200 characters of a longer detail and adds how many it had, so a detail never echoes a long name whole. `detail` goes to the log, never to a screen. The UI shows `t("error." + code)`.

**Step 1's 5 actions:** `app.info`, `app.open_external`, `app.ready`, `settings.get` and `settings.update`, all cost Free. `app.info`, `app.ready` and `settings.get` are reversibility Read and take `{}`. `app.open_external` and `settings.update` are ReversibleWrite. `app.open_external` takes `{ url }` and returns `{ url }`, the link as the OS browser got it ([R1.9][R1.9]). `settings.update` changes the settings that its input names and returns the whole row, as `settings.get` does. `app.info`'s output is `{ version, data_dir, os, arch, build: "release" | "debug" }`, and the About pane renders it. `app.ready` means the UI has mounted its first screen. The UI sends it once, from the ref callback of its root element when React attaches that element, with no observer and no timer. The app does not try to detect paint. The budget tool measures the time to the first frame from outside the app ([section 5.8][s5.8]). `app.ready` lets the scan schedule begin ([R5.20][R5.20]), keeps nothing and returns `{}`.

**Events.** `core` owns 1 `tokio::sync::broadcast::Sender<Event>`. `Event` is a serde enum tagged `type` (`operation.progress` from step 2). `app` forwards each event to the window with `emit`. The capability `crates/app/capabilities/main.json` grants the window `main` only `core:event:allow-listen` and `core:event:allow-unlisten`. A local page calls `dispatch` with no grant, and a remote page can call nothing.

### 5.3 The type contract

1. `crates/schema` reads `ACTIONS` and writes 1 JSON Schema document, `ui/src/api/schema.json`. It holds each action's input and output, `ErrorCode`, `Event` and `CORE_EVENT`, the Tauri event that carries events. Each type sits once in `$defs`. 2 different types with 1 name stop it with an error.
   - The core's `schema` feature derives `JsonSchema` on each contract type and adds the 2 schema fields to `ActionSpec`. Only `crates/schema` and the tests turn it on, so the app as shipped links no schemars.
   - A Rust test fails when `cargo tree` lists schemars among the app's normal dependencies. CI and `pnpm lint` run Clippy on the app alone, so a type that derives `JsonSchema` without the feature fails there.
   - The chat agent reads each action's input schema from `schema.json`, which the core compiles in ([spec 13 section 5.1][sp13-loop]). So the app still links no schemars.
2. `ui/scripts/codegen.mjs` turns it into `ui/src/api/types.ts` with `json-schema-to-typescript`. An input with no fields becomes `Record<string, never>`, because `{}` in TypeScript takes any value. `Event` becomes a union tagged by `type`, or `never` while the core sends no event. The file also holds the error codes and the event channel as values. Each doc comment on a Rust type, field or variant reaches `types.ts` as a doc comment above what it describes.
3. In the same pass, codegen writes a reader for each type into `types.ts`. A reader returns a value of its type, or names the first field that breaks the schema. `tsc` checks each reader against its type, so the readers cannot drift from the types. An object takes exactly its listed fields. An integer takes exactly the values its Rust type holds, within the schema's `minimum` and `maximum`. A JSON number holds every integer only up to 2^53, so an integer crosses as a number only when its Rust type has 32 bits or fewer. Codegen throws on an `i64`, `u64`, `i128`, `u128`, `isize` or `usize` field and names it, and the core sends such a value as a string. Codegen throws on a schema keyword or shape it does not read, so a new shape fails at codegen and never passes unchecked.
4. `ui/src/api/client.ts` exposes `call<A extends ActionName>(name: A, input: Input<A>): Promise<Output<A>>` and `on(eventType, handler)`. It reads every answer and every event through the readers. A refusal with a known code arrives as a `CoreError`. Any other answer or event that breaks the contract throws a `MalformedAnswer` that names the action, or the event channel, and the field. Nothing gets a default value.
5. The client has 1 transport, Tauri's: `invoke("dispatch")` for each call and `listen` for events. Ban B4 fails ESLint on any import of `@tauri-apps/api` outside the client and test files, by its name or by a path into `node_modules`, and on `__TAURI__` or `__TAURI_INTERNALS__` outside the client. It also fails `require`, an `import()` whose name is not a string literal, `import.meta.glob`, and a file that imports a test file but is not a test file ([the rules table][rules-table]). Outside the client and test files, it fails `window`, `globalThis` and `self` anywhere but before a dot or a string literal key, so a key built at run time fails. `comment_check.py` fails an ESLint directive that turns a ban off, even with a reason.
6. CI runs `pnpm codegen` and fails on any diff. A Rust test fails when the committed `schema.json` differs from the core's types.

### 5.4 The rig

The rig is the test code that drives the app's real window, the way the candidate does. It runs the J tests of [the test plan's section 11.1][j1] and its own rows in [section 11.0][j0].

- A test build is the release code plus the 7 test seams of [the test plan's section 6.1][t61]. The seams compile only under the `test-seams` feature ([R1.7][R1.7]).
- Tests call the 8 verbs of [the test plan's section 6.2][t62] through each OS's accessibility API. P1.2 of [the step 1 plan][plan] measures 3 candidates for the verbs' code on macOS, Windows and Linux, and ADR 0002 records the pick.
- The rig records the window. That recording is the video in each pull request's `## Verification`.

### 5.5 The UI shell

- Tokens exactly as [`ui.md` section 3][ui-3], as CSS variables on `:root` and `:root[data-theme="dark"]`, mapped into Tailwind 4's `@theme`. No component writes a raw color.
- Fonts from `@fontsource/plus-jakarta-sans` and `@fontsource/fredoka` (both OFL 1.1), bundled. `THIRD_PARTY_NOTICES.md` lists them.
- The sidebar per [`ui.md` section 4.1][ui-4.1]: the logo and wordmark, and the bottom row with Settings. It is 216 px wide, and 68 px below a window width of 1180 px ([`ui.md` section 6][ui-6]). Usage joins the bottom row in step 3. In step 1 the nav list is empty, and the run inbox and My resume aren't shown (they arrive in steps 2 and 4). v0.1.1 adds the workspace's name to the bottom row ([design section 13.3][ws]).
- The Casey drawing and the icon set as 2 components ([`ui.md` section 3.4][ui-3.4]).
- Settings per [`ui.md`, Settings][ui-4.4], showing 2 items in its nav, General under "Start here" and About under "This Mac":
  - **General**: "The app's language" (13 languages, each in its own name) and "How it looks" (Light, System, Dark, per [R1.19][R1.19]).
  - **About**: the version and build from `app.info`; "Check for updates"; the license line. The link to the source appears from v0.2, when the code goes public ([design section 19.4][s19.4]).
- i18n: `i18next` with 1 file per language under `ui/src/i18n/locales/`. English is the source; every key exists in all 13 files. Arabic sets `dir="rtl"` on `<html>`, and every style uses logical properties.

### 5.6 The updater

This section follows ruling 10 of [the step 1 plan][rulings]. [`ui.md` section 6][ui-6] places the button and each result in About's "Updates" row.

1. "Check for updates" calls the updater plugin's check against the manifest in the GitHub Releases of the public repo `findsyoujobs-releases`, with no sign-in. That repo holds the installers, the manifest and a README, never code (Decision, maintainer, 2026-11-04, [design section 19.4][s19.4]).
2. If a newer version exists, the pane shows its version and notes and an "Install and restart" button.
3. Only that click downloads, verifies the signature, installs and restarts.
4. A `.deb` or `.rpm` install shows "A newer version is out" and the release page link ([R1.14][R1.14]). The app learns its package type from a build-time constant set by each bundle target.

A new Ed25519 keypair signs updates; it's separate from the old app's (that one is the old app's trust root). The private key and its password live as the repo secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and the maintainer keeps an offline backup: losing it strands every install ([`apple-signing.md` section 11][applesigning-11] there).

### 5.7 CI

`.github/workflows/ci.yml`, on every push and pull request. Each job names the pull request of [the step 1 plan][plan] that adds it:

| Job | Runs on | Steps | Added in |
|---|---|---|---|
| rust | ubuntu-22.04, macos-15, windows-latest | `cargo fmt --all --check` (Linux), `cargo clippy --workspace --exclude lint-cases --all-targets -- -D warnings` with the workspace bans (`lint-cases` holds the past mistakes each ban must fire on), `cargo nextest run --workspace` and, for the doc tests, `cargo test --workspace --doc`. A check fails each product crate whose `Cargo.toml` lacks `[lints] workspace = true` | P1.1 |
| ui | ubuntu-22.04, macos-15, windows-latest | ESLint with the bans of `lint/eslint.bans.mjs`, `tsc --noEmit`. P1.4 adds `pnpm codegen` then `git diff --exit-code`, and `vitest run` | P1.1 |
| j | ubuntu-22.04, macos-15, windows-latest | Build the test build, run the J tests through the rig, and upload the J report and the window recordings. Branch protection requires this job | P1.2 |
| kani | ubuntu-22.04 | The Kani proofs: P11 from P1.3, P20 from P1.5 | P1.3 |
| budget | macos-15 | Build the release `.app`, run `tools/budget`, upload `budget.json` | P1.7 |

The repository checks in `repo.yml` (doc lint, license, DCO) stay as they are.

### 5.8 The budget tool

`tools/budget` launches the release binary 5 times and, on each run:

1. records the launch time, then measures the time to the window's first frame from outside the app. It reads the recorders of [the test plan's section 9][t9], which sample the window list every 100 ms and record the screen. The app never reports its own paint. `app.ready` says only that the UI mounted its first screen ([section 5.2][s5.2]);
2. after 30 s idle, reads the physical footprint of the app process and of each WebKit process it started (macOS: `footprint`; Linux: `/proc/<pid>/smaps_rollup`; Windows: the working set);
3. reads idle CPU over those 30 s.

It writes the median of the 4 warm runs to `budget.json` and compares each number with the last release's `budget.json`. A number more than 20% worse fails the build. No measure has a fixed target ([design section 11.1][s11.1], [Q-LAUNCH][q-launch]). The first measurement (T1.7) is the first baseline. CI uploads it as `budget.json`, and T1.7's pull request states its 4 numbers.

`app.ready` is a real action (cost Free, Read) that lets the scan schedule begin ([R5.20][R5.20]), keeps nothing and returns `{}`. No tool reads a time from it, since a J test never calls the app's code ([the test plan's section 6][t6]).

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
| The committed `schema.json` is what the core's types write now, and every action in `ACTIONS` has an input and an output schema | Rust unit | [R1.6][R1.6] |
| The app's normal dependencies hold no schemars, and Clippy on the app alone fails a type that derives `JsonSchema` without the feature | Rust integration, CI | [R1.6][R1.6] |
| A wrong action name or input fails `tsc`. Each error code arrives as a `CoreError`. A malformed answer and an undeclared event throw a `MalformedAnswer` that names the field | vitest, `tsc` | [R1.2][R1.2], [R1.5][R1.5], [R1.6][R1.6] |
| Codegen throws on each schema keyword and shape it does not read. A fixture of 2 events with payloads, held equal to what schemars writes, becomes 1 union, its reader names the field that breaks it, and `on` is typed per event. A second fixture of types with doc comments, held equal the same way, keeps each one in `types.ts` | vitest, `tsc`, Rust unit | [R1.6][R1.6] |
| The UI sends `app.ready` once, when React first attaches its root element, and once under strict mode's double mount. Nothing sends it before that, and a refusal reaches the console | vitest | [R1.17][R1.17] |
| The release build, started with every test seam set, ignores all 7 | [J1.13][j1] | [R1.7][R1.7] |
| `open_external` accepts `https://a.b/c` and `mailto:x@y.z`; refuses `javascript:`, `file:`, a URL with spaces, and an empty string | Rust unit | [R1.9][R1.9] |
| The built app's CSP has no remote source. No request leaves for a font host while every step 1 screen renders, by the network shaper's record | Rust unit, [J1.6][j1] | [R1.10][R1.10], [R1.11][R1.11] |
| The manifest builder maps the 6 known artifact names and fails on an unknown one | Rust unit (in `tools/`) | [R1.13][R1.13] |
| Settings, General and About: screenshots in light, dark and Arabic. Theme and language survive a relaunch | [J1.1][j1] to [J1.3][j1] | [R1.16][R1.16], [`ui.md`][ui] |
| The sidebar is 216 px wide in a 1280 px window and 68 px in a 1024 px window, per [`ui.md` section 4.1][ui-4.1] | No J row checks this yet. P1.6 of [the step 1 plan][plan] adds one | [`ui.md`][ui] |
| The accessibility check on each screen state, in light, dark and Arabic | [J1.14][j1] | [R1.18][R1.18] |
| Clicking "Check for updates" against a local manifest server with a newer signed version shows it. Nothing downloads until "Install and restart" | [J1.7][j1], with the manifest server named in `test-world.json` | [R1.12][R1.12] |
| A second launch focuses the first window | [J1.4][j1], by the rig's `launch` verb | [R1.8][R1.8] |
| The budget tool writes all 4 numbers for the release `.app` | CI | [R1.17][R1.17] |
| Live: install release N on a real Mac, publish N+1, update from About, and the app restarts on N+1 with its data intact, and reads its keychain items with no keychain dialog (old app S-R6: an item's access list is bound to the binary that wrote it) | live, maintainer's Mac | [R1.12][R1.12] |
| Live: a clean macOS user account launches the release build and opens every screen of the step. `log stream --predicate 'subsystem == "com.apple.TCC"'` shows no request but the ones the app names, so no Photos or Media Library dialog appears (old app S-C51: its first scan raised both, and WKWebView is the leading suspect) | live, maintainer's Mac | [R1.10][R1.10] |

## 7. Tasks

Each task names the pull request of [the step 1 plan][plan] that builds it.

| # | Outcome | Depends on | Done check | Pull request |
|---|---|---|---|---|
| T1.1 | The workspace, `crates/app`, `crates/core`, `ui/`; `pnpm dev` opens a window with the identifier and name from [R1.15][R1.15] | none | The window opens on macOS; `cargo test` and `tsc` pass; `pnpm dev` and the old app's `pnpm dev` run at once | P1.1 |
| T1.2 | The dispatcher, `ErrorCode`, `CoreError`, `app.info`, `app.ready`, the events channel, the `dispatch` Tauri command | T1.1 | The Rust unit tests in [section 6][s6] for [R1.2][R1.2] to [R1.4][R1.4] pass, each seen failing first | P1.3 |
| T1.3 | `crates/schema`, `pnpm codegen`, `ui/src/api/` over Tauri's `invoke` and `listen` | T1.2 | Generated types compile. A changed output type breaks `tsc` until codegen runs | P1.4 |
| T1.4 | The UI shell: tokens, fonts, Casey and icons, the sidebar, Settings with General and About, 13 locales, RTL | T1.3, T1.5 | vitest locale tests pass; screenshots in light, dark and Arabic match [`ui.md`][ui] side by side with the design file | P1.6 |
| T1.5 | The rig per [section 5.4][s5.4]: the 8 verbs on 3 OSes, ADR 0002, the data folder and network seams, the window recorder, checks I1, I2, I3 and I8, and the rig rows J0.1, J0.5, J0.6, J0.8 and J0.9 | T1.1 | The rig rows pass in the `j` job on macOS, Windows and Linux, each seen failing first | P1.2 |
| T1.6 | CI per [section 5.7][s5.7] | T1.1 | All jobs are green on a push. A deliberate fmt error turns `rust` red | P1.1 |
| T1.7 | The budget tool and its CI job; the first measurement as the baseline `budget.json` | T1.5 | `budget.json` uploaded, and its 4 numbers stated in the pull request | P1.7 |
| T1.8 | Single-instance, `open_external`, the CSP | T1.2, T1.5 | The [section 6][s6] tests for [R1.8][R1.8] to [R1.11][R1.11] pass | P1.5 |
| T1.9 | The release pipeline, the updater keypair, the manifest builder, the About update flow | T1.4, T1.7; maintainer sets 8 secrets | A tagged release produces a signed, notarized macOS build and the other 3 legs; the live update test passes on the maintainer's Mac | P1.8 |

## 8. Exit check

1. Every test in [section 6][s6] passes, each new one seen failing first.
2. CI is green on all 3 OSes, with the `j` job.
3. `budget.json` exists, and CI compares each build with the baseline.
4. A signed, notarized macOS build opens on a Mac that never ran a dev build, and it updates to the next release only after the user's yes.
5. A fresh agent passed each of the step's pull requests in the Shipping step of the [build flow][buildflow].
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
[s11.1]: ../docs/design/product-and-build.md#111-the-ui-stacks
[s19.4]: ../docs/design/product-and-build.md#194-the-linkedin-module
[s5.7]: #57-ci
[s5.2]: #52-the-dispatcher
[s5.4]: #54-the-rig
[s5.8]: #58-the-budget-tool
[j0]: ../docs/test.md#110-j0-the-rig
[j1]: ../docs/test.md#111-step-1-the-skeleton
[t6]: ../docs/test.md#6-the-black-box
[t61]: ../docs/test.md#61-the-test-contract
[t9]: ../docs/test.md#9-the-screen-monitor
[t62]: ../docs/test.md#62-the-driver
[plan]: ../plans/2026-12-23-step-01-skeleton.md#pull-requests-in-landing-order
[rulings]: ../plans/2026-12-23-step-01-skeleton.md#rulings
[s6]: #6-tests
[talk]: ../talk.md#where-things-stand
[buildflow]: ../agents/build-flow.md
[R1.19]: 01-skeleton.md#r1-19
[R5.20]: 05-discovery.md#r5-20
[ui]: ui.md
[ui-3]: ui.md#3-tokens
[ui-3.2]: ui.md#32-type
[ui-3.4]: ui.md#34-icons-and-casey
[ui-4.1]: ui.md#41-the-sidebar
[ui-4.4]: ui.md#44-settings
[ui-6]: ui.md#6-not-drawn
[ui-7]: ui.md#7-accessibility-and-language
[values-items]: ../VALUES.md#what-we-stand-for
[verify-p11]: ../docs/verify.md#p11
[rules-table]: ../agents/ci-and-merge.md#rules-and-what-enforces-them
[sp13-6]: 13-chat-agent.md#r13-6
[sp13-18]: 13-chat-agent.md#r13-18
[sp13-loop]: 13-chat-agent.md#51-the-loop
