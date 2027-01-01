# Scoring

The app asks the user's AI model how well each job in Discover fits their resume. Each job in the list shows a score from 0 to 100, and the open job shows the Fit card with the reasons it fits and the gaps.

## Sub-features

- `score-needs` says that the resume or the model is missing, and opens the screen that sets it.
- `score-count` says how many jobs a run scores and the price at which it starts no more calls, before the user pays for it.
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

- **The fake server.** 2 replies are `titles`, because "Check key" sends 2 calls at the same time: the check, and the call for job titles that the app makes by itself when the model is first connected. `models` answers the list of models. `answer` holds no score: 3 are for "Fail 3 times", and the fourth is for the first call of the run in "Score". The first call of a run goes alone, so a `held` in its place holds all the others back. `held` starts 1 reply that never ends, so the run is still on the screen when you look. The app ends that call after 5 minutes and asks again, so go from "Score" to "Stop" within 5 minutes. `scores` answers every later request.

  ```sh
  cargo build -p findsyoujobs-fake-llm --example serve
  log="$(mktemp)"
  sleep 3600 | ./target/debug/examples/serve titles titles models answer answer answer answer held scores > "$log" &
  ```

  The first line of the file `$log` is its address, `<fake>` below. The server adds a line `score <title>` for each posting that `scores` answers, so `grep -c '^score ' "$log"` counts those calls. The postings that `answer` and `held` get add no line.
- A fresh launch. `qa.py doctor --run <run>` prints no `FAIL` line.
- This computer is online. The first scan reads 356 public job boards.

- **Get jobs.** Run `qa.py click --run <run> --role button --name "Companies you follow"`, `qa.py fill --run <run> --role textbox --name "A company's name, or a link to its job board" --value "https://job-boards.greenhouse.io/gitlab"` and `qa.py click --run <run> --role button --name "Follow"`. Run `qa.py wait --run <run> --line 'button "Stop following GitLab"' --seconds 90`, then `qa.py press --run <run> --key Escape`. Wait for the end of the scan with `qa.py wait --run <run> --line 'text "Last scan: ' --seconds 900`. Fill the searchbox "Search jobs" with `gitlab`, so the run scores only those jobs.
- **Read what is missing.** The bar has `To score jobs, the app needs an AI model.` Run `qa.py shot --run <run> 1-no-model`.
- **Set a model.** Click "Open AI models". Connect OpenRouter with the key `sk-or-v1-fake-0123456789abcdef-GOOD` and the address `<fake>`, and click "Check key", as in [AI models](./ai-models.md). Click "Discover".
- **Read the count.** The bar has a text such as `Jobs to score: 40, at most about $0.16`, with the number of the jobs and the price of all of them. The count of `score` lines in `$log` is 0. Click "Filters", "7 days" and "Done". The number and the price are lower. Click "Remove filter: Posted within: 7 days", and both are back. Run `qa.py shot --run <run> 3-to-score`.
- **Fail 3 times.** Fill the searchbox with the title and the company of 1 job that is not from GitLab, so that the bar has `Jobs to score: 1`. If the bar has a higher number, take another job. Click the job's row. Click "Score now" 3 times, and wait each time until the button is back or gone. After the first 2 the bar has `Scored: 0. Left: 1.`. After the third it has `Jobs with no score after 3 tries: 1.` and no "Score now". The count of `score` lines is 0. Run `qa.py shot --run <run> 3b-gave-up`. Fill the searchbox with `gitlab` again.
- **Score.** Click "Score now". Run `qa.py wait --run <run> --line 'text "Scoring, <n - 2> of <n> jobs' --seconds 90`, where `<n>` is the count. The first call got no score, and the second never ends. Every row but 2 has its score, and the rows have the order they had before the press. Run `qa.py shot --run <run> 4-running`.
- **Read a second set.** The count of `score` lines is `<n - 2>`. Empty the searchbox. The bar still has `Scoring, <n - 2> of <n> jobs`, and under it `Jobs to score:` with the number of the jobs that the run does not hold, their own price and "Score now". If that price can pass the daily limit of $3.00, the bar says what is spent of the limit and after about how many jobs the scoring pauses. Run `qa.py shot --run <run> 4b-second-set`.
- **Score a second set.** Fill the searchbox with 2 words of a title, so that the number `<m>` in `Jobs to score: <m>` is small. Click "Score now". Wait for `text "Scoring, <n - 2 + m> of <n + m> jobs`, and the count of `score` lines is `<n - 2 + m>`. Empty the searchbox and fill it with `gitlab` again.
- **Stop.** Click "Stop". The bar has `Jobs to score: 2` and `Stopped. Scored: <n - 2 + m>. Left: 2.`. Click "Sort the list again".
- **Read the Fit card.** The first row has the highest score. Click its button. Under `heading "Fit"` are the lists "What fits" and "What is missing", and each reason has words of the posting under it. Run `qa.py shot --run <run> 5-fit`. Click "Show the whole breakdown".
- **Sort.** Click "Highest first". The first row has the lowest score, and the button says "Lowest first". Run `qa.py shot --run <run> 6-lowest-first`.
- **Filter.** Click "Filters", "75" under "Score at least" and "Done". No row has a score under 75. The job of the first call and the job whose call you stopped have no score, and they stay. Run `qa.py shot --run <run> 7-filter`.
- **Confirm the scores are kept.** Run `qa.py quit --run <run>`, `qa.py launch --run <run>` and `qa.py shot --run <run> 8-after-restart`. The first rows have the highest scores, and the job of "5-fit" has the score it had.
- **Try a job again.** Fill the searchbox with the title and the company of the job that failed 3 times. Click its row, and "Try again" in the Fit card. The job gets a score, and there is 1 more `score` line.
- **Add jobs during a run.** Start a second fake server with `titles titles models answer held scores`. Launch on a new data folder, and set the model as above, with the address of this server, while the first scan goes on. Fill the searchbox with 2 words of a title, so that the number `<k>` in the bar is small, but 3 or more. Click "Score now", and then empty the searchbox. The bar has `Scoring, <k - 2> of <k> jobs`. The number in `Jobs to score:` grows with the scan, `<k>` stays, and the count of `score` lines stays `<k - 2>`. Run `qa.py shot --run <run> 10-scan-during-run`. Click "Stop". The bar has `Stopped. Scored: <k - 2>. Left: 2.`.

## Gotchas

- Never type a real key, and never leave "Address" empty. A run without the fake server's address pays the real provider for each job.
- The fake server's score follows the length of the job's title. It says nothing about how well a real model judges.
- "Score now" scores the jobs of the tab that pass the search and the filters, but none in the closed fold of the older jobs. Open the fold to score those too. Turn a filter on first to score fewer.
- A press scores the jobs that the bar named, and no other. A job that a scan adds during the run shows in the same bar as `Jobs to score:` with its own "Score now". The count of `score` lines in `$log` shows it.
- The first call of a run goes alone. The app makes the other calls once the provider answered it, so `Scoring, 0 of <n> jobs` stays until then.
- The run ends if the work moves to another provider or model. The bar says why, and the jobs that are left need a new press.
