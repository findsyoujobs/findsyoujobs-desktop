# Applications

Applications is a board with 1 column per stage. A user logs an application they sent themselves, opens it, moves its stage, writes notes and reads its history.

## Sub-features

- `applications-empty` says "No applications yet" and offers "Add application".
- `applications-log` records an application with its link or its posting's text, title, company, stage, date and notes.
- `applications-refused` keeps the form and its words when the app can't log it, and names the reason and the error code.
- `applications-board` shows each application under its stage and counts those in progress.
- `applications-filter` narrows the board by the words in the search, and "Hide rejected" hides the Rejected column and says how many cards it hides.
- `applications-move` moves an application to the stage picked in its detail.
- `applications-remove` takes an application that nothing was sent for off the board, puts its job back in Discover, and offers "Undo".
- `applications-archive` takes an application that was sent off the board. "Show archived" finds it, and "Bring back" puts it back.
- `applications-review` names what goes out and to whom before the app starts on the employer's form.
- `applications-needs` says on the card, in the sidebar and in the history what a stopped application needs, with the 1 action that moves it on. The sidebar counts those that need the user.
- `applications-questions` keeps the questions of a form in the form's order, sends the form by itself after the last answer, and shows on its question an answer that the form refused. A question is its words, its kind of answer, its list and its place in the form, so a text field and a number field with the same words are 2 questions. A question says which applications its answer sends, before the save and after it. A required box that states a legal fact is a question too. A form that the user took over, or whose resume is old, is never sent by itself, and the application says so. An archived one is not sent either.
- `applications-notes` saves the notes as the user types.
- `applications-history` lists each change, the newest first.
- `applications-kept` shows the same stage, notes and history after a quit and a new start.

## How to get to it (user POV)

- Choose the button "Applications" in the sidebar.
- Choose a card on the board to open its detail.

## Driving it with qa.py

Preconditions:

- A fresh launch, so no application is kept and the language is English.
- `qa.py doctor --run <run>` prints no `FAIL` line.

