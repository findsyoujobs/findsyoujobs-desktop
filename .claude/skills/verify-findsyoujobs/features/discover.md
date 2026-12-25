# Discover

Discover is the first screen. A user scans the 356 job boards that ship with the app and those of the companies they follow. They read the jobs that come back in a list beside the chosen job's posting.

## Sub-features

- `discover-first-scan` starts when onboarding ends, with no company followed. Casey counts the jobs over the list. It shows grey rows until the first jobs land, then lists the jobs of each board as that board is read.
- `discover-scan-failed` says why when a scan reached or read no board, and offers "Try again". With no job yet, it shows no `No jobs yet`.
- `discover-follow` adds a company by its board's link and starts a scan.
- `discover-refused` keeps a link the app can't read in the field and says why.
- `discover-scan` shows how many sources the scan has read and how many new jobs it has, then the time when it ends and how many sources it did not fully read.
- `discover-unread` opens the list of the sources that the scan did not fully read, each with its reason, from the line that counts them.
- `discover-list` shows each job's title, company, place, date, board and pay.
- `discover-filter` narrows the list by words, age, workplace and stated pay, and the counts follow.
- `discover-hidden` counts the jobs that the filters hide, and "Show them" takes the filters off. No filter is on at first.
- `discover-detail` shows the posting's text for the chosen job.
- `discover-closed` moves a job that its board took down to the "Closed" tab after the next scan. No recipe drives it, since it needs a board to drop a job. `crates/core/tests/scan.rs` covers it.
- `discover-trash` moves a job to the Trash and brings it back.
- `discover-kept` shows the same jobs after a quit and a new start.

## How to get to it (user POV)

- Start the app, or choose the button "Discover" in the sidebar.

## Driving it with qa.py

Preconditions:

- A fresh launch and [the short way through](./onboarding.md#the-short-way-through), up to its last click, so no company is followed and the language is English.
- `qa.py doctor --run <run>` prints no `FAIL` line.
- This computer is online. Each scan of the recipe reads over 356 public job boards and takes 4 to 8 minutes.

- **Finish onboarding.** Run `qa.py click --run <run> --role button --name "Find jobs"` and `qa.py shot --run <run> discover-scan-start`. The picture shows grey rows and `Scanning, 0 of 356 sources. New jobs: 0`, or already the first jobs.
- **Watch the jobs arrive.** Run `qa.py snapshot --run <run>` until the status reads over 60 sources, then `qa.py shot --run <run> discover-scan-middle`. The list has jobs of more than 1 company, and each row names its company and no link.
- **Read the end of the scan.** Run `qa.py wait --run <run> --line 'text "Updated' --seconds 900`, then `qa.py shot --run <run> discover-scan-end`. If a board did not answer, the snapshot has a button that starts with "Sources not fully read:".
- **See which boards.** Click that button by its whole name, wait for `heading "Sources not fully read"`, and run `qa.py shot --run <run> discover-unread`. Each row names a company, its kind of board and 1 reason. Click "Close".
- **Try a link that is no job board.** Run `qa.py click --run <run> --role button --name "Companies you follow"`, then `qa.py fill --run <run> --role textbox --name "Link to a company's job board" --value "https://example.com"` and `qa.py click --run <run> --role button --name "Follow"`. Run `qa.py wait --run <run> --line alert`. The snapshot has `- text "board_unknown"`.
- **Follow a Greenhouse board that ships with the app.** Run the same `fill` with `--value "https://job-boards.greenhouse.io/gitlab"`, and the same click on "Follow". Run `qa.py wait --run <run> --line 'button "Stop following GitLab"'`. A scan starts.
- **Follow a Lever board that does not ship with it.** Run the same 2 steps with `--value "https://jobs.lever.co/palantir"`, and wait for `button "Stop following jobs.lever.co/palantir"`. After the next scan the button reads "Stop following Palantir Technologies", the name on the board's own page. The text beside it names Lever, a count of jobs and the time.
- **Read the list.** Run `qa.py click --run <run> --role button --name "Close"`, then `qa.py shot --run <run> discover-list`. The list "Jobs found" has jobs that name Greenhouse and jobs that name Lever.
- **Search.** Run `qa.py fill --run <run> --role searchbox --name "Search jobs" --value "staff"`. Every row has the word in its title, company or place, and the count on "All" falls.
- **Hide jobs and show them.** Clear the search box. Run `qa.py click --run <run> --role button --name "Filters"`, then the same for "24 hours" and "Done". The snapshot has a text that starts with "Jobs your filters hide:", and that count plus the count on "All" is the count from before. Run `qa.py click --run <run> --role button --name "Jobs your filters hide: <n> Show them"`, with the count of the snapshot for `<n>`. The count on "All" is back.
- **Open the fold from the top.** Click the button that starts with `Posted more than 14 days ago:`. The line is gone, and the button "Show older jobs" has `[expanded]`.
- **Open a job.** Copy the whole name of a job's button from the snapshot, and run `qa.py click --run <run> --role button --name "<name>"`. The snapshot has an `- article` line with the job's title, and the posting's text under it.
- **Trash it.** Run `qa.py click --run <run> --role button --name "Move to Trash"`, then `qa.py wait --run <run> --line 'button "Restore this job"'`. The row leaves the list, and "Trashed" counts 1.
- **Confirm the jobs are kept.** Run `qa.py quit --run <run>`, `qa.py launch --run <run>` and `qa.py shot --run <run> discover-kept`. The list has the same jobs, and "Trashed" still counts 1.

## Gotchas

- A board on the open web changes. A company that leaves its board shows "This job board is closed, or it does not exist." Pick another company.
- 2 jobs can share a whole name. The driver then refuses the click, so pick a job whose name is alone.
- The count on "All" holds the jobs in the fold "Show older jobs" too. The fold is closed at first, so the list draws fewer rows than the count.
- A followed company's line in the dialog changes only when the whole scan ends. Its jobs are in the list sooner, because its board is read first.
- "Open posting" opens the system's browser. Do not drive it on a computer someone uses.
