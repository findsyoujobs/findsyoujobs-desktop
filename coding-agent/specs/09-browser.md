# Step 9: the browser

## 1. Outcome

The app drives headless Google Chrome, on a profile of the app's own, for every job that needs a real page ([ADR 0001][adr1], [design section 11.3][chrome]). The candidate watches it live inside the app window, and can take control with 1 click. A stuck page, a crashed browser, a closed tab, a dead DNS name or a 600-character message never wedges the app, never leaves a mystery error, and never sends anything twice. Steps 4, 5, 7, 11, 12 and 13 build on this host.

The design is [design section 19.7][browser], and the client and its transport are [ADR 0006][adr6]. This spec turns them into code, tests and tasks, and doesn't repeat them. Step 9 starts once steps 1 to 3 have landed, and the [step 9 plan][plan] orders its pull requests.

## 2. Scope

**In.** The whole `cdp` crate, the first slice that [spec 07 section 5.3][tailoring] names included ([design section 19.7, the CDP client][browser-1]). The launch: discovery, the version check, the 2 identities, the profile folders. The browser host with profiles, browser contexts, lanes, deadlines, crash events, the reaper and the coded errors ([design section 19.7, 1 host][browser-2]). `print_pdf` for step 7. The settle-by-reading primitive ([design section 19.7, settle by reading][browser-5]). The screencast, the frames channel, take control and the `LivePage` component. Settings' Browser group and the missing-Chrome states. Idle cost ([design section 19.7, idle cost][browser-7]). The failure suite F1 to F12 ([design section 19.7, the failure suite][browser-8]).

**Out.** What runs on the browser: the board reader and the commute (step 5), PDF export (step 7), the Applier (step 11), the LinkedIn module's flows (step 12), the chat agent's browser tools (step 13). Each of those names its own point of no return and verify read. The screens that hold `LivePage` land with their steps: the route dialog with the commute in step 5, and the live view with its step log in step 11 ([section 5.3][s5.3]).

## 3. What the old app teaches

| Read | What it holds |
|---|---|
| [design section 19.7][browser] (this repo) | The design and every defect it closes |
| `sidecar/app/browser/host.py`, `broker.py`, `launch.py`, `process.py` | The 1 async host (old app D85), the lane deadline and the Chrome kill by `--user-data-dir` (D77), the launch flags, the idle reap |
| [`docs/internal/evidence/2026-08-07-headless-parity/README.md`][readme] | Headless after a user-agent fix matched headed on 2 of 4 detectors. 2 leaks remained: service workers still report `HeadlessChrome` (fixed by a browser-level `--user-agent` switch), and the window geometry (`outerHeight == innerHeight`), caused by Playwright's viewport override. Typing realism transfers to headless. Scroll cadence doesn't. None of it measured LinkedIn |
| `docs/internal/evidence/2026-08-07-headless-parity/screencast_*.json` | Screencast frame cost and throttling |
| `frontend/src/surfaces/BrowserSurface.tsx`, `LinkedInBrowserProvider.tsx`, `BrowserOpPlan.tsx` | The view, its opener, the plan of a browser operation |
| [`docs/internal/applier/window.md` section 4.7][window-4.7], old app D72 | The Applier: 1 shared window, 1 tab per run, a fresh profile per window, 10 runs at once |
| Old app backlog S-A15, S-A16 | Once the Applier creates accounts, a kept profile per employer tenant, and 1 run per tenant at a time |
| [`docs/internal/audit-2026-10-14.md` sections 4.2][audit20261014-4.2], 4.3, 8.9 | The stuck lane, the send that ended in doubt, the 1-host fold |
| [The step 9 prototypes][proto] (lab) | The hand-written client against 3 crates, the pipe, the signs of automation, timers with the screen locked, kills, deadlines, a second instance, and the live view's latency and CPU. [The fixes after review][fixes]: a stuck page ended 4 ways, pending calls on a tab that ends, cross-site iframes, identities, take control, exit codes and the stream's cost at 3 rates |

**Tests to sort.** The Python browser tests drove fakes that never hang or crash ([design section 19][brief] done bar), so they test how the Python code was built: leave them. The failure suite here replaces them.

## 4. Requirements

The design's requirements are in [design section 19.7][browser]. This step adds:

