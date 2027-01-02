# Step 8: the Applications screen, contacts and referral drafts

## 1. Outcome

The user tracks every application on 1 screen: what's saved, what waits on a referral, what's applied, what's interviewing, what's an offer. Each card shows its next step. The user logs an application made outside the app, with the files they sent. They keep the people they know at each company on the Referrals screen, and the app drafts a referral ask for each, in the right tone for who that person is, ready to copy and send. The LinkedIn plugin (step 12) later finds people and sends for them; the board and the drafts are this step's.

## 2. Scope

**In.** The Applications screen with its filters, cards, next step, drag between stages, notes, activity, archive and Deleted applications. Add application (a manual one, with uploaded files). Move back to Discover. Contacts added by hand, audience tags, the Referrals screen with its 6 stages, aging into Ghosted, stage templates. Referral candidates per job. The `draft` operation and its audience playbooks. The drafts Apply with referral starts.

**Out.**

- Finding people, sending invites and DMs, contact sync, company resolution: the plugin, step 12.
- The apply segment's runs and the submit: step 11.
- Stage moves from mail: step 10.

## 3. What the old app teaches

| Read | What it holds |
|---|---|
| `frontend/src/surfaces/Tracker.tsx`, `surfaces/tracker/` | The columns, the card and its menu (generate or regenerate a document, move to Discover, archive), the detail modal (job, score, priority, documents, notes, activity, contacts, posting closed), Add application with resume and cover attachments, Deleted applications (restore, delete forever) |
| [`docs/internal/data-model.md` sections 3.2][datamodel-3.2] and [3.3][datamodel-3.3] | `applications` (1 per job), `application_events` (column change, notes, archive, unarchive), uploaded documents content-addressed on disk at `<data>/documents/<sha256>` with 1 row per attachment, `contacts`, `referral_candidates` (1 per contact and job, with the user's selection), `outreach_logs` |
| `sidecar/app/lifecycle.py` | Engagement ghosting at 14 days, sent ghosting at 21, deleted contacts purge at 60, archived applications purge at 30, a manual drag protects a contact from automatic moves for 3 days |
| `sidecar/modules/networker/playbooks.py` | Audience tagging by title words, most specific first: recruiter, leadership, hiring manager, peer, other; "Lead" up to 2 words before an IC role is a peer (old app commit `00046ee`); warmth from connection degree; the channel from warmth (1st degree: DM; else connection note) |
| `sidecar/modules/networker/draft-referral-skill.md`, `playbooks/*.md` | The draft prompt (no invented shared tie, no invented seeker fact, no placeholders, the note's character limit) and its contract `===MESSAGE===` then `===NOTES===`; 5 audience playbooks. The maintainer's own text (its header) |
| `frontend/src/surfaces/stageTemplates.ts` | Stage templates for the composer: reminders for Accepted and Ghosted, a referral ask on "we owe a reply", warmer nudges on "they owe a reply". Old app D28, D35 |
| `frontend/src/surfaces/Networking.tsx` | The People screen's 6 columns and their empty states |
| Old app D33, D34, D35, D45, D49 | The engagement split by who owes the next message, which column ages into Ghosted, where the referral templates sit, modal sizes, the ledger's View button |

**Defects never to copy** (Fact):

1. `referral_candidates.status` was declared with 5 values; only `pending` was ever written and nothing read it ([`data-model.md`][datamodel] 6.8). It goes.
2. `applications.preview_screenshot_path` had no writer ([`data-model.md`][datamodel] 6.8). It goes.
3. `outreach_logs.sequence_id` and `step_id` pointed at tables with no writer (old app D28). They go.
4. A cancelled send didn't count in the card's referral state (old app S-C1, open). Here every message state counts ([R8.11][R8.11]).

**Tests to sort.** The audience-tag tests and the columns' stage tests are product rules: rewrite them. `Networking.test.tsx`'s DOM tests test the old UI; leave them.

## 4. Requirements

| # | Requirement | Label, source |
|---|---|---|
| <a id="r8-1"></a>R8.1 | The Applications screen shows 1 column per stage: Queued, Seeking referral, Applied, Interviewing, Offer and Rejected. "Hide rejected" is off at first. When it is on, a line says how many it hides, also in a search. "Seeking referral" shows only while it holds a card, until the Referrals screen is built | Requirement, [`ui.md` section 4.5][ui-4.5] |
| <a id="r8-2"></a>R8.2 | Each card shows the 4 segments and the next step computed per [`ui.md` section 4.5][ui-4.5] | Requirement, [`ui.md`][ui] |
| <a id="r8-3"></a>R8.3 | The filters: search over title and company; Priority (All, P0 to P3); Found by (Anyone, You, Casey, Autopilot), from who saved the card | Requirement, [`ui.md`][ui]; "Found by" values are a Decision taken by the agent |
| <a id="r8-4"></a>R8.4 | Moving a card writes a stage-change event. The first move into Applied stamps `applied_at` | Requirement, old app `application_events` |
| <a id="r8-5"></a>R8.5 | Notes save as the user types. While 1 save runs, the app holds the later words and sends them in 1 next save, so it needs no timer (ban B2). Notes changes in a row by the same person or agent are 1 event, at the time of the last | Requirement, Python notes event |
| <a id="r8-6"></a>R8.6 | A card's activity lists its events and its operations together, newest first | Requirement, Python activity route |
| <a id="r8-7"></a>R8.7 | Archive hides a card; Deleted applications lists archived cards with Restore and Delete forever; an archived card is deleted after 30 days (a setting) | Requirement, old app lifecycle |
| <a id="r8-8"></a>R8.8 | Add application logs a job the user applied to outside the app: a link (read as in step 5) or the posting's text, plus the title, company, stage, notes, and optional resume and cover letter files (PDF, DOCX; 20 MB each). With neither a link nor text, it returns `no_identity`, which asks for 1 of them: without either, the job has no key to dedupe on | Requirement, Python manual add (`sidecar/app/api/applications.py`, `_identity` refuses the same case) |
| <a id="r8-9"></a>R8.9 | An uploaded file is stored once by its SHA-256 under `<data>/uploads/`, and a row per card per kind points at it. Removing the last row that points at a file deletes the file | Requirement, old app `documents` ([`data-model.md`][datamodel] 3.2) |
| <a id="r8-10"></a>R8.10 | "Remove" takes a card that was not sent off the board and puts its job back in Discover. It stops the work on the card. "Undo" brings the card back as it was, with its resume, its notes and its history. The app refuses to remove a card that the employer has or may have (`already_sent`) | Requirement, Python card menu. "Undo" in place of a confirm: Decision taken by the agent after the [user walk of 2026-12-26][user-walk], S7 |
| <a id="r8-11"></a>R8.11 | The referrals segment is done when an ask to at least 1 contact for the job was sent, active while a draft or send runs, failed when the last attempt failed, and to do otherwise. A cancelled ask counts as not sent | Requirement; fixes old app S-C1 |
| <a id="r8-12"></a>R8.12 | A contact is a person: name, title, company, headline, LinkedIn URL (unique when present), connection degree (unknown allowed). Contacts are reused across every job at their company | Requirement, old app `contacts` |
| <a id="r8-13"></a>R8.13 | The audience tag comes from the title and headline by the old app's rules, and the user can change it | Requirement, old app `playbooks.py` |
| <a id="r8-14"></a>R8.14 | The Referrals screen has 6 stages: Sent, Accepted, We owe a reply, They owe a reply, Ghosted, Converted. A contact found but not yet asked is a candidate and isn't on the Referrals screen | Requirement, old app D33 |
| <a id="r8-15"></a>R8.15 | Daily maintenance moves a contact in "They owe a reply" for 14 days, or in Sent or Accepted for 21 days, to Ghosted. "We owe a reply" never ages. A contact the user moved by hand in the last 3 days isn't moved | Requirement, old app D34, lifecycle |
| <a id="r8-16"></a>R8.16 | The `draft` operation writes 1 message for 1 contact and 1 job from the maintainer's template: "Hi {x}, I would like to get a referral for the role of {y} at {z}. I have relevant experience in {a} at {b}." The LLM sees only the master resume and the job, and picks {a} and {b}. The app fills {x} after the LLM returns, so the LLM sees no other member's data. Each draft draws its opener from a pool of similar openers. It invents no shared tie and no seeker fact. A connection note fits 200 characters, a free account's limit, and a longer one is shortened at {a} | Decision, maintainer ([design section 6.6][message], section 18) |
| <a id="r8-18"></a>R8.18 | The composer offers the stage templates for the contact's stage, personalized with their first name and company | Requirement, old app D35, `stageTemplates.ts` |
| <a id="r8-19"></a>R8.19 | `draft` runs in the `ai_writing` lane at priority 2, and its prompt is editable in Settings, Prompts | Requirement, old app D50, `policy.py` |
| <a id="r8-20"></a>R8.20 | Apply with referral marks the job's company contacts as candidates for the job and queues a draft for each, up to 3 people per job (a setting). Apply now queues no draft and waits for no reply | Requirement, [`ui.md`][ui] 4.2; maintainer, 2026-12-15, the screen review, round 2. The old app's `autopilot_contacts_per_job` capped it at 2 |
| <a id="r8-21"></a>R8.21 | Each application card has a History tab: every stage change, newest first, with the old and new stage, the time, who made it (the app or the candidate), and a link to the mail behind it. The mail body stays in the mailbox, linked by its message ID | Requirement, maintainer 2026-11-09, [design section 4.9][brief-s4.9] |
| <a id="r8-22"></a>R8.22 | A job from an employer the candidate applied to before shows 1 line under its title: "Also applied here: Backend Engineer (Interviewing, applied Dec 2, 2026) and Software Engineer, IAM (Rejected, applied Jan 4, 2026)". Each earlier application's stage and date sit in brackets, so a title with a comma stays whole. The line opens the job's History tab, which lists each earlier application at that employer below this job's own steps, with that application's steps and times, newest first. The employer matches by its web domain, the key of company facts ([`05-discovery.md`][05discovery] [R5.32][R5.32]), or by the host of its career page. The line never blocks an apply, and the Discover list row shows nothing of it | Decision, maintainer, 2026-12-21, the screen review, round 9 |
| <a id="r8-23"></a>R8.23 | The sidebar lists each application as a row in 1 of 3 groups: Needs you, Working or Settled. A row that needs nothing from the candidate settles 7 days after its last change. Any row settles when the candidate or Casey marks it as settled. The mark also stops the work on the application, so nothing goes out for it afterwards, and it holds up no other form. A form that went out already keeps its true result, and its row stays in Settled. A later change, such as a reply, brings the row back. Taking it back by hand starts no work. A row also needs the candidate while the run of its form waits for them with the page open, such as for a mailed code that the app can't read in a mailbox, at a CAPTCHA, or for a press on Submit that the app leaves to them ([R11.16][R11.16]). That need ends when they answer or take the page, and a page that they have leaves the row in Working. The app stores only the mark and its time, and computes the rest. A sent application stays in Working until it settles | Requirement, the director, 2027-01-01, the board [`ThreadScreen`][canvas-rows] |

## 5. Design

### 5.0 What is built

The first slice is built: the board, the search, "Hide rejected", Add application, the detail, the stage, the notes and the history. It covers [R8.1][R8.1], [R8.4][R8.4], [R8.5][R8.5] and [R8.8][R8.8] without the files, and [R8.21][R8.21] without the mail link.

- **Tables.** [`0006_applications.sql`][built-tables] creates `applications` and `application_events`. An application points at its job and copies no field of it. An event names who made the change.
- **Actions.** `applications.list`, `applications.get`, `applications.add_manual`, `applications.move`, `applications.update`, `applications.archive`, `applications.set_settled`, `applications.remove` and `applications.restore`. Each write of an application and its event is 1 transaction.
- **Rules.** A move to the stage the application already has writes nothing. The history follows the order of the writes, so a clock that moves back does not reorder it.
- **1 application for 1 role.** The database holds 1 row for each job. `jobs.apply` on a job that has an application gives that one back. On another posting of the same role, it answers `already_tracked` until the user says "They're different". The check runs in the write that starts the application, so 2 callers at once start 1.
- **Remove and undo.** `applications.remove` first stops the work on the application, also while the store is busy, and then writes. It looks 2 times whether the form went out, before the stop and in the write. A card that it refuses at the first look keeps its work. A card whose form goes out between the 2 looks stays on the board, and its work has stopped. It keeps the row with `removed_at` ([`0019_removed_applications.sql`][built-removed]), and every other query leaves it out. `applications.restore` clears it. If the app stopped the writing of the resume for that, the writing starts again with the same guidance, also a rewrite, and also when the app closed before it had saved the stop. A job that starts again after a removal gets the same row and the same resume. Both wait until the stopped writing has ended, because the database holds 1 writing at a time for an application. The screen says "Coming back." meanwhile. After 15 s the undo fails with `store_failed` and "Try again", so that a store that refuses the end of the writing keeps no other card closed. The history does not name a removal or an archive.
- **Archive.** `applications.archive` first stops the work on the application, as a removal does, and then sets `archived_at`. "Bring back" starts a stopped writing again. The switch "Show archived" shows the archived cards in their columns, each with "Bring back". A move to a stage other than Rejected, by the user or by a mail, brings a card back. "Delete forever" and the deletion after 30 days ([R8.7][R8.7]) are not built.
- **Sent.** An application counts as sent when it has a date of sending, when it stands in Applied, Interviewing or Offer, or when a form went out or may have. The app computes this for each read.
- **Stage.** The user moves a stage with the select in the detail. Dragging a card is not built.
- **What a stage ends.** A move to Applied, Interviewing or Offer stops a form run of the application, because the employer has it. A move to Rejected stops all work on it. Both hold for a move by the user, by Casey and by a mail ([R10.12][R10.12]). A run at a CAPTCHA has no limit, and the next form waits for its end. So a run that nobody sees any more must not go on.
- **Settled.** `applications.set_settled` with `is_settled: true` first stops the work on the application, as a removal does, and then writes the time in `settled_at` ([`0047_settled_rows.sql`][built-settled]) (the manager, 2027-01-02). With `false` it starts no work. It writes the time in `reopened_at`, so the 7 days start again, and it clears the other mark. The core answers `is_settled` for each card, from the last change of the application ([R8.23][R8.23]):
  - These are changes: an event of its history except of its notes, an operation that was queued for it or that ended, a mail about it, a referral ask that was made, sent or answered, and the mark that moves a row back.
  - The end of the work that the mark stopped is no change. So a form that was past the press at the mark can move its application to Applied, or end as unconfirmed, and the row stays in Settled. The app never cuts that form off. It reads what became of it.
  - While an operation for it is queued, runs or waits, the 7 days do not settle it. The candidate's mark does, because it stops the operation.
  - A settled row that needs the candidate, such as one with an unconfirmed form, comes back only by a change. No need begins after the mark without one, because the mark stops the work.
  - The app starts no work by itself for an application that the candidate marked and that got no new operation since. So no answer to a question that another form shares sends its form, no restart goes on with its run, and no search or ask for a referral starts ([`0050_put_away.sql`][built-away]). The same holds for the archive. A press of the candidate, such as "Try again", starts new work, and the row comes back with it.
  - If the last change has a date in the future, as after a wrong clock, the mark takes that date. So the mark always works.
  - A coding test holds its row until its last day ends, unless the application is rejected. The mark still settles it. An interview with a date holds its row by the same rule, but the app reads no date from an interview mail yet (the manager, 2027-01-01).
  - A row that needs the candidate does not settle by itself, however old it is. The core answers `needs_user` for each card, and the group Needs you, the order of the board and the 7 days all use that answer. A card needs the candidate while its form waits for an answer, for a finish by hand or for a word on whether it went out, while its resume is not written, while a model call for its form or its resume waits for the candidate, and while it has an unseen mail that asks for an interview or a test or makes an offer. An unseen receipt or rejection needs nothing. A rejected or archived application never needs the candidate.
  - A tailored resume that was never sent is no need, so its row settles after 7 days.
  - A mail counts from the time the app read it, which its id holds. So a mail that arrived before the mark and that the app read after it brings the row back.
  - A mail that arrived over 7 days before the mailbox was first connected brings no row back. It still moves its application and shows in it, but it is neither a change nor a need. Signing in again to the same mailbox does not move that time (the manager, 2027-01-01).

These parts are not built: the segments on a card, Priority, Found by, Deleted applications, the uploaded files, the operations in the activity, contacts, the Referrals screen and drafts.

### 5.1 The next migration

```sql
CREATE TABLE uploads (
  id                TEXT PRIMARY KEY,
  application_id    TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
  kind              TEXT NOT NULL CHECK (kind IN ('resume','cover_letter')),
  sha256            TEXT NOT NULL,
  byte_size         INTEGER NOT NULL,
  mime_type         TEXT NOT NULL,
  original_filename TEXT NOT NULL,
  created_at        INTEGER NOT NULL,
  UNIQUE (application_id, kind)
);
CREATE INDEX ix_uploads_sha ON uploads (sha256);

CREATE TABLE contacts (
  id                TEXT PRIMARY KEY,
  linkedin_url      TEXT UNIQUE,
  name              TEXT NOT NULL,
  title             TEXT NOT NULL DEFAULT '',
  company           TEXT NOT NULL DEFAULT '',
  headline          TEXT NOT NULL DEFAULT '',
  connection_degree INTEGER,
  audience          TEXT NOT NULL CHECK (audience IN ('peer','hm','recruiter','leadership','other')),
  audience_set_by   TEXT NOT NULL DEFAULT 'app' CHECK (audience_set_by IN ('app','user')),
  stage             TEXT NOT NULL DEFAULT 'candidate' CHECK (stage IN ('candidate','sent','accepted','pending_our_response','pending_their_response','ghosted','converted')),
  stage_set_by_user_at INTEGER,          -- the 3-day guard against automatic moves
  stage_changed_at  INTEGER NOT NULL,
  added_by          TEXT NOT NULL CHECK (added_by IN ('user','plugin')),
  archived_at       INTEGER,
  added_at          INTEGER NOT NULL
);
CREATE INDEX ix_contacts_company ON contacts (company);
CREATE INDEX ix_contacts_stage ON contacts (stage, stage_changed_at);

CREATE TABLE referral_candidates (
  id         TEXT PRIMARY KEY,
  contact_id TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
  job_id     TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
  selected   INTEGER NOT NULL DEFAULT 0 CHECK (selected IN (0,1)),
  added_at   INTEGER NOT NULL,
  UNIQUE (contact_id, job_id)
);
CREATE INDEX ix_referral_candidates_job ON referral_candidates (job_id);

CREATE TABLE messages (                 -- 1 row per referral ask or follow-up, draft to outcome
  id           TEXT PRIMARY KEY,
  contact_id   TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
  job_id       TEXT REFERENCES jobs(id) ON DELETE SET NULL,
  channel      TEXT NOT NULL CHECK (channel IN ('connection_note','dm')),
  body         TEXT NOT NULL,
  notes        TEXT NOT NULL DEFAULT '[]',   -- the drafter's notes, JSON, read whole
  state        TEXT NOT NULL CHECK (state IN ('draft','sending','sent','not_sent','unconfirmed','cancelled')),
  batch_id     TEXT,
  operation_id TEXT,
  created_at   INTEGER NOT NULL,
  sent_at      INTEGER
);
CREATE INDEX ix_messages_contact ON messages (contact_id, created_at);
CREATE INDEX ix_messages_job ON messages (job_id, state);

ALTER TABLE settings ADD COLUMN archived_application_purge_days INTEGER NOT NULL DEFAULT 30;
ALTER TABLE settings ADD COLUMN contact_purge_days INTEGER NOT NULL DEFAULT 60;
ALTER TABLE settings ADD COLUMN engaged_ghost_days INTEGER NOT NULL DEFAULT 14;
ALTER TABLE settings ADD COLUMN sent_ghost_days INTEGER NOT NULL DEFAULT 21;
ALTER TABLE settings ADD COLUMN referrals_per_job INTEGER NOT NULL DEFAULT 3;
```

`messages.state` holds the plugin's settle outcomes from step 12 (`sending`, `sent`, `not_sent`, `unconfirmed`) beside this step's `draft` and `cancelled`, so 1 table records every ask ([design section 19.7, settle by reading][browser-5]). The segment and the Referrals stage are computed from `messages` and `contacts.stage`.

### 5.2 Actions

| Action | Cost, reversibility | What it does |
|---|---|---|
| `applications.list` | Free, Read | Every card with its job, stage and dates. The score, the segments, the next step and the priority join it later. The UI filters |
| `applications.get` | Free, Read | 1 card with its documents, uploads, contacts and activity |
| `applications.move` | Free, ReversibleWrite | [R8.4][R8.4] |
| `applications.set_settled` | Free, ReversibleWrite | [R8.23][R8.23] |
| `applications.update` | Free, ReversibleWrite | Notes, priority |
| `applications.archive` | Free, ReversibleWrite | [R8.7][R8.7] |
| `applications.remove` | Free, ReversibleWrite | [R8.10][R8.10] |
| `applications.restore` | LlmSpend, ReversibleWrite | [R8.7][R8.7], [R8.10][R8.10]. It spends only when it starts a stopped writing again |
| `applications.delete_forever` | Free, Irreversible | [R8.7][R8.7] |
| `applications.add_manual` | Free, ReversibleWrite | [R8.8][R8.8] |
| `uploads.attach`, `uploads.remove`, `uploads.open` | Free, ReversibleWrite / Read | [R8.9][R8.9] |
| `contacts.list`, `contacts.add`, `contacts.update`, `contacts.move`, `contacts.archive` | Free | [R8.12][R8.12] to [R8.15][R8.15] |
| `referrals.candidates`, `referrals.add_candidate`, `referrals.select` | Free | Candidates per job, the user's selection |
| `messages.draft` | LlmSpend, ReversibleWrite | Queues `draft` for a contact and a job, with optional guidance |
| `messages.update`, `messages.cancel` | Free, ReversibleWrite | Edits a draft; cancels a queued ask |
| `messages.templates` | Free, Read | [R8.18][R8.18] |

No action here sends an ask. A drafted ask leaves the machine only through step 12's send, on autopilot: v0.1.0 has no manual send ([design section 18][decisions], the 2026-12-14 screen review).

### 5.3 The `draft` operation

Lane `ai_writing`, priority 2. Input: contact id, job id, guidance. The run reads the contact, the job, the master resume, the playbook for the contact's audience (carried per [Q-PROMPTS][q-prompts]), computes warmth and channel from the degree (unknown degree: connection note, the safer length), calls `llm::complete`, parses `===MESSAGE===` and `===NOTES===`, and checks the length: a connection note over 300 characters gets 1 retry with the overflow named, then fails with `draft_too_long`.

### 5.4 The UI

- **Applications** (nav item from this step on, with the count of cards not archived and not rejected), per [`ui.md` section 4.5][ui-4.5]: the header with "N in progress" and Add application, the filter row, the 6 columns, drag between columns (keyboard: a card's "…" menu has Move to), empty columns with their line.
- **The card detail** (`xl` modal): the job (title, company, score ring, Open posting, closed notice), priority, stage, the 2 documents (opening step 7's document view), uploads, notes, contacts for this job with their ask state and Draft, and Activity.
- **Add application** (`md`): a link or the posting's text, title, company, stage, notes, 2 file pickers.
- **Deleted applications** (`md`, from the header's "…").
- **Referrals** (nav item from this step on, with a red badge counting "We owe a reply"): 1 column per stage, 6 in all, each card with the person's name, title, company, audience tag, time in stage, and their latest message. Add a contact (`md`). A contact opens the composer (`lg`): the jobs they're a candidate for, the stage templates, Draft with the playbook, and the draft's notes. The composer has no Send button.
- **Discover**: Apply with referral queues the job's referral drafts ([R8.20][R8.20]), and the button itself is step 7's ([`07-tailoring.md`][tailoring] [R7.1][R7.1]).
- **Settings, Networking**: referrals per job, the 4 aging windows (ghosting, purges), and, from step 12, the LinkedIn sections.

## 6. Tests

| Test | Kind | Proves |
|---|---|---|
| 2 earlier applications at northwind.example, 1 through Greenhouse and 1 through the career page host: a new Northwind job shows both in the line, with stage and date, and History lists their steps; a job at another employer shows no line; the apply runs | Rust integration and Playwright | [R8.22][R8.22] |
| The columns query returns cards in 6 stages, hides rejected by default, and each filter narrows it | Rust integration | [R8.1][R8.1], [R8.3][R8.3] |
| Next step for each segment combination in [`ui.md` section 4.5][ui-4.5], including a failed referral ask and a cancelled one | Rust unit | [R8.2][R8.2], [R8.11][R8.11] |
| A move writes 1 event; the first move into Applied stamps `applied_at` and a second one doesn't change it | Rust integration | [R8.4][R8.4] |
| A row settles by the mark or 7 days after its last change and not 1 ms earlier. Each kind of change brings it back, work on its way holds it, and a note does not bring it back. After years a row with open questions, an unconfirmed submit or an unseen invitation still does not settle, and a mark settles each. The end of the work that the mark stopped does not bring the row back: a form that went out, one that stays unconfirmed, and an ask. An open test holds its row, and a mail from long before the first connection brings none back | Rust integration, fake clock | [R8.23][R8.23] |
| The candidate marks an application as settled. Its run waits at a CAPTCHA: the run stops with no press, the next form goes out, and the way back starts no run and no writing. Its form is past the press: the run reads the thanks, the application moves to Applied, and the row stays in Settled. An answer to its question, a restart and a queued search for a referral start nothing for it | Rust integration with real Chrome | [R8.23][R8.23], [R11.16][R11.16] |
| The candidate's press sends Rillet's real Ashby form, and a script of ours marks the phone as wrong. The row needs them for the press on Submit until they take the page | Rust integration with real Chrome | [R8.23][R8.23], [R11.16][R11.16] |
| Activity merges events and operations in time order | Rust integration | [R8.6][R8.6] |
| Archive, restore, delete forever; a 31-day-old archived card is purged and a 29-day-old one kept | Rust integration, fake clock | [R8.7][R8.7] |
| Add a manual application with 2 files; the same file on 2 cards stores 1 file; removing both rows deletes it; a title and company with no link and no text returns `no_identity` | Rust integration | [R8.8][R8.8], [R8.9][R8.9] |
| Unsave removes the card and its documents and keeps the job active | Rust integration | [R8.10][R8.10] |
| A model writes a resume and the store is busy. The candidate removes the application: the call ends before the store has written the removal. "Undo" starts the writing again. A writing that the store queues just before the removal stops too. A removal that is refused at the first look stops no work | Rust integration | [R8.10][R8.10] |
| "Undo" of a removal or of an archive comes before the stopped writing has ended: a new writing starts once it has. The same holds for a job that starts again. "Undo" of a card on the board does not wait, and starts no second writing | Rust integration | [R8.10][R8.10] |
| The candidate removes the same application 2 times and presses "Undo" 2 times: the writing starts again each time. So does a rewrite, with its guidance, and a writing that a crash ended after the removal | Rust integration | [R8.10][R8.10] |
| "Undo" waits for the end of a writing on hold, and never for a form run. It sees an end that comes while it looks, also when the app missed the event. When the store refuses the end, "Undo" fails after 15 s | Rust integration, fake clock | [R8.10][R8.10] |
| The core holds its answer to "Undo": the line says that the application comes back. The core refuses: the failure stays on the screen, and "Try again" brings the card back | UI test | [R8.10][R8.10] |
| The candidate presses "Remove" while the store writes that the app is about to press Submit: the removal is refused, and the card stays on the board | Rust integration with real Chrome | [R8.10][R8.10] |
| The call ends first, and a writing queued just before stops too, also for an archive and for a move to Rejected. A writing that the candidate starts on an archived card is their own: "Bring back" does not wait for it, and starts no second one. A form run and a writing go on, and the application moves to each other stage: Applied, Interviewing and Offer stop the form run alone, and Seeking referral stops nothing | Rust integration | [R8.4][R8.4], [R8.7][R8.7] |
| A form run stands at a CAPTCHA, and a second form waits behind it. The candidate archives the first application, or moves it to Rejected or Applied: the first run ends, and the second form goes out | Rust integration, real headless Chrome | [R8.7][R8.7], [R11.16][R11.16] |
| Audience tags from the Python suite's cases, rewritten: "Senior Software Engineer" peer, "Lead Data Scientist" peer, "Tech Lead" hiring manager, "Talent Acquisition Partner" recruiter, "VP Engineering" leadership, "Chef" other | Rust unit | [R8.13][R8.13] |
| Aging with a fake clock: 14 days in "They owe a reply" becomes Ghosted; 30 days in "We owe a reply" stays; a hand move 2 days ago blocks the move | Rust integration | [R8.15][R8.15] |
| The draft parser on recorded replies; an over-long note retries once, then fails `draft_too_long` | Rust unit and integration with the fake engine | [R8.16][R8.16] |
| A sent ask moves the job's referral segment to done, and a cancelled one leaves it to do | Rust integration | [R8.11][R8.11] |
| Apply with referral picks 3 candidates at a company with 5 contacts and queues 3 drafts; Apply now on the same job queues none | Rust integration | [R8.20][R8.20] |
| Applications in every state (each next-step colour, empty columns), the card detail, Add application, Deleted applications, Referrals with each stage, the composer, Settings, Networking. Light, dark, Arabic, axe; the board's keyboard path | Playwright | [`ui.md`][ui] |
| Live: the maintainer logs 3 applications from their real search and drafts 2 real referral asks; they read right and invent nothing | live, the maintainer | [R8.8][R8.8], [R8.16][R8.16] |

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T8.1 | The applications actions and events, built in [section 5.0][s50]; purge | Step 7 | The application tests pass |
| T8.2 | Add application with uploads; content-addressed storage | T8.1 | The upload tests pass |
| T8.3 | Contacts, audience tags, the Referrals stages, aging, referral candidates | T8.1 | The contact and aging tests pass |
| T8.4 | The draft prompt and playbooks carried per [Q-PROMPTS][q-prompts]; the `draft` operation; messages and templates | T8.3, step 6's T6.1 | The draft and message tests pass |
| T8.5 | The Applications screen, the card detail, Add application, Deleted applications | T8.1, T8.2 | Screenshots of every state, looked at, axe clean |
| T8.6 | The Referrals screen, the composer, Settings, Networking, the drafts Apply with referral starts; 13 languages | T8.3, T8.4 | Screenshots of every state, looked at, axe clean |
| T8.7 | The live check | T8.5, T8.6; the maintainer | The maintainer's comment on the issue |

## 8. Exit check

1. [Section 6][s6] passes on CI.
2. The live check is recorded.
3. Budgets hold with 500 cards and 2,000 contacts in a fixture database: the columns query under 30 ms.
4. A fresh agent passed the step's pull requests in the Shipping step of the [build flow][build-flow].
5. [`talk.md`][talk] names step 9, task T9.1, as next.

<!-- link targets -->
[build-flow]: ../agents/build-flow.md#the-flow-for-a-build-step
[R10.12]: 10-mail.md#r10-12
[R8.1]: 08-tracker.md#r8-1
[R8.10]: 08-tracker.md#r8-10
[R8.11]: 08-tracker.md#r8-11
[R8.12]: 08-tracker.md#r8-12
[R8.13]: 08-tracker.md#r8-13
[R8.15]: 08-tracker.md#r8-15
[R8.16]: 08-tracker.md#r8-16
[R8.18]: 08-tracker.md#r8-18
[R8.2]: 08-tracker.md#r8-2
[R8.20]: 08-tracker.md#r8-20
[R8.3]: 08-tracker.md#r8-3
[R8.4]: 08-tracker.md#r8-4
[R8.6]: 08-tracker.md#r8-6
[R8.7]: 08-tracker.md#r8-7
[R8.8]: 08-tracker.md#r8-8
[R8.9]: 08-tracker.md#r8-9
[browser-5]: ../docs/design/product-and-build.md#1974-settle-by-reading
[datamodel]: ../../../finds-you-jobs/docs/internal/data-model.md
[decisions]: ../docs/design/README.md#18-decisions-made
[datamodel-3.2]: ../../../finds-you-jobs/docs/internal/data-model.md#32-the-pipeline
[q-prompts]: ../docs/design/README.md#18-decisions-made
[s6]: #6-tests
[s50]: #50-what-is-built
[built-removed]: ../../crates/store/migrations/0019_removed_applications.sql
[user-walk]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-26-user-walk/report.md
[built-tables]: ../../crates/store/migrations/0006_applications.sql
[R8.5]: 08-tracker.md#r8-5
[R8.21]: 08-tracker.md#r8-21
[talk]: ../talk.md
[ui]: ui.md
[message]: ../docs/design/linkedin.md#66-the-message-and-the-people-who-receive-it
[ui-4.5]: ui.md#45-applications-and-application-detail
[tailoring]: 07-tailoring.md
[R7.1]: 07-tailoring.md#r7-1
[datamodel-3.3]: ../../../finds-you-jobs/docs/internal/data-model.md#33-networking
[brief-s4.9]: ../docs/design/finding-jobs.md#49-the-job-search-mailbox
[R8.22]: 08-tracker.md#r8-22
[R8.23]: 08-tracker.md#r8-23
[R11.16]: 11-applier.md#r11-16
[built-settled]: ../../crates/store/migrations/0047_settled_rows.sql
[built-away]: ../../crates/store/migrations/0050_put_away.sql
[canvas-rows]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2027-01-01/README.md
[05discovery]: 05-discovery.md
[R5.32]: 05-discovery.md#r5-32
