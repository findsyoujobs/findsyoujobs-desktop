# ADR 0006: The CDP client and Chrome's transport

Status: Decided by the agent that wrote the step 9 plan, 2026-12-23. The maintainer can overturn it.

## Decision

The app speaks CDP with a client of its own, in `crates/cdp`, and talks to every Chrome it launches over `--remote-debugging-pipe` on all 3 OSes. The client and the transport work like this:

- The client has hand-written types for about 45 methods and events, read with `serde_json`. A type accepts fields and enum values it doesn't know, so a new Chrome adds no parse failure.
- Each message is 1 JSON text ended by a NUL byte. 1 reader task matches each reply to its call by id and broadcasts events.
- The client holds no timer. The caller bounds each call with a deadline of its own. When the pipe closes, every pending call fails at once with `browser_crashed`. When Chrome reports that a target crashed, detached or was destroyed, every pending call on that target's session fails at once with `target_crashed`, `target_detached` or `target_destroyed`, because Chrome never answers a call on a tab that ended.
- The client refuses every method on its denylist, `Runtime.enable` first, before it writes anything to the pipe.
- On macOS and Linux, Chrome gets the pipe as file descriptors 3 and 4. The launch runs `/bin/sh -c 'exec "$0" "$@" 3<&0 4>&1 </dev/null >/dev/null'` with Chrome's path and flags, so the shell maps the child's stdin and stdout pipes to 3 and 4 and then becomes Chrome. This needs no `unsafe` code.
- On Windows, Chrome gets the first of 2 transports that passes the probe of pull request P9.1b on the hosted Windows runner ([the Windows transport][win]). The first is `--remote-debugging-io-pipes=<read>,<write>`, the values of 2 inheritable anonymous pipe handles, which the `interprocess` crate makes through its safe `unnamed_pipe::CreationOptions`, as a dependency on Windows only. The second is file descriptors 3 and 4 through a `cmd.exe` redirect, which works only if `cmd.exe` hands both to Chrome in the C runtime's handle block. Neither way needs `unsafe` code in our crates. A way where the app fills that block itself would need `unsafe` code, and no crate the plan can name wraps it, so that way is dropped.
- No build the candidate runs opens `--remote-debugging-port`. Only the test rig's Chrome path seam adds one, in test builds, for the rig's own CDP connection ([`test.md` section 6.1][t61]).

## Why

The step 9 prototypes measured both choices on an Apple M4 Pro with Chrome 159.0.8154.113 ([the evidence][ev]):

| Client | Clean release build | Stripped binary | Packages new to the app's lock file | Transport | Sends `Runtime.enable` |
|---|---|---|---|---|---|
| A hand-written client | 8.5 s | 1.84 MB, the whole prototype | 2 | The pipe | Never, and its denylist refused it |
| chromiumoxide 0.9.1 | 51.6 s | 6.38 MB | 24 | A port and a WebSocket | On every page, with no option to skip it |
| chromey 3.0.0 | 53.9 s | 7.30 MB | 80 | A port and a WebSocket | No |
| headless_chrome 1.0.22 | 63.1 s | 8.09 MB | 38 | A port and a WebSocket | Not checked. It failed on Chrome 159's accessibility tree |

- All 3 crates add `--enable-automation` by default, and all 3 open a port. Any program on the computer can connect to a debugging port and drive the profile with every sign-in in it. Chrome stopped honouring the switch on the default profile in version 136 for that reason ([design section 12][s12]).
- The hand client drove every call the step 9 spec lists, over the pipe, with the screen locked: isolated-world `Runtime.evaluate` in 1.0 ms, the accessibility tree in 3.1 ms, a 31,621-byte PDF in 31.5 ms, the screencast, the input calls, and the crash and close events.
- After a SIGKILL on Chrome's child handle, the pipe closed in 7 to 14 ms, a pending call failed with `browser_crashed` in 10 to 15 ms, and every Chrome process was gone in 26 to 52 ms. So pipe EOF is the crash signal, with no process search.
- A deadline of 3 s on a page stuck in `while(true){}` answered at 3,003 ms, and Chrome kept answering `Browser.getVersion` during the hang. With target discovery on, ending the script, crashing the tab's renderer or closing the tab ended a hung page in 25 of 25 runs on 5 kinds of hang, and 2 neighbour tabs never saw an error. So the Chrome kill is the last of 4 steps, taken only when Chrome itself stops answering ([a stuck page, step by step][hang]).
- With the session-end failures above, a call pending on a crashed tab ended 262 ms after `Page.crash`, and on a closed tab 1.1 ms after `Target.closeTarget`. Without them, each call waited for its deadline.
- Rust's standard library can't hand a child a file descriptor other than 0, 1 and 2 without `unsafe`, and the workspace forbids `unsafe` code. `/bin/sh` is on every macOS and Linux install. On Windows, Chrome's `--remote-debugging-io-pipes` switch takes handles in place of file descriptors, and `os_pipe` makes handles that a child can't inherit, so `interprocess` is the smallest safe option. Without it, the app would call `CreatePipe` with inheritable security attributes through `windows-sys`, which needs `unsafe`.

## What this closes

This ADR replaces the CDP client's last bullet in [design section 19.7][s197]: "falls back to `--remote-debugging-port=0` if the pipe fails on Windows". The app has no port fallback. If the pipe fails on Windows, the launch fails loud with its reason. It also settles task T9.2's choice of client in [spec 09][sp9].

## Risks

- The Windows transport is not measured yet, because no Windows runner existed while pull request P9.1 of the [step 9 plan][plan] was built. That is case 3 of [the Windows transport][win]. P9.1 lands on macOS and Linux, with every Windows check written down as unproven. Pull request P9.1b runs the probe on the hosted Windows runner. If a way passes, P9.1b builds it. If no way passes, P9.1b stops and reports to the coordinator, no later step 9 pull request merges, and no port is opened. Step 9's exit stays closed until the probe passes.
- A handle made inheritable on Windows reaches every child the app spawns while it is open. The launch holds 1 lock across the spawn and closes the child's ends right after.
- The hand-written types follow Chrome's protocol by hand. A method that changes shape fails its test on the hosted runners, which update Chrome with each image.

[t61]: ../docs/test.md#61-the-test-contract
[s12]: ../docs/design/browser-and-safety.md#12-the-14-browser-architectures
[s197]: ../docs/design/product-and-build.md#1971-the-cdp-client
[sp9]: ../specs/09-browser.md#7-tasks
[plan]: ../plans/2026-12-23-step-09-browser.md#pull-requests-in-landing-order
[win]: ../plans/2026-12-23-step-09-browser.md#the-windows-transport
[hang]: ../plans/2026-12-23-step-09-browser.md#a-stuck-page-step-by-step
[ev]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-09-prototypes/README.md