| # | Requirement | Label, source |
|---|---|---|
| <a id="r9-1"></a>R9.1 | 1 browser profile holds every site's sign-ins: LinkedIn, every job board and every ATS account, Workday's 1 per employer tenant included. Each tenant has its own host, so its cookies stay apart inside the profile. PDF export keeps its own headless profile, which visits no site ([step 7][tailoring]). The profile is the app's own, fresh at install ([ADR 0001][adr1]) | Decision, maintainer, 2026-11-04 ([design section 13.3][ws]) and 2026-12-14 ([ADR 0001][adr1]) |
| <a id="r9-2"></a>R9.2 | Each Applier run is 1 tab in the profile's own context, so it carries the profile's sign-ins, with its own lane. Up to 10 tabs are open, at most 1 per origin, and in v0.1 only 1 receives typed input at a time. LinkedIn work admits 1 operation at a time | Decision, maintainer, 2026-11-03 and 2026-11-04 ([Q-APPLY-PARALLEL][q-apply-parallel], [design section 8.5][parallel]) |
| <a id="r9-3"></a>R9.3 | Each profile launches in 1 of 2 identities. `headless` is Chrome's own headless launch with no identity flag. `chrome` adds a browser-level `--user-agent` equal to the installed Chrome's headed user agent, `--disable-blink-features=AutomationControlled`, and `--screen-info` and `--window-size` from the candidate's main display, so the window size, the screen size and the device pixel ratio are 1 coherent set. A profile launches as `headless` until a caller sets `chrome`. A switch admits no new operation on the profile, lets those in flight finish, then closes its Chrome and relaunches it in the new identity. The identity holds until the profile is cleared ([the step 9 plan][plan-ident]) | Requirement, Python headless-parity evidence. Decision, maintainer: the app presents Chrome's own signature only after a site blocks it ([ADR 0001][adr1] Risks, the blocked run in [`ui.md` section 4.6][ui-live]) |
| <a id="r9-4"></a>R9.4 | The view shows 1 page at a time, picked from the live pages. While shown and while the app's window is visible, the page's screencast sends 1 picture at its start and 1 for each frame that Chrome draws after a change, so a still page costs nothing. When nothing shows it, or the window is hidden, no screencast runs | Requirement, [design section 19.7, idle cost][browser-7], corrected by [the live view's measurements][live-cast] |
| <a id="r9-5"></a>R9.5 | "Take control" stops the page's current action at its next input event, with `taken_over`, and forwards the candidate's mouse, keys and pasted text to the page as trusted input. While the candidate drives, the app's own input on that page returns `taken_over`, and its reads go on. "Hand back" lets the page's run go on, and the run rereads the page before its next input. Once the candidate pressed something that may send the form, the app never presses Submit in that run again ([R11.16][R11.16]). Leaving the live view hands back. A run waiting on the candidate, such as a parked CAPTCHA or a sign-in, opens the live view on its page ([the step 9 plan][plan-tc]). Built, except that the app does not open the view by itself. The candidate opens it with "Open live view" | Requirement, the PDF strategy's handoff, Python CAPTCHA wait, [`ui.md` section 8.6][ui-flow-control] |
| <a id="r9-6"></a>R9.6 | The host reaps a profile idle for 5 minutes. A live profile with a page shown in the view isn't idle | Requirement, [design section 19.7][browser] F9 |
| <a id="r9-7"></a>R9.7 | Every irreversible action in steps 11 to 13 uses 1 primitive, `settle`, which takes the point of no return and the verify read, and returns `sent`, `not_sent` or `unconfirmed` per [design section 19.7, settle by reading][browser-5] | Requirement, [design section 19.7, settle by reading][browser-5] |
| <a id="r9-8"></a>R9.8 | An `unconfirmed` outcome lives only on step 2's `operations` row, as its unsettled step ([R2.41][r2-41]). Step 9 stores no copy of it. Step 2's runner runs only the act's settle read for that row, which calls `Host::verify`, until a read or the candidate settles it ([the step 9 plan][plan-settle]) | Requirement, [design section 19.7, settle by reading][browser-5]. 1 store for 1 fact: Decision taken by the coordinator, 2026-12-23, on the maintainer's word to use judgement |
| <a id="r9-9"></a>R9.9 | When Google Chrome is missing or older than 159.0.8154.107, every feature that needs it shows 1 state: what is missing, a link to install or update Chrome, and a Check again button. An older Chrome can draw a form without 1 of its rows when the page arrives in 2 parts ([the cause][lost-row]). The app opens no page in it. The app has no code that finds such a lost row, because Chrome 159.0.8154.107 draws every row. While Chrome is missing, the app checks its path again every 5 seconds, and no operation waits on that check. J9.35 decides whether the window's focus event replaces that check ([the step 9 plan][plan], ruling 5). v0.1.0 drives Google Chrome alone. v0.1.1 may accept any Chromium browser on the computer, Chrome first, and let the candidate pick when several are found, after a run checks that each one submits (maintainer, 2026-12-16, the canvas thread on Chrome: not found) | Requirement, [design section 19.7][browser] F7, `SetBrowserGone` in [`ui.md` section 4.11][ui-settings] |
| <a id="r9-10"></a>R9.10 | The app's profile folder is `<data>/chrome`, and PDF export's is `<data>/chrome-pdf`. Clearing the profile in Settings closes its Chrome first | Requirement, [ADR 0001][adr1], the Browser group in [`ui.md` section 4.11][ui-settings] |
| <a id="r9-11"></a>R9.11 | The modal browser view shows 1 page for 1 answer the candidate asked to see, such as a commute route ([R5.38][R5.38]). It opens over the current screen as the route dialog draws it, with a title, a URL pill and a close button, and Esc closes it too. It streams that page's screencast while open. The candidate's mouse and keys reach the page, so the map pans and zooms. Closing it closes the tab. Runs, scans, LinkedIn and forms stay in the live view ([R9.4][R9.4]) | Decision, maintainer, 2026-12-21: "on click is when we show the map... maybe make it a popup modal type thing for the browser view". `ShellRoute` in [`ui.md` section 4.4][ui-route] |
| <a id="r9-12"></a>R9.12 | Every tab the host opens has a window of its own, and focus emulation on before its first load, so its timers, its `requestAnimationFrame` and its screencast run at full rate in the background, with the screen locked and with the display asleep | Requirement, [the step 9 prototypes][proto]: with the screen locked, a background tab without it ran its timers 0 times a second after 90 s and sent 0 screencast frames. On Linux, a tab behind another tab of its window drew 1 frame a second from its first press on ([design section 8.2][d8.2]) |
| <a id="r9-13"></a>R9.13 | No Chrome the app launches opens a debugging port, on any OS. The app speaks CDP only over the launch pipe | Requirement, [ADR 0006][adr6]: a port lets any local program drive the profile and its sign-ins |
| <a id="r9-14"></a>R9.14 | A second Chrome on a profile folder in use is refused with `profile_in_use`, and the first Chrome keeps working | Requirement, [design section 12.6][d12.6]. [The step 9 prototypes][proto]: Chrome exits with code 21 and the first instance keeps answering |
| <a id="r9-15"></a>R9.15 | A helper that acts ends by reading the act's effect in the page, never by the reply to its command. Before a press, the topmost element at the press point is the target or inside it, or the helper fails with `click_blocked`, naming what covers it. A box that the page draws through its label is pressed on that label. When the label's middle takes no press, the helper presses the middle of a part of the label that does. After typing, the helper rereads the field once the next animation frame after the leave key has run, and a value that differs fails with `value_changed`. `settle` rereads every field the run filled right before the act ([the step 9 plan][plan-verbs]) | Requirement, [design section 5.7][d5.7]. The rule is a Decision taken by the coordinator, 2026-12-23, on the maintainer's word to use judgement, after a click on an overlay ran the page's handler 0 times with every reply in |
| <a id="r9-16"></a>R9.16 | For a test run on a live form ([R11.46][R11.46]), the app starts a Chrome that holds back each request that can carry a form out. It does so from the app's first write in a form until this Chrome ends, in every tab, frame and worker. The app judges a request by its kind and does not read its body, because a list of texts to refuse always lacks 1 more way to write them. It refuses each request that has a body, each request of a method other than GET, HEAD and OPTIONS, and each request for a page or a frame. It also refuses a request of any other kind whose address or headers hold a text that the app wrote: the email, or a line of 10 characters or more. The app decodes percent signs and the escapes of JSON until nothing changes, so a text that is written twice over counts too. Upper case and a plus sign for a space make no difference. No host and no address is an exception. Chrome asks the app about each request from its start, and a request that the app can't read gets no answer, so it never leaves. Chrome does not ask about 8 other ways out, so this Chrome lacks them: a WebSocket goes to a port where nothing listens, no page has WebRTC, WebTransport or `PaymentRequest`, and Background Fetch, FedCM, the Reporting API and bodies that stream are off. A body that streams can go on after the first write in a request that went out before it. The page sees a refused request as one that failed, and a page that asked to go elsewhere stays. The app keeps a record of each refused request: the field that it filled or the button that it pressed last, the method, the host, the path without the query, and the kind by Chrome's own name. It never keeps a body. A Chrome that a test run wrote in opens no other tab. The next run waits up to 20 minutes for the open tabs to close, and starts a new Chrome. So a test run and a real run never share a Chrome, and nothing has to count the runs. The Chrome of a real run asks the app about no request. [Section 5.7 of the Applier's spec][still-open] lists the ways that stay open | Decision, manager, 2026-12-31, the second of the 2 layers of [R11.46][R11.46] |
| <a id="r9-17"></a>R9.17 | The candidate can ask for a pause before the press on Submit, until the form goes out. At the press the app gives them the page, as [R9.5][R9.5] does, and presses nothing. It does the same before it types a mailed code, because some pages take the last character as the press. Once they hand it back, the app reads the page and presses Submit. 1 pause stops 1 press. It belongs to the application, and the app stores it. So it outlasts a new page of the form, the questions of the form, a quit, a crash and a second run. Only the candidate ends it: they hand the page back, take the pause back before the app is there, or stop the application. If the app or the page ends while the candidate has the page, the next run has such a pause too. It fills the form again and presses nothing without their word. While the pause lasts, the candidate has the page with its Submit button, and can press it. If the page then says that the employer has the form, the run ends by itself as sent. A run that ends at the pause with no press of theirs sent nothing. One that the app quits in after a press of theirs ends as `unconfirmed`, as it does for any page that they have, and the app asks them if it was sent | Requirement, maintainer, 2027-01-01: "Pause here" on the coming Submit ([the boards][pause-boards]) |
| <a id="r9-18"></a>R9.18 | The page of a job board that a scan reads is a live page, from the first results that it loads. The candidate can watch it, and nobody can take control of it, pause it or send input to it | Requirement, director, 2027-01-01 ([R5.41][R5.41]) |

