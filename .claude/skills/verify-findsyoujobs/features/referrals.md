# Referrals

Referrals lists the people at each company who can refer the user, and every ask that the app sends them on LinkedIn. The user signs in to LinkedIn inside the app. "Apply with referral" on a job starts the asks, and the application goes out when somebody answers or the wait ends.

## Sub-features

- `referrals-off` says "LinkedIn is not connected", what the app does with it, what it never does, and the risk to the account.
- `referrals-sign-in` opens LinkedIn's own page inside the app, for the user's hands only.
- `referrals-people` lists the people of each job, why the app picked each one, and how far the ask is.
- `referrals-asks` lists the asks with the words that went out and the next step.
- `referrals-ask` opens 1 ask with its exact words and what happened.
- `referrals-stop` stops an ask that did not go out. "Never ask this person again" keeps the person out for good.
- `referrals-which` asks which company on LinkedIn an employer is, if more than 1 can be it, and keeps the answer.
- `referrals-wait` says when each application goes out, and "Apply now" sends it at once.
- `referrals-limits` counts the notes, the invites and the messages against the app's own limits.
- `referrals-held` pauses every ask when LinkedIn signs the user out, wants a check, or limits the account. A banner on every screen says what to do.
- `referrals-settings` sets how many people the app asks, how long it waits, what the invite says and how near the limits it goes.
- `referrals-own-limits` takes a number of the user's own in place of a limit that the app estimates.
- `referrals-kept` shows the same people, asks and settings after a quit and a new start.

## How to get to it (user POV)

- Choose the button "Referrals" in the sidebar.
- Choose "Settings", then "Referrals", for the account and the choices.
- Choose "Apply with referral" on a job in Discover. It shows once an account is connected.

## Driving it with qa.py

These steps sign in to nothing and send nothing. The steps that need the user's own account are in [On a signed-in account](#on-a-signed-in-account).

Preconditions:

