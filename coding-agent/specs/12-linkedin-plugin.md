# Step 12: LinkedIn, in 1 crate inside the app

> v0.1 ships the LinkedIn code inside the app's binary, as the crate `linkedin`, with no plugin host and no download ([design section 19.4][s19.4], [Q-PLUGIN-FORMAT][q-plugin-format]). v0.2 moves the code to its own public repo as a separate program, and the host, the signing and the release work go with that move ([`spec.md`][spec] row B10). Open point for step 12's plan: check every requirement below against the design again before code starts.

## 1. Outcome

A user who turns on LinkedIn, and reads what it risks, gets: LinkedIn's job search as a source; the people at a company found for each saved job; referral asks sent as connection notes or DMs, paced and capped, on autopilot and never by the candidate's own click ([design section 18][decisions], the 2026-12-14 screen review); replies read back so the People screen knows who owes the next message; LinkedIn-hosted postings applied to through the employer's own link; and Easy Apply. In v0.1 all of it lives in 1 module inside the app's binary, which runs only after opt-in. Only that module talks to LinkedIn, through the core's browser host.

The design is [design section 19.4][linkedinplugin]. This spec turns it into code, tests and tasks.

## 2. Scope

**In.** The `linkedin` crate behind a build feature, its message path to the core, the core's general tables and actions, Settings, Networking's LinkedIn sections, the outreach half of the autopilot tick. In the crate: the flows, pacing and caps with the escalating pauses, the human-input models, the exception router, Easy Apply and the apply-link read.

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
| <a id="r12-3"></a>R12.3 | LinkedIn is off by default. Turning it on shows the risk notice (what each autopilot risks, on the user's own account, never a claim of safety or undetectability). No typed acknowledgement: the maintainer called it not necessary on 2026-11-26 | Requirement, [design section 19][brief]; old app linkedin-addon Claim 8, D37 |
| <a id="r12-4"></a>R12.4 | Job search runs logged out by default, 10 results a page (136 of 136 search pages in [X27][x27]), a snapshot and a cursor for "Next page" (12 hours), metered at 7 pages an hour ([R12.5][R12.5]). The logged-in search is a separate opt-in that shows its own risk line | Requirement, linkedin-addon section 6.8, Finding 1 |
| <a id="r12-5"></a>R12.5 | Caps resolve from 3 stored choices: membership (free, premium, Sales Navigator, Recruiter Lite), risk percent (10 to 100, default 100: LinkedIn's own estimated limit, so the app never throttles below it; maintainer 2026-10-18) and per-meter overrides. At free and 100%: invites 13 a day and 50 a week; DMs 17 a day and 83 a week; notes 3 per 31 days, 200 characters each (free only. LinkedIn help article 46662, read 2026-10-24, says 3 a month. The old app had 5); profile views 42 a day; searches 250 per 31 days; job-search pages 7 an hour; Easy Apply 30 a day. All windows roll on each action's own timestamp | Requirement, linkedin-addon section 6.2, 6.3 |
| <a id="r12-6"></a>R12.6 | Each send is charged before the browser acts and refunded only on proof it didn't land (LinkedIn's limit dialog, or a verify read showing nothing) | Requirement, [design section 19.4][linkedinplugin] rule 4 |
| <a id="r12-7"></a>R12.7 | Each LinkedIn signal pauses work by the rule of [design section 7.8][s7.8] and step 2 [R2.28][R2.28]: a 429 or 999 pauses all LinkedIn work, 1 hour doubled on each repeat up to 24 hours; a limit dialog pauses that kind of send for the time LinkedIn names, else 7 days; an "unusual activity" screen or an invitation restriction pauses every operation on the account for the time LinkedIn names, else 7 days, doubled on a repeat within 30 days, up to 30 days. A checkpoint stops sends until the session check reads the session as working and the candidate answers 1 prompt, "Continue sending on LinkedIn?", with Continue (maintainer, 2026-11-26). A restriction LinkedIn states as permanent stops that kind of work, and no timer lifts it. After each pause, caps follow step 2 [R2.29][R2.29] and the candidate's risk setting. The 24-hour and 30-day doubling applies in the Safest and Moderate positions only. No pause ends before LinkedIn's own stated time | Requirement, [design section 7.8][s7.8] |
| <a id="r12-8"></a>R12.8 | A 503 or other transient error retries 3 times (2 s, then 4 s) and never enters backoff; a 401 marks the session expired; a 403 or 404 on a profile skips that person | Requirement, linkedin-addon section 6.6 |
| <a id="r12-9"></a>R12.9 | Every flow is a sequence of short lane actions; pauses between profiles (6 to 10 s) are crate-side waits, never inside a lane action. Each typing action carries the deadline its typing plan predicts | Requirement, [design section 19.4][linkedinplugin] rules 1, 2 |
| <a id="r12-10"></a>R12.10 | A connection note's point of no return is the Connect click; its verify read is the profile showing Pending or Connected. A DM's point of no return is the compose box opening; its verify read is the thread's last message being ours and newer than the attempt. Each settles to `sent`, `not_sent` or `unconfirmed` ([design section 19.7, settle by reading][browser-5]), stored on `messages.state` | Requirement, [design section 19.4][linkedinplugin] rule 3 |
| <a id="r12-11"></a>R12.11 | Gaps between sends follow a Weibull draw (shape under 1) with a 30 s floor and a 900 s cap | Requirement, linkedin-addon section 6.4 fix 1 |
| <a id="r12-12"></a>R12.12 | Typing, mouse moves and scrolling follow the carried human-input models: no fixed cadence, real wheel events, 1 kept browser per account | Requirement, linkedin-addon section 3.1 |
| <a id="r12-13"></a>R12.13 | Company resolution keys an employer by its website domain, else its ATS board slug, else its name, and asks the user once when LinkedIn returns several companies; the answer is cached for every later job at that employer | Requirement, old app `company_resolutions`, `company_anchor.py` |
| <a id="r12-14"></a>R12.14 | Contact sync reads the inbox in 1 call and moves each contact by who wrote last (D33); a contact with an unknown degree costs 1 profile view to probe. With invite or DM autopilot on, sync runs from the tick at most every 6 hours; otherwise only on the user's click | Requirement, Python contact sync; the schedule is a Decision taken by the agent, because autopilot DMs need their replies read |
| <a id="r12-15"></a>R12.15 | A contact sent an invite 60 days ago that never accepted is archived | Requirement, old app `archive_stale_contacts` |
| <a id="r12-16"></a>R12.16 | The tick's outreach half: for cards at or above the minimum score, up to 2 discovers a tick (10 people each), drafts for the top `referrals_per_job` candidates in the order of [design section 6.6][s6.6] (1st-degree connections, then people with a tie to the candidate, then 2nd and 3rd degree by role: hiring manager, peer, recruiter, leadership) whose channel's autopilot is on, and a send per finished draft. A send that didn't end `sent` is retried after a day, its verify read first | Requirement, old app `autopilot_op.py` |
| <a id="r12-17"></a>R12.17 | With an invite's or a DM's autopilot off, the dispatcher refuses that send whoever asked, the candidate included: v0.1.0 has no Send button on a draft | Requirement, [design section 13.1][chatagent-3]; maintainer 2026-12-14 (the screen review) |
| <a id="r12-18"></a>R12.18 | A LinkedIn-hosted posting is applied to through its employer's own apply link, read through the LinkedIn session on the LinkedIn lane, then handed to step 11's Applier | Requirement, G9 |
| <a id="r12-19"></a>R12.19 | Easy Apply runs as a LinkedIn operation on the LinkedIn lane, inside its cap, with step 11's 2 fill passes filling its steps and its submit settled by reading the "Applied" state | Requirement, G9 |
| <a id="r12-20"></a>R12.20 | An unrecognized failure goes through the exception router: rules first (`/checkpoint`, `/authwall`, a captcha: account wall; 999, 429, "unusual activity": throttle; a missing control: the page changed; a timeout, a closed target, `net::ERR_*`: transient), the model only when no rule matches, and the label on screen in 13 languages | Requirement, [design section 19.4][linkedinplugin] |
| <a id="r12-21"></a>R12.21 | An account wall or a checkpoint raises 1 notification and a banner on Applications and People, and the user clears it in their own LinkedIn session outside the app | Requirement, linkedin-addon section 6.5 |
| <a id="r12-22"></a>R12.22 | An invite carries the referral ask in its note by default, inside the note's 200 characters. A bare invite, with the ask sent as a message after the accept, happens in 2 cases: the candidate asks for a bare invite, or the month's invite notes are spent ([R12.5][R12.5]: 3 per 31 days on a free account) | Decision, maintainer, 2026-12-15, the screen review, round 2; [design section 6.1, the notes][notes] |
| <a id="r12-23"></a>R12.23 | Each reply from a person asked for a referral is read by the AI model on its own, and labelled yes, no or other (a question, or a request such as "send me the job link"). Each label is 1 History row for that person, with a quote of the reply's first line, so 2 yeses make 2 rows. A reply the model can't label is "other", shown with its quote. [R12.14][R12.14]'s who-wrote-last stage still moves the contact | Decision taken by the agent, 2026-12-17, answering the maintainer's question in the screen review, round 3. Fact: the screens showed "said yes" and no requirement read a reply's meaning |
| <a id="r12-24"></a>R12.24 | With the switch "Also find jobs people post on LinkedIn" on, off by default, the app searches LinkedIn posts for the candidate's titles, at the pace of its other LinkedIn work, and the place filter runs after. A post that links a job the app already has adds the poster to that job. A post with no link makes a new job. A post becomes a job when it names a role, an employer and a way to apply. The job shows in Discover like any other, with the source "LinkedIn post", and goes through the same score and tailoring. Only the apply step differs: a link in the post opens that page for the Applier, and "message me" sends the poster 1 message, counted in the same limits as a referral ask. The app drops a post that asks for a fee, moves the talk to Telegram or WhatsApp only, or comes from a profile under 30 days old or with no job at the named employer. A model check reads every other post with a prompt of labeled scam and real posts, and drops one that asks for ID or bank details before an interview, or promises pay far above the title's range. Each drop is an Activity row with its reason. The prompt's examples are a fixture set the tests score (maintainer, round 6) | Decision, maintainer, 2026-12-20, the screen review, round 4 |
| <a id="r12-25"></a>R12.25 | A job from a LinkedIn post shows the poster above the Fit card: their name, their role at the employer and since when, and the way the post asks the candidate to apply. Its last autopilot step names that way, such as "Message Kavya S., as the post asks" | Decision, maintainer, 2026-12-20, the screen review, round 5 |
| <a id="r12-26"></a>R12.26 | A job's Referral step has "Add a referrer": a name, an email or phone, and the box "They said I may use their name". Only a referrer saved with the box ticked lets [R11.38][R11.38] answer Yes with that name | Decision, maintainer, 2026-12-20, the screen review, round 6 |

## 5. Design

### 5.1 The crate boundary

- `crates/linkedin` is compiled in only with the `linkedin` build feature.
- The message types are `request`, `progress`, `result`, `error`, `cancel` and `browser`, carried on an in-process channel. A `browser` message carries CDP commands for the `linkedin` profile. The core runs them on that profile's lane through the same denylist, and replies with the result or a coded error.
- The core is the only database writer: a `result` carries records (jobs, contacts, message outcomes, company candidates), and the core writes them.

### 5.2 The crate

`crates/linkedin`, a Rust library:

| Module | Job | From the Python upstream |
|---|---|---|
| `session` | Is the account logged in (the `li_at` cookie and a light page read), its expiry | `session.py` |
| `voyager` | LinkedIn's internal API calls the flows use, with the request shape pinned | `voyager.py`, `client.py` |
| `company` | Resolution candidates for an employer | `company.py` |
| `discover` | People at a company: 1 search action, then 1 action per profile | `discovery.py`, `worker.py` |
| `send` | Invite (with or without a note) and DM, each with its point of no return and verify read | `actions.py` |
| `sync` | The inbox read and the degree probe | `worker.py`, `voyager.py` |
| `jobs` | The logged-out search, the logged-in search, the cursor | `jobs.py` |
| `apply` | Easy Apply's steps, and reading an employer's apply link | new, on step 11's fill passes via the protocol |
| `pacing` | Meters, windows, the pauses, charge and refund, on the core's limit ledger for the account (step 2 [R2.30][R2.30]), so 1 ledger holds every count | `pacing.py` |
| `human` | Typing plans, mouse paths, scroll wheel | `typing_dynamics.py`, `mouse_dynamics.py`, `scroll_dynamics.py` |
| `router` | [R12.20][R12.20] | Old app `exception_router.py` |

The `send` module follows the rules the lab's sends taught ([design section 6.4][s6.4], Fact (lab) [[E28]][ev28], [X37][x37]):

- The click alone completes a send. With the driver and Chrome killed 300 ms after the Connect click, the invite still reached the Sent list. So a send stays `sending` until a read of the Sent list settles it.
- Some members accept an invite only from someone who knows their email. Their form asks for the email and disables "Send without a note", as 1 of 5 members did. `send` reads the form before the send, records the gate, and moves on.
- The profile is the main route. 0 of 5 members, all 3rd-degree or further, offered Connect on a search card, and 4 of 5 profiles hid Connect in the "..." menu.
- `send` clicks only an element labelled "Invite NAME to connect", or an item in the menu it just opened, and only an element drawn at its own centre. The profile's side list offers Connect for other members, and a hidden sticky header copies the profile's buttons.
- A message step closes every open chat window before it opens a composer, and confirms the send by reading the thread. In X37, 3 of 4 asks typed into a second chat box were never sent.
- A LinkedIn name is never split on its first space. X37's runner greeted "G Arun Kumar" as "Hi G,".

Every translated file carries an `SPDX-License-Identifier: GPL-3.0-only` header and a provenance line naming its upstream file and the OpenOutreach pin from `provenance.md`.

### 5.3 Migration 0010 (core)

```sql
CREATE TABLE linkedin_account (
  id             INTEGER PRIMARY KEY CHECK (id = 1),
  status         TEXT NOT NULL DEFAULT 'never_set' CHECK (status IN ('never_set','valid','expired','backing_off','checkpoint','restricted')),
  connected_as   TEXT NOT NULL DEFAULT '',
  session_expires_at INTEGER,
  membership     TEXT NOT NULL DEFAULT 'free' CHECK (membership IN ('free','premium','sales_navigator','recruiter_lite')),
  risk_pct       INTEGER NOT NULL DEFAULT 100 CHECK (risk_pct BETWEEN 10 AND 100),
  cap_overrides  TEXT NOT NULL DEFAULT '{}'      -- JSON {meter_window: n}, read whole, sent to the crate
);
-- The pause and its end are read from step 2's risk rows (R2.28), never stored here.
INSERT INTO linkedin_account (id) VALUES (1);

CREATE TABLE linkedin_strikes (                  -- the pause history (R12.7)
  id         TEXT PRIMARY KEY,
  level      INTEGER NOT NULL,
  signal     TEXT NOT NULL,                      -- throttle | limit_dialog | unusual_activity | checkpoint | restriction
  meter      TEXT,
  created_at INTEGER NOT NULL
);
CREATE INDEX ix_linkedin_strikes ON linkedin_strikes (created_at);

CREATE TABLE company_resolutions (
  resolution_key TEXT PRIMARY KEY,               -- domain:okta.com | greenhouse:tekion | name:tata consultancy services
  company_name   TEXT NOT NULL,
  company_urn    TEXT NOT NULL,
  company_vanity TEXT NOT NULL DEFAULT '',
  industry       TEXT NOT NULL DEFAULT '',
  source         TEXT NOT NULL CHECK (source IN ('domain','single','user')),
  resolved_at    INTEGER NOT NULL
);

CREATE TABLE linkedin_search_cursor (
  id       INTEGER PRIMARY KEY CHECK (id = 1),
  fresh_at INTEGER,
  queries  TEXT NOT NULL DEFAULT '[]'            -- JSON [{keyword, location, next_start, exhausted}], read whole
);
INSERT INTO linkedin_search_cursor (id) VALUES (1);

ALTER TABLE contacts ADD COLUMN profile_urn TEXT;              -- the cached member id that lets sync skip a profile view
ALTER TABLE contacts ADD COLUMN accepted_at INTEGER;
ALTER TABLE contacts ADD COLUMN first_replied_at INTEGER;     -- old app D33's sticky marker, now a column
ALTER TABLE settings ADD COLUMN linkedin_enabled INTEGER NOT NULL DEFAULT 0 CHECK (linkedin_enabled IN (0,1));
ALTER TABLE settings ADD COLUMN linkedin_ack_at INTEGER;
ALTER TABLE settings ADD COLUMN linkedin_search_logged_in INTEGER NOT NULL DEFAULT 0 CHECK (linkedin_search_logged_in IN (0,1));
ALTER TABLE settings ADD COLUMN linkedin_search_ack_at INTEGER;
ALTER TABLE settings ADD COLUMN autopilot_invite INTEGER NOT NULL DEFAULT 0 CHECK (autopilot_invite IN (0,1));
ALTER TABLE settings ADD COLUMN autopilot_dm INTEGER NOT NULL DEFAULT 0 CHECK (autopilot_dm IN (0,1));

INSERT INTO schedules (id, kind, interval_minutes, next_due_at, enabled)
VALUES ('<a fixed UUIDv7 written in the file>', 'archive_stale_contacts', 1440, 0, 1);
```

The effective caps are computed by the crate from the 3 choices on every request; the core shows them by asking the crate (`linkedin.quota`), so the number on screen is the number enforced (Python fix 7).

### 5.4 Operations

All on the 1 browser profile, and LinkedIn admits 1 operation at a time (step 9 [R9.2][R9.2]). Kinds: `linkedin_login` (opens the view on LinkedIn's login page; the user signs in by taking over), `linkedin_search`, `discover`, `send`, `contact_sync`, `easy_apply`, `apply_link`, `archive_stale_contacts` (core only, no LinkedIn traffic). Priorities from the Python policy: login 0, send 2, discover 3. Each LinkedIn kind declares `cost: LinkedInMeter` and its meter.

### 5.5 Actions

| Action | Cost, reversibility | What it does |
|---|---|---|
| `linkedin.status`, `linkedin.quota` | Free, Read | Install state, session, pause, strikes; the effective caps and what's used |
| `linkedin.enable`, `linkedin.disable` | Free, ReversibleWrite | [R12.3][R12.3] |
| `linkedin.login`, `linkedin.logout` | Free, ReversibleWrite | Queues `linkedin_login`; logout clears the profile's cookies |
| `linkedin.settings.set` | Free, ReversibleWrite | Membership, risk, overrides, the 2 autopilot switches, logged-in search |
| `linkedin.resume` | Free, ReversibleWrite | After a checkpoint, the session check and the candidate's Continue on 1 prompt. Other pauses end on their own ([R12.7][R12.7]) |
| `linkedin.search`, `linkedin.search_next` | LinkedInMeter, Read | Job search pages |
| `referrals.discover` | LinkedInMeter, Read | People at a job's company; asks for the company once when ambiguous |
| `referrals.resolve_company` | Free, ReversibleWrite | The user's pick in the company popup |
| `messages.send` | LinkedInMeter, Irreversible | 1 invite or DM for a drafted message; the dispatcher's [R12.17][R12.17] rule |
| `contacts.sync` | LinkedInMeter, Read | [R12.14][R12.14] |
| `apply.easy_apply` | Application, Irreversible | [R12.19][R12.19] |

### 5.6 The UI

- **Settings, Networking** gains: the LinkedIn opt-in with the risk notice; the account (connected as, session expiry, Log in, Log out); membership, the risk slider with the effective caps beside it, per-meter overrides; "Send invites on autopilot" and "Send DMs on autopilot", each with what it risks in 1 line; logged-in job search with its own acknowledgement; the pause state with its reason, when it ends, and Resume.
- **People**: each ask says whether it goes as an invite note or as a message after the accept ([R12.22][R12.22]); Find people on a job; the company popup; each message's outcome (sending, sent, not sent, unconfirmed with "Checking LinkedIn"); Sync. Every ask on the screen has gone out or is queued to go out, so the screen carries no Send button and no confirmation card ([R12.17][R12.17]).
- **Discover**: LinkedIn appears as a source with its pages and "Next page".
- **A banner** on Applications and People while the account is paused, at a checkpoint or restricted, with what the user does next.

## 6. Tests

| Test | Kind | Proves |
|---|---|---|
| The string check fails on a planted "linkedin" outside the crate, and the feature-off build holds no such string in its binary | CI | [R12.1][R12.1] |
| The protocol: request, progress, result, error, cancel; a `browser` message with `Runtime.enable` is refused; a panic in the crate mid-request gives `linkedin_crashed` and the operation lands terminal | Rust integration | [design section 19.4][linkedinplugin] |
| Caps at free and 100% equal [R12.5][R12.5]'s table; each membership and risk change; overrides wiped by a membership change | Rust unit | [R12.5][R12.5] |
| Charge and refund: a send that lands and then times out keeps its charge; a limit dialog refunds | Rust integration on fixture pages | [R12.6][R12.6] |
| The pauses with a fake clock: a 999 pauses 1 hour and a repeat 2; a limit dialog with no stated time pauses 7 days; a restriction repeated at day 10 pauses 14 days; a checkpoint ends on a working session check and Continue on the prompt, and Not now keeps it paused; a permanent restriction never lifts | Rust unit | [R12.7][R12.7] |
| Status mapping per [R12.8][R12.8], from recorded responses | Rust unit | [R12.8][R12.8] |
| Discover of 10 profiles: 11 lane actions, the pauses outside them (the failure suite's F11, now with the real flow) | Rust integration | [R12.9][R12.9] |
| Settle for invites and DMs on fixture LinkedIn pages: each outcome, and a retry of an unconfirmed send that reads first | Rust integration | [R12.10][R12.10] |
| The note rule: with notes left, the invite carries the ask; with the month's 3 spent, the invite goes bare and the ask waits as a message for the accept; the candidate's own choice of a bare invite does the same | Rust integration | [R12.22][R12.22] |
| Gap draws: 10,000 samples have the floor, the cap and a shape under 1 | Rust unit | [R12.11][R12.11] |
| Typing plans: a 262-character DM plans about 45 s and a 524-character one about 84 s; consecutive key gaps are never constant | Rust unit | [R12.12][R12.12], [R12.9][R12.9] |
| Company resolution: a domain key hit needs no popup; 2 candidates open it once; the answer serves the next job | Rust integration | [R12.13][R12.13] |
| Sync from a recorded inbox: who wrote last decides the stage; an unknown degree costs 1 view; the 6-hour schedule only with an autopilot switch on | Rust integration | [R12.14][R12.14] |
| The tick's outreach: 3 cards over the score, 2 discovers, drafts in audience order, sends only for switched-on channels; a send from the agent or the candidate is refused with the switch off | Rust integration | [R12.16][R12.16], [R12.17][R12.17] |
| A recorded LinkedIn posting with an offsite apply link hands that link to the Applier; a live Easy Apply form fills and settles | Rust integration, and live for Easy Apply | [R12.18][R12.18], [R12.19][R12.19] |
| Labels on 4 recorded replies with the fake engine: 2 yeses give 2 History rows, each with its quote; a "send me the link" is other; a reply the engine fails on is other with its quote | Rust integration | [R12.23][R12.23] |
| The router: each rule's fixture; an unknown page reaches the model fallback (fake engine) and shows its label | Rust integration | [R12.20][R12.20] |
| Settings, Networking with each state; People with each message outcome; the banner. Light, dark, Arabic, axe | Playwright | [`ui.md`][ui] |
| Live, on the maintainer's logged-in account, per old app D99: find people at 1 company; 1 DM over 500 characters and 1 invite to the maintainer's test profile; a forced kill mid-DM settles by reading; a logged-out job search page | live, the maintainer | [design section 19][brief] done bar |

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T12.1 | `crates/linkedin` behind its build feature, the message path, the `browser` path, both CI checks | Step 11 | The boundary tests pass |
| T12.3 | Migration 0010 and the core's actions | T12.1 | Dispatcher tests for each action |
| T12.4 | Crate: `session`, `voyager`, `human`, `pacing` with the pause rules, carried with provenance | T12.1 | The crate's unit tests pass |
| T12.5 | Crate: `company`, `discover` | T12.4 | Their fixture tests pass |
| T12.6 | Crate: `send` with settle; the core's messages wiring | T12.4 | The settle tests pass |
| T12.7 | Crate: `sync`, `jobs` (both tiers); the stale-contact archive | T12.4 | Their tests pass |
| T12.8 | The router; the banner; notifications | T12.6 | The router tests pass |
| T12.9 | Crate: `apply_link`, with step 11's Applier taking the link | T12.6 | The offsite-link test passes |
| T12.10 | Crate: Easy Apply on the 2 fill passes | T12.9 | The live Easy Apply test passes |
| T12.11 | The tick's outreach half and the autonomy rules | T12.6 | The tick tests pass |
| T12.12 | Settings, Networking, People's LinkedIn parts, Discover's LinkedIn source; 13 languages | T12.3 to T12.11 | Screenshots, axe clean |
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
[R9.2]: 09-browser.md#r9-2
[R2.28]: 02-store-and-runner.md#r2-28
[R2.29]: 02-store-and-runner.md#r2-29
[R2.30]: 02-store-and-runner.md#r2-30
[s7.8]: ../docs/design/browser-and-safety.md#78-risk-signals-and-pauses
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
