# Mail

The app reads the mail that answers the user's applications. A receipt, a rejection, an interview, a coding test or an offer moves its application on the board, and the application shows the mail. The user connects a mailbox in Settings, or in step 6 of [onboarding](./onboarding.md), with a sign-in at Google or with an app password. The press that connects it lets the app read mail.

## Sub-features

- `mail-consent` says what the app reads, keeps and sends over the ways to connect a mailbox.
- `mail-google` opens Google's page in the user's browser and waits for the answer. The page in the browser then says how the sign-in ended.
- `mail-google-cancel` ends that wait, and `mail-google-no` says that the user did not let the app read the mail.
- `mail-google-ended` says that Google signed the app out, and offers a new sign-in.
- `mail-route` offers Google's sign-in for a Gmail address that the user types under "Other mailbox".
- `mail-connect` connects a mailbox with an address, a server, a port and an app password, and reads nothing before the user picks what it may read.
- `mail-refused` keeps the form when the server refuses the password, and names the reason and the code `mail_refused`.
- `mail-scope` lets the app read all mail, or 1 folder or label.
- `mail-move` moves an application when a mail answers it, and marks its card with "New mail" until the user opens it.
- `mail-in-application` shows "From your mail" in the application, and "Your mail" with the sender and the subject in its history.
- `mail-confirms` settles a form that no page confirmed. Until then the card says when the app last looked. It asks the user only to pick between mails that fit another application too, and 1 line over the board says when the app can't read the mailbox.
- `mail-next-step` shows "Coding test, due" with a date on a card.
- `mail-code` shows a code that an employer sent to finish an application.
- `mail-no-match` lists a mail that fits no application, and "Attach to an application" ties it to one.
- `mail-ignored` keeps nothing of a newsletter.
- `mail-off` stops the reading, and `mail-sign-out` forgets the password or the sign-in, and every mail.
- `mail-kept` shows the mailbox, the mails and the moves again after a quit and a new start.

## How to get to it (user POV)

- Choose "Settings" in the sidebar, then "Mailbox" in the list of sections, under "Your job search".
- Choose "Applications" and then a card to read the mails of 1 application.

## Driving it with qa.py

Preconditions:

- **The fake mail server.** It serves 1 mailbox on this computer, and follows the lines you write to it. Its password is invented.

  ```sh
  cargo build -p findsyoujobs-fake-mail --example serve
  box="$(mktemp -d)"
  mkfifo "$box/say"
  sleep 3600 > "$box/say" &
  ./target/debug/examples/serve "$box/authority" asha.raman.jobs@example.com abcdefghijklmnop < "$box/say" > "$box/port" &
  ```

  The file `$box/port` then holds its port, `<port>` below. `echo "deliver rejection" > "$box/say"` puts the mail `fixtures/mail/rejection.eml` in the inbox.
- **The app trusts the fake server.** Launch with `FINDSYOUJOBS_MAIL_AUTHORITY="$box/authority" qa.py launch`, and set the same variable at each later launch of the run. `qa.py doctor --run <run>` prints no `FAIL` line.
- **2 applications.** Log both as in [Applications](./applications.md), with the stage "Applied". The first has the title `Backend Engineer`, the company `Tideline Systems` and the link `https://job-boards.greenhouse.io/tideline/jobs/4410021`. The second has the title `Platform Engineer`, the company `Northwind` and the link `https://jobs.lever.co/northwind/6d1f0c52-7f0e-4b8e-9d7b-3f3b5a6c0d11`.

