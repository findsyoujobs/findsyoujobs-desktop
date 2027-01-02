# Step 10: mail, read-only

## 1. Outcome

After the user turns it on and says yes to a plain consent screen, the app reads their mailbox, read-only, for mail from job-application systems. Each relevant message becomes a signal tied to its application: a verification link or code the Applier waits for, a receipt that proves a submit, and a rejection, an interview invite, an assessment or an offer that moves the application to its stage on the Applications screen. A stage is a column of that board. A job alert mail also becomes jobs on the Discover screen. Nothing leaves the machine except the connection to the user's own mail provider.

## 2. Scope

**In.** The consent surface and the switch. OAuth sign-in for Google and Microsoft, with an IMAP client over TLS and an app password for every other provider and for a candidate who prefers it. The setting that picks all mail, 1 folder or 1 label. The `mail_signals` table, extraction, correlation to applications and apply runs, the 7-day purge of links and codes. The wait-for-verification primitive. Receipt-based submit evidence, stage moves from mail, and job alert mails as a source. Deterministic classification, and an optional LLM classification behind its own switch. Redaction.

**Out.**

- Account creation and the flows that consume the wait: step 11.
- Sending mail of any kind: read-only access keeps the candidate's mailbox safe from a bug in the app ([R10.1][R10.1]).

## 3. What the old app teaches

