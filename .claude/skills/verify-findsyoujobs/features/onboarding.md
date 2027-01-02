# Onboarding

A new user meets onboarding on the first launch, before the rest of the app. It has 8 steps: the language and the country, the AI model, the resume, what the user wants, Google Chrome, the job-search mailbox, LinkedIn, and autopilot. Every step is a row of 1 card, and the open step shows its body in the card. Discover opens after the last step, and onboarding never shows again.

## Sub-features

- `onboarding-card` shows a check, a summary and "Change" on a finished row, "Set up" on a skipped one, and a number on a row still to do.
- `onboarding-change` opens a finished step, and "Save" or "Cancel" goes back to the step the user was on. That step's row says "You are here".
- `onboarding-leave` saves a new resume before another row opens. The line beside the button says so while the new resume waits.
- `onboarding-language` presets the country from the computer, and keeps both picks.
- `onboarding-model` picks a plan that is signed in with 1 press of "Continue with Claude Code", checks a key, or goes on with "Start without AI". A refused key never turns the button into "Continue". With a resume kept, the hint of "Check key" and the line beside "Continue" say before the press that the model reads it, and the likely cost.
- `onboarding-resume` saves the picked file on "Continue", and says before that a connected model reads it 1 time, and the likely cost.
- `onboarding-titles` fills the job titles that the model found in the resume, and says what the call cost.
- `onboarding-titles-later` makes that call when the user connects the first provider after onboarding.
- `onboarding-titles-once` makes no second call when the user opens the step again or edits the resume.
- `onboarding-places` starts with the user's country as the only place.
- `onboarding-wanted` keeps titles, places, workplaces, pay and job types.
- `onboarding-chrome` shows the version and the path of the Google Chrome on this computer, and marks the row done from the first step on. "Continue" on "What you want" then goes past the step.
- `onboarding-chrome-missing` says that Chrome is missing, looks for it every 5 s by itself, and goes on with "Continue without Chrome for now".
- `onboarding-chrome-old` says that Chrome is too old, and names its version and the oldest one that the app works with. "Check again" reads the version again.
- `onboarding-chrome-failed` says that Chrome is there and did not start.
- `onboarding-mailbox` names the resume's address, and connects the mailbox with a sign-in at Google or with an app password.
- `onboarding-mailbox-skip` goes on with no mailbox. The row then says "Skipped · you type sign-in codes yourself".
- `onboarding-linkedin` says what the app does on LinkedIn, what it never does there and the risk, and opens the sign-in page inside the app.
- `onboarding-linkedin-skip` goes on with no account.
- `onboarding-autopilot` asks whether the app applies to jobs by itself, with Yes chosen beforehand. The switch stays off until "Finish setup".
- `onboarding-quit` opens the app at the step the user left.
- `onboarding-done` starts the first scan and opens Discover on it, and a later launch shows no onboarding.
- `onboarding-scan` keeps only the new jobs that match. The places decide, and the user's country removes no job.
- `onboarding-settings` shows the same preferences in Settings, under "Job search".

## How to get to it (user POV)

- Start the app on a new data folder.
- After onboarding, choose "Settings" in the sidebar, then "Job search".

## Driving it with qa.py

Nobody has driven step 12 yet.

Preconditions:

- **The fake server.** `scores` answers every request: a resume gets 4 job titles.

  ```sh
  cargo build -p findsyoujobs-fake-llm --example serve
  log="$(mktemp)"
  sleep 3600 | ./target/debug/examples/serve scores > "$log" &
  ```

  The file `$log` then holds its address, `<fake>` below.
- A fresh launch with the fake shell of [AI models](./ai-models.md): `SHELL="$plans/shell" qa.py launch`. Give each later launch the same `SHELL`. `qa.py doctor --run <run>` prints no `FAIL` line.
- This computer has Google Chrome.
- This computer is online. The recipe reads 1 public job board.
- "Click" means `qa.py click --run <run> --role button --name "<name>"`. "Wait for" means `qa.py wait --run <run> --line '<line>'`.

