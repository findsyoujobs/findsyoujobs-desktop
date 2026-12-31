# ADR 0004: The clock across a sleep

Status: Decided by the agent from measured runs and the OS documentation, 2026-12-23. The maintainer can reverse it until step 2's wake pull request, P2.9, merges. The section [a clock set by hand][hand] holds the build coordinator's rulings on the third review of step 2's plan. The coordinator is an agent, so those are not decisions of the maintainer.

## Decision

The app has 3 kinds of time ([design section 10.4][d10.4]). A due time is a wall time that the app recorded first, such as a schedule's `next_due_at`. A deadline counts only time awake, such as cancel's 2 s abort. Running time counts the time the app has run, and every delete by age reads it. `crates/core/src/clock.rs` holds all 3, and nothing else in the app waits on time ([spec 02 section 5.4][s5.4]).

No due time and no deadline depends on what a monotonic clock does in a sleep. Rust's own docs say of `Instant` that "it is also not specified whether system suspends count as elapsed time or not" ([Rust's `Instant`][rust-instant]). Running time adds up `Instant`, so a sleep changes only how long old data stays, never whether work runs or a deadline expires.

- **Due times.** Each due time is a wall time in the store. The runner and the scheduler compare each with `Clock::now()` every time they wake, for any reason, so a submit, a finish or a cancel runs any work whose due time passed. `Clock::until` arms tokio's timer and, on macOS, a GCD wall-clock timer, and each only tells it when to compare again. A timer that fires late or never delays the compare, and never skips or repeats work.
- **Deadlines.** When a deadline's timer fires, `Clock::within` checks for a sleep inside the wait. It finds one if more than the deadline plus 1 s of wall time passed since the wait began, or if the OS's last wake came after the wait began and not after `Clock::now()`. A last wake after now means someone set the clock back since. If it finds one, the wait starts again at its full length. So no deadline expires because of a sleep, and the awake time before a sleep counts again after it.
- **The wake signal.** For a computer that wakes with nothing else to do, each OS gives 1 source. Each source fires the clock's 1 wake signal, which wakes every `Clock::until`, the scheduler and the dispatch loop. On every OS the window gaining focus fires the same signal, and that is the second design when the OS's own signal doesn't come.

| OS | The wake signal | The OS's last wake | Pull request and runner that prove it | Pass condition | Second design |
|---|---|---|---|---|---|
| macOS | A GCD wall-clock timer through `dispatch2`'s safe `DispatchQueue::after` with `DispatchTime::WALLTIME_NOW`. `tao` already links `dispatch2` 0.3.1 | `kern.waketime`, read with `sysctl -n kern.waketime` when a deadline's timer fires | P2.9, on this Mac, with the wake probe and a test build | Work due during a sleep starts within 60 s of the wake, and a 10-minute deadline across the sleep doesn't expire | The window gaining focus |
| Linux | logind's `PrepareForSleep(false)`, read over the `dbus` crate on a thread of its own. `tao` already links `dbus` 0.9.12 | The wall time at which that thread last saw `PrepareForSleep(false)` | P2.9, on Linux CI, with a private system bus | A `Clock::until` whose due time passed returns within 1 s of the signal, and a `Clock::within` that began before the signal starts again | The window gaining focus |
| Windows | `Win32_PowerManagementEvent` 7 or 18, read through `wmi` 0.18.4 with its default features off, which adds 11 crates | A record from the source `Microsoft-Windows-Kernel-Power` in the System log newer than the wait's start, read with `wevtutil` when a deadline's timer fires | P2.9, on the laptop `DESKTOP-NEIO1Q7`, once in each sleep state that `powercfg /a` lists there | Work due during a sleep starts within 60 s of the wake, and a 10-minute deadline across the sleep doesn't expire | The window gaining focus |

The 60 s is the most that GCD's leeway allows a wall-clock timer, and the same bound holds on every OS. A Kernel-Power record that marks no sleep, such as a change of power source, restarts a deadline that needed no restart, and a deadline that runs longer harms no run. The reads of `sysctl` and `wevtutil` start 1 process each, only when a deadline's timer fires, under `spawn_blocking`.

