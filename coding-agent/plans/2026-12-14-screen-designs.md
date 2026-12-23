# Plan: the v0.1.0 screen designs

**What changes.** Every v0.1.0 screen gets a high-fidelity design in 1 Claude Design canvas, [Finds you jobs v0.1.0 screens](https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r), before any app code. The maintainer reviews each batch in the canvas, and a batch's Linear issues leave "In Review" only on the maintainer's word ([build flow, Screens][flow-screens]).

**Inputs, read for every screen:**

- The old app's screen, its features and its known defects: [the old app inventory][inv], 23 screens and 95 screenshots. Its closing table marks each screen "carry" or "improve".
- The 2a light and 2b dark language: [the design artifact][artifact]. It draws Discover, Applications, Casey and the sidebar. It is guidance, not a contract.
- T3 Code's patterns: [the T3 Code UX study][t3], section "Patterns to adopt for findsyoujobs".
- The requirements: [the design hub][hub], its [section 18.1][d181] decisions, and the step specs in [`specs/`][specs], [`specs/ui.md`][ui] first.
- [`VALUES.md`][values]: calm, no streaks, no pressure, and zero manual actions once autopilot is on.

**The rules for every screen:**

1. Each screen shows light and dark, its empty, loading, populated and error states, and its narrowest window width.
2. Each defect the inventory found on the old screen is fixed in the design, and the screen's notes name the fix.
3. Each control names its action. The UI and Casey call the same action ([engineering default "1 path per action"][agents]).
4. v0.1.0 has no manual approve step and no manual send. A screen shows what autopilot did and lets the candidate stop or undo where undo exists.
5. No phone screen and no sync screen. Those belong to v0.1.1.

## Batches, in review order

Each batch is 1 Linear issue per screen. A batch is drawn, then reviewed, then the next batch starts. Feedback from a batch changes later batches before they are drawn.

| Batch | Screens | Why this order |
|---|---|---|
| 1 | The shell (sidebar, Casey panel, run inbox, toasts, command palette, banners), Discover jobs, Job detail | They set the visual language every other screen uses |
| 2 | Onboarding, every step: language and country, resume import, titles and preferences, LLM provider, Chrome check, mailbox, LinkedIn, autopilot, scan interval, done | The first thing a candidate sees |
| 3 | Applications board, Application detail with History, Tailored resume and cover letter review, Questions to answer | The core loop after a job is saved |
| 4 | The live application view (screencast with Watching and Take control), the Applier's step log, accounts and codes | The Applier is the hardest screen to trust |
| 5 | Referrals on LinkedIn: people, asks and their states, the monthly notes quota | Outreach |
| 6 | Casey in depth: the work log, action cards, autonomy chips | Casey can do anything the UI can |
| 7 | Usage and Activity: cost, tokens, limits, the risk view per site and account, the operations ledger | The candidate sees what ran and what it cost |
| 8 | Settings, every section, and My resume | Last, because each setting belongs to a screen above |

## Review decisions, batches 1 and 2

The maintainer commented on the canvas on 2026-12-14 (44 threads). These are the decisions. The canvas is redrawn to match.

The shell:

- No toasts. The run inbox (Needs you, Working, Done) sits at the bottom of the sidebar. Search and the 5 screens sit at the top.
- Search is 1 deep search over all app data: jobs, companies, applications, people, Casey chats, documents and activity. It opens no modal and lists no actions. Results replace the screen list in the left pane while the box holds a query. Esc restores the list.
- Each Casey chat gets its own Casey face: a circle with Casey's eyes and smile, in 1 of 12 colour pairs. The open chat has a ring, an unread chat has a dot, and a working chat's face animates.
- Chats older than 2 days fold under "Older than 2 days" without a click.
- Casey floats over the screen in v0.1.0. Docking it is a question for testers in v0.1.1.
- Done runs clear after 1 day. Activity keeps every run. v0.1.1 may merge the run inbox into Activity.
- v0.1.0 has no sign-in and 1 workspace, so the account button shows no name. The name shows from v0.1.1, after sign-in to the sync server. Workspaces, 1 per country or work profile, wait for v0.1.1.

Discover and Job detail:

- The app runs 1 copy. Opening it again focuses the open window, so "another copy holds the data folder" can't happen. The error state shows a scan that failed offline instead.
- The source shows on every row. Trashed jobs get a Trashed tab after Closed.
- Job detail tabs: Posting first, then Fit, then History. Testers may move Fit first.
- A red flag holds autopilot until the candidate clears it. An orange flag only informs.
- Apply now skips the 2-day referral wait with no question. Save adds a job below the minimum score to autopilot's work.
- No Full breakdown modal. The Fit tab shows all 7 factors.
- Ask Casey opens a new Casey chat about that job, for plans and custom asks such as "ask people who have worked there 5 years or more".

