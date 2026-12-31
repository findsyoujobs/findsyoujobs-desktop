# Plan: step 9, the browser

**What changes.** The app gets its own CDP client, the launch of Google Chrome on 3 OSes, the browser host with its lanes and its failure suite, the live view's frames and take control, and Settings' Browser group. Steps 4, 5, 7, 10, 11, 12 and 13 then build on this host, as [the handover table][handover] lists. The requirements are in [spec 09][spec09], the tests are the J9 rows of [the test plan][j9], and the client and its transport are [ADR 0006][adr6].

The [build order][order] runs step 9 right after steps 1 to 3. Linear SRI-44 asked for the forks below, and SRI-31 listed the spec's other gaps. Throwaway prototypes on this Mac settled each fork a run could settle. The [measurements][proto] are in the lab, and [the fixes after review][fixes] hold the later runs, numbered as items.

## Rulings

Every ruling here is a Decision taken by the agent that wrote this plan, from a run or from the docs, and each can be undone. The coordinator took ruling 29, and after the plan's third review it set the shape of rulings 5, 22, 30, 31 and 32. Each of those is a Decision taken by the coordinator, 2026-12-23, on the maintainer's word to use judgement.

| # | Fork | Ruling, and the fact behind it |
|---|---|---|
| 1 | The CDP client: written by hand, or a crate | By hand, in `crates/cdp` ([ADR 0006][adr6]). The prototype client built clean in 8.5 s into 1.84 MB with 2 new packages. chromiumoxide 0.9.1 took 51.6 s, 6.38 MB and 24 new packages, and sends `Runtime.enable` on every page. All 3 crates measured connect over a port and add `--enable-automation` |
| 2 | The transport on each OS | `--remote-debugging-pipe` on all 3 OSes, with no port and no fallback ([R9.13][r9-13]). macOS and Linux get file descriptors 3 and 4 through `/bin/sh`, measured with no `unsafe`. Windows gets the first of 2 transports that passes the probe ([the Windows transport][win]). The design's port fallback on Windows goes, because a port lets any local program drive the profile and its sign-ins |
| 3 | The launch flags. [R9.3][r9-3] and [design section 19.7][d197] say Chrome's signature from the start. [ADR 0001][adr1] and the canvas's blocked run say it only after a site blocks the app | 2 identities per profile, `headless` and `chrome`, with `headless` first. The maintainer-approved ADR and [`ui.md`][ui-live] win: "opens the form again with the signature Chrome itself sends". The design's "no automation flags" can't keep `navigator.webdriver` false: plain `--headless` over the pipe set it to true, and only `--disable-blink-features=AutomationControlled` cleared it. [Identities and Chrome processes][ident] says who switches and what a switch does |
| 4 | The profile folders | `<data>/chrome`, the path Settings draws, and `<data>/chrome-pdf` for PDF export ([R9.10][r9-10]). A read that needs no sign-in, such as the commute, opens a fresh browser context in the main Chrome. In the prototype, a new context saw no cookie from the default one |
| 5 | Chrome missing, and the launch's exit codes | Discovery reads 1 table with 1 row per OS and checks each path before the spawn. A spawn through `/bin/sh` succeeds even when Chrome is gone, and only the shell's exit code says so: 126 from this Mac's `/bin/sh`, and 127 from dash, Ubuntu's `/bin/sh`. Both shells exit with 126 for a file without the execute bit and for a folder ([the fixes][fixes], item 13). So an exit with 126 or 127 before Chrome's first reply is `browser_missing`, an exit with 21 is `profile_in_use` (ruling 10), and any other exit before the first reply is `launch_failed(n)` with Chrome's last stderr line in the log. Chrome exited with 13 when its pipe file descriptors were not open. While Chrome is missing, the app checks the discovery paths again every 5 s, as `SetBrowserGone` in [`ui.md` section 4.11][ui-settings] promises, and no operation waits on the check. Each 5 s gap goes through `pace` ([timers][p-timers]). The check is a poll, so P9.0 records it as a named exception to "No polling" in [design section 19.1][d191], rule 10. An OS file watch would add a crate and 3 back ends for 1 path. The app window's focus event could replace the check, because the candidate comes back to the app after installing Chrome. The lab's run of that event with the screen locked settles nothing, because no candidate runs the app with the screen locked, so this plan cites no run for it. P9.5 owns the check and measures the event by J9.35, on a signed-in screen on macOS, Windows and Linux. If `WindowEvent::Focused(true)` arrives in every round on all 3 OSes, P9.5 checks the paths on that event and on each `Host::open`, and deletes the 5 s check. `ui.md`'s "within 5 seconds" then follows. If the event misses a round on any OS, the check stays, and P9.5's J9.35 run is its reason |
| 6 | Chrome below the minimum | `browser_too_old`. P9.3 sets the minimum to the oldest Chrome for Testing major on which the [R9.3][r9-3] test and the page tests pass, in 1 constant |
| 7 | Chrome updated while the app runs | The version probe reads `Browser.getVersion` on the `pdf` profile at start and on Check again. If a launch reports another product, the host closes that Chrome, probes again and relaunches once |
| 8 | Chrome crashes | Pipe EOF is the signal. After a SIGKILL, the pipe closed in 7 to 14 ms, a pending call failed with `browser_crashed` in 10 to 15 ms, and every Chrome process was gone in 26 to 52 ms ([the prototypes][proto], abstract, item 10) |
| 9 | A stuck page | The 4 steps of [a stuck page, step by step][hang], smallest blast radius first. The host kills Chrome only when Chrome stops answering `Browser.getVersion` within 1 s, or a tab outlives its close. In 25 runs on 5 kinds of hang, no hang needed the kill, and 2 neighbour tabs never saw an error ([the fixes][fixes], items 3 and 4) |
| 10 | A second instance on the profile | `profile_in_use` ([R9.14][r9-14]). A second Chrome on the folder exited with code 21 in 69 to 110 ms, and the first kept answering. A lock left by a SIGKILL did not block a relaunch ([the fixes][fixes], item 13) |
| 11 | Background tabs with the screen locked or the display asleep | Focus emulation on every tab before its first load ([R9.12][r9-12]). With the screen locked, an emulated tab ran a 100 ms interval 10.0 times a second for 7 minutes. A plain one fell to 0 after 90 s and sent 0 screencast frames |
| 12 | How frames reach the window | 1 raw `tauri::ipc::Channel` per window, each message a page id and the JPEG. It drew 60 frames a second, and a click reached a drawn frame in a median 33 ms and a 95th percentile 104 ms. Tauri events with base64 drew 56.9. The app process used 5.8% of 1 core while streaming and 0.0% with the screencast stopped. The spec's dev bridge goes, because step 1 builds none |
| 13 | How input reaches the page | `browser.input` carries a list of events, each place as 2 numbers from 0 to 1 across the page, and the host scales it and sends `Input.dispatchMouseEvent` or `Input.dispatchKeyEvent`. 0 of 20 forwarded clicks were missed. It reaches the page only after `browser.take_control` returns ([take control][tc]) |
| 14 | Where the failure suite runs | Every test in [spec 09 section 6][sp9-tests] runs on the hosted macOS, Windows and Linux runners, which all carry Google Chrome, at version 159 when this plan was written. SRI-31 had macOS and Linux only. F7 runs on each leg with the Chrome path seam set to none |
| 15 | What runs only on this Mac | J9.33, the timers with the screen locked and the display asleep, for 7 minutes, and J9.30, the weekly live score. A pull request that names either ships 1 command, `cargo test -p findsyoujobs-browser --test mac_only -- --ignored --test-threads=1`, which runs those rows and writes 1 result file. For J9.33, the file holds the JSON lines of each tab, the `pmset -g log` lines of the run and the screen lock reading. The coordinator runs the command on this Mac before the pull request's verdict and commits the file to the lab repo's `coding-agent/evidence/`, and the pull request links it. When P9.10 merges, the coordinator starts a weekly scheduled task on this Mac that runs J9.30's command and commits its file the same way. J9.17 waits for step 11. J9.19, the X13 stress rerun, runs on the hosted macos-15 runner, whose 3 cores and 7 GB come closest to the design's 4-core 8 GB laptop |
| 16 | The step order | T9.1 is done. T9.2 starts once step 3 lands. Step 9 builds the whole `cdp` crate, so it also builds the slice [spec 07 section 5.3][sp7-slice] gives step 7, and step 7 calls `print_pdf`. Step 7's plan rewrites its section 5.3 and T7.5. Step 8's exit check, which names T9.1 as next, follows the build order in step 8's plan |
| 17 | Other Chromium browsers | v0.1.0 drives Google Chrome only, and v0.1.1 may accept any Chromium browser. [R9.9][r9-9] holds the maintainer's word of 2026-12-16, later than the "v0.2" of [design section 11.3][d113]. P9.0 brings section 11.3 in line |
| 18 | The rig's view of Chrome with no port | In test builds, the Chrome path seam names a launcher that adds a port for the rig's own CDP connection ([`test.md` section 6.3][t63]). J9.34 runs the release build, which has no seams, and finds no port |
| 19 | Spec 09's UI text against the canvas | The canvas wins. "Take over" becomes "Take control". The live view has no back link. The sidebar's browser button becomes the run's row in Working. The page list becomes the "Forms open now" strip with "1 form at a time". The blue glow becomes the frame's `glow` while autopilot drives and `flat` otherwise. The modal's "title, Close button and Esc" becomes the route dialog's title, URL pill and close button, with Esc. "Settings, Data" with a profile list becomes the Browser group's 1 profile row, with "Reveal in Finder" and "Clear it". "Watch" becomes "Open live view" |
| 20 | Where the screens land | No screen before step 5 shows a page. Step 9 builds `LivePage`, Settings' Browser group and the missing-Chrome states. The route dialog lands with the commute in step 5, and the live view screen with the Applier in step 11. Both hold `LivePage`. The Browser group's "Sites it is signed in to" and "Watch an application live" rows land with step 11, which builds what they open |
| 21 | The ADR's number | 0006. `main` held ADR 0001, and the open pull requests held 0002 to 0005. The push that set this number read `coding-agent/adr/` on `main` and the files of every open pull request |
| 22 | The Windows transport | `--remote-debugging-io-pipes` with handles from `interprocess` first, then file descriptors 3 and 4 through a `cmd.exe` redirect. Neither needs `unsafe` code in our crates. The probe measures both, and what happens next follows 1 of 3 cases: a way passed, no way passed, or the probe could not start ([the Windows transport][win]). The third case held for P9.1, so P9.1b runs the probe |
| 23 | A call pending on a tab that ends | The client fails every pending call on a session at once when Chrome reports that its target crashed, detached or was destroyed: `target_crashed` on `Inspector.targetCrashed`, `target_detached` on `Target.detachedFromTarget`, and `target_destroyed` on `Target.targetDestroyed`. The event ends the call, and no timer waits. With this, a call under a 60 s deadline ended 262 ms after `Page.crash`, 1.1 ms after `Target.closeTarget` and 0.2 ms after `Target.detachFromTarget`. Without it, each call waited for its deadline, because Chrome never answers a call on a crashed or closed tab ([the fixes][fixes], item 2). The host maps `target_crashed` to `page_crashed`, and the other 2 to `window_closed` when the host did not end the tab itself |
| 24 | Forms inside cross-site iframes | Each cross-site iframe gets its own flat session through `Target.setAutoAttach`, and the helpers read and act through it ([cross-site iframes][frames]). The top page's session saw nothing inside such a frame |
| 25 | Identities and Chrome processes | 1 Chrome per profile folder, with 1 identity per launch. A switch drains the profile and relaunches it ([identities and Chrome processes][ident]) |
| 26 | Who writes typing plans and mouse paths | Step 11's first pull request writes `crates/human` from public descriptions and the lab's own measurements, and its writer never reads GPL-3.0 source ([typing plans and mouse paths][human]) |
| 27 | The live view's frame rate | The screencast sends every frame, and only while the candidate watches: the view shows the page and the app's window is visible. On a busy page, the Chrome tree used a median 38.5% of 1 core at 60 frames a second, 27.2% at 30, 26.8% at 15 and 15.9% with no stream, and its memory did not change with the rate ([the fixes][fixes], item 14). This ruling said "`everyNthFrame` 2, 30 frames a second". With 2, a still page sends no picture and every second change is lost ([the measurements][live-cast]), so a page that moves all the time now costs the 38.5% and a still form costs nothing. The UI calls `browser.hide` when the window's document turns hidden |
| 28 | Take control in the middle of an action | The action stops at its next input event with `taken_over`, and the run rereads the page at hand back ([take control][tc]) |
| 29 | Q-GATE-SCOPE | Decision taken by the coordinator, 2026-12-23, on the maintainer's word to use judgement ([design section 18.4][gate-dec]): the Applier gate runs on every change inside the `applier` crate's dependency closure, which holds `crates/cdp`, `crates/browser` and the `llm` crate. No step 9 pull request runs it, because the `applier` crate lands in step 11. P9.10 builds J9.30 and adds no list of paths, because the J workflow reads the closure from `cargo metadata` ([`test.md` section 5.1][t51]) |
| 30 | Timers | Each timer is a wait on an event under a deadline that fails loud, or a deliberate delay through 1 function, `findsyoujobs_cdp::pace`. Clippy's ban fails every other timer call, and a check counts the lines that suppress the ban ([timers: waits and pacing][p-timers]) |
| 31 | How a verb that acts ends | It ends by reading the act's effect, never by the reply to its command. A press first checks that the target is the topmost element at the press point, and typing ends by rereading the field ([what each acting verb reads][verbs]). With every reply in, a click on an overlay ran the page's handler 0 times, and a field a script cleared read "ada" and then "", in the verifier's runs for this plan's third review |
| 32 | Where an `unconfirmed` outcome lives | Only on step 2's `operations` row, as its unsettled step ([R2.41][r2-41]). Step 9 keeps no table of its own, and it marks, reads and settles an act through 3 of step 2's calls ([`settle` and step 2][p-settle]) |

