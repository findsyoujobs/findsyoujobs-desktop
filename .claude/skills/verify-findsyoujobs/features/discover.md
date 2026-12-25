# Discover

Discover is the first screen. A user follows companies by the links of their job boards, scans them, and reads the jobs that come back in a list beside the chosen job's posting.

## Sub-features

- `discover-empty` says that there are no jobs yet and asks for a company to follow.
- `discover-follow` adds a company by its board's link and starts a scan.
- `discover-refused` keeps a link the app can't read in the field and says why.
- `discover-scan` shows how many sources the scan has read, and the time when it ends.
- `discover-list` shows each job's title, company, place, date, board and pay.
- `discover-filter` narrows the list by words, age, workplace and stated pay, and the counts follow.
- `discover-detail` shows the posting's text for the chosen job.
- `discover-trash` moves a job to the Trash and brings it back.
- `discover-kept` shows the same jobs after a quit and a new start.

## How to get to it (user POV)

- Start the app, or choose the button "Discover" in the sidebar.

## Driving it with qa.py

Preconditions:

- A fresh launch, so no company is followed and the language is English.
- `qa.py doctor --run <run>` prints no `FAIL` line.
- This computer is online. The recipe reads 2 public job boards.

- **Read the empty screen.** Run `qa.py shot --run <run> discover-empty`. The snapshot has `- text "No scan yet"`, `- text "No jobs yet"` and `- button "Follow a company"`.
- **Try a link that is no job board.** Run `qa.py click --run <run> --role button --name "Follow a company"`, then `qa.py fill --run <run> --role textbox --name "Link to a company's job board" --value "https://example.com"` and `qa.py click --run <run> --role button --name "Follow"`. Run `qa.py wait --run <run> --line alert`. The snapshot has `- text "board_unknown"`.
- **Follow a Greenhouse board.** Run the same `fill` with `--value "https://job-boards.greenhouse.io/gitlab"`, and the same click on "Follow". Run `qa.py wait --run <run> --line 'button "Stop following GitLab"' --seconds 90`. The text beside it names Greenhouse, a count of jobs and the time.
- **Follow a Lever board.** Run the same 2 steps with `--value "https://jobs.lever.co/palantir"`, and wait for `button "Stop following palantir"`.
- **Read the list.** Run `qa.py click --run <run> --role button --name "Close"`, then `qa.py shot --run <run> discover-list`. The list "Jobs found" has jobs that name Greenhouse and jobs that name Lever.
- **Search.** Run `qa.py fill --run <run> --role searchbox --name "Search jobs" --value "engineer"`. Every row has the word in its title, company or place, and the count on "All" falls.
- **Open a job.** Copy the whole name of a job's button from the snapshot, and run `qa.py click --run <run> --role button --name "<name>"`. The snapshot has an `- article` line with the job's title, and the posting's text under it.
- **Trash it.** Run `qa.py click --run <run> --role button --name "Move to Trash"`, then `qa.py wait --run <run> --line 'button "Restore this job"'`. The row leaves the list, and "Trashed" counts 1.
- **Confirm the jobs are kept.** Run `qa.py quit --run <run>`, `qa.py launch --run <run>` and `qa.py shot --run <run> discover-kept`. The list has the same jobs, and "Trashed" still counts 1.

## Gotchas

- A board on the open web changes. A company that leaves its board shows "This job board is closed, or it does not exist." Pick another company.
- 2 jobs can share a whole name. The driver then refuses the click, so pick a job whose name is alone.
- The list shows jobs posted in the last 30 days until you remove that filter, so its count is lower than the board's.
- "Open posting" opens the system's browser. Do not drive it on a computer someone uses.
