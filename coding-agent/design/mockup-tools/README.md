# Tools for the screen canvas and the clickable mockup

- `batch-brief.md`: the brief every screen design batch worker follows.
- The clickable mockup is https://claude.ai/artifact/C4mZ7vB2jCdyc2oebWmmMJ (slug `599b36bc-6b1b-46ba-bd9c-2efbb80728f9`). It copies its components from the screen canvas, which is the source of truth.

Every patch script takes the mockup's copy of 1 component and adds the wiring the canvas boards do not need. Each is a list of exact-text hunks that assert how many times they match, so a canvas edit that moves the text fails the run instead of patching the wrong place. Rebuild from a fresh canvas copy every time, never patch a patched file:

| Script | Component | What it adds |
| --- | --- | --- |
| `patch_shell.py` | `Shell.dc.html` | The sidebar, Settings, Usage, the autopilot card, Add a job, the run inbox, the deep search's results, and the screen each one opens. Apply with referral and Apply now put the job in the queue. It holds the tables that map the Shell's own state onto each screen it covers the window with, and it swaps the chat batch 1 drew for `CaseyScreen`. |
| `patch_casey.py` | `CaseyScreen.dc.html` | A `go`, `close`, `seq` and `top` prop, so Casey's panel floats over whichever screen is open. Every face, chat row, chip and menu row becomes a click, and the Shell the canvas board drew behind the panel goes, or the 2 would import each other for ever. |
| `patch_apps.py` | `AppsScreen.dc.html` | A `go` prop and a `seq` prop, so Applications sits inside the Shell. The autopilot card in the sidebar it draws becomes a button into the queue. |
| `patch_apply.py` | `ApplyScreen.dc.html` | A `go` prop, so the live view, Queue and Accounts sit inside the Shell. Every board link the canvas drew becomes a call to `go`, the autopilot card and every row of the queue included. 1 hunk swaps the 2 rows at the foot of the sidebar, because this is the only canvas board that draws Settings above Usage. |
| `patch_ref.py` | `RefScreen.dc.html` | A `go` prop, a `seq` prop and a `job` prop, so Referrals sits inside the Shell and opens at the group whose referral step you pressed. Casey's own Open Referrals link becomes a call to `go`, and the autopilot card becomes a button into the queue. |
| `patch_usage.py` | `UsageScreen.dc.html` | A `go` prop and a `seq` prop, so Usage, Activity, Risk and Sends sit inside the Shell. The sidebar it draws, Settings, the autopilot card and its own run inbox call `go`, and the Usage row goes through the Shell so the window and the sidebar agree. |
| `patch_set.py` | `SetScreen.dc.html` | A `go` prop and a `seq` prop, so Settings, My resume and Applicant details sit inside the Shell. The sidebar it draws, Usage, the autopilot card and its own run inbox call `go`, and every row button, found setting and empty-state button whose target the canvas draws becomes a click. |
| `patch_onboarding.py` | `Onboarding.dc.html` | Step 1 is `Main.dc.html` in the mockup, not the canvas's own component board. |
| `patch_wire.py` | The Shell and the 7 screens | Runs last. Every button the canvas left without a click gets one. A table keyed by the button's label says what it does: open a screen, change the screen's own state, or open a sheet that says what the app does there. The queue rows move up, down, to the top and out for real. `wire_check.mjs` fails on any button with no click and on any label that throws. |
| `flows.py` | The canvas, rows 16 and 17 | Writes the 11 flow boards and the 5 persona boards, and places them in `canvas.json`. A step's status card is green when a rule fixed its gap, amber when it needs the maintainer's yes, and grey for a note. It runs on the canvas folder, not on the mockup. |

To add a drawn batch to the mockup:

1. `read_file` the canvas's components with `paths`, into a fresh folder under the scratchpad. Take every component the mockup holds, not only the new ones: the patch scripts rebuild each from the canvas copy.
2. Run the patch script for each component. Write a new one for a component that draws its own sidebar, modelled on `patch_apply.py`: the sidebar rows, Usage, Settings, the autopilot card and every link out call the `go` prop the Shell hands it, and it draws no Casey bubble of its own (`bubble: !narrow && !go`). Every sidebar lists Usage above Settings, and its card opens the queue. `check.mjs` reads both out of the markup of each component that draws a sidebar.
3. Add a hunk to `patch_shell.py` that draws the new component over the window when its screen is open, and a table beside `APPS_ST`, `APPLY_ST`, `REF_ST`, `USAGE_ST` and `SET_ST` that says what each of the Shell's 4 states means to it. Every id in the Shell's `screen` enum has to reach exactly 1 component: `check.mjs` walks the whole enum and fails on a screen that draws none or 2.
4. Add the clicks that reach the new screen from the screens above it to `patch_shell.py`: a row, a step or a line in Casey's chat. Where the new batch drew that element and batch 1 did not, the hunk adds it, styled as the new batch drew it.
5. Add a wrapper board with `build_mockup.py`, and name the new component in its `parts` list.
6. Add the screen's own clicks to `check.mjs`. A click is 2 checks: the handler does the right thing, and a button in the markup calls it. The second catches a hunk that never landed.
7. Add 1 row per new check to `prove.py`, which breaks each one in a copy of the folder and asserts that `check.mjs` says so. Run `python3 -I prove.py` from the folder that holds `check.mjs` and `mockup/`.
8. Run `node check.mjs <folder>`, then publish with `publish_files`, `mode` "patch": compare each file's sha256 with `list_files` and send only the ones that differ.

`rebuild.sh` does steps 1 to 5 in one go, from a folder that holds `canvas/` (the components read off the canvas, untouched) beside the scripts: it throws `mockup/project` away, copies the canvas components in, runs every patch script over them, then runs `build_mockup.py`. Run it after every script edit, so no file is ever patched twice.

Batch 8 was the last screen batch, so every screen is drawn and the mockup holds no placeholder. A later batch that adds a screen adds a row to this table and an id to the Shell's `screen` enum. A button that still does nothing has no screen the canvas draws: when a batch draws its target, wire it in the same pass, which is how the Risk, Sends, Accounts, master resume and Applicant details links landed.