Onboarding:

- Step order: language and country, resume, AI model, what you want, Chrome, mailbox, LinkedIn, autopilot, done.
- Country sets which country the app scans. Language sets the app's own language.
- Onboarding needs a resume. "I don't have a resume" opens Build my profile: steps like an application form, which end by writing the master resume. No step offers "Look around first".
- The profile is the source. The master resume is an export of the profile, and the candidate edits the profile like a career page. CAR statements (challenge, action, result) per job come in a later version.
- The resume step's "what the app found" block has Edit on each field. Its 3 warnings show here and in My resume.
- The AI step never skips. A signed-in CLI shows Ready, the candidate may add more providers, and Next stays enabled. Rows use each provider's logo, as T3 Code's provider step does.
- Without a model, jobs get keyword scores. Applying needs a model, so autopilot applies once the candidate adds one.
- 1 pay floor in 1 currency, converted for jobs in other countries.
- v0.1.0 adds no check when the resume's city and the chosen country differ.
- Chrome only in v0.1.0. Other Chromium browsers are a v0.1.1 question.
- The LinkedIn risk line stays. Microsoft keeps its own button. The mailbox reads all mail.
- The scan interval names its number: "Every 4 hours". The minimum score is a slider from targeted to broad, 75 by default, with the score shown.
- Done opens Discover in its first-scan state, which says what happens next.

## Review decisions, round 2

The maintainer left 10 more threads on 2026-12-15 and asked for less helper text on every screen. These are the decisions. Where a comment left a choice open, the line says which reading the canvas draws.

The shell:

- Older chats fold under "Show older conversations". Their faces stay hidden until the candidate opens it.
- The sidebar's bottom row lists Usage, then Settings.
- Pressing the autopilot card opens Up next: the queue of every job autopilot will work, in order, like a music player's queue. The job in progress sits on top. Each row opens to its steps: tailor the resume, ask 3 people for a referral, wait for replies, fill and submit. The pause button stays on the card. Up next is a screen, not a modal.

Discover and Job detail:

- The Fit card takes the top of Job detail, where "What autopilot does next" sat. It follows 1 template, 1 row each: 📍 location, 💰 salary, skills, years, level, visa. Each row says match or miss and the fact behind it. Red and orange flags show in the card.
- Job detail tabs are Posting, then History. The Fit tab is gone, because the Fit card shows the same 7 factors.
- Pay comes from the posting. If the posting names none, the card shows an estimate and its source, such as Glassdoor or AmbitionBox. The header shows the company's Glassdoor rating and its size from LinkedIn. Reading those sites is not tested yet (spec 06 holds the open question).
- Autopilot's progress shows only for a job in autopilot's work: one the candidate chose, or one at or above the minimum score. It is 1 line under the Fit card that opens to the 5 steps. A job outside autopilot's work shows no progress at all.
- Save is gone. The 2 buttons are Apply with referral and Apply now. Either one saves the job, puts it in Applications and adds it to Up next. Apply with referral waits up to 2 days for a referral reply. Apply now skips the wait.
- A job the candidate applied to stays in the Discover list. Jobs posted more than 14 days ago and closed jobs fold under "Show older jobs" at the end of the list.

Referrals:

- The LinkedIn invite note carries the referral ask by default. A bare invite with the ask after the accept happens only when the candidate asks for it, or when the month's invite notes are used up.

Onboarding:

- Build my profile's end date is a date picker with a "Currently working here" checkbox under it.
- Step 1 shows no explanation under Language and Country.

Every screen:

- A label that names its control gets no helper line under it. An empty state is 1 line and 1 button. An error says what failed in 1 line, then the action.
- The text that stays is facts: numbers, times, names, sources and what the app will do next. Reasons move into a tooltip, or into the canvas notes for the reviewer.
- The lines the maintainer praised stay: the resume suggestions, the mailbox line that names the resume's email, and the LinkedIn step's 2 lists.

## Review decisions, round 3

The maintainer left 12 more threads on 2026-12-16, up to the live view. These are the decisions.

- **The resume step:** 1 upload box, "Upload your latest resume", with "Fill in my profile by hand" under it, as on most application forms ([R4.26][r426]).
- **1 profile card:** the upload and the by-hand path end on the same card. By hand, it fills over 4 pages: You, Jobs, Education and skills, Your resume. A page bar names each page and how many are left, and a finished page is a link. A finished page turns into its read-only block with Edit.
- **The master resume:** it is written on page 4 of the same flow, with Back, "Use this resume" and Save as PDF.
- **The mailbox:** the step recommends a new address only for the job search, with Make a Gmail address ([R4.23][r423]).
- **Chrome:** v0.1.0 stays Chrome only. Lab run X40 drove Brave, Edge, Opera and Vivaldi with the same CDP client, and real sites in each are untested. The design file puts every Chromium browser in v0.2. The maintainer suggested v0.1.1, and that is still open.
- **Referral replies:** the AI model labels each reply per person as yes, no or other. 2 yeses make 2 History rows, each quoting the reply ([R12.23][r1223]).
- **The live view:** the run's sidebar row is the selected item, Applications is not, and the back button is gone ([ui.md][ui]).
- **Praise kept:** step 8's autopilot board, and CAR statements in v0.1.1.