## 5. Design

### 5.1 The `cdp` crate

The transport and the client follow [ADR 0006][adr6]: the pipe on 3 OSes, NUL-terminated JSON, 1 reader task, every pending call failed at once when the pipe closes, and a denylist checked before a write. Every pending call on a session also fails at once when Chrome reports that its target crashed, detached or was destroyed, with `target_crashed`, `target_detached` or `target_destroyed`. The event ends the call, and no timer waits on it. The crate holds no timer. Its caller bounds each call and each launch with a deadline, which in the app is step 2's `Clock::within`. A call dropped at its deadline is forgotten, and a launch dropped at its deadline kills Chrome.

The client sends these commands and reads these events, from [design section 19.7, the CDP client][browser-1]:

- `Browser.getVersion` and `Browser.close`.
- `Target.setDiscoverTargets` at the launch, `Target.createTarget` with `background: true` and `newWindow: true`, `Target.attachToTarget` with flattened sessions, `Target.closeTarget`, `Target.createBrowserContext` and `Target.disposeBrowserContext`.
- `Target.setAutoAttach` with `autoAttach`, `waitForDebuggerOnStart` and `flatten` on each page session and each iframe session, `Target.attachedToTarget`, and `Runtime.runIfWaitingForDebugger` on each new iframe session.
- `Page.enable`, `Page.navigate`, with `Page.setLifecycleEventsEnabled` and `Page.lifecycleEvent` for load waits, `Page.getFrameTree` and `Page.printToPDF`.
- `Page.javascriptDialogOpening` and `Page.handleJavaScriptDialog`.
- `Page.frameRequestedNavigation`, which ends the reads of a click. Chrome answers no read of a page while the next one loads.
- `Runtime.terminateExecution` and `Page.crash`, for a stuck page.
- `Page.startScreencast`, `Page.screencastFrame`, `Page.screencastFrameAck`, `Page.stopScreencast` and `Page.captureScreenshot`.
- `Page.createIsolatedWorld`, and `Runtime.evaluate` in that context. Never `Runtime.enable`.
- `Runtime.callFunctionOn`, `Runtime.getProperties` and `Runtime.releaseObject`, to act on 1 node in the isolated world of its frame.
- `DOM.describeNode`, `DOM.resolveNode`, `DOM.getFrameOwner`, `DOM.setFileInputFiles` and `DOM.focus`. A selector runs as `querySelectorAll` in the isolated world of each frame. The app never asks for the whole `DOM.getDocument` tree, because the parser refuses JSON nested deeper than 128 levels.
- `Page.setInterceptFileChooserDialog`, so a button that asks for a file opens no dialog of the operating system.
- `Page.setDocumentContent`, for `print_pdf`, and `Page.stopLoading`, after a load that passed its deadline.
- `Browser.setDownloadBehavior` with `deny`, and `Browser.downloadWillBegin`.
- `Accessibility.getFullAXTree`, because the Applier reads each form through its accessibility tree ([ADR 0001][adr1]).
- `Fetch.enable` on the browser itself, `Fetch.requestPaused`, `Fetch.continueRequest`, `Fetch.failRequest` and `Page.addScriptToEvaluateOnNewDocument`, for a test run alone ([R9.16][R9.16]).
- `Emulation.setFocusEmulationEnabled` on each tab ([R9.12][R9.12]).
- `Input.dispatchMouseEvent`, `Input.dispatchKeyEvent`, `Input.insertText` and `Input.dispatchDragEvent`.
- `Inspector.targetCrashed`, `Target.detachedFromTarget` and `Target.targetDestroyed`.
- `Network.enable` on the page and its workers, only from the moment the app puts the first file in a page, with `Network.requestWillBeSent`, `Network.loadingFinished` and `Network.loadingFailed`. They say when the page's scripts have sent the file ([R11.32][R11.32]). The status of a load comes from the document's own `PerformanceNavigationTiming.responseStatus`, and it held on a 999, a 404 and an empty 500 (`tests/page/loads.rs`). The document says it as soon as it arrives, so `go_to` ends there, and `navigate` ends when the page's other requests have ended too.

