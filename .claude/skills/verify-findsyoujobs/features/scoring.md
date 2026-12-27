# Scoring

The app asks the user's AI model how well each job in Discover fits their resume. Each job in the list shows a score from 0 to 100, and the open job shows the Fit card with the reasons it fits and the gaps.

## Sub-features

- `score-needs` says that the resume or the model is missing, and opens the screen that sets it.
- `score-count` says how many jobs a run scores and what all calls likely cost together, before the user pays for it.
- `score-run` shows how far the run is, and stops on a press. The rows keep their places while scores arrive.
- `score-exact` scores the jobs that the bar named at the press, and no job that a scan adds later.
- `score-more` offers the jobs in sight that a run does not hold, with their own number and price.
- `score-ended` says how many jobs a run that ended early scored, how many are left and why. It also says how many jobs got no score in 3 tries.
- `score-badge` shows each job's score at the end of its row.
- `score-fit` shows the Fit card: the score, the reasons, the gaps, the factors and the whole breakdown.
- `score-sort` orders the list by score or by date, in both directions.
- `score-filter` keeps the jobs with at least 60, 75 or 85.
- `score-kept` shows the same scores after a quit and a new start.

## How to get to it (user POV)

- Start the app, or choose "Discover" in the sidebar. The bar over the rows has "Score now". A job without a score has "Score this job" in its Fit card.

## Driving it with qa.py

Preconditions:

- **The fake server.** 2 replies are `titles`, because "Check key" sends 2 calls at the same time: the check, and the call for job titles that the app makes by itself when the model is first connected. `models` answers the list of models. `held` starts 1 reply that never ends, so the run is still on the screen when you look. `scores` answers every later request.

  ```sh
  cargo build -p findsyoujobs-fake-llm --example serve
  log="$(mktemp)"
  sleep 3600 | ./target/debug/examples/serve titles titles models held scores > "$log" &
  ```

  The file `$log` then holds its address, `<fake>` below.
- A fresh launch. `qa.py doctor --run <run>` prints no `FAIL` line.
- This computer is online. The first scan reads 356 public job boards.

- **Get jobs.** Run `qa.py click --run <run> --role button --name "Companies you follow"`, `qa.py fill --run <run> --role textbox --name "A company's name, or a link to its job board" --value "https://job-boards.greenhouse.io/gitlab"` and `qa.py click --run <run> --role button --name "Follow"`. Run `qa.py wait --run <run> --line 'button "Stop following GitLab"' --seconds 90`, then click "Close". Wait for the end of the scan. Fill the searchbox "Search jobs" with `gitlab`, so the run scores only those jobs.
- **Read what is missing.** The bar has `To score jobs, the app needs an AI model.` Run `qa.py shot --run <run> 1-no-model`.
- **Set a model.** Click "Open AI models". Connect OpenRouter with the key `sk-or-v1-fake-0123456789abcdef-GOOD` and the address `<fake>`, and click "Check key", as in [AI models](./ai-models.md). Click "Discover".
- **Read the count.** The bar has a text that starts with `Jobs to score:` and, for 2 jobs or more, one with `and all of them together less than`. The fake server has had no request with a posting. Turn on a filter: the number and the price change. Turn it off. Run `qa.py shot --run <run> 3-to-score`.
- **Score.** Click "Score now". Run `qa.py wait --run <run> --line 'text "Scoring, <n - 1> of <n> jobs"' --seconds 90`, where `<n>` is the count. Every row but 1 has its score, and the rows have the order they had before the press. Run `qa.py shot --run <run> 4-running`.
- **Stop.** Click "Stop". The bar has `Jobs to score: 1` and `You stopped scoring. Scored: <n - 1>. Left: 1.`. Click "Sort the list again".
- **Read the Fit card.** The first row has the highest score. Click its button. The `region "Fit"` has the lists "What fits" and "What is missing", and each reason has words of the posting under it. Run `qa.py shot --run <run> 5-fit`. Click "Show the whole breakdown".
- **Sort.** Click "Highest first". The first row has the lowest score, and the button says "Lowest first". Run `qa.py shot --run <run> 6-lowest-first`.
- **Filter.** Click "Filters", then "75" under "Score at least". No row has a score under 75. The job whose call you stopped has no score, and it stays. Run `qa.py shot --run <run> 7-filter`.
- **Confirm the scores are kept.** Run `qa.py quit --run <run>`, `qa.py launch --run <run>` and `qa.py shot --run <run> 8-after-restart`. The rows have the same scores.

## Gotchas

- Never type a real key, and never leave "Address" empty. A run without the fake server's address pays the real provider for each job.
- The fake server's score follows the length of the job's title. It says nothing about how well a real model judges.
- "Score now" scores the jobs of the tab that pass the search and the filters, but none in the closed fold of the older jobs. Open the fold to score those too. Turn a filter on first to score fewer.
- A press scores the jobs that the bar named, and no other. A job that a scan adds during the run shows in the same bar as `Jobs to score:` with its own "Score now". Count the requests of the fake server to check it.
- The run ends if the work moves to another provider. The bar says why, and the jobs that are left need a new press.