1. **Pick the language and the country.** Wait for `heading "Language and country"`. The snapshot has no sidebar. Run `qa.py select --run <run> --role combobox --name "Your country" --option "India"` and `qa.py shot --run <run> 1-language`. Click "Continue".
2. **Read the rows.** Wait for `heading "AI model"`, and for `button "Change, Google Chrome"`. The snapshot has `heading "Set up your job search. 2 of 8 ready."`, `text "English · India"`, `button "Change, Language and country"` and `button "Change, Google Chrome"`. Run `qa.py shot --run <run> 2-model`.
3. **Connect a model.** Wait for `button "Continue with Claude Code"`: the fake plan is signed in and picked. This recipe needs answers from `scores`, so click "Set up, A model on this computer", fill the textbox "Address" with `<fake>`, and click "Test". Wait for `text "anthropic/claude-haiku-5.5 answered`. The button reads "Continue with A model on this computer". Run `qa.py shot --run <run> 3-model`.
4. **Quit half way.** Run `qa.py quit --run <run>` and `SHELL="$plans/shell" qa.py launch --run <run>`. The app opens on "AI model", with that model still ready. Click "Continue with A model on this computer".
5. **Read what the resume costs.** Wait for `heading "Your resume"`. Run `qa.py upload --run <run> --role button --name "Choose a file" --file crates/docs/tests/fixtures/resumes/libreoffice/marguerite-oyelaran.pdf` and wait for `article "marguerite-oyelaran.pdf"`. The snapshot has a text that says "Continue saves it, and so does opening another step. After the save, anthropic/claude-haiku-5.5 reads your resume 1 time to suggest job titles. Costs nothing." Run `qa.py shot --run <run> 4-resume`.
6. **Keep the resume.** Click "Continue", and wait for `heading "What you want"`. The row "Your resume" has `text "marguerite-oyelaran.pdf"`.
7. **Read the titles.** Wait for `button "Remove Backend Engineer"`. The list "Job titles" has Backend Engineer, Platform Engineer, Site Reliability Engineer and Software Engineer. The snapshot has `anthropic/claude-haiku-5.5 read your resume. The call cost $0.000034, as the provider reports it.` Run `qa.py shot --run <run> 5-titles`.
8. **Read the default place.** The list "Places" has only India, and "Currency" shows INR.
9. **Pick another country as the place.** Run `qa.py fill --run <run> --role combobox --name "Add a city, region or Remote" --value "Polen"`, wait for `option "Poland"`, and run `qa.py click --run <run> --role option --name "Poland"`. Wait for `button "Remove Poland"`, then click "Remove India".
10. **Say the rest.** Run `qa.py fill --run <run> --role textbox --name "Lowest pay a year" --value "30,00,000"`. Run `qa.py click --run <run> --role switch --name "Internship"`. Run `qa.py shot --run <run> 6-wanted`. Click "Continue". Wait for `heading "Job-search mailbox"`.
11. **Land on Discover.** Click "Skip this step", and wait for `heading "LinkedIn"`. Click "Skip this step" again, and wait for `heading "Autopilot"`. Click "Finish setup", and wait for `heading "Discover"`. The status starts with "Scanning", and Casey says "I'm looking for your first jobs." or counts them. The snapshot never has `No jobs yet`. Run `qa.py shot --run <run> 7-discover`.
12. **Scan a board.** Follow `https://job-boards.greenhouse.io/gitlab` as in [Discover](./discover.md), and wait up to 900 s for the end of the scan. The dialog has a text that starts with "Left out, because they do not match your job search". Click "Close". Every job in the list has 1 of the 4 titles' words in its title and Poland in its place, although the user lives in India. Run `qa.py shot --run <run> 8-discover`.
13. **Confirm onboarding is over.** Run `qa.py quit --run <run>` and `qa.py launch --run <run>`. The first screen is Discover.
14. **Confirm the picks and the 1 call.** Click "Settings", then "Job search". Every pick is there, and the line with the cost is the same. Run `qa.py shot --run <run> 9-settings`.

