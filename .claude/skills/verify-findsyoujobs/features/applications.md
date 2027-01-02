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
- `applications-archive` takes an application that was sent off the board, and ends what the app still does for it. "Show archived" finds it, and "Bring back" puts it back.
- `applications-review` names what goes out and to whom before the app starts on the employer's form.
- `applications-needs` says on the card, in the sidebar and in the history what a stopped application needs, with the 1 action that moves it on.
- `applications-rows` keeps a row for each application in the sidebar, under Needs you, Working or Settled. A blue ring is a browser at work. "More" on a row holds "Mark as settled", which also stops the work on the application. A later change brings the row back.
- `applications-questions` keeps the questions of a form in the form's order, sends the form by itself after the last answer, and shows on its question an answer that the form refused. A question is its words, its kind of answer, its list and its place in the form, so a text field and a number field with the same words are 2 questions. A question says which applications its answer sends, before the save and after it. A box about the right to work is a question too, unless the candidate's facts answer it. A form that the user took over, or whose resume is old, is never sent by itself, and the application says so. An archived one is not sent either.
- `applications-notes` saves the notes as the user types.
- `applications-history` lists each change, the newest first.
- `applications-kept` shows the same stage, notes and history after a quit and a new start.

## How to get to it (user POV)

- Choose the button "Applications" in the sidebar.
- Choose a card on the board to open its detail.

## Driving it with qa.py

These steps open no employer's form and send nothing. The steps that need a form are in [On a live form](#on-a-live-form).

Preconditions:

- **The fake AI model.** `scores` writes a tailored resume and answers no question of a form.

  ```sh
  cargo build -p findsyoujobs-fake-llm --example serve
  log="$(mktemp)"
  sleep 7200 | ./target/debug/examples/serve titles titles models scores > "$log" &
  ```

  The file `$log` then holds its address, `<fake>` below.
