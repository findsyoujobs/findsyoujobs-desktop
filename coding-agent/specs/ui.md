# The UI

This is the spec for the app's screens: the design tokens, the layout, every drawn screen, the states each screen shows, and the rules for screens the design doesn't draw. The source is the maintainer's Claude Design project, [FYJ Design Directions](https://claude.ai/design/p/ef352743-8e95-43a5-9b56-f1f6afbe2070?file=FYJ+Design+Directions.dc.html) (published bundle: https://claude.ai/artifact/DcfXUTPX7gXcvp1rQstpcv), saved in [`../design/2026-10-16-claude-design/`](../design/2026-10-16-claude-design/). The maintainer picked 2a (Daylight, light, the default) and 2b (Daylight, dark) on 2026-10-16. Both are 1 React component, `FYJ App.dc.html`, rendered with `theme="light"` and `theme="dark"`; every value below comes from that file unless a line says otherwise.

The design file is design input. Read it; never import it. Its runtime (`support.js`, the `dc-import` tags, the `{{ }}` templates) is the design tool's, and the app is built fresh. This spec is written for plan "Tauri + React + Rust", where React and TypeScript draw the UI. No plan is chosen ([design section 11.6][plans]). Under another plan, the tokens, screens and states stay, and the component names change.

## 1. What changes from the old app

These 5 come from the design's own notes (`canvas.html`, section t1). Each is a Requirement.

1. **1 header button per screen.** My resume moves to the sidebar. Preferences sit behind the Filters button. Deleted items go into a "…" menu.
2. **Filters collapse.** The old app's 22 always-visible filter chips become 1 Filters button. Only the filters that are on show, as removable chips.
3. **A score reads as words.** "88 · Great fit", then 3 reasons and the gaps. The Fit card at the top of the job detail shows all 7 factors. v0.1.0 has no Full breakdown modal and no Fit tab (maintainer, 2026-12-15, the screen review, round 2).
4. **A card shows its next step.** A 4-part progress bar (resume, cover letter, referrals, apply) and 1 action, such as "Find referrals" or "Retry apply".
5. **Casey does the clicking.** Casey is the chat agent ([design section 13.1][chatagent]): it floats, keeps many chats, and shows a plan before it acts. Voice input comes in v0.2.

## 2. Where the design disagrees with the values

[`VALUES.md`][values] wins each of these (Constraint).

| The design shows | What ships |
|---|---|
| The chat footer "You always press Submit. Casey never does it alone." | The footer states the user's setting. "Apply on its own" on: "Casey applies to every job at or above your minimum score. Change it in Settings, Applying." Off: "Casey applies when you press Apply with referral or Apply now. Turn Apply on its own on in Settings, Applying." The app never fills a form and then waits: Apply now fills and submits in 1 go ([design section 18][decisions], the 2026-12-14 screen review) |
| Settings, Applying: "Casey fills application forms. Opens the posting, fills every field, and stops before Submit." and a locked row "You press Submit. Casey never submits an application on its own." | 1 switch, "Apply on its own". The lock row and the fill switch both go, because v0.1.0 fills no form it won't submit. Onboarding asks whether to turn the switch on, with Yes as the default (maintainer, 2026-11-04, and 2026-12-14, the screen review, which cut the 2 switches to 1) |
| Crew card "Pilot: Filled 2 forms. Waiting on your Submit." | Not built: 2c and 2d (the crew) weren't picked |
| A "Glean interview prep" chat with a mock round | Not built: after the submit is the candidate's ([`../out-of-scope/after-the-submit.md`][afterthesubmit]) |
| A "Fivetran research" chat with a 2-page brief | A half-page company brief on the job's page, with its sources ([R7.25][r7-25-ui]). No research chat |

## 3. Tokens

