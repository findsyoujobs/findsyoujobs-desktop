# Step 13: Casey, the chat agent

## 1. Outcome

The user talks to Casey by typing. Voice comes in v0.2 ([`spec.md`][spec] row B7). Casey does anything the app's buttons do and drives the browser the user is watching: "find 20 backend roles in Bengaluru posted this week, score them, and apply to the top 5". Before anything that spends money or leaves the machine, Casey shows its plan. It never steps outside the user's autonomy settings, because the dispatcher every button goes through checks them for Casey too.

The design is [design section 13.1][chatagent] and the window is [`ui.md` section 4.8](ui.md#48-casey).

## 2. Scope

**In.** The agent loop, the action catalogue as tools, the browser tools on the shown page, the plan card, chats and their storage, the Casey bubble and window with its chat list, nudges, the interview refusal.

**Out.** Chat titles named for a company and role, with its logo in place of the face: v0.1.1 (maintainer, 2026-12-20, the screen review, round 4). Work after the submit, such as interview prep ([`../out-of-scope/after-the-submit.md`][afterthesubmit]). The company brief: step 7 builds it ([R7.25][r7-25-13]).

## 3. What the old app teaches

| Read | What it holds |
|---|---|
| [design section 13.1][chatagent] (this repo) | The design: power from the dispatcher, browser tools, autonomy in the core, what it won't do, how it runs |
| `sidecar/app/chat/agent.py` | The loop: the model replies with 1 JSON object, `{"say": ...}` or `{"say": ..., "call": {"tool", "args"}}`; up to 8 calls a turn; the last 40 messages and 6,000 characters of each tool result in the prompt; "say what it will spend" before a paid plan; a `needs_confirmation` result is already a card, never retried |
| `sidecar/app/chat/tools.py` | Every route as a tool, and `EXCLUDED` with a reason each: settings, keys, prompts, the master resume, the applicant details, emptying the trash, "I submitted it", file uploads and downloads, system switches |
| `sidecar/app/chat/dispatch.py` | Which tools need the user's click when their autopilot is off: apply, submit, reach out (invite or DM), and LinkedIn reads |
| `sidecar/app/api/browser_tools.py` | The 7 browser tools on the LinkedIn view's page |
| `frontend/src/shell/ChatDrawer.tsx` | The old drawer and its cards |
| Old app D82, D89, D91, D101, AS-1 to AS-11 | The chat replaced the copilot; JSON 1 call per reply over every engine; the drawer; the live turn on the subscription; the agent's lane, switches, limits, browser rules and uploads |

**Tests to sort.** The Python agent's loop tests with a fake engine are product rules (call limits, card behaviour): rewrite them. The route-to-tool mapping tests test how the Python code was built; leave them.

## 4. Requirements

| # | Requirement | Label, source |
|---|---|---|
| <a id="r13-1"></a>R13.1 | Casey's tools are the dispatcher's actions, each with the description, schemas, cost class and reversibility it already declares (step 1 [R1.3][R1.3]); nothing else | Requirement, [design section 13.1][chatagent-1] |
| <a id="r13-2"></a>R13.2 | Casey changes settings, and each change is 1 card naming the old value and the new one, so the candidate can put the old one back (maintainer, 2026-12-14, the screen review: sending the candidate to Settings for a number they just asked Casey for is the wrong answer). An action can be marked `agent: excluded` with a reason. Excluded: keys and accounts, prompts, saving the master resume, the applicant details, emptying the trash, deleting forever, "I submitted it", attaching or removing the user's files, LinkedIn login and logout, turning LinkedIn on or off, and data folder actions. Also excluded, from the build: the mailbox's connect, sign-in, on and off, which mail the app may read, what a screen reports about itself (`app.ready`, `mail.seen`, `onboarding.complete`, `browser.show`, `browser.hide`), the user's own hands on a live page (`browser.take_control`, `browser.input`, `browser.hand_back`), and `chats.*` ([section 5.3](#53-actions)). Casey can't turn "Submit on autopilot" on or off with `settings.update`, because Casey would then lift its own limit | Requirement, old app AS-6, `tools.py` `EXCLUDED` |
| <a id="r13-3"></a>R13.3 | The model replies with 1 JSON object per turn step: a message, or a message and 1 tool call. Every engine (HTTP and CLI) runs it through `llm::complete` | Requirement, old app D89 |
| <a id="r13-4"></a>R13.4 | A turn makes at most 8 tool calls; the prompt carries the last 40 messages and at most 6,000 characters of each tool result. The long lists and texts of a result end early, and its short fields stay, such as the price of a score | Requirement, old app `agent.py` |
| <a id="r13-5"></a>R13.5 | Before a plan that spends (any cost class but Free), Casey shows the plan card with each step and its cost. The plan then runs at once and the card reports each step as it finishes: there is no Start button (maintainer, 2026-12-14, the screen review) | Requirement, [design section 13.1][chatagent-4], [`ui.md` section 4.8][ui-4.8] |
| <a id="r13-6"></a>R13.6 | When the dispatcher refuses a call because the action's autopilot is off, Casey says so in the chat and names the switch that would allow it. No card asks for a click, because v0.1.0 has no manual approve step, and the agent doesn't resume by itself | Requirement, maintainer 2026-12-14 (the screen review), replacing the confirmation card of old app AS-3 and AS-7 |
| <a id="r13-7"></a>R13.7 | Casey's operations run with `requested_by = agent`, in the user's lanes (a user waits in the chat), and land in the activity panel and the ledger | Requirement, [design section 13.1][chatagent-5], old app AS-2 |
| <a id="r13-8"></a>R13.8 | Browser tools act on the page the view shows: observe (an element table with ids that expire on the next observe, plus a screenshot for a vision model), click, type, choose, upload, navigate, read text. They run on that page's lane with its deadlines. The click waits for [R13.19][R13.19], and the screenshot for [section 5.5](#55-the-browser-tools) | Requirement, [design section 13.1][chatagent-2] |
| <a id="r13-9"></a>R13.9 | Clicking, uploading and navigating in the browser run without asking, as typing and choosing do: v0.1.0 has no OK step in the chat. The upload rail of [R13.10][R13.10] is what holds an upload. The click waits for [R13.19][R13.19] | Requirement, maintainer 2026-12-14 (the screen review), replacing old app AS-10 |
| <a id="r13-10"></a>R13.10 | An upload sends only the user's own documents, named by id (the master resume, a tailored resume, a cover letter, as PDF); never a path the model names | Requirement, old app AS-11 |
| <a id="r13-11"></a>R13.11 | Casey declines coding tests, take-home assessments and live interview answers, and says why | Constraint, [`VALUES.md` item 3][values-items]; [design section 13.1][chatagent-4] |
| <a id="r13-12"></a>R13.12 | Chats persist locally: many chats, each with its messages, its mood ([`ui.md` section 3.4][ui-3.4]), unread state and time; older chats page in | Requirement, [`ui.md` section 4.8][ui-4.8] |
| <a id="r13-13"></a>R13.13 | Nudges: at most 1 a day, from facts the app holds (new jobs since yesterday, great fits, a reply that landed); never the same nudge twice | Requirement, [`ui.md` section 4.8][ui-4.8] |
| <a id="r13-14"></a>R13.14 | The chat's model is its own routed kind, `chat`, picked in Settings, AI providers | Requirement, old app AS-8 |
| <a id="r13-15"></a>R13.15 | The footer under the chat states the "Apply on its own" setting in words ([`ui.md` section 2][ui-2]) | Constraint, [`VALUES.md`][values] |
| <a id="r13-16"></a>R13.16 | Anything that needs the candidate is a Casey message, never a separate list. Casey posts it in the thread of that application, or of that company when no application exists, and opens the thread if it is missing. The thread shows as unread, and the Casey bubble carries the count of unread threads. An answer in the thread resumes the run. The run inbox has no Needs you group ([`ui.md` section 4.1][ui-4.1]). **Partly built, 2026-12-31.** The bubble carries the count of unread threads. No run writes in a thread yet. A run that needs a fact asks for it on the Applications screen, and the answer there resumes the run ([11-applier.md][applier], "Built today, answers") | Decision, maintainer, 2026-12-21, the screen review, round 7 |
| <a id="r13-17"></a>R13.17 | Casey's window has a Help section, opened by the help button at the foot of the chat list. It lists the tours and a box to ask how to do something. A tour is a short run of steps over the real screens. Each step dims the window, rings 1 real control and waits until the candidate clicks that control, or presses Next on a step with nothing to click. A tour acts on 1 practice job and company that it adds. A send on the practice job stops at a fake form on this computer, so nothing leaves it, and the tour deletes the practice job and its application when it ends or is skipped. The first tour starts after onboarding. "Show me how" in any chat starts the tour that fits | Decision, maintainer, 2026-12-22 ([plan][biz-tours]) |
| <a id="r13-18"></a>R13.18 | Each chat has a menu in its composer with 3 levels: Autopilot, which follows the autopilot switches; No sending, which plans, tailors and fills but sends no invite, message or application; and Read only, which reads the candidate's data, writes documents and opens no site. A level only narrows what the switches allow. When a level stops an action, Casey says so and names the level, as [R13.6][R13.6] does for a switch, with no card to click | Decision taken by the agent, 2026-12-22, from the canvas the maintainer reviewed |
| <a id="r13-19"></a>R13.19 | Casey clicks no button and no link of its choice on a page. The model is not told of `browser.click`, and a call to it fails with `no_click` at every level. The click comes back once the app can stop a send without recognising the button. Before, the words of a button and the form around it decided, and that is a guess. Only the words stop the link "Submit Application" of Qube Cinema's JazzHR form (`fixtures/apply/jazzhr-attach-resume.html`, line 415), and any button on a last page with no email and no file field. On Naukri, the last answer in a chat panel sends the application, and its button reads "Save" ([the lab's runs][naukri]) | Decision, manager, 2026-12-31, after the verifier's check of `278ff470`. [`AGENTS.md`][agents], "Nothing irreversible from a guess" |
| <a id="r13-20"></a>R13.20 | The alert of a spend limit has no "Wait until midnight", because the work waits without a press. Its line says when the limit resets, and its foot says how much work waits | Decision taken by the agent, 2026-12-31. It differs from the board `CaseyLimit` |
| <a id="r13-21"></a>R13.21 | The alert of a refused key reads "OpenRouter refused this key.", with the provider's name, as Settings does. The board `CaseyFailed` reads "Your Anthropic API key was refused" and says that the key was deleted or turned off, which the app can't know from a refused call | Decision taken by the agent, 2026-12-31 |
| <a id="r13-22"></a>R13.22 | The second button of the alert of a refused key is "Pick a model", and it opens the menu of the models. The board `CaseyFailed` draws "Use Claude Max instead", which fits only a user who has that plan. It also draws "Show details", and the app has no more to show | Decision taken by the agent, 2026-12-31 |
| <a id="r13-23"></a>R13.23 | The second button of the alert of a missing model is "Open AI models", the name that Settings gives that section. The board `CaseyNoModel` reads "Open Settings, AI providers" | Decision taken by the agent, 2026-12-31 |
| <a id="r13-24"></a>R13.24 | No alert says that jobs still get a keyword score, because the app gives none. The boards `CaseyLimit` and `CaseyNoModel` say so in their foot | Decision taken by the agent, 2026-12-31 |
| <a id="r13-25"></a>R13.25 | **Unbuilt.** `browser.click` comes back, and [R13.19][R13.19] ends, once the Applier's press and Casey's click go through the same 1 place in the app. That place refuses a press that sends. Casey has no second check of its own | Decision, manager, 2026-12-31 |
| <a id="r13-26"></a>R13.26 | **Unbuilt.** What that place decides depends on no word, tag, type or field of the page, because real pages give no sure sign. On Qube Cinema's form, "Attach resume" and "Submit Application" are both `<a href="#">` in the same form. On DoorDash's Greenhouse posting, "Apply" only leads down to the form, and the old check of the words refused it ([the run][old-words]) | Decision, manager, 2026-12-31 |
| <a id="r13-27"></a>R13.27 | **Unbuilt.** A send from Casey is only ever `apply.start`, with its level and its switch ([R13.6][R13.6], [R13.18][R13.18]). A click that would send fails with `only_the_user` at every level, also while Submit autopilot is on, and the reason names `apply.start` | Decision, manager, 2026-12-31. The code is a decision taken by the agent |

