# Step 12: LinkedIn, in 1 crate inside the app

> v0.1 ships the LinkedIn code inside the app's binary, as the crate `linkedin`, with no plugin host and no download ([design section 19.4][s19.4], [Q-PLUGIN-FORMAT][q-plugin-format]). v0.2 moves the code to its own public repo as a separate program, and the host, the signing and the release work go with that move ([`spec.md`][spec] row B10). Open point for step 12's plan: check every requirement below against the design again before code starts.

## 1. Outcome

A user who turns on LinkedIn, and reads what it risks, gets: LinkedIn's job search as a source; the people at a company found for each saved job; referral asks sent as connection notes or DMs, paced and capped, on autopilot and never by the candidate's own click ([design section 18][decisions], the 2026-12-14 screen review); replies read back so the Referrals screen knows who owes the next message; LinkedIn-hosted postings applied to through the employer's own link; and Easy Apply. In v0.1 all of it lives in 1 module inside the app's binary, and the part that uses the candidate's account runs only after opt-in. Only that module talks to LinkedIn, through the core's browser host.

The design is [design section 19.4][linkedinplugin]. This spec turns it into code, tests and tasks.

## 2. Scope

**In.** The `linkedin` crate behind a build feature, its message path to the core, the core's general tables and actions, the Referrals section of Settings and the Referrals screen. In the crate: the flows, pacing and caps with the escalating pauses, the human-input models, the exception router, Easy Apply and the apply-link read.

