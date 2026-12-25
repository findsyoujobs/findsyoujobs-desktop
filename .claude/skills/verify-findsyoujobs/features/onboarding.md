# Onboarding

A new user meets onboarding on the first launch, before the rest of the app. It has 4 steps: the language and the country, the AI model, the resume, and what the user wants. A map of the steps shows between 2 steps. Discover opens at the end, and onboarding never shows again.

## Sub-features

- `onboarding-language` presets the country from the computer, and keeps both picks.
- `onboarding-model` connects a provider, or goes on with "Start without AI".
- `onboarding-resume` keeps a resume, and says what the call for job titles costs before it starts.
- `onboarding-titles` fills the job titles that the model found in the resume.
- `onboarding-wanted` keeps titles, places, workplaces, pay and job types.
- `onboarding-quit` opens the app at the step the user left.
- `onboarding-done` opens Discover, and a later launch shows no onboarding.
- `onboarding-scan` keeps only the new jobs that match.
- `onboarding-settings` shows the same preferences in Settings, under "Job search".

## How to get to it (user POV)

- Start the app on a new data folder.
- After onboarding, choose "Settings" in the sidebar, then "Job search".

## Driving it with qa.py

Nobody has driven this recipe yet, nor the short way through. On 2026-12-25 the computer's screen was locked, `qa.py doctor` failed with "the page is hidden", and the run stopped at the first screen. Correct each step that does not match on the first full run, then delete this paragraph.

Preconditions:

- **The fake server.** `scores` answers every request: a resume gets 4 job titles.

  ```sh
  cargo build -p findsyoujobs-fake-llm --example serve
  log="$(mktemp)"
  sleep 3600 | ./target/debug/examples/serve scores > "$log" &
  ```

  The file `$log` then holds its address, `<fake>` below.
- A fresh launch. `qa.py doctor --run <run>` prints no `FAIL` line.
- This computer is online. The recipe reads 1 public job board.

- **Pick the language and the country.** The snapshot has `- heading "Language and country" [level=1]` and no sidebar. Run `qa.py select --run <run> --role combobox --name "Your country" --option "Poland"` and `qa.py shot --run <run> 1-language`. Click "Continue".
- **Read the map.** Run `qa.py wait --run <run> --line 'heading "Set up your job search"'` and `qa.py shot --run <run> 2-map`. The snapshot has `1 of 4 done` and `Your next step: AI model`. Click "Continue".
- **Connect a model.** Set up OpenRouter with the key `sk-or-v1-fake-0123456789abcdef-GOOD` and the address `<fake>`, and test it, as in [AI models](./ai-models.md). Wait for `text "OpenRouter Ready"`. Run `qa.py shot --run <run> 3-model`.
- **Quit half way.** Run `qa.py quit --run <run>` and `qa.py launch --run <run>`. The app opens on "AI model", with OpenRouter still ready. Click "Continue" 2 times.
- **Keep a resume.** Run `qa.py upload --run <run> --role button --name "Choose a file" --file crates/docs/tests/fixtures/resumes/libreoffice/marguerite-oyelaran.pdf`, wait for `button "Use this resume"` and click it. The snapshot has a text that starts with "Continue asks", and names the model and the 1 call. Run `qa.py shot --run <run> 4-resume`. Click "Continue" 2 times.
- **Read the titles.** Run `qa.py wait --run <run> --line 'button "Remove Backend Engineer"'`. The list "Job titles" has 4 titles, and "Currency" shows PLN.
- **Say what you want.** Run `qa.py fill --run <run> --role combobox --name "Add a city, region or Remote" --value "Polen"`, wait for `option "Poland"` and click it. Fill "Lowest pay a year" with `100,000`. Click the switch "Internship". Run `qa.py shot --run <run> 5-wanted`. Click "Continue".
- **Land on Discover.** Wait for `heading "You're set"`, and run `qa.py shot --run <run> 6-set`. Click "Open Discover".
- **Scan a board.** Follow `https://job-boards.greenhouse.io/gitlab` as in [Discover](./discover.md). The dialog has a text that starts with "Left out, because they do not match your job search". Close it. Every job in the list has 1 of the 4 titles' words in its title, and Poland in its place. Run `qa.py shot --run <run> 7-discover`.
- **Confirm onboarding is over.** Run `qa.py quit --run <run>` and `qa.py launch --run <run>`. The first screen is Discover. Open Settings, then "Job search". Every pick is there. Run `qa.py shot --run <run> 8-settings`.

### The short way through

Every other recipe starts here on a new data folder. It uses no AI model.

1. Click "Continue", then wait for `heading "Set up your job search"`. Do the same wait after each step below.
2. Click "Continue", wait for `button "Start without AI"`, and click it.
3. Click "Continue". Upload `crates/docs/tests/fixtures/resumes/libreoffice/marguerite-oyelaran.pdf` with "Choose a file". Wait for "Use this resume", click it, wait for `button "Edit"`, and click "Continue".
4. Click "Continue". Fill the combobox "Add a title" with `Engineer`, wait for a line that starts with `option`, and press Enter. Click "Continue".
5. Wait for `heading "You're set"`, and click "Open Discover".

## Gotchas

- A remote job limited to a country stays only when the user's country is that one. Pick the same country in step 1 and in the places. On 2026-12-25 India with Germany kept 0 of GitLab's 246 jobs, and Poland with Poland kept 8, for the titles Backend Engineer and Site Reliability Engineer.
- The computer's language sets the preset country. A computer set to US English shows "United States" wherever it is.
- A scan leaves out jobs that miss the preferences, so a recipe that counts jobs gets fewer than the board lists.
- The driver's `fill` sends 1 input event for the whole text. A list of suggestions arrives after it, so wait for an `option` line before you press Enter.