- **Read the consent.** Click "Settings", then "Mailbox". Run `qa.py wait --run <run> --line 'heading "Let the app read your job mail"'`. The page has "What it reads", "What it keeps", "What leaves this computer", "How to stop it" and "Which mailbox", over the buttons "Sign in with Google", "Sign in with Microsoft" and "Other mailbox". It has no field. Run `qa.py shot --run <run> 1-consent`.
- **Meet a refused password.** Click "Other mailbox". Fill "Email address" with `asha.raman.jobs@example.com`, "IMAP server" with `localhost` and "App password" with `wrong-password`. Run `qa.py fill --run <run> --role spinbutton --name "Port" --value "<port>"`. Click "Connect and check". Run `qa.py wait --run <run> --line alert`. The alert has `The mailbox did not connect` and `mail_refused`, and the fields keep their words. Run `qa.py shot --run <run> 2-refused`.
- **Connect.** Fill "App password" with `abcd efgh ijkl mnop`, as Gmail shows such a password. Click "Connect and check". Run `qa.py wait --run <run> --line 'text "Waiting for your pick"'`. "Check now" is disabled. Run `qa.py shot --run <run> 3-connected`.
- **Pick what it reads.** Deliver `rejection` first, as above. Run `qa.py click --run <run> --role radio --name "All mail"`, then `qa.py wait --run <run> --line 'text "Working"' --seconds 30`. The list "Mail the app kept" has "Your application to Tideline Systems" with "Rejection". Run `qa.py shot --run <run> 4-first-read`.
- **See the move.** Click "Applications". "Backend Engineer" is under "Rejected" with "New mail". Run `qa.py shot --run <run> 5-board`.
- **Open it.** Click its card. "From your mail" has the mail and "Moved to Rejected". The newest item of the history has "Mail from Tideline Systems" and "Your mail". Run `qa.py shot --run <run> 6-application`. Close it. The card has no "New mail".
- **Get a coding test and a newsletter.** Deliver `assessment` and `newsletter`. Open "Mailbox" and click "Check now". Run `qa.py wait --run <run> --line 'listitem "Northwind: your coding assessment' --seconds 30`. The list does not have the newsletter, "10 remote jobs, interview tips and a Tideline Systems story". Click "Applications". "Platform Engineer" is under "Interviewing" with "Coding test, due Dec 23". Run `qa.py shot --run <run> 7-coding-test`.
- **Get a mail that fits nothing.** Deliver `workday-receipt`, which names an employer the board does not have. Open "Mailbox" and click "Check now". The list shows it with "It fits no application." and the list "Attach to an application". Run `qa.py shot --run <run> 8-no-match`.
- **Check again.** Click "Check now" once more and wait for `text "Working"`. The list and both cards are the same.
- **Confirm it is kept.** Run `qa.py quit --run <run>` and launch again on the same run, with the same variable. The mailbox, the mails and both stages are the same. Run `qa.py shot --run <run> 9-after-restart`.
- **Turn it off.** Click "Turn off". The consent is back, and the mails stay in the list. Click "Let the app read my mail". The mailbox is still connected.
- **Sign out.** Click "Sign out". The 3 buttons are back, and the list is gone. Click "Applications". Both cards stay under their stages. Run `qa.py shot --run <run> 10-signed-out`.
- **Confirm the password left no copy.** Run `grep -rl "abcdefghijklmnop" <run>/data <run>/app.log`. It prints nothing.

### A form that no page confirmed

This part needs a new run with the fake mail server, as above. It opens no form and sends nothing, because it writes the end of 3 tries into the database.

