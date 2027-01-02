# Activity

Activity has 2 tabs. Runs lists everything that the app did, such as scans, scores, forms and Casey's answers, with who started it, how long it took, what it cost and how it ended. Sends lists everything that went out under the user's name: each form past its submit, and each invite and message on LinkedIn. Nobody can take these acts back, so the app shows its proof for each one.

## Sub-features

- `activity-runs` shows each run, and 1 line for the scores of 1 request that ended the same way.
- `activity-runs-filters` narrows the runs by kind and by how they ended.
- `activity-empty` says "Nothing has been sent" and offers "Open Applications" before the first act.
- `activity-sends` shows each act with who started it, when, how it settled and what proved it.
- `activity-open` opens the application of a form, or Referrals for an invite or a message.
- `activity-removed` keeps the act of an application that the user removed, as a line that opens nothing.
- `activity-filters` narrows the list by the kind of act and by how it settled.
- `activity-pages` shows 10 acts at a time.
- `activity-kept` shows the same acts after a quit and a new start.

## How to get to it (user POV)

- Choose "Activity" in the sidebar, under "My resume". It opens on "Runs". Choose "Sends" for what went out.

## Driving it with qa.py

These steps send nothing. They read invented acts.

Preconditions:

- A run whose app was launched 1 time, taken through [the short way](./onboarding.md#the-short-way-through), and then driven through the first step below.
- **Invented acts.** No recipe may press Submit or send an invite. After the first step, quit with `qa.py quit --run <run>` and run this with the run's folder. It turns every job board off. The table `sources` holds the companies' boards, and `boards_off` turns off the boards that the app searches in Chrome, such as Indeed. It adds 6 forms, 1,815 scores of 1 request, 1 check of the mailbox, and 6 invites and messages, and its LinkedIn account is signed out, so the app opens no page of LinkedIn.

  ```sh
  python3 - <run> <<'PY'
  import sqlite3, sys, time, tomllib
  db = sqlite3.connect(sys.argv[1] + "/data/findsyoujobs.sqlite")
  db.create_function("split_signs", 1, lambda text: None)
  now, minute = int(time.time() * 1000), 60_000
  def add(table, **row):
      db.execute(f"INSERT INTO {table} ({', '.join(row)}) VALUES ({', '.join('?' * len(row))})", tuple(row.values()))
  db.execute("UPDATE sources SET enabled = 0")
  db.executemany("INSERT OR IGNORE INTO boards_off VALUES (?)", [(row["name"],) for row in tomllib.load(open("crates/sources/data/boards.toml", "rb"))["board"]])
  db.execute("UPDATE people_account SET state = 'signed_out', state_since = ?, name = 'Asha Raman', read_at = ?", (now, now))
  forms = (
      ("Fake Robotics", "user", 1, "submitted", None, "", "page", "Thank you for applying to Fake Robotics."),
      ("Fake Pay", "app", 1, "submitted", None, "", "mail", "We received your application"),
      ("Fake Health", "agent", 1, "unconfirmed", "submit_unconfirmed", "", None, ""),
      ("Fake Cloud", "app", 1, "not_submitted", "submit_refused", "This job is no longer accepting applications.", "page", ""),
      ("Fake Maps", "app", 0, "submitted", None, "", "user", ""),
      ("Fake Gone", "app", 1, "already_applied", None, "", "page", "You applied before."),
  )
  for at, (company, by, clicks, status, code, detail, source, evidence) in enumerate(forms):
      key, when = f"form-{at}", now - (at + 1) * 30 * minute
      add("jobs", id=key, canonical_url=f"https://jobs.example/{key}", title="Data engineer", company=company, source="greenhouse", origin="scan", ingested_at=now, feed_since=now)
      add("applications", id=key, job_id=key, stage="applied", origin="discovered", applied_at=when, removed_at=now if company == "Fake Gone" else None)
      add("application_events", id=key, application_id=key, kind="stage_change", from_stage="queued", to_stage="applied", made_by="app", created_at=when)
      add("operations", id=key, kind="apply", state="succeeded", requested_by=by, application_id=key, created_at=when - minute, started_at=when - minute, finished_at=when + minute)
      add("apply_runs", id=key, application_id=key, operation_id=key, status=status, code=code, detail=detail, source_url=f"https://jobs.example/{key}", evidence_from=source, evidence=evidence, clicks=clicks, started_at=when - minute, submitted_at=when, ended_at=when + minute)
  add("referrals", application_id="form-0", wanted_at=now, searched_at=now)
  for at in range(1815):
      add("operations", id=f"score-{at}", kind="score", state="succeeded" if at < 245 else "cancelled", requested_by="app", job_id="form-0", batch_id="a-request", created_at=now - 400 * minute + at, started_at=now - 400 * minute + at if at < 245 else None, finished_at=now - 390 * minute)
      if at < 245:
          add("llm_calls", id=f"score-{at}", operation_id=f"score-{at}", kind="score", provider="anthropic", model="claude-haiku-5-5", state="ok", cost_usd=0.003, cost_source="price_list", created_at=now)
  add("operations", id="a-check", kind="mail_check", state="failed", requested_by="schedule", error_code="mail_refused", created_at=now - 20 * minute, started_at=now - 20 * minute, finished_at=now - 19 * minute)
  asks = (
      ("Rhea Fake", "invite", "Hi Rhea, I would like to get a referral.", "sent", None),
      ("Dev Fake", "invite", "", "sent", None),
      ("Mira Fake", "message", "Hi Mira, thank you for the connection.", "sent", None),
      ("Arun Fake", "invite", "", "not_sent", "already_connected"),
      ("Jonas Fake", "invite", "", "unconfirmed", None),
      ("Priya Fake", "invite", "", "cancelled", "stopped"),
  )
  for at, (name, kind, text, state, why) in enumerate(asks):
      key, when = f"ask-{at}", now - (at + 1) * 50 * minute
      add("contacts", id=key, handle=f"fake-{at}", name=name, headline="Staff engineer", place="Pune", degree=2, found_at=now)
      add("referral_people", application_id="form-0", contact_id=key, role="peer", is_invited=1, found_at=now)
      add("referral_asks", id=key, application_id="form-0", contact_id=key, kind=kind, text=text, state=state, why=why, reads=3 if state == "unconfirmed" else 1, created_at=when, due_at=when, sent_at=None if state == "cancelled" else when, settled_at=when + minute)
  db.commit()
  PY
  ```

- **Read the empty screen.** Run `qa.py click --run <run> --role button --name "Activity"`, click "Sends" and run `qa.py wait --run <run> --line 'heading "Nothing has been sent"'`. Run `qa.py shot --run <run> 1-empty`. Click "Open Applications". The heading is "Applications". Then quit, add the acts above and run `qa.py launch --run <run> --expect-alert`, because the signed-out account shows its banner.
- **Read the runs.** Click "Activity". Run `qa.py wait --run <run> --line 'columnheader "Score jobs Jobs: 1,570"'` and `qa.py shot --run <run> 2-runs`. That line has no cost and ends with "Stopped". "Check the mailbox" has "A schedule", "Failed" and "The mail server refused the address or the app password." The form of "Fake Health" has "Casey" and "Not confirmed". Click "Older". The other line of the same request is "Jobs: 245" with "$0.74" and "Done".
- **Filter the runs.** Run `qa.py select --run <run> --role combobox --name "Kind" --option "Applications"`. The list has the 6 forms, and the tab "Runs" has no number. Run `qa.py select --run <run> --role combobox --name "How it ended" --option "Did not finish"`. The list has "Fake Health" and "Fake Cloud". Run `qa.py shot --run <run> 3-runs-filtered`.
- **Read the acts.** Click "Sends". Run `qa.py wait --run <run> --line 'text "1 to 10 of 11"'` and `qa.py shot --run <run> 4-acts`. The first line is "Submit" of "Fake Robotics · Data engineer", "You", "Sent" and "The page said: “Thank you for applying to Fake Robotics.”" "Fake Health" has "Casey", "Not confirmed" and "No receipt yet." No line names "Priya Fake", because the user stopped that ask before it went out.
- **Read the hint.** The snapshot has the hint of "Not confirmed": "The app never sends it twice."
- **Turn the page.** Click "Older". Run `qa.py wait --run <run> --line 'text "11 to 11 of 11"'`. Click "Newer".
- **Filter.** Run `qa.py select --run <run> --role combobox --name "Settled" --option "Not sent"`. The list has "Fake Cloud", "Fake Gone" and "Arun Fake". Then run `qa.py select --run <run> --role combobox --name "Action" --option "Message"`. The screen says "Nothing matches these filters." Run `qa.py shot --run <run> 5-no-match`. Click "Clear all".
- **Open an application.** Click the button "Submit Fake Pay · Data engineer". The application opens, and its history has the same proof. Click "Close", then "Activity" and "Sends".
- **Read a removed one.** `qa.py click --run <run> --role button --name "Submit Fake Gone · Data engineer"` finds no such button.
- **Confirm it is kept.** Run `qa.py quit --run <run>` and `qa.py launch --run <run> --expect-alert`. Open Activity. The lines of both tabs are the same.

## Gotchas

- A snapshot names a row by its header and leaves out the button inside it. A click on the button by the same name works.
- "Activity" has no number in the sidebar. What needs the user stands at "Applications".
- A stopped ask, a form that never reached Submit and a test run are not in Sends, because nothing went out. Runs has the forms and the test runs.
- The turn from "Not confirmed" to "Sent" when a receipt arrives needs a mailbox. `ui/src/activity/Sends.test.tsx` covers the screen's part of it.
