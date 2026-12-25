# Mail

The app reads the mail that answers the user's applications. A receipt, a rejection, an interview, a coding test or an offer moves its application on the board, and the application shows the mail. The user turns this on in Settings, connects a mailbox with an app password, and picks what the app may read.

## Sub-features

- `mail-consent` says what the app reads, keeps and sends before it asks for a password.
- `mail-connect` connects a mailbox with an address, a server, a port and an app password, and reads nothing before the user picks what it may read.
- `mail-refused` keeps the form when the server refuses the password, and names the reason and the code `mail_refused`.
- `mail-scope` lets the app read all mail, or 1 folder or label.
- `mail-move` moves an application when a mail answers it, and marks its card with "New mail" until the user opens it.
- `mail-in-application` shows "From your mail" in the application, and "Your mail" with the sender and the subject in its history.
- `mail-next-step` shows "Coding test, due" with a date on a card.
- `mail-code` shows a code that an employer sent to finish an application.
- `mail-no-match` lists a mail that fits no application, and "Attach to an application" ties it to one.
- `mail-ignored` keeps nothing of a newsletter.
- `mail-off` stops the reading, and `mail-disconnect` forgets the password and every mail.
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

- **Read the consent.** Click "Settings", then "Mailbox". Run `qa.py wait --run <run> --line 'heading "Let the app read your job mail"'`. The page has "What it reads", "What it keeps", "What leaves this computer", "How to stop it" and "Which mailbox", and no field. Run `qa.py shot --run <run> 1-consent`.
- **Meet a refused password.** Run `qa.py click --run <run> --role button --name "Let the app read my mail"`. Fill "Email address" with `asha.raman.jobs@example.com`, "IMAP server" with `localhost` and "App password" with `wrong-password`. Run `qa.py fill --run <run> --role spinbutton --name "Port" --value "<port>"`. Click "Connect and check". Run `qa.py wait --run <run> --line alert`. The alert has `The mailbox did not connect` and `mail_refused`, and the fields keep their words. Run `qa.py shot --run <run> 2-refused`.
- **Connect.** Fill "App password" with `abcd efgh ijkl mnop`, as Gmail shows such a password. Click "Connect and check". Run `qa.py wait --run <run> --line 'text "Waiting for your pick"'`. "Check now" is disabled. Run `qa.py shot --run <run> 3-connected`.
- **Pick what it reads.** Deliver `rejection` first, as above. Run `qa.py click --run <run> --role radio --name "All mail"`, then `qa.py wait --run <run> --line 'text "Working"' --seconds 30`. The list "Mail the app kept" has "Your application to Tideline Systems" with "Rejection". Run `qa.py shot --run <run> 4-first-read`.
- **See the move.** Click "Applications", then the switch "Hide rejected". "Backend Engineer" is under "Rejected" with "New mail". Run `qa.py shot --run <run> 5-board`.
- **Open it.** Click its card. "From your mail" has the mail and "Moved to Rejected". The newest item of the history has "Mail from Tideline Systems" and "Your mail". Run `qa.py shot --run <run> 6-application`. Close it. The card has no "New mail".
- **Get a coding test and a newsletter.** Deliver `assessment` and `newsletter`. Open "Mailbox" and click "Check now". Run `qa.py wait --run <run> --line 'listitem "Northwind: your coding assessment' --seconds 30`. The list does not have the newsletter, "10 remote jobs, interview tips and a Tideline Systems story". Click "Applications". "Platform Engineer" is under "Interviewing" with "Coding test, due Dec 23". Run `qa.py shot --run <run> 7-coding-test`.
- **Get a mail that fits nothing.** Deliver `workday-receipt`, which names an employer the board does not have. Open "Mailbox" and click "Check now". The list shows it with "It fits no application." and the list "Attach to an application". Run `qa.py shot --run <run> 8-no-match`.
- **Check again.** Click "Check now" once more and wait for `text "Working"`. The list and both cards are the same.
- **Confirm it is kept.** Run `qa.py quit --run <run>` and launch again on the same run, with the same variable. The mailbox, the mails and both stages are the same. Run `qa.py shot --run <run> 9-after-restart`.
- **Turn it off.** Click "Turn off". The consent is back, and the mails stay in the list. Click "Let the app read my mail". The mailbox is still connected.
- **Disconnect.** Click "Disconnect". The form is back and empty, and the list is gone. Click "Applications". Both cards stay under their stages. Run `qa.py shot --run <run> 10-disconnected`.
- **Confirm the password left no copy.** Run `grep -rl "abcdefghijklmnop" <run>/data <run>/app.log`. It prints nothing.

## Gotchas

- Never type a real address, server or password here.
- The variable `FINDSYOUJOBS_MAIL_AUTHORITY` works only in a test build, as `qa.py launch` makes. A release build ignores it.
- The app checks by itself every 10 minutes, so a mail can show before you click "Check now".
- The server on `localhost` stops after 1 hour, when the `sleep` ends. Start it again and use "Reconnect" with the new port.
- `qa.py` snapshots show what a password box holds. The picture shows dots.
- "How to make one for Gmail" and "Open the link" open the computer's browser. Leave them out of a run on someone's computer.
- macOS gives the password only to the binary that saved it, as in [AI models](./ai-models.md).
- These paths are not in this recipe: a sign-in with Google or Microsoft, which the app does not have yet, a model that sorts an unclear mail, a mail that fits 2 applications, a code that finishes an application, and a server that changes its numbers. `crates/core/tests/mail/` covers all but the first.
