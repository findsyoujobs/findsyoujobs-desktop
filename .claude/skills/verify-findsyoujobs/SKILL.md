---
name: verify-findsyoujobs
description: "Launch the real Finds you jobs desktop app (Tauri 2, macOS) on its own empty data folder, drive its window by role and name, and save screenshots as proof. Use it to verify a finished feature end to end, to answer 'does this work in the real app', or to run QA on a commit."
---

# Verify Finds you jobs

This skill starts the real app, drives its window the way a user does, and keeps proof. You read it cold, so follow the sections in order: Launch, Doctor, Drive, Evidence, Cleanup. The [feature map](features/README.md) holds 1 recipe per feature.

Run every command from the repo root. `qa.py` below means `python3 .claude/skills/verify-findsyoujobs/qa.py`.

## How it works

The app has 1 surface, a desktop window that shows a web page. 3 files do the work:

- **The QA launcher**, [`crates/app/tests/qa.rs`](../../../crates/app/tests/qa.rs). It runs the app through `findsyoujobs::start`, the function the shipped binary calls, on the data folder you give it. It opens a door: a port on this machine that runs 1 script in the window's page per connection.
- **The page driver**, [`driver.js`](driver.js). It finds a control by its role and its name, and sends the events a mouse and a keyboard send.
- **The helper**, [`qa.py`](qa.py). It builds, launches, sends the driver through the door, takes screenshots and cleans up.

The drive does not use the operating system's accessibility interface. An agent's session often lacks that permission, and macOS grants it only by hand.

## What the launcher changes

The launcher is a stand-in for the shipped binary. A run with this skill proves none of the steps below, since the launcher does them differently:

- **The data folder.** The launcher takes it from `FINDSYOUJOBS_QA_FOLDER`. The shipped binary computes it from the operating system. The test `crates/app/tests/data_folder.rs` covers that.
- **The home folder and the keychain.** Each run has its own `home` folder with its own keychain, so no run opens yours. The launcher also turns off the dialogs of the macOS keychain. The shipped binary uses your home folder and your keychain, and macOS may ask you about a key.
- **Focus, the Dock and the window's place.** The launcher takes no focus and no Dock icon. It puts all of the window but a 2 point strip past the right edge of the screen, above other windows and on every Space. A window with nothing on screen counts as hidden, and a hidden page stops its animations.
- **The build.** It is a debug build with the UI embedded, as `tauri build` embeds it. It is not a signed release, a bundle or an installer.
- **The stop before Submit.** `launch` turns the app's setting `stops_before_submit` on, so no form that the app fills goes out ([R11.46](../../../coding-agent/specs/11-applier.md#r11-46)). A user's app has it off.
- **Input.** The driver builds its events in the page. A native menu, a system shortcut, the Tab key's move, a drag, a hover style and a window resize are outside it. Name them as not driven in your report.

## Launch

1. Run `qa.py launch`. It installs the UI's packages, builds the UI and the launcher, starts the app on a new empty data folder, and waits.
2. Read the last line it prints. That line is the run's folder, such as `~/.findsyoujobs-qa/runs/20261224T081337Z-c70e38d6-xyzb_z7g`. Pass it as `--run` to every later command.

Launch is done only when the app's first screen is mounted, no part of the page is busy and no alert shows. A process that runs is not enough. Launch fails, stops the app and prints the end of the app's log in each of these cases:

- The app ends before it opens its door.
- The app opens no door in 60 s. The door opens when the page has loaded.
- The first screen is not mounted, or stays busy, for 30 s.
- The first screen shows an alert, such as "The app could not start". The launch prints its text.
- The door gives no answer in 15 s.
- The app does not say in 15 s that its setting `stops_before_submit` is as this launch set it.

A failed launch prints the cleanup command for its run. A first build took 48 s on an M-series Mac, and a later launch took 11 s.

To drive a failure screen on purpose, add `--expect-alert`. Launch then passes only when the first screen shows an alert.

`launch` turns `stops_before_submit` on, then asks the running app whether it is on. So the answer comes from the app that runs, and not from the build it came from. `launch --submits` turns the setting off instead. Then the app presses Submit on every form that it fills, so use it for the 1 run that sends a real application. The app changes the setting only while no form is on its way. A launch that would change it at another time fails, and stops the app. A launch with `--expect-alert` leaves the setting as it is.

To test what the app keeps across a restart, run `qa.py quit --run <run>` and then `qa.py launch --run <run>`. The app starts again on the same data folder. It is the same binary if the code has not changed. To macOS, a rebuilt debug binary is another app, and it gets no key that the old one saved.

2 runs never share a data folder, since each launch makes its own. 2 runs at the same time both work.

## Doctor

Run `qa.py doctor --run <run>` before the first drive step, and again when a step fails in a way you can't explain. It changes nothing. It prints 1 line per check and exits 1 if any line starts with `FAIL`:

- The process of the run is alive and is the launcher this run started.
- The page is visible. If it is hidden, something covers the window's strip at the right edge of the screen, or the screen is locked or asleep.
- The first screen is mounted and not busy.
- The page shows no alert. After `--expect-alert` it must show one.
- The core answers `app.info`, and its data folder is this run's `data` folder.
- The build is a debug build.
- The app was built from the code this checkout holds now: the same commit and the same uncommitted edits. Edits under `.claude`, `.github` and `coding-agent` don't count, since the app is not built from them.

Never drive a run the doctor fails. Clean it up and launch a new one.