The app defines every value below once, as a CSS custom property on `:root` (light) and `:root[data-theme="dark"]` (dark). No component writes a raw color. The theme follows the OS by default; Settings, Appearance offers Light, Dark and System (the old app's 3 modes, `frontend/src/shell/theme.ts` there).

### 3.1 Color

| Token | Light (2a) | Dark (2b) | Used for |
|---|---|---|---|
| `bg` | `#F5F5F7` | `#161618` | Window background, detail pane |
| `panel` | `#FFFFFF` | `#1F1F22` | List column, cards, settings rows, the Settings nav |
| `ink` | `#1D1D1F` | `#F5F5F7` | Primary text |
| `ink2` | `#3A3A3C` | `#D1D1D6` | Body text, unselected nav |
| `ink3` | `#6E6E73` | `#A1A1A6` | Secondary text, icons on secondary buttons |
| `mute` | `#8E8E93` | `#8E8E93` | Timestamps, counts, placeholders |
| `line` | `#E5E5EA` | `#2E2E33` | Borders, dividers |
| `fill` | `#EFEFF2` | `#2A2A2E` | Search fields, chips, the segmented control, the composer |
| `acc` | `#167A90` | `#1F8EA5` | Primary buttons, filter count badge, the user's chat bubble, unread dots |
| `accSoft` | `#E3F4F7` | `rgba(63,182,204,.16)` | My resume icon tile, the Casey bubble, the selected Settings item |
| `accText` | `#167A90` | `#6CCFE0` | Selected nav text, links, the wordmark period, "New" |
| `navSel` | `#FFFFFF` | `#2A2A2E` | Selected sidebar item background |
| `navSh` | `0 1px 2px rgba(0,0,0,.08)` | `none` | Selected sidebar item shadow |
| `rowSel` | `#EFEFF2` | `#2A2A2E` | Selected job row |
| `segOn` | `#FFFFFF` | `#3A3A3F` | The selected segment |
| `good` | `#34C759` | `#30D158` | Score ring, "on" toggles, done segments, the online dot |
| `goodSoft` | `#E3F5EA` | `rgba(48,209,88,.15)` | Score badge background (good), the reason check |
| `goodInk` | `#1E7F45` | `#5EDB7F` | Score text (good), "Great fit" |
| `warnSoft` | `#FFF1DC` | `rgba(255,159,10,.16)` | Score badge background (ok), the gap mark |
| `warnInk` | `#9A5B00` | `#FFB340` | Score text (ok), "Needs OK", P1 |
| `bad` | `#B42318` | `#FF6961` | Score text (low), failed step text, P0 |
| `badSoft` | `#FDE8E6` | `rgba(255,69,58,.16)` | Score badge background (low) |
| `win` | `#FFFFFF` | `#222225` | The Casey window and its note |
| `winSh` | `0 24px 70px rgba(0,0,0,.18),0 0 0 1px rgba(0,0,0,.05)` | `0 30px 80px rgba(0,0,0,.6),0 0 0 1px #3A3A3F` | Casey window shadow |
| `cardSh` | `0 1px 2px rgba(0,0,0,.06),0 0 0 1px rgba(0,0,0,.03)` | `0 0 0 1px #2C2C30` | Card and panel shadow |
| `bubble` | `#F2F2F4` | `#2E2E33` | Casey's chat bubble |
| `mine` | `#167A90` | `#1F8EA5` | The user's chat bubble |
| `fade` | `linear-gradient(rgba(245,245,247,0),#F5F5F7)` | `linear-gradient(rgba(22,22,24,0),#161618)` | The fade under a cut-off description |
| `ring` | `#E5E5EA` | `#3A3A3F` | Score ring track, dashed empty column |
| `grip` | `#D1D1D6` | `#48484E` | Drag handles |
| `listBg` | `#F7F7F9` | `#1C1C1F` | Casey's chat list |
| `avBg` | `#F3E6D8` | `#3A2E24` | The chat-thread avatar circle |
| `halo` | `rgba(22,122,144,.08)` | `rgba(108,207,224,.08)` | Focus halo around the big mic button |
| `segTodo` | `#E5E5EA` | `#3A3A3F` | A to-do progress segment, an "off" toggle |
| alert | `#FF453A` | `#FF453A` | Nav badges and dots, a failed segment |
| active | `#FF9F0A` | `#FF9F0A` | An in-progress segment, the "needs OK" ring |

**Company avatars.** A tile with the company's first letter. Background `oklch(L C hue)`, letter `oklch(FL FC hue)`, with light L 0.93, C 0.05, FL 0.42, FC 0.12, and dark L 0.32, C 0.06, FL 0.85, FC 0.09. The design hard-codes a hue per demo company (`HUE` in the source). The app takes the hue from a stable hash of the company name, modulo 360 (Decision taken by the agent: any real company needs a hue, and a hash keeps it the same on every screen).

### 3.2 Type

- UI text: Plus Jakarta Sans, weights 400, 500, 600, 700 and 800, with `system-ui, sans-serif` as the fallback.
- The wordmark: Fredoka 600 at 17 px.
- Both fonts are SIL OFL 1.1. The app bundles the font files and their license (through `@fontsource` packages, as the old app does for its fonts). The app never loads a font from Google Fonts: that request would tell a third party the app is open (Constraint, [`VALUES.md` item 7][values-items]: private by default).

| Role | Size | Weight | Tracking |
|---|---|---|---|
| Screen title (`h1`) | 26 px | 800 | -0.02em |
| Settings pane title | 28 px | 800 | -0.02em |
| Job detail title | 24 px, line height 1.2 | 800 | -0.02em |
| Section heading ("Why it fits you") | 15 px | 800 | 0 |
| Body, list title | 14 to 14.5 px | 500 to 600 | 0 |
| Secondary | 12.5 to 13.5 px | 500 | 0 |
| Small (counts, times) | 11 to 12 px | 500 to 700 | 0 |
| Settings group label | 11 to 11.5 px, uppercase | 700 | 0.08 to 0.1em |

### 3.3 Shape and motion

- Radius: 8 px (score badge, segmented control), 9 to 10 px (nav items, inputs, flat buttons), 12 px (job rows, chat threads), 14 px (tracker cards, the My resume card), 16 px (panels, settings groups), 22 px (the Casey window), 999 px (chips, toggles, pills, the composer).
- Primary button: `acc` background, white text, 0 border. Secondary button: `panel` background with a 1 px `line` ring, `ink` text. Both 38 to 40 px tall.
- Toggle (small): 32 by 19 px, knob 15 px. Toggle (settings): 46 by 27 px, knob 22 px. On is `good`, off is `segTodo`, the knob is white.
- Motion: the sidebar and the chat list resize over 0.28 s `cubic-bezier(.3,.9,.4,1)`, with no transition while dragging. The logo hover runs 0.45 s `cubic-bezier(.3,1.7,.5,1)`; the "jobs" word 0.35 s. Switches and segmented controls slide, as the system's own controls do: the knob moves over 0.22 s and the selected segment's pill over 0.26 s, both `cubic-bezier(.3,.7,.3,1)`, and colors fade over 0.18 s (Decision, maintainer, 2026-12-20, the screen review, round 5). With `prefers-reduced-motion`, every transition is off (Requirement).

### 3.4 Icons and Casey

- **Icons** are 24-unit line icons: no fill, `currentColor` stroke at 1.9, round caps and joins, drawn at 13 to 20 px. The set: search, briefcase, people, chart, gear, plus, mic, check, x, more, external, doc, trash, bookmark, down, right, up, filter, wave, expand, minus, eye, mail, clock, sidebar, left, spark, sun, info, share, lock, db, stop (`Icon.dc.html`). The app keeps them as 1 TSX module of inline SVG paths, copied from that file.
- **Casey** is a leather briefcase with arms, legs, stitching, brass clasps and a ground shadow (`Mascot.dc.html`). 6 moods, each with its own arm pose: happy (idle, the logo), listen (listening), think (working), joy (done), wink (a nudge), calm (an empty state). The `carry` pose holds a magnifying lens: it's the logo. The design draws 5 body colors: tan (light `#D9955B`, dark `#B06B3A`, handle `#8A4F27`, stitch `#F7DEC0`), slate, sky, rose and olive. Each workspace takes 1 of them, and Casey, the logo, the account button and the Dock icon wear the color of the workspace on screen ([design section 13.3][s13.3], Decision, maintainer, 2026-11-04). v0.1 has 1 workspace, so it uses tan. The design calls the drawing a placeholder for an illustrator's final art, so the SVG lives in 1 component that a final drawing replaces whole.

## 4. Layout

The window is a CSS grid. The sidebar is the first column on every screen.

| Screen | Columns |
|---|---|
| Discover | sidebar, list 380 px, detail (the rest) |
| Applications | sidebar, columns (the rest) |
| Settings | sidebar, settings nav 236 px, pane (the rest) |

The design draws 1280 by 800. The app's minimum window is 1024 by 680 (Decision taken by the agent: the Discover list and a readable detail pane need about 1000 px; below 1180 px the Discover list column shrinks to 320 px).

### 4.1 The sidebar

- Width 216 px open, 68 px collapsed. A round 26 px button on its right edge, 26 px from the top, collapses and opens it (chevron rotates 180 degrees). A 10 px drag handle on the right edge resizes it from 68 to 264 px. On release, a width under 140 px snaps to 68 px; anything else snaps to at least 180 px. The width persists per user.
- Top: the logo (Casey, `carry` pose, 56 px open, 46 px collapsed) and, when open, the wordmark "finds you jobs." with the period in `accText`. On hover the logo tips -9 degrees and rises 2 px, and "jobs" scales to 1.22 and turns `accText`.
- Top, under the logo: the search field, then the screens. Search is 1 deep search over all app data: jobs, companies, applications, people, Casey chats, documents and activity. It opens no modal and lists no actions. While the box holds a query, the results replace the screen list in this column, and Esc restores the list (Decision, maintainer, 2026-12-14, the screen review).
- Nav items, 40 px tall, radius 10 px, icon 18 px: Discover (count of jobs on the Discover screen), Applications (count of cards in progress), Referrals (count of people who need the user), My resume, and Activity, which keeps every run ([`02-store-and-runner.md` section 5.9][s2-5.9]). Until 2026-12-22 this list said People, with My resume as a card at the bottom. The canvas the maintainer reviewed in round 2 draws Referrals and My resume as nav items. The selected item gets `navSel`, `navSh`, `accText` and weight 700. Collapsed, a badge becomes an 8 px red dot.
- Bottom: the autopilot card, then the run inbox, then 1 row with Usage, which shows this week's spend, and Settings (Decision, maintainer, 2026-12-15, the screen review, round 2).
- **The run inbox** holds every run in 2 groups, Working and Done. A run that waits for the candidate stays in Working with a badge saying why, such as "CAPTCHA" or "Sign in", and Casey asks in that application's thread ([`13-chat-agent.md`][chatagentspec] [R13.16][R13.16]). A done run clears after 1 day, and Activity keeps it. v0.1.1 may fold the inbox into Activity (Decision, maintainer, 2026-12-14, the screen review). An earlier version had a 3rd group, Needs you. The maintainer replaced it with Casey threads on 2026-12-21.
- A run's row opens its live view. While the live view is open, that row is the selected sidebar item, drawn with `navSel` and `navSh`, and no nav item is selected. The live view has no back button (Decision, maintainer, 2026-12-17, the screen review, round 3).
- The app shows no toast and has no command palette. A run's state lives in the run inbox and on Activity, and Search is the 1 way across the app's own data.
- v0.1.0 has no sign-in and no account button. Until 2026-12-22 this item described an account button whose menu held Usage, Settings and Workspaces. The round 2 decision put Usage and Settings in the bottom row instead. From v0.1.1, a managed user's email shows in Settings, and the bottom row gains the workspace's name above Usage. A click on it opens Workspaces, which lists every workspace, its Casey and its name, with "New workspace" at the end. Each row has a "..." menu with Clone and Delete, and Delete asks the candidate to type "delete" (Decision taken by the agent, 2026-12-22, not drawn yet).
- Every nav item has a tooltip with its label, so the collapsed sidebar stays usable.
- v0.1.1's workspace row is the only layout change v0.1.1 makes to the sidebar ([design section 13.3][s13.3]). The first build posts its screenshot on the task issue.

### 4.2 Discover

**List column** (`panel`, right border `line`):

1. Header: "Discover" and, right-aligned, "Updated 5h ago" (the time since the last finished scan).
2. A search field (`fill`, 38 px), a Filters button with a count badge (the number of filters on), and a 38 px primary "+" button (add a job by link or by pasting the posting).
3. The filters that are on, as removable chips (28 px, `fill`), and a segmented control at the right: Best match, Newest.
4. The job rows: a 40 px company avatar, the title (14 px, 600, 1 line), "Company · Location" and the source the job came from (12.5 px, `ink3`), and "2 mo ago" plus "· New" (`accText`, 700). The score badge on the right: 38 by 28 px, radius 8, tone colors ([section 4.5][s4.5]). The selected row gets `rowSel`. A job the candidate applied to keeps its row here.
5. The fold "Show older jobs", with its count, ends the list. It holds every job posted more than 14 days ago and every closed job ([`05-discovery.md`][discovery] [R5.29][R5.29]). A row inside the fold that isn't selected shows at 0.6 opacity.

The list is virtualized (the old app does this with `@tanstack/react-virtual`). Up and Down move the selection, and the detail follows.

**Detail pane** (`bg`, padding 28 by 36 px):

1. A 56 px company avatar; the title; "Company · Location · Hybrid"; the company's rating from Glassdoor and its size from LinkedIn ([`06-scoring.md`][scoring] [R6.23][R6.23]); "Posted Aug 28 on Greenhouse".
2. The score ring: 72 px, a conic gradient of `good` over `ring` filled to score times 3.6 degrees, the number (22 px, 800) on a 58 px `bg` disc, and the label below ("Great fit", 12 px, 700, `goodInk`). The ring takes its tone color from [section 4.5][s4.5].
3. Actions: Apply with referral (primary), Apply now (secondary), Open posting (external icon), Follow Company (plus icon), then right-aligned Trash and "…". Either button creates the job's application, puts it on Applications and adds it to the Queue ([`07-tailoring.md`][tailoring] [R7.1][R7.1]). Apply with referral waits up to 2 days for a referral reply. Apply now fills and submits the form at once, whatever the "Apply on its own" switch says, and waits for no reply (Decision, maintainer, 2026-12-15, the screen review, round 2, which replaced Save job and its toggle row).
4. The Fit card takes the top of the pane's body, where "What autopilot does next" sat. It follows 1 template, 1 row each for location, salary, skills, years, level and visa, and each row says match or miss and names the fact behind it. The salary row carries the pay the posting names, or an estimate with the site it came from when the posting names none ([`06-scoring.md`][scoring] [R6.24][R6.24]). A red or orange flag shows in the card ([R6.22][R6.22]). Under the rows the card holds "Why it fits you" (`panel`, radius 16, `cardSh`), 3 reasons with a green check, a divider, the gaps with an orange "!", and all 7 factors. Nothing opens a modal.
5. Autopilot's progress is 1 line under the Fit card, and it opens to the 5 steps: tailor the resume, ask 3 people for a referral, wait for replies, fill the form, submit. The line shows only for a job in autopilot's work, which is a job an apply button started or a job at or above the minimum score. Any other job shows no progress at all.
6. 2 tabs, Posting first, then History (Decision, maintainer, 2026-12-15, the screen review, round 2: the Fit card holds what the Fit tab held).
7. Posting: "About the role", the description at 14.5 px, line height 1.6, with the `fade` gradient over its cut-off end.
8. History: what the app did with this job, newest first.

### 4.3 Applications

1. Header: "Applications", "26 in progress" (`mute`), then right-aligned "Add application" (primary) and "…".
2. A filter row: Search (240 px), "Priority: All", "Found by: Anyone" (a dropdown each), and a "Hide rejected" toggle.
3. The columns: 1 column per state, 236 px wide, gap 14 px: Saved, Seeking referral, Applied, Interviewing, Offer, and Rejected when "Hide rejected" is off. The column header shows the name (14 px, 700) and the count.
4. A card (`panel`, radius 14, padding 12): a 30 px avatar, the title clamped to 2 lines, the company, the score (13 px, 800, tone color); the 4-segment progress bar (4 px tall, gap 3 px); and a footer with the next step (12 px, 700) on the left and "P0 · 41d" on the right (priority in its color, then days since saved).
5. An empty column shows a dashed `ring` box with Casey (calm, 64 px) and a line: "Your first offer lands here" for Offer.

**The 4 segments** stand for resume, cover letter, referrals and apply. Each is done (`good`), active (`#FF9F0A`), failed (`#FF453A`) or to do (`segTodo`). The cover letter segment stays to do until the apply run reads the form: it turns done when the letter is written and attached, and reads "Not asked" in `mute` when the form requires none ([`07-tailoring.md`][tailoring] [R7.2][R7.2]). **The next step** is computed in this order (from `nextStep` in the source):

1. The first failed segment gives "Retry resume", "Retry cover letter", "Retry referrals" or "Retry apply", in `bad`.
2. Else the first active segment gives "Tailoring…", "Writing letter…", "Finding referrals…" or "Applying…", in `warnInk`.
3. Else, if apply is done, "Applied", in `goodInk`.
4. Else the first to-do segment gives "Tailor resume", "Find referrals" or "Apply now", in `accText`. A to-do cover letter segment never becomes the next step, because the candidate writes no letter by hand.

Priority colors: P0 `bad`, P1 `warnInk`, P2 `accText`, P3 `mute`.

### 4.4 Settings

Settings is a screen, with the window's own sidebar beside it, and never a modal: a modal can't hold Applicant details, which is 2 tables (Decision, maintainer, 2026-12-14, the screen review).

**Nav** (236 px, `panel`): the title "Settings", then 3 groups, each with an uppercase label:

| Group | Items |
|---|---|
| Job search | Job discovery, Scoring, Documents, Applying, Applicant details, Networking |
| Casey | AI providers, Voice & shortcuts |
| App | Data, Appearance, About |

The selected item gets `accSoft` with `accText` text and icon. These follow the old app's real categories (`frontend/src/surfaces/settings/SettingsNav.tsx` there); "Voice & shortcuts" is new. The old app's separate Autopilot category folds into the feature it switches: "Apply on its own" in Applying, the invite and DM switches in Networking (Decision taken by the agent: the design has no Autopilot item, and each switch reads best beside the feature it runs). Applicant details is its own item, after Applying, because 2 tables of answers don't fit a pane of switches ([`11-applier.md` section 5.5][s11-5.5]).

**Pane** (padding 34, 120, 34, 44 px): the category title (28 px), a 1-line description (14 px, `ink3`), then sections. A section is an uppercase label and a `panel` card of rows, each row a title (14.5 px, 600), a help line (12.5 px, `ink3`) and a control on the right: a toggle, a key chord shown as key caps (`⌥` and `Space`), a select, or a button. Rows are separated by 1 px `line` borders. The pane's content is at most 720 px wide.

### 4.5 Score tones and labels

| Score | Tone | Text | Badge background | Label |
|---|---|---|---|---|
| 85 to 100 | good | `goodInk` | `goodSoft` | Great fit |
| 70 to 84 | ok | `warnInk` | `warnSoft` | Good fit |
| 0 to 69 | low | `bad` | `badSoft` | Weak fit |

The design draws only "Great fit". "Good fit" and "Weak fit" are the agent's wording (Decision taken by the agent, reversible). A job with no score shows a `fill` badge with "–" and the label "Not scored"; a job too short to score shows "No description".

### 4.6 Casey

**The bubble.** A 70 px circle at 24 px from the bottom right: `accSoft`, a shadow `0 8px 24px rgba(22,122,144,.28)` and a 3 px `bg` ring, Casey (wink, 50 px) inside. Beside it, a note card (`win`, radius 18 18 6 18, at most 230 px): a 1-line nudge such as "12 new jobs since yesterday. 3 look like great fits." and 2 buttons, "Show me" (primary pill) and "Later". A red badge on the bubble counts the unread threads ([R13.16][R13.16]). Settings hides the note. A note never repeats the same nudge.

**The window.** 660 by 620 px at 20 px from the bottom right, `win`, radius 22, `winSh`. A click anywhere outside the window collapses it to the bubble. Casey floats over every screen in v0.1.0, the live view included; docking it beside that view is a v0.1.1 question for testers (Decision, maintainer, 2026-12-14, the screen review). Each turn sends Casey what the screen shows: the screen, the selected item, the filters and the visible work ([design section 13.1][chatagent]). 2 columns:

1. The chat list (`listBg`), 216 px, resizable from 72 to 300 px with the same snap rule as the sidebar (under 130 px snaps to 72; else at least 180). Header "Chats", a "…" button and a collapse button. A "New chat" secondary button. Threads: a 40 px Casey face, the thread name, the time, a 1-line preview, an 8 px `acc` dot when unread, and a 44 px thumbnail of what the chat made, such as a tailored resume, when it made something. A Casey face is a circle holding Casey's eyes and smile in 1 of 12 colour pairs, 1 pair per chat. The open chat's face wears a ring, an unread chat's carries the dot, and a working chat's face animates (Decision, maintainer, 2026-12-14, the screen review). Each thread is 1 piece of agent work, and several run at once. A chat older than 2 days folds under "Show older conversations", with its count, and no click is needed to group it. The faces of the folded chats stay hidden until the candidate opens the fold (Decision, maintainer, 2026-12-15, the screen review, round 2).
2. The conversation. Header: Casey in a 40 px `accSoft` circle, the chat name, and a status line with a green dot ("Casey · working on 2 things"), then expand and minimize buttons. Messages: Casey's bubbles on the left (`bubble`, radius 6 18 18 18), the user's on the right (`mine`, white text, radius 18 6 18 18), each at most about 320 px wide; a voice message carries "Voice · 0:04" with the wave icon. The composer: a pill (`fill`) reading "Ask Casey to do something…" and a 38 px primary send button. The design's mic button and voice messages wait for v0.2.

**The plan card.** Before Casey runs anything that costs money or leaves the machine, it shows a plan ([design section 13.1][chatagent] section 4): "Here's my plan" with "N of M done", then 1 row per step with a state mark (a green check when done, an `acc` progress ring with its percent while running) and a right-hand label ("Done", "60%"). The plan runs at once and the card reports each step, so it carries no Start button and no step asks for an OK ([`13-chat-agent.md`][chatagentspec] [R13.5][R13.5], [R13.6][R13.6]).

**An action card.** 1 card per action Casey took, in plain words, naming what changed and carrying Undo where undo exists. A started run carries Stop instead (Decision, maintainer, 2026-12-14, the screen review).

**Voice.** Hold ⌥ Space (the default chord, changeable in Settings, Voice & shortcuts) anywhere in the app to talk to Casey. Voice ships in v0.2 ([design section 18][s18], [Q-VOICE][q-voice]).

## 5. States every screen shows

Each screen spec names these 6 states, and the Playwright suite takes a screenshot of each, light and dark (Requirement).

| State | What the user sees |
|---|---|
| Loading | The layout with skeleton rows in `fill`, no spinner over the whole window |
| Empty | Casey (calm) and 1 line that names the next action, with its button ("No jobs yet. Add your search, then run a scan.") |
| Partial | The data that arrived, and 1 banner naming what didn't, such as "3 of 19 sources failed. Details" |
| Failed | What failed, in 1 line (the code's i18n string), then Retry. Never a raw error string ([design section 19.7, coded errors][browser-6]) |
| Working | The item's own progress (a segment, a ring, "Tailoring…") and the work in the queue panel. The rest of the screen stays usable |
| Offline | A banner: "You're offline. Scans, scoring and sends wait until you're back." Local actions keep working |

**The words on every screen.** A label that names its control carries no helper line under it. An empty state is 1 line and 1 button. An error names what failed in 1 line, then the action. The text that stays is facts: numbers, times, names, sources, and what the app does next. A reason belongs in a tooltip, or in the canvas notes for the reviewer. 3 lines stay as drawn: the resume suggestions, the mailbox line that names the resume's email, and the LinkedIn step's 2 lists (Decision, maintainer, 2026-12-15, the screen review, round 2).

## 6. Screens the design doesn't draw

The design draws Discover, Applications, Settings (the Applying pane) and the Casey window. The 2026-12-14 canvas draws the rest, batch by batch, and the maintainer's review of it rules each screen below ([the screen designs plan][screens]). These screens follow the same tokens and components:

| Screen | What it holds | Old app source |
|---|---|---|
| People | The contacts screen: people found at each company, their connection state, the referral asks and replies | `frontend/src/surfaces/Networking.tsx` |
| Usage | Spend and tokens per operation, per provider and per model, the plans, and the 2 spend limits. The runs are on Activity | `frontend/src/surfaces/Analytics.tsx` |
| My resume | 2 tabs: the profile, which the candidate edits as a career page, and the master resume written from it, read in the surface that renders like the PDF ([spec 4 R4.6][R4.6]) | `frontend/src/shell/MarkdownEditor.tsx`, `mdHtml.ts` |
| Onboarding | 9 steps in order: the language, the resume or Build my profile, the AI model, what you want, Chrome, the mailbox, LinkedIn, autopilot, done ([design section 18][s18], [spec 4][onboarding]) | `frontend/src/surfaces/Onboarding.tsx` |
| The live view | The live browser streamed into its own screen, with Watching, Take control and a back link to the screen it opened from ([spec 9 section 5.3][s9-5.3]) | `frontend/src/surfaces/BrowserSurface.tsx` |
| Activity | 3 tabs: Runs, Sends, and Risk, which lists each site and account with its risk signals, newest first, the pause each caused and when it ends, and the caps with their source ([design sections 7.8][s7.8] and [7.9][s7.9]) | None: new |
| Queue | Autopilot's queue, named Queue on every screen. A job in it reads "Queued for autopilot", and the job being worked reads "Autopilot is on it" (Decision, maintainer, 2026-12-20, the screen review, round 5). The queue: every job autopilot will work, in order, with the job in progress on top. A row opens to its steps: tailor the resume, ask 3 people for a referral, wait for replies, fill the form, submit. It is a screen, not a modal. The autopilot card in the sidebar, above the run inbox, opens it and keeps the pause button (Decision, maintainer, 2026-12-15, the screen review, round 2) | None: new |
| Notifications | The 1 place where notifications collect, each for something only the candidate can do, fewer than 5 a day ([design section 19.5][s19.5]) | Old app backlog S-C75 |
| Applicant details | Its own Settings section, after Applying: the facts a form needs that a resume doesn't hold, showing only the candidate's country's facts and those a form has asked ([spec 11 R11.1][R11.1], [R11.5][R11.5]) | `ApplicantDetails.tsx` |
| Modals | Add a job, Add application, the card detail, find referrals, the document editor, confirm dialogs | `frontend/src/surfaces/jobs/`, `tracker/`, `popups/` |

Modal widths come from 5 named sizes, as in the old app: `sm` 440, `md` 560, `lg` 780, `xl` 1200, `full` 1840 px (old app D45). The first build of each undrawn screen posts its light and dark screenshots on its task issue, and the maintainer's comment there is the design review.

## 7. Accessibility and language

- Every control is a real `button`, `input` or `select` with an accessible name. An icon-only button has an `aria-label` and a tooltip.
- A visible focus ring on every control: 2 px `acc` with a 2 px offset.
- The Playwright suite runs axe-core on every screen state and fails on a WCAG 2.2 AA violation (Requirement).
- 13 UI languages: ar, de, en, es, fr, hi, it, ja, nl, pl, pt, ru, zh. No string is hard-coded in a component. Arabic sets `dir="rtl"`, and every layout uses logical CSS properties (`margin-inline-start`, `inset-inline-end`) so the mirror is free.
- Every screen works with the keyboard alone.

<!-- link targets -->
[afterthesubmit]: ../out-of-scope/after-the-submit.md
[chatagentspec]: 13-chat-agent.md
[decisions]: ../docs/design/README.md#18-decisions-made
[R4.6]: 04-onboarding.md#r4-6
[R7.2]: 07-tailoring.md#r7-2
[R13.5]: 13-chat-agent.md#r13-5
[R13.6]: 13-chat-agent.md#r13-6
[s2-5.9]: 02-store-and-runner.md#59-the-ui
[s9-5.3]: 09-browser.md#53-the-view
[s11-5.5]: 11-applier.md#55-the-ui
[screens]: ../plans/2026-12-14-screen-designs.md
[discovery]: 05-discovery.md
[R5.29]: 05-discovery.md#r5-29
[scoring]: 06-scoring.md
[R6.22]: 06-scoring.md#r6-22
[R6.23]: 06-scoring.md#r6-23
[R6.24]: 06-scoring.md#r6-24
[R7.1]: 07-tailoring.md#r7-1
[tailoring]: 07-tailoring.md
[plans]: ../docs/design/product-and-build.md#116-the-plans
[browser-6]: ../docs/design/product-and-build.md#1975-coded-errors
[chatagent]: ../docs/design/product-and-build.md#131-casey-the-chat-agent
[q-voice]: ../docs/design/README.md#18-decisions-made
[onboarding]: 04-onboarding.md#55-the-ui
[s18]: ../docs/design/README.md#18-decisions-made
[s13.3]: ../docs/design/product-and-build.md#133-workspaces-in-v011
[s7.8]: ../docs/design/browser-and-safety.md#78-risk-signals-and-pauses
[s7.9]: ../docs/design/browser-and-safety.md#79-limits-learned-respected-and-shared
[s19.5]: ../docs/design/product-and-build.md#195-the-ui
[R11.1]: 11-applier.md#r11-1
[R11.5]: 11-applier.md#r11-5
[s4.5]: #45-score-tones-and-labels
[values]: ../VALUES.md
[values-items]: ../VALUES.md#what-we-stand-for
[R13.16]: 13-chat-agent.md#r13-16
[r7-25-ui]: 07-tailoring.md#r7-25
