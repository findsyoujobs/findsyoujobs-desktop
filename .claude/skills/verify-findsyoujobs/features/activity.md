# Activity

Activity lists everything that went out under the user's name: each form past its submit, and each invite and message on LinkedIn. Each line says who started it, when it went out, how it settled and what proves that. Nobody can take these acts back, so the app shows its proof for each one.

## Sub-features

- `activity-empty` says "Nothing has been sent" and offers "Open Applications" before the first act.
- `activity-lines` shows each act with who started it, when, how it settled and what proved it.
- `activity-open` opens the application of a form, or Referrals for an invite or a message.
- `activity-removed` keeps the act of an application that the user removed, as a line that opens nothing.
- `activity-filters` narrows the list by the kind of act and by how it settled.
- `activity-pages` shows 10 acts at a time, with the way to the others at the foot of the window.
- `activity-kept` shows the same acts after a quit and a new start.

## How to get to it (user POV)

- Choose "Activity" in the sidebar, under "My resume".

## Driving it with qa.py

These steps send nothing. They read invented acts.

Preconditions:

- A run whose app was launched 1 time, taken through [the short way](./onboarding.md#the-short-way-through), and then driven through the first step below.
- **Invented acts.** No recipe may press Submit or send an invite. After the first step, quit with `qa.py quit --run <run>` and run this with the run's folder. It turns every job board off. It adds 6 forms and 6 invites and messages, and its LinkedIn account is signed out, so the app opens no page of LinkedIn.

  ```sh
  python3 - <run> <<'PY'
  import sqlite3, sys, time
  db = sqlite3.connect(sys.argv[1] + "/data/findsyoujobs.sqlite")
  db.create_function("split_signs", 1, lambda text: None)
  now, minute = int(time.time() * 1000), 60_000
  def add(table, **row):
      db.execute(f"INSERT INTO {table} ({', '.join(row)}) VALUES ({', '.join('?' * len(row))})", tuple(row.values()))
  db.execute("UPDATE sources SET enabled = 0")
  db.execute("UPDATE people_account SET state = 'signed_out', state_since = ?, name = 'Asha Raman', read_at = ?", (now, now))
  forms = (
      ("Fake Robotics", "user", 1, "submitted", None, "", "page", "Thank you for applying to Fake Robotics."),
      ("Fake Pay", "app", 1, "submitted", None, "", "mail", "We received your application"),
      ("Fake Health", "agent", 1, "unconfirmed", "submit_unconfirmed", "", None, ""),
      ("Fake Cloud", "app", 1, "not_submitted", "submit_refused", "", "page", "This job is no longer accepting applications."),
      ("Fake Maps", "app", 0, "submitted", None, "", "user", ""),
      ("Fake Gone", "app", 1, "already_applied", None, "", "page", "You applied before."),
  )
  for at, (company, by, clicks, status, code, detail, source, evidence) in enumerate(forms):
      key, when = f"form-{at}", now - (at + 1) * 30 * minute
      add("jobs", id=key, canonical_url=f"https://jobs.example/{key}", title="Data engineer", company=company, source="greenhouse", origin="scan", ingested_at=now, feed_since=now)
      add("applications", id=key, job_id=key, stage="applied", origin="discovered", applied_at=when, removed_at=now if company == "Fake Gone" else None)
      add("application_events", id=key, application_id=key, kind="stage_change", from_stage="queued", to_stage="applied", made_by="app", created_at=when)
      add("operations", id=key, kind="apply", state="succeeded", requested_by=by, application_id=key, created_at=when - minute, started_at=when - minute, finished_at=when + minute)
      add("apply_runs", id=key, application_id=key, operation_id=key, status=status, code=code, detail=detail, source_url=f"https://jobs.example/{key}", evidence_from=source, evidence=evidence, clicks=clicks, started_at=when - minute, submitted_at=None if status == "not_submitted" else when, ended_at=when + minute)
      add("run_steps", run_id=key, kind="pressed" if clicks else "taken", at=when)
  add("referrals", application_id="form-0", wanted_at=now, searched_at=now)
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

- **Read the empty screen.** Run `qa.py click --run <run> --role button --name "Activity"` and `qa.py wait --run <run> --line 'heading "Nothing has been sent"'`. Run `qa.py shot --run <run> 1-empty`. Click "Open Applications". The heading is "Applications". Then quit, add the acts above and run `qa.py launch --run <run> --expect-alert`, because the signed-out account shows its banner.
- **Read the acts.** Click "Activity". Run `qa.py wait --run <run> --line 'text "1 to 10 of 11"'` and `qa.py shot --run <run> 2-acts`. The first line is "Submit" of "Fake Robotics · Data engineer", "You", "Sent" and "The page said: “Thank you for applying to Fake Robotics.”" "1 to 10 of 11", "Newer" and "Older" stand at the foot of the window, clear of Casey's button. "Fake Health" has "Casey", "Not confirmed" and "No receipt yet." No line names "Priya Fake", because the user stopped that ask before it went out.
- **Read the hint.** The snapshot has the hint of "Not confirmed": "The app never sends it twice."
- **Turn the page.** Click "Older". Run `qa.py wait --run <run> --line 'text "11 to 11 of 11"'`. Click "Newer".
- **Filter.** Run `qa.py select --run <run> --role combobox --name "Settled" --option "Not sent"`. The list has "Fake Cloud" and "Arun Fake". Then run `qa.py select --run <run> --role combobox --name "Action" --option "Message"`. The screen says "Nothing matches these filters." Run `qa.py shot --run <run> 3-no-match`. Click "Clear all".
- **Open an application.** Click the button "Submit Fake Pay · Data engineer". The application opens, and its history has the same proof. Click "Close", then "Activity".
- **Read a removed one.** The line of "Fake Gone" has no button.
- **Confirm it is kept.** Run `qa.py quit --run <run>` and `qa.py launch --run <run> --expect-alert`. Open Activity. The lines are the same.

## Gotchas

- "Activity" has no number in the sidebar. What needs the user stands at "Applications".
- A stopped ask, a form that never reached Submit and a test run are not in the list, because nothing went out.
- The turn from "Not confirmed" to "Sent" when a receipt arrives needs a mailbox. `ui/src/activity/Activity.test.tsx` covers the screen's part of it.