1. Take [the short way through](./onboarding.md#the-short-way-through), quit the app, and run this with the run's folder. It turns every job board off. The table `sources` holds the companies' boards, and `boards_off` turns off the boards that the app searches in Chrome, such as Indeed. Then launch again on the same run, with the same variable.

   ```sh
   python3 - <run> <<'PY'
   import sqlite3, sys, time, tomllib
   db = sqlite3.connect(sys.argv[1] + "/data/findsyoujobs.sqlite")
   db.create_function("split_signs", 1, lambda text: None)
   db.execute("UPDATE sources SET enabled = 0")
   db.executemany("INSERT OR IGNORE INTO boards_off VALUES (?)", [(row["name"],) for row in tomllib.load(open("crates/sources/data/boards.toml", "rb"))["board"]])
   version = db.execute("SELECT version FROM resume").fetchone()[0]
   press = int(time.time() * 1000) - 1_800_000
   for id, title, company, page in [
       ("tide-1", "Backend Engineer", "Tideline Systems", "https://job-boards.greenhouse.io/tideline/jobs/4410021"),
       ("tide-2", "Backend Engineer", "Tideline Systems", "https://job-boards.greenhouse.io/tideline/jobs/4410022"),
       ("lumen-1", "Senior Data Engineer", "Lumen Health", "https://jobs.ashbyhq.com/lumenhealth/5b1c"),
   ]:
       db.execute("INSERT INTO jobs (id, canonical_url, title, company, location_text, workplace, description, search_text, posted_at, source, origin, ingested_at, feed_since, page_read_at)"
                  " VALUES (?1, ?2, ?3, ?4, 'Pune, India', 'onsite', ?5, ?3, ?6, 'greenhouse', 'scan', ?6, ?6, ?6)", (id, page, title, company, "We run payments on Kafka. " * 9, press))
       db.execute("INSERT INTO applications (id, job_id, stage, origin) VALUES (?1, ?1, 'queued', 'discovered')", (id,))
       db.execute("INSERT INTO application_events (id, application_id, kind, to_stage, made_by, created_at) VALUES (?1, ?1, 'started', 'queued', 'user', ?2)", (id, press))
       db.execute("INSERT INTO documents (id, application_id, operation_id, markdown, model, resume_markdown, resume_version, created_at) VALUES (?1, ?1, ?1, '# M', 'a-model', '# M', ?2, ?3)", (id, version, press))
       db.execute("INSERT INTO apply_runs (id, application_id, operation_id, document_id, status, code, source_url, final_url, clicks, started_at, submitted_at, ended_at)"
                  " VALUES (?1, ?1, ?1, ?1, 'unconfirmed', 'submit_unconfirmed', ?2, ?2, 1, ?3, ?3, ?3)", (id, page, press))
   db.commit()
   PY
   ```
2. Click "Applications: Needs you: 1". The line over the board says "Not confirmed: 3. The app can't read your mail for the receipts." Each of the 3 cards says "Not confirmed", in grey. Run `qa.py shot --run <run> confirm-1-no-mailbox`.
3. Click "Connect your mailbox". Settings opens on "Mailbox". Connect and pick "All mail", as above. Click "Applications". The line is gone, and so is "Needs you". Open the card of "Lumen Health". The form says "Not confirmed. No receipt yet. Last look:" with the time. Run `qa.py shot --run <run> confirm-2-last-look`, and click "Close".
4. Deliver `ashby-receipt` and `greenhouse-receipt`, and click "Check now" in "Mailbox". Click the button "Applications". "Senior Data Engineer" stands under "Applied". The 2 cards of "Tideline Systems" say "Which mail is it?" and "Pick the mail". Open 1 of them. Under "Which mail is about this application?" stands 1 button with "Thank you for applying to Tideline Systems". Run `qa.py shot --run <run> confirm-3-which-mail`.
5. Click that button. The form says "Sent. The employer has it." Click "Close". The card stands under "Applied", and the other one says "Not confirmed" again.
6. Run `echo refuse > "$box/say"`, and click "Check now" in "Mailbox". Wait for `alert`, and click "Applications: Needs you: 1". The line is back with "Sign in again". Run `qa.py shot --run <run> confirm-4-refused`.

### Sign in with Google

This part needs a new run. A program stands in for Google and for the user's browser, so nothing opens on this computer. It answers for the user, and it shows no page.

```sh
box="$(mktemp -d)"
mkfifo "$box/say"
sleep 3600 > "$box/say" &
FINDSYOUJOBS_QA_GOOGLE="$box/authority" cargo test -q -p findsyoujobs-mail --test stand_in < "$box/say" > "$box/said" &
```

`$box/said` then has a line with `google` and an address, and a line with `links` and an address. Launch with both, and set the same variables at each later launch of the run:

```sh
FINDSYOUJOBS_MAIL_AUTHORITY="$box/authority" FINDSYOUJOBS_GOOGLE="<google>" FINDSYOUJOBS_LINKS="<links>" qa.py launch
```

1. Open "Mailbox" and click "Sign in with Google". Wait for `heading "Waiting for Google"`. `$box/said` has a line that starts with `opened https://localhost`. Run `qa.py shot --run <run> google-1-waiting`.
2. Click "Cancel". The 3 buttons are back, and no alert shows.
3. Click "Sign in with Google" again, wait for the heading, and run `echo no > "$box/say"`. The alert has `The mailbox did not connect` and `mail_denied`. `$box/said` has the page of the browser, with `The mailbox did not connect` and the same reason. Run `qa.py shot --run <run> google-2-denied`.
4. Click "Sign in with Google" again, wait for the heading, and run `echo yes > "$box/say"`. Wait for `text "Waiting for your pick"`. The address is `asha.raman.jobs@gmail.com`. `$box/said` has `Your mailbox is connected`. Run `qa.py shot --run <run> google-3-connected`.
5. Run `echo "deliver rejection" > "$box/say"`. Click the radio "All mail", and wait for `listitem "Your application to Tideline Systems"`.
6. Run `echo end > "$box/say"`, which takes the access back at Google. Click "Check now", and wait up to 120 s for `alert`, because the first scan still runs. It has `Google signed the app out` and `mail_refused`. Run `qa.py shot --run <run> google-4-ended`.
7. Click "Sign in with Google", wait for the heading, and run `echo yes > "$box/say"`. Wait for `text "Working"`. The mail is still in the list.
8. Click "Sign out". The 3 buttons are back. Click "Other mailbox" and fill "Email address" with `asha@gmail.com`. The form has "Sign in with Google" and "Use an app password instead", and no field for a password. Run `qa.py shot --run <run> google-5-route`. Click "Use an app password instead", then fill "Email address" with `asha@outlook.com`. The form has "Sign in with Microsoft", and the field for a password is gone.
9. Run `echo refuse > "$box/say"`, which makes Google refuse the app itself. Click "Sign in with Google", wait for the heading, and run `echo yes > "$box/say"`. The alert has `The mail provider refused this copy of the app`, `invalid_client: The provided client secret is invalid.` and `mail_app_refused`. `$box/said` has the same sentence and the same words of Google. Run `qa.py shot --run <run> google-6-app-refused`.

## Gotchas

- Without `FINDSYOUJOBS_LINKS`, "Sign in with Google" opens the computer's own browser. Never press it then in a run on someone's computer. A build with no client id answers `mail_unregistered` and opens nothing.

- Never type a real address, server or password here.
- The variable `FINDSYOUJOBS_MAIL_AUTHORITY` works only in a test build, as `qa.py launch` makes. A release build ignores it.
- The app checks by itself every 10 minutes, so a mail can show before you click "Check now".
- The server on `localhost` stops after 1 hour, when the `sleep` ends. Start it again and use "Reconnect" with the new port.
- `qa.py` snapshots show what a password box holds. The picture shows dots.
- "How to make one" and "Open the link" open the computer's browser. Leave them out of a run on someone's computer, or set `FINDSYOUJOBS_LINKS`.
- macOS gives the password only to the binary that saved it, as in [AI models](./ai-models.md).
- These paths are not in this recipe: a sign-in at the real Google, a sign-in with Microsoft, which the app does not have yet, a model that sorts an unclear mail, a code that finishes an application, and a server that changes its numbers. `crates/core/tests/mail/` covers all but the first.