## 5. Design

### 5.1 The loop

`crates/core/src/agent/`:

1. Build the prompt: the system text (carried per [Q-PROMPTS][q-prompts], with the interview rule and the cost rule), the tool list (each tool's name, description, input schema, cost class), the last 40 messages, and where the chat stands (its job, its level, the switch, the user's language).
2. Call `llm::complete` with kind `chat`. Parse 1 JSON object. A reply that isn't 1 valid object gets 1 retry naming the error, then the turn ends with `agent_unparseable`.
3. A call goes through `dispatch::call` with a `Ctx` whose caller is `Caller::Agent(Turn { operation_id, level })`. The result, or the coded error, goes back into the next prompt in at most 6,000 characters. Its long lists and texts end early, and each says so.
4. When the call queued work, the turn waits until none of it is queued or runs, and the model reads how it ended. Work that waits for a hold can wait for days, so the turn goes on without it.
5. Stop at a reply with no call, at 8 calls, on cancel, or when the switch or the level refused a call ([R13.6][R13.6], [R13.18][R13.18]). A cancel also stops the work that the turn queued, and so does a cancel of a turn that waits. The chat then holds a message with the code that says why. For a cancel that code is `turn_stopped`, and the chat reads "You stopped Casey." The write that ends the turn also writes that message, so it is there before the first step and after a wait too.
6. At No sending, `apply.start` queues a run that only fills the form. It stops at the button that would send, with the code `no_sending`, and the turn ends there. The row of the run says that it sends nothing, so the database refuses the click even if the run tried it, and a restart starts the run again as it was. If the candidate takes the page of that run and presses Submit by hand ([R9.5][R9.5]), the app settles their submit.

