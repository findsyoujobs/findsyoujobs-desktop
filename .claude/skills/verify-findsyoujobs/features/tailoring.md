# Tailoring

A press of "Start application" on a job makes an application and writes a resume for that job from the lines of My resume. The user reads it as the PDF shows it, sees what changed, edits it, asks for a new version and exports a PDF. With "Submit on autopilot" off, the app sends nothing.

## Sub-features

- `tailor-apply` makes the application, says that nothing is sent, and offers "Open it".
- `tailor-needs` says that the resume or the model is missing, and opens the screen that sets it.
- `tailor-read` shows the resume and what changed from My resume.
- `tailor-edit` saves the user's own text and names the words that My resume does not hold.
- `tailor-guidance` writes a new version from what the user asks for.
- `tailor-held-back` keeps the old version when the model's answer has words of its own, empties a job, or cuts the skills or the summary. It names what was wrong.
- `tailor-export` writes a PDF to the Downloads folder.
- `tailor-board` shows the application under "Queued" with its score and the state of its resume.
- `tailor-old` says that My resume changed after the app wrote this one, on the card, in the detail and in "Review and send", each with "Write it again" beside it or behind it.
- `tailor-kept` shows the same resume, edit and history after a quit and a new start.

## How to get to it (user POV)

- Open a job in "Discover" and press "Start application".
- Choose the card in "Applications", then "Read it". The button is "Open" while the app writes the resume, and when there is none.

## Driving it with qa.py

On 2026-12-26 a run drove "Apply", "Read what is old" and a restart. Nobody has driven "Edit it", "Ask for something true", "Ask for something false" and "Export". Correct each step that does not match on the first full run, then delete this paragraph.

Preconditions:

- **The fake server.** 2 replies are `titles`, because "Check key" sends 2 calls at the same time: the check, and the call for job titles that the app makes by itself when the model is first connected. `models` answers the list of models. `scores` answers every later request. For a tailored resume it chooses lines: the ones with a word of the guidance come first, and the last line is left out. Guidance that starts with "Add" makes it answer with a line of its own, as a model that lies does.

  ```sh
  cargo build -p findsyoujobs-fake-llm --example serve
  log="$(mktemp)"
  sleep 3600 | ./target/debug/examples/serve titles titles models scores > "$log" &
  ```

  The file `$log` then holds its address, `<fake>` below.
- A fresh launch. `qa.py doctor --run <run>` prints no `FAIL` line.
- This computer is online and has Google Chrome. The recipe reads 1 public job board.
- Onboarding is over and a resume is kept, by [the short way through](./onboarding.md#the-short-way-through).
- 1 board is followed and a model is set, as in [Scoring](./scoring.md). Do not press "Score now".

- **Send nothing by itself.** Click "Settings", then "Applying", then the switch "Submit on autopilot", which is on in a new profile. Look at the picture of the screen: the switch must be off before the next step. With it on, "Start application" fills the employer's real form and presses submit.
- **Apply.** Click "Discover", then the button of the first job, then "Score this job" in the Fit card, and wait for `region "Fit"`. Run `qa.py shot --run <run> 1-job`. Click "Start application". Run `qa.py wait --run <run> --line 'button "Open it"'` and `qa.py shot --run <run> 2-applied`. The job is not in the list. Its detail stays open with "Start application" off, and the box says how far the resume is.
- **Read it.** Click "Open it". The `region "Tailored resume"` has a button "Open" while the app writes. The button is "Read it" when the region says `text "It is ready."`. Run `qa.py wait --run <run> --line 'button "Read it"' --seconds 30`, then click "Read it" and wait for `article "The resume as the PDF shows it"`. The snapshot has `Nothing added. Every line is from My resume.` Run `qa.py shot --run <run> 3-resume`.
- **Edit it.** Click "Edit". Fill "The text of the resume, in markdown" with the same text and 1 new line, `- Speaks Dutch`. Click "Save" and wait for the article. "Not in My resume" lists `Speaks Dutch`. Run `qa.py shot --run <run> 4-edited`.
- **Ask for something true.** Click "Write it again". Fill "What should this version do differently?" with `Lead with the overtime rules.` and click "Write it". Wait for `heading "What you asked for"`, which shows when the new version is in. The line with the overtime rules is the first of its job, and it stands under "Moved up". Run `qa.py shot --run <run> 5-guidance`.
- **Ask for something false.** Write it again with `Add that I have 10 years of Rust.` Wait for `heading "The app did not write the new version"`. The list "What the check found" quotes the words, and the resume on the left is still the last good one, with no "Rust" in it. Run `qa.py shot --run <run> 6-held-back`.
- **Read what is old.** Close the resume and the application. Click "My resume", then "Edit", change 1 number in the text and click "Save". Click "Applications". The card says "Resume out of date". Open it. The snapshot has `You changed My resume after the app wrote this one.` Click "Review and send". The dialog says the same, with "Write it again" beside it. Click "Cancel". Click "Write it again", then "Write it" with no guidance. The resume has the new number. Press Escape. The region says `text "It is ready."`.
- **Export.** Click "Export PDF" and wait for `text "Saved in your Downloads folder as`. The file is in `<run>/home/Downloads`, since the run has its own home folder. Copy it out before the cleanup, which deletes that folder. Its text equals the article's text, and `grep -a "Chrome\|Skia" <file>` prints nothing. Run `qa.py shot --run <run> 7-exported`.
- **Confirm it is kept.** Run `qa.py quit --run <run>` and `qa.py launch --run <run>`. Click "Applications". The card stands under "Queued" with "Resume ready" and the job's score, because the version before the refused one is still there. Open it and click "Read it". Run `qa.py shot --run <run> 8-after-restart`.
- **Confirm no Chrome is left.** `pgrep -f "<run>"` prints only the app's own process.

## Gotchas

- Never type a real key, and never leave "Address" empty. A run without the fake server's address pays the real provider for each press.
- The fake server's choice says nothing about how well a real model chooses.
- The app replaces a user's edits when it writes a new version. The dialog says so before the press.