**Out.** Sending mail, InMail, and withdrawing invites: not built, and no version rules them out (old app linkedin-addon section 6.4, fix 9: withdrawing is done by hand in LinkedIn's own UI). The crate host, the separate repo and signed plugin releases: v0.2 ([`spec.md`][spec] row B10).

## 3. What the old app teaches

| Read | What it holds |
|---|---|
| [design section 19.4][linkedinplugin] | The module's rules and the v0.2 program's install and protocol, carried from the old app's design: the core owns the browser and the database, the 6 rules, the exception router |
| [`docs/internal/linkedin-addon.md` sections 5][linkedinaddon-5] and [6][linkedinaddon-6] | The claims the code must back; the caps model (membership times risk percent times overrides, owned in 1 function), the meters and windows, where each ceiling comes from, the 10 fixes, the escalating pauses (designed, not built), backoff on each status, job search's paging and meter |
| [`docs/internal/linkedin-addon.md` sections 1][linkedinaddon-1] and [2][linkedinaddon-2] | Why LinkedIn is 1 account-level risk; why job search defaults to logged out (Finding 1: different and better inventory); the detection layers; `Runtime.enable` (Finding 4); behaviour decides detection (Claim 4) |
| [`docs/internal/linkedin-addon.md` section 3][linkedinaddon-3] | Our own defects there: a metronome typing cadence, no scroll-wheel events, a browser per action, the wrong pacing shape |
| `sidecar/packages/referral_outreach/upstream/` | The OpenOutreach-derived working code (GPL-3.0-only, 7,252 lines): session, voyager (LinkedIn's internal API), company resolution, discovery, actions, pacing, typing, mouse and scroll dynamics, the worker |
| `sidecar/packages/referral_outreach/provenance.md` | The upstream pin and the per-file provenance to carry into the crate |
| `sidecar/app/registry/linkedin_op.py`, `networker_ops.py`, `contact_sync_op.py`, `view_page_op.py`, `company_anchor.py`, `exception_router.py`, `autopilot_op.py` | The core-side operations, the company key order (domain, then board slug, then name), the router, the tick's outreach half (2 discovers a tick, 10 people a discover, audience order hiring manager then peer then recruiter then leadership, a non-sent ask retried after a day) |
| [`docs/internal/audit-2026-10-14.md` sections 4.2][audit20261014-4.2], 4.3, 4.4, 8.9 | The stuck lane, the send in doubt, the router, the 1-host fold (old app D77 to D79, D92) |
| [`docs/internal/audit-2026-10-14.md` section 8.12][audit20261014-8.12], G9 | LinkedIn-hosted postings and Easy Apply |
| Old app D33 to D35, D37, D78, D87, D99, AS-3 to AS-12 | The engagement split, the opt-in flag, settle by reading, autopilot per action, live runs on the maintainer's test profile, the agent's limits on LinkedIn |

**Tests to sort.** `sidecar/tests/packages/referral_outreach/` is the carried upstream GPLv3 suite: its pacing, typing and voyager-parse tests are product rules; rewrite them in the crate with their fixtures (`fixtures/job_search_response.json` and the others), keeping the GPL notices on fixtures that came from upstream.

## 4. Requirements

Design requirements are [design section 19.4][linkedinplugin] (install, protocol, the 6 rules, the router). This step adds:

| # | Requirement | Label, source |
|---|---|---|
| <a id="r12-1"></a>R12.1 | The LinkedIn code is 1 crate, `linkedin`, behind a build feature that v0.1's builds turn on. It carries OpenOutreach provenance per file. A CI check fails on the string "linkedin" outside the crate, its tests or `coding-agent/`, and a second check builds with the feature off and fails on the same string in the binary | Decision, maintainer, [design section 19.4][s19.4] |
| <a id="r12-2"></a>R12.2 | The crate talks to the core only through typed messages: `request`, `progress`, `result`, `error`, `cancel`, `browser`. So the v0.2 move changes only the channel the messages travel on | Requirement, [design section 19.4][s19.4] |
| <a id="r12-3"></a>R12.3 | Code that uses the candidate's account runs only after the candidate turns LinkedIn on. The signed-out job search uses no account, so it follows the candidate's country like every other job board ([spec 05 section 5.7][s05-5.7]). Turning LinkedIn on shows the risk notice (what each autopilot risks, on the user's own account, never a claim of safety or undetectability). No typed acknowledgement: the maintainer called it not necessary on 2026-11-26 | Requirement, [design section 19][brief]; old app linkedin-addon Claim 8, D37; manager, 2026-12-31, for the signed-out search |
| <a id="r12-4"></a>R12.4 | Unbuilt ([section 4.1][s4.1]). Job search runs logged out by default, 10 results a page (136 of 136 search pages in [X27][x27]), a snapshot and a cursor for "Next page" (12 hours), metered at 7 pages an hour ([R12.5][R12.5]). The logged-in search is a separate opt-in that shows its own risk line | Requirement, linkedin-addon section 6.8, Finding 1 |
| <a id="r12-5"></a>R12.5 | Caps resolve from 3 stored choices: membership (free, premium, Sales Navigator, Recruiter Lite), risk percent (10 to 100, default 100: LinkedIn's own estimated limit, so the app never throttles below it; maintainer 2026-10-18) and per-meter overrides. At free and 100%: invites 13 a day and 50 a week; DMs 17 a day and 83 a week; notes 3 per 31 days, 200 characters each (free only. LinkedIn help article 46662, read 2026-10-24, says 3 a month. The old app had 5); profile views 42 a day; searches 250 per 31 days; job-search pages 7 an hour; Easy Apply 30 a day. All windows roll on each action's own timestamp. The count for Connect goes back when its form shows "Send" or "Send without a note", on the assumption that this form proves that Connect sent nothing: Connect opened a form in each of the 16 invites that the lab recorded, and LinkedIn's Sent list stayed the same after the 1 form that the lab did not send, which asked for the member's email ([[E28]][ev28]) | Requirement, linkedin-addon section 6.2, 6.3 |
| <a id="r12-6"></a>R12.6 | Each send is charged right before each click that can send it, and refunded only on proof it didn't land: LinkedIn's limit dialog on the page right after that click, or its open form. The write that charges it reads the candidate's limits and LinkedIn's pauses too, so a limit that the candidate lowers during a send holds for that send. An ask that ends `sent` is always counted, also if a later page shows a limit | Requirement, [design section 19.4][linkedinplugin] rule 4 |
| <a id="r12-7"></a>R12.7 | Each LinkedIn signal pauses work by the rule of [design section 7.8][s7.8] and step 2 [R2.28][R2.28]: a 429 or 999 pauses all LinkedIn work, 1 hour doubled on each repeat up to 24 hours; a limit dialog pauses that kind of send, and a limit on people searches the searches, for the time LinkedIn names, else 7 days. The app reads the page for that dialog after each click that can send, before it does anything else; an "unusual activity" screen or an invitation restriction pauses every operation on the account for the time LinkedIn names, else 7 days, doubled on a repeat within 30 days, up to 30 days. A checkpoint stops sends until the session check reads the session as working and the candidate answers 1 prompt, "Continue sending on LinkedIn?", with Continue (maintainer, 2026-11-26). A restriction LinkedIn states as permanent stops that kind of work, and no timer lifts it. After each pause, caps follow step 2 [R2.29][R2.29] and the candidate's risk setting. The 24-hour and 30-day doubling applies in the Safest and Moderate positions only. No pause ends before LinkedIn's own stated time. A kind of work that met a limit goes on only after the app has read LinkedIn once with no limit on the page. If that read shows a limit again, the wait starts again. Whatever ends a run, the app opens the same page for the same ask again only after a wait: 10 minutes for a look at an ask that may have gone out, 3 looks at most, and a day for an ask that did not go out. Each run asks right before it opens a page if the site still takes its kind of work, so work that was queued before the signal opens none. A people search that a signal or a spent limit stopped runs by itself as soon as the site takes it again, also after a new sign-in. Right before it starts, the app asks again if somebody still wants it. A search that the app began needs asking to be on. A search that the candidate or Casey asked for runs with asking off too. No search runs for an archived application, and none runs after a cancel. If a quit cuts such a repeat short, it runs 1 more time after the restart | Requirement, [design section 7.8][s7.8] |
| <a id="r12-8"></a>R12.8 | A 503 or other transient error retries 3 times (2 s, then 4 s) and never enters backoff; a 401 marks the session expired; a 403 or 404 on a profile skips that person, and their row says that the page is gone | Requirement, linkedin-addon section 6.6 |
| <a id="r12-9"></a>R12.9 | Every flow is a sequence of short lane actions; pauses between profiles (6 to 10 s) are crate-side waits, never inside a lane action. Each typing action carries the deadline its typing plan predicts | Requirement, [design section 19.4][linkedinplugin] rules 1, 2 |
| <a id="r12-10"></a>R12.10 | The point of no return is each click that can send: Connect, "Send without a note" and "Send" for an invite, and "Send" in the chat of a DM. The write that marks the ask as going out is the last write before each of them. After it the app looks once more at the button, and at the name over a chat or in an invite form, and the press follows at once. If they changed, the app presses nothing and takes the mark and the count back. An ask goes only to the person it was written to, so another name on their profile or another address stops it, and so does a chat that is not linked to them. The press lands on the button that the app chose, and only the whole text goes out. No letter of a DM goes into another chat, also while the app types ([section 5.2][s5.2]). Section 5.2 names the 1 way to another person that is left, and the 1 way for a letter. When Connect opens its form, the form proves that nothing went out, and the app takes the mark and the count back. An invite's verify read is LinkedIn's Sent list. A DM's verify read is the thread's last message being ours and newer than the attempt. Each settles to `sent`, `not_sent` or `unconfirmed` ([design section 19.7, settle by reading][browser-5]), stored on `messages.state` | Requirement, [design section 19.4][linkedinplugin] rule 3 |
| <a id="r12-11"></a>R12.11 | Gaps between sends follow a Weibull draw (shape under 1) with a 30 s floor and a 900 s cap. The write that marks an ask as going out ([R12.10][R12.10]) also keeps the gap, before the click, so an app that dies right after the click still waits. The end of the send only lengthens the gap. The open form gives it back with the count | Requirement, linkedin-addon section 6.4 fix 1 |
| <a id="r12-12"></a>R12.12 | Typing, mouse moves and scrolling follow the carried human-input models: no fixed cadence, real wheel events, 1 kept browser per account | Requirement, linkedin-addon section 3.1 |
| <a id="r12-13"></a>R12.13 | Company resolution keys an employer by its own job board, else by its name, and asks the user once when LinkedIn lists more than 1 company that it can be. The only company with the name needs no question. The answer holds for every later job at that employer | Requirement, old app `company_resolutions`, `company_anchor.py`. The key is a Decision taken by the agent, 2026-12-31: the old app used the domain of the job's link first, and employers share those. All 155 jobs on Lyft's Greenhouse board link to `app.careerpuck.com`, so that key would give 1 employer's answer to another |
| <a id="r12-14"></a>R12.14 | Contact sync reads the inbox in 1 call and moves each contact by who wrote last (D33). Sync runs every 6 hours while an ask is out, and on the user's click. A contact with an unknown degree costs no extra profile view: the send opens their profile anyway, and a person who is a connection already gets the ask as a message | Requirement, Python contact sync; the schedule and the degree rule are Decisions taken by the agent |
| <a id="r12-15"></a>R12.15 | A contact sent an invite 60 days ago that never accepted is archived | Requirement, old app `archive_stale_contacts` |
| <a id="r12-16"></a>R12.16 | For each application that waits for a referral, the app finds 1 page of people (10 each), and writes an ask to as many as the candidate chose, in the order of [design section 6.6][s6.6] (1st-degree connections, then people with a tie to the candidate, then 2nd and 3rd degree by role: hiring manager, peer, recruiter, leadership). An ask that didn't end `sent` is looked up again, and never sent again ([R12.10][R12.10]). Which jobs apply with a referral on their own is the tick of the autopilot, which is not built | Requirement, old app `autopilot_op.py`. The old app retried a send after a day. The lab showed that a click alone completes it ([X37][x37]) |
| <a id="r12-17"></a>R12.17 | With an invite's or a DM's autopilot off, the dispatcher refuses that send whoever asked, the candidate included: v0.1.0 has no Send button on a draft. A switch turned off after an ask is marked as going out stops the next ask, not the one in flight | Requirement, [design section 13.1][chatagent-3]; maintainer 2026-12-14 (the screen review) |
| <a id="r12-18"></a>R12.18 | Unbuilt ([section 4.1][s4.1]). A LinkedIn-hosted posting is applied to through its employer's own apply link, read through the LinkedIn session on the LinkedIn lane, then handed to step 11's Applier | Requirement, G9 |
| <a id="r12-19"></a>R12.19 | Unbuilt ([section 4.1][s4.1]). Easy Apply runs as a LinkedIn operation on the LinkedIn lane, inside its cap, with step 11's 2 fill passes filling its steps and its submit settled by reading the "Applied" state | Requirement, G9 |
| <a id="r12-20"></a>R12.20 | An unrecognized failure goes through the exception router: rules first (`/checkpoint`, `/authwall`, a captcha: account wall; 999, 429, "unusual activity": throttle; a missing control: the page changed; a timeout, a closed target, `net::ERR_*`: transient), the model only when no rule matches, and the label on screen in 13 languages | Requirement, [design section 19.4][linkedinplugin] |
| <a id="r12-21"></a>R12.21 | The notification is unbuilt ([section 4.1][s4.1]). An account wall or a checkpoint raises 1 notification and a banner on Applications and People, and the user clears it in their own LinkedIn session outside the app | Requirement, linkedin-addon section 6.5 |
| <a id="r12-22"></a>R12.22 | An invite carries the referral ask in its note by default, inside the note's 200 characters. A bare invite, with the ask sent as a message after the accept, happens in 2 cases: the candidate asks for a bare invite, or the month's invite notes are spent ([R12.5][R12.5]: 3 per 31 days on a free account) | Decision, maintainer, 2026-12-15, the screen review, round 2; [design section 6.1, the notes][notes] |
| <a id="r12-23"></a>R12.23 | Each reply from a person asked for a referral is read by the AI model on its own, and labelled yes, no or other (a question, or a request such as "send me the job link"). Each label is 1 History row for that person, with a quote of the reply's first line, so 2 yeses make 2 rows. A reply the model can't label is "other", shown with its quote. [R12.14][R12.14]'s who-wrote-last stage still moves the contact | Decision taken by the agent, 2026-12-17, answering the maintainer's question in the screen review, round 3. Fact: the screens showed "said yes" and no requirement read a reply's meaning |
| <a id="r12-24"></a>R12.24 | Unbuilt ([section 4.1][s4.1]). With the switch "Also find jobs people post on LinkedIn" on, off by default, the app searches LinkedIn posts for the candidate's titles, at the pace of its other LinkedIn work, and the place filter runs after. A post that links a job the app already has adds the poster to that job. A post with no link makes a new job. A post becomes a job when it names a role, an employer and a way to apply. The job shows in Discover like any other, with the source "LinkedIn post", and goes through the same score and tailoring. Only the apply step differs: a link in the post opens that page for the Applier, and "message me" sends the poster 1 message, counted in the same limits as a referral ask. The app drops a post that asks for a fee, moves the talk to Telegram or WhatsApp only, or comes from a profile under 30 days old or with no job at the named employer. A model check reads every other post with a prompt of labeled scam and real posts, and drops one that asks for ID or bank details before an interview, or promises pay far above the title's range. Each drop is an Activity row with its reason. The prompt's examples are a fixture set the tests score (maintainer, round 6) | Decision, maintainer, 2026-12-20, the screen review, round 4 |
| <a id="r12-25"></a>R12.25 | Unbuilt ([section 4.1][s4.1]). A job from a LinkedIn post shows the poster above the Fit card: their name, their role at the employer and since when, and the way the post asks the candidate to apply. Its last autopilot step names that way, such as "Message Kavya S., as the post asks" | Decision, maintainer, 2026-12-20, the screen review, round 5 |
| <a id="r12-26"></a>R12.26 | A job's Referral step has "Add a referrer": a name, an email or phone, and the box "They said I may use their name". Only a referrer saved with the box ticked lets [R11.38][R11.38] answer Yes with that name | Decision, maintainer, 2026-12-20, the screen review, round 6 |

### 4.1 Rows with no code yet

On 2026-12-31 these rows are unbuilt, or the half named here is. An unbuilt row has no test, and the last column says why none can exist yet. Every other row above has code and a test.

| Row | What is unbuilt | Why no test can exist yet |
|---|---|---|
| [R12.4][R12.4] | Both job searches | A test reads recorded pages, and 2 of the signed-out ones are not recorded: 1 job, and a search with no result. The signed-in one needs a recording of a signed-in results page |
| [R12.18][R12.18] | The read of the employer's own apply link | It needs a recording of a signed-in job page |
| [R12.19][R12.19] | Easy Apply | It needs a recording of its steps, up to the review |
| [R12.20][R12.20] | The model that names a page no rule knows. The rules are built | No code asks the model yet, so a test has nothing to run |
| [R12.21][R12.21] | The notification. The banner is built | A notification is an unread thread of Casey and a notification of the system ([`ui.md` section 6][s-notdrawn]). No run can write in a thread yet ([R13.16][R13.16]), and the app has no code for the system's own |
| [R12.24][R12.24] | Jobs from posts | It needs a recording of a signed-in search for posts. The scam check needs real posts with a label, and nobody has collected any |
| [R12.25][R12.25] | The poster on a job | The poster comes from the posts of [R12.24][R12.24] |

## 5. Design

### 5.1 The crate boundary

- `crates/people` holds the messages between the app and the module of a people site, as plain data ([`message.rs`][people-messages]). The core has it in every build.
- `crates/linkedin` is in a build only with the feature `linkedin`, which is on by default. Without it, the app has no module, and `people.get` names no site.
- 1 request runs over 1 pair of channels. The module sends `Progress`, `Browser`, `Result` or `Error`. The app sends how the last act went, or `Cancel`. A panic in the module ends its operation, and nothing else.
- A `Browser` message names 1 act: open an address, read, wait, click, `Send`, type, turn the wheel, let time pass or `Spend`. The app runs it in a tab of the candidate's own profile. The module has no other way to the network, the disk or a clock.
- `Send` is a click that can send an ask, and a point of no return. The app finds the button and moves the mouse onto it. Then 1 write reads the switch for asking, the candidate's limits and the site's pauses, counts the send and marks the ask as going out. The module works out the limits for the candidate's choices, so the app asks it right before that write, and asks again if the write finds other choices. The press follows that write with nothing between them. The app presses nothing when the switch is off, a limit is spent or a pause is on, so the module can't send what the app did not count. `Spend` counts a search or a profile by the same write.
- After each `Send` the module reads the page before it does anything else ([section 5.2][s5.2]).
- `Unsent` says that the page proves the last `Send` sent nothing. The app takes back the mark and the count, and refuses it in a run that made no `Send`.
- The core is the only database writer. A `Result` carries records, and the core writes them.
- Outside the crate, the site has no name. The core and the UI take its name, its address and the path of its list of sent invites from the module.

### 5.2 The crate

`crates/linkedin`, a Rust library:

| Module | Job |
|---|---|
| `lib` | 1 request in, 1 result out |
| `session` | Whether the candidate is signed in, and the wait for their own sign-in |
| `people` | The companies that a name can mean, and the people at 1 company by role. The search is the one that the company's own page links to. It opens no profile |
| `send` | An invite with or without a note, a message, and the read that settles each |
| `inbox` | Who wrote last in the newest chats, who accepted last, and the lines of 1 chat |
| `pacing` | The limits of [R12.5][R12.5] for the candidate's choices |
| `human` | The rest between 2 sends, the typing, the mouse's way and the wheel |
| `router` | What an address, a status or a warning says about the account |
| `link` | The module's end of the channel: the 3 tries of [R12.8][R12.8], and the look at a page before an act |
| `page.js` | The readers of a page, 1 function each |

The crate reads what the pages show, and calls none of LinkedIn's internal API. It is new code. It takes rules and numbers from the old app, and no file is a translation of an upstream file, so no file has an upstream header. Job search, the apply link, Easy Apply and posts have no code yet.

A page that does not show what the module waits for within 20 s ends the run as `site_changed`, as a page that shows something else does. The run names what it missed. A slow page and a changed one can look the same, so both have the 1 reason, and the app waits a day.

The site puts other pages in frames of the page the app opened. The recorded profile has 3 of the same origin ([`PROVENANCE.md`][recorded-page]): an advertisement, a picture, and a second page of LinkedIn that nobody sees. So a read takes its answer from the page itself, and never from a frame. 2 reads look in every frame. One looks for a warning. The other looks for the name of the signed-in account, because the top bar stands in the second page:

- The name is the one on the "Me" button of that bar, which opens the account's own menu. The app takes it from nowhere else. On 2027-01-01 it took the name of the first picture in any top bar, and showed a company from an advertisement as the account.
- For 163 ms the button said `{:memberName}`, until LinkedIn filled it in. The app waits while a name holds a brace.

A run that ends in one of these 2 ways keeps the page: the text it missed, what the page holds and a picture, in `people-pages/` of the data folder. The newest of each kind stays, and `people.disconnect` deletes them all.

The `send` module follows the rules the lab's sends taught ([design section 6.4][s6.4], Fact (lab) [[E28]][ev28], [X37][x37]):

- The click alone completes a send. With the driver and Chrome killed 300 ms after the click on "Send without a note", the invite still reached the Sent list. So a send stays `sending` until a read of the Sent list settles it.
- 1 function makes each click that can send. After the click it reads the page until 1 of 2 things shows, for 20 s at most. Then it lets 1 to 3 s pass and reads the page for a limit 1 more time, because LinkedIn can show "Pending" before its server has answered (Hypothesis).
  - A warning that [`router`][linkedin-router] knows. A limit proves that the click sent nothing, so the module says `Unsent` and ends with the limit, and all sends of that kind wait. A restriction or a check is no such proof, so the ask is settled by reading.
  - The sign that the click did its work: the form after Connect, "Pending" on the person's profile after an invite, and a chat whose box no longer holds the ask after a message.
  - If neither shows, the run goes on to the read that settles it.
- Nobody has recorded LinkedIn's limit dialog, or a profile right after a send. In 14 of 14 recorded sends the page had no dialog 3 to 4.5 s after the click, and 19 of 19 profiles of invited members showed "Pending" on a later visit ([the count][after-send]). A limit dialog with words that `router` does not know stops nothing. This limit is known.
- A warning is the text of an alert or a dialog. The messages in a chat are no warning, because a person can write "I reached my limit" in one.
- Connect opened a form in each of the 16 invites that the lab recorded. No record shows that it can't send on its own, so the app counts it as a click that can send (the manager, 2026-12-31).
  - If the form comes, names the person and offers its send button, the module says `Unsent`. The candidate can then still stop the ask, and a failure in the form puts the ask off by a day.
  - If no form comes, `send` reads the Sent list. An invite that stands there counts, and it has no words, because its note never went out. The ask then follows the accept as a message.
  - With no trace of it there, that read is the first of the 3 ([section 5.4][s5.4]), and nobody sends the ask again.
- Some members accept an invite only from someone who knows their email. Their form asks for the email and disables "Send without a note", as 1 of 5 members did. `send` reads the form before the send, records the reason, and moves on.
- The profile is the main route. 0 of 5 members, all 3rd-degree or further, offered Connect on a search card, and 4 of 5 profiles hid Connect in the "..." menu.
- A profile names its person in the title of the tab and in a heading, and the 2 have to agree. The degree, "Pending", "More" and "Message" are read in the card around that heading. The page also lists other members, with a degree and buttons of their own.
- A search card can name a second person, a connection in common. In the lab's 112 recorded cards, 13 of the 125 links to a person were of somebody else ([the count][cards-count]). So a card gives 1 person, the owner of its first link. Each of the 112 cards starts with that owner's name and has 1 degree. So the app takes nobody from a card with 2 degrees, and nobody from a card that starts with another name than its first link. A member with a hidden name has such a card: "LinkedIn Member" has no link, and the connection in common has one.
- `send` clicks only the invite link of the person that the ask was written to, on the page or in the "..." menu. That link goes to `/preload/custom-invite/` and names the person's own handle in `vanityName`, as in X37, where 10 of 10 invites reached the right person. A name does not decide it, because the profile's side list offers Connect for other members, and one of them can have the same name. `send` also clicks only an element drawn at its own centre, because a hidden sticky header copies the profile's buttons.
- The form that opens has to be theirs before each key of the note and in each event of a press. 4 things have to hold then, and if 1 does not, the app presses nothing more:
  - It is the only invite form that is open.
  - It named the person, with the whole name of their profile, and never anybody else. 15 of 16 recorded forms do so, in the sentence "Personalize your invitation to NAME by adding a note" ([the count][invite-forms]). The other one asks for the email, which stops the send too.
  - The address of the page and the name on it are theirs. The address stays `/in/` with their handle while the form is open, in each of the 5 recorded invites from a profile.
  - Before each key the field holds the start of the note and nothing else. At "Send" it holds the whole note.
- After "Add a note" the form names nobody, in the 1 such form that is recorded. So the app watches the form from its first look on, and keeps each name that the form shows, also between 2 looks. It types and presses only in a form that showed the person's name and no other one. Hypothesis: LinkedIn keeps the form when "Add a note" is pressed, because both recorded texts have the same frame, from "Dialog content start." to "Dialog content end.". If LinkedIn puts a new form there, no invite with a note goes out, the run ends as `site_changed`, and it keeps the page.
- A form gives no address. So a form for a namesake, open on the person's own page, looks the same as theirs. This limit is known. It takes a press on the Connect of that namesake to open one, and the app presses the person's own alone.
- If the page turns the form to another person and never shows that name, the app can't know it. The form with the field names nobody, so it looks the same for both people. The app then types the note there and presses "Send", and the other person gets the whole note. This limit is known too. It needs a page that changes the person behind an open form, while the address and the name on the page stay. No record shows LinkedIn doing this, and the manager accepted the limit on 2 January 2027.
- 1 more rule would stop a part of these cases: the app types only into the first field that the form showed. It is unbuilt. If LinkedIn puts a new field in place while the form loads, the rule would stop every invite with a note, and nobody knows if LinkedIn does that. So right before the first key the app writes to its log how many fields the form has shown. If the first real invite shows 1, the rule goes in.
- If the page has a Connect that fits none of these rules, `send` stops as `site_changed` before it counts the invite. A page with no Connect for the person ends as "no invite".
- The person's own "Message" is a link to `/messaging/compose/` with no `aria-label`, in 4 of 4 recorded sends. The links of the side list are labelled "Message NAME". `send` takes the 1 address that the links with no label share, before it counts the message, and stops as `site_changed` if there is none or more than 1.
- Before an invite and before a message, `send` compares the name on the profile with the name that the candidate saw. If they can be 2 people, the ask ends as `another_name`, and the candidate reads that the profile has another name now. 2 names are 1 person's if their first and last words are the same and the shorter one's words stand in the longer one in the same order. Titles, signs and the words after a comma do not count, and the 2 Unicode forms of a letter such as "é" are equal. So "Rhea Nair" and "Dr. Rhea Kiran Nair, PhD" are 1 person. "Rhea Nair Kumar", "Rhea N." and "Rhea" stop an ask to Rhea Nair. Hypothesis: some members show strangers only the first letter of their last name. After such a member accepts an invite, their profile has the whole name, and the message stops here.
- The app writes each ask to 1 handle, the last part of the profile's address in the search. Before an invite and before a message, `send` compares the address of the page with that handle. If the address leads to another handle, nothing goes out, the ask ends as `profile_moved`, and the candidate reads that the profile moved. A member who only renamed their address looks the same as another person with their name. Only a member id can tell the 2 apart, and the search gives none: it links to people by handle ([the count][handle-count]). So the app stops in both cases.
- A message step closes every open chat window before it opens a composer, and confirms the send by reading the thread. In X37, 3 of 4 asks typed into a second chat box were never sent. If 10 closes leave a chat open, the step stops as `site_changed`.
- The app writes only in a chat that names the person and nobody else. Outside the messages, only these may stand over the box:
  - A text is the person's name, the headline of their profile, or 1 of a few words: "New message", a degree, "Mobile", "Active now", "43m ago", "Write a message…". The headline is the paragraph after the block with the name and the degree. If the profile has no such paragraph, no headline counts. Nothing else of the profile card counts, because the card names other people too, such as a mutual connection.
  - "(He/Him)", "(She/Her)" and "(They/Them)" count right after the name, where the lab's picture has them. A member can also write pronouns of their own. Anything can stand there, a name too, so such a text stops the ask. This limit is known.
  - A day counts in the list of messages, because the pictures have "TODAY" between the person's card and the first message. A day is "TODAY", "YESTERDAY", a day of the week, or a date such as "DEC 30" or "DEC 30, 2025". The pictures show "TODAY" alone, so the other forms are a Hypothesis.
  - Every link leads to the person's profile, and the candidate can see at least 1 of them. A link names the handle that the ask was written to, or the member id of the person's own "Message" link, because LinkedIn can write a profile's address with either. The app reads that id before it presses "Message".
  - A picture has the person's name as its text, or no text.
- A second name, "+1" and a word that the app does not know all stop the ask. So does a second chat with the name. A hidden name does not count.
- The name alone never decides, because 2 members can have the same one. So a chat with no link stops the ask, and so does a link to any other page, such as the profile of a member in LinkedIn's product for sales. At each look the address of the page also has to name the handle that the ask was written to. Nobody knows if each real chat has the link, because no page with an open chat is recorded. If one has none, the app sends nothing there.
- The app types "é" and each letter like it as 1 character. A PDF can give such a letter as 2 characters, "e" and an accent mark. After the first of the 2, the box would not hold the start of the ask.
- The app types for up to 45 s. It looks for that chat before each key, and again in each event of the key, before the page gets the event. If another chat stands there by then, or another field has the keyboard, the page gets no key from then on.
- 1 letter can still go into another field. This limit is known. `textInput` is the last event of a key before its letter lands. If the page's own code moves the keyboard to another box while it handles that event, or turns the chat to another person, the app's last look is over. The letter then stands in the other chat, unsent, and the app types no other one.
- The app types only while the box holds nothing but the start of the ask. So a draft of the candidate's that comes into the box late stays as it is, and the ask waits a day.
- Right before "Send" the app reads the box again, and it reads the box once more at each look of the press. If the box does not hold the whole ask, nothing goes out, and the ask ends as `text_changed`. If the ask starts with what the box holds, that is the app's own text, so the app clears the box. It leaves any other text there.
- "Send" and the press itself look for the chat in the same way. The app looks in the same step that ends with the press. After that look, Chrome gets 2 messages: the button goes down, and it comes up. The page's own code runs only after the app has looked again in each of those events. If the chat changed by then, the page gets no click, and the ask is settled by reading.
- Each event of the press has to land on the button that the app chose, or on what stands in that button, such as its text. If the page moves in that moment, another "Send" can slide under the mouse. Then the page gets no event of the press from the first one on that landed elsewhere, also if the right button comes back. The ask is settled by reading.
- Every other press on LinkedIn gets the same looks: "More", "Add a note", "Message", a line of the inbox, and the button that closes a chat. So none of them can land on a "Send".
- 1 way to another person is left. This limit is known. If the page's own code puts another chat or another form in place while it handles the click itself, the app's last look is over.
  - LinkedIn then sends the whole ask, with the greeting that names the person it was written to. The member of the other chat gets it. Which member that is depends on the page alone.
  - The app then reads the asked person's own chat and does not find the message there. It looks 3 times in all, at least 10 minutes apart, and the row says that it looks.
  - After the third look the row says "Not confirmed", and that the app found nothing and never sends an ask twice. The message counts against the limits.
  - The app does not notice that another member got the message. So it says nothing about that, and it keeps no page.
  - The lab shows this on 2 made pages, 1 with the change in the button's own click and 1 in the document's ([the run][press-run]). Nobody knows if LinkedIn's page ever does it, because no page with an open chat is recorded.
- An ask that stops at a wrong chat waits a day. After the second such stop it ends as `wrong_chat`, and the candidate reads why. Each stop keeps the page with the chat, so 1 stop shows every word over the box.
- The app knows the site's words in English only. On an account in another language, such as German or Hindi, the profile's degree or the "Message" link has words that the app does not know. The run stops there as `site_changed`, before it types or sends, and its text names the language. Connect is found by its address, so the app reads the degree first, and presses nothing without it. This limit is known.
- To read a thread the app needs less: exactly 1 chat names the person, whatever else stands over the box. A reading sends nothing.
- No page with an open chat is recorded. The words over the box come from 5 pictures of the lab's sends (X37), and "Active now", "(She/Her)" and "(They/Them)" are Hypotheses. So this is unproven on a real page.
- A chat that holds a draft of the candidate stays as it is, and the ask waits a day. The start of the ask's own text is no draft. The app left it there when it stopped between the typing and the click.
- A message counts as sent only if it is the last line of the thread, and ours ([R12.10][R12.10]). The app writes to a person once, so a last line of ours with the ask's words is newer than the attempt. If the person has answered by then, the look ends as "not there", the app never sends the ask again, and the reply still counts.
- After a send that broke past its point of no return, the next one waits 15 minutes, the longest rest of [R12.11][R12.11]. An app that died there waits the gap that the write before the click kept.
- A LinkedIn name is never split on its first space. X37's runner greeted "G Arun Kumar" as "Hi G,".

### 5.3 The tables

[`0044_people.sql`][people-sql] makes them:

| Table | What a row is |
|---|---|
| `people_account` | The 1 account: its state, the member's name, when the app last read it, when the next ask may go out, and the candidate's choices |
| `people_pauses` | 1 signal of the site ([R12.7][R12.7]): its kind, what the account had done by then, and until when the app stays away |
| `contacts` | 1 person on the site, for every application |
| `people_employers` | Which company an employer is ([R12.13][R12.13]), or the companies that the candidate picks from |
| `referrals` | 1 application that asks for a referral: since when, the next page of the search, the phrase about the candidate, and when its wait ended |
| `referral_people` | 1 person found for 1 application, and their role for that job |
| `referral_asks` | 1 invite or 1 message, with its exact words and its state. An index allows a person 1 live ask of each kind |
| `people_spends` | 1 act that a limit counts |
| `replies` | 1 reply, with its quote and its label |
| `referrers` | The 1 person outside the site whom the candidate entered for a job ([R12.26][R12.26]) |

The effective limits are computed by the crate from the candidate's choices on every request. The core shows them by asking the crate, so the number on screen is the number enforced (Python fix 7).

### 5.4 Operations and the plan

7 kinds of operation do the work. The first 5 share the lane `people`, which runs 1 at a time.

| Kind | What it does |
|---|---|
| `people_sign_in` | Shows the site's own sign-in page to the candidate until they are through, for 15 minutes at most |
| `people_check` | Reads whether the session works |
| `people_find` | Looks up the company, then finds up to 1 page of people there |
| `people_send` | Sends 1 ask, or looks for one that may have gone out |
| `people_read` | Reads who accepted and who replied |
| `referral_pitch` | A model picks what the asks say about the candidate: 1 line of their resume, the work and the employer. All 3 come from 1 entry of the resume, which is 1 job, project or school with its lines |
| `referral_reply` | A model labels 1 reply ([R12.23][R12.23]) |

`people::watch` decides what runs next. It reads everything from the store each time something changes, and at least once an hour, so a crash loses nothing. Its rules, in [`plan.rs`][people-plan]:

- An application asks for referrals after the candidate or Casey presses "Apply with referral". It moves to "Seeking referral".
- The app asks the nearest people first, and among those the hiring manager, a peer, a recruiter and the leadership, in that order ([R12.16][R12.16]). It asks as many as the candidate chose.
- The first ask after a sign-in waits 20 minutes.
- An ask that may have gone out is looked up after 10 minutes, 3 times at most. It is never sent again. A look that ends in any other way than by an answer counts too: a limit on the page, a changed page, a cancel, or a run that broke. Only a stop of all work does not count, because its own end is the wait.
- A limit belongs to the kind of the run that met it: an invite, a message, or a look for one of them, else the searches. If the read at the end of a limit meets one, it belongs to the kinds whose limit has just ended. It lowers no cap a second time, because the count that drew it is the one from before.
- At the end of a limit the plan reads the session. Until a read finds no limit, no work of that kind is due, and the plan tries the read once an hour.
- The app reads the replies every 6 hours while an ask is out.
- The inbox names people and nothing else. Of 2 people with the same name, the one asked last has the thread.
- The answer to "which company is this employer" is kept under the employer's own job board, else under its name. The host of a job's link is no key, because employers share one: Lyft's jobs stand on app.careerpuck.com.
- A note that passes 200 characters loses the work first, then the sentence about it, then the end of the job's title.
- The wait of an application ends when somebody answers yes or asks something, when nobody is left to ask, or when the chosen days are over. The days count from the first ask that went out, and from the press while none did. The app then queues the form, unless the candidate finishes it by hand.
- "Apply now" ends the wait at once. A run of Casey's that only fills the form leaves the wait on.

**Where each word of an ask comes from.** A model picks only the 3 parts of `referral_pitch`, and [`pitch.rs`][people-pitch] checks them before the app keeps them:

- The work stands side by side in 1 line of the entry, or is 2 or more such pieces joined with commas or "and".
- The employer stands in the lines that head that entry, in the resume's own spelling.
- A line with no such head is refused, such as a list of skills.

The model can answer 3 times. After the third refused answer the run fails with `gate_failed`, and no ask of that application goes out. The rest of an ask has no model behind it. The sentences are the fixed ones of [`words.rs`][people-words], the role and the company are the job's own, and the first name is from the person's card in the search. The app types a line break as a space, because a site can send a message at a line break.

**1 switch for both asks.** In v0.1.0 the choice `asks_first` is the autopilot of the invite and of the message ([R12.17][R12.17]). While it is off, no plan starts an ask. The write right before each click that can send reads it again ([`site.rs`][people-site]). So an ask stays unsent even when its text stands in the form and the mouse is on the button, and its run ends with `people_off`.

**Who refers the candidate.** A form that asks about a referral gets its answer from the job's own record ([R11.38][R11.38]), in this order:

1. The person whom the candidate entered, if the box "They said I may use their name" is ticked.
2. The first person whom the app asked for this job and who said yes. A later "no" of the same person takes the yes back.
3. Nobody. The form gets "No". A text field that asks for the name of that person gets "N/A" if the form requires it, and stays empty if not.

If the form wants a detail that the record lacks, such as the referrer's phone number, the app leaves an optional field empty. A model answers a required one from the same record. The app never asks the candidate, because it would keep the answer and give it to the forms of other jobs. "How did you hear about us?" is another question, and its answer stays as it was.

### 5.5 Actions

| Action | Cost, reversibility | What it does | Casey |
|---|---|---|---|
| `people.get` | Free, Read | The account: its state, what stops it, the limits and what is used, the choices | Yes |
| `people.connect`, `people.disconnect` | Free, ReversibleWrite | Opens the sign-in page, or forgets the session with its cookies | Only the user |
| `people.check` | SiteMeter, Read | Queues `people_check` | Yes |
| `people.resume` | Free, ReversibleWrite | The candidate's Continue after a check of the site ([R12.7][R12.7]) | Only the user |
| `people.set` | Free, ReversibleWrite | Changes the choices for the asks that it names, and sets 1 limit by hand ([R12.3][R12.3], [R12.5][R12.5], [R12.22][R12.22]) | Every choice but 1, unless the chat is read-only. Only the user turns the asks on or off, as they turn the account on or off. Casey sets the plan, the risk, the note, the number of people, the days and a limit, because [R13.2][R13.2] wants no trip to Settings for a number that the candidate asked Casey for |
| `referrals.start` | Application, Irreversible | "Apply with referral" on 1 job. It refuses while no account is connected or asking is off ([R12.17][R12.17]) | Only while "Submit on autopilot" is on, and in no chat that sends nothing ([R13.6][R13.6]) |
| `referrals.list` | Free, Read | Each application with its people, their asks and replies, and when it goes out | Yes |
| `referrals.discover` | SiteMeter, Read | Queues `people_find` for the next page. It asks again which company an employer is when the answer was "None of these" | Yes |
| `referrals.resolve_company` | Free, ReversibleWrite | The candidate's answer to that question ([R12.13][R12.13]) | Yes |
| `contacts.sync` | SiteMeter, Read | Queues `people_read` | Yes |
| `contacts.never_ask` | Free, ReversibleWrite | Keeps that a person gets nothing, and stops what was queued for them | Yes |
| `asks.stop` | Free, ReversibleWrite | Stops 1 ask that did not go out yet | Yes |

No action sends 1 ask by hand ([R12.17][R12.17]).

### 5.6 The UI

The screens are [`ui.md` sections 4.7][ui-47] and [4.11][ui-411]. This table names what no board draws, or draws in another way:

| Where | What the app shows | Why |
|---|---|---|
| Referrals, a job whose employer can be 2 companies | A card in place of "Find 10 more people": "Which company is Kelpie Pay on LinkedIn?", 1 button per company with its trade and city, and "None of these" | [R12.13][R12.13]. No board draws it. It has the look of the card for a mailed code |
| The sign-in sheet | The site's own page inside a dialog, with the candidate's hands on it | The candidate signs in inside the app. The board opens a second window |
| Onboarding's step 7 | The 2 lists and the risk line of the Referrals screen, and the same sign-in sheet. No switch for posts | The app reads no posts yet ([R12.24][R12.24]) |
| "Years there" | "Not known" | The search card does not say it, and the app opens no profile for it |
| "2 hours ago" | The time, such as "10:09 AM" | A time stays true while the screen stands open |
| "Resets Jan 1" for invite notes | The day the next note is free | The limit counts the last 31 days, not a calendar month |
| "Apply with referral" on a job | Hidden while no account is connected or asking is off | The press would be refused ([R12.17][R12.17]) |
| Settings, Referrals | 2 more rows, for the plan the candidate pays for and how much of the limits to use, and a group with 1 number field for each limit | [R12.5][R12.5] |
| A banner on every screen | A sign-out, a check, a limit or a restriction, with what the candidate does next. With limits on 2 kinds of work it names both, each with its end. Once the end of a pause of all work has passed and the app has not read the site yet, the banner says "That pause is over. The app goes on once it can read LinkedIn.", and "Check now" in Settings is on. For a limit it says "Invites go on once the app can read LinkedIn.", and the same for messages and searches | [R12.21][R12.21], [R12.7][R12.7] |
| "Find 10 more people" while the site or the app's own limit takes no people search | The button is off, and "Next search: Jan 9, 12:00 PM" stands beside it. The core tells the screens when that time passes, and the button is on again. After a limit it stays off until the app has read the site | [R12.7][R12.7] |
| The strip with the limits, while a pause stops a kind of work | "paused" in place of "1 left", and the day when the pause and the app's own limit are both over | "1 left" is false while nothing goes out ([R12.7][R12.7]) |
| The windows of a limit | "6 of 13 in 24 hours", "in 7 days", "in 31 days" | The windows roll ([R12.5][R12.5]), so "today" is false |
| A limit in Settings that a signal lowered | The estimate or the candidate's own number, and "For now the app stops at 10, because LinkedIn showed a limit." | Both numbers count, and the lower one holds ([R2.29][R2.29]) |

## 6. Tests

| Test | Kind | Proves |
|---|---|---|
| [`site_name_check.py`](../../.github/scripts/site_name_check.py) fails on a planted "linkedin" outside the crate, in any case. The app built with the feature off holds neither the site's address nor the crate's name. The candidate's own profile link, which employers' forms ask for, is in every build | CI | [R12.1][R12.1] |
| The protocol: request, progress, result, error, cancel; a panic in the module mid-request ends its operation and nothing else | Rust integration | [design section 19.4][linkedinplugin] |
| Caps at free and 100% equal [R12.5][R12.5]'s table; each membership and risk change; a number of the candidate's own in place of a limit | Rust unit | [R12.5][R12.5] |
| A limit set by hand stands until the candidate empties it or changes the plan. 0, 1,001 and a window that the app does not count are refused | Rust integration, and UI, vitest | [R12.5][R12.5] |
| Charge and refund: a send that lands and then times out keeps its charge; a limit dialog right after the click refunds, and a limit on the Sent list does not | Rust integration, in a real Chrome | [R12.6][R12.6] |
| A limit dialog comes after each of the 3 clicks that can send: 400 ms after Connect, after "Send without a note" and after "Send" in the form, also after "Pending" showed, and after "Send" in a chat. 1 click goes out, the count comes back, and the next ask of that kind waits 7 days. A message in the chat with the words of a limit stops nothing | Rust integration, in a real Chrome on the recorded profile with a hand-made form and chat, and with the answers of `page.js` in a script | [R12.6][R12.6], [R12.7][R12.7] |
| A limit that the candidate lowers, or a pause that starts, while a send is on its way: the page gets no click and nothing is counted. The same for a search | Rust integration, the send in a real Chrome | [R12.6][R12.6], [R12.5][R12.5] |
| With the clock standing still, a look that meets a limit, a 429, a changed page, a cancel or a module that dies opens 1 page. The third look ends the ask as not confirmed | Rust integration | [R12.7][R12.7] |
| After a limit, no invite goes out while the read of the site fails or shows the limit again, and 1 goes out after a clean read | Rust integration, in a real Chrome | [R12.7][R12.7], [R2.28][R2.28] |
| The strip names no room and no day before the end of a pause | Rust integration, and UI, vitest | [R12.7][R12.7] |
| A count leaves its window at the millisecond the window is over. Acts after "now" count when the clock went back. A disconnect forgets no count. A restriction for good ends at no time. A limit met while the app looks for an invite is a limit on invites. A limit by hand lands in its own window | Rust unit and integration, and UI, vitest | [R12.5][R12.5], [R12.7][R12.7] |
| The pauses with a fake clock: a 999 pauses 1 hour and a repeat 2; a limit dialog with no stated time pauses 7 days; a restriction repeated at day 10 pauses 14 days; a checkpoint ends on a working session check and Continue on the prompt, and Not now keeps it paused; a permanent restriction never lifts | Rust unit | [R12.7][R12.7] |
| 3 presses on "Find 10 more people", a read of the replies and a check of the session, then a 429, a restriction, a limit on searches, a checkpoint or a sign-out in the first run: no page opens after it, but a limit on searches leaves the read and the check alone. Later all 3 searches run with no press. During the pause, 1 application is archived, 1 search is cancelled and asking is turned off: only the searches that somebody still wants run after it. An application that is archived while its search is queued gets no search | Rust integration, and each case of who wants a search in a Rust unit test | [R12.7][R12.7] |
| An answer about the account that was read before a sign-in ended says that the sign-in is open. So it never shows the old account as if no sign-in went on | Rust unit | [R12.3][R12.3] |
| A search that the site stopped runs again at once after a new sign-in. A quit in the middle of that repeat leads to 1 more repeat, and a quit in that one to none | Rust integration, and Rust unit | [R12.7][R12.7] |
| The screens hear 1 time when the next search, the next ask or the end of a pause comes, at that millisecond and not before. With the end of a pause behind it and the site not read, no screen names that time, and "Check now" is on | Rust unit. The texts and the button: UI, vitest | [R12.7][R12.7] |
| With 2 pauses of all work open, the app reads the session at the end of the later one. With a limit and a pause of all work, the account names the pause alone | Rust unit | [R12.7][R12.7] |
| The app queues a repeat only if it is still due at that write, and for the candidate or Casey, whoever asked first | Rust unit | [R12.7][R12.7] |
| The account names each kind of work that met a limit, with its own end, and when it takes the next people search. 6 searches and a limit lower the cap to 5, so the next press is refused until 2 of the 6 are 31 days old. A message waits during a limit on messages while an invite goes out. A restriction lowers the limit on invites from 13 to 8 a day after 10 invites | Rust integration, the message and the invite in a real Chrome. The button and the banner: UI, vitest | [R12.7][R12.7], [R12.5][R12.5] |
| Status mapping per [R12.8][R12.8], from recorded responses | Rust unit | [R12.8][R12.8] |
| A profile that answers 404 ends its ask with the reason `person_gone`. The list of referrals still answers, its row says so, and the next person gets their invite | Rust integration, in a real Chrome | [R12.8][R12.8] |
| A search of 1 company: each act is 1 message, and the pauses are acts of their own. A text goes out as 1 act with its whole plan, and the app types it past the limit of a short act | Rust integration, the typing in a real Chrome on a recorded form | [R12.9][R12.9] |
| An invite with a Connect that the app does not know, with a form that names somebody else, and a message on a page with no Message of the person's own: each stops as `site_changed`, and nothing goes out | Rust integration, with the answers of `page.js` in a script | [R12.10][R12.10] |
| On a recorded profile with its 3 frames: the account's name comes from its own button, a template and a missing top bar give no name, no frame says that a form has closed, and the person's name and degree come from their own card. A message starts at the link of that card. Each card of a list gives 1 person, by name | Rust integration, in a real Chrome on a recorded page | [R12.10][R12.10], [R12.16][R12.16] |
| A chat with somebody else gets no letter, and its lines settle nothing | Rust integration, with the answers of `page.js` in a script | [R12.10][R12.10] |
| 34 chats: the app writes in a new chat, in a thread with the person, in a chat with 2 links to them, and in a chat with a headline that is a link or with a picture of the person. It writes in none with no link, a link that nobody can see, a link to another page, 2 pills, a mutual connection of the card, a pill and "+1", a second name, a picture of another person, a link to a namesake, a group, a longer name, 2 chats, another person, or a name that is hidden or stands only in the messages | Rust integration, in a real Chrome on the recorded profile with a hand-made chat | [R12.10][R12.10] |
| The app writes with each of the 3 pronouns after the name, and with a day in the list of messages. It does not write if pronouns stand in another place or are the member's own words, if a day stands outside the list, or if the list shows another text | Rust integration, in a real Chrome on the recorded profile with a hand-made chat | [R12.10][R12.10] |
| A profile whose degree or "Message" is in another language gets no letter and no press. The run ends as `site_changed`, and the ask waits a day | Rust integration, in a real Chrome on the recorded profile, and with the answers of `page.js` in a script | [R12.10][R12.10] |
| A second name over the box stops the ask wherever that name stands on the person's profile card: in a text, a button, a link or under a picture. A profile with another element at the place of the headline gives no headline | Rust integration, in a real Chrome on the recorded profile with a hand-made chat | [R12.10][R12.10] |
| A message goes out in the person's chat. If the chat changes to another person when the mouse moves, or the profile has another name, nothing goes out, and no message is counted | Rust integration, in a real Chrome on the recorded profile with a hand-made chat | [R12.10][R12.10], [R12.6][R12.6] |
| While the app types, another chat opens and takes the keyboard, the chat turns to another person, another chat takes its place, or a second person joins. The other chat gets 0 letters, and the run keeps the page. The ask waits a day, and the second stop ends it as `wrong_chat` | Rust integration, in a real Chrome on the recorded profile with a hand-made chat | [R12.10][R12.10] |
| The page moves to the profile of a namesake on the click on "Message", while the app types, or after the last key. Or only its address moves, or the address moves before the click on "Message" and comes back with the chat of the namesake. The namesake gets 0 letters and no message | Rust integration, in a real Chrome on the recorded profile with a hand-made chat | [R12.10][R12.10] |
| An address that leads to another profile ends the ask as `profile_moved`, with no message counted | Rust integration, in a real Chrome on the recorded profile, and with the answers of `page.js` in a script | [R12.10][R12.10] |
| A chat with a namesake and no link opens first, takes the place of the right one while the app types or after the last key, or holds a note of the candidate. It gets 0 letters and no message, and the note stays | Rust integration, in a real Chrome on the recorded profile with a hand-made chat | [R12.10][R12.10] |
| The page cuts the text with the last key, 400 ms later, or while the mouse moves. Nothing goes out, the box is empty, and the ask ends as `text_changed`. A text that is not the app's own stays. A note that the form cuts is not sent | Rust integration, in a real Chrome on the recorded profile with a hand-made chat, and with the answers of `page.js` in a script | [R12.10][R12.10] |
| An invite goes out with its note, and with none. The form turns to another person right away, 400 ms after it opens, while the app types, after the last key, as the mouse moves or as the button goes down. Or another form takes its place or opens beside it, or the page moves to a namesake with their form. Nobody gets an invite | Rust integration, in a real Chrome on the recorded profile with a hand-made form | [R12.10][R12.10] |
| After "Add a note" the form names another person for 300 ms: in a new text, in the old text with another name, or in a text that was hidden before. Or it does so 400 ms after the last key, with the note back in the field. The other person gets 0 letters and no invite, and the ask waits a day | Rust integration, in a real Chrome on the recorded profile with a hand-made form | [R12.10][R12.10] |
| The app counts 0 fields before "Add a note", 1 after it, 1 while the note goes in, and 2 if the page puts a new field in place | Rust integration, in a real Chrome on the recorded profile with a hand-made form | [R12.10][R12.10] |
| While the app types the note, the page turns the form to another person and writes other words into the field. The app types no letter behind them, and no invite goes out | Rust integration, in a real Chrome on the recorded profile with a hand-made form | [R12.10][R12.10] |
| The page cuts or empties the note 400 ms after the last key, or cuts it as the mouse moves. No invite goes out, and the ask waits a day | Rust integration, in a real Chrome on the recorded profile with a hand-made form | [R12.10][R12.10] |
| A form with a longer name or a part of the name, 2 forms, a form with the field that named nobody before, a form that named another person and then the right one, a field with other words, and a form on another page or under another name get no press. An open chat beside the form changes nothing | Rust integration, in a real Chrome on the recorded profile with a hand-made form | [R12.10][R12.10] |
| The button that closes an open chat turns into the "Send" of a draft as it goes down. The draft stays unsent | Rust integration, in a real Chrome on the recorded profile with a hand-made chat | [R12.10][R12.10] |
| A draft of the candidate's comes into the box after the app has looked. It stays, the app types nothing, and the ask waits a day | Rust integration, in a real Chrome on the recorded profile with a hand-made chat | [R12.10][R12.10] |
| A key goes only into the field that the app's script gives. From the event on in which the script gives another one, or another field or a frame has the keyboard, no field gets a key | Rust integration, in a real Chrome on a hand-made page | [R12.10][R12.10] |
| A button that the page gives away after the app's yes gets no press. If the page gives it away while the button is down, the page gets no click. If another button slides under the mouse before the press, neither button gets an event, also if the right one comes back | Rust integration, in a real Chrome on a hand-made page | [R12.10][R12.10] |
| A press goes through the text or the picture in a button, on the recorded forms of Jobvite, Workable and Teamtailor and on the recorded profile | Rust integration, in a real Chrome on recorded pages | [R12.10][R12.10] |
| An ask with "é" as 2 characters, "e" and an accent mark, goes out whole, with "é" as 1 character | Rust integration, in a real Chrome on the recorded profile with a hand-made chat | [R12.10][R12.10] |
| 2 names are 1 person's only if a title or a middle name is all that differs | Rust unit | [R12.10][R12.10] |
| A chat that never closes ends the message after 10 closes | Rust integration, with the answers of `page.js` in a script | [R12.9][R12.9] |
| A card whose owner has no link gives nobody, and the connection in common on it is no person of the list | Rust integration, in a real Chrome on a hand-made list | [R12.16][R12.16] |
| A wait that runs out names itself and keeps the page | Rust integration, in a real Chrome | [R12.20][R12.20] |
| Casey sets every choice of `people.set` but the switch, and starts a referral only while "Submit on autopilot" is on | Rust integration | [R13.2][R13.2], [R13.6][R13.6] |
| Settle for invites and DMs: each outcome, a last line that is theirs, and a retry of an unconfirmed send that reads first | Rust integration, with the answers of `page.js` in a script | [R12.10][R12.10] |
| The work, the employer and the line of a pitch are of 1 entry of the resume. "payment ledgers" of Kelpie Pay with the name of Corvid Labs is refused, the model answers again, and after 3 refused answers no ask goes out. Words that stand apart in the entry are refused too | Rust unit, and Rust integration | [R12.22][R12.22] |
| An ask has no line break, whatever the title or the name holds | Rust integration | [R12.22][R12.22] |
| With asking off, a queued invite and a queued message both stay unsent for a day. "Apply with referral" is refused to the candidate and to Casey in each kind of chat, and Casey can't turn asking on. Asking turned off while a run has the page open stops the ask before its click, and it goes out after asking is on again | Rust integration | [R12.17][R12.17] |
| Asking turned off in the last write before the app's own, with the mouse on the button: the page gets no click, and the ask goes out after asking is on again | Rust integration, in a real Chrome on a recorded page | [R12.17][R12.17] |
| Connect and the last click are each a `Send`, and a refused one is the last act of its run. The open form gives the first one back, and a run can be cancelled there. A form for somebody else gives nothing back. An ask that no click tried is tried again after a day. A text that the app left in the chat is no draft of the candidate | Rust integration, with the answers of `page.js` in a script | [R12.10][R12.10] |
| An invite that Connect sends with no form counts as the 13th of the day, has its time, has no words, and rests. The 14th waits for the next day. The same for an ask that ends `sent` with no `Send` | Rust integration, in a real Chrome | [R12.5][R12.5], [R12.6][R12.6], [R12.11][R12.11] |
| The read right after a click is the first of the 3 | Rust integration, in a real Chrome | [R12.10][R12.10] |
| With 12 invites counted, an invite opens its form and gives its count back. Another ask takes the 13th. The last click of the first one is refused, and the page gets no press | Rust integration, in a real Chrome | [R12.5][R12.5], [R12.6][R12.6] |
| A module that dies right after a click leaves its ask to be read again, and the next ask still waits for the gap. The end of a send never shortens the gap, and the open form gives it back | Rust integration, in a real Chrome | [R12.11][R12.11] |
| A person who accepted no invite in 60 days is archived, and not on day 59 | Rust integration | [R12.15][R12.15] |
| The note rule: with notes left, the invite carries the ask; with the month's 3 spent, the invite goes bare and the ask waits as a message for the accept; the candidate's own choice of a bare invite does the same. An invite that takes the last note or finds none keeps how many the month had, so a later change of the limit does not change what the screen says of it. An invite that settles after 40 days still knows that its note went out | Rust integration | [R12.22][R12.22] |
| Gap draws: 10,000 samples have the floor, the cap and a shape under 1 | Rust unit | [R12.11][R12.11] |
| Typing plans: a 262-character DM plans about 45 s and a 524-character one about 84 s; consecutive key gaps are never constant | Rust unit | [R12.12][R12.12], [R12.9][R12.9] |
| Company resolution: the only company with the name needs no question. 3 companies ask once, and the answer serves the next job | Rust integration | [R12.13][R12.13] |
| Sync from a scripted inbox: who wrote last decides the stage, and the app reads every 6 hours while an ask is out | Rust integration | [R12.14][R12.14] |
| The plan: the people are asked in audience order, as many as the candidate chose; with asking off, "Apply with referral" is refused whoever asks | Rust integration | [R12.16][R12.16], [R12.17][R12.17] |
| Unbuilt. A fixture LinkedIn posting with an offsite apply link hands that link to the Applier; an Easy Apply fixture fills and settles | Rust integration | [R12.18][R12.18], [R12.19][R12.19] |
| Labels on 4 recorded replies with the fake engine: 2 yeses give 2 History rows, each with its quote; a "send me the link" is other; a reply the engine fails on is other with its quote | Rust integration | [R12.23][R12.23] |
| The router: each rule's fixture. Unbuilt: an unknown page reaches the model fallback (fake engine) and shows its label | Rust integration | [R12.20][R12.20] |
| A job keeps 1 referrer, and refuses a contact that is neither an email address nor a phone number. Without the tick a recorded form gets "No", and with it the name. A yes answers for its own job and for no other | Rust integration, on a recorded form | [R12.26][R12.26], [R11.38][R11.38] |
| The setup's step for the site: what the app does there, the risk, a sign-in, a skip, and an account that did not load. An app built without the module ends its setup at the mailbox, and 2 presses of the last step start 1 scan | UI, vitest, and Rust integration | [R12.3][R12.3], [R4.29][R4.29] |
| The Referrals section of Settings with each state; the Referrals screen with each outcome of an ask; the banner for each stop, on every screen, with the act that only the candidate can do. English, Arabic, axe | UI, vitest | [`ui.md`][ui], [R12.21][R12.21] |
| Live, on the maintainer's logged-in account, per old app D99: find people at 1 company; 1 DM over 500 characters and 1 invite to the maintainer's test profile; a forced kill mid-DM settles by reading; a logged-out job search page | live, the maintainer | [design section 19][brief] done bar |

5 rows are unbuilt and have no test: [R12.4][R12.4], [R12.18][R12.18], [R12.19][R12.19], [R12.24][R12.24] and [R12.25][R12.25]. So are the notification of [R12.21][R12.21] and the model of [R12.20][R12.20]. [Section 4.1][s4.1] says why no test can exist yet.

2 limits of [R12.7][R12.7] are known and stay. Nobody has recorded either page. A limit that the site shows while the app reads the inbox counts as a limit on people searches if no limit has just ended, and the app then tries the inbox again about once an hour. A limit on notes would stop all invites for 7 days, though an invite with no note could still go out.

The `Retry-After` header of a 429 is unbuilt, so the pause is 1 hour, doubled on each repeat. [Design section 7.8][s7.8] wants the time in that header. [Step 9][step-9-commands] allows neither `Network.enable` nor, outside a test run, `Fetch.enable`, and the app can read the header in no other way. No record shows that LinkedIn sends it.

1 signed-in page is recorded: the profile of a connection, with its frames. It proves the reads of the account, the profile, the person's own "Message", the closed form and the names in a list. The other readers of `page.js` follow the lists of controls and texts that the lab kept ([X37][x37]), and no recorded page proves them. A profile of a stranger with its menu open, a page of search results, the Sent list, the inbox and 1 thread close that gap.

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T12.1 | `crates/linkedin` behind its build feature, the message path, the `browser` path, both CI checks | Step 11 | The boundary tests pass |
| T12.3 | Migration 0044 and the core's actions | T12.1 | Dispatcher tests for each action |
| T12.4 | Crate: `session`, `human`, `pacing`, `router`, and the pause rules in the core | T12.1 | The crate's unit tests pass |
| T12.5 | Crate: `people` | T12.4 | Their fixture tests pass |
| T12.6 | Crate: `send` with settle; the core's messages wiring | T12.4 | The settle tests pass |
| T12.7 | Crate: `inbox`, job search (both tiers); the stale-contact archive | T12.4 | Their tests pass |
| T12.8 | The router; the banner; notifications | T12.6 | The router tests pass |
| T12.9 | Crate: `apply_link`, with step 11's Applier taking the link | T12.6 | The offsite-link test passes |
| T12.10 | Crate: Easy Apply on the 2 fill passes | T12.9 | The Easy Apply fixture test passes |
| T12.11 | The tick's outreach half and the autonomy rules | T12.6 | The tick tests pass |
| T12.12 | Settings, Referrals, the Referrals screen, Discover's LinkedIn source; 13 languages | T12.3 to T12.11 | Screenshots, axe clean |
| T12.13 | The live runs | T12.12; the maintainer | Each run recorded on its issue |

## 8. Exit check

1. [Section 6][s6] passes on CI.
2. The live runs are recorded.
3. The feature-off build holds no LinkedIn string.
4. A fresh agent passed the step's pull requests in the Shipping step of the [build flow][build-flow].
5. [`talk.md`][talk] names step 13, task T13.1, as next.

<!-- link targets -->
[R12.1]: 12-linkedin-plugin.md#r12-1
[R12.10]: 12-linkedin-plugin.md#r12-10
[R12.11]: 12-linkedin-plugin.md#r12-11
[R12.12]: 12-linkedin-plugin.md#r12-12
[R12.13]: 12-linkedin-plugin.md#r12-13
[R12.14]: 12-linkedin-plugin.md#r12-14
[R12.15]: 12-linkedin-plugin.md#r12-15
[R12.16]: 12-linkedin-plugin.md#r12-16
[R12.17]: 12-linkedin-plugin.md#r12-17
[R12.18]: 12-linkedin-plugin.md#r12-18
[R12.19]: 12-linkedin-plugin.md#r12-19
[R12.20]: 12-linkedin-plugin.md#r12-20
[R12.22]: 12-linkedin-plugin.md#r12-22
[R12.23]: 12-linkedin-plugin.md#r12-23
[R12.3]: 12-linkedin-plugin.md#r12-3
[notes]: ../docs/design/linkedin.md#the-notes
[R12.5]: 12-linkedin-plugin.md#r12-5
[R12.6]: 12-linkedin-plugin.md#r12-6
[R12.7]: 12-linkedin-plugin.md#r12-7
[R12.8]: 12-linkedin-plugin.md#r12-8
[R12.9]: 12-linkedin-plugin.md#r12-9
[R2.28]: 02-store-and-runner.md#r2-28
[R2.29]: 02-store-and-runner.md#r2-29
[s7.8]: ../docs/design/browser-and-safety.md#78-risk-signals-and-pauses
[step-9-commands]: 09-browser.md#51-the-cdp-crate
[s6.6]: ../docs/design/linkedin.md#66-the-message-and-the-people-who-receive-it
[x27]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#159-x27-signed-out-job-search-at-the-products-volume
[audit20261014-4.2]: ../../../finds-you-jobs/docs/internal/audit-2026-10-14.md#42-aud-3-and-aud-7-a-stuck-browser
[audit20261014-8.12]: ../../../finds-you-jobs/docs/internal/audit-2026-10-14.md#812-the-complete-build-from-0510-to-the-goal
[brief]: ../docs/design/product-and-build.md#19-the-build
[browser-5]: ../docs/design/product-and-build.md#1974-settle-by-reading
[chatagent-3]: ../docs/design/product-and-build.md#131-casey-the-chat-agent
[decisions]: ../docs/design/README.md#18-decisions-made
[linkedinaddon-1]: ../../../finds-you-jobs/docs/internal/linkedin-addon.md#1-what-the-add-on-is
[linkedinaddon-3]: ../../../finds-you-jobs/docs/internal/linkedin-addon.md#3-what-we-measured-in-our-own-code
[linkedinaddon-5]: ../../../finds-you-jobs/docs/internal/linkedin-addon.md#5-corrections-to-the-record
[linkedinplugin]: ../docs/design/product-and-build.md#194-the-linkedin-module
[q-plugin-format]: ../docs/design/README.md#18-decisions-made
[s19.4]: ../docs/design/product-and-build.md#194-the-linkedin-module
[s6]: #6-tests
[spec]: ../docs/spec.md
[talk]: ../talk.md
[ui]: ui.md
[linkedinaddon-6]: ../../../finds-you-jobs/docs/internal/linkedin-addon.md#6-caps-pacing-and-accounting
[linkedinaddon-2]: ../../../finds-you-jobs/docs/internal/linkedin-addon.md#2-why-linkedin-detection-works-the-way-it-does
[R11.38]: 11-applier.md#r11-38
[s6.4]: ../docs/design/linkedin.md#64-ways-to-send-the-ask
[ev28]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/invites-send-paths.md
[x37]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-03-limits-and-facts/README.md#x37-invites-kept-and-the-referral-ask
[build-flow]: ../agents/build-flow.md#the-flow-for-a-build-step
[R12.21]: 12-linkedin-plugin.md#r12-21
[people-messages]: ../../crates/people/src/message.rs
[people-sql]: ../../crates/store/migrations/0044_people.sql
[people-pitch]: ../../crates/core/src/people/pitch.rs
[people-plan]: ../../crates/core/src/people/plan.rs
[linkedin-router]: ../../crates/linkedin/src/router.rs
[people-site]: ../../crates/core/src/people/site.rs
[people-words]: ../../crates/core/src/people/words.rs
[s4.1]: 12-linkedin-plugin.md#41-rows-with-no-code-yet
[s5.2]: 12-linkedin-plugin.md#52-the-crate
[s5.4]: 12-linkedin-plugin.md#54-operations-and-the-plan
[s-notdrawn]: ui.md#6-not-drawn
[ui-47]: ui.md#47-referrals
[ui-411]: ui.md#411-settings
[R12.26]: 12-linkedin-plugin.md#r12-26
[R12.24]: 12-linkedin-plugin.md#r12-24
[R12.4]: 12-linkedin-plugin.md#r12-4
[R12.25]: 12-linkedin-plugin.md#r12-25
[R13.2]: 13-chat-agent.md#r13-2
[R13.6]: 13-chat-agent.md#r13-6
[R13.16]: 13-chat-agent.md#r13-16
[s05-5.7]: 05-discovery.md#57-the-boards-table
[R4.29]: 04-onboarding.md#r4-29
[recorded-page]: ../../fixtures/linkedin/PROVENANCE.md
[invite-forms]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2027-01-01-linkedin-right-person/README.md#what-16-recorded-invite-forms-say
[cards-count]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-linkedin/record/names_in_cards.py
[handle-count]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2027-01-01-linkedin-right-person/README.md#who-a-link-in-the-search-names
[after-send]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2027-01-02-linkedin-limits-2/README.md#what-a-page-shows-after-a-send
[press-run]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2027-01-01-linkedin-right-person/README.md#the-1-way-that-is-left
