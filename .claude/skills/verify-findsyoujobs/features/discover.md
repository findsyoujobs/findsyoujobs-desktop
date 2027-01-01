# Discover

Discover is the first screen. A user scans the 356 job boards that ship with the app and those of the companies they follow. They read the jobs that come back in a list beside the chosen job's posting.

## Sub-features

- `discover-first-scan` starts when onboarding ends, with no company followed. Casey counts the jobs over the list. It shows grey rows until the first jobs land, then lists the jobs of each board as that board is read.
- `discover-scan-failed` says why when a scan reached or read no board, and offers "Try again". With no job yet, it shows no `No jobs yet`.
- `discover-follow` adds a company by its name or by a link, says which company it is, and starts a scan.
- `discover-refused` keeps a name or a link the app does not know in the field and says what to paste.
- `discover-left-out` takes the jobs that miss a changed job search out of the list, and shows them under "Left out" with the part they miss.
- `discover-no-title` names a wanted title that no job has, and offers titles like it.
- `discover-scan` shows how many sources the scan has read and how many new jobs it has, then the time when it ends and how many sources it did not fully read.
- `discover-schedule` starts a scan by itself on the interval of Settings, Job search. The line under the title says when the last scan ended and when the next one starts.
- `discover-unread` opens the list of the sources that the scan did not fully read, each with its reason, from the line that counts them.
- `discover-cant-read` names the job boards that the app can't read yet, by country of the wanted places: 1 line for 1 country, and 1 row each for more.
- `discover-turn-off` turns a job board off and on in Settings, Job search. A scan leaves out each board that is off, its jobs stay in the list, and the switch stays after a restart.
- `discover-list` shows each job's title, company, place, date, board and pay. A job that names no place, or no country, says so.
- `discover-filter` narrows the list by words, age, workplace and stated pay, and the counts follow.
- `discover-hidden` counts the jobs that the filters hide, and "Show them" takes the filters off. No filter is on at first.
- `discover-detail` shows the posting's text for the chosen job.
- `discover-referrer` keeps who refers the user for 1 job, and says what a form that asks about it gets.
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