## Why

The runs used this Mac, an Apple M4 Pro with macOS 26.6.2 and Rust 1.100.1 ([prototype evidence][ev]).

- **`Instant` stops while this Mac sleeps.** Since the boot of 2026-12-14, the wall clock advanced 825,911 s and `Instant` advanced 598,174 s, so `Instant` stood still for 227,737 s. `pmset -g log` holds 504 sleeps in that time ([clock run][ev-clocks]). So a tokio timer for a due time fires late by every second the Mac slept, and a wall-clock compare on each wake is what runs the work on time.
- **`Instant` counts sleep on Windows.** Rust's `Instant` reads `clock_gettime(CLOCK_UPTIME_RAW)` on macOS, `clock_gettime(CLOCK_MONOTONIC)` on Linux and `QueryPerformanceCounter` on Windows ([Rust's `Instant`][rust-instant]). Microsoft says `QueryPerformanceCounter` counts ticks "including the time when the machine was in a sleep state such as standby, hibernate, or connected standby" ([high-resolution time stamps][ms-qpc]). So on Windows, a deadline's timer can fire after a sleep that ended before it, with less wall time passed than the deadline plus 1 s. Only the OS's last wake shows that sleep, which is why the deadline check reads it on every OS.
- **macOS records its last wake.** `sysctl -n kern.waketime` read 08:31:16.949, and the last Wake line of `pmset -g log` reads 08:31:17. `kern.sleeptime` read 08:29:41, 2 s after the last Sleep line. Neither read needs `sudo` ([last wake run][ev-lastwake]).
- **A stopped process stops no clock.** With the process stopped by `SIGSTOP` from 2 s to 22 s after it armed a 10 s timer, tokio's timer and both GCD timers fired at `SIGCONT`, 12,063 ms after the due time. Undisturbed, tokio's timer fired 5 ms late and the GCD timers 498 ms late ([wake run][ev-wake]). So a stop can't stand in for a sleep, and the first of the 2 timers keeps tokio's precision while the Mac is awake.
- **GCD's wall-clock timer.** Apple's GCD header says a timer started with `dispatch_walltime` "is based on gettimeofday(3)", so it keeps wall time across a sleep. GCD gives a timer a leeway of a tenth of its wait, at least 1 ms and at most 60 s ([libdispatch `source.c`][gcd-leeway]). In the wake probe, with the Mac awake, GCD wall-clock timers fired 1.3 s to 59.5 s late, and the latest, armed 1,378 s ahead, sat at the 60 s cap. tokio's timers fired 3 ms to 18 ms late ([probe run][ev-probe]). So on macOS `Clock::until` takes the first of the 2 timers, and a due time that fell in a sleep waits at most GCD's 60 s after the wake.
- **logind.** logind sends `PrepareForSleep` with `true` before a sleep and `false` after the resume ([`org.freedesktop.login1`][login1]). The `dbus` crate's `Connection::new_system`, `add_match_no_cb` and `Channel::read_write(None)` are safe, and `read_write(None)` waits with no time-out.
- **WMI.** `Win32_PowerManagementEvent` names event 4 "Entering Suspend", 7 "Resume from Suspend" and 18 "Resume Automatic" ([the class][ms-wmi]). `wmi` 0.18.4 reads it through a safe API. With its default features off, the prototype passed Clippy for `x86_64-pc-windows-msvc` under the workspace's `forbid(unsafe_code)`, and it adds `wmi`, `slab` and 9 `futures` crates to the app's Windows tree of 203 ([wmi run][ev-wmi]). It has 8,727,056 downloads since 2019 and 1 owner.
- **Modern Standby.** Microsoft says that in Modern Standby the computer stays in S0, and "Desktop apps are stopped by the Desktop Activity Moderator (DAM)" ([Modern Standby against S3][ms-s0]). No Microsoft page found while writing this says that `Win32_PowerManagementEvent` reaches a desktop app at the end of Modern Standby, and the asker of a Microsoft Q&A question reports that `PBT_APMRESUMESUSPEND` "only works for S3 sleep not S0 (Modern Standby)" ([Q&A][ms-qa]). So the window gaining focus is Windows' second design, and the deadline check reads the System log, not WMI.
- **Routes that need `unsafe`.** macOS's `NSWorkspaceDidWakeNotification` is an extern static in `objc2-app-kit` 0.3.2, and `addObserverForName_object_queue_usingBlock` in `objc2-foundation` 0.3.2 is a `pub unsafe fn`. The `windows` crate 0.62.2 has `RegisterSuspendResumeNotification`, `PowerRegisterSuspendResumeNotification`, `SetWaitableTimer` and `CreateWaitableTimerExW` only as `pub unsafe fn`, and its WinRT `PowerManager` has no suspend event. The workspace forbids `unsafe`.
- **Young crates.** `rightkit-power` 0.2.0 has 541 downloads and `aither-connectivity` 0.32.0 has 1,481, each first published in November 2026. Neither is needed.