## A stuck page, step by step

A lane action that passes its deadline fails with `deadline` at that moment, and the actions queued behind it fail at once with `deadline`. So the caller's answer never waits for the steps below. The host then ends the hang with the first step that works, smallest blast radius first. The times come from 25 runs on 5 kinds of hang: our own `while(true){}`, a page script loop, a synchronous XHR to a server that never answers, an `alert`, and a page that allocates until it runs out of memory. In each run, 2 neighbour tabs read every 20 ms, 1 on another site and 1 on the hung tab's site ([the fixes][fixes], items 3 to 5).

**Dialogs, at once.** A dialog blocks its page before any deadline: an `alert` blocked even a read in the isolated world. So the host turns on `Page.enable` on every tab and answers each `Page.javascriptDialogOpening` when it comes, with `Page.handleJavaScriptDialog`. It accepts an `alert`. It dismisses a `confirm`, a `prompt` and a `beforeunload`, unless the running action names that dialog's text and its answer, because accepting a `confirm` can be a submit. While the host closes a tab itself, it accepts that tab's `beforeunload`. It logs each dialog's kind, text and answer. An answered `alert` freed its page in 2.4 ms.

**At the deadline**, the host first sends `Browser.getVersion`. If Chrome gives no answer within 1 s, the host goes straight to step 4. In all 25 runs, Chrome answered in 0.1 to 5.7 ms. Otherwise:

1. **End the script.** The host sends `Runtime.terminateExecution` on the page's session, then 1 read in the isolated world. If both answer within 500 ms each, the hang is over, and the page and its lane go on. For a script loop, ours or the page's, the call answered in 0.2 to 0.4 ms, and the read answered. For a synchronous XHR, the call got no answer in 2 s.
2. **End the tab's renderer.** The host sends `Page.crash` on the page's session and waits up to 1 s for `Inspector.targetCrashed`. It came for the hung tab only, in 207 to 311 ms, for each of the 4 kinds of hang still running. The host then closes the crashed tab with `Target.closeTarget`, which took 1.2 ms. If the event does not come within 1 s, the host goes to step 3.
3. **Close the tab.** The host sends `Target.closeTarget` and waits up to 1 s for `Target.targetDestroyed`. It came 502 to 512 ms later for a hung renderer, and in 1 to 3 ms for a page with an `alert` open or a page that had crashed. Chrome sends this event only with target discovery on, so the client turns discovery on at the launch.
4. **Kill Chrome.** The host kills that profile's Chrome by its child handle when Chrome did not answer `Browser.getVersion` within 1 s, or when the tab outlived step 3. Pending calls fail with `browser_crashed` in 10 to 15 ms, and the next use relaunches in 208 to 219 ms ([the prototypes][proto], abstract, item 10).

**What the hung tab's run sees.** Its action gets `deadline`. After step 1, its page is still open. After steps 2 and 3, its page is gone, and a later call on that page handle gets `page_closed`. After step 4, Chrome is gone, and a later call on any of its pages gets `browser_crashed`. A page that ran out of memory crashed by itself 1.45 to 1.55 s after the run began. Its pending call ended with `target_crashed`, which the host maps to `page_crashed`, before any deadline.

**What the other tabs' runs see.** Steps 1 to 3 touch only the hung tab. In every run, both neighbour tabs answered every read, and none saw an error. The slowest read of each of the 25 runs took 1.9 to 288 ms. In 10 more runs of the out-of-memory hang, it took 74.8 to 94.2 ms ([the second review's runs][rev2], item 3). The worst of any run was 787 ms, in the verifier's run of that hang for this plan's second review. So a lane action's fixed budget is at least 1 s. The Chrome tree used 3 to 10% of 1 core in the 2 s after the step that ended the hang, and a new tab on the hung site answered. Only step 4 reaches the other tabs: each of their runs gets `browser_crashed` for its current action, and its queued actions fail at once.

**After a kill.** The runner queues no run again by itself. Each run the kill ended fails loud with `browser_crashed`. A run past its point of no return settles by its verify read, so nothing is sent twice. Step 11's plan decides whether a job gets a new run.

## Timers: waits and pacing

Every timer in step 9 is 1 of 2 kinds, and ban B2 governs both. A wait ends on an event, and a deliberate delay goes through `pace`.