| Read | What it holds |
|---|---|
| [`docs/internal/mail-access.md`][mailaccess] | The design: 2 drivers (lifecycle signals, the account wall), the scope research (every Gmail scope that reads bodies is restricted), the ranking (app password first), core not add-on, what's stored, consent, failure modes, 4 phases |
| `docs/internal/applier/tools/inbox.py` | The spike client: Gmail IMAP at port 993, `BODY.PEEK`, INBOX plus `[Gmail]/All Mail` plus `[Gmail]/Spam`, the Workday link pattern, the 6-digit code pattern near "verification", "security", "one-time", "confirm" or "access", `wait_for` (180 s, a poll every 10 s) |
| [`docs/internal/audit-2026-10-14.md` section 8.12][audit20261014-8.12], G5 and G6 | The build in the old repo: default off, consent, a dedicated thread, spam and All Mail, a UID high-water mark, signals never whole bodies, the wait primitive, the correlation order (the posting URL in a link, then the sender's domain, then a time window around the action), submit evidence by mail, stage suggestions |
| [`docs/internal/applier/applier.md`][applier] Findings 22, 30 to 32, 56, 57 | Workday identity is per tenant; Workday confirms submits only in its portal and by mail; 19% of confirmations aren't in English; 0 of 167 enterprise postings reached a form with no account; 2 enterprise families make the inbox the identity |
| `sidecar/app/observability/redaction.py` | The existing redaction rules, which had none for email addresses or app passwords ([`mail-access.md` section 5][mailaccess-5]) |

**Tests to sort.** `inbox.py` has no tests; its regexes are product rules. Rewrite them with fixture mails.

## 4. Requirements

| # | Requirement | Label, source |
|---|---|---|
| <a id="r10-1"></a>R10.1 | Mail access is read-only: each driver uses a read-only scope or `BODY.PEEK`, and never sends, stores flags, moves, deletes or expunges | Requirement, [`mail-access.md` section 1][mailaccess-1] |
| <a id="r10-2"></a>R10.2 | Mail is off by default. Turning it on shows the consent screen ([section 5.4][s5.4]); the app reads nothing until the user agrees, and `settings.mail_agreed_at` records when | Constraint, [`VALUES.md` item 7][values-items]; [`mail-access.md` section 6][mailaccess-6] |
| <a id="r10-3"></a>R10.3 | When mail is off, the app makes no connection to any mail server. Every mail operation re-checks the switch when it starts | Requirement, [`mail-access.md` section 6][mailaccess-6] |
| <a id="r10-4"></a>R10.4 | The candidate signs in through the provider's OAuth for Google and Microsoft. Any other provider, or a candidate who prefers it, uses IMAP with an app password. The refresh token or app password lives in the keychain (`mail/<provider>`). The database holds the address and a masked hint | Decision, maintainer, [Q-MAIL-ACCESS][q-mail-access], 2026-10-31 |
| <a id="r10-4b"></a>R10.4b | A setting picks all mail (the default), 1 folder or 1 label. The app reads nothing outside it. A mail that the app kept from another part goes to no model ([section 5.3][s5.3]). Its stored sender and subject stay on the mailbox page and in Casey's tools, because the app read it while its part was allowed | Decision, maintainer, [design section 4.9][s4.9] |
| <a id="r10-4a"></a>R10.4a | The consent screen suggests a fresh mailbox made only for the job search ([section 5.4][s5.4] item 4). A candidate who connects another mailbox picks a folder or a label ([R10.4b][R10.4b]) | Decision, maintainer 2026-10-19, [design section 4.9][s4.9] |
| <a id="r10-5"></a>R10.5 | Inside the scope, the app reads mail since its last cursor: Gmail's history id, Microsoft Graph's delta token, or for IMAP the last UID per folder, reset when UIDVALIDITY changes. A Gmail scope of all mail includes Spam | Requirement, `inbox.py`, G5 |
| <a id="r10-6"></a>R10.6 | It fetches headers first and the body only of mail whose sender domain or subject matches the ATS list ([section 5.3][s5.3]). It never stores a body | Requirement, [`mail-access.md` section 5][mailaccess-5] |
| <a id="r10-7"></a>R10.7 | Each matched message becomes 1 signal: sender, sender domain, subject, received time, kind, the extracted link or code, and the matched application or apply run with the rule that matched | Requirement, G5 |
| <a id="r10-8"></a>R10.8 | A link or code is deleted from its signal once used or 7 days after it arrived, whichever comes first | Requirement, [`mail-access.md` section 5][mailaccess-5] |
| <a id="r10-9"></a>R10.9 | Correlation runs in order: a link that holds a job's posting URL or its tenant host; else the sender's domain against the job's ATS board or company domain; else the only application with an apply run started within 2 hours before the mail. An unmatched signal is kept, never dropped | Requirement, G5, G6 |
| <a id="r10-10"></a>R10.10 | `wait_for_verification(apply_run, deadline)` polls every 10 s until a matching verification signal arrives or the deadline passes (default 180 s), and returns the link or code, or `mail_timeout` | Requirement, G5, `inbox.py` `wait_for` |
| <a id="r10-11"></a>R10.11 | A receipt matched to an apply run whose submit is unconfirmed settles it as `sent` with mail as its evidence channel | Requirement, G6, [design section 19.7, settle by reading][browser-5] |
| <a id="r10-12"></a>R10.12 | A rejection, an interview invite, an assessment or an offer matched to 1 application moves that application to Rejected or Interviewing or Offer, and a matched receipt moves it to Applied. The card shows the mail beside the move, and the candidate can undo it by moving the card back. An interview invite, an assessment or an offer sends 1 notification. A receipt or a rejection sends none. If 2 applications match, the mail shows beside both and neither moves | Decision, maintainer, [Q-ALERT-MAIL][q-alert-mail], [design section 4.9][s4.9] |
| <a id="r10-12a"></a>R10.12a | Each job link in an alert mail goes through step 5's deduplication, and a link to a job board's job page is read like any job from that job board | Decision, maintainer, [Q-ALERT-MAIL][q-alert-mail] |
| <a id="r10-13"></a>R10.13 | Classification is deterministic by default: sender and subject patterns per kind, in the 13 languages where a pattern exists. An optional LLM classification (its own switch, off by default) sends only the sender, subject and the first 2,000 characters of matched mail to the user's configured engine, metered in the ledger. A mail of an application that is still unsorted gets a read at each check, and when the switch goes on. After 3 failed tries the app stops and says why beside the mail. "Check now" gives each such mail 1 more try. A mail that left its folder goes to no model ([section 5.3][s5.3]) | Requirement, [`mail-access.md` section 6][mailaccess-6], phase 3. The reads at each check, and the 1 more try: Decision, the manager, 2027-01-01. 3 tries are the limit of [R6.7][R6.7] |
| <a id="r10-14"></a>R10.14 | Logs redact email addresses and anything shaped like an app password (4 groups of 4 letters) | Requirement, [`mail-access.md` section 5][mailaccess-5] |
| <a id="r10-15"></a>R10.15 | A dead credential (an authentication failure) stops polling and shows "Reconnect" in Settings; the app never retries a failed login more than once a check, so Gmail never locks the account | Requirement, [`mail-access.md` section 7][mailaccess-7] |
| <a id="r10-16"></a>R10.16 | The scheduled check runs every 10 minutes while mail is on; a wait runs its own polls | Decision taken by the agent: verification links tolerate minutes ([`mail-access.md` section 9][mailaccess-9]), and the wait covers the case that can't |
| <a id="r10-17"></a>R10.17 | Mail from a hiring sender that matches no application goes to Activity, under Unmatched mail, with "Attach to an application". Attaching it moves that application as [R10.12][R10.12] says, and the sender joins that application's senders | Requirement, [personas, round 6][personas] |
| <a id="r10-18"></a>R10.18 | An assessment mail, such as a coding test or a take-home task, shows on its card as "Next step: coding test, due Dec 23", with the due date read from the mail, and its notification names the date. The app never opens or takes the test | Requirement, [personas, round 6][personas] |

## 5. Design

### 5.1 The client

`crates/mail` (a new crate: it holds its own dependencies, an OAuth client, an IMAP client and a MIME parser, which no other crate needs). It has 3 drivers behind 1 `check()`: the Gmail API with `gmail.readonly`, Microsoft Graph with `Mail.Read`, and IMAP:

- 1 connection per check on a dedicated task. OAuth uses the system browser and a loopback redirect, and the core keeps the refresh token.
- IMAP runs over TLS (rustls), port 993, with the address and the app password.
- IMAP's `check()`: for each folder, `UID SEARCH UID <high-water>:*`, then `UID FETCH ... (BODY.PEEK[HEADER.FIELDS (FROM SUBJECT DATE MESSAGE-ID)])`, then the body (`BODY.PEEK[TEXT]`) only for matches.
- Microsoft's `check()` asks [`messages/delta`][graph-delta] of each folder, at most 100 mails at a time, and keeps the address that Microsoft names for the next question. The first question asks for 30 days, and [Microsoft answers it with 5,000 mails at most][graph-delta-mail]. If Microsoft forgot that place, the app reads the 30 days again. The app follows such an address only at the server of the API, because its token goes there.
- A folder at Microsoft has the name that Outlook shows, after the names of the folders above it, such as `Inbox/Jobs`. The app reads no search folder, because it shows mail of other folders. It reads none of the folders for sent, deleted and unsent mail.
- The IMAP client crate and the MIME parser crate are picked in T10.1, each with its 1-line dependency note. Both must be MIT or Apache, and pure Rust.

### 5.2 The tables

[`0017_mail.sql`](../../crates/store/migrations/0017_mail.sql) holds them:

- `mail_account` has 1 row at most: the mailbox, what the app may read, and how the last check ended. The password is in the keychain, under `mail/imap`.
- `mail_folders` holds the cursor of each folder: how far the app read it, in the provider's own words. For IMAP it is the UIDVALIDITY and the last UID, such as `7:12`. [`0032_mail_cursors.sql`](../../crates/store/migrations/0032_mail_cursors.sql) made it 1 text, because Gmail and Microsoft Graph name a place in a mailbox by a text. A new read setting empties the table. The next check then reads the picked part from 30 days back, and each mail that the app has gets its place there.
- `mails` holds 1 row per mail that the app kept, with the provider's id for it. It has no column for a text. `sort_attempts` counts the tries of a model that failed, `sort_error` is the error of the last one, and `sort_again` holds that "Check now" asked for 1 more ([`0049_mail_reads.sql`](../../crates/store/migrations/0049_mail_reads.sql)).
- `mail_applications` ties a mail to each application it may be about, with the rule that found it. A mail tied to 2 applications moves neither. `seen_at` takes the mark off the card.
- `application_events.mail_id` names the mail behind a move. A unique index on it lets 1 mail move an application 1 time only.
- `settings` gains `mail_agreed_at`, `mail_is_on` and `mail_uses_model`.
- `llm_routes` gains the kind of work `mail`, which starts on the model of `extract`.

### 5.3 Extraction and classification

- The ATS sender list: `crates/mail/data/ats_senders.toml`, the domains of every ATS family the sources and the Applier know (`myworkday.com`, `myworkdayjobs.com`, `greenhouse.io`, `lever.co`, `ashbyhq.com`, `smartrecruiters.com`, `icims.com`, `workable.com`, `bamboohr.com`, `breezy.hr`, `oraclecloud.com`, `successfactors.com`, `taleo.net` and the others), plus each tracked application's company domain at check time.
- Links: the Python Workday pattern, widened to the ATS list's hosts. Codes: the Python 6-digit pattern.
- Kinds by subject and body patterns per language, in `crates/mail/data/kinds.toml`: verification (`verify your email`, `verification code`), confirmation (`we received your application`, `thank you for applying`), interview (`interview`, `schedule a call`), rejection (`not moving forward`, `other candidates`), offer (`offer letter`). Each pattern set lists the languages it covers; the rest stay `unknown` unless the LLM switch is on.
- A model reads a mail that no rule can sort, when the mail belongs to an application and lies in the part that the candidate picked. Each check of the mailbox queues a read of every such mail that has no open read, and so does the switch for the model when it goes on. A check that signed in and then broke off queues them too. So a read that the candidate, a crash or the network ended is not lost, and a receipt still settles an unclear submit.
- A read looks at the picked part again when it starts, because the app can end between the write of a new setting and the end of the reads that wait. A new setting ends every read that runs, also one that still signs in or fetches the mail.
- If the candidate turns the switch off and on again before a call has ended, its mail is read at the next check.
- A model that answers `unknown` has sorted the mail, so no model reads it again.
- The app fetches a mail from 1 folder, and the mailbox answers whether this folder holds the mail at that moment. No caller can fetch a mail without the name of its folder. IMAP looks in 1 folder only. The Gmail API finds a mail by its id wherever it is, so the app asks for the labels first, with `format=minimal` and `fields=labelIds`. [`minimal`][gmail-format] leaves out the headers and the body. [`fields`][gmail-fields] leaves out the [`snippet`][gmail-message], which is a short part of the text. The app fetches the mail only if the label of the folder is there and neither Trash nor Spam is.
- Microsoft finds a mail by its id wherever it is too. So the app asks for [`parentFolderId`][graph-message] alone first, and fetches the mail only if that is the folder. [A mail gets a new id when it moves][graph-id], so the app does not find a mail that moves between the 2 questions.
- The folder "All Mail" of Gmail holds neither Trash nor Spam. Spam is a folder of its own, which all mail includes ([R10.5][R10.5]). A mail in it is fetched only for that folder.
- A mail that its folder does not hold goes to no model, and its entry says so. This ends its tries at once. When a check finds the mail again, its tries start anew. "Check now" looks for it 1 more time.
- A call that fails and a reply that names no kind each count as 1 of 3 tries. These ends do not count: a cancel, a mailbox that does not answer, a wait for credits or for the spend limit, a refused key, and a provider that asks the app to wait. After the third try the app stops, and the mail's entry names the error and asks the candidate to move the application.
- "Check now", from the candidate or from Casey, gives each such mail of the picked part 1 more try, for example with a new model. The entry keeps the reason until this try has a result, also if the mailbox is out of reach or the candidate ends the read. A check that the app makes by itself gives no try. Neither does a press while no model may read mail, or a press about a mail of a removed application.
- A read that failed is repeated only this way. `operations.retry` refuses it with `retry_from_surface` and names Settings, Mailbox, so no mail has 2 reads at once.
- A mail that the candidate moved to another folder, or that the server numbered anew, keeps its row. The next check writes its new place there, so the read finds it.

### 5.4 Consent

Settings, Data, Mail (and the same screen from the Applier's first account wall in step 11). The screen says, in this order (from [`mail-access.md` section 6][mailaccess-6]):

1. What's read: the app connects read-only. It sees the sender and the subject of each mail. It reads the full text only of a mail whose sender or subject looks like an answer to an application ([section 5.3][s5.3]). Step 6 of onboarding says this in the same words. The sign-in allows reading only, or with an app password the app uses only reads.
2. Where it goes: the sender, subject, a link or code and a status guess, stored on this machine. No server of ours.
3. What leaves: the connection to the user's mail provider. With LLM classification on (a separate switch), the sender, subject and first 2,000 characters of matched mail go to the user's LLM provider. The line of the switch says which words leave, and its tooltip says that each such mail is 1 call to the AI model and what it likely costs ([the rule][ui-calls]).
4. Which mailbox: the screen suggests a fresh address made only for the job search. The app reads every ATS mail in it, and the ATS accounts it creates (step 11) use it as their identity. A separate mailbox keeps the user's personal mail out of reach. A candidate who connects another mailbox picks a folder or a label ([R10.4b][R10.4b]).

Once a mailbox is connected, "Turn off" stops all reading at once. "Sign out" deletes the token or password and every signal, and tells Google to end the sign-in. Microsoft has no address for that, so its access ends with the deleted token. Each says so beside its button, and the consent screen does not (the manager, 2027-01-01).

Then the 3 ways to connect: "Sign in with Google", "Sign in with Microsoft" and "Other mailbox". "Other mailbox" asks for the address first. An address at Gmail or Outlook gets the button of that provider, and "Use an app password instead" (Decision, maintainer, 2026-12-30). That choice holds for this provider only. If the user then types an address elsewhere, the server and the password they typed go, so no provider gets the password of another. Every other address gets the fields for the host, the port and the app password, and a link that says how to make one. The app then shows the read setting of R10.4b, and runs 1 check to show what it found.

**The sign-in with Google** follows [Google's guide for a desktop app][google-native]:

1. The app opens Google's page in the candidate's own browser, and waits on a port of `127.0.0.1` for at most 10 minutes. The screen reads "Waiting for Google", with "Cancel".
2. Google sends the browser back to that port with a code. The browser waits while the app gets the tokens, reads the mailbox's address and keeps the mailbox.
3. The page in the browser then says "Your mailbox is connected", or "The mailbox did not connect" with the same reason as the app shows.

If the provider refuses the app itself, the error is `mail_app_refused`, and both screens show the provider's own words, such as "invalid_request: client_secret is missing." On 2026-12-30 [a sign-in at the real Google][google-run] ended that way, and the app hid the reason.

The build reads the registration from `FINDSYOUJOBS_GOOGLE_CLIENT_ID` and `FINDSYOUJOBS_GOOGLE_CLIENT_SECRET`. A build without 1 of them opens no page. It answers `mail_unregistered` and names the missing setting.

**The sign-in with Microsoft** takes the same 3 steps ([Microsoft's guide][microsoft-code]), for a personal account and for 1 of an employer or a school. These points differ:

- The app waits on a port of `127.0.0.1`, and the address in the link names `localhost`. Microsoft [takes any port only after that name][microsoft-localhost].
- The app asks for `Mail.Read` and `offline_access`, and for `openid` and `email`. The last 2 give the address of the account, because `Mail.Read` does not.
- Microsoft's page asks which account, also if the browser is signed in with 1 already.
- Each use of a token gives a newer one, and [a token ends after 90 days][microsoft-tokens]. So each check keeps the newer one. It never replaces the token of another sign-in, and it writes none after a sign-out.
- An employer or a school can keep the right to say yes to its administrators, and [that is Microsoft's default for reading mail][microsoft-consent]. The error is `mail_needs_approval`. It advises a personal account or another way to connect.
- A Microsoft account made with an address of another provider has no mailbox. The app looks for the inbox before it keeps the sign-in, and answers `mail_no_inbox`.

The build reads the registration from `FINDSYOUJOBS_MICROSOFT_CLIENT_ID`. Microsoft gives an app on a computer no secret.

### 5.5 Actions

| Action | Cost, reversibility | What it does |
|---|---|---|
| `mail.status` | Free, Read | On or off, the mailbox, what the app may read, the last check and its error |
| `mail.enable`, `mail.disable` | Free, ReversibleWrite | [R10.2][R10.2], [R10.3][R10.3] |
| `mail.connect` | Free, ReversibleWrite | Signs in 1 time, and saves the mailbox and its password when the server took them |
| `mail.sign_in` | Free, ReversibleWrite | Opens the provider's page in the candidate's browser, waits for their answer, and saves the mailbox and its token. A second call ends the wait of the first |
| `mail.cancel_sign_in` | Free, ReversibleWrite | Ends that wait |
| `mail.disconnect` | Free, ReversibleWrite | Signs out: deletes the mailbox, its password or token and every mail, and tells Google ([section 5.4][s5.4]). The applications stay where they are |
| `mail.folders` | Free, Read | The folders or labels of the mailbox, for the read setting |
| `mail.settings.set` | Free, ReversibleWrite | The read setting and the switch for the model |
| `mail.check_now` | Free, Read | Queues `mail_check`, and gives each mail whose tries ended 1 more ([section 5.3][s5.3]) |
| `mail.signals` | Free, Read | The newest 200 mails that the app kept, and how many there are |
| `mail.attach` | Free, ReversibleWrite | [R10.17][R10.17]: ties a mail to the application the candidate picked, and moves it |
| `mail.seen` | Free, ReversibleWrite | Takes the mail mark off a card |

`mail.disable`, `mail.disconnect`, `mail.connect`, `mail.sign_in` and a new read setting end the mail work that runs: a check, and a call to the model. They end it before the store has written the change, and no mail work starts until that write ends ([step 2 section 5.3][s2-runner]). Turning off the switch for the model ends the model's call the same way, and the check goes on.

`wait_for_verification` is an internal function for step 11's runs, never an action: a wait has no meaning outside a run.

### 5.6 The UI

- **Settings, Mailbox**: the consent text with the ways to connect, then the account row with its status, "Check now", the LLM classification switch, and "Sign out".
- **Onboarding, step 6**: the same ways to connect, with the advice of [R4.23][R4.23] ([`ui.md` section 4.2][ui-4.2]).
- **The card detail** (step 8) gains "From your mail": the signals tied to the card, newest first, each with its kind and received time. A card that mail moved says, for example, "Moved to Rejected: mail from <sender> on <date>". The candidate undoes the move by dragging the card back.
- **Applications screen**: a card that mail moved shows a small mail mark until the candidate opens it.

### 5.7 What is built

**Built on 2026-12-25:** the IMAP reader, the matching, the moves, the read setting, the model switch, the wait for a code, the Mailbox section of Settings and the mails of an application. The code is in `crates/mail`, `crates/core/src/mail/`, `crates/store/src/mail.rs` and `ui/src/settings/Mailbox.tsx`. `crates/core/tests/mail/` proves it against `crates/fake-mail`, an IMAP server over TLS that runs inside the tests. No run has read a real mailbox yet, so that part is unproven.

**Built on 2026-12-30:** the Gmail API reader, the sign-in with Google, "Sign out", the way from an address to its provider, and step 6 of onboarding. The code is in `crates/mail/src/gmail.rs`, `crates/mail/src/oauth.rs`, `crates/core/src/mail/sign_in.rs`, `ui/src/settings/ConnectMailbox.tsx` and `ui/src/onboarding/MailboxBody.tsx`. `crates/mail/tests/gmail.rs` and `crates/core/tests/mail/google.rs` prove it against a stand-in for Google that runs inside the tests. A sign-in at the real Google reached the consent page and came back, and [ended at the missing client secret][google-run]. No token of the real Google has read a mail yet, so that part is unproven.

**Built on 2027-01-01:** the reads at each check of the mails that are still unsorted, the 3 tries, the 1 more try of "Check now", and the look at the folder before each fetch ([section 5.3][s5.3]). `crates/core/tests/mail/reads_again.rs`, `crates/core/tests/mail/outside.rs` and `crates/mail/tests/gmail.rs` prove them against the same stand-ins. No run has read a real mailbox this way.

**Built on 2027-01-02:** the sign-in with Microsoft and the reader of Microsoft Graph ([R10.4][R10.4], [R10.5][R10.5]). The code is in `crates/mail/src/graph.rs` and the files of the sign-in with Google. `crates/mail/tests/graph.rs` and `crates/core/tests/mail/microsoft.rs` prove it against a stand-in for Microsoft that runs inside the tests. No run has reached the real Microsoft, so that part is unproven. It needs the app's registration there.

The build differs from this spec in these points:

- In Settings, the app reads nothing until the candidate picks what it may read, all mail or 1 folder. This spec makes all mail the default. Step 6 of onboarding does: it says which mails the app opens, and the press that connects it agrees to that.
- The sender list and the phrase lists are Rust tables, in `crates/mail/src/senders.rs` and `crates/mail/src/sort.rs`. No TOML file holds them.
- A loop in `crates/core/src/mail/watch.rs` starts a check every 10 minutes. The app has no table of schedules yet.
- A mail moves an application only forward: never out of Rejected, never back, and never past a later move of the candidate.
- The app keeps no mail with a code or a link from a sender that it does not know from an application or from the sender list.
- Each mail that moved an application after the click settles its unconfirmed run, not only a receipt ([R10.11][R10.11]). A rejection also shows that the form arrived.
- `crates/fake-mail` stands in for GreenMail, so the tests need no container.
- A mail that fits no application shows in Settings, under Mailbox. The Activity screen does not exist yet.

These parts are not built:

- Google's check of the restricted scope `gmail.readonly`. Until then, only the test users of our registration can sign in, Google shows them "Google hasn't verified this app", and [their sign-in ends after 7 days][google-expiry].
- The third rule of [R10.9][R10.9], which uses the time of an apply run.
- A link or a code that opens an account on a site. The Applier uses `wait_for_verification` at 1 step, where a form wants a mailed code before it goes out (`crates/core/src/apply/code.rs`).
- The notification of [R10.12][R10.12] and [R10.18][R10.18].
- Job alert mails as a source (R10.12a).
- The live read of [section 6][s6].

## 6. Tests

| Test | Kind | Proves |
|---|---|---|
| Against GreenMail (an IMAP test server, Apache-2.0, in a container on the Linux CI leg) loaded with `fixtures/mail/*.eml`: a check reads headers, fetches bodies only for matches, writes 1 signal per relevant mail, and a second check reads nothing new | Rust integration | [R10.5][R10.5], [R10.6][R10.6], [R10.7][R10.7] |
| The server's command log shows only `LOGIN`, `SELECT` or `EXAMINE`, `UID SEARCH`, `UID FETCH ... BODY.PEEK`, `LOGOUT`; no `STORE`, `COPY`, `MOVE`, `EXPUNGE`, `APPEND` | Rust integration | [R10.1][R10.1] |
| With mail off, a check, a wait and a scheduled tick open no socket (the test denies networking and asserts no connect call) | Rust integration | [R10.3][R10.3] |
| UIDVALIDITY changes: the high-water mark resets and nothing is read twice (Message-ID dedupe) | Rust integration | [R10.5][R10.5] |
| Links and codes from each fixture: Workday link, a 6-digit code near "verification", a code-shaped number that isn't one (an order number far from the keywords) | Rust unit | [R10.7][R10.7] |
| A used code and an 8-day-old link are purged; the signal stays | Rust integration, fake clock | [R10.8][R10.8] |
| Correlation: a link holding the posting URL; a sender domain matching the ATS board; the time window with 1 candidate, and with 2 candidates (no match, kept unmatched) | Rust integration | [R10.9][R10.9] |
| `wait_for_verification` returns a mail that arrives 30 s in; times out at 180 s with `mail_timeout` | Rust integration with GreenMail | [R10.10][R10.10] |
| A receipt settles an unconfirmed submit (a step-11 fixture row); a rejection, an interview, an assessment and an offer each move the card; 2 matching applications move neither; a drag back undoes the move; only the interview, the assessment and the offer notify | Rust integration | [R10.11][R10.11], [R10.12][R10.12] |
| LLM classification sends only the sender, subject and 2,000 characters (the fake engine records its input), and only when its switch is on | Rust integration | [R10.13][R10.13] |
| A model reads 4 mails and 1 waits. The candidate turns the switch for the model off and on, turns mail off and on, or picks another folder and goes back: after the next check all 5 are sorted. A receipt whose read was cancelled, or whose "mail off" the store refused, confirms its application and settles its unclear submit after the next check | Rust integration | [R10.3][R10.3], [R10.5][R10.5], [R10.11][R10.11], [R10.13][R10.13] |
| After 3 answers that name no kind, no call follows, and the mail's entry says why. A cancel and a broken connection are no tries. A mail that the model calls `unknown`, a mail with an open read and a mail of a removed application get no second read. A mail in another folder or under a new number is read there. A deleted one is looked for 1 time, and read once it is back. A mail with no message id keeps its own place when another with the same sender and subject moves. A check that breaks off still has the unsorted mail read | Rust integration, and UI for the words | [R10.5][R10.5], [R10.13][R10.13], [R10.17][R10.17] |
| A refused key and a rate limit are no tries, and a read that waits for credits counts as open. After 3 tries "Check now" asks 1 more time, and a check that the app makes by itself does not. The reason stays while the mailbox is out of reach, after a cancel, and after a press about a removed application. `operations.retry` of a failed read starts none | Rust integration | [R10.13][R10.13] |
| The app kept an unclear mail from the inbox, and the candidate picks the folder `Work`. No model gets the mail, and the app does not open the inbox: when the switch goes on, at a check, while the read asks the model, while it signs in, and for a read that an earlier run of the app queued. With all mail picked again, or with a label picked a second time, the mail is read. A mail in `Work/Old` goes to no model either, and neither does one whose read waited while mail went off. An answer that comes after the new setting moves no application. A mail that was sorted meanwhile gets no second call | Rust integration | R10.4b, [R10.13][R10.13] |
| The app kept an unclear mail from a Gmail label or from "All Mail". The candidate takes the label off, moves the mail to the Trash or to Spam, or deletes the label or the mail. No model gets the mail, and the app asks Gmail for its labels alone. Once its folder holds it again, the next check has it read. With all mail picked, a mail in Spam is read there | Rust integration | [R10.5][R10.5], R10.4b, [R10.13][R10.13] |
| The app kept an unclear mail from the folder `Jobs` at Microsoft. The candidate moves, throws away or deletes the mail, or renames the folder. No model gets the mail, and the app asks Microsoft for its folder alone. With all mail picked, the mail is read in its new folder, and the app keeps it 1 time | Rust integration | [R10.5][R10.5], R10.4b, [R10.13][R10.13] |
| While a model reads a mail and the store is busy, the candidate turns mail off, signs out, signs in again, picks another folder or turns off the switch for the model: the call ends before the store has written the change, and no other call starts | Rust integration | [R10.3][R10.3], [R10.13][R10.13] |
| Logs from a check hold no address and no app password (search the log file) | Rust integration | [R10.14][R10.14] |
| A wrong password: 1 login attempt, status `auth_failed`, polling stops | Rust integration | [R10.15][R10.15] |
| OAuth against a local fake provider: a denied consent, a provider that refuses the app, an expired refresh token (status `mail_refused`, polling stops), what the browser shows at each end, and a Google and a Microsoft check that read only inside the read setting. At Microsoft also: an administrator has to say yes, an account has no mailbox or no address, each check keeps the newer token, and a place that Microsoft forgot adds no mail twice | Rust integration | [R10.4][R10.4], R10.4b |
| An alert with 3 job links, 1 already stored, adds 2 jobs. A malformed alert keeps its signal and adds no job | Rust integration | R10.12a |
| The consent screen, connect, each account status, the card's mail section with a mail-moved card. Light, dark, Arabic, axe | Playwright | [`ui.md`][ui] |
| Live: on the maintainer's inbox, read-only, the last 30 days of ATS mail land as signals with the right applications | live, needs the maintainer | G5's exit |

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T10.1 | Pick the OAuth, IMAP and MIME crates with their dependency notes; `crates/mail` connects to GreenMail in CI, and Google and Microsoft sign-in work | Step 9 | A CI test logs in and lists folders; the OAuth tests pass |
| T10.2 | Record 20 ATS mails from the maintainer's inbox (Workday activation, Greenhouse, Lever and Ashby receipts, rejections, interview invites, 1 offer, 3 non-English), with names, addresses and links replaced; committed as `fixtures/mail/*.eml` with provenance | T10.1; needs the maintainer | Fixtures committed; a grep finds no real address |
| T10.3 | The tables, the check with high-water marks, extraction, the kinds tables, the purge | T10.2 | The check, extraction and purge tests pass |
| T10.4 | Correlation, stage moves from mail, receipt settling | T10.3 | The correlation and settle tests pass |
| T10.5 | `wait_for_verification` | T10.3 | The wait test passes |
| T10.6 | LLM classification behind its switch; redaction | T10.3 | Their tests pass |
| T10.7 | Settings, Data, Mail, the consent screen, the card's mail section; 13 languages | T10.4 | Screenshots, axe clean |
| T10.8 | The live 30-day read on the maintainer's inbox | T10.7; needs the maintainer | The maintainer's comment |
| T10.9 | Job alert mails as a source | T10.4 | The alert tests pass |

## 8. Exit check

1. [Section 6][s6] passes on CI, GreenMail included.
2. The live read is recorded.
3. A fresh agent passed the step's pull requests in the Shipping step of the [build flow][build-flow].
4. [`talk.md`][talk] names step 11, task T11.1, as next.

<!-- link targets -->
[R10.1]: 10-mail.md#r10-1
[R10.10]: 10-mail.md#r10-10
[R10.11]: 10-mail.md#r10-11
[R10.12]: 10-mail.md#r10-12
[R10.13]: 10-mail.md#r10-13
[R10.14]: 10-mail.md#r10-14
[R10.15]: 10-mail.md#r10-15
[R10.2]: 10-mail.md#r10-2
[R10.3]: 10-mail.md#r10-3
[R10.17]: 10-mail.md#r10-17
[R10.18]: 10-mail.md#r10-18
[R10.4]: 10-mail.md#r10-4
[R10.5]: 10-mail.md#r10-5
[R10.6]: 10-mail.md#r10-6
[R10.7]: 10-mail.md#r10-7
[R10.8]: 10-mail.md#r10-8
[R10.9]: 10-mail.md#r10-9
[applier]: ../../../finds-you-jobs/docs/internal/applier/applier.md
[audit20261014-8.12]: ../../../finds-you-jobs/docs/internal/audit-2026-10-14.md#812-the-complete-build-from-0510-to-the-goal
[browser-5]: ../docs/design/product-and-build.md#1974-settle-by-reading
[mailaccess]: ../../../finds-you-jobs/docs/internal/mail-access.md
[mailaccess-1]: ../../../finds-you-jobs/docs/internal/mail-access.md#1-what-the-feature-is-for
[mailaccess-5]: ../../../finds-you-jobs/docs/internal/mail-access.md#5-whats-stored-and-where
[mailaccess-6]: ../../../finds-you-jobs/docs/internal/mail-access.md#6-consent-and-opt-out
[mailaccess-7]: ../../../finds-you-jobs/docs/internal/mail-access.md#7-failure-modes
[mailaccess-9]: ../../../finds-you-jobs/docs/internal/mail-access.md#9-open-decisions
[q-alert-mail]: ../docs/design/README.md#18-decisions-made
[q-mail-access]: ../docs/design/README.md#18-decisions-made
[R10.4b]: 10-mail.md#r10-4b
[R4.23]: 04-onboarding.md#r4-23
[R6.7]: 06-scoring.md#r6-7
[google-native]: https://developers.google.com/identity/protocols/oauth2/native-app
[google-expiry]: https://developers.google.com/identity/protocols/oauth2#expiration
[gmail-format]: https://developers.google.com/workspace/gmail/api/reference/rest/v1/Format
[gmail-message]: https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages
[gmail-fields]: https://developers.google.com/workspace/gmail/api/guides/performance#partial-response
[graph-delta]: https://learn.microsoft.com/en-us/graph/api/message-delta
[graph-delta-mail]: https://learn.microsoft.com/en-us/graph/delta-query-messages
[graph-id]: https://learn.microsoft.com/en-us/graph/outlook-immutable-id
[graph-message]: https://learn.microsoft.com/en-us/graph/api/resources/message
[microsoft-code]: https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-auth-code-flow
[microsoft-consent]: https://learn.microsoft.com/en-us/entra/identity/enterprise-apps/manage-app-consent-policies
[microsoft-localhost]: https://learn.microsoft.com/en-us/entra/identity-platform/reply-url#localhost-exceptions
[microsoft-tokens]: https://learn.microsoft.com/en-us/entra/identity-platform/refresh-tokens
[google-run]: https://github.com/findsyoujobs/findsyoujobs-lab/tree/main/coding-agent/evidence/2026-12-30-google-sign-in
[ui-4.2]: ui.md#42-onboarding
[s4.9]: ../docs/design/finding-jobs.md#49-the-job-search-mailbox
[s2-runner]: 02-store-and-runner.md#53-the-runner
[s5.3]: #53-extraction-and-classification
[s5.4]: #54-consent
[s6]: #6-tests
[talk]: ../talk.md
[ui]: ui.md
[ui-calls]: ui.md#42-onboarding
[values-items]: ../VALUES.md#what-we-stand-for
[personas]: ../docs/design/product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011
[build-flow]: ../agents/build-flow.md#the-flow-for-a-build-step