- A run whose app was launched 1 time, taken through [the short way](./onboarding.md#the-short-way-through), and then driven through the first 2 steps below.
- **Invented people.** No screen adds a person, because the app finds them on LinkedIn. After the second step, quit with `qa.py quit --run <run>` and run this with the run's folder. It turns every job board off, and it adds 2 jobs with invented people. The table `sources` holds the companies' boards, and `boards_off` turns off the boards that the app searches in Chrome, such as Indeed. Its account is signed out, so the app opens no page of LinkedIn and sends nothing.

  ```sh
  python3 - <run> <<'PY'
  import json, sqlite3, sys, time, tomllib
  db = sqlite3.connect(sys.argv[1] + "/data/findsyoujobs.sqlite")
  db.create_function("split_signs", 1, lambda text: None)
  now, hour = int(time.time() * 1000), 3_600_000
  def add(table, **row):
      db.execute(f"INSERT INTO {table} ({', '.join(row)}) VALUES ({', '.join('?' * len(row))})", tuple(row.values()))
  db.execute("UPDATE sources SET enabled = 0")
  db.executemany("INSERT OR IGNORE INTO boards_off VALUES (?)", [(row["name"],) for row in tomllib.load(open("crates/sources/data/boards.toml", "rb"))["board"]])
  db.execute("UPDATE people_account SET state = 'signed_out', state_since = ?, name = 'Asha Raman', read_at = ?", (now, now - 2 * hour))
  for key, title, company in (("one", "Data engineer", "Fake Robotics"), ("two", "Backend engineer", "Fake Pay")):
      add("jobs", id=key, canonical_url=f"https://jobs.example/{key}", title=title, company=company, location_text="Pune, India", workplace="onsite",
          description="We run payments on Kafka. " * 9, search_text=title, posted_at=now, source="greenhouse", origin="scan", ingested_at=now, feed_since=now, page_read_at=now)
      add("applications", id=key, job_id=key, stage="seeking_referral", origin="discovered")
      add("referrals", application_id=key, wanted_at=now, searched_at=now if key == "one" else None, experience="payments on Kafka", employer="Acme", detail="Moved 40 services to Kafka")
  for key, name, degree, invited in (("rhea", "Rhea Fake", 2, 1), ("dev", "Dev Fake", 2, 1), ("ada", "Ada Fake", 3, 0)):
      add("contacts", id=key, handle=f"fake-{key}", name=name, headline="Staff engineer, payments", place="Pune", degree=degree, found_at=now)
      add("referral_people", application_id="one", contact_id=key, role="peer", is_invited=invited, found_at=now)
  note = "Hi Rhea, I would like to get a referral for the role of Data engineer at Fake Robotics."
  add("referral_asks", id="rhea", application_id="one", contact_id="rhea", kind="invite", text=note, state="queued", created_at=now, due_at=now + hour)
  add("referral_asks", id="dev", application_id="one", contact_id="dev", kind="invite", text="", state="sent", created_at=now - 9 * hour, due_at=now - 9 * hour, sent_at=now - 9 * hour, settled_at=now - 9 * hour)
  add("people_spends", id="dev", meter="invites", ask_id="dev", spent_at=now - 9 * hour)
  companies = [{"handle": f"fake-pay-{at}", "name": "Fake Pay", "about": about} for at, about in enumerate(("Financial services, Pune", "Payroll software, Berlin"))]
  add("people_employers", key="name:fake pay", companies=json.dumps(companies))
  db.commit()
  PY
  ```
- `qa.py doctor --run <run>` prints no `FAIL` line before the first step. After the next launch the banner is an alert, so launch with `--expect-alert`.

"Click" means `qa.py click --run <run> --role button --name "<name>"`.

- **Read the screen with no account.** Click "Referrals". The snapshot has `- heading "LinkedIn is not connected"`, the lists "What the app does with it" and "What it never does", and `- button "Connect LinkedIn"`.
- **Open the sign-in and leave it.** Click "Connect LinkedIn", then run `qa.py wait --run <run> --line 'text "https://www.linkedin.com' --seconds 60` and `qa.py shot --run <run> referrals-sign-in`. The dialog "Sign in to LinkedIn" shows LinkedIn's own page and its address. Type nothing there. Click "Cancel", then run `qa.py wait --run <run> --line dialog --gone`. The screen says "LinkedIn is not connected" again. Now quit, add the invented people, and run `qa.py launch --run <run> --expect-alert`.
- **Read the banner.** The first screen has an alert that starts with "LinkedIn signed you out", with "Sign in to LinkedIn" and "Show details". Click "Show details". Referrals opens, and its banner has no "Show details".
- **Read the people.** The group "Data engineer, Fake Robotics" has a table with Rhea Fake, Dev Fake and Ada Fake. Rhea is "Paused", Dev is "Invite sent", and Ada is "Found". The pill of the group starts with "Applies".
- **Answer which company it is.** The group "Backend engineer, Fake Pay" has the heading "Which company is Fake Pay on LinkedIn?" and 3 buttons. Run `qa.py shot --run <run> referrals-which`. The picture has a 1 beside the sidebar's "Referrals". Click the button of "Financial services, Pune" with its whole name from the snapshot. The heading is gone, and the next picture has no number beside "Referrals".
- **Read an ask.** Click "Read the note, Rhea Fake". The dialog "Referral ask" has the words of the note under "The exact words that will go out". Click "Close".
- **Stop an ask.** Pick the radio button "Asks", then click "Stop this ask, Rhea Fake". Rhea's next step says "You stopped this ask." The app then queues an ask to Ada Fake, the next person of the job, and it is "Paused" too.
- **Keep a person out.** Click "Read the invite, Dev Fake", then "Never ask this person again", then "Close". Click "More: archived people, people you never want asked". Dev Fake stands under "People you never want asked". Click "Close".
- **Read the wait.** Pick "People", then run `qa.py click --run <run> --role button --name "Apply now" --first`, because each group has a button of that name. The first is in the group "Data engineer, Fake Robotics". The box says "Apply now sends the application at once. Nothing sent can be taken back." Click "Keep waiting". Never click the second "Apply now", because it sends the application.
- **Change a choice.** Click "Where these limits come from". Settings opens on Referrals. Run `qa.py select --run <run> --role combobox --name "People per job" --option "3"`.
- **Set a limit by hand.** Run `qa.py fill --run <run> --role spinbutton --name "Invites in 1 day" --value 5`, then `qa.py press --run <run> --key Enter`. The line below the field says "Your own number. Empty the field, and the app's estimate counts again." Run `qa.py shot --run <run> referrals-own-limits`. Go to "Referrals": the strip says "1 of 5 today" beside "Invites".
- **Confirm it is kept.** Quit, and launch with `--expect-alert`. Referrals shows the same people and the stopped ask, and Fake Pay has no question. "People per job" is 3, and "Invites in 1 day" is 5.

### On a signed-in account

Only the user of a LinkedIn account takes these steps, because each one works on their own account.

1. Click "Connect LinkedIn" and sign in on the page inside the app. The dialog says "Signed in.", and Settings, Referrals says "Connected as" with the name.
2. Click "Read replies". The strip says "replies read" with the time.
3. Click "Apply with referral" on a job. The app finds people at the company and queues the asks. Each ask goes out by itself, so stop them in "Asks" within some minutes if nothing may go out.

## Gotchas

- "Apply with referral" sends real invites once an account is connected. A build for a proof without a send sets no account, or uses the seed above.
- 2 navigations have a button "Referrals" while Settings is open. Go to another screen first, then click "Referrals".
- A sent invite can't be taken back in the app. "Withdraw it in LinkedIn" opens LinkedIn's own list in the computer's browser.
- The number beside "Referrals" in the sidebar is in no snapshot. Read it in the picture.
- "Years there" says "Not known" for everybody, because the app opens no page to look at a person.