## A clock set by hand

The candidate, or a time sync, can set the wall clock 1 year ahead and back again, and a due time or a delete by age must not act on that guess ([`AGENTS.md`][agents-defaults]). The build coordinator ruled 3 rules, and spec 02 holds them ([R2.44][r2-44], [R2.45][r2-45]).

- **Due times after a set-back.** Each scheduler wake gives a schedule whose `next_due_at` sits more than 1 interval after `Clock::now()` the value now plus its interval. Each `DueAt` carries its span, and `crates/store` builds none further ahead than its span. Without the rule, a daily schedule after a jump of 1 year ahead and back did not run in the next 3 days, with its due time 8,712 hours ahead. With it, the schedule ran 24 hours after the set-back ([retention run][ev-rc]).
- **Deletes by age.** Maintenance deletes runs, step logs and backups by running time, never by 1 reading of the wall clock. `app_clock.running_ms` grows by the `Instant` time between 2 marks while the app runs, so a jump of the wall clock never moves it. Over 200 days of history, a jump of 1 year ahead and 2 maintenance passes a day apart made a design of 2 consistent wall-clock readings delete 91 runs, 31 step logs and 30 backups, the same as 1 reading. Running time deleted the 1 run, 1 step log and 1 backup that a day of running aged ([retention run][ev-rc]).
- **The cost.** Nothing is deleted early. A run, a step log or a backup stays past its window by each hour the app did not run, and on macOS and Linux by each hour the computer slept. `Instant` counted 72.4% of this Mac's wall time since boot, so a 90-day window lasted about 124 days for an app that never quits ([clock run][ev-clocks]).
- **The test clock.** The seam's `move` sets the wall clock by a signed number of ms and leaves the running time. `run` moves both forward, and `sleep` moves the wall clock and fires the wake signal. [J2.31 and J2.32][j2] set the clock back 1 day, and 1 year ahead and back, each with a submit half done.

## Ban B2

B2 bans a sleep or a timer as a wait ([the rules table][rules-table]). `Clock::until` takes only a `DueAt`, which only `crates/store` builds from a recorded due time. `Clock::within` takes only a named `Deadline`. `dispatch2::DispatchQueue::after` joins B2's list in `clippy.toml`, so the clock's call is the 1 call, under 1 `#[expect]` with its reason. The Linux and Windows listeners each block on their next event with no time-out, and the reads of the OS's last wake run once, when a deadline's timer fires.

## Proof