## Review decisions, round 4

The maintainer left 13 more threads on 2026-12-18 and 2026-12-20. These are the decisions.

- **No country question:** step 1 asks only the language, and Settings, General has no country. Home is the profile's city. The target countries come from the places in What you want, and each one other than home asks the right to work there ([R4.20][r420]).
- **Dates:** a job's start and end are exact dates from the app's own calendar. "Currently working here" makes the end show 1 "-" ([R4.25][r425]).
- **Asked once:** a form question the candidate answered is never asked again in v0.1.0 ([R11.36][r1136]). The notice period is 4 facts asked together: serving notice now, the last day or the length, and the buyout ([R11.37][r1137]).
- **Discover:** the sort menu holds Best match, Newest and Salary, with a button that flips the order ([R5.34][r534]). Filters, sort and search are 1 core query ([R5.33][r533]). No screen shows a keyboard shortcut ([R1.19][r119]).
- **Settings:** the theme reads Light, System, Dark with a sun, a gear and a moon. No page has a reset button ([R1.19][r119]).
- **Finding jobs:** employer pages first, by boolean web search, then boards ([R5.30][r530]). The apply target is the employer's page when any source links it ([R5.31][r531]). Company facts, the logo, rating, size and salary estimates, each carry their source and date ([R5.32][r532]).
- **LinkedIn posts:** an opt-in switch on the LinkedIn step finds jobs people post. They show in Discover like any other job ([R12.24][r1224]).
- **Tailoring:** the latest job may take the posting's title when both name the same role at the same or a lower level ([R7.21][r721]).
- **Casey's chat titles:** v0.1.0 keeps them. Company titles with logos come in v0.1.1 ([spec 13][spec13]).

## Review decisions, round 5

The maintainer left 9 more threads and a chat message on 2026-12-20. These are the decisions and the changes.

- **The queue:** it is called Queue on every screen. A job in it reads "Queued for autopilot", and the job being worked reads "Autopilot is on it". "Up next" is gone.
- **Referred by an employee:** answered per application from that job's referral record, never from Applicant details ([R11.38][r1138]).
- **Notice:** while serving, the app stores the last working day and counts the days left on the day each form is filled ([R11.37][r1137]).
- **AI models:** each kind of work has a provider menu, then a model menu. With 1 provider, the provider menu is off ([R3.19][r319]).
- **The computer's name:** this Mac, this PC or this computer, with the password store, file browser and disk words to match ([R1.20][r120]). "What leaves this Mac" no longer lists job pages, LinkedIn or the mailbox, because those are read from the internet, not sent from the computer.
- **Motion:** switches and segments slide like the system's own controls, and stop with Reduce Motion. Settings, System uses a gear.
- **Filters:** 5 filters that narrow the list, the counts and the fold ([R5.35][r535]).
- **LinkedIn post jobs:** a screen with the poster above the Fit card ([R12.25][r1225]).
- **The mockup:** every button does something. 122 buttons got a click, and `wire_check.mjs` fails on any without one.
- **User flows:** 11 flows on the canvas, row 16, each step linked to its screen board, with 15 gaps marked in orange.
- **MCP:** evaluated in [the MCP section][mcp], recommended for v0.1.1, not decided.

## Review decisions, round 6

The maintainer answered 4 questions on 2026-12-20 and asked for personas: a new graduate in India, a senior engineer in Germany, a product manager in the US, and others. The personas, now in [design section 19.8][personas], walked 5 of them through the app.

- **MCP:** v0.1.1, after a 1-hour prototype: an `rmcp` server with 1 tool, `list_jobs`, called from Claude Desktop and ChatGPT Desktop.
- **Search:** boolean queries go to search engines, to find fresh postings on career pages ([R5.30][r530]). LinkedIn post search uses titles, plus a scam check trained on labeled posts ([R12.24][r1224]). v0.1.0 keeps no job database and runs no server of ours.
- **Other Chromium browsers:** v0.1.1, with Chrome preferred.
- **Email-only postings:** a LinkedIn message, never mail from the candidate's address ([R11.21][r1121]).
- **Onboarding order:** the AI model is step 2, before the resume, because reading the resume calls the model ([R4.29][r429]).
- **Screens:** the Discover count comes from the data (12, not a fixed 11). The Fit card has a Language row. A job's Referral step has Add a referrer. Build my profile page 3 asks grade, languages, links and projects. The job's actions fit on 1 line, because Open posting is now an icon button.
- **Flows:** each round 5 gap is now a green Fixed card with its rule, or an amber Needs your yes card. 5 persona boards sit in row 17.

