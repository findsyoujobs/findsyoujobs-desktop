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
- `applications-questions` keeps the questions of a form in 1 order, sends the form by itself after the last answer, and shows on its question an answer that the form refused.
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
- **Read what goes out.** Open an application whose resume is ready and click "Review and send". The dialog names the job, the company and the host of the form. Click "Cancel". Click "Send to" with the company's name only when the posting is one of the fake employer's.
- **Read what a stopped one needs.** Send an application whose posting is the fake employer's `greenhouse/captcha`, as in the step before. Run `qa.py wait --run <run> --line 'button "Applications: Needs you: 1"' --seconds 120`. The group "Working" has a button whose name ends with "Stopped at a CAPTCHA. Finish it yourself", and the card says the same with no "Resume ready". Click the button in the sidebar. The first item of the history says the same words, and the item under it says why the form stopped. Click "I sent it myself". The card moves to Applied and the sidebar's count goes. Swap `captcha` for `unknown`, `code`, `silent` or `closed` to read the other states.
- **Answer what a form asks.** Send an application whose posting is the fake employer's `greenhouse/licence`. Wait for the sidebar to say "It asks you something", and open it. Answer each question from the top: `qa.py select` for a list, and `qa.py fill` with "Save" for a text. The order stays, and "Questions to answer" counts down. Give "What is your driving licence number?" the answer `MH12`. After the last answer the snapshot has no "Review and send", and the form's status moves on by itself. The form refuses `MH12`, so the question comes back with "The form did not take it: MH12" and "Enter it as MH12 0001." Save `MH12 0001`, and wait for "Sent. The employer has it."
- **Confirm it is kept.** Run `qa.py quit --run <run>` and `qa.py launch --run <run>`. Open Applications and the card again. The stage is Interviewing, and the note and the 3 items of history are the same.

## Gotchas

- A card's name holds its title, company, stage and dates, so it changes with each move. Copy it from the snapshot.
- `fill` can't type in "Date you sent it". The field keeps today, so report another date as not driven.
- A history item is 1 line in the snapshot. Wait for `listitem` or for "Saved", and read the words in the snapshot.
- "Finish it yourself" and "Open posting" open the computer's browser. Leave them out of a run on someone's computer.
- "Seeking referral" shows only while it holds a card.
- The text for `qa.py wait --line` starts with the role. With the spaces and the "-" of the snapshot in front, it matches no line.