| Runner | What runs | Pull request |
|---|---|---|
| This Mac | The wake probe arms a GCD wall-clock timer and a tokio timer for every minute of 24 hours and logs each fire. Its report joins the fires with the Wake lines of `pmset -g log`, with no `sudo`. P2.9 runs a test build beside it, with a schedule due every minute and a 10-minute deadline, until the Mac sleeps by a lid close or by an idle sleep with T3 Code closed | P2.9 |
| Linux CI | A private system bus, on which a test owns `org.freedesktop.login1` and sends `PrepareForSleep(false)` | P2.9 |
| The Windows laptop `DESKTOP-NEIO1Q7` | `powercfg /a`, then 1 real sleep in each state it lists, with a wake scheduled through `schtasks` with "Wake the computer to run this task", a schedule due during the sleep and a 10-minute deadline across it. `wevtutil` shows the Kernel-Power records at each wake, and the run is recorded | P2.9 |
| Every CI leg | `Clock::within` across a seam sleep starts its wait again, and a seam wake recorded after the wait began does the same | P2.3 |
| Every CI leg | Focusing the window fires the wake signal, and a `Clock::until` whose due time passed returns within 1 s | P2.9 |
| Every CI leg | The seam's `move` 1 year ahead and back, with maintenance passes between, deletes only what the running time aged, and a schedule runs within 1 interval of a set-back | P2.6 |

## Risks and what stays unmeasured

- No real sleep fell inside the work on any OS. T3 Code runs `caffeinate -i` for its whole life, which holds `PreventUserIdleSystemSleep`, and the lid stayed open, so this Mac didn't sleep in the probe's 25 minutes ([probe run][ev-probe]). The Windows laptop was unreachable.
- Whether `Win32_PowerManagementEvent` 7 or 18 and a Kernel-Power record arrive at the end of Modern Standby is unmeasured until P2.9, and only if `powercfg /a` on the laptop lists Modern Standby. If no Kernel-Power record marks the end of a standby, a deadline that spans a standby that ended before its timer fired counts that standby. The run then times out, and the kind's own rule retries it or turns it `unconfirmed`.
- A time zone change moves no wall clock, because the wall clock counts UTC and a time zone changes only how a time is shown. A clock set by hand, or a time sync that corrects a wrong clock, moves the wall clock either way. A forward move during a deadline restarts the deadline once, and a move back changes no deadline, because the check looks only for more wall time than the deadline plus 1 s.
- On Linux and Windows, a change of the wall clock moves no armed tokio timer, so a due time then fires on its old count, or at the next wake for any reason. On macOS the GCD timer follows the wall clock.
- `wmi` has 1 owner. Its use is 1 query in 1 module, and a swap is a copy of that query's code in our tree.

[ev]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/README.md
[ev-rc]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/retention-clock.txt
[hand]: #a-clock-set-by-hand
[r2-44]: ../specs/02-store-and-runner.md#r2-44
[r2-45]: ../specs/02-store-and-runner.md#r2-45
[j2]: ../docs/test.md#112-step-2-store-and-runner
[agents-defaults]: ../AGENTS.md#engineering-defaults
[ev-clocks]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/clocks-since-boot.txt
[ev-wake]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/wake-macos.txt
[ev-wmi]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/wmi-crates.txt
[ev-lastwake]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/wake-time-macos.txt
[ev-probe]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-02-prototypes/out/wake-probe-macos.txt
[d10.4]: ../docs/design/product-and-build.md#104-when-the-computer-sleeps
[s5.4]: ../specs/02-store-and-runner.md#54-the-clock-and-the-scheduler
[rules-table]: ../agents/ci-and-merge.md#rules-and-what-enforces-them
[rust-instant]: https://doc.rust-lang.org/std/time/struct.Instant.html
[ms-qpc]: https://learn.microsoft.com/en-us/windows/win32/sysinfo/acquiring-high-resolution-time-stamps
[ms-s0]: https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/modern-standby-vs-s3
[ms-qa]: https://learn.microsoft.com/en-us/answers/questions/882272/event-that-gets-triggered-on-modern-standby
[gcd-leeway]: https://github.com/swiftlang/swift-corelibs-libdispatch/blob/main/src/source.c#L1352-L1355
[login1]: https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html
[ms-wmi]: https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-powermanagementevent