The whole turn is 1 operation of kind `chat`. It has a lane of its own, `chat`, with a cap of 4. In `ai_requests` 4 turns that wait for their own tailors would hold every slot that the tailors need. Each tool call is its own dispatcher call and, where it queues work, its own operation with `parent_id` set to the turn. A message that the user sends while a turn runs joins that turn, which reads it at its next step.

Each step is on the disk before the next one starts. So a turn that waited for a provider goes on from the step it was at. A turn that the app's end cut off ends as interrupted, and its open step shows as stopped.

**The plan card.** 1 message of the turn holds its plan: the steps, each with its tool, how it stands and what it cost. The app writes the plan before the first tool starts and rewrites it when a tool starts or ends, so the window and the model read the same card.

- A plan that names no tool of Casey's is a broken reply, with the 1 retry of item 2.
- The work of a step, such as `tailor`, says what it likely costs. The ledger says what it did cost.
- A call that spends and is in no plan becomes a step of the card, so nothing is spent that the card does not show.
- A second plan in a turn keeps the steps that started and replaces the others.
- A step is `failed` when the work it queued failed, and `waiting` when that work waits for a hold. Once the work goes on, `chats.get` shows how it stands now, also after the turn ended. The plan is done when every step is done.

**The action card.** A tool that changes something the user can put back leaves the change on its step: what it is about, the old value and the new one of each setting, and the calls that put the old ones back. `chats.undo` runs those calls as the user, once. The model reads that the user undid it.

