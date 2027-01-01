# Settings: the language and the theme

Settings opens on its section General. It lets a user pick the app's language from 13 and how the app looks from 3 themes. The app applies each pick at once, saves it with no save button, and keeps it across a restart.

## Sub-features

- `settings-sections` lists the sections under the heading "Settings": "General" and [AI models](./ai-models.md) under "Start here", and [About](./about.md) under "This Mac". The open section is marked as the current page.
- `settings-saved` shows the note "Saved as you change it" beside the heading "General".
- `settings-language` changes every word on screen to the picked language.
- `settings-direction` lays the screen out from right to left in Arabic.
- `settings-theme` switches between Light, Dark and System, which follows the operating system.
- `settings-kept` shows the picked language and theme again after a quit and a new start.
- `settings-not-saved` names the pick that did not save and the one still in use, with the button "Save again".

## How to get to it (user POV)

- Choose the button "Settings" at the bottom of the sidebar. It opens General from any screen and any section.
- Choose "General" in the list of sections.

## Driving it with qa.py

Preconditions:

- A fresh launch, so the language is English and the theme is System.
- `qa.py doctor --run <run>` prints no `FAIL` line.
- Settings is open: `qa.py click --run <run> --role button --name "Settings"`. Do this again after each launch, because the app starts on My resume.

- **Read the screen.** Look at Settings. Run `qa.py shot --run <run> settings-before`. The snapshot has `- button "General" [current=page]`, `- heading "General" [level=2]`, `- text "Saved as you change it"`, `- combobox "The app's language" [value="English"]` with 13 options, and `- radio "System" [checked]`.
- **Pick a theme.** Choose Light. Run `qa.py click --run <run> --role radio --name "Light"`. The snapshot has `- radio "Light" [checked]`. Run `qa.py shot --run <run> settings-light`. The `.txt` file says `"theme": "light"` and the picture has a light background and a light title bar, whichever theme the machine shows.
- **Pick the other theme.** Choose Dark. Run `qa.py click --run <run> --role radio --name "Dark"`, then `qa.py shot --run <run> settings-dark`. The `.txt` file says `"theme": "dark"` and the picture has a dark background and a dark title bar.
- **Pick a language.** Choose Deutsch. Run `qa.py select --run <run> --role combobox --name "The app's language" --option "Deutsch"`, then `qa.py wait --run <run> --line 'heading "Allgemein"'`. Run `qa.py shot --run <run> settings-german`. The `.txt` file says `"language": "de"`. No English word is left in the picture but the title bar's "Finds you jobs" and the wordmark.
- **Check every language.** For each of the 13 options, pick it with `qa.py select`, naming the list by its name in the language now shown, and save a shot. Each picture shows no missing word and no raw key such as `general.theme`.
- **Check the direction.** Choose العربية. Run `qa.py select` with `--option "العربية"`, then `qa.py shot --run <run> settings-arabic`. The `.txt` file says `"direction": "rtl"`. The picture shows the sidebar on the right.
- **Confirm it is kept.** Quit and start again. Run `qa.py quit --run <run>`, `qa.py launch --run <run>` and `qa.py shot --run <run> settings-kept`. The `.txt` file shows the language and the theme picked last.
- **Make a save fail.** Start from a fresh launch, so the theme is System. Lock the data file from outside for 20 s, as a backup tool could. Run `python3 -c "import sqlite3, sys, time; db = sqlite3.connect(sys.argv[1], isolation_level=None); db.execute('BEGIN IMMEDIATE'); time.sleep(20)" <run>/data/findsyoujobs.sqlite &`. Within 10 s, run `qa.py click --run <run> --role radio --name "Dark"`, then `qa.py wait --run <run> --line alert`. After 5 s the snapshot has `- alert`, `- heading "Dark did not save" [level=2]` and `- radio "System" [checked]`. Run `qa.py shot --run <run> settings-not-saved`. The picture shows the message above the card, and no note that says "Saved as you change it".
- **Save again.** When the lock's 20 s are over, choose the button. Run `qa.py click --run <run> --role button --name "Save again"`, then `qa.py wait --run <run> --line alert --gone`. The snapshot has `- radio "Dark" [checked]` and `- text "Saved as you change it"`.

## Gotchas

- After a language change the list's name changes too. In German it is `--name "Sprache der App"`. Read the name from the last snapshot.
- The theme's 3 choices are radio buttons. Their names change with the language: "Hell", "System" and "Dunkel" in German.
- System follows the operating system's appearance. The `.txt` file then says `light` or `dark`, whichever the machine shows. Never change the machine's appearance to test it. Report `settings-theme` for System as driven on 1 appearance only.
- `select` sets the option and sends the list's change event. It does not open the native list of options, so how that list looks is not driven.
- A locked save takes 5 s to fail. Until then the screen shows the new pick, and the note still says "Saved as you change it".
- The language's name in the list is in that language, such as "日本語". Copy it from the snapshot.