## Drive

Each drive command acts on 1 control, prints the page afterwards, and exits 1 with the reason if the step can't be done.

| Command | What it does |
|---|---|
| `qa.py snapshot --run <run>` | Prints the page as lines of role, name and state |
| `qa.py click --run <run> --role button --name "Settings"` | Clicks the control. `--first` clicks the first of several controls with the same role and name, in the order of the snapshot |
| `qa.py fill --run <run> --role textbox --name "Name" --value "Asha"` | Clicks the field, selects its text and types the value |
| `qa.py select --run <run> --role combobox --name "The app's language" --option "Deutsch"` | Picks an option of a `select` element |
| `qa.py upload --run <run> --role button --name "Choose a file" --file <path>` | Hands the file to a file picker. The system's own file dialog does not open, so report it as not driven |
| `qa.py press --run <run> --key Escape` | Sends the key to the focused control |
| `qa.py apply --run <run> --application <id>` | Asks the running app whether it stops before Submit, and starts the form of the application once it says yes. It opens no page otherwise |
| `qa.py wait --run <run> --line 'heading "General"'` | Waits up to 10 s until a snapshot line starts with the text. `--gone` waits until none does. `--seconds` sets the deadline |

A snapshot looks like this:

```
- navigation "Screens"
  - text "finds you jobs."
  - button "Discover"
  - button "Applications"
  - button "My resume"
  - button "Settings" [current=page]
- main
  - heading "General" [level=2]
  - combobox "The app's language" [value="English"]
```

Rules for a drive:

- Name a control by the role and the name the snapshot shows. The name is the control's accessible name, in the app's current language.
- A step fails when a user could not do it: no control matches, more than 1 matches and the step has no `--first`, the control or its group is disabled, another element covers its centre, or it lies in a box that no user can scroll. Report that failure. Never work around it.
- Use `--first` only when a recipe says so, because the controls that share the name do the same thing.
- After a step whose result arrives later, use `wait`. Never sleep.
- `press` sends `keydown` and `keyup` only. The browser's own reaction to a key, such as Tab moving the focus, does not happen.
- 3 commands call the core: `launch` for the setting, `doctor` for `app.info`, and `apply` to start a form. Reach every other state through the window.

## Evidence

Run `qa.py shot --run <run> <name>` after each step a proof needs. It waits up to 5 s for running animations to end, then saves 2 files in the run's `evidence` folder:

- `<name>.png`, a picture of the window.
- `<name>.txt`, the page's state (language, direction, theme, size, visibility) and its snapshot.

The helper also appends every drive step and its outcome to `evidence/steps.log`. The app's output is in the run's `app.log`.

Evidence lives under `~/.findsyoujobs-qa/runs/`, outside git. Set `FINDSYOUJOBS_QA_HOME` to move it. Never commit a run's folder, and never paste a home folder path into a public pull request.

A proof meets these standards:

- It drives the real path a user takes. It uses no test endpoint and no direct call to the core. `qa.py apply` is such a call, so a proof of the button "Send to" clicks that button.
- It shows the action and the state that follows: a shot before, the step, a shot after.
- It checks the side effect too. For a saved setting, quit, launch on the same run and read the setting again. `qa.py quit` lists the files the app left in its data folder. It fails, with the end of the log, when the app had already ended by itself.
- Look at each picture you cite. A snapshot can pass while the screen looks wrong.
- When a recipe in the feature map can't run, report the failure and its cause. Never report another path as proof of that recipe.

`shot` needs macOS and the Screen Recording permission for the app that runs your session. Without it, `shot` fails and says so.

## Cleanup

Run `qa.py cleanup --run <run>` for every run you launched, after a failure too. It ends the app with SIGTERM, the signal a quit sends, and deletes the run's `data` folder, its `home` folder and `state.json`. It keeps `evidence` and `app.log`.

- The helper stops only the process it started, by its process id, after it checks that the process is this run's launcher. Never stop the app by name.
- If the app outlives SIGTERM by 10 s, the helper kills it and exits 1. Report that as a defect of the app.
- After cleanup, check that the run's `evidence` folder still holds your files.

## Helpers

| File | Run it with | What it is |
|---|---|---|
| [`qa.py`](qa.py) | `python3 .claude/skills/verify-findsyoujobs/qa.py <command> --help` | Every command above |
| [`driver.js`](driver.js) | Sent by `qa.py`. Never run by hand | The page driver |
| [`window_id.swift`](window_id.swift) | `swift .claude/skills/verify-findsyoujobs/window_id.swift <process id>` | Prints the window id that `screencapture -l` needs. `qa.py shot` calls it |
| [`crates/app/tests/qa.rs`](../../../crates/app/tests/qa.rs) | Built and started by `qa.py launch` | The QA launcher |

2 test files cover the helpers. Run both after you change one:

- `cargo test -p findsyoujobs --test qa` starts the launcher and runs `driver.js` in a real webview, on a page the test builds.
- `python3 -m unittest discover -s .github/scripts -p test_verify_skill.py` runs `qa.py` against a stand-in launcher. It covers an app that never opens its door, a first screen that never mounts or shows an alert, a door that never answers, an app that crashed before a quit, a cleanup after a failed launch, and an app that does not stop before Submit.

## Keeping the map current

When a feature with a screen or a visible effect merges, add its file to the [feature map](features/README.md) in the same pass, then drive it. pstack's `/maintain-verification-skill` does the same check on the whole map.
