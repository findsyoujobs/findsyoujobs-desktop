# Step 9: the browser

## 1. Outcome

The app drives headless Google Chrome, on a profile of the app's own, for every job that needs a real page ([ADR 0001][adr1], [design section 11.3][chrome]). The user watches it live inside the app window, and can take over with 1 click. A stuck page, a crashed browser, a closed tab, a dead DNS name or a 600-character message never wedges the app, never leaves a mystery error, and never sends anything twice. Steps 11, 12 and 13 build on this host.

The design is [design section 19.7][browser]. This spec turns it into code, tests and tasks, and doesn't repeat it.

## 2. Scope

**In.** The rest of the `cdp` crate ([design section 19.7, the CDP client][browser-1]). The browser host with profiles, browser contexts, lanes, deadlines, crash events, the reaper and the coded errors ([design section 19.7, 1 host][browser-2]). The settle-by-reading primitive ([design section 19.7, settle by reading][browser-5]). The screencast and the in-app browser view with take-over. Idle cost ([design section 19.7, idle cost][browser-7]). The failure suite F1 to F11 ([design section 19.7, the failure suite][browser-8]). The headless user agent fix.

**Out.** What runs on the browser: the Applier (step 11), the LinkedIn plugin's flows (step 12), the chat agent's browser tools (step 13). Each of those names its own point of no return and verify read.

## 3. What the old app teaches

| Read | What it holds |
|---|---|
| [design section 19.7][browser] (this repo) | The design and every defect it closes |
| `sidecar/app/browser/host.py`, `broker.py`, `launch.py`, `process.py` | The 1 async host (old app D85), the lane deadline and the Chrome kill by `--user-data-dir` (D77), the launch flags, the idle reap |
| [`docs/internal/evidence/2026-08-07-headless-parity/README.md`][readme] | Headless after a user-agent fix matched headed on 2 of 4 detectors. 2 leaks remained: service workers still report `HeadlessChrome` (fixed by a browser-level `--user-agent` switch), and the window geometry (`outerHeight == innerHeight`), caused by Playwright's viewport override. Typing realism transfers to headless; scroll cadence doesn't. None of it measured LinkedIn |
| `docs/internal/evidence/2026-08-07-headless-parity/screencast_*.json` | Screencast frame cost and throttling |
| `frontend/src/surfaces/BrowserSurface.tsx`, `LinkedInBrowserProvider.tsx`, `BrowserOpPlan.tsx` | The view, its opener, the plan of a browser operation |
| [`docs/internal/applier/window.md` section 4.7][window-4.7], old app D72 | The Applier: 1 shared window, 1 tab per run, a fresh profile per window, 10 runs at once |
| Old app backlog S-A15, S-A16 | Once the Applier creates accounts, a kept profile per employer tenant, and 1 run per tenant at a time |
| [`docs/internal/audit-2026-10-14.md` sections 4.2][audit20261014-4.2], 4.3, 8.9 | The stuck lane, the send that ended in doubt, the 1-host fold |

**Tests to sort.** The Python browser tests drove fakes that never hang or crash ([design section 19][brief] done bar), so they test how the Python code was built: leave them. The failure suite here replaces them.

## 4. Requirements

The design's requirements are in [design section 19.7][browser]. This step adds:

