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
| <a id="r13-2"></a>R13.2 | Casey changes settings, and each change is 1 card naming the old value and the new one, so the candidate can put the old one back (maintainer, 2026-12-14, the screen review: sending the candidate to Settings for a number they just asked Casey for is the wrong answer). An action can be marked `agent: excluded` with a reason. Excluded: keys and accounts, prompts, saving the master resume, the applicant details, emptying the trash, deleting forever, "I submitted it", attaching or removing the user's files, LinkedIn login and logout, turning LinkedIn on or off, and data folder actions. Also excluded, from the build: the mailbox's connect, sign-in, on and off, which mail the app may read, what a screen reports about itself (`app.ready`, `mail.seen`, `onboarding.complete`, `browser.show`, `browser.hide`), the user's own hands on a live page (`browser.take_control`, `browser.input`, `browser.hand_back`), and `chats.*` ([section 5.3](#53-actions)). Casey can't turn "Submit on autopilot" on or off with `settings.update`, because Casey would then lift its own limit. A change and its card are saved together, and so are an undo and the mark on its card: both or neither. A card is undone once ([section 5.1](#51-the-loop)) | Requirement, old app AS-6, `tools.py` `EXCLUDED`. That they are saved together: decision, manager, 2027-01-01 |
| <a id="r13-3"></a>R13.3 | The model replies with 1 JSON object per turn step: a message, or a message and 1 tool call. Every engine (HTTP and CLI) runs it through `llm::complete` | Requirement, old app D89 |
| <a id="r13-4"></a>R13.4 | A turn makes at most 8 tool calls; the prompt carries the last 40 messages and at most 6,000 characters of each tool result. The long lists and texts of a result end early, and its short fields stay, such as the price of a score | Requirement, old app `agent.py` |
| <a id="r13-5"></a>R13.5 | Before a plan that spends (any cost class but Free), Casey shows the plan card with each step and its cost. The plan then runs at once and the card reports each step as it finishes: there is no Start button (maintainer, 2026-12-14, the screen review) | Requirement, [design section 13.1][chatagent-4], [`ui.md` section 4.8][ui-4.8] |
| <a id="r13-6"></a>R13.6 | When the dispatcher refuses a call because the action's autopilot is off, Casey says so in the chat and names the switch that would allow it. No card asks for a click, because v0.1.0 has no manual approve step, and the agent doesn't resume by itself | Requirement, maintainer 2026-12-14 (the screen review), replacing the confirmation card of old app AS-3 and AS-7 |
| <a id="r13-7"></a>R13.7 | Casey's operations run with `requested_by = agent`, in the user's lanes (a user waits in the chat), and land in the activity panel and the ledger | Requirement, [design section 13.1][chatagent-5], old app AS-2 |
| <a id="r13-8"></a>R13.8 | Browser tools act on the page the view shows: observe (an element table with ids that expire on the next observe, plus a screenshot for a vision model), click, type, choose, upload, navigate, read text. They run on that page's lane with its deadlines. The click waits for [R13.19][R13.19], the choice for [R13.28][R13.28], the typing for [R13.29][R13.29], the upload for [R13.30][R13.30], and the screenshot for [section 5.5](#55-the-browser-tools) | Requirement, [design section 13.1][chatagent-2] |
| <a id="r13-9"></a>R13.9 | Clicking, uploading and navigating in the browser run without asking, as typing and choosing do: v0.1.0 has no OK step in the chat. The upload rail of [R13.10][R13.10] is what holds an upload. The click waits for [R13.19][R13.19], the choice for [R13.28][R13.28], the typing for [R13.29][R13.29], and the upload for [R13.30][R13.30] | Requirement, maintainer 2026-12-14 (the screen review), replacing old app AS-10 |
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
| <a id="r13-28"></a>R13.28 | Casey chooses no option of a list and ticks no box on a page. The model is not told of `browser.choose`, and a call to it fails with `no_choose` at every level. On a form that asks with 2 buttons, "Yes" and "No", a choice is a press on a button, and it may send. The choice comes back with the click of [R13.19][R13.19] | Decision, manager, 2026-12-31 |
| <a id="r13-29"></a>R13.29 | Casey types no text on a page. The model is not told of `browser.type`, and a call to it fails with `no_type` at every level. A page can send its form as a text goes in, or as the field loses the cursor. The typing comes back with the click of [R13.19][R13.19] | Decision, manager, 2026-12-31, after the verifier's check of `83575a8f` |
| <a id="r13-30"></a>R13.30 | Casey uploads no file to a page. The model is not told of `browser.upload`, and a call to it fails with `no_upload` at every level. A page can send its form as soon as its file field gets a file. The upload comes back with the click of [R13.19][R13.19] | Decision, manager, 2026-12-31, after the verifier's check of `83575a8f` |

## 5. Design

### 5.1 The loop

`crates/core/src/agent/`:

1. Build the prompt: the system text (carried per [Q-PROMPTS][q-prompts], with the interview rule and the cost rule), the tool list (each tool's name, description, input schema, cost class), the last 40 messages, and where the chat stands (its job, its level, the switch, the user's language).
2. Call `llm::complete` with kind `chat`. Parse 1 JSON object. A reply that isn't 1 valid object gets 1 retry naming the error, then the turn ends with `agent_unparseable`.
3. A call goes through `dispatch::call` with a `Ctx` whose caller is `Caller::Agent(Turn { operation_id, level })`. The result, or the coded error, goes back into the next prompt in at most 6,000 characters. Its long lists and texts end early, and each says so.
4. When the call queued work, the turn waits until none of it is queued or runs, and the model reads how it ended. Work that waits for a hold can wait for days, so the turn goes on without it.
5. Stop at a reply with no call, at 8 calls, on cancel, or when the switch or the level refused a call ([R13.6][R13.6], [R13.18][R13.18]). A cancel also stops the work that the turn queued, and so does a cancel of a turn that waits. If the user asked for the same work meanwhile, for example with "Score this job", that work is theirs and goes on. Casey never takes over work that the user asked for. Work that runs hears it at once, and work that the store starts after it ends without its run, so no model call starts after a cancel. The chat then holds a message with the code that says why. For a cancel that code is `turn_stopped`, and the chat reads "You stopped Casey." A step whose queued work a cancel ended shows as stopped, and not as failed. The write that ends the turn also writes that message, so it is there before the first step and after a wait too. The write of the last words is the line. Once the turn has handed them to the store, a cancel waits for the result of that write, and until then it stops nothing. If the store keeps them, the cancel changes nothing: the turn ends as it does without a cancel, and the work that it queued goes on. That work belongs to an answer that the user sees, so its model call is no call after a cancel. If the store refuses them, or if the user wrote more meanwhile and the turn goes on, the cancel acts at once. A message that the user sends after a cancel always gets a turn of its own, also while the store has not yet ended the cancelled turn. The write that keeps the message then ends that turn in the chat first, so "You stopped Casey." stands above the message. A message sent before a cancel stops with the turn that would have read it.
6. At No sending, `apply.start` queues a run that only fills the form. It stops at the button that would send, with the code `no_sending`, and the turn ends there. The row of the run says that it sends nothing, so the database refuses the click even if the run tried it, and a restart starts the run again as it was. If the candidate takes the page of that run and presses Submit by hand ([R9.5][R9.5]), the app settles their submit.

The whole turn is 1 operation of kind `chat`. It has a lane of its own, `chat`, with a cap of 4. In `ai_requests` 4 turns that wait for their own tailors would hold every slot that the tailors need. Each tool call is its own dispatcher call and, where it queues work, its own operation with `parent_id` set to the turn. A message that the user sends while a turn runs joins that turn, which reads it at its next step.

Each step is on the disk before the next one starts. So a turn that waited for a provider goes on from the step it was at. A turn that the app's end cut off ends as interrupted, and its open step shows as stopped.

**The plan card.** 1 message of the turn holds its plan: the steps, each with its tool, how it stands and what it cost. The app writes the plan before the first tool starts and rewrites it when a tool starts or ends, so the window and the model read the same card.

- A plan that names no tool of Casey's is a broken reply, with the 1 retry of item 2.
- The work of a step, such as `tailor`, says what it likely costs. The ledger says what it did cost.
- A call that spends and is in no plan becomes a step of the card, so nothing is spent that the card does not show.
- A second plan in a turn keeps the steps that started and replaces the others.
- A step is `failed` when the work it queued failed, and `waiting` when that work waits for a hold. Once the work goes on, `chats.get` shows how it stands now, also after the turn ended. The plan is done when every step is done.

**The action card.** A tool that changes something the user can put back leaves the change on its step: what it is about, the old value and the new one of each setting, and the calls that put the old ones back. The store saves the change and its card in 1 transaction. `chats.undo` runs the calls of the card as the user, once. The model reads that the user undid it.

**The undo.** The store saves every call of an undo and the mark "undone" on its card in 1 transaction (Decision, manager, 2027-01-01). So these rules hold:

- If 1 of the calls fails, or if the app stops before the end, nothing goes back, and the card still offers "Undo".
- If 2 presses on "Undo" arrive together, the first one puts the change back. The second one fails with `invalid_input` and changes nothing.
- An undo that the app refuses, such as the removal of an application that went out, leaves the card as it was.
- What no transaction can hold runs outside it. `applications.remove` stops the work of the application first. `jobs.restore` can read the posting again first. It then saves nothing if the job went in or out of the trash meanwhile.

**The undo of a job board.** The user's own turn of the board's switch never falls inside Casey's change or inside its undo, because each is 1 transaction ([R5.40][R5.40]). If the user changed the board after Casey did, these rules hold (Decision taken by the agent, 2026-12-31):

- The undo of a follow or an unfollow leaves the switch where the user last put it by hand. A press on Undo of another card is no turn of the switch by hand, so 2 cards undone from the newest to the oldest leave the board as it was before both.
- What the card names goes back, even if the user changed it since: the follow, or the switch on the card of a switch. The press on Undo is the user's newest word on it, and the card then says "Undone".
- What the user does after the press on Undo stays.

| What Casey calls | What the undo calls |
|---|---|
| `settings.update`, `prefs.save`, `applications.move`, `applications.update`, `applications.set_settled` | The same action, with the old values |
| `llm.routes.set`, `llm.routes.set_all` | `llm.routes.set` for each kind of work that changed, all in 1 transaction |
| `applications.archive`, `applications.remove` | `applications.restore` |
| `jobs.trash`, `jobs.restore` | The other of the 2 |
| `people.set` | The same action, with the old values. It takes 1 limit in a call, so each limit that the user had set by hand gets a call of its own. A change of the plan takes those numbers away ([R12.5][R12.5]) |
| `jobs.set_referrer` | The same action, with the old values |
| `jobs.apply` | `applications.remove`, when the application is new |
| `sources.follow`, `sources.unfollow` | The other of the 2, then `sources.set_enabled` with the value from before the call, because a follow turns the board on. If the user turned that switch since, the call has the user's value ([R5.40][R5.40]) |
| `sources.set_enabled` | The same action, with the old value ([R5.40][R5.40]) |

### 5.2 The tables

Migration 0036 adds the switch, migration 0037 creates `chats` and `chat_messages`, migration 0038 keeps whether a run of the Applier may send ([section 5.1](#51-the-loop), item 6), and migration 0043 creates `nudges`. Each lands with its first writer ([R2.3][R2.3]).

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

-- 0043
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
3. The number of jobs since yesterday, or since the last nudge with such a number. The jobs of the first scan are not in it.

A look with no news leaves the day free, so a later one can still find some.

The window floats at the bottom right, over every screen, the live view included. Docking it beside that view is a v0.1.1 question for testers (maintainer, 2026-12-14, [design section 13.1][chatagent]).

### 5.5 The browser tools

Casey has 3 actions on 1 page, for [R13.8][R13.8]. Each is free, runs in the page's own lane with that lane's deadlines, and is refused at Read only.

| Action | What it does |
|---|---|
| `browser.navigate` | Opens an http or https link |
| `browser.observe` | Lists the fields, then the buttons and the links, those of the page's header and footer last. Each has an id, a kind, a label, what it holds and what it offers |
| `browser.read_text` | The words that the page shows |

4 more actions wait until the app can check each request that a page makes. A call to each fails with a code of its own.

| Action | What it does once it is back | Code until then |
|---|---|---|
| `browser.click` | Presses a button or a link | `no_click` ([R13.19][R13.19]) |
| `browser.choose` | Chooses an option of a list, or ticks a box | `no_choose` ([R13.28][R13.28]) |
| `browser.type` | Types in a text field. It refuses a password field | `no_type` ([R13.29][R13.29]) |
| `browser.upload` | Prints the user's own resume, or the resume of an application, to a PDF and gives it to a file field. It takes `resume` or a document's id, so a path is an unknown document ([R13.10][R13.10]) | `no_upload` ([R13.30][R13.30]) |

An id holds for 1 look. An id from an older look, or of an element that the page took away, fails with `element_expired`.

**The page belongs to the turn.** The live view shows the pages of the Applier's runs, and not yet the page of a turn. So a turn has a page of its own, in the browser profile that the Applier uses. The first `browser.navigate` opens it, and it closes as the turn ends. Before that, and for the user's own call, the other actions on a page fail with `no_page`. The step that shows a turn's page in the live view hands Casey the page on the screen.

**Casey sends an application by `apply.start`.** That action writes the run before the click and settles it by reading ([`AGENTS.md`][agents], 1 path per action). Casey has no tool that fills in or presses anything on a page. So it opens the next page by its link, and tells the user what to fill in and press. `browser.navigate` can still send something by the address it opens, as the next paragraph says.

**1 way to send is left, and it is `browser.navigate`.** An address can carry the fields of a form in its query, so opening it sends that form. A link can also act as it opens. The action stays, because reading a page is Casey's work (Decision, manager, 2026-12-31). It can send at No sending too, because Casey may open a page at that level. So until the check below is built, [R13.18][R13.18] holds for every other tool, and only the system text holds this one. It tells the model to open a page only to read it, and never to put an answer of the user's in an address (Decision taken by the agent, 2026-12-31).

**What closes it.** The app will check each request that its browser makes, and refuse 1 whose address or body carries an answer of the candidate. The Applier's owner builds that check on the branch `apply-stop-before-press`. The 4 actions above come back behind the same check.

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
| The store refuses an undo at its second call, and at the mark on its card: nothing went back, and the next press on "Undo" puts everything back | Rust integration | [R13.2][R13.2] |
| 2 presses on "Undo" arrive together: 1 puts the change back, and 1 fails with `invalid_input` | Rust integration | [R13.2][R13.2] |
| The store refuses the card of Casey's change, for each action that has an undo: the change is not there either | Rust integration | [R13.2][R13.2] |
| The undo of an application that went out meanwhile is refused, and its card still offers "Undo" | Rust integration | [R13.2][R13.2] |
| The turn's operations carry `requested_by = agent` and its `parent_id` | Rust integration | [R13.7][R13.7] |
| Asked what AI cost this month, with 2 calls in the last millisecond of November and 48 in December: Casey's model reads 49 calls with its own, their tokens, and the calls of each kind of work. By month it reads all 51, and the text of the tool says that these go back to the first call | Rust integration | [R13.1][R13.1] |
| Browser tools on a fixture page: observe returns ids; an id from an older observe fails with `element_expired`; navigate runs with no OK step. The typing runs below its refusal | Rust integration with real Chrome | [R13.8][R13.8], [R13.9][R13.9] |
| A call to `browser.click` fails with `no_click` at each level, and the text that the model gets does not name it | Rust integration | [R13.19][R13.19] |
| A call to `browser.choose` fails with `no_choose` at each level, the text that the model gets does not name it, and each list, group and box of a fixture page keeps what it held | Rust integration with real Chrome | [R13.28][R13.28] |
| A call to `browser.type` fails with `no_type`, and a call to `browser.upload` with `no_upload`, at each level. The text that the model gets names neither, and each field of a fixture page keeps what it held | Rust integration with real Chrome | [R13.29][R13.29], [R13.30][R13.30] |
| Stop before the first step, while a turn waits for credits, as Casey queues a score, and after the answer: the first 3 leave "You stopped Casey." and stop the work that the turn queued. The fourth changes nothing, also while the app saves the answer and before the turn's operation ends | Rust integration | [Section 5.1](#51-the-loop), item 5 |
| Stop a turn whose score waits, while another write holds the store for 2 s: the turn and the score end as `cancelled` with no error code | Rust integration | [Section 5.1](#51-the-loop), item 5 |
| Stop after the user asked for Casey's score with "Score this job", while that score waits, as the store starts it, and while it runs: the turn ends as `cancelled`, and the score ends with its own result. A Stop ends each score of its own turn, and no score of the user, of the app or of another chat | Rust integration | [Section 5.1](#51-the-loop), item 5 |
| The store refuses the write of a Stop once: the turn and its score end as `cancelled`, and the chat reads "You stopped Casey." It refuses it twice: the score ends as `cancelled` once the limit goes up, with no model call. Both also as the turn starts to wait for credits | Rust integration | [Section 5.1](#51-the-loop), item 5 |
| Stop while the store starts a score of Casey's, or lets its model call through: the score ends as stopped, and its model gets no request. A Stop after the answer leaves a score that runs, or that starts later, as it is | Rust integration | [Section 5.1](#51-the-loop), item 5 |
| Stop while the app saves the answer, with a score of Casey's that runs, or that the store starts just before the answer: the chat ends with the answer, the score goes on, and the turn ends as `succeeded`. If the store refuses the answer, or if the user wrote more meanwhile, the turn and the score end as `cancelled` | Rust integration | [Section 5.1](#51-the-loop), item 5 |
| Stop and then send a message, while the store is busy, while it starts the turn, and while it refuses the turn's answer: "You stopped Casey." stands above the message, a new turn answers it, and the first turn ends as `cancelled` with its work. Send a message and then Stop: no turn answers it | Rust integration | [Section 5.1](#51-the-loop), item 5 |
| Stop while the work that Casey queued waits for the spend limit: its step shows as stopped in the log and in the plan, and the step after it as not begun | Rust integration | [Section 5.1](#51-the-loop), item 5 |
| A turn that the user stopped: the line stands outside Casey's bubble, the log stays open, and the plan reads "Stopped" and "Not started". Each nudge names what a press opens | UI | [`ui.md` section 4.8][ui-4.8] |
| Upload by document id attaches the PDF; a path argument is refused. The upload runs below its refusal | Rust integration with real Chrome | [R13.10][R13.10] |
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
[R5.40]: 05-discovery.md#r5-40
[R2.3]: 02-store-and-runner.md#r2-3
[agents]: ../AGENTS.md#engineering-defaults
[R1.3]: 01-skeleton.md#r1-3
[R12.5]: 12-linkedin-plugin.md#r12-5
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
[R13.28]: #r13-28
[R13.29]: #r13-29
[R13.30]: #r13-30
[applier]: 11-applier.md#55-the-ui
[naukri]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#11-next-experiments
[s02-chats]: 02-store-and-runner.md#510-caseys-questions-built-with-step-3
[R9.5]: 09-browser.md#r9-5