### Change a step, and leave the resume step

This part needs a new run. It uses no AI model.

1. Take [the short way through](#the-short-way-through) up to step 4, with the title "Engineer" added. Stay on "What you want".
2. The button "Continue" shows at the bottom of the card, over the row "Google Chrome". The snapshot has `No AI model is connected, so the app suggests no titles.` and no `button "Suggest titles from my resume"`. Run `qa.py shot --run <run> change-1-wanted`.
3. Click "Change, Your resume". The snapshot has a text that ends with `You are here`, and `button "Cancel"`. Run `qa.py shot --run <run> change-2-resume`.
4. Upload `crates/docs/tests/fixtures/resumes/second/thaddeus-okonjo-pryce.docx` with "Replace file", and wait for `article "thaddeus-okonjo-pryce.docx"`. The snapshot has `Save keeps it, and so does opening another step.` Click "Change, Language and country".
5. Wait for `heading "Language and country"`. The row "Your resume" has `text "thaddeus-okonjo-pryce.docx"`. Run `qa.py shot --run <run> change-3-saved`.
6. Click "Cancel", and wait for `heading "What you want"`. Click "Continue", wait for `heading "Job-search mailbox"`, click "Skip this step", wait for `heading "LinkedIn"`, click "Skip this step", wait for `heading "Autopilot"`, click "Finish setup", and wait for `heading "Discover"`.
7. Run `qa.py quit --run <run>` and `qa.py launch --run <run>`. Click "My resume". The snapshot has a text that ends with `thaddeus-okonjo-pryce.docx`. Run `qa.py shot --run <run> change-4-kept`.

### Google Chrome

This part needs 2 new runs. It uses no AI model. "Take the short way" means [the short way through](#the-short-way-through) up to step 4, with the title "Engineer" added.

The first run reads the Chrome of this computer.

1. Wait for `button "Change, Google Chrome"`, which shows once Chrome answered. Its row says `Found on this Mac · version` and a number. The title says `1 of 8 ready.`
2. Take the short way. Click "Change, Google Chrome". The snapshot has the full version, `/Applications/Google Chrome.app · found when the app started`, `Ready` and no `button "Cancel"`. Run `qa.py shot --run <run> chrome-1-found`.
3. Click "Continue". The card goes back to `heading "What you want"`.

The second run sees no Chrome until you put one there. `FINDSYOUJOBS_CHROME` names the only place where the app looks. Give each launch of this run the same value.

```sh
place="$(mktemp -d)/Google Chrome"
printf '#!/bin/sh\nexec "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" "$@"\n' > "$place.works"
printf '#!/bin/sh\nexit 3\n' > "$place.breaks"
chmod 755 "$place.works" "$place.breaks"
FINDSYOUJOBS_CHROME="$place" qa.py launch
```

1. The row "Google Chrome" has a number and no line. Take the short way, and click "Continue".
2. Wait for `button "Download Chrome"`. The alert says `Google Chrome isn't on this Mac.` Run `qa.py shot --run <run> chrome-2-missing`.
3. Run `cp "$place.works" "$place.new" && mv "$place.new" "$place"`, and touch nothing in the app. Wait for `button "Continue"` with `--seconds 20`. The snapshot has the version and the path, and no `found when the app started`. Run `qa.py shot --run <run> chrome-3-found`.
4. Run `qa.py quit --run <run>` and `cp "$place.breaks" "$place"`. Run `FINDSYOUJOBS_CHROME="$place" qa.py launch --run <run> --expect-alert`. Wait for `heading "Google Chrome did not start"`. Run `qa.py shot --run <run> chrome-4-failed`.
5. Run `cp "$place.works" "$place"`, and click "Check again". Wait for `button "Continue"`.
6. Run `qa.py quit --run <run>`, `rm "$place"` and the launch of step 4. Wait for `button "Download Chrome"`, and click "Continue without Chrome for now". Wait for `heading "Job-search mailbox"`.

### The job-search mailbox

This part needs 2 new runs. It uses no AI model. "Take the short way" means [the short way through](#the-short-way-through) up to step 5.

The first run signs in with Google. Start the stand-in for Google and launch as in [Mail](./mail.md#sign-in-with-google).

1. Take the short way, and wait for `heading "Job-search mailbox"`. The row says "Optional". The snapshot has `Best: a new address only for your job search.` and a line with `marguerite.oyelaran@example.com`, and the buttons "Make a Gmail address", "Sign in with Google", "Sign in with Microsoft", "Other mailbox" and "Skip this step". Run `qa.py shot --run <run> mailbox-1-choose`.
2. Click "Sign in with Google" and wait for `heading "Waiting for Google"`. Run `qa.py shot --run <run> mailbox-2-waiting`.
3. Run `echo yes > "$box/say"`. Wait for `button "Continue"`. The step shows `asha.raman.jobs@gmail.com`, "Gmail", "Working" and "Sign out". Run `qa.py shot --run <run> mailbox-3-connected`.
4. Click "Sign out". The buttons of step 1 are back. Sign in again, click "Continue", and wait for `heading "LinkedIn"`. The row "Job-search mailbox" has `text "asha.raman.jobs@gmail.com · Gmail"`. Click "Skip this step", wait for `heading "Autopilot"`, click "Finish setup", and wait for `heading "Discover"`. The first scan runs.
5. Click "Settings", then "Mailbox". "All mail" is picked.

The second run connects a mailbox with an app password. Start the fake mail server and launch as in [Mail](./mail.md#driving-it-with-qapy).

1. Take the short way, and click "Other mailbox". Fill in the form as in [Mail](./mail.md#driving-it-with-qapy), with the password `wrong-password`. The snapshot says that your resume has another address. Click "Connect and check". The alert has `mail_refused`, and the fields keep their words. Run `qa.py shot --run <run> mailbox-4-refused`.
2. Fill "App password" with `abcd efgh ijkl mnop`, and click "Connect and check". Wait for `button "Continue"`. The step shows the address and `localhost`.
3. Run `qa.py quit --run <run>` and launch again on the same run. The step opens again, with the mailbox connected.

### LinkedIn

This part needs a new run and a computer that is online. It uses no AI model and signs in to no account. "Take the short way" means [the short way through](#the-short-way-through) up to step 6.

1. Take the short way, click "Skip this step", and wait for `heading "LinkedIn"`. The title says `4 of 8 ready, 2 skipped.` The row "Job-search mailbox" has `text "Skipped · you type sign-in codes yourself"`. The step has 2 lists, `text "The risk to your account."`, `button "Connect LinkedIn"` and `button "Skip this step"`. Run `qa.py shot --run <run> linkedin-1-choose`.
2. Click "Connect LinkedIn". Wait up to 60 s for a line with `linkedin.com/login`. The site's own page stands in a dialog over the setup. Type nothing in it. Run `qa.py shot --run <run> linkedin-2-page`.
3. Click "Cancel". The dialog goes away, and `button "Connect LinkedIn"` is back.
4. Click "Set up, Job-search mailbox", and wait for `heading "Job-search mailbox"`. The row "LinkedIn" has `text "You are here"`. Click "Skip this step", and wait for `heading "LinkedIn"`.
5. Run `qa.py quit --run <run>` and `qa.py launch --run <run>`. The app opens on `heading "LinkedIn"`. Click "Skip this step", and wait for `heading "Autopilot"`.

### Autopilot

This part goes on from [LinkedIn](#linkedin). It uses no AI model, so no job gets a score and the app applies to nothing.

1. The title says `4 of 8 ready, 3 skipped.` The row "LinkedIn" has `text "Skipped · no referral asks"`. The step has `radio "Yes, apply for me"`, picked, `radio "No, only when I press Apply now"`, and `button "Finish setup"`. Run `qa.py shot --run <run> autopilot-1-yes`.
2. Run `qa.py click --run <run> --role radio --name "No, only when I press Apply now"`. Run `qa.py shot --run <run> autopilot-2-no`.
3. Click "Change, Language and country", wait for `heading "Language and country"`, and click "Save". The card goes back to `heading "Autopilot"`, with No still picked.
4. Click "Finish setup", and wait for `heading "Discover"`. Click "Settings", then "Applying". The switch "Submit on autopilot" is off.

### Connect a model later

This part needs a new run and a new fake server with the same arguments.

1. Take [the short way through](#the-short-way-through).
2. Click "Settings", then "Job search". The snapshot has `button "Suggest titles from my resume"` and no text says what a call cost.
3. Click "AI models". Add a key for OpenRouter, `sk-or-v1-fake-0123456789abcdef-GOOD`, with the address of the new fake server, as in [AI models](./ai-models.md), and click "Check key".
4. Click "Job search" and wait for `button "Add Backend Engineer"`. "Engineer" is still the only title of the user, and the line with the cost shows. Run `qa.py shot --run <run> later-1-titles`.
5. Click "General", then "Job search". The same line shows, and no text says that the model reads the resume now.
6. Edit the resume as in [My resume](./resume.md), then open "Job search" again. The snapshot has `Your resume changed after these suggestions.` and `button "Suggest again"`, and no new call ran.

### The short way through

Every other recipe starts here on a new data folder. It uses no AI model. It leaves the title "Engineer" and no place, so a scan keeps every job with that word in its title, wherever the job is.

1. Click "Continue".
2. Wait for `button "Start without AI"`, and click it.
3. Wait for `heading "Your resume"`. Upload `crates/docs/tests/fixtures/resumes/libreoffice/marguerite-oyelaran.pdf` with "Choose a file". Wait for `article`, and click "Continue".
4. Wait for `heading "What you want"`. Fill the combobox "Add a title" with `Engineer`, wait for a line that starts with `option`, and run `qa.py press --run <run> --key Enter`.
5. Click the button that starts with "Remove" in the list "Places", such as "Remove United States". Wait for `text "With no place here, every place counts."`, and click "Continue". On a computer with no Google Chrome, step 5 opens first: click "Continue without Chrome for now".
6. Wait for `heading "Job-search mailbox"`, and click "Skip this step". Wait for `heading "LinkedIn"`, and click "Skip this step". Wait for `heading "Autopilot"`, and click "Finish setup". Wait for `heading "Discover"`. The first scan runs by then. A recipe that needs a quiet list waits for its end with `qa.py wait --run <run> --line 'text "Last scan: ' --seconds 900`.

## Gotchas

- "Download Chrome" opens the computer's browser. Leave it out of a run on someone's computer.
- A Chrome that appears while the app runs and does not start shows as missing for up to 1 minute. An installer writes the program before the parts it needs, so the app tries 12 times before it says that Chrome did not start.
- The app shows the call for titles only on "What you want" and in "Job search". On 2026-12-25 a scan with no window, for a user in India and these 4 titles, kept 11 of GitLab's 246 jobs with Poland as the place, and 5 jobs, all in Bangalore, with no place picked.
- The computer's language sets the preset country. A computer set to US English shows "United States" wherever it is.
- A scan leaves out jobs that miss the preferences, so a recipe that counts jobs gets fewer than the board lists.
- The driver's `fill` sends 1 input event for the whole text. A list of suggestions arrives after it, so wait for an `option` line before you press Enter.