- **Read the empty screen.** Run `qa.py click --run <run> --role button --name "Applications"`. The snapshot has `- text "No applications yet"` and 1 `- button "Add application"`.
- **Log one with no link.** Run `qa.py click --run <run> --role button --name "Add application"`, then `qa.py fill --run <run> --role textbox --name "Job title" --value "Backend Engineer"` and `qa.py fill --run <run> --role textbox --name "Company" --value "Tideline Systems"`. Run `qa.py click --run <run> --role button --name "Log it"`, then `qa.py wait --run <run> --line alert`. The snapshot has `- text "no_identity"`, and the 2 fields keep their words.
- **Give it the link.** Run `qa.py fill --run <run> --role textbox --name "Link to the posting, or paste the text below" --value "https://tideline.example/jobs/7"`, then `qa.py click --run <run> --role button --name "Log it"` and `qa.py wait --run <run> --line dialog --gone`. The snapshot has `- text "1 in progress"`, and a button that starts with "Backend Engineer Tideline Systems" after the heading "Applied".
- **Open it and move it.** Run `qa.py click` with the role `button` and the card's whole name from the snapshot, then `qa.py wait --run <run> --line 'textbox "Your notes"'`. Run `qa.py select --run <run> --role combobox --name "Where it stands" --option "Interviewing"`. The history has an item that starts with "Moved to Interviewing From Applied".
- **Write a note.** Run `qa.py fill --run <run> --role textbox --name "Your notes" --value "Call Rahul on Monday."`, then `qa.py wait --run <run> --line 'text "Saved'`. The history has 3 items, and the first starts with "You wrote a note on this card".
- **Archive it.** Click "Archive" in the detail and wait for `button "Undo"`. The board has no card. Click the switch "Show archived". The card is back with "Archived". Open it and click "Bring back".
- **Remove one that was not sent.** Start an application in Discover, as in [Tailoring](./tailoring.md). Open it in Applications and click "Remove". Wait for `button "Undo"`. The card is gone. Click "Undo", and the card is back with the same resume.
- **Read what goes out.** This step and the 4 after it need the jobs of [the fake employer](#the-fake-employer). Open the application whose company is "Fake captcha" and click "Review and send". The dialog names the job, the company and the host `127.0.0.1`. Click "Cancel". Never click "Send to" when the dialog names another host.
- **Read what a stopped one needs.** Click "Review and send" again, then "Send to Fake captcha", then "Close". Run `qa.py wait --run <run> --line 'button "Applications: Needs you: 1"' --seconds 120`. The card says "Questions to answer: 8", because `scores` answers no question of a form. Open it. Pick "Yes", "No", "No" and "PostgreSQL" in the 4 lists from the top, and `30`, `30` and `I like payments.` in the 3 fields under them, each with its own button, such as "Save, What is your notice period, in days?". The second field takes a number, so its role is `spinbutton`. The text says "Questions to answer: 1. After the last one, the app fills in and sends the form by itself." Pick "Yes" for "Did you use AI tools to write this application?". Run `qa.py wait --run <run> --line 'text "The page shows a puzzle' --seconds 120`, and click "Close". The group "Working" has `button "Fake captcha: Stopped at a CAPTCHA. Finish it yourself"`, and the card says the same with no "Resume ready". Click the button in the sidebar, which opens the application. The first item of the history says the same words, and the item under it says why the form stopped. Click "I sent it myself". The card moves to Applied and the sidebar's count goes.
- **Read which forms an answer sends.** Send the applications of "Fake licence" and "Fake unknown" in the same way, and wait for `button "Applications: Needs you: 2"`. Each form asks 1 question, "What is your driving licence number?", because the 8 answers of the step before fill the rest. Click "Settings", then "Applicant details". The question stands there once, with `text "Saving an answer also sends your application to Fake licence and Fake unknown."`. Fill it with `MH12` and click "Save, What is your driving licence number?". A status line names the same 2 employers and ends with "It starts soon." Run `qa.py wait --run <run> --line 'button "Fake unknown:' --gone --seconds 120`. The fake employer's file has 1 new line, for `unknown`, with `MH12` in it.
- **Leave a form that the user took over alone.** Wait for the sidebar's `button "Fake licence: It asks you something. Questions to answer: 1"`, and click it. It opens the application. The form refused `MH12`, so the question is back with "The form did not take it: MH12 Enter it as MH12 0001." and keeps `MH12` in the field. Click "Finish it yourself". It opens the fake employer's page in the computer's browser. The application says "You finish this form yourself, so no answer sends it." Click "Close", "Settings", then "Applicant details". No line names an employer. Save `MH12 0001` there, and open "Fake licence" again from the sidebar. The button `Send it now` shows, and the fake employer's file has no new line.
- **Give it back to the app.** Click "Send it now", and wait for `text "Sent. The employer has it."` with `--seconds 120`. The fake employer's file has 1 new line, for `licence`, with `MH12 0001` in it.
- **Confirm it is kept.** Run `qa.py quit --run <run>` and `qa.py launch --run <run>`. Open Applications and the card again. The stage is Interviewing, and the note and the 3 items of history are the same.

### The fake employer

2 servers run beside the app: the fake AI model, whose reply `scores` answers no question of a form, and the fake employer. Both examples have the name `serve`, so copy each one after its build.

```sh
fakes="$(mktemp -d)"
cargo build -p findsyoujobs-fake-llm --example serve && cp target/debug/examples/serve "$fakes/llm"
cargo build -p findsyoujobs-fake-ats --example serve && cp target/debug/examples/serve "$fakes/ats"
sleep 7200 | "$fakes/llm" titles titles models scores > "$fakes/llm.log" &
sleep 7200 | "$fakes/ats" > "$fakes/ats.log" &
```

1. Take [the short way through](./onboarding.md#the-short-way-through). Then set the model, as in [Scoring](./scoring.md), with the address in `llm.log`. Click "Discover" and wait for the end of the scan.
2. No screen adds a job of the fake employer. Run `qa.py quit --run <run>`, and point 3 jobs of the scan at it:

   ```sh
   form="$(head -1 "$fakes/ats.log")"
   for name in captcha licence unknown; do
     sqlite3 <run>/data/findsyoujobs.sqlite "UPDATE jobs SET canonical_url = '${form/open/$name}', company = 'Fake $name', location_text = 'Pune, Maharashtra, India' WHERE id = (SELECT id FROM jobs WHERE source = 'greenhouse' AND misses IS NULL AND has_text AND canonical_url NOT LIKE 'http://127.%' ORDER BY posted_at DESC LIMIT 1) RETURNING title"
   done
   ```

   Swap `captcha` for `code`, `silent` or `closed` to read the other states.
3. Run `qa.py launch --run <run>`. For each title that `sqlite3` printed, fill the searchbox "Search jobs" with it, open the job of "Fake captcha", "Fake licence" or "Fake unknown", click "Start application", and wait for `button "Open it"`. Then click "Applications", and wait until the 3 cards say "Resume ready".

## Gotchas

- After a rebuild, macOS gives the app no key that the old build saved, and a form stops with "The app could not use this computer's keychain." Start a new run.
- A card's name holds its title, company, stage and dates, so it changes with each move. Copy it from the snapshot.
- `fill` can't type in "Date you sent it". The field keeps today, so report another date as not driven.
- A history item is 1 line in the snapshot. Wait for `listitem` or for "Saved", and read the words in the snapshot.
- "Finish it yourself" and "Open posting" open the computer's browser. Leave them out of a run on someone's computer, and report the form that the user took over as not driven. Then `MH12 0001`, saved in the application, sends "Fake licence" by itself.
- "Seeking referral" shows only while it holds a card.
- The text for `qa.py wait --line` starts with the role. With the spaces and the "-" of the snapshot in front, it matches no line.