- **Finish onboarding.** Run `qa.py click --run <run> --role button --name Continue` and `qa.py shot --run <run> discover-scan-start`. The picture shows grey rows and `Scanning, 0 of 356 sources. Jobs found: 0`, or already the first jobs.
- **Watch the jobs arrive.** Run `qa.py snapshot --run <run>` until the status reads over 60 sources, then `qa.py shot --run <run> discover-scan-middle`. The list has jobs of more than 1 company, and each row names its company and no link.
- **Read the end of the scan.** Run `qa.py wait --run <run> --line 'text "Last scan: ' --seconds 900`, then `qa.py shot --run <run> discover-scan-end`. If a board did not answer, the snapshot has a button that starts with "Sources not fully read:".
- **See which boards.** Click that button by its whole name, wait for `heading "Sources not fully read"`, and run `qa.py shot --run <run> discover-unread`. Each row names a company, its kind of board and 1 reason. Click "Close".
- **Try a link that is no job board.** Run `qa.py click --run <run> --role button --name "Companies you follow"`, then `qa.py fill --run <run> --role textbox --name "A company's name, or a link to its job board" --value "https://example.com"` and `qa.py click --run <run> --role button --name "Follow"`. Run `qa.py wait --run <run> --line alert`. The alert says to paste the address of 1 of the company's job postings.
- **Follow a Greenhouse board that ships with the app.** Run the same `fill` with `--value "gitlab"`, and the same click on "Follow". The status reads "You follow GitLab now." Run `qa.py wait --run <run> --line 'button "Stop following GitLab"'`. A scan starts.
- **Follow a Lever board that does not ship with it.** Run the same 2 steps with `--value "https://jobs.lever.co/palantir"`, and wait for `button "Stop following jobs.lever.co/palantir"`. After the next scan the button reads "Stop following Palantir Technologies", the name on the board's own page. The text beside it names Lever, a count of jobs and the time.
- **Read the list.** Run `qa.py click --run <run> --role button --name "Close"`, then `qa.py shot --run <run> discover-list`. The list "Jobs found" has jobs that name Greenhouse and jobs that name Lever.
- **Search.** Run `qa.py fill --run <run> --role searchbox --name "Search jobs" --value "staff"`. Every row has the word in its title, company, place or posting. The count on "All" falls.
- **Hide jobs and show them.** Clear the search box. Run `qa.py click --run <run> --role button --name "Filters"`, then the same for "24 hours" and "Done". The snapshot has a text that starts with "Jobs your filters hide:", and that count plus the count on "All" is the count from before. Run `qa.py click --run <run> --role button --name "Jobs your filters hide: <n> Show them"`, with the count of the snapshot for `<n>`. The count on "All" is back.
- **Open the fold from the top.** Click the button that starts with `Posted more than 14 days ago:`. The line is gone, and the button "Show older jobs" has `[expanded]`.
- **Open a job.** Copy the whole name of a job's button from the snapshot, and run `qa.py click --run <run> --role button --name "<name>"`. The snapshot has an `- article` line with the job's title, and the posting's text under it.
- **Add a referrer.** Click "Add a referrer". Fill the text box "Name" with "Mira Fake" and "Email or phone" with "mira@", then click "Save". The dialog stays open and says "The referrer is not saved" with the reason. Fill "Email or phone" with "mira@example.com" and click "Save" again. The job says "Mira Fake refers you." and that a form that asks gets No. Click "Change", then the checkbox "They said I may use their name", then "Save". The line says that a form that asks gets this name. Run `qa.py shot --run <run> discover-referrer`. Click "Change", then "Remove". The button "Add a referrer" is back.
- **Trash it.** Run `qa.py click --run <run> --role button --name "Move to Trash"`, then `qa.py wait --run <run> --line 'button "Restore this job"'`. The row leaves the list, and "Trashed" counts 1.
- **Change the job search.** Click "Settings", then "Job search". Add the title "Accountant", remove the other titles, and click "Discover". The list is empty or has only accountants. The snapshot has a text that starts with "Your job search changed after this scan." and `button "Left out <count>"`. Click that button: each row says "Misses: Job titles". Bring the old titles back the same way, and every job is back.
- **Look for a title that no posting has.** In "Job search", add the title "Bakend Enginer", click "Discover" and "Scan now", and wait for the end. The snapshot has `text "No posting has the title “Bakend Enginer”."` and `button "Look for Backend Engineer instead"`.
- **Pick how often the app scans.** Click "Settings", then "Job search". The snapshot has the group "Look for new jobs" with `radio "Every day" [checked]`, and a text that starts with "Next scan:" and says what the last scan read. Click the radio "On app open". The snapshot has "The next scan starts when you open the app." Click "Discover". The line under the title names the last scan alone. Run `qa.py shot --run <run> discover-schedule-picked`.
- **See a scan start by itself.** Run `qa.py quit --run <run>` and `qa.py launch --run <run>`. With no click, the snapshot has a text that starts with "Scanning". Run `qa.py shot --run <run> discover-schedule-started`. In "Job search", pick "Every hour". After the scan, the line on Discover says `Last scan:` with the time of its end and `Next:` with a time 1 hour later. Each time of today has no date.
- **Turn job boards off.** Wait for the end of the scan, then click "Settings" and "Job search". The snapshot has a text that starts with "Sources" and says how many are on, such as "21 of 21 are on", and `button "Change the 21"`. Click that button, and wait for `dialog "Where the app looks"`. The snapshot has "10 of 10 are on" beside "Job boards", and a text that starts with "Last scan:". Copy the whole name of the switch of a board with "Every country" and of a board with a country, and click both. The names now end with "Off", or with "Off. Its 3 jobs stay in your list." for a board that has jobs in the list. The text says "8 of 10 are on". Run `qa.py shot --run <run> discover-turn-off-window`, and click "Close". The count that is on fell by 2.
- **Scan without them.** Click "Discover" and "Scan now", and wait for the end. The status counts 2 sources fewer than the scan before. Search the name of a company whose job came from a board that is off: the job is still in the list, and it is not closed.
- **Restart with them off.** Run `qa.py quit --run <run>` and `qa.py launch --run <run>`, and open the window again. The 2 switches are still off. Run `qa.py shot --run <run> discover-turn-off-kept`, and turn both on.
- **Read which boards the app can't read yet.** With 1 wanted place, such as Pune, Discover says "Job boards the app can't read yet (India): LinkedIn". Add the places "Berlin" and "London" in "Job search", and click "Discover". The snapshot has `list "Job boards the app can't read yet"` with 1 item for each country. Run `qa.py shot --run <run> discover-cant-read`. The window "Where the app looks" has the same boards at its foot, 1 row for each country.
- **Confirm the jobs are kept.** Run `qa.py quit --run <run>`, `qa.py launch --run <run>` and `qa.py shot --run <run> discover-kept`. The list has the same jobs, and "Trashed" still counts 1.

## Gotchas

- A board on the open web changes. A company that leaves its board shows "This job board is closed, or it does not exist." Pick another company.
- 2 jobs can share a whole name. The driver then refuses the click, so pick a job whose name is alone.
- The count on "All" holds the jobs in the fold "Show older jobs" too. The fold is closed at first, so the list draws fewer rows than the count.
- A followed company's line in the dialog changes only when the whole scan ends. Its jobs are in the list sooner, because its board is read first.
- The whole name of a switch in the window "Where the app looks" holds the line about its jobs, such as "Naukri India 80 jobs read, 3 in your list". A click on the switch changes that line. Take the name from a new snapshot each time.
- The app starts an overdue scan at each launch. Pick "Never" in Job search when a later step must not meet a scan, and "Every day" when you are done.
- No recipe waits for an interval to pass. `crates/core/tests/scan/schedule.rs` moves the clock.
- "Open posting" opens the system's browser. Do not drive it on a computer someone uses.