## Review decisions, round 7

The maintainer answered the 5 persona questions on 2026-12-21 and brought the country back. Each rule is in its spec, with a J test in [`test.md`](../docs/test.md):

- **Country is back in step 1**, beside the language, for India, the United States, Germany and Australia ([R4.20](../specs/04-onboarding.md#r4-20)). It sets 9 defaults, each an ordinary setting ([R4.30](../specs/04-onboarding.md#r4-30)). Settings, General has the country and a "Set by your country" group ([shot of step 1](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-21-round7-screens/onboarding-language-and-country.png)).
- **No Needs you group.** A run that waits on the candidate stays in Working with its reason badge, and Casey asks in an unread thread per application or company ([R13.16](../specs/13-chat-agent.md#r13-16), [shot of the sidebar](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-21-round7-screens/sidebar-working-no-needs-you.png)). The Casey bubble counts unread threads. check.mjs proves the count, and no screenshot shows the bubble yet.
- **The AI step names each CLI's account** ([R4.31](../specs/04-onboarding.md#r4-31), [evidence](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-21-competitors-and-regions/cli-accounts.md)).
- **Casey asks applicant details at the first form**, the nearest guess only when told ([R11.1](../specs/11-applier.md#r11-1), [R11.5](../specs/11-applier.md#r11-5), [R11.43](../specs/11-applier.md#r11-43)). Optional boxes are the candidate's choice ([R11.44](../specs/11-applier.md#r11-44)). Board forms apply like Easy Apply ([R11.45](../specs/11-applier.md#r11-45)).
- **Writing follows the posting's language**, with no level logic ([R7.22](../specs/07-tailoring.md#r7-22), [R6.25](../specs/06-scoring.md#r6-25)).
- **Flows:** the 5 amber cards are green. The boards read 38 fixed, 0 asks and 6 notes.

## Verification per batch

- **Unit.** Each screen in the batch appears in the canvas for light and dark and for each state, and has a notes block naming its inputs and the defects it fixes.
- **Live.** The maintainer clicks through the batch with the test script in its Linear issue.
- **Perf.** Not applicable to designs. Each screen's notes name the budget it must meet when built ([design section 19.2][budgets]).

## What stays unproven

The designs do not prove the Tauri webview renders them the same on macOS, Windows and Linux. That check comes with the code, in the screenshot tests of each screen.

[flow-screens]: ../agents/build-flow.md#screens
[inv]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-14-old-app-screens/screens.md
[artifact]: https://claude.ai/artifact/RWm5MRGuAYfeWUMbYAc1iK#artboard-9c0c4fe6d695
[t3]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-14-t3-code-ux/t3-ux.md
[hub]: ../docs/design/README.md
[d181]: ../docs/design/README.md#181-decisions-the-maintainer-made
[specs]: ../specs/README.md
[ui]: ../specs/ui.md
[values]: ../VALUES.md
[agents]: ../AGENTS.md#engineering-defaults
[budgets]: ../docs/design/product-and-build.md#192-budgets-and-the-done-bar
[r426]: ../specs/04-onboarding.md#r4-26
[r423]: ../specs/04-onboarding.md#r4-23
[r1223]: ../specs/12-linkedin-plugin.md#r12-23
[r420]: ../specs/04-onboarding.md#r4-20
[r425]: ../specs/04-onboarding.md#r4-25
[r1136]: ../specs/11-applier.md#r11-36
[r1137]: ../specs/11-applier.md#r11-37
[r534]: ../specs/05-discovery.md#r5-34
[r533]: ../specs/05-discovery.md#r5-33
[r119]: ../specs/01-skeleton.md#r1-19
[r530]: ../specs/05-discovery.md#r5-30
[r531]: ../specs/05-discovery.md#r5-31
[r532]: ../specs/05-discovery.md#r5-32
[r1224]: ../specs/12-linkedin-plugin.md#r12-24
[r721]: ../specs/07-tailoring.md#r7-21
[spec13]: ../specs/13-chat-agent.md
[r1138]: ../specs/11-applier.md#r11-38
[r319]: ../specs/03-llm.md#r3-19
[r120]: ../specs/01-skeleton.md#r1-20
[r535]: ../specs/05-discovery.md#r5-35
[r1225]: ../specs/12-linkedin-plugin.md#r12-25
[mcp]: ../docs/design/product-and-build.md#103-the-candidates-own-key-subscription-agent-and-workflow
[personas]: ../docs/design/product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011
[r1121]: ../specs/11-applier.md#r11-21
[r429]: ../specs/04-onboarding.md#r4-29