- **Fake jobs only.** No screen adds a job that Discover can show. Launch the app, quit it with `qa.py quit --run <run>`, and run this with the run's folder. It turns every job board off, so no scan reads a real one, and it adds 3 jobs.

  ```sh
  python3 - <run> <<'PY'
  import sqlite3, sys
  db = sqlite3.connect(sys.argv[1] + "/data/findsyoujobs.sqlite")
  db.create_function("split_signs", 1, lambda text: None)
  db.execute("UPDATE sources SET enabled = 0")
  pages = {
      "removed": "https://jobs.example/removed",
      "stopped": "https://jobs.example/stopped",
      "account": "https://news.ycombinator.com/login",
  }
  for at, (name, page) in enumerate(pages.items()):
      db.execute(
          "INSERT INTO jobs (id, canonical_url, title, company, location_text, workplace, description, search_text,"
          " posted_at, source, origin, ingested_at, feed_since, page_read_at)"
          " VALUES (?1, ?2, ?3, ?4, 'Pune, India', 'onsite', ?5, ?3, ?6, 'greenhouse', 'scan', ?6, ?6, ?6)",
          (f"fake-{name}", page, f"Data engineer, {name}", f"Fake {name}", "We run payments on Kafka. " * 9, 1798000000000 + at),
      )
  db.commit()
  PY
  ```

  `jobs.example` is a name that no computer can have, by [RFC 2606](https://www.rfc-editor.org/rfc/rfc2606#section-2), so its form can't open. The third page is a sign-in page and not an employer's form, so the app stops there before it types.
- Run `qa.py launch --run <run>`, and take [the short way through](./onboarding.md#the-short-way-through). Discover then lists 3 jobs.
- `qa.py doctor --run <run>` prints no `FAIL` line.

- **Read the empty screen.** Run `qa.py click --run <run> --role button --name "Applications"`. The snapshot has `- text "No applications yet"` and 1 `- button "Add application"`.
- **Log one with no link.** Run `qa.py click --run <run> --role button --name "Add application"`, then `qa.py fill --run <run> --role textbox --name "Job title" --value "Backend Engineer"` and `qa.py fill --run <run> --role textbox --name "Company" --value "Tideline Systems"`. Run `qa.py click --run <run> --role button --name "Add application"`, then `qa.py wait --run <run> --line alert`. The snapshot has `- text "no_identity"`, and the 2 fields keep their words.
- **Give it the link.** Run `qa.py fill --run <run> --role textbox --name "Link to the posting, or paste the text below" --value "https://tideline.example/jobs/7"`, then `qa.py click --run <run> --role button --name "Add application"` and `qa.py wait --run <run> --line dialog --gone`. The snapshot has `- text "1 in progress"`, and a button that starts with "Backend Engineer Tideline Systems" after the heading "Applied".
- **Open it and move it.** Run `qa.py click` with the role `button` and the card's whole name from the snapshot, then `qa.py wait --run <run> --line 'textbox "Your notes"'`. Run `qa.py select --run <run> --role combobox --name "Where it stands" --option "Interviewing"`. The history has an item that starts with "Moved to Interviewing From Applied".
- **Write a note.** Run `qa.py fill --run <run> --role textbox --name "Your notes" --value "Call Rahul on Monday."`, then `qa.py wait --run <run> --line 'text "Saved'`. The history has 3 items, and the first starts with "You wrote a note on this card".
- **Archive it.** Click "Archive" in the detail and wait for `button "Undo"`. The board has no card. Click the switch "Show archived". The card is back with "Archived". Open it, click "Bring back", then "Close".
- **Start 3 applications.** Click "Discover", then "Open AI models". Connect OpenRouter with the key `sk-or-v1-fake-0123456789abcdef-GOOD` and the address `<fake>`, as in [AI models](./ai-models.md), and wait for `text "The key works.`. Click "Discover". For each of the 3 jobs, click its button in the list, click "Start application", and wait for `button "Open it"`. Leave "Search jobs" empty. Click "Applications", and wait for `button "Data engineer, account Fake account Resume ready`. The snapshot has 3 cards after the heading "Queued".
- **Remove one that was not sent.** Open the card of "Fake removed" and click "Remove". Wait for `button "Undo"`. The card is gone. Click "Undo", and the card is back with "Resume ready". Remove it again, and click "Close" beside "Undo". Discover has the job again.
- **Read what goes out.** Open the card of "Fake stopped" and click "Review and send". The dialog names the job, the company and the host `jobs.example`. Click "Cancel". The text says "The app has not opened it yet."
- **Read what a stopped one needs.** Click "Review and send" again, then "Send to Fake stopped", then "Close". Run `qa.py wait --run <run> --line 'button "Fake stopped: Not sent. Try again"' --seconds 60`. That row stands in the sidebar's group "Needs you", and the card says "Not sent Try again". Click the row. Its steps open beside its browser, and the last step says "Not sent" with "Try again" ([the live view](./live-view.md)). Click "Close", then click the card on the board. It opens the application, and the first item of the history says "Not sent" with "Try again". Click "Close".
- **Finish one yourself.** Open the card of "Fake account", click "Review and send", then "Send to Fake account". The dialog names `news.ycombinator.com`. Wait for `text "The app stopped here, because the page wants more."` with `--seconds 60`. Below it stands "The form is behind an account, and the app does not sign in there yet." Run `qa.py click --run <run> --role button --name "Finish it yourself" --first`, because the first item of the history has the same button. The page opens in the computer's browser, in a new tab. Look at it, and close that tab. Click "I sent it myself". Click "Close". The card stands under "Applied", and the sidebar's row "Fake account" says "Sent" with the day, under Working.
- **Settle a row.** "More" shows while the pointer rests on the row, or while the keyboard focus is in it. `qa.py` has neither, so rest the pointer on the row of "Fake account" and press "More" [as the verifier does](../../../../coding-agent/agents/verifier.md#click-type-and-film). Click "Mark as settled". The menu closes, and the group "Settled" holds the row. The group is folded, so its rows are in the snapshot only after you open it. Open the card of "Fake account" on the board and move it to "Interviewing". Click "Close". The row is back under Working.
- **Confirm it is kept.** Run `qa.py quit --run <run>` and `qa.py launch --run <run>`. Click "Applications", and open the card of "Tideline Systems". The stage is Interviewing, and the note and the 3 items of history are the same.

### On a live form

Nobody has driven these steps on a live form yet. The names come from the app's own window. Correct each step that does not match on the first run, then delete this paragraph.

"Send to" fills the employer's form and presses submit by itself, under the name in the run's own resume. So only the run that makes the 1 real submit for a job takes these steps, with the resume and the details of the person who applies. Start that run with `qa.py launch --submits`. After a launch without it, the app fills the form and stops before Submit. Never take them with the resume of [the short way through](./onboarding.md#the-short-way-through).

1. Follow the company in Discover, start the application, and click "Review and send". The dialog names the employer's host. Click "Send to" with the company's name.
2. If the form asks something only the user knows, the card says "It asks you something" and "Questions to answer:" with the count. The sidebar's group "Needs you" has a button that starts with the company's name. Click that button.
3. The questions stand in the form's order. A list saves the answer that you pick. A text field has its own button, such as "Save, What is your notice period, in days?". So has a question that takes several options, which has a check box for each of them.
4. Click "Settings", then "Applicant details". An open question stands there too, with a line that names each company whose application the answer sends.
5. Give the last answer. The app fills in and sends the form by itself. Wait for `text "Sent. The employer has it."` with `--seconds 180`. The card moves to Applied.
6. If the form refuses an answer, the question is back with "The form did not take it" and the form's own words.
7. If you click "Finish it yourself" on a form that asks something, the application says "You finish this form yourself, so no answer sends it." After the last answer it shows "Send it now".

## Gotchas

- After a rebuild, macOS gives the app no key that the old build saved, and a form stops with "The app could not use this computer's keychain." Start a new run.
- A card's name holds its title, company, stage and dates, so it changes with each move. Copy it from the snapshot.
- If "Search jobs" hides the job that you start, the list can come back empty after the click, and the job's own pane goes with it. Then `button "Open it"` never shows, and the application is made.
- `fill` can't type in "Date you sent it". The field keeps today, so report another date as not driven.
- A history item is 1 line in the snapshot. Wait for `listitem` or for "Saved", and read the words in the snapshot.
- "Finish it yourself" and "Open posting" open the computer's own browser. Close the tab that your click opened, and no other.
- "Seeking referral" says "Nothing waiting on a referral." while it is empty.
- The text for `qa.py wait --line` starts with the role. With the spaces and the "-" of the snapshot in front, it matches no line.
