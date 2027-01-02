# Mail

The app reads the mail that answers the user's applications. A receipt, a rejection, an interview, a coding test or an offer moves its application on the board, and the application shows the mail. The user connects a mailbox in Settings, or in step 6 of [onboarding](./onboarding.md), with a sign-in at Google or Microsoft, or with an app password. The press that connects it lets the app read mail.

## Sub-features

- `mail-consent` says what the app reads, keeps and sends over the ways to connect a mailbox.
- `mail-google` opens Google's page in the user's browser and waits for the answer. The page in the browser then says how the sign-in ended.
- `mail-google-cancel` ends that wait, and `mail-google-no` says that the user did not let the app read the mail.
- `mail-google-ended` says that Google signed the app out, and offers a new sign-in.
- `mail-microsoft` does the same at Microsoft. It also says when an employer has to allow the app first, and when an account has no mailbox.
- `mail-route` offers the sign-in of Google or Microsoft for an address there that the user types under "Other mailbox".
- `mail-connect` connects a mailbox with an address, a server, a port and an app password, and reads nothing before the user picks what it may read.
- `mail-refused` keeps the form when the server refuses the password, and names the reason and the code `mail_refused`.
- `mail-scope` lets the app read all mail, or 1 folder or label.
- `mail-move` moves an application when a mail answers it, and marks its card with "New mail" until the user opens it.
- `mail-in-application` shows "From your mail" in the application, and "Your mail" with the sender and the subject in its history.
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

  The file `$box/port` then holds its port, `<port>` below. `echo "deliver rejection" > "$box/say"` puts the mail `fixtures/mail/rejection.eml` in the inbox. `echo "folder Work" > "$box/say"` adds an empty folder.
- **The app trusts the fake server.** Launch with `FINDSYOUJOBS_MAIL_AUTHORITY="$box/authority" qa.py launch`, and set the same variable at each later launch of the run. `qa.py doctor --run <run>` prints no `FAIL` line.
- **2 applications.** Log both as in [Applications](./applications.md), with the stage "Applied". The first has the title `Backend Engineer`, the company `Tideline Systems` and the link `https://job-boards.greenhouse.io/tideline/jobs/4410021`. The second has the title `Platform Engineer`, the company `Northwind` and the link `https://jobs.lever.co/northwind/6d1f0c52-7f0e-4b8e-9d7b-3f3b5a6c0d11`.

- **Read the consent.** Click "Settings", then "Mailbox". Run `qa.py wait --run <run> --line 'heading "Let the app read your job mail"'`. The page has "What it reads", "What it keeps", "What leaves this computer" and "Which mailbox", over the buttons "Sign in with Google", "Sign in with Microsoft" and "Other mailbox". It has no field. Run `qa.py shot --run <run> 1-consent`.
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

### Sign in with Microsoft

This part needs a new run too. Start the same program with `FINDSYOUJOBS_QA_MICROSOFT` in place of `FINDSYOUJOBS_QA_GOOGLE`. `$box/said` then has a line with `microsoft` and an address. Launch with it:

```sh
FINDSYOUJOBS_MAIL_AUTHORITY="$box/authority" FINDSYOUJOBS_MICROSOFT="<microsoft>" FINDSYOUJOBS_LINKS="<links>" qa.py launch
```

1. Open "Mailbox" and click "Sign in with Microsoft". Wait for `heading "Waiting for Microsoft"`. Run `qa.py shot --run <run> microsoft-1-waiting`.
2. Run `echo approval > "$box/say"`. The alert has `Your employer or school has to allow this app` and `mail_needs_approval`. `$box/said` has the same sentence. Run `qa.py shot --run <run> microsoft-2-approval`.
3. Click "Other mailbox", and fill "Email address" with `asha.raman.jobs@outlook.com`. Click "Sign in with Microsoft", wait for the heading, and run `echo yes > "$box/say"`. Wait for `text "Waiting for your pick"`. `$box/said` has `Your mailbox is connected`. Run `qa.py shot --run <run> microsoft-3-connected`.
4. Run `echo "deliver rejection" > "$box/say"`. Click the radio "1 folder or label". The list has "Inbox" and "Junk Email", and neither "Sent Items" nor "Deleted Items". Pick "Inbox", and wait for `listitem "Your application to Tideline Systems"`. Run `qa.py shot --run <run> microsoft-4-inbox`.
5. Run `echo end > "$box/say"`. Click "Check now", and wait up to 120 s for `alert`. It has `Microsoft signed the app out` and `mail_refused`. Run `qa.py shot --run <run> microsoft-5-ended`.
6. Click "Sign in with Microsoft", wait for the heading, and run `echo yes > "$box/say"`. Wait for `text "Working"`.
7. Click "Sign out". Run `echo empty > "$box/say"`, which takes the mailbox of the account away. Click "Sign in with Microsoft", wait for the heading, and run `echo yes > "$box/say"`. The alert has `This account has no mailbox that the app can read` and `mail_no_inbox`. Run `qa.py shot --run <run> microsoft-6-no-mailbox`.

## Gotchas

- Without `FINDSYOUJOBS_LINKS`, "Sign in with Google" and "Sign in with Microsoft" open the computer's own browser. Never press them then in a run on someone's computer. A build with no client id answers `mail_unregistered` and opens nothing.

- Never type a real address, server or password here.
- The variable `FINDSYOUJOBS_MAIL_AUTHORITY` works only in a test build, as `qa.py launch` makes. A release build ignores it.
- The app checks by itself every 10 minutes, so a mail can show before you click "Check now".
- The server on `localhost` stops after 1 hour, when the `sleep` ends. Start it again and use "Reconnect" with the new port.
- `qa.py` snapshots show what a password box holds. The picture shows dots.
- "How to make one" and "Open the link" open the computer's browser. Leave them out of a run on someone's computer, or set `FINDSYOUJOBS_LINKS`.
- macOS gives the password only to the binary that saved it, as in [AI models](./ai-models.md).
- These paths are not in this recipe: a sign-in at the real Google or the real Microsoft, a model that sorts an unclear mail, a mail that fits 2 applications, a code that finishes an application, and a server that changes its numbers. `crates/core/tests/mail/` covers all but the 2 real sign-ins.