**Kind 1, a wait for something to happen.** It waits on an event, under a deadline that fails loud with a coded error. No timer stands in for the event. When the event comes, the wait reads the effect it waited for, and a read that disagrees fails with its own code. These are the waits of this plan. The times come from [the second review's runs][rev2], items 4 to 7.

| Wait | The event that ends it | The effect it reads | The failure it names |
|---|---|---|---|
| A CDP call | Its reply, the session-end event of ruling 23, or pipe EOF | A read call's reply is its effect. The verb that sent an acting call reads that call's effect, by row 5 | `deadline` at the call's deadline. `target_crashed`, `target_detached` or `target_destroyed` when its tab ends. `browser_crashed` at pipe EOF |
| Chrome's first answer after a launch | The reply to `Browser.getVersion`, or the child's exit with its code (ruling 5) | The reply's product and version, against the version probe's (ruling 7) and the minimum (ruling 6) | `deadline` after 1 minute with the time waited, and the host kills the child. A machine that had not started Chrome before took 3.4 to 5.1 s on macOS, 0.9 to 8.4 s on Linux and 4.5 to 8.3 s on Windows. Each range is 8 machines. With 4 starts at once, 1 took 43.7 s ([run 52983508443](https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/52983508443)). Exit code 126 or 127 gives `browser_missing`, 21 gives `profile_in_use`, and any other code `launch_failed(n)`. A version below the minimum gives `browser_too_old` |
| A page loaded, after a navigation, or after an act that `Page.frameRequestedNavigation` follows | `Page.frameNavigated` for the main frame gives the new `loaderId`, then `Page.lifecycleEvent` `load` for that `loaderId`. A read that needs the page's late requests waits for `networkIdle` of the same `loaderId`. The old page's own lifecycle events still came after a click, so a wait ignores every other `loaderId`. A submit that the server answered 700 ms later reached `load` 737 to 744 ms after the click, and `networkIdle` 1,442 to 1,764 ms after it. An act that no `Page.frameRequestedNavigation` follows waits for no load, because a page that answers by script never navigates | 1 read of the document's URL and `readyState`, in the same round trip as the caller's first read | `deadline`. A load that fails gives `dns`, `tls` or `http_status(n)` |
| `wait_for`, and every mark a page adds later, such as a confirmation or a button that turns enabled | An awaited `Runtime.evaluate` in the isolated world returns a promise, which a `MutationObserver` resolves when the mark or the state appears. It answered 0.5 to 2.2 ms after the page added the mark | The promise's value: the mark's text, or the node's state | `deadline`. A mark that never came ended the call at its 3 s deadline, at 3,001 and 3,003 ms |
| An acting verb: `click`, `type_text`, `upload` or `drop_file` | The reply to its last `Input.*` or `DOM.*` call. For typed text, the next drawing after the leave key, by [what each acting verb reads][verbs] | The read that [what each acting verb reads][verbs] gives that verb | That table's codes: `click_blocked`, `target_disabled`, `click_not_received`, `value_changed`, `field_invalid` and `drop_not_received`. `deadline` when a reply does not come |
| `settle`'s verify read | After the act, the verify read runs at once, again after each load of the act's page by row 3, and on DOM mutations by row 4. 1 verify read runs at a time, and the mutations that come during it queue exactly 1 more. An act on a page that answers by script never navigates, so its verify read runs on mutations only. After a relaunch, the verify page loads by row 3 first | The verify read's answer, `sent` or `not_sent`, with the text it matched | `unconfirmed` at the caller's deadline, step 2's `Deadline::SETTLE_READ` ([`settle` and step 2][p-settle]). Nothing rereads on a timer, and only step 2's events start the read again |
| Each step of [a stuck page][hang] | The replies and events that section names | Step 1: 1 read in the isolated world answers. Step 2: `Inspector.targetCrashed`. Step 3: `Target.targetDestroyed`. Step 4: pipe EOF | That step's 500 ms or 1 s, then the next step. After step 4, every tab's current action fails with `browser_crashed` |
| Take control | The reply to the input event in flight | The helper reads the pause flag before its next event and stops. The action returns what it did: the count of keys typed, or the mouse path's last point | `taken_over` to the run. `deadline` when the reply in flight does not come |
| An identity switch | Each operation in flight ends, then pipe EOF after `Browser.close`, then row 2 | 1 read of `navigator.webdriver` and the user agent on a blank page of the new Chrome, against the identity | Each operation's own deadline, then row 2's codes. `identity_not_applied` when the read does not match the identity |
| The reaper | The profile's next action, which starts the 5 minutes again | After `Browser.close`, pipe EOF | After 5 minutes with no action, the host closes that Chrome and logs it. If pipe EOF does not come within 1 s, the host kills the child by its handle and logs `close_forced` |
| A test that measures over a window, such as J9.20's 60 s, the 60 s focus emulation test and J9.33's 7 minutes | The fixture page's own timer ends the window and adds a done mark, which the test waits for by row 4. A control tab without focus emulation is read once, after the app tabs' marks | The counts in the done mark | The window plus 10 s, then the test fails |
| A test that proves an event does not come, such as "no `screencastFrame` arrives for 5 s" | That event | The host's own count of that event, read once at the deadline | The event arrives, and the test fails. A count of 0 at the deadline is the pass |

Every other test waits the same way, on the event its check names, such as J9.4's wait for the idle profile's pipe EOF. 2 timers are not waits with a deadline, each for a reason:

- `Host::handed_back` waits for the candidate. Hand back, leaving the live view and quitting the app each resolve it, and no deadline takes the page from the candidate.
- The 5 s check of ruling 5 is a named exception to "No polling" until P9.5's J9.35 run settles the window's focus event. No operation waits on it, and its gaps go through `pace`.

J9.30's weekly run is no timer in the app: the coordinator's scheduled task on this Mac starts it (ruling 15).

**Kind 2, a deliberate delay.** A delay is the gap between 2 keys, between a mouse move and its press, between the points of a mouse path, between the steps of a paced flow, such as F11's pauses, and between 2 checks of ruling 5's poll. It is not a wait. Nothing learns from it that something happened.

1. Every delay goes through 1 function, `pub async fn pace(gap: Duration)`, in `crates/cdp/src/pace.rs`, exported as `findsyoujobs_cdp::pace`. It holds the only suppression of ban B2 in step 9's code: 1 `#[expect(clippy::disallowed_methods, reason = "...")]`, whose reason names this section.
2. Clippy's lint enforces the rule. `clippy.toml` bans under ban B2 every timer entry point the crates can reach: `std::thread::sleep`, `tokio::time::sleep`, `sleep_until`, `interval`, `interval_at`, `timeout` and `timeout_at`. `tokio::time::timeout` stands in for a wait everywhere but step 2's `Clock::within`, which bounds a wait on an event by a named deadline. Step 2's P2.3 adds the timer bans that [step 2's plan][sp2-plan] lists. P9.2 adds any of these that `main` lacks when P9.2 starts, and changes every ban B2 reason to name `findsyoujobs_cdp::pace`.
3. Clippy matches the function that a call resolves to, whatever path names it, so a re-export needs no entry of its own. In a probe crate on Rust 1.100.1, the ban fired on the verifier's `use tokio::time::{Duration, interval};` followed by `interval(gap)`. It also fired on `use tokio::time::sleep as nap`, on `use std::thread::*` with `sleep`, on a function pointer to `tokio::time::sleep`, and on a sleep inside `tokio::select!` ([the third review's runs][rev3], item 3).
4. In that probe, 3 lint names hid the ban: `clippy::disallowed_methods`, its group `clippy::style`, and `clippy::all`. Each hid it in `allow` or `expect`, as an inner or an outer attribute, and inside `cfg_attr`. `#[allow(warnings)]` and the other 8 Clippy groups left the ban firing, because the workspace sets the lint to `deny`.
5. P9.2 adds `.github/scripts/b2_allows.py`. It reads every file that `git ls-files '*.rs'` lists, except `lint/cases/`, and counts each `allow` or `expect` attribute that names 1 of the 3 lint names of item 4. Its table names each file that may hold one and how many: `crates/cdp/src/pace.rs` 1, and step 2's `crates/core/src/clock.rs` with the count it holds on `main` when P9.2 starts, 3 when this plan was written. The check fails when a file outside the table holds one, or a file holds more than its count. Its unit tests feed it each form of item 4 as text and expect each counted. Ban B2's row of [the rules table][rules] names it, as `rules_check.py` requires.
6. P9.2 adds 9 case files to `lint/cases/rust/src/`, beside step 2's `b2_waits.rs`, and lists each in `lint_cases.py` against `clippy::disallowed_methods` and ban B2. Each holds 1 call that Clippy must fail:
   - `b2_interval_import.rs`: the verifier's `use tokio::time::{Duration, interval};`, then `interval(gap)`.
   - `b2_interval_at.rs`: `tokio::time::interval_at`.
   - `b2_sleep_renamed.rs`: `use tokio::time::sleep as nap;`, then `nap(gap)`.
   - `b2_sleep_glob.rs`: `use std::thread::*;`, then `sleep(gap)`.
   - `b2_sleep_pointer.rs`: `tokio::time::sleep` taken as a function pointer.
   - `b2_sleep_in_select.rs`: `tokio::time::sleep` as an arm of `tokio::select!`.
   - `b2_sleep_until.rs`: `tokio::time::sleep_until`.
   - `b2_timeout.rs`: `tokio::time::timeout` around a reply.
   - `b2_timeout_at.rs`: `tokio::time::timeout_at` around a reply.