| What Casey calls | What the undo calls |
|---|---|
| `settings.update`, `prefs.save`, `applications.move`, `applications.update` | The same action, with the old values |
| `llm.routes.set`, `llm.routes.set_all` | `llm.routes.set` for each kind of work that changed |
| `applications.archive`, `applications.remove` | `applications.restore` |
| `jobs.trash`, `jobs.restore` | The other of the 2 |
| `jobs.apply` | `applications.remove`, when the application is new |
| `sources.follow`, `sources.unfollow` | The other of the 2 |

### 5.2 The tables

Migration 0036 adds the switch, migration 0037 creates `chats` and `chat_messages`, migration 0038 keeps whether a run of the Applier may send ([section 5.1](#51-the-loop), item 6), and migration 0042 creates `nudges`. Each lands with its first writer ([R2.3][R2.3]).

```sql
-- 0036
ALTER TABLE settings ADD COLUMN autopilot_apply INTEGER NOT NULL DEFAULT 1 CHECK (autopilot_apply IN (0, 1));

-- 0037
CREATE TABLE chats (
  id         TEXT PRIMARY KEY,
  title      TEXT NOT NULL,                 -- '' until the user writes or names it
  job_id     TEXT REFERENCES jobs (id) ON DELETE SET NULL,
  face       INTEGER NOT NULL CHECK (face BETWEEN 0 AND 11),   -- which of the 12 faces, for life
  level      TEXT NOT NULL DEFAULT 'autopilot' CHECK (level IN ('autopilot', 'no_sending', 'read_only')),
  turn_id    TEXT,                          -- the operation that answers now
  read_at    INTEGER,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE chat_messages (
  id           TEXT PRIMARY KEY,
  chat_id      TEXT NOT NULL REFERENCES chats (id) ON DELETE CASCADE,
  operation_id TEXT,                        -- the turn that wrote it, or null for the user's own
  role         TEXT NOT NULL CHECK (role IN ('user', 'casey', 'tool')),
  body         TEXT NOT NULL,               -- the text, or a step of Casey's as JSON
  sees         TEXT,                        -- what the user looked at when they wrote it, as JSON
  card         TEXT,                        -- JSON for a plan card or an action card, read whole
  card_state   TEXT CHECK (card_state IN ('open', 'done')),
  error_code   TEXT,                        -- why Casey stopped
  created_at   INTEGER NOT NULL
);

CREATE INDEX ix_operations_parent ON operations (parent_id);   -- what a turn queued

-- 0038
ALTER TABLE apply_runs ADD COLUMN sends INTEGER NOT NULL DEFAULT 1 CHECK (sends IN (0, 1));

-- 0042
CREATE TABLE nudges (
  kind     TEXT NOT NULL CHECK (kind IN ('reply', 'great_fit', 'new_jobs')),
  key      TEXT NOT NULL,                   -- the mail, the job, or the time of a count of new jobs
  shown_at INTEGER NOT NULL,
  PRIMARY KEY (kind, key)
) WITHOUT ROWID;
```

The chat's mood is computed from its turn, its last message and its plan, so no column holds it ([`AGENTS.md`][agents], 1 source of truth). Unread is computed too ([spec 02 section 5.10][s02-chats]).

### 5.3 Actions

| Action | Cost, reversibility | What it does |
|---|---|---|
| `chats.list` | Free, Read | The chats by page, the one that changed last first, and how many are unread |
| `chats.get` | Free, Read | 1 chat: its messages, each step of Casey's, and what its turn, or the work that a turn queued, waits for |
| `chats.new` | Free, ReversibleWrite | A chat about 1 job, or about nothing yet. A job keeps the 1 chat it has, and an empty chat is as good as a new one |
| `chats.rename`, `chats.delete` | Free, ReversibleWrite | A delete stops the turn first |
| `chats.read` | Free, ReversibleWrite | Keeps that the user read the chat up to now |
| `chats.set_level` | Free, ReversibleWrite | The chat's level ([R13.18][R13.18]) |
| `chats.undo` | Free, ReversibleWrite | Puts back what 1 step of Casey's changed ([section 5.1](#51-the-loop)) |
| `chats.send` | LlmSpend, ReversibleWrite | 1 user message, with what the user sees. Queues the turn. The first message names the chat: its first line, up to the last whole word within 60 characters |
| `nudges.next` | Free, ReversibleWrite | Today's nudge, if any. It counts as shown from then on, so Casey may not call it |
| `browser.*` | Free | The page that a turn has open ([section 5.5](#55-the-browser-tools)) |

`chats.*` are excluded from the agent's own tools (an agent that writes its own chats loops). Each change to a chat sends the event `chat.changed { id }`.

### 5.4 The UI

Per [`ui.md` section 4.8][ui-4.8]: the bubble with its nudge note; the window with the chat list (resize, collapse), the conversation, the plan card, the action cards, the composer; the footer line. The design's mic button waits for v0.2. Casey's mood follows the chat's state: think while a turn runs, joy when a plan finishes, wink on a nudge, calm on an empty chat.

**The nudge.** The window asks for it when the bubble comes on the screen, and again when a scan or a check of the mail has worked. The core takes the first news that no nudge told yet, in this order:

1. A mail since yesterday that asks for an interview or a test, or makes an offer, if the user has not seen it. A rejection makes no nudge.
2. The best new job with a score of 85 or more.
3. The number of jobs since yesterday, or since the last nudge with such a number.

A look with no news leaves the day free, so a later one can still find some.

The window floats at the bottom right, over every screen, the live view included. Docking it beside that view is a v0.1.1 question for testers (maintainer, 2026-12-14, [design section 13.1][chatagent]).

### 5.5 The browser tools

6 actions act on 1 page, for [R13.8][R13.8] to [R13.10][R13.10]. Each is free, runs in the page's own lane with that lane's deadlines, and is refused at Read only. The seventh, `browser.click`, waits for [R13.19][R13.19].

| Action | What it does |
|---|---|
| `browser.navigate` | Opens an http or https link |
| `browser.observe` | Lists the fields, then the buttons and the links, those of the page's header and footer last. Each has an id, a kind, a label, what it holds and what it offers |
| `browser.read_text` | The words that the page shows |
| `browser.type` | Types in a text field. It refuses a password field. It takes a line break only in a `textarea`, where Enter starts a new line on a form |
| `browser.choose` | Takes 1 option of a list, a group or a box, by the option's exact words. A wrong option's error names those on offer |
| `browser.upload` | Prints the user's own resume, or the resume of an application, to a PDF and gives it to a file field. It takes `resume` or a document's id, so a path is an unknown document |

An id holds for 1 look. An id from an older look, or of an element that the page took away, fails with `element_expired`.

**The page belongs to the turn.** The live view shows the pages of the Applier's runs, and not yet the page of a turn. So a turn has a page of its own, in the browser profile that the Applier uses. The first `browser.navigate` opens it, and it closes as the turn ends. Before that, and for the user's own call, the other 5 fail with `no_page`. The step that shows a turn's page in the live view hands Casey the page on the screen.

**An application goes out by `apply.start` alone.** It is the 1 path of an application: it writes the run before the click and settles it by reading ([`AGENTS.md`][agents], 1 path per action). So a call to `browser.click` fails with `no_click`, and Casey goes to another page by its link alone. 2 ways to send by chance are left, and no recording shows either. `browser.choose` presses 1 of 2 buttons that read "Yes" and "No", because many forms ask that way. `browser.type` presses Enter for a line break in a `textarea`, and the box of a chat can send on Enter.

**How the click comes back.** This part is unbuilt ([R13.25][R13.25] to [R13.27][R13.27]). The Applier's owner builds the 1 place on the branch `apply-stop-before-press`, as R11.46 of that branch. There it stops a run where the app would press Submit. The run knows that button by its words, in `onward` of [`run.rs`][onward]. For a click of Casey's choice the app has only those words too, so the place must learn from the press itself what the page does with it.

Hypothesis: Chrome can hold each request that the page makes while Casey acts, and the app lets go only what sends nothing. No run has tried it. A run on real pages comes before the code, and it counts how many clicks that send nothing make a request that looks like a send.

These are the edge cases of the click, and of the other acts that can send:

| Case | What happens | Where it is recorded |
|---|---|---|
| Qube Cinema's "Submit Application", an `<a href="#">` | Refused with `only_the_user`. The server gets the request for the page and no other | `jazzhr-attach-resume.html`. It leaves out the page's own script, so a press there sends nothing. A place that reads the page's requests needs a recording of what that script sends |
| Qube Cinema's "Attach resume", the same kind of link in the same form | Runs, and the page shows its file field | The same file |
| DoorDash's "Submit application", in a form whose method is GET | Refused. A form that goes out by GET is a send too | `greenhouse-1-box-ticked.html` |
| DoorDash's "Apply" at the top of the posting | Runs, and sends nothing | The same file |
| The button that sends on Workday's Review page, which has no email and no file field | Refused | Nowhere. `captured.json` holds questions of PwC, Motorola Solutions and HPE, with no page and no button. The case needs a recording of the page before the press |
| Workday's "Next", which posts the page's answers and opens the next page | Open. It sends the candidate's answers to the employer, and the application is not out yet | Nowhere |
| "Save" in Naukri's chat panel, which sends the application with the last answer | Refused | [The lab's runs][naukri], in words only |
| "Connect" or "Send" on LinkedIn | Refused. An invite and a message have their own actions | Nowhere |
| A link or a button that opens a page or a new tab | Runs, and Casey's page is the new one | `fixtures/browser/opens.html` |
| A click that changes nothing | Runs, and says that nothing changed | `fixtures/browser/opens.html` |
| "Yes" of a Yes and No pair, by `browser.choose` | Runs when it is an answer. A check of the words stopped the required "Yes" of OpenGov's Ashby form ([the lab's runs][opengov]). Refused when the press sends | Nowhere |
| A line break by `browser.type`, in a `textarea` that sends on Enter | Refused | Nowhere |
| A page that sends by itself, once a field has its last letter, its choice or its file | Refused, so typing, choosing and uploading go through the same place | Nowhere |
| A link that sends by GET, by `browser.navigate` or by a click | Open. No sign tells it from a link that opens a page | Nowhere |
| A page that sends some time after the click | Refused, also when the click has already answered. The place holds for as long as the turn has the page | Nowhere |
| The setting `stops_before_submit` is on | Nothing changes for Casey: no click sends with the setting off either | R11.46 of the branch above |

**The screenshot of [R13.8][R13.8] waits.** The app's request to a model carries text only.

### 5.6 Voice

Voice input comes in v0.2 ([`spec.md`][spec] row B7, [Q-VOICE][q-voice]). Its notes from the old design, the OS speech-to-text with on-device recognition per OS, move to row B7.

## 6. Tests

| Test | Kind | Proves |
|---|---|---|
| The tool list equals the dispatcher's actions minus the excluded ones; each excluded one has a reason | Rust unit | [R13.1][R13.1], [R13.2][R13.2] |
| A turn with the fake engine replaying recorded JSON replies: a 3-call plan runs in order; a 9th call is refused; a bad JSON reply retries once | Rust integration | [R13.3][R13.3], [R13.4][R13.4] |
| A paid plan returns a plan card and runs its steps at once, and the card reports each one | Rust integration | [R13.5][R13.5] |
| An apply with autopilot off is refused, Casey names the switch, no card is written, and the agent doesn't continue | Rust integration | [R13.6][R13.6] |
| A chat at No sending asked to apply fills the form and stops before Submit, names the level, and writes no card; a chat at Read only asked to scan opens no site; a chat at Autopilot with the submit switch off is still refused | Rust integration | [R13.18][R13.18] |
| The turn's operations carry `requested_by = agent` and its `parent_id` | Rust integration | [R13.7][R13.7] |
| Browser tools on a fixture page: observe returns ids; an id from an older observe fails with `element_expired`; navigate and type each run with no OK step | Rust integration with real Chrome | [R13.8][R13.8], [R13.9][R13.9] |
| A call to `browser.click` fails with `no_click` at each level, and the text that the model gets does not name it | Rust integration | [R13.19][R13.19] |
| Stop before the first step, while a turn waits for credits, and after the answer: the first 2 leave "You stopped Casey." and stop the work that the turn queued. The third changes nothing | Rust integration | [Section 5.1](#51-the-loop), item 5 |
| Qube Cinema's recorded form: Casey attaches the resume with a click. A click on "Submit Application" fails with `only_the_user` at No sending and at Autopilot, with the switch off and on, and the server gets no form. Unbuilt | Rust integration with real Chrome | [R13.25][R13.25], [R13.26][R13.26], [R13.27][R13.27] |
| DoorDash's recorded posting: "Apply" runs, and "Submit application" fails the same way. Unbuilt | Rust integration with real Chrome | [R13.26][R13.26], [R13.27][R13.27] |
| Unbuilt, because no recording has it: Workday's Review page | Rust integration with real Chrome | [R13.26][R13.26] |
| Upload by document id attaches the PDF; a path argument is refused | Rust integration | [R13.10][R13.10] |
| Asked to "solve this HackerRank problem" or "answer my interview question", the system prompt's rule makes the replayed model decline; a live check on 1 real engine confirms it | Rust integration and live | [R13.11][R13.11] |
| A nudge shows once a day and never repeats its key | Rust integration | [R13.13][R13.13] |
| The bubble, the nudge, the window with many chats, a running turn, a plan card in each step state, an action card with Undo, the collapsed list, and Casey floating on Discover and on the live view. Light, dark, Arabic, axe | Playwright | [`ui.md` section 4.8][ui-4.8], [R13.20 to R13.24][R13.20] |
| Live: on the maintainer's `claude` CLI subscription (old app D101), "find backend roles in Bengaluru posted this week and score the top 5" runs end to end | live, the maintainer | [R13.3][R13.3], [R13.14][R13.14] |
| A run needs a new fact for Northwind with no Northwind thread: Casey opens the thread, unread, the bubble shows 1, the run stays in Working, and the answer resumes it. Unbuilt, as [R13.16][R13.16] says | Playwright | [R13.16][R13.16] |

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T13.1 | The chat prompt carried per [Q-PROMPTS][q-prompts]. The questions this step needed are answered: Q-VOICE and Q-RESEARCH ([design section 18.1][s18.1], [R7.25][r7-25-13]) | Step 12 | Provenance lines committed |
| T13.2 | Migrations 0036 and 0037; the agent flags on every action; the loop with the fake engine | T13.1 | The loop and tool-list tests pass |
| T13.3 | Plan cards, action cards, the autonomy path | T13.2 | Their tests pass |
| T13.4 | The browser tools and their OK rules | T13.2 | Their tests pass |
| T13.5 | The Casey bubble, window, chat list, cards, nudges; 13 languages | T13.3, T13.4 | Screenshots, axe clean |
| T13.7 | The live turn | T13.5; the maintainer | Recorded on the issue |

## 8. Exit check

1. [Section 6][s6] passes on CI.
2. The live turn is recorded.
3. A fresh agent passed the step's pull requests in the Shipping step of the [build flow][build-flow].
4. [`talk.md`][talk] names step 14, task T14.1, as next.

<!-- link targets -->
[R2.3]: 02-store-and-runner.md#r2-3
[agents]: ../AGENTS.md#engineering-defaults
[R1.3]: 01-skeleton.md#r1-3
[R13.1]: 13-chat-agent.md#r13-1
[R13.10]: 13-chat-agent.md#r13-10
[R13.11]: 13-chat-agent.md#r13-11
[R13.13]: 13-chat-agent.md#r13-13
[R13.14]: 13-chat-agent.md#r13-14
[R13.2]: 13-chat-agent.md#r13-2
[R13.3]: 13-chat-agent.md#r13-3
[R13.4]: 13-chat-agent.md#r13-4
[R13.5]: 13-chat-agent.md#r13-5
[R13.6]: 13-chat-agent.md#r13-6
[R13.7]: 13-chat-agent.md#r13-7
[R13.8]: 13-chat-agent.md#r13-8
[R13.9]: 13-chat-agent.md#r13-9
[afterthesubmit]: ../out-of-scope/after-the-submit.md
[chatagent]: ../docs/design/product-and-build.md#131-casey-the-chat-agent
[chatagent-1]: ../docs/design/product-and-build.md#131-casey-the-chat-agent
[chatagent-2]: ../docs/design/product-and-build.md#131-casey-the-chat-agent
[chatagent-4]: ../docs/design/product-and-build.md#131-casey-the-chat-agent
[chatagent-5]: ../docs/design/product-and-build.md#131-casey-the-chat-agent
[q-prompts]: ../docs/design/README.md#18-decisions-made
[s18.1]: ../docs/design/README.md#181-decisions-the-maintainer-made
[build-flow]: ../agents/build-flow.md#the-flow-for-a-build-step
[q-voice]: ../docs/design/README.md#18-decisions-made
[s6]: #6-tests
[spec]: ../docs/spec.md
[talk]: ../talk.md
[ui-2]: ui.md#2-where-the-design-disagrees-with-the-values
[ui-3.4]: ui.md#34-icons-and-casey
[ui-4.8]: ui.md#48-casey
[values]: ../VALUES.md
[values-items]: ../VALUES.md#what-we-stand-for
[R13.16]: 13-chat-agent.md#r13-16
[ui-4.1]: ui.md#41-the-sidebar
[biz-tours]: ../docs/design/product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011
[r7-25-13]: 07-tailoring.md#r7-25
[R13.18]: #r13-18
[R13.19]: #r13-19
[R13.20]: #r13-20
[R13.25]: #r13-25
[R13.26]: #r13-26
[R13.27]: #r13-27
[onward]: https://github.com/findsyoujobs/findsyoujobs-desktop/blob/ffba1ebb/crates/core/src/apply/run.rs#L353-L366
[old-words]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-casey/step2/tests-with-the-old-check-of-the-words.txt
[opengov]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#10-why-forms-were-not-sent
[applier]: 11-applier.md#55-the-ui
[naukri]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#11-next-experiments
[s02-chats]: 02-store-and-runner.md#510-caseys-questions-built-with-step-3
[R9.5]: 09-browser.md#r9-5
