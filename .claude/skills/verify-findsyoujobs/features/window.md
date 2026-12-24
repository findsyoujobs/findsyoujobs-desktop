# The window and the sidebar

The app opens 1 window titled "Finds you jobs". Its first screen has a sidebar on the left, with the mascot, the wordmark "finds you jobs." and the button for Settings, and the Settings screen on the right.

## Sub-features

- `window-open` opens 1 window, 1280 by 800 points, titled "Finds you jobs".
- `window-first-screen` mounts the first screen with no busy part and no failure message.
- `sidebar-wordmark` shows the mascot and the wordmark "finds you jobs." at the top of the sidebar.
- `sidebar-settings` shows the button "Settings" at the bottom of the sidebar, marked as the current page.
- `sidebar-narrow` hides the sidebar's words in a window narrower than 1180 points.

## How to get to it (user POV)

- Start the app. The window opens on this screen.

## Driving it with qa.py

Preconditions:

- A fresh launch, and `qa.py doctor --run <run>` prints no `FAIL` line.

- **Open the window.** Start the app. Run `qa.py launch`. The command ends with the run's folder, which proves the first screen mounted.
- **Read the first screen.** Look at the window. Run `qa.py shot --run <run> window-first-screen`. The picture is 2560 by 1600 pixels on a Retina screen and shows the title "Finds you jobs". The `.txt` file says `"title": "Finds you jobs"`, `"mounted": true` and `"busy": false`, and its snapshot has no line that starts with `- alert`.
- **Read the sidebar.** Look at the left column. Run `qa.py snapshot --run <run>`. The first 3 lines are `- navigation "Screens"`, `- text "finds you jobs."` and `- button "Settings" [current=page]`. The picture shows the mascot beside the wordmark.
- **Choose Settings.** Click the button. Run `qa.py click --run <run> --role button --name "Settings"`. The step succeeds, and the snapshot still has `- heading "General" [level=2]`, since Settings is the only screen.

## Gotchas

- `sidebar-narrow` can't be driven. The launcher opens the window at 1280 points and the driver can't resize a window. Report it as not driven.
- The window's own buttons, its menu bar and its minimum size of 1024 by 680 points are outside the driver.
- The `.txt` file's `height` is the page's height, 768 points. The window's 800 points include the title bar.
- The launcher parks the window at the right edge of the screen, so the window's place on screen proves nothing about the shipped app.
- A snapshot line that starts with `- alert` means the app showed its failure message. Save a shot and report it as a defect.