7. `type_text`, `click` along a path, every paced flow and ruling 5's check call `pace` for each gap. Each input helper checks the pause flag after each gap, before its next event, as [take control][tc] needs.
8. The gaps come from the caller's typing plan or mouse path. Step 9's tests use fixed gaps, and step 11's `crates/human` makes the real ones. The numbers stay in the lab's evidence, [L12][l12], and this plan quotes none.

## What each acting verb reads

A verb that acts ends by reading the act's effect in the page, never by the reply to its command (ruling 31). A reply says only that Chrome dispatched the input. Each read runs in the isolated world of the node's frame, in 1 round trip with the check before it.

| Verb | Before it acts | The effect it reads | The failure it names |
|---|---|---|---|
| `click` | 1 read: the topmost element at the press point is the target or inside it, and the target is enabled. The same read adds a listener in the isolated world for the target's `click` | After the `mouseReleased` reply, 1 read: a trusted `click` reached the target. The read also returns the target's `checked`, `value` and `aria-expanded` | `click_blocked`, naming the element that covers the target, with no press sent. `target_disabled`, with no press sent. `click_not_received`, when the press went out and no trusted click reached the target |
| `type_text` | 1 read: the field is enabled and not read-only | After the leave key, Tab unless the plan names another, the verb waits for the first report of an `IntersectionObserver` on the document, in the isolated world. Chrome sends that report with the next drawing, after the page's `requestAnimationFrame` handlers. It also sends it in an iframe of another site that is out of view, where `requestAnimationFrame` never runs ([the test][scrolled-away]). By then the page's input, change and blur handlers and their microtasks have run. Then 1 read: the field's value, `aria-invalid`, the browser's own validity, and the message that `aria-describedby` names | `value_changed` with the value read, when it differs from the typed text. `field_invalid` with the page's message. `target_disabled`, with no key sent |
| `upload` | 1 read: the node is an enabled file input | 1 read of the input's file names and sizes | `value_changed` with the files read |
| `drop_file` | The check of `click`, at the drop point, with a listener for the zone's `drop` | 1 read: a trusted `drop` event holding the file reached the zone | `drop_not_received` |
| `settle`'s act | 1 reread of every field the run filled, in 1 round trip, then step 2's mark | The verify read, by row 6 of the waits | `value_changed`, naming the field, with nothing sent. The outcome is then `not_sent` |

In a cross-site iframe, the check runs in that frame's isolated world at the frame's own coordinates, and the top page's check at the page point must return the iframe element that holds the target. A page script's write to a field's value fires no `input` event, so no event tells the app about a later write. So `settle` rereads every field the run filled right before the act, after the run's last verb and its mouse path.