Helpers on top, in `cdp`: `wait_for(selector, deadline)`, which waits on a DOM mutation, `click(node, path)` at its box centre along a mouse path the caller passes, `type_text(node, text, plan)` through `Input.insertText` and key events at the gaps of a typing plan the caller passes, `upload(node, path)`, `listen(node)`, `answered()` and `sends_after(sent)`, which say what the page sent since then, whether each of its requests has its answer, and when it sends one more, `was_refused()`, which says whether the server refused each of them, `has_candidates_press()`, which says whether the candidate ever pressed the mouse or a key on the page, `frames_around(node)`, which gives each iframe around a node, `drop_file(node, path)`, `text_of(node)`, `ax_tree()`, `screenshot()`, `print_pdf(html, options)`. Every gap of a path or a plan goes through `pace`, and every wait ends on an event under a deadline, as [the step 9 plan's rule on timers][plan-timers] sets out. Every helper that acts ends by reading its effect ([R9.15][R9.15]): `click` checks the press point and the target's state before the press and reads the trusted click after it, `type_text` rereads the field and its validity, `upload` rereads the input's files, and `drop_file` reads the zone's trusted drop. A lane action's deadline is a fixed budget of at least 1 s plus the plan's total time ([design section 19.7, the lane][browser-3]).

The helpers work across cross-site iframes as [the step 9 plan][plan-frames] sets out. Each iframe from another site gets its own session, and each node keeps the session of its frame. `ax_tree` returns every frame's tree as 1 tree. `click` sends its path on the top session in page coordinates, with a `mouseMoved` at the press point before the press. `type_text` focuses the node in its frame, then types on the top session. `upload` and `drop_file` run on the node's frame session. Every input helper checks the page's pause flag before each event it sends ([R9.5][R9.5]).

### 5.2 The host

`crates/core/src/browser`. It is a module of `core`, because the app's 1 deadline clock lives there. Built so far: `open`, `run`, `print_pdf`, `status`, `set_identity` for the profile that visits sites, the reaper and the crash errors. The other calls below are not built. The built `browser.status` returns `chrome`: the version, the path and whether Chrome was there when the app started, or `null` when Google's installer left none. If the Chrome is too old, `chrome` also has `needs`, the oldest version that the app works with. Every call that opens a page then ends with `browser_too_old`. A Chrome that does not start is the error `browser_failed`, and so is one whose version the app can't read. The last version seen is not built.

```rust
pub struct Host { /* profiles, their Chrome children, contexts, lanes, the view, the reaper */ }

impl Host {
    pub async fn status(&self) -> BrowserStatus;
    pub async fn open(&self, jar: Jar) -> Result<Tab, BrowserError>;
    pub async fn close(&self);
    pub async fn settle(&self, page: &PageHandle, act: Act, verify: Verify) -> Result<Outcome, BrowserError>;
    pub async fn verify(&self, page: &PageHandle, verify: Verify) -> Outcome;
    pub async fn print_pdf(&self, html: String, options: PdfOptions) -> Result<Vec<u8>, BrowserError>;
    pub async fn set_identity(&self, profile: Profile, identity: Identity) -> Result<(), BrowserError>;
    pub fn show(&self, page: &PageHandle, size: ViewSize);
    pub fn hide(&self, page: &PageHandle);
    pub async fn take_control(&self, page: &PageHandle);
    pub fn hand_back(&self, page: &PageHandle);
    pub async fn handed_back(&self, page: &PageHandle);
}

impl Tab {
    pub async fn run<T, F>(&self, deadline: Deadline, action: impl FnOnce(Page) -> F) -> Result<T, BrowserError>
    where F: Future<Output = Result<T, PageError>>;
    pub async fn close(self) -> Result<(), BrowserError>;
}
```

- A click says whether the page opened a tab. The tab stays with the page until `Page::opened` takes it, and that call also waits for a tab the page opens later. `Tab::beside` gives that page a lane of its own with the same cookies.
- Discovery reads 1 table with 1 row per OS, each row the install paths Google's installer uses on that OS, checked in order. `status` launches the `pdf` profile, reads `Browser.getVersion`, and returns the path and the version, with the oldest version that the app works with when this one is older, or no Chrome. A launch that exits before Chrome's first reply maps its exit code: 126 or 127 from the shell is `browser_missing`, 21 is `profile_in_use`, and any other code is `launch_failed(n)`, with Chrome's last stderr line in the log. The oldest version is 1 constant, `OLDEST` in [`chrome.rs`](../../crates/core/src/browser/chrome.rs), and each launch compares it with the answer to `Browser.getVersion` before a page opens. Google fixed the lost rows of a form in that version ([R9.9][R9.9]).
- Each launch passes `--disable-features=MacAppCodeSignClone`. Without it, Chrome on macOS runs from a linked copy of its program in a temporary folder. In 2 of 29 runs of `crates/cdp/tests/real_chrome.rs`, a Chrome that started while another removed its copy aborted with "Library not loaded", and each Chrome the tests killed left its copy behind. With the flag, 26 runs passed and left no copy.
- The app ends a Chrome that is not ready in the 15 s after its start, and writes a line in its log. A Chrome is ready once it has answered each command that comes before its first tab. Once the first Chrome's own process is gone, the app starts 1 more on the same folder. The second one has the rest of 75 s, so a minute less the end of the first one, and then the call fails with `deadline`. The `chrome` identity takes 2 Chromes, 1 after the other, and each has its own 75 s. Nothing is sent before Chrome runs, so a second start can't send a form again. In 1 night, 2 of 12,482 starts on the maintainer's Mac stood still for good, and the 69 other Chromes that started in the minute after them all answered ([the stuck start][stuck-start]). 65 of the 12,417 that answered took over 15 s, up to 44.3 s, all while builds kept the disk busy. The app would start each of those again, so the second one gets as long as a first one needs.
- The app gives a new tab 10 s to open. A Chrome that answered at its start can still open no tab: on 1 January 2027, 1 did so on a Mac of GitHub for 4 minutes ([the stuck tab][stuck-tab]). If that Chrome has no open tab, the app writes a line in its log and closes it, kills it after 3 s if it still runs, and tries once more in a new Chrome. The new one may open no tab either, and then the call fails with `deadline`. If another tab is open in that Chrome, for a form, a scan or a sign-in, the Chrome stays as it is and the call fails with `deadline`. Calls that wait for a tab in the same Chrome at that moment all get the same new one. Chrome writes its newest sign-ins as it closes, so the app asks it to close before it kills it. No page is open yet, so a second try can't send a form again.
- Each launch in the `chrome` identity first starts Chrome headless on a blank page, reads its user agent, closes it, and launches with that user agent, `HeadlessChrome` changed to `Chrome`. So an update of Chrome while the app runs leaves no old user agent. A Chrome that then reports another user agent gets closed, and the call fails with `identity_not_applied`.
- The app names the main display to the host once, as it starts, with `Host::is_on`. A Wayland desktop has no main display, so there the app names the first display that the desktop lists. The window of the `chrome` identity is 1440 by 900 CSS pixels, or the display's size when that is smaller. With no display named, `set_identity` to `chrome` fails with `identity_not_applied`, and the profile stays `headless`.
- Each profile folder runs 1 Chrome in 1 identity, stored with the profile: a file named `Refused Headless` in the folder means `chrome`. `Tab::identity` says which one a tab opened in. `set_identity` admits no new operation on the profile, lets those in flight finish, closes Chrome with `Browser.close`, relaunches it in the new identity, and returns ([R9.3][R9.3]).
- Each launch passes `--hide-scrollbars`, in both identities. A picture of the whole page takes a 15 px scroll bar away, and Chrome puts it back only when something on the page changes. That was the mouse press on Submit: the text broke anew, Submit moved 24 px down in the view, and the release missed it ([the lost press][press-lost]). With the flag, the page is laid out the same before, during and after the picture.
- `Jar::Profile` opens a tab in the profile's default context, with the candidate's sign-ins. `Jar::Clean` opens it in a fresh browser context of the main Chrome, disposed with its last tab, for a read that needs no sign-in, such as the commute.
- A lane is 1 tokio task per page with an mpsc queue of actions. Each action carries a deadline from its own work ([design section 19.7, the lane][browser-3]). Past it, the host fails the running action with `deadline` and every queued one at once. It then ends the hang in up to 4 steps, smallest blast radius first: end the script with `Runtime.terminateExecution`, end the tab's renderer with `Page.crash`, close the tab with `Target.closeTarget`, and kill the profile's Chrome with its helpers only when Chrome stops answering `Browser.getVersion` within 1 s or the tab outlives its close. Each step's wait and the condition that moves to the next are in [the step 9 plan][plan-hang]. After step 1 the page and its lane go on. After steps 2 and 3, a later call on the page gets `page_closed`. After step 4, a later call on any page of that Chrome gets `browser_crashed`.
- The host answers each `Page.javascriptDialogOpening` when it comes. It accepts an `alert`, and dismisses a `confirm`, a `prompt` and a `beforeunload` unless the running action names that dialog's text and its answer. While the host closes a tab itself, it accepts that tab's `beforeunload`. It logs each dialog's kind, text and answer.
- Crash events: `Inspector.targetCrashed` on a page fails its current and queued actions with `page_crashed` and closes its lane. `Target.detachedFromTarget` or `Target.targetDestroyed` for a page the host did not close does the same with `window_closed`. Pipe EOF marks the profile dead and fails every page's actions with `browser_crashed` ([design section 19.1, rule 8][browser-4]).
- `Act` holds the fields the run filled with their values, the caller's mark, and the act. `settle` first rereads those fields in 1 round trip, and a field that differs or reads invalid gives `not_sent` with `value_changed`, with nothing sent. It then awaits the mark, step 2's commit of the unsettled step, and returns the mark's own refusal, such as `act_unsettled`, with nothing sent. Then it runs the act. A failure before the act reports passing its point of no return is `not_sent`. After it, the host runs `verify` on the act's page at once, again after each load of that page, and on its DOM mutations, with 1 `verify` in flight at a time, until `verify` answers `sent` or `not_sent` or the caller's deadline passes. An act that `Page.frameRequestedNavigation` does not follow waits for no load. At the deadline, the outcome is `unconfirmed`, and no timer reads again. `verify` runs the verify read alone, on the verify page after a relaunch of the profile, for step 2's settle read ([R9.8][R9.8], [design section 19.7, settle by reading][browser-5], [the step 9 plan's rule on timers][plan-timers]).
- Errors map to codes before they leave the crate: `deadline`, `browser_crashed`, `browser_missing`, `browser_too_old`, `profile_in_use` (Chrome exited with code 21, [R9.14][R9.14]), `launch_failed(n)` (Chrome exited with code n before its first reply), `page_crashed` (the page's renderer crashed), `window_closed` (the page's target was destroyed or detached by anyone but the host), `page_closed` (a call on a page the host closed), `dns`, `tls`, `http_status(n)`, `selector_missing`, `selector_ambiguous` (more than 1 node matches, with the count, and nothing was sent), `format_refused` (a date or time field, and text in another format than the one it keeps), `file_type_refused` (the file input's `accept` list leaves the file out, and nothing was sent), `account_wall`, `throttled`, `taken_over` (input stopped or refused because the candidate took control), `not_in_control` (`browser.input` before take control returned, which the window gets as the detail of `browser_failed`), `click_blocked` (another element covers the press point, named in the error), `target_disabled` (the target is disabled or read-only, and nothing was sent), `click_not_received` (the press went out and no trusted click reached the target, also when the page took the target out at the press), `drop_not_received` (no trusted drop reached the zone), `value_changed` (a field reads other than the typed value, with the value read), `field_invalid` (the page marks the field invalid, with its message), `identity_not_applied` (the computer names no main display, or a relaunched Chrome reads other than its identity). Step 2's `act_unsettled` passes through `settle` unchanged ([R9.15][R9.15]).
- The reaper is a timer per profile reset by every action, never a poll loop ([design section 19.7, idle cost][browser-7]). While Chrome is missing, a check every 5 s, each gap through `pace`, reads the discovery paths. It stops once Chrome answers, or after 12 starts failed, because an installer writes Chrome's program before the parts it needs. It then sends `browser.status_changed`. A quit of the app asks every Chrome to close and waits up to 3 s for its process to end. Chrome writes its newest sign-ins to the profile as it closes ([R9.1][R9.1]), and the next start needs the profile free. At 3 s the app kills a Chrome that still runs, logs `close_forced` and waits for the end of its process. Each Chrome leads a process group, and the kill reaches the whole group. This section said that the app kills Chrome "by its child handle", which left the helpers to end by themselves. On a busy Mac, Chrome's network service then ran on for over 1 minute in 49 of 500 runs of the PDF test ([run 52935002142](https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/52935002142)). A killed Chrome leaves its lock file in the profile, and the next Chrome takes the profile over. P9.5's J9.35 run decides whether the window's focus event replaces it ([R9.9][R9.9], [the step 9 plan's rule on timers][plan-timers]).
- Admission for the runner (step 2): a browser operation declares its origin. The runner admits 1 operation per origin, up to 10 Applier tabs, 1 LinkedIn operation, and 1 typing tab at a time ([R9.2][R9.2]).

### 5.3 The view

- Frames: when the candidate shows a page, the host starts its screencast (JPEG, quality 70, every frame, at most the view's size in device pixels) and acks each frame at once. This section said "`everyNthFrame` 2 for 30 frames a second". With 2, Chrome sent 0 pictures of a still page and dropped every second change of a page that changed 4 times, so a form that the app had just filled showed its old state. Chrome also drops each change that comes while 3 pictures wait for their ack, and never sends it later, so a late ack can't slow the stream down ([the measurements][live-cast]). The UI calls `browser.hide` when the window's document turns hidden, and `browser.show` again when it turns visible with the page still in view. On a busy page, the Chrome tree used a median 27.2% of 1 core at 30 frames a second, against 38.5% at 60 and 15.9% with no stream ([the fixes after review][fixes], item 14). The window opens 1 frames channel when it first shows a page, a raw `tauri::ipc::Channel` made by 1 command in `crates/app`, and each frame goes over it as the page's id and the JPEG bytes. Hiding the view stops the screencast. [The step 9 prototypes][proto] measured the channel at 60 frames a second, with a click reaching a drawn frame in a median 33 ms. Tauri events with base64 drew 56.9 frames a second.
- Input: during take control, the UI sends mouse and key events through `browser.input`, each place as 2 numbers from 0 to 1 across the page. The host scales them to the page and dispatches them with `Input.*`. It does not log the node under each event yet. `browser.input` sent before `browser.take_control` returns gets `not_in_control`. The page gets the main mouse button, the wheel and the keys. Keys held with Cmd stay with the window, and so do those held with Ctrl alone. Pasting and input methods for other scripts are not built.
- A run whose page the candidate takes waits for the hand back, then reads the form again. A field the candidate filled keeps its value. The app fills the fields that are still empty and goes on to Submit. If the candidate pressed Submit, the app does not press it. It reads the page until the form is gone or its deadline passes, and settles by what it read. A page no run owns, such as the route dialog's, takes `browser.input` with no take control ([R9.11][R9.11]).
- `LivePage` is the component that draws the frames. It holds the address bar with the lock, the URL, and "Live, 28 frames a second" or "You are typing". Its frame, named "The page the app is working on", wears `glow` while autopilot drives and `flat` otherwise. With the candidate in control, a pill reads "Your keys and clicks go to this page" ([`ui.md` section 4.6][ui-live]).
- The core counts the pictures of each second, because the UI may run no timer (ban B2). Chrome sends a picture only when the page changes, so a page that stands still reads "Live, 0 frames a second" ([R9.4][R9.4]). The count starts with a picture and stops after 1 second with none.
- `browser.pages_changed` goes out when a page opens or ends, when it goes to another address, when an answer goes in, and when the count of pictures changes.
- "Stop this application" shows until the app presses Submit. After that the form may have gone out, so the button's promise, "Close the form and leave it unsent", would be false. If a press of the candidate or a last "Continue" may have sent the form, the button stays and its hint says "Close the form. It may have gone out." ([R11.16][R11.16]).
- The live view stands in the main area, beside the steps of its row, and not in a dialog ([`ui.md` section 4.6][ui-live]). A form takes minutes, and a dialog over the board hides the work the candidate opened it to watch (Decision, maintainer, 2026-12-14, the screen review). It opens from the run's row in the sidebar, which is then the selected item, and from "Open live view" in the window of a card. It has no back link (Decision, maintainer, 2026-12-17). Leaving it leaves the run running. Casey floats over this screen as over every other. Docking it beside the view is a v0.1.1 question for testers (Decision, maintainer, 2026-12-14).
- Step 9 builds `LivePage` and tests it on recorded frames. The split view of a row, with its header and its steps, lands with the Applier in step 11. The route dialog lands with the commute in step 5. Both hold `LivePage`.

### 5.4 Actions and events

| Action | Cost, reversibility | What it does |
|---|---|---|
| `browser.status` | Free, Read | The path, the version, whether it was there when the app started, and the oldest version that the app works with when this one is older. No Chrome when the computer has none. The last version seen with its time is not built |
| `browser.pages` | Free, Read | Live pages: page id, the application whose form it holds, the job board that a scan reads there, the page's address, how many pictures the window got in the last second, whether the candidate has control, and how many answers the form holds and still wants, or null before the app has read the form |
| `browser.show`, `browser.hide` | Free, Read | Starts the screencast of 1 page to the frames channel and ends the one before it, or ends the one that runs. `browser.show` of a page that no run works on any more fails with `page_closed` |
| `browser.take_control`, `browser.hand_back` | Free, ReversibleWrite | [R9.5][R9.5]. Neither works on the page of a scan ([R9.18][R9.18]) |
| `apply.pause` | Free, ReversibleWrite | [R9.17][R9.17]. It takes an application, and `applications.pause` keeps the reason: `asked`, or `had_page` for a page that the candidate had when it closed. `apply.steps` gives that reason. `browser.pages` says for each page whether a pause is `asked` or `reached` |
| `browser.input` | Free, ReversibleWrite | A list of forwarded input events, sent in their order. On a page a run owns, only after `browser.take_control` returns, and before that `not_in_control` |
| `browser.close_page` | Free, ReversibleWrite | Closes a page no run owns, such as the route dialog's |
| `browser.profile` | Free, Read | The app's profile folder and its size |
| `browser.clear_profile` | Free, ReversibleWrite | Closes the profile's Chrome, then deletes its folder ([R9.10][R9.10]) |

Events: `browser.pages_changed`, `browser.status_changed`, `browser.needs_user { page, reason }`.

## 6. Tests

The failure suite is the heart of this step. Each test runs against a real headless Chrome on local fixture pages (`fixtures/browser/`), on the macOS, Windows and Linux CI legs, and checks 3 things: the operation lands in a terminal state, the candidate sees a coded reason, and the next operation on the same profile works ([design section 19.7, the failure suite][browser-8]). The [step 9 plan][plan] names the first build in which each J row drives the window.

| Test | Proves |
|---|---|
| F1: a lane action whose page hangs 4 ways, each beside 2 neighbour tabs that read every 20 ms, 1 on another site and 1 on the same site: our own script loop, a page script loop, a synchronous XHR to a server that never answers, and a page that allocates until it runs out of memory | The caller gets `deadline` at the deadline, or `page_crashed` for the page out of memory. The steps of [section 5.2][s5.2] end each hang with Chrome still answering: `Runtime.terminateExecution` ends both loops, and `Page.crash` ends the XHR. The neighbours see no error, and the next action on the profile runs |
| F2: kill Chrome mid-action | Queued actions fail at once with `browser_crashed`, and the next operation relaunches |
| F3: kill Chrome after a fixture inbox's compose opened, with the message delivered and with it not delivered | `settle` returns `sent` or `not_sent` to match the fixture thread, never failed and sent |
| F4: a 600-character message to the fixture inbox, typed at the gaps of a typing plan the test builds from fixed gaps | It sends once and reports `sent` |
| F5: the page's target is destroyed mid-fill | The run lands with `window_closed` |
| F6: DNS failure, TLS failure, HTTP 999 on navigate | `dns`, `tls`, `http_status(999)` |
| F7: no browser installed, through the Chrome path seam set to none | Each feature shows the missing-browser state |
| F8: a send and a discover queued together on 1 account profile | Their actions never interleave (a fixture page logs action order) |
| F9: 4 profiles idle past the reap time | All closed, and the app's CPU back to its idle budget |
| F10: a fixture page the error rules don't recognize | Its URL, DOM and screenshot are captured, and the diagnosis reaches the screen |
| F11: a 10-profile discover with 6 to 10 s pauses between profiles | It completes, and no lane action exceeds its deadline |
| F12: a call pending on a tab when the tab crashes, when it is closed, and when it detaches, each under a 60 s deadline | The call ends within 1 s of Chrome's own event: with `target_crashed` after a crash, and with `target_detached` after a close or a detach, because Chrome sends `Target.detachedFromTarget` before `Target.targetDestroyed`. The test waits on the call's result, not on a timer |
| `Runtime.enable` and every denylisted method are refused, for host calls and plugin traffic alike, and none reaches the pipe | [design section 19.7, the CDP client][browser-1] |
| A fixture form on `127.0.0.1` holds a `localhost` iframe, which holds a `[::1]` iframe, each with a text field, a file input, a drop zone and a button | `ax_tree` holds every frame's labels. A click along a path, typed text, `upload` and `drop_file` reach each frame's fields, read back from that frame. Every click is trusted | [ADR 0001][adr1], [the step 9 plan][plan-frames] |
| A page opens an `alert`, a `confirm` and a `beforeunload` while an action runs, and the host closes a tab with a `beforeunload` handler | The `alert` is accepted and the `confirm` dismissed, each logged with its text. The tab closes | [the step 9 plan][plan-hang] |
| On a fixture page in the `chrome` identity, `navigator.webdriver` is false, the page's and a service worker's user agent hold no `Headless`, the screen matches the display, and `outerHeight` exceeds `innerHeight`. In the `headless` identity, the page reads Chrome's own headless values | [R9.3][R9.3] |
| `set_identity` to `chrome` while 2 operations run on the profile | No new operation starts until the switch ends. The 2 finish in the old identity, Chrome relaunches, the next operation reads the `chrome` values, and a cookie set before the switch holds | [R9.3][R9.3] |
| The app on its real event loop scans Reed, which answers a headless Chrome with status 403: [`reed.rs`](../../crates/app/tests/job_board/reed.rs). Every site is on this computer, and the pages are recordings. On Linux the test runs on an X11 desktop, then on a Wayland desktop | The app tells its browser the main display before the scan. Reed gets 1 search from the headless Chrome, then the others in the `chrome` identity. The job arrives with its text, and the scan has no unread board | [R9.3][R9.3] |
| 10 fixture forms on 10 origins open at once, and only 1 receives typed input at any moment (a fixture page logs each key's time). A second run on the same origin waits. A signed-in fixture cookie reaches every tab, and a `Jar::Clean` tab sees none | [R9.2][R9.2] |
| Show a page: 1 frame arrives on the channel, and 1 more after each change. Hide it, or minimize the window: no `screencastFrame` arrives for 5 s | [R9.4][R9.4] |
| Take control while `type_text` types a 600-character message | Typing stops at the next key with `taken_over`, every key that went down came up, and the field holds only the typed part. The run's queued actions fail with `taken_over`. `browser.input` before take control returns gets `not_in_control`. A forwarded click lands on the fixture button, and the log names its node. After hand back, `handed_back` resolves and the candidate's input is still on the page | [R9.5][R9.5] |
| InMobi's real Greenhouse form, recorded: the candidate takes the page once the app has read it, types in "First Name" and hands back. In a second run, they click once and the app starts again while they have the page: [`apply.rs`](../../crates/core/tests/apply.rs) | The record keeps their answer as the candidate's, and the app fills "Last Name" after the hand back. The second run ends as `unconfirmed`, and no run of that application starts again | [R9.5][R9.5] |
| NICE's real Greenhouse form, recorded: the candidate asks for a pause while the app types the last answer. In a second run they take the pause back | The app fills the form, gives the page to the candidate and presses nothing. After the hand back it presses Submit 1 time. The second run presses Submit with no stop. In a third run they click once and the app starts again during the pause, and the run ends as `unconfirmed` ([R9.17][R9.17]) |
| The same form with a pause that the candidate asked for. The run ends to ask them a question, the app quits at the pause, the page dies there, and they stop the application, each in turn | Each later run fills the form, waits at Submit and presses nothing, until the candidate hands the page back or stops it. The server counts 0 forms before that, and 1 after the hand back ([R9.17][R9.17]) |
| The app quits, or the page dies, while the candidate has the page of a run with no pause | The next run waits at Submit with the reason `had_page`, and the server counts 0 forms ([R9.17][R9.17]) |
| The candidate presses Submit in the page at the pause, and the site thanks them | The run ends as sent with no hand back ([R9.17][R9.17]) |
| The modal browser view: open it on a fixture page, frames arrive and a forwarded drag reaches the page. Esc closes it, its tab closes, and no `screencastFrame` arrives for 5 s | [R9.11][R9.11] |
| 2 background tabs for 60 s: the tab with focus emulation fires a 100 ms interval at least 9.5 times a second and sends screencast frames | [R9.12][R9.12] |
| Press a button in each of 2 pages of 1 profile, and in a tab that 1 of them opened: each of the 3 draws more than 10 frames a second | [R9.12][R9.12] |
| While the release build runs a page, the Chrome process tree holds no listening socket, and no Chrome the app starts has `--no-sandbox` on its command line | [R9.13][R9.13] |
| A second launch on the profile folder in use returns `profile_in_use`, and the first Chrome still answers | [R9.14][R9.14] |
| The Chrome path seam names a missing path, a file without the execute bit, and a folder | Each launch returns `browser_missing`, from the shell's exit code 126 or 127 | [R9.9][R9.9] |
| Chrome answers 14 s after its start | It is the only one, and the tab opens | [section 5.2][s5.2] |
| Chrome gives no answer in 15 s, once, and the second start answers 59 s later. Then the same with no answer from the second one | The first one's process is gone and the tab opens in the second. With no answer from both, the call fails with `deadline` after 75 s, and no process is left | [section 5.2][s5.2] |
| A Chrome with no open tab stands still, and the app opens a tab: first 1, then 2 at the same moment, then 2 with 4 s between them. Then the same with a second tab open all the time | That Chrome's process is gone, and each tab opens in the same new Chrome. With another tab open, the call fails with `deadline` after 10 s, and that Chrome and its tab go on | [section 5.2][s5.2] |
| A program that answers as Chrome does and opens no tab, each time it starts. Then the app quits while it waits for the tab | The call fails with `deadline` after 2 starts, and the next call starts a third one. After the quit, no other one starts | [section 5.2][s5.2] |
| Clear the profile while its Chrome runs: Chrome closes first, then the folder is gone | [R9.10][R9.10] |
| The host closes while Chrome holds a new sign-in and is stopped, once for 2 s and once for good | After 2 s, Chrome closes by itself and the sign-in holds. Stopped for good, its process is gone at 3 s, and Chrome starts again on the same profile | [R9.1][R9.1], [section 5.2][s5.2] |
| A quit of the app by the window, by each signal and by the quit event of macOS, right after Chrome answered: [`quit.rs`](../../crates/app/tests/quit.rs) | Chrome's process is gone once the app has ended | [Section 5.2][s5.2] |
| The acting helpers on 6 fixture pages: a button under an overlay, a field a page script clears, a masked phone input, an email field that validates on blur, a button disabled until a field holds text, and a button a page timer enables. Then `settle` with the cleared field | `click_blocked` naming the overlay with no press sent, `value_changed` with the value read, `field_invalid` with the page's message, `target_disabled` with no press sent, a trusted click once `wait_for` sees the button enabled, and `settle`'s `value_changed` before the act | [R9.15][R9.15] |
| `settle` whose mark refuses | `settle` returns the mark's code, and the fixture inbox shows nothing sent | [R9.8][R9.8] |
| A program that answers as Chrome 159.0.8154.106 does, then as 159.0.8154.107 and 160.0.8101.0 | The first one gets no page: the app reads its version, closes it and returns `browser_too_old`, and `browser.status` names 159.0.8154.107. If it stands still once the app asks it to close, the app kills it after 3 s and returns the same error. The other 2 need no update | [R9.9][R9.9] |
| The same program with the version "Canary" | `launch_failed` with that word, and `browser.status` returns `browser_failed` | [R9.9][R9.9] |
| Chrome removed while the app runs, through the Chrome path seam: the next `Host::open` returns `browser_missing`, and `browser.status_changed` reports it. Chrome put back: `browser.status_changed` reports `ready` within 6 s, the 5 s check plus the version probe's launch | [R9.9][R9.9] |
| Idle budget: 1 live profile nobody watches, 60 s: the app's own processes at 0.5% of 1 core or less, and the whole tree within 1 point of plain headless Chrome on the same page | [design section 19.7, idle cost][browser-7] |
| A test run writes "Li" in the recording of WPForms' form, and a mouse presses its Submit | Nothing goes out, and the form stays on the page. The record names "Submit", POST, the host, the path and `Document` | [R9.16][R9.16] |
| A test run writes a short name in the recording of NICE's form. Then a script asks in 15 ways, and no site was seen asking in most of them. 8 are the bodies: the short answers "Li", "Ng", "555", "Yes" and "Paris", the email with the escape `\u0040`, the email in Base64, a PDF alone, no body, a PUT, an OPTIONS and an `XMLHttpRequest`. The others are a DELETE, a keepalive request, a beacon, a ping, a frame, NICE's own Submit, and a new page | A POST before the write goes out. All 15 stay, and the record names each one. A GET that holds none of the texts goes out | [R9.16][R9.16] |
| A test run writes an email of 9 characters, the pay and a letter of 2 lines in the same recording. Then a script asks in 10 ways with a GET: the pay in a query, a path, a picture, a header and a cookie, 1 time or 2 times encoded, the first line of the letter, and the email with a percent sign, or with JSON's escape 1 or 2 times over | All 10 stay, and the record names each one | [R9.16][R9.16] |
| On the same recording a worker, a shared worker and a service worker each send a POST, and open a WebSocket. The page opens a WebSocket too. A frame of another host tells what it could connect with | Nothing goes out. The frame has no WebRTC, no WebTransport and no `PaymentRequest`, and the browser has no Background Fetch, no FedCM and no body that streams | [R9.16][R9.16] |
| A server on this computer serves the same recording over HTTPS, with 2 headers that have Chrome report each picture that the page may not load. A test run and a real run, each in a Chrome of its own, ask for such a picture | The report of the real run arrives, and it holds the page's address. No report of the test run arrives | [R9.16][R9.16] |
| The page of a test run closes, and sends a beacon as it goes | The beacon stays, and the record names it | [R9.16][R9.16] |
| A real run's tab is open when a test run starts. Then a second test run starts before the first writes, a third one after that, and a real run at the end | The first test run waits until the real run's tab is closed. The second shares its Chrome, and the third gets a new one. Each POST of the 3 stays once their app wrote. The POST of the real run goes out | [R9.16][R9.16] |
| Settings' Browser group found, missing and too old, and `LivePage` watching and in control. Light, dark, Arabic, axe | [`ui.md`][ui] |

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T9.1 | Q-STACK and Q-PROFILE answered | none | Done: [ADR 0001][adr1] closed both on 2026-12-14 |
| T9.2 | `cdp`: the transport of [ADR 0006][adr6] on 3 OSes, the client, and the commands and helpers in [section 5.1][s5.1], cross-site iframes included, with unit tests against recorded protocol traffic | Step 3 | Unit tests, the real-Chrome tests, F12, the iframe test and the acting helpers test pass on 3 OSes |
| T9.3 | The host: profiles, contexts, lanes, deadlines and the steps of a stuck page, dialogs, crash events, the reaper, coded errors, admission, `print_pdf`, `set_identity` | T9.2, T9.4 | F1, F2, F5, F6, F8, F9, the dialog test and the identity switch test pass on 3 OSes |
| T9.4 | The launch: discovery, the version probe and the minimum, the 2 identities, the profile folders, `profile_in_use` | T9.2 | The [R9.3][R9.3], [R9.13][R9.13] and [R9.14][R9.14] tests pass on 3 OSes |
| T9.5 | `settle` with the fixture inbox | T9.3 | F3, F4 pass |
| T9.6 | The screencast, the frames channel, take control, input forwarding and `LivePage` | T9.3 | The view tests pass. `LivePage`'s screenshots looked at |
| T9.7 | F7, F10, F11, the idle budget and the focus emulation test in CI | T9.3 to T9.6 | All pass on 3 OSes |
| T9.8 | Settings' Browser group, the missing and too-old states. 13 languages | T9.4, T9.6 | Screenshots, axe clean |
| T9.9 | J9.30, the weekly reCAPTCHA v3 score of the app's own profile on this Mac. The Applier gate covers `cdp` and `browser` from step 11 on, because both sit in the `applier` crate's dependency closure ([design section 18.4][q-gate]) | T9.7 | The check runs once on this Mac and its result file is linked |

## 8. Exit check

The check covers T9.1 to T9.9.

1. F1 to F12 pass on CI against real Chrome, on macOS, Windows and Linux. Step 9 is not done while any Windows check is unproven ([the step 9 plan][plan-win]).
2. The idle budget holds in CI.
3. A fresh agent passed the step's pull requests in the Shipping step of the [build flow][build-flow].
4. [`talk.md`][talk] names the next task of the [build order][order].

<!-- link targets -->
[R9.1]: 09-browser.md#r9-1
[R9.2]: 09-browser.md#r9-2
[R9.3]: 09-browser.md#r9-3
[R9.4]: 09-browser.md#r9-4
[R9.5]: 09-browser.md#r9-5
[R9.9]: 09-browser.md#r9-9
[R9.10]: 09-browser.md#r9-10
[R9.11]: 09-browser.md#r9-11
[R9.12]: 09-browser.md#r9-12
[R9.13]: 09-browser.md#r9-13
[R9.14]: 09-browser.md#r9-14
[R9.15]: 09-browser.md#r9-15
[R9.16]: 09-browser.md#r9-16
[R11.16]: 11-applier.md#r11-16
[R9.17]: 09-browser.md#r9-17
[R9.18]: 09-browser.md#r9-18
[R5.41]: 05-discovery.md#r5-41
[pause-boards]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2027-01-01/README.md
[R11.46]: 11-applier.md#r11-46
[still-open]: 11-applier.md#57-what-a-test-run-leaves-open
[R9.8]: 09-browser.md#r9-8
[R5.38]: 05-discovery.md#r5-38
[R11.32]: 11-applier.md#r11-32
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
[q-gate]: ../docs/design/README.md#184-decisions-the-coordinator-took
[adr1]: ../adr/0001-desktop-stack.md
[adr6]: ../adr/0006-cdp-client-and-chrome-transport.md
[plan]: ../plans/2026-12-23-step-09-browser.md
[plan-hang]: ../plans/2026-12-23-step-09-browser.md#a-stuck-page-step-by-step
[plan-tc]: ../plans/2026-12-23-step-09-browser.md#take-control-in-the-middle-of-an-action
[plan-frames]: ../plans/2026-12-23-step-09-browser.md#cross-site-iframes
[plan-ident]: ../plans/2026-12-23-step-09-browser.md#identities-and-chrome-processes
[plan-timers]: ../plans/2026-12-23-step-09-browser.md#timers-waits-and-pacing
[plan-verbs]: ../plans/2026-12-23-step-09-browser.md#what-each-acting-verb-reads
[plan-settle]: ../plans/2026-12-23-step-09-browser.md#settle-and-step-2
[r2-41]: 02-store-and-runner.md#r2-41
[d5.7]: ../docs/design/applying.md#57-settle-every-submit-by-reading
[d8.2]: ../docs/design/browser-and-safety.md#82-keeping-hidden-work-at-full-speed
[plan-win]: ../plans/2026-12-23-step-09-browser.md#the-windows-transport
[build-flow]: ../agents/build-flow.md#the-flow-for-a-build-step
[chrome]: ../docs/design/product-and-build.md#113-chrome-its-version-and-its-updates
[d12.6]: ../docs/design/browser-and-safety.md#126-which-profile-the-app-drives
[ws]: ../docs/design/product-and-build.md#133-workspaces-in-v011
[tailoring]: 07-tailoring.md#53-the-first-slice-of-cdp-and-browser
[parallel]: ../docs/design/browser-and-safety.md#85-many-forms-at-once-in-1-profile
[readme]: ../../../finds-you-jobs/docs/internal/README.md
[proto]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-09-prototypes/README.md
[fixes]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-09-prototypes/README.md#the-fixes-after-review
[stuck-start]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2027-01-01-chrome-start-stuck/README.md
[stuck-tab]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2027-01-01-chrome-stuck-tab/README.md
[live-cast]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-30-live-view/README.md#how-chrome-sends-the-pictures-of-a-page
[s5.1]: #51-the-cdp-crate
[s5.2]: #52-the-host
[s5.3]: #53-the-view
[talk]: ../talk.md
[order]: ../docs/design/README.md#20-the-build-order
[ui]: ui.md
[ui-live]: ui.md#46-the-live-view-and-the-queue
[ui-route]: ui.md#44-job-detail
[ui-settings]: ui.md#411-settings
[ui-flow-control]: ui.md#86-watch-and-take-control
[window-4.7]: ../../../finds-you-jobs/docs/internal/applier/window.md#47-how-many-at-once
[lost-row]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-rust-tests-by-chance/a-form-row-that-chrome-never-draws.md
[press-lost]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-greenhouse-submit/README.md