| # | Requirement | Label, source |
|---|---|---|
| <a id="r9-1"></a>R9.1 | 1 browser profile holds every site's sign-ins: LinkedIn, every job board and every ATS account, Workday's 1 per employer tenant included. Each tenant has its own host, so its cookies stay apart inside the profile. PDF export keeps its own headless profile, which visits no site ([step 7][tailoring]). The profile is the app's own, fresh at install ([ADR 0001][adr1]) | Decision, maintainer, 2026-11-04 ([design section 13.3][ws]) and 2026-12-14 ([ADR 0001][adr1]) |
| <a id="r9-2"></a>R9.2 | Each Applier run is 1 tab in the profile's own context, so it carries the profile's sign-ins, with its own lane. Up to 10 tabs are open, at most 1 per origin, and in v0.1 only 1 receives typed input at a time. LinkedIn work admits 1 operation at a time | Decision, maintainer, 2026-11-03 and 2026-11-04 ([Q-APPLY-PARALLEL][q-apply-parallel], [design section 8.5][parallel]) |
| <a id="r9-3"></a>R9.3 | Headless Chrome launches with a browser-level `--user-agent` equal to the installed browser's own headed user agent, and with no viewport override: the window size, screen size and device pixel ratio are 1 coherent set | Requirement, Python headless-parity evidence |
| <a id="r9-4"></a>R9.4 | The view shows 1 page at a time, picked by the user from the live pages. While shown, the page's screencast runs; when nothing shows it, no screencast runs | Requirement, [design section 19.7, idle cost][browser-7] |
| <a id="r9-5"></a>R9.5 | "Take over" in the view pauses the page's lane after its current action, forwards the user's mouse and keys to the page as trusted input, and "Hand back" resumes the lane. A run waiting on the user (a parked CAPTCHA, a login) opens the view on its page | Requirement, the PDF strategy's handoff, Python CAPTCHA wait |
| <a id="r9-6"></a>R9.6 | The host reaps a profile idle for 5 minutes. A live profile with a page shown in the view isn't idle | Requirement, [design section 19.7][browser] F9 |
| <a id="r9-7"></a>R9.7 | Every irreversible action in steps 11 to 13 uses 1 primitive, `settle`, which takes the point of no return and the verify read, and returns `sent`, `not_sent` or `unconfirmed` per [design section 19.7, settle by reading][browser-5] | Requirement, [design section 19.7, settle by reading][browser-5] |
| <a id="r9-8"></a>R9.8 | An `unconfirmed` outcome is stored with what would verify it, and the next attempt at the same action runs the verify read first | Requirement, [design section 19.7, settle by reading][browser-5] |
| <a id="r9-9"></a>R9.9 | When Google Chrome is missing or below the minimum version, every feature that needs it shows 1 state: what is missing, a link to install or update Chrome, and a Check again button. v0.1.0 drives Google Chrome alone. v0.1.1 may accept any Chromium browser on the computer, Chrome first, and let the candidate pick when several are found, after a run checks that each one submits (maintainer, 2026-12-16, the canvas thread on Chrome: not found) | Requirement, [design section 19.7][browser] F7 |
| <a id="r9-10"></a>R9.10 | The app's profile folder lives under `<data>/browser/`, and deleting it in Settings closes its Chrome first | Requirement, [ADR 0001][adr1] |
| <a id="r9-11"></a>R9.11 | The modal browser view shows 1 page for 1 answer the candidate asked to see, such as a commute route ([R5.38][R5.38]). It opens over the current screen as a modal with the page's title, a Close button and Esc, and streams that page's screencast while open. The candidate's mouse and keys reach the page, so the map pans and zooms. Closing it closes the tab. Runs, scans, LinkedIn and forms stay in the live view ([R9.4][R9.4]) | Decision, maintainer, 2026-12-21: "on click is when we show the map... maybe make it a popup modal type thing for the browser view" |

## 5. Design

### 5.1 `cdp` additions

From [design section 19.7, the CDP client][browser-1], beyond step 7's slice: `Target.setDiscoverTargets`, `Target.createTarget` with `background: true`; `Page.startScreencast`, `Page.screencastFrame`, `Page.screencastFrameAck`, `Page.stopScreencast`; `Page.captureScreenshot`; `Page.createIsolatedWorld` and `Runtime.evaluate` in that context (never `Runtime.enable`); `DOM.getDocument`, `DOM.querySelector`, `DOM.querySelectorAll`, `DOM.getBoxModel`, `DOM.describeNode`, `DOM.setFileInputFiles`, `DOM.focus`; `Accessibility.getFullAXTree`, because the Applier reads each form through its accessibility tree ([ADR 0001][adr1]); `Emulation.setFocusEmulationEnabled` on each tab, because without it only the front tab of several fills ([design section 8.5][parallel]); `Input.dispatchMouseEvent`, `Input.dispatchKeyEvent`, `Input.insertText`; `Inspector.targetCrashed`, `Target.detachedFromTarget`, `Target.targetDestroyed`; `Network.enable` only on a page that needs a response status (navigation), and `Page.lifecycleEvent` for load waits.