The runs on this Mac, 5 rounds of each case, show what each verb returns ([the third review's runs][rev3], items 1 and 2):

- **A button under a translucent overlay**, the verifier's case. `click` returned `click_blocked`, naming `div#veil`, and sent no press. The page's click handler ran 0 times.
- **A field that a page script clears 50 ms after each input event**, the verifier's case. Typed as keys at fixed test gaps, `type_text` returned `value_changed` with "". Typed as 1 `Input.insertText`, `type_text` read "ada" and returned it, because the script's timer fired after the frame. After a mouse path, `settle`'s reread before the act returned `value_changed` with "".
- **A masked phone input that reformats on each input event.** `type_text` of "5555550123" returned `value_changed` with "(555) 555-0123". The verb does not judge a mask, and step 11's plan decides when a changed value is the page's format of the typed one.
- **An email field that validates on blur.** "ada" returned `field_invalid` with "Enter a valid email address", and "ada@example.com" returned its value.
- **A submit button that stays disabled until the name field holds text.** `click` before typing returned `target_disabled` and sent no press. After `type_text`, `click` returned a trusted click, and the page's handler ran once.
- **A button that a page timer enables after load.** `click` returned `target_disabled`. `wait_for` on the button's `disabled` state resolved 0.1 to 0.3 ms after the page enabled it, and then `click` returned a trusted click.

## `settle` and step 2

An `unconfirmed` outcome lives in 1 place: step 2's `operations` row, as its unsettled step ([R2.41][r2-41]). Step 9 keeps no table of its own, and a receipt mail reaches the row only through step 2. The browser step uses 3 of step 2's calls, as [step 2's plan][sp2-plan] writes them. Step 2's column for the unsettled step and its settle table land with step 11, the first step with an irreversible act, so step 9's tests pass `settle` a mark that records its call, and step 11 wires the 3 calls:

1. **Mark.** `Host::settle` rereads the filled fields, then awaits the caller's mark before it sends the act. The mark commits the act's name as the row's unsettled step through the run's `OpCtx` ([spec 02 section 5.3][sp2-runner]). If that commit refuses with `act_unsettled`, `settle` sends nothing and returns that code.
2. **Read.** A kind with an irreversible act registers its settle read in `KindSpec` as `settle`. After the app's start, the network's return, a matching mail or "Read the page again", the runner queues the row and calls that read, never the act ([step 2's settle table][sp2-settle]). The read calls `Host::verify`, which runs the verify read alone, on the verify page.
3. **Settle.** The run returns the outcome of `Host::settle` or `Host::verify`, and the runner commits it by step 2's settle table. `sent` ends the row `succeeded`, and `not_sent` ends it `failed`, each with its proof and the step cleared. `unconfirmed` keeps the step. `operations.check` and `operations.confirm` are the candidate's 2 buttons on such a row.

Step 2's plan landed after this section was written. P9.6 rechecks 2 lines of this section against its text. Item 1 names no call, because step 2's plan named none for the mark when this section was written. And `settle`'s deadline is `Deadline::SETTLE_READ`, whose reason in step 2's plan was reads "about 5, 15 and 30 s apart", which this plan replaced with reads on events.

## Take control in the middle of an action

[R9.5][r9-5] lets the candidate take control at any moment, including halfway through a typed message. These rules come from [the fixes][fixes], item 12, and the rule that nothing irreversible comes from a guess.

1. **The pause.** `browser.take_control` sets the page's pause flag and returns once the input event in flight, if any, has ended. Every input helper checks the flag before each event it sends. In the run, typing stopped 72.7 ms after the flag was set, with 20 `keydown`, 20 `keyup` and 20 characters in the field. A helper that stops between a key's `keyDown` and its `keyUp` sends the `keyUp` first, so no key stays down.
2. **The half-done action.** It returns `taken_over` to its run, with what it did: the count of keys typed, or the mouse path's last point. The host never replays it or finishes it. The run's queued actions fail with `taken_over` too, because each was planned for a page the candidate is now changing.
3. **While the candidate drives.** Only `browser.input` reaches the page, and only after `browser.take_control` returned. Before that, `browser.input` returns `not_in_control`. A page no run owns, such as the route dialog's map, takes `browser.input` with no take control, because no app input competes with the candidate's there. Every input helper the app calls on that page returns `taken_over` before it sends anything, and reads run as usual. The host logs each forwarded event with the node under it. The candidate holds the 1 typing slot of [R9.2][r9-2], so other tabs' runs may read but type nothing until hand back.
4. **Hand back.** `browser.hand_back` clears the flag and resolves `Host::handed_back` for the page's run, an event and not a timer. The run rereads the page before its next input. A field the candidate changed keeps the candidate's value. In the run, the 20 typed characters and the candidate's "X" were both still there after hand back. If the candidate pressed a submit or left the page, the run's next point of no return runs its verify read first, as for an `unconfirmed` outcome ([R9.8][r9-8]), so the app never submits twice. `settle` waits for hand back before its verify read.
5. **Leaving the live view hands back**, because no input reaches the page once the view is gone.

## Cross-site iframes

A form inside an iframe from another site lives in its own renderer, and the top page's session can't see it. On a `127.0.0.1` page with a `localhost` iframe that held a `[::1]` iframe, the top page's accessibility tree, `DOM.getDocument` with `pierce` and `Page.getFrameTree` held nothing of either frame ([the fixes][fixes], items 6 and 7). Steps 1 to 4 and the file input worked in 20 runs of 20 on that page, unless a step says otherwise ([the fixes][fixes], items 6 to 9, 17 and 18).

1. **Attach.** Before a tab's first load, the host sends `Target.setAutoAttach` with `autoAttach`, `waitForDebuggerOnStart` and `flatten` on the page's session. On each `Target.attachedToTarget` of type `iframe`, it sends on the child's session `Target.setAutoAttach` with the same 3 settings, `Page.enable`, `Page.setLifecycleEventsEnabled`, and then `Runtime.runIfWaitingForDebugger`. Without that last call, the child never loaded, and the top page's own load event never came. The `localhost` frame attached in 27 to 77 ms and the nested one in 38 to 157 ms.
2. **Read.** `ax_tree` reads each frame's accessibility tree on its own session and returns 1 tree, each child under its iframe node. Each node keeps its frame, so `query`, `text_of`, `upload` and `drop_file` run on the session that holds the node. The child sessions held every label: "Mid email", "Mid resume", "Submit application", "Leaf code", "Verify".
3. **Mouse.** A mouse path goes to the top session in page coordinates, so it can cross a frame's border as a hand does. A node's page point is its box in its frame plus the content-box origin of each iframe above it. The host reads each origin with `DOM.getFrameOwner` and `DOM.getBoxModel` on the parent's session right before the path starts, because 1 line of log text moved an iframe 35 px between 2 reads. Every press follows a `mouseMoved` at the press point. Without that move, a press into the nested frame landed in 4 of 10 runs, and with it in 10 of 10.
4. **Keys.** The host focuses the field with `DOM.focus` on its frame's session, then sends the keys on the top session. The fields read "ada@example.comx" and "1234".
5. **Files.** `DOM.setFileInputFiles` on the frame's session sets a file input, read back as "still.html 162". A drop zone gets `Input.dispatchDragEvent` with `dragEnter`, `dragOver` and `drop` and the file's path. On a top-level page, this gave a trusted drop event holding the file ([the fixes][fixes], item 10). Inside a cross-site iframe, the verifier's run gave the frame a trusted drop event holding "still.html 162" in 6 of 6 runs: 3 on the child's session at the frame's own coordinates, and 3 on the top session at the summed page coordinates ([the second review's runs][rev2], item 2). `drop_file` sends the drag on the node's frame session, as `upload` does, and P9.2's iframe test checks it.
6. **Same site.** 2 ports on 1 host are 1 site to Chrome. In 1 run, such an iframe stayed in the page's renderer, no target attached, and the top session read it with `pierce`.

When a frame goes away, its session ends, and its pending calls fail with `target_detached` (ruling 23).

## The Windows transport

Windows is not measured. No Windows runner could start [the probe][winprobe] while P9.1 was built ([the fixes][fixes], item 16). The plan was that P9.1's first commit runs the probe as a CI job on `windows-latest`. The probe tries 2 ways, in this order:

1. **`--remote-debugging-io-pipes`.** Chrome gets `--remote-debugging-pipe` and `--remote-debugging-io-pipes=<read>,<write>`, the decimal values of 2 inheritable anonymous pipe handles. The probe also tries the values in hex, and the switch without `--remote-debugging-pipe`. The handles come from the safe `unnamed_pipe::CreationOptions` of the `interprocess` crate, a dependency on Windows only. Its reason: it holds the `unsafe` call to `CreatePipe` with inheritable security attributes, which our crates may not hold. The app keeps its own ends as handles no child inherits, cloned with the standard library's `try_clone_to_owned`.
2. **File descriptors 3 and 4 through `cmd.exe`.** The launch runs `cmd /c` with Chrome's line and `3<&0 4>&1 <NUL >NUL`, as the `/bin/sh` line does on macOS and Linux. This works only if `cmd.exe` hands both handles to Chrome in the C runtime's handle block, and Chrome on Windows reads its pipe there. The probe's Node check tests the second part, because Node's `child_process.spawn` fills that block itself.

Our crates hold no `unsafe` code, by [the rules table][rules]. The app filling the C runtime's handle block itself, through `CreateProcessW` and its `lpReserved2`, would need `unsafe` code. No crate this plan can name wraps that call, so that way is dropped.

**The pass condition**, for each way: `Browser.getVersion` answers within 20 s, `Runtime.evaluate` of `6*7` on a page session answers 42, pipe EOF arrives within 10 s after the app kills Chrome, and Chrome's process is gone within 10 s after the app exits. P9.1b links the job's log, which prints 1 line per way.

**The 3 cases.** Exactly 1 of these holds when P9.1b's probe job ends:

1. **The probe ran, and a way passed.** P9.1b builds the first way that passed, and the step goes on, on all 3 OSes.
2. **The probe ran, and no way passed.** P9.1b stops and reports to the coordinator with the probe's log, and no later step 9 pull request merges. A port stays out under [R9.13][r9-13].
3. **The probe could not start, because no Windows runner exists.** P9.1 and the later step 9 pull requests may merge on macOS and Linux, and each writes every Windows check down as unproven in its `## Verification`. P9.1 builds no Windows transport. Step 9's exit stays closed until the probe passes ([spec 09 section 8][sp9-exit]). If the probe then runs and no way passes, case 2 holds from that day.

Case 3 held while P9.1 was built, because its runners ran macOS and Linux only. So P9.1 lands with the macOS and Linux transport. On 2026-12-24 the build moved to a repo whose CI runs GitHub's hosted runners on all 3 OSes. A Windows runner exists from that day, so P9.1b starts when P9.1 merges, and its first job is the probe. Every pull request above the transport uses the client's 2 byte streams, the same on each OS, so none depends on which Windows way passes.

**Chrome on the runners.** P9.1 was built on self-hosted runners: this Mac, and arm64 Ubuntu containers in Docker on it. In 2 runs in such a container, Google's arm64 package, Chrome 159.0.8154.112, answered `Browser.getVersion` over the pipe with its sandbox on only when the container ran with `--security-opt seccomp=unconfined`: in 80.0 ms, then in 137.5 ms. Under Docker's default seccomp profile, Chrome exited at once with "Failed to move to new namespace" in both runs ([the second review's runs][rev2], item 9, and [the third review's runs][rev3], item 4). A hosted runner is a virtual machine, not a container, and its image carries Google Chrome. Chrome starts there with its sandbox on and with no change to the job. In P9.1's first run on the hosted runners, the 17 tests of `tests/real_chrome.rs` passed on `ubuntu-22.04`, image 20261213.390.1, in 6.39 s ([the Linux job][p91-linux]), and on `macos-15`, image 20261215.0602.1, in 22.53 s ([the macOS job][p91-mac]). No test passes `--no-sandbox`, and the job sets nothing for Chrome. The proof of the sandbox is indirect: Chrome on Linux exits at start when it finds no sandbox it can use, as the 2 container runs above showed. The logs print no Chrome version and no sandbox state. The app itself never starts Chrome with `--no-sandbox`, and J9.34 checks the command line of every Chrome the app starts.

## Identities and Chrome processes

A profile folder runs 1 Chrome at a time, and a launch's identity holds until that Chrome closes. A second Chrome on the same folder exited with code 21 in 69 ms. A Chrome on a second folder ran beside the first but saw none of its cookies, which would break [R9.1][r9-1] ([the fixes][fixes], item 11). So:

1. The main profile, `<data>/chrome`, runs 1 Chrome in 1 identity. It starts as `headless`. PDF export's profile, `<data>/chrome-pdf`, is always `headless`.
2. `Host::set_identity(profile, identity)` admits no new operation on that profile, lets the operations in flight finish, each by its own deadline at most, then closes Chrome with `Browser.close` and relaunches it with the new flags. Operations that arrive during the switch start on the new Chrome. In the run, the close took 66.5 ms, the relaunch answered in 224.9 ms, and the cookie set before the switch held. The new identity read `navigator.webdriver` false, "Chrome", and a 1728 by 1117 screen at ratio 2.
3. The identity is stored with the profile and holds across launches until `browser.clear_profile`. A cleared profile starts as `headless` again.
4. Step 5 may call `set_identity(Main, Chrome)` when its own rule for a blocked board says so. Step 11 owns the rule for an Applier run (ruling 3). Steps 4 and 7 never call it. Steps 12 and 13 call it only by a rule their own plans write.

Which site blocks which identity is evidence, not plan: [design section 11.2][d112] and the [lab evidence][l1] hold it.

## Typing plans and mouse paths

Step 9's `click` takes a mouse path and `type_text` takes a typing plan, and step 9's tests build both from fixed numbers. [Spec 12][sp12-human] puts their generator in the LinkedIn crate, translated from OpenOutreach's GPL-3.0 files, but step 11 types and moves the mouse before step 12 starts. So:

1. Step 11's first pull request writes a new crate, `crates/human`, under the workspace's AGPL-3.0-only license. It makes typing plans and mouse paths, and the Applier, Casey's browser tools and the LinkedIn crate all call it.
2. Its writer works only from these descriptions: the lab's measurements of the maintainer's own hand ([L12][l12]), the typing time in [design section 19.7.3][d1973], [Fitts's law][fitts] for how long a move takes, cubic [Bézier curves][bezier] for a path's shape, and [log-normal][lognormal] draws for the gaps.
3. The writer never opens OpenOutreach's source, the old app's `upstream/` folder or its `typing_dynamics.py`, `mouse_dynamics.py` and `scroll_dynamics.py`, or the lab's `runner/human.mjs`, which followed the old app's generator. The pull request says so in its Scope.
4. Step 12's plan then points [R12.12][r12-12], the `human` row of spec 12's modules and T12.4 at `crates/human`, in place of a translation.

## Pull requests, in landing order

Each pull request is 1 Linear issue and 1 worker in its own worktree, and each waits only for the ones in "After". 2 pull requests run side by side only when they share no file but `Cargo.lock`, and the second to merge regenerates it. Each requirement has 1 owning pull request, the one whose test proves it in full, and earlier pull requests may build parts of it. "Host level" means a test in `crates/cdp/tests` or `crates/browser/tests` against real Chrome on fixture pages. [Spec 09 section 6][sp9-tests] is the list of those tests, and [the next table][doors] is the only list of J rows.

| ID | The change, with its tests | Files | Tasks | Requirements it owns | After |
|---|---|---|---|---|---|
| P9.0 | Docs. [Design section 19.7][d197] follows [ADR 0006][adr6] and rulings 3, 22, 23 and 24: the pipe on 3 OSes with no port, the measured flags in place of "no automation flags", flat sessions for iframes, and the codes. [Design section 19.1][d191] rule 7 and [section 19.7.3][d1973] rules 2 and 3 follow [a stuck page, step by step][hang]. Design section 19.1 rule 10 records ruling 5's named exception to "No polling" and the 2 kinds of [timers][p-timers]. [Section 19.7.4][d1974] follows `settle`'s wait on events, in place of reads 5, 15 and 30 s apart, and says that an `unconfirmed` outcome lives only on step 2's `operations` row. [Design section 11.3][d113] follows ruling 17. In [the test plan][j9], each J9 row names its first run as the next table gives it, J9.13 counts the 2 profiles of v0.1.0, J9.18 checks both identities, and section 6.3 says how the rig reaches Chrome | `docs/design/product-and-build.md`, `docs/test.md` | none | none | none |
| P9.1 | `crates/cdp`, part 1. The transport on macOS and Linux, because case 3 of [the Windows transport][win] held while it was built. The client: ids, events, no timer of its own, so that the caller bounds each call, EOF failing every pending call, the session-end failures of ruling 23, target discovery on from the launch, and the denylist checked before a write. The commands the launch and its tests need: `Browser.*`, `Target.*`, `Page.createIsolatedWorld` and `Runtime.evaluate`. Unit tests on recorded traffic. Real-Chrome tests on macOS and Linux for the launch, a kill, the EOF, F12 and the denylist | In `crates/cdp`: `Cargo.toml`, `src/lib.rs`, `src/transport.rs` with its macOS and Linux module, `src/client.rs`, `src/commands/browser.rs`, `src/commands/target.rs`, `src/commands/runtime.rs`, `tests/client.rs` and `tests/real_chrome.rs`. No `unsafe` code, so the root `Cargo.toml` and `AGENTS.md` stay as they are | T9.2 | none | Step 3 |
| P9.1b | The Windows side of P9.1, which case 3 of [the Windows transport][win] left open. The probe job on `windows-latest` first, then the transport it picks, and every step 9 test that exists when it lands, on Windows. Its `## Verification` links each Windows check that a merged step 9 pull request wrote down as unproven, now run | In `crates/cdp`: `Cargo.toml`, with `interprocess` on Windows only, the Windows module of `src/transport.rs`, the probe's 2 ways in `tests/windows_probe.rs` and its Node check in `tests/windows_probe.js`, which run on Windows only. The probe job in `.github/workflows/ci.yml` | T9.2 | none | P9.1 |
| P9.2 | `crates/cdp`, part 2. The rest of [spec 09 section 5.1][sp9-cdp]'s commands. `pace`, `b2_allows.py` with its unit tests, and the 9 ban B2 case files, by [timers][p-timers]. The helpers: the frames of [cross-site iframes][frames], `click` along a path with a move before each press, `type_text`, `upload`, `drop_file`, each checking the pause flag before each event and ending by the read of [what each acting verb reads][verbs], focus emulation, `print_pdf`, the screencast, and a load's failure mapped to `dns`, `tls` or `http_status(n)`. The 60 s focus emulation test, the cross-site iframe test, the drop test, and the acting verbs test on that section's 6 fixture pages | In `crates/cdp`: `src/commands/page.rs`, `src/commands/dom.rs`, `src/commands/input.rs`, `src/commands/accessibility.rs`, `src/commands/emulation.rs`, `src/commands/network.rs`, `src/frames.rs`, `src/input.rs`, `src/pdf.rs`, `src/screencast.rs`, `src/pace.rs`, `src/lib.rs`, `tests/pages.rs`, `tests/verbs.rs`. New pages in `fixtures/browser/`. The root `clippy.toml`, `.github/scripts/b2_allows.py`, `.github/scripts/test_b2_allows.py`, `.github/scripts/lint_cases.py`, the 9 case files and `lib.rs` in `lint/cases/rust/src/`, and ban B2's row in `coding-agent/AGENTS.md`. The change under `.github/scripts/` needs the verifier's countersign | T9.2 | R9.15 | P9.1 |
| P9.3 | `crates/browser`, the launch. The discovery table, the version probe, the minimum from a Chrome for Testing run, the 2 identities, `--screen-info` from the display the app passes in, the 2 profile folders, the exit codes of ruling 5, and the relaunch after an update, tested by switching the seam between 2 Chrome for Testing builds. The [R9.3][r9-3], [R9.13][r9-13] and [R9.14][r9-14] tests and the exit code test | In `crates/browser`: `Cargo.toml`, `src/lib.rs`, `src/discovery.rs`, `src/launch.rs`, `src/identity.rs`, `tests/launch.rs`. New pages in `fixtures/browser/` | T9.4 | R9.14 | P9.1 |
| P9.4 | The host, part 1. `Host::open` with `Jar::Profile`, `Host::run`, a lane per page, the dialog rule and the 4 steps of [a stuck page][hang], the crash events, `window_closed`, and the coded errors. F1, F2, F5, F6 and the dialog test | In `crates/browser`: `src/host.rs`, `src/lane.rs`, `src/hang.rs`, `src/error.rs`, `src/lib.rs`, `tests/failures.rs`. New pages in `fixtures/browser/` | T9.3 | none | P9.2, P9.3 |
| P9.5 | The host, part 2. `Jar::Clean`, the reaper, admission for step 2's runner, `print_pdf` on `chrome-pdf` with its 30 s deadline, `set_identity` with the drain of [identities][ident], and step 2's export skipping both profile folders. The browser's state, with the 5 s check of ruling 5, and J9.35's run of the window's focus event, which decides whether that check stays. In `crates/core`, `Ctx` holds the host, with `browser.status`, `browser.pages`, `browser.profile`, `browser.clear_profile`, `browser.close_page` and their events. F8, F9, the identity switch test, and the test of Chrome removed while the app runs | In `crates/browser`: `src/jar.rs`, `src/reaper.rs`, `src/admission.rs`, `src/pdf.rs`, `src/status.rs`, `src/host.rs`, `src/lib.rs`, `tests/profiles.rs`, `tests/status.rs`. In `crates/core`: `src/browser.rs`, `src/lib.rs`. The focus event in `crates/app/src/lib.rs`, and J9.35's window test in `crates/app/tests/`. Step 2's runner admission and export code | T9.3 | R9.1, R9.2, R9.3, R9.6, R9.10 | P9.4 |
| P9.7 | The view's back end. The screencast of every frame while shown, a streaming row in `budget.json` for the whole Chrome tree's CPU and memory, the frames channel command in `crates/app`, [take control][tc], `browser.input` scaled to the page, `Host::handed_back`, and the actions `browser.show`, `browser.hide`, `browser.take_control`, `browser.hand_back`, `browser.input` and the event `browser.needs_user`. The view tests and the take control test. J9.2 here records the Chrome tree only, and the window's 2 measurements wait for step 5's route dialog ([what no test covers][nocover]) | In `crates/browser`: `src/view.rs`, `src/control.rs`, `src/lane.rs`, `src/lib.rs`, `tests/view.rs`. `crates/core/src/browser.rs`. `crates/app/src/lib.rs` | T9.6 | R9.4, R9.5, R9.11 | P9.5 |
| P9.6 | `settle` with the fixture inbox: the reread of the filled fields, the caller's mark through step 2, the act, and the verify read on page events by [timers][p-timers], after hand back. `Host::verify`, the verify read alone, which step 2's runner calls ([`settle` and step 2][p-settle]). P9's model check. F3, F4, and a test that a refused mark sends nothing | In `crates/browser`: `src/settle.rs`, `src/lib.rs`, `tests/settle.rs`. The fixture inbox in `fixtures/browser/`. P9's model in `verify/` | T9.5 | R9.7, R9.8 | P9.7 |
| P9.8 | The UI. `LivePage` with vitest on recorded frames, calling `browser.hide` when the window's document turns hidden. Settings' Browser group with the Google Chrome row and the profile row, the missing and too-old states with the banner, and every step 9 string in 13 languages. Screenshots light, dark and Arabic, axe | `LivePage` and the Browser group in `ui/src/`, and the 13 locale files | T9.6, T9.8 | none | P9.7 |
| P9.9 | The rest of the suite. F7 on each leg, F10's capture, F11, the idle budget, J9.33 on this Mac by ruling 15's command, J9.34 on 3 OSes through the window, with its check that no Chrome the app starts holds `--no-sandbox`, and the host half of J9.19 under load on the hosted macos-15 runner | `crates/browser/tests/suite.rs`, `crates/browser/tests/mac_only.rs`, the J9.34 window test in `crates/app/tests/`, the suite's jobs in `.github/workflows/` | T9.7 | R9.9, R9.12, R9.13 | P9.6, P9.8 |
| P9.10 | J9.30, the weekly reCAPTCHA v3 score of the app's own profile on this Mac, by ruling 15's command (ruling 29) | `crates/browser/tests/mac_only.rs` | T9.9 | none | P9.9 |

P9.0 and P9.1 start at once. P9.2 and P9.3 run side by side, and so do P9.6 and P9.8. P9.6 waits for P9.7 because `settle` waits for hand back, and P9.8 waits for P9.7 because `LivePage` calls its actions. P9.1b starts when P9.1 merges. It lands beside any other pull request, because it changes only the Windows side of `crates/cdp`. Spec 09's exit check covers P9.0 to P9.10 and P9.1b.

## Where each J9 row first runs

Most J rows first run at host level in a pull request above, then through the window once a screen opens a page. This table names both, and it is the only list of J rows in this plan.

| J row | Host level | Through the window |
|---|---|---|
| J9.1 | P9.9 | P9.8, Settings' Browser group. Onboarding in step 4, PDF export in step 7, the Applier in step 11 and LinkedIn in step 12 each add their own state |
| J9.2 | P9.7, the Chrome tree's CPU and memory | Step 5, the route dialog, adds the app's and WebKit's CPU and memory and a window covered by another app. Then step 11, the live view |
| J9.3 | P9.7 | Step 11, the live view |
| J9.4 | P9.5 | Step 11 |
| J9.5 | P9.5 | Step 5, after the route dialog leaves the main Chrome running |
| J9.6, J9.7, J9.10 | P9.4 | Step 11 |
| J9.8, J9.9 | P9.6 | Step 12 |
| J9.11 | P9.4 | Step 5, a board read |
| J9.12 | P9.5 | Step 12 |
| J9.13 | P9.5 | Host level only. The app has 2 profiles in v0.1.0, so the window never holds 4 |
| J9.14 | P9.9 | Step 11 |
| J9.15 | P9.9 | Step 12 |
| J9.16 | P9.5 | Step 11 |
| J9.17 | none | Step 11, nightly on this Mac |
| J9.18 | P9.3 | Step 5, the route dialog on a fixture page |
| J9.19 | P9.9 | Step 11 |
| J9.20 | P9.9 | Step 5 |
| J9.21 | P9.3 for the refusal, P9.5 for the sign-ins that hold | Step 5, Sign in on a board through the modal browser view |
| J9.22 | P9.5 | Step 5, after a sign-in on a board |
| J9.30 | none | P9.10 |
| J9.31 | P9.3 | P9.8 |
| J9.32 | P9.7 | Step 5 |
| J9.33 | P9.9 | Step 11 |
| J9.34 | P9.9 | P9.9 |
| J9.35 | none | P9.5, on a signed-in screen on macOS and Windows, and on Linux under the rig's X display with its window manager |
| J9.36 | P9.2 | Step 11, through the Applier on real forms |

## The calls later steps may make

These are the only browser calls a later step uses. Each is a dispatcher action or a Rust call on the host, with its input, its output and the pull request that builds it.

| Call | Input | Output | From |
|---|---|---|---|
| Action `browser.status` and event `browser.status_changed` | `{}` | `state` (`ready`, `browser_missing` or `browser_too_old`), `path`, `version`, `minimum`, `last_seen` with its time | P9.5 |
| `Host::open` | An origin, and `Jar::Profile` or `Jar::Clean` | A `PageHandle`, or `browser_missing`, `browser_too_old`, `profile_in_use`, `launch_failed(n)` | P9.4, P9.5 |
| `Host::run` with the session's `navigate`, `wait_for`, `query` with `pierce`, `text_of`, `ax_tree`, `screenshot`, `click`, `type_text`, `upload` and `drop_file` | A page, a deadline, and the action. A path for `click`, a typing plan for `type_text`, and the answer to any dialog the action expects | The action's value with the effect it read, or 1 coded error of [spec 09 section 5.2][sp9-host] | P9.2, P9.4 |
| Admission | The operation's origin | The runner admits it under [R9.2][r9-2] | P9.5 |
| `Host::set_identity` | A profile and an identity | Done once Chrome relaunched in that identity | P9.5 |
| Actions `browser.show`, `browser.hide`, `browser.input`, `browser.close_page`, and `LivePage` | A page id, the view's size, 1 input event | Frames on the window's channel | P9.7, P9.8 |
| `Host::handed_back` | A page | Resolves when the candidate hands the page back | P9.7 |
| `Host::settle` | A page, the fields the run filled with their values, the caller's mark through step 2, the act with its point of no return, and the verify read | `sent`, `not_sent` or `unconfirmed`, or the mark's own refusal | P9.6 |
| `Host::verify` | A page, or the verify page after a relaunch, and the verify read | `sent`, `not_sent` or `unconfirmed` | P9.6 |
| `Host::print_pdf` | The HTML, and A4 with margins and backgrounds | The PDF bytes, or `deadline` at 30 s, `browser_missing`, `browser_too_old` | P9.2, P9.5 |

## What the plan hands to later steps

Each row is also a comment on that step's Linear issue. Every step that waits on a page or paces input follows [timers][p-timers].

| Step | What it gets | From | What its plan must do | Calls it may make |
|---|---|---|---|---|
| 4, SRI-45 | Onboarding's Chrome step | [R4.29][r4-29], [R9.9][r9-9], J9.1 | Draw found, missing and too old from `browser.status`, with Check again, and add J9.1's onboarding state through the window | `browser.status`, `browser.status_changed` |
| 5, SRI-46 | The route dialog with `LivePage`, board reads, and the switch to `chrome` after a block | [R9.11][r9-11], [R9.3][r9-3], J9.2, J9.5, J9.11, J9.18, J9.20, J9.21, J9.22, J9.32 | Run those J rows through the window, J9.2 first, with the window's 2 measurements of [what no test covers][nocover]. Write the rule for when a blocked board calls `set_identity(Main, Chrome)` | `browser.status`, `Host::open`, `Host::run` with the read actions, `click` and `type_text`, admission, `Host::set_identity`, `browser.show`, `browser.hide`, `browser.input`, `browser.close_page`, `LivePage` |
| 6, SRI-47 | Nothing | none | If the Q-COMPANY-FACTS run leads to a browser read for [R6.23][r6-23] or R6.24, read through `Jar::Clean` or the profile as step 5 does | Step 5's read calls, only after that run |
| 7, SRI-48 | `print_pdf`, and PDF export's missing-Chrome state | Ruling 16, [spec 07 section 5.3][sp7-slice], J9.1 | Rewrite spec 07 section 5.3 and T7.5 to call `print_pdf`, and add J9.1's export state | `Host::print_pdf`, `browser.status`, `browser.status_changed` |
| 8, SRI-49 | The exit check's next task | Ruling 16 | Name the next task of the build order in step 8's exit check, in place of T9.1 | None |
| 10, SRI-50 | Step 2's matching-mail event for an `operations` row with an unsettled step | [R9.8][r9-8], [R10.11][r10-11], [R2.41][r2-41] | Raise that event when a receipt matches such a row, so step 2's runner queues the row's settle read again. Step 9 keeps no table for it ([`settle` and step 2][p-settle]) | None of step 9's. Step 2's event |
| 11, SRI-51 | The live view screen, `crates/human`, the identity rule, deadlines, dialogs, `settle`, take control, the Browser group's 2 rows, and the Applier gate's scope | Rulings 3, 20, 26, 28 and 29, [R9.5][r9-5], [R9.7][r9-7], J9.2 to J9.4, J9.6, J9.7, J9.10, J9.14, J9.16, J9.17, J9.19, J9.33 | Build the live view and run those J rows through it. Write `crates/human` first by [typing plans and mouse paths][human]. Size each deadline from its typing plan. Name each dialog an action expects. Settle every submit, with the 3 step 2 calls of [`settle` and step 2][p-settle]: mark before the act, register the settle read that calls `Host::verify`, and let the runner commit the outcome. Decide when a `value_changed` read is the page's format of the typed value, such as a phone mask. Handle `taken_over` by waiting on `Host::handed_back` and rereading. Decide whether a job gets a new run after a Chrome kill ended its run with `browser_crashed` | Every call above |
| 12, SRI-52 | `crates/human` in place of a translated `human` module, and the LinkedIn rows | Ruling 26, [R12.12][r12-12], [R9.2][r9-2], J9.8, J9.9, J9.12, J9.15 | Point R12.12, the `human` row and T12.4 at `crates/human`. Send every CDP message through the host and its denylist. Settle every send. Name the event that ends each reread of the Sent list in [design section 6.5][d65], or show by a run that none exists, by [timers][p-timers] | `Host::open`, `Host::run`, `Host::settle`, `Host::handed_back`, `Host::set_identity` by its own rule |
| 13, SRI-53 | Casey's browser tools on the shown page | [R13.8][r13-8], rulings 24 and 28 | Make observe include cross-site frames. Return `taken_over` while the candidate drives. Type and move through `crates/human` | `browser.pages`, `Host::run` with every session action, `Host::handed_back` |

## The boxes each pull request ticks

A pull request merges only with all of these ticked in its `## Verification`:

- [ ] Each new test was seen failing first, for the right reason, and the output is linked.
- [ ] Unit and crate tests pass on macOS, Windows and Linux, the real-Chrome tests included, and the report names the Chrome version. In case 3 of [the Windows transport][win], each Windows check is written down as unproven instead.
- [ ] Live: the J rows it names pass against the built app, with the window recording linked. A pull request whose rows run only at host level links the crate test report.
- [ ] Mac-only: a pull request that names J9.30 or J9.33 ships ruling 15's command. The coordinator ran it on this Mac before the verdict, and the pull request links its result file in the lab repo.
- [ ] Perf: `budget.json` is no more than 20% worse than `main`.
- [ ] A pull request that changes a screen links a screenshot of each changed state, light, dark and Arabic, and someone looked at each.
- [ ] 1 Grok review, with each finding answered.
- [ ] A fresh verifier's `PASS`, at the head commit.

## What breaks this plan

- **No Windows run exists yet.** P9.1 was built under case 3 of [the Windows transport][win], so its transport runs on macOS and Linux only. Each step 9 pull request that merges before P9.1b writes its Windows checks down as unproven, and step 9's exit stays closed until P9.1b's probe passes.
- **The probe runs, and no Windows way passes.** This is case 2. P9.1b, the pull request that runs the probe, stops and reports to the coordinator with the probe's log, no later step 9 pull request merges, and step 9 is not done.
- **A page script writes a field after `settle`'s reread and before the press.** A script's write fires no event, so that reread is the last read before the act ([what each acting verb reads][verbs]).
- **The focus event misses a round on an OS.** Then ruling 5's 5 s check stays, with J9.35's run as its reason.
- **A page whose network never goes quiet.** Its `networkIdle` never comes, so a read that waits for it fails at its deadline. A read that needs a mark waits for the mark's mutation instead ([timers][p-timers]).
- **Chrome stops answering.** Then step 4 kills it, and every other tab's run fails its current action with `browser_crashed`. In 25 hang runs, Chrome always answered.
- **Chrome puts 2 same-site tabs in 1 renderer.** Chrome shares a renderer past its own process limit. Then step 2 of a stuck page ends both tabs, and the neighbour's run gets `page_crashed`. In every hang run, the same-site tab had its own renderer.
- **An identity switch waits for the longest operation in flight on the profile**, up to that operation's deadline. Step 11's plan sizes that wait.
- **A hosted runner image moves to a new Ubuntu.** Hypothesis: from Ubuntu 23.10, AppArmor limits the user namespaces Chrome's sandbox needs, so the Linux leg would need an AppArmor profile for Chrome. `--no-sandbox` is no answer.
- **This Mac is the only runner for J9.30 and J9.33.** If this Mac is off, J9.30's weekly task skips that week, and a pull request that names J9.33 waits for its verdict.

## What it assumes

- Steps 1 to 3 landed: the dispatcher, the rig and its Chrome path seam, the typed UI client, the shell in 13 languages, the store, and the runner with admission.
- Step 2's unsettled step on the `operations` row, its settle table and `KindSpec`'s `settle` land with step 11, as [step 2's plan][sp2-plan] writes them. If they change, step 11's plan changes the 3 calls of [`settle` and step 2][p-settle], and `Host::settle` and `Host::verify` stay as they are.
- The hosted runner images keep Google Chrome installed. They carried Chrome 159 when this plan was written (ruling 14).
- Chrome for Testing keeps old builds downloadable, for the minimum and for J9.31.
- Chrome on Windows keeps reading its pipe from `--remote-debugging-io-pipes` or from file descriptors 3 and 4.
- The maintainer's "go" on this plan covers every pull request in it.

## What no test covers after step 9

- How real sites judge each identity. Only the Applier gate in step 11 and J9.30 meet real sites.
- The display asleep on Windows and Linux. J9.33 runs on this Mac only.
- Antivirus software on Windows that hooks a child process's handles.
- The live view's cost on a real 4-core 8 GB laptop. J9.19 runs on a hosted runner with 3 cores and 7 GB.
- **The window's CPU while a page moves.** The lab measured the app process and WebKit at 60 frames a second: 5.8% and about 30% of 1 core ([the fixes][fixes], item 15). No step 9 screen streams a page into the window, and the screen is locked today. Step 5's pull request that lands the route dialog measures it by J9.2. Its numbers become the window's part of the streaming row in `budget.json`, and the perf box then holds every later pull request to them.
- **A window covered by another app's window.** The view test minimizes the window only. Step 5's route dialog pull request covers the window by J9.2 and counts the frames. If frames keep coming, the stream costs the Chrome tree a median 27.2% of 1 core, against 15.9% with no stream, while nobody watches ([the fixes][fixes], item 14). That pull request then stops the stream on a window event its run finds. If its run finds none, it writes the cost on the streaming row and in its `## Verification`.

[spec09]: ../specs/09-browser.md
[handover]: #what-the-plan-hands-to-later-steps
[doors]: #where-each-j9-row-first-runs
[hang]: #a-stuck-page-step-by-step
[tc]: #take-control-in-the-middle-of-an-action
[frames]: #cross-site-iframes
[win]: #the-windows-transport
[ident]: #identities-and-chrome-processes
[human]: #typing-plans-and-mouse-paths
[p-timers]: #timers-waits-and-pacing
[verbs]: #what-each-acting-verb-reads
[p-settle]: #settle-and-step-2
[nocover]: #what-no-test-covers-after-step-9
[sp9-tests]: ../specs/09-browser.md#6-tests
[sp9-cdp]: ../specs/09-browser.md#51-the-cdp-crate
[sp9-host]: ../specs/09-browser.md#52-the-host
[sp9-exit]: ../specs/09-browser.md#8-exit-check
[r9-1]: ../specs/09-browser.md#r9-1
[r9-2]: ../specs/09-browser.md#r9-2
[r9-3]: ../specs/09-browser.md#r9-3
[r9-5]: ../specs/09-browser.md#r9-5
[r9-7]: ../specs/09-browser.md#r9-7
[r9-8]: ../specs/09-browser.md#r9-8
[r9-9]: ../specs/09-browser.md#r9-9
[r9-10]: ../specs/09-browser.md#r9-10
[r9-11]: ../specs/09-browser.md#r9-11
[r9-12]: ../specs/09-browser.md#r9-12
[r9-13]: ../specs/09-browser.md#r9-13
[r9-14]: ../specs/09-browser.md#r9-14
[r4-29]: ../specs/04-onboarding.md#r4-29
[r6-23]: ../specs/06-scoring.md#r6-23
[r10-11]: ../specs/10-mail.md#r10-11
[r12-12]: ../specs/12-linkedin-plugin.md#r12-12
[r13-8]: ../specs/13-chat-agent.md#r13-8
[sp7-slice]: ../specs/07-tailoring.md#53-the-first-slice-of-cdp-and-browser
[sp12-human]: ../specs/12-linkedin-plugin.md#5-design
[j9]: ../docs/test.md#119-step-9-the-browser
[t51]: ../docs/test.md#51-when-the-gate-runs
[t63]: ../docs/test.md#63-chrome-under-adr-0001
[adr1]: ../adr/0001-desktop-stack.md#risks
[adr6]: ../adr/0006-cdp-client-and-chrome-transport.md
[rules]: ../agents/ci-and-merge.md#rules-and-what-enforces-them
[d197]: ../docs/design/product-and-build.md#1971-the-cdp-client
[d1973]: ../docs/design/product-and-build.md#1973-the-lane-and-a-deadline
[d1974]: ../docs/design/product-and-build.md#1974-settle-by-reading
[d65]: ../docs/design/linkedin.md#65-what-the-app-stores
[d191]: ../docs/design/product-and-build.md#191-rules-that-hold-under-any-architecture
[d112]: ../docs/design/product-and-build.md#112-the-browser-engines
[d113]: ../docs/design/product-and-build.md#113-chrome-its-version-and-its-updates
[order]: ../docs/design/README.md#20-the-build-order
[gate-dec]: ../docs/design/README.md#184-decisions-the-coordinator-took
[ui-live]: ../specs/ui.md#46-the-live-view-and-the-queue
[ui-settings]: ../specs/ui.md#411-settings
[scrolled-away]: ../../crates/cdp/tests/page/frames.rs
[proto]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-09-prototypes/README.md
[fixes]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-09-prototypes/README.md#the-fixes-after-review
[live-cast]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-30-live-view/README.md#how-chrome-sends-the-pictures-of-a-page
[rev2]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-09-second-review/README.md#abstract
[p91-linux]: https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/51447228161/job/158979347168
[p91-mac]: https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/51447228161/job/158979347476
[rev3]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-09-second-review/README.md#the-third-review
[sp2-plan]: 2026-12-23-step-02-store-and-runner.md
[r2-41]: ../specs/02-store-and-runner.md#r2-41
[sp2-runner]: ../specs/02-store-and-runner.md#53-the-runner
[sp2-settle]: 2026-12-23-step-02-store-and-runner.md#the-settle-table
[winprobe]: https://github.com/findsyoujobs/findsyoujobs-lab/tree/main/coding-agent/evidence/2026-12-23-step-09-prototypes/src/winprobe
[l12]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#l12
[l1]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#l1
[fitts]: https://en.wikipedia.org/wiki/Fitts%27s_law
[bezier]: https://en.wikipedia.org/wiki/B%C3%A9zier_curve
[lognormal]: https://en.wikipedia.org/wiki/Log-normal_distribution
