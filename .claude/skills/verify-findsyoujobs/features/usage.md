# Usage and the spend limits

Usage shows what the app's AI work used and cost, in dollars and tokens, for each kind of work and each model. The user sets the most that the app's own paid work may cost in a day and in a month. When a limit or a provider stops the work, the app says why and when it goes on.

## Sub-features

- `usage-empty` shows "Nothing has cost anything yet" and the button "Open Discover" before the first run.
- `usage-tiles` shows the spend, the number of model calls and the number of runs.
- `usage-chart` shows 1 column for each day, week or month, and a tip on each column.
- `usage-tables` shows the runs, the calls, the tokens and the spend for each kind of work and each model, and where each cost comes from.
- `usage-limit-day` stops a scoring run at the daily limit, says so, and goes on when the user raises it.
- `usage-limit-wrong` refuses an amount that is no number of dollars, and keeps the limit it had.
- `usage-busy` holds a run while the provider asks the app to wait, shows until when, and goes on after "Try again".
- `usage-kept` shows the same hold, limits and spend after a quit and a new start.
- `usage-at-once` sets how many jobs the app scores at the same time.

## How to get to it (user POV)

- Choose "Usage" in the sidebar, above "Settings".
- Press "Raise the limit" in the line across the top of the window, which shows when a limit stops work. While a run waits for the limit, the bar in Discover has the same button.
- "Calls at once" and the pill "Paused until" are in Settings, "AI models".

## Driving it with qa.py

Preconditions:

- **The fake server.** 2 replies are `titles`, because "Check key" sends 2 calls at the same time: the check, and the call for job titles that the app makes by itself when the model is first connected. `models` answers the list of models. `busy` asks the app to wait 10 minutes. `costly` answers every later request, and each answer costs $0.002.

  ```sh
  cargo build -p findsyoujobs-fake-llm --example serve
  log="$(mktemp)"
  sleep 3600 | ./target/debug/examples/serve titles titles models busy costly > "$log" &
  ```

  The file `$log` then holds its address, `<fake>` below.
- A fresh launch. `qa.py doctor --run <run>` prints no `FAIL` line.
- This computer is online. The recipe reads 1 public job board.

- **Read the first screen.** The name of the button "Usage" in the sidebar ends with the spend, such as `Usage: $0.00 in 7 days`. Take the whole name from `qa.py snapshot --run <run>` each time a step says to click "Usage". Click it. "Spend" is $0.00, "Model calls" is 0 and "Runs" is 1, because "Find jobs" started a scan. Run `qa.py shot --run <run> 1-no-spend`.
- **Get jobs.** Open Discover and follow `https://job-boards.greenhouse.io/gitlab`, as in [Scoring](./scoring.md).
- **Set a model.** Open Settings, "AI models". Connect OpenRouter with the key `sk-or-v1-fake-0123456789abcdef-GOOD` and the address `<fake>`, and click "Check key", as in [AI models](./ai-models.md). Wait for `text "The key works.`.
- **Score 1 job at a time.** Run `qa.py select --run <run> --role combobox --name "Calls at once" --option "1"`.
- **Set a daily limit.** Click "Usage". Run `qa.py fill --run <run> --role textbox --name "Spend limit a day, in dollars" --value "a lot"` and `qa.py press --run <run> --key Enter`. The line under the field starts with `Type an amount from 0 to 100,000`. Run `qa.py shot --run <run> 2-wrong-amount`. Fill the field with `0.01` and press Enter. The line ends that message and says `of $0.01`.
- **Meet a busy provider.** Click "Discover", then "Score now". Run `qa.py wait --run <run> --line 'text "Scoring waits, 0 of'`. The bar has `The AI provider got too many requests at once.` and `Next try:` with a time 10 minutes on. Run `qa.py shot --run <run> 3-busy`.
- **Confirm the hold is kept.** Run `qa.py quit --run <run>` and `qa.py launch --run <run>`. The bar has the same time. Open "AI models". Run `qa.py wait --run <run> --line 'text "Paused until'` and `qa.py shot --run <run> 4-paused`.
- **Try again.** Run `qa.py click --run <run> --role button --name "Try again, OpenRouter"`, then `qa.py wait --run <run> --line 'text "Ready"' --seconds 30`.
- **Reach the limit.** Run `qa.py wait --run <run> --line 'button "Raise the limit"' --seconds 60`. The line across the top has `Your daily spend limit is reached.` and `Spent today: $0.0101 of $0.01.` Run `qa.py shot --run <run> 5-limit`. Click "Discover". The bar has `Scoring waits, 5 of <n> jobs`, where `<n>` is the number of jobs in the run. Run `qa.py shot --run <run> 6-stopped-at-5`.
- **Raise the limit.** Click "My resume", because Discover has 2 buttons "Raise the limit" now. Click "Raise the limit". Usage opens. Fill "Spend limit a day, in dollars" with `0.02` and press Enter. Run `qa.py wait --run <run> --line 'button "Raise the limit"' --gone`, then wait for `button "Raise the limit"` again. The line across the top has `Spent today: $0.0201 of $0.02.` Click "Discover". The bar has `Scoring waits, 10 of <n> jobs`.
- **Go past the limit by hand.** Open a job that has no score, and click "Score this job" in its Fit card. It gets a score, and the bar says `Scoring waits, 11 of <n + 1> jobs`, because this job joined the run. The user started this one, so the limit does not stop it.
- **Stop the run.** Click "Stop" in the bar. The line across the top stays, because the limit is still reached. It no longer says `Work that waits`.
- **Read Usage.** Click "Usage". "Scoring jobs" has 12 calls and a spend of $0.022: 11 answers at $0.002, and 1 call that the server refused for free. The 2 calls before them cost $0.000034 each. "Cost from" says `Reported by the provider`. Run `qa.py shot --run <run> 7-usage`. Click "By week", then "By month", and take a shot of each.
- **Look at it in the dark theme.** Set the theme to "Dark" as in [Settings](./settings.md), open Usage and run `qa.py shot --run <run> 8-usage-dark`.
- **Confirm it is kept.** Quit and run `qa.py launch --run <run> --expect-alert`. The limit is still reached, so the line across the top is there at the start, and a launch without `--expect-alert` fails on it. Open Usage. The spend and both limits are the same. Run `qa.py shot --run <run> 9-after-restart`.

## Gotchas

- Never type a real key, and never leave "Address" empty. A run without the fake server's address pays the real provider for each job.
- Set "Calls at once" to 1 first. With 4, up to 3 other calls still run when the spend reaches the limit, so the counts differ from this recipe.
- The 10 minutes of `busy` are real time in the app. "Try again" is the way past them.
- A limit takes amounts of 1 cent and more, or 0, which stops all of the app's own paid work.
- A day ends at midnight on this computer. A walk that crosses midnight starts the daily limit again.
- `qa.py press` sends Enter to the focused field, so press it right after the fill.
- `usage-empty` is not in this recipe, because the end of onboarding starts a scan, which is a run. `ui/src/usage/Usage.test.tsx` covers it.
- These paths are not in this recipe: the end of a day or a month, a refused key 5 times in a row, a key with no credit left, and a lost network. `crates/core/tests/llm_limits.rs` covers them.