Helpers on top (in `cdp`): `wait_for(selector, deadline)`, `click(node)` by its box centre with a human-like move, `type_text(node, text, typing_plan)` through `Input.insertText` and key events at a planned cadence, `upload(node, path)`, `text_of(node)`, `screenshot()`.

### 5.2 The host

`crates/browser`:

```rust
pub struct Host { /* profiles, their Chrome children, contexts, lanes, the view, the reaper */ }

impl Host {
    pub async fn page(&self, origin: Origin) -> Result<PageHandle, BrowserError>;
    pub async fn run<T>(&self, page: &PageHandle, deadline: Duration, action: impl FnOnce(&Session) -> BoxFuture<Result<T>>) -> Result<T, BrowserError>;
    pub async fn settle(&self, page: &PageHandle, act: Act, verify: Verify) -> Outcome;
    pub fn show(&self, page: &PageHandle);           // the view
    pub fn take_over(&self, page: &PageHandle);      // pauses the lane
    pub fn hand_back(&self, page: &PageHandle);
}
```

- A lane is 1 tokio task per page with an mpsc queue of actions. Each action carries a deadline from its own work ([design section 19.7, the lane][browser-3]). Past it, the host kills that profile's Chrome by its child handle, fails the running action with `deadline` and every queued one at once, and marks the profile dead until its next use relaunches it.
- Crash events (`Inspector.targetCrashed`, `Target.detachedFromTarget`, pipe EOF) mark the profile dead and fail queued work with `browser_crashed` ([design section 19.1, rule 8][browser-4]).
- `settle` runs `act`. A failure before `act` reports passing its point of no return is `not_sent`. After it, the host runs `verify` up to 3 times, about 5, 15 and 30 s apart, relaunching the profile if needed, and maps its answer to `sent` or `not_sent`; if no read succeeds, `unconfirmed` ([design section 19.7, settle by reading][browser-5]).
- Errors map to codes before they leave the crate: `deadline`, `browser_crashed`, `browser_missing`, `window_closed` (the page's target was destroyed by anyone but the host), `dns`, `tls`, `http_status(n)`, `selector_missing`, `account_wall`, `throttled`, `taken_over` (an action refused while the user drives).
- The reaper is a timer per profile reset by every action, never a poll loop ([design section 19.7, idle cost][browser-7]).
- Admission for the runner (step 2): a browser operation declares its origin. The runner admits 1 operation per origin, up to 10 Applier tabs, 1 LinkedIn operation, and 1 typing tab at a time ([R9.2][R9.2]).

### 5.3 The view

- Frames: when the user shows a page, the host starts its screencast (JPEG, quality 70, `everyNthFrame` 1, at most the view's size in device pixels) and acks each frame; frames go to the UI as a Tauri event carrying the JPEG bytes, and through the dev bridge as base64 for tests. Hiding the view stops the screencast.
- Input: in take-over, the UI sends mouse and key events with the view's coordinates; the host scales them to the page and dispatches them with `Input.*`.
- The view is a screen, not a dialog: a form takes minutes, and a dialog over the board hides the work the candidate opened it to watch (Decision, maintainer, 2026-12-14, the screen review). It opens from a run's Watch, from the sidebar's browser button (shown while any page lives) and from any run that waits on the user. The screen it came from, such as Applications, is its back link, and going back leaves the run running. It lists live pages by profile and title, shows the chosen one, and has Take over and Hand back. While the agent drives the shown page, a blue glow surrounds the view, so the candidate sees at a glance that the agent is working there. Take over removes the glow (maintainer's directive 41, old app S-A13). Casey floats over this screen as over every other; docking it beside the view is a v0.1.1 question for testers (Decision, maintainer, 2026-12-14).

### 5.4 Actions and events

| Action | Cost, reversibility | What it does |
|---|---|---|
| `browser.pages` | Free, Read | Live pages: profile, title, URL, whether a run owns it |
| `browser.show`, `browser.hide` | Free, Read | Starts or stops the view on a page |
| `browser.take_over`, `browser.hand_back` | Free, ReversibleWrite | [R9.5][R9.5] |
| `browser.input` | Free, ReversibleWrite | 1 forwarded input event, only while taken over |
| `browser.profiles`, `browser.delete_profile` | Free, Read / ReversibleWrite | Settings, Data lists profiles with their size; delete closes and removes one |
| `browser.status` | Free, Read | Which browser was found, its version, or `browser_missing` |

Events: `browser.frame { page, jpeg }`, `browser.pages_changed`, `browser.needs_user { page, reason }`.

## 6. Tests

The failure suite is the heart of this step. Each test runs against a real headless Chrome on local fixture pages (`fixtures/browser/`), on the macOS and Linux CI legs, and checks 3 things: the operation lands in a terminal state, the user sees a coded reason, and the next operation on the same profile works ([design section 19.7, the failure suite][browser-8]).

| Test | Proves |
|---|---|
| F1: a lane action whose page script never returns | its deadline kills Chrome; the caller gets `deadline`; the next action relaunches and runs |
| F2: kill Chrome mid-action | queued actions fail at once with `browser_crashed`; the next operation relaunches |
| F3: kill Chrome after a fixture inbox's compose opened, with the message delivered and with it not delivered | `settle` returns `sent` or `not_sent` to match the fixture thread; never failed-and-sent |
| F4: a 600-character message to the fixture inbox, typed at the planned cadence | it sends once and reports `sent` |
| F5: the page's target is destroyed mid-fill | the run lands with `window_closed` |
| F6: DNS failure, TLS failure, HTTP 999 on navigate | `dns`, `tls`, `http_status(999)` |
| F7: no browser installed (a CI leg with none) | each feature shows the missing-browser state |
| F8: a send and a discover queued together on 1 account profile | their actions never interleave (a fixture page logs action order) |
| F9: 4 profiles idle past the reap time | all closed; the app's CPU back to its idle budget |
| F10: a fixture page the error rules don't recognize | its URL, DOM and screenshot are captured and the diagnosis reaches the screen |
| F11: a 10-profile discover with 6 to 10 s pauses between profiles | completes; no lane action exceeds its deadline |
| `Runtime.enable` and every denylisted method are refused, for host calls and plugin traffic alike | [design section 19.7, the CDP client][browser-1] |
| On a fixture page, `navigator.webdriver` is false; the page's and a service worker's user agent hold no `Headless`; `outerHeight` exceeds `innerHeight` | [R9.3][R9.3] |
| 10 fixture forms on 10 origins open at once, and only 1 receives typed input at any moment (a fixture page logs each key's time); a second run on the same origin waits; a signed-in fixture cookie reaches every tab | [R9.2][R9.2] |
| Show a page: frames arrive; hide it: no `screencastFrame` arrives for 5 s | [R9.4][R9.4] |
| Take over: the lane's next action waits; a forwarded click lands on the fixture button; hand back resumes | [R9.5][R9.5] |
| The modal browser view: open it on a fixture page, frames arrive and a forwarded drag reaches the page; Esc closes it, its tab closes, and no `screencastFrame` arrives for 5 s | [R9.11][R9.11] |
| Idle budget: 1 live profile nobody watches, 60 s: the app's own processes at 0.5% of 1 core or less, and the whole tree within 1 point of plain headless Chrome on the same page | [design section 19.7, idle cost][browser-7] |
| The view with live pages, taken over, a page waiting on the user, no browser. Light, dark, Arabic, axe | [`ui.md`][ui] |

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T9.1 | Q-STACK and Q-PROFILE answered | Step 8 | Done: [ADR 0001][adr1] closed both on 2026-12-14 |
| T9.2 | `cdp`: the commands and helpers in [section 5.1][s5.1], with unit tests against recorded protocol traffic | Step 8 | Unit tests pass |
| T9.3 | The host: profiles, contexts, lanes, deadlines, crash events, the reaper, coded errors, admission | T9.2 | F1, F2, F5, F6, F8, F9 pass |
| T9.4 | The launch: browser discovery, the user agent fix, coherent window geometry, the pipe and the Windows fallback | T9.2 | The [R9.3][R9.3] test passes on 3 OSes |
| T9.5 | `settle` with the fixture inbox | T9.3 | F3, F4 pass |
| T9.6 | The screencast, the view, the modal browser view, take-over and input forwarding | T9.3 | The view tests pass; screenshots looked at |
| T9.7 | F7, F10, F11 and the idle budget in CI | T9.3 to T9.6 | All pass on macOS and Linux |
| T9.8 | Settings, Data's profile list, the missing-browser states; 13 languages | T9.6, T9.1 | Screenshots, axe clean |

## 8. Exit check

1. F1 to F11 pass on CI against real Chrome, on macOS and Linux.
2. The idle budget holds in CI.
3. A fresh agent passed the step's pull requests in the Shipping step of the [build flow][build-flow].
4. [`talk.md`][talk] names step 10, task T10.1, as next.

<!-- link targets -->
[R9.2]: 09-browser.md#r9-2
[R9.3]: 09-browser.md#r9-3
[R9.4]: 09-browser.md#r9-4
[R9.5]: 09-browser.md#r9-5
[R9.11]: 09-browser.md#r9-11
[R5.38]: 05-discovery.md#r5-38
[audit20261014-4.2]: ../../../finds-you-jobs/docs/internal/audit-2026-10-14.md#42-aud-3-and-aud-7-a-stuck-browser
[brief]: ../docs/design/product-and-build.md#19-the-build
[browser]: ../docs/design/product-and-build.md#197-the-browser-host
[browser-1]: ../docs/design/product-and-build.md#1971-the-cdp-client
[browser-2]: ../docs/design/product-and-build.md#1972-1-host-owns-every-chrome
[browser-3]: ../docs/design/product-and-build.md#1973-the-lane-and-a-deadline
[browser-4]: ../docs/design/product-and-build.md#191-rules-that-hold-under-any-architecture
[browser-5]: ../docs/design/product-and-build.md#1974-settle-by-reading
[browser-7]: ../docs/design/product-and-build.md#1976-idle-cost
[browser-8]: ../docs/design/product-and-build.md#1977-the-failure-suite
[q-apply-parallel]: ../docs/design/README.md#18-decisions-made
[adr1]: ../adr/0001-desktop-stack.md
[build-flow]: ../agents/build-flow.md#the-flow-for-a-build-step
[chrome]: ../docs/design/product-and-build.md#113-chrome-its-version-and-its-updates
[ws]: ../docs/design/product-and-build.md#133-workspaces-in-v011
[tailoring]: 07-tailoring.md#53-the-first-slice-of-cdp-and-browser
[parallel]: ../docs/design/browser-and-safety.md#85-many-forms-at-once-in-1-profile
[readme]: ../../../finds-you-jobs/docs/internal/README.md
[s5.1]: #51-cdp-additions
[talk]: ../talk.md
[ui]: ui.md
[window-4.7]: ../../../finds-you-jobs/docs/internal/applier/window.md#47-how-many-at-once
