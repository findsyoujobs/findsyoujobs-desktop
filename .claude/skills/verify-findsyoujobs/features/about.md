# Settings: About

About is the section of Settings that says which version of the app runs, on which computer, and under which licence. It has nothing to change.

## Sub-features

- `about-version` shows the wordmark, the version and the kind of build.
- `about-computer` names the computer, its operating system and its chip.
- `about-licence` shows the app's licence and the licence of its fonts.
- `about-no-server` says the app has no sign-in, no account and no server of ours.
- `about-back` opens General again from the sidebar's button "Settings".

## How to get to it (user POV)

- Open Settings and choose "About" under "This Mac". On Windows the group is "This PC", and on Linux "This computer".

## Driving it with qa.py

Preconditions:

- A fresh launch, so the language is English.
- `qa.py doctor --run <run>` prints no `FAIL` line.
- Settings is open: `qa.py click --run <run> --role button --name "Settings"`.

- **Open it.** Choose About. Run `qa.py click --run <run> --role button --name "About"`. The snapshot has `- button "About" [current=page]` and `- heading "About" [level=2]`.
- **Read it.** Run `qa.py shot --run <run> about`. The picture shows 3 rows: the wordmark and "Version 0.1.0" with "Development build. This Mac runs macOS on Apple silicon.", "Licence" with "AGPL-3.0.", and "Fonts and data" with "The 2 fonts are SIL OFL 1.1. Places come from GeoNames and job titles from O*NET, both under CC BY 4.0. The app changed the data.". Below the card it says "No sign-in, no account and no server of ours.".
- **Check the version.** Compare the picture with the line `ok    the build is debug, version 0.1.0` that `qa.py doctor --run <run>` prints. Both name the same version.
- **Go back.** Choose Settings in the sidebar. Run `qa.py click --run <run> --role button --name "Settings"`. The snapshot has `- button "General" [current=page]` and `- heading "General" [level=2]`.
- **Read it in another language.** Pick العربية in General with `qa.py select --run <run> --role combobox --name "The app's language" --option "العربية"`, then `qa.py wait --run <run> --line 'heading "عام"'`. Run `qa.py click --run <run> --role button --name "حول التطبيق"`, then `qa.py shot --run <run> about-arabic`. The rows run from right to left, and no English word is left but the app's name and the names of licences.

## Gotchas

- The QA launcher is a debug build, so About says "Development build". The words of a release build are not driven here.
- The words about the computer depend on the machine. An Intel Mac, a PC and a Linux machine show other names.
