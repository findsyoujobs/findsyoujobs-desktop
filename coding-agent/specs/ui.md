# The UI

This is the spec for the app's screens. It holds the design tokens, every screen and modal the canvas draws, the states each screen shows, the rules for what the canvas doesn't draw, and the user flows that join the screens.

The source is the reviewed Claude Design canvas [Finds you jobs v0.1.0 screens][canvas], version `1797962552-a0ae`. Where this file and the canvas disagree, the canvas wins, and where the canvas's notes disagree with its boards, the boards win (Decision, maintainer, 2026-12-23, [step 1 plan ruling 9][plan-rulings]). A board is 1 drawn frame of the canvas, such as `DiscoverEmpty`, and each subsection of [section 4][s-screens] names the boards that draw it.

The canvas is design input. Read it, and never import its code. The app is built fresh in React 19, TypeScript, Vite and Tailwind 4 ([step 1 plan ruling 8][plan-rulings]), in the Tauri 2 app of [ADR 0001][adr-0001].

The boards show sample data: Asha Raman, Northwind Robotics, "$4.12 this week". A quoted label that holds a number, a time or a name stands for the same words with the live value. Boards for v0.1.1, such as `OnbCredits`, `V11Pair`, `V11Workspaces` and the phone boards, are outside this file.

## 1. What changes from the old app

The canvas's notes name the old app's defects that each screen fixes. These 5 shape every screen (Requirement).

1. **1 Filters button.** The old app's 22 filter chips become 1 Filters button. Only the filters that are on show, as removable chips.
2. **A score reads as words.** The score ring carries "Great fit", "Good fit" or "Weak fit". The Fit card gives each requirement Match, Partly or Miss, with 1 fact.
3. **A card shows its next step.** An application card has 4 progress segments and 1 line that names what happens next.
4. **An error names its cause and its fix.** The fix is a button in the error, such as "Sign in to LinkedIn". The raw error sits behind "Show details" or in a code line under it.
5. **Casey does the clicking.** Casey is the chat agent ([design section 13.1][chatagent]). It floats over every screen, keeps many chats, and does anything a screen's buttons do.

## 2. Where the design disagrees with the values

[`VALUES.md`][values] wins each of these (Constraint).

| The canvas draws | What ships |
|---|---|
| Settings, About, an "Updates" select with "Install them for me", "Tell me, and I decide" and "Never check" | 1 "Check for updates" button. The app checks only when the candidate presses it, because [`VALUES.md` item 7][values-items] lets nothing leave the machine without an opt-in ([step 1 plan ruling 10][plan-rulings], [R1.12][R1.12]) |

Every other board holds to `VALUES.md`. The LinkedIn risk line, the "What leaves this Mac" row and Casey's footer each say in plain words what the app does with the candidate's accounts and data.

## 3. Tokens

The app defines every value below once, as a CSS custom property on `:root` for light and on `:root[data-theme="dark"]` for dark. No component writes a raw colour. The theme follows Settings, General, "How it looks", which offers Light, System and Dark, with System the default ([R1.19][R1.19]).

### 3.1 Color

| Token | Light | Dark | Used for |
|---|---|---|---|
| `bg` | `#F5F5F7` | `#161618` | The window background and the detail pane |
| `panel` | `#FFFFFF` | `#1F1F22` | The list column, cards, Settings rows and the Settings nav |
| `ink` | `#1D1D1F` | `#F5F5F7` | Primary text |
| `ink2` | `#3A3A3C` | `#D1D1D6` | Body text and unselected nav items |
| `ink3` | `#6E6E73` | `#A1A1A6` | Secondary text, the line under a row, icons on secondary buttons |
| `mute` | `#76767B` | `#8E8E93` | Times, counts, placeholders, card meta and a paused dot |
| `line` | `#E5E5EA` | `#2E2E33` | Borders, dividers and a segment that isn't needed |
| `fill` | `#EFEFF2` | `#2A2A2E` | Search fields, chips, secondary buttons and the composer |
| `acc` | `#167A90` | `#1B8096` | Primary buttons, the filter count badge, onboarding's switches and radios |
| `accSoft` | `#E3F4F7` | `rgba(63,182,204,.16)` | The selected Settings item, the Casey bubble, the "Watching" pill and an active filter |
| `accText` | `#15778C` | `#6CCFE0` | Selected nav text, links, the wordmark's period, the "New" chip and the Working group label |
| `navSel` | `#FFFFFF` | `#2A2A2E` | The selected sidebar item |
| `navSh` | `0 1px 2px rgba(0,0,0,.08)` | `none` | The selected sidebar item's shadow |
| `rowSel` | `#EFEFF2` | `#2A2A2E` | The selected job row |
| `segOn` | `#FFFFFF` | `#3A3A3F` | The selected segment of a segmented control |
| `good` | `#34C759` | `#30D158` | A switch that is on, a done segment and the score ring at 85 or more |
| `goodSoft` | `#E3F5EA` | `rgba(48,209,88,.15)` | "Great fit" badges, Match, "Applied" and "Sent and confirmed" |
| `goodInk` | `#1D7D44` | `#5EDB7F` | Text on `goodSoft` and the Done group label |
| `warnSoft` | `#FFF1DC` | `rgba(255,159,10,.16)` | "Good fit" badges, "Casey asked" and warnings |
| `warnInk` | `#9A5B00` | `#FFB340` | Text on `warnSoft` and the Applicant details dot |
| `bad` | `#B42318` | `#FF6961` | "Weak fit", failures, the score ring under 70 and "Delete everything" |
| `badSoft` | `#FDE8E6` | `rgba(255,69,58,.16)` | Error banners, the Rejected pill and danger buttons |
| `win` | `#FFFFFF` | `#222225` | The Casey panel, dialogs and menus |
| `winSh` | `0 24px 70px rgba(0,0,0,.18),0 0 0 1px rgba(0,0,0,.05)` | `0 30px 80px rgba(0,0,0,.6),0 0 0 1px #3A3A3F` | The shadow of the Casey panel, dialogs and menus |
| `cardSh` | `0 1px 2px rgba(0,0,0,.06),0 0 0 1px rgba(0,0,0,.03)` | `0 0 0 1px #2C2C30` | Cards and panels |
| `bubble` | `#F2F2F4` | `#2E2E33` | Casey's messages |
| `mine` | `#167A90` | `#1B8096` | The candidate's messages |
| `ring` | `#E5E5EA` | `#3A3A3F` | The score ring's track and a dashed empty box |
| `ringStrong` | `#D1D1D6` | `#48484E` | Onboarding's step circles, radio circles, check boxes and the drop zone's dashed border |
| `listBg` | `#F7F7F9` | `#1C1C1F` | Casey's face rail and chat list |
| `avBg` | `#F3E6D8` | `#3A2E24` | Defined in the shell's theme. No board uses it |
| `segTodo` | `#E5E5EA` | `#3A3A3F` | A segment to do and a switch that is off |
| `scrim` | `rgba(29,29,31,.28)` | `rgba(0,0,0,.55)` | Behind the Application detail and the referral ask dialog |
| `glow` | `0 0 0 3px rgba(22,122,144,.45), 0 0 0 1px rgba(0,0,0,.06)` | `0 0 0 3px rgba(108,207,224,.5), 0 0 0 1px #3A3A3F` | The live page's frame while autopilot drives it |
| `flat` | `0 0 0 1px rgba(0,0,0,.08)` | `0 0 0 1px #3A3A3F` | The live page's frame at any other time |
| `active` | `#FF9F0A` | `#FF9F0A` | A running segment or step, the score ring from 70 to 84, the "Casey asked" dot |
| `alert` | `#FF453A` | `#FF453A` | A stopped segment or step and a failed step's dot |
| `tour` | `#FFD60A` | `#FFD60A` | The tour's ring, its pulse and its progress bars |
| `blue` | `#2F8CFF` | `#4DA3FF` | The ring and the dot of a browser at work |
| `blueInk` | `#1763C6` | `#7DBBFF` | The label of the group Working |
| `blueGlow` | `rgba(47,140,255,.45)` | `rgba(77,163,255,.5)` | The glow around that ring |

The canvas writes `active`, `alert` and `tour` as raw values in both themes, and the app names them as tokens like the rest. The names `ringStrong` and `tour` are the agent's (Decision taken by the agent, implied by the canvas). Onboarding and Settings define `ring` as `#D1D1D6` and `#48484E`, while the shell defines it as `#E5E5EA` and `#3A3A3F`, so the app keeps both values under 2 names.

Onboarding defines its dark `rowSel` as `#2E2E33`, and every other component uses `#2A2A2E`. The app uses `#2A2A2E` everywhere, because the shell is the component every screen repeats (Decision taken by the agent, implied by the canvas).

**Flags.** A job's candidate-protection flag ([R6.22][R6.22]) takes 1 of 3 colours, each a background, a text colour and a dot.

| Flag | Light | Dark |
|---|---|---|
| Yellow | `#FFF4CC`, `#6B4E00`, `#C99700` | `rgba(255,214,10,.14)`, `#FFD60A`, `#FFD60A` |
| Orange | `#FFE8D6`, `#9A3F00`, `#E06C00` | `rgba(255,149,0,.16)`, `#FFB060`, `#FF9F0A` |
| Red | `#FDE8E6`, `#B42318`, `#D92D20` | `rgba(255,69,58,.16)`, `#FF8A80`, `#FF6961` |

**Company avatars.** A tile with the company's first letter. Its background is `oklch(L C hue)` and its letter `oklch(FL FC hue)`, with L 0.93, C 0.05, FL 0.42 and FC 0.12 in light, and L 0.32, C 0.06, FL 0.85 and FC 0.09 in dark. The canvas hard-codes a hue per sample company, so the app takes the hue from a stable hash of the company name, modulo 360 (Decision taken by the agent: a hash gives every real company the same hue on every screen).

### 3.2 Type

- UI text: Plus Jakarta Sans, weights 400 to 800, with `system-ui, sans-serif` as the fallback.
- The wordmark "finds you jobs." is Fredoka 600 at 17 px, with the period in `accText`.
- Both fonts are SIL OFL 1.1. The app bundles the font files and their license through `@fontsource` packages. It never loads a font from Google Fonts, because that request would tell a third party the app is open (Constraint, [`VALUES.md` item 7][values-items]).

**The steps.** A text takes its size, line height, letter spacing and weight from this table, and the canvas uses the same steps. No component writes a value of its own. A text that names no weight is 400, and a text that names no line height has the font's own, which is `normal` (Requirement).

| Step | Values |
|---|---|
| Size, in px | 28, 26, 24, 23, 22, 20, 19, 18, 17, 16, 15, 14.5, 14, 13.5, 13, 12.5, 12, 11.5, 11, 10.5 |
| Line height | normal, 1, 1.2, 1.25, 1.3, 1.35, 1.4, 1.45, 1.5, 1.55, 1.6 |
| Letter spacing | title -0.02em, panel -0.01em, name 0.02em, menu 0.06em, figure 0.07em, label 0.08em, group 0.09em, paper 0.12em |
| Weight | normal 400, medium 500, semibold 600, bold 700, extrabold 800 |

**The roles.** A text of the same role has the same type on every screen.

| Role | Size and line height | Weight | Letter spacing | Color |
|---|---|---|---|---|
| Onboarding title | 28 px, 1.2 | 800 | title | `ink`, its count `ink3` |
| Screen title: Discover, Applications, Referrals, Usage, Activity, a Settings pane, Questions to answer | 26 px | 800 | title | `ink` |
| Job detail title | 24 px, 1.2 | 800 | title | `ink` |
| A figure on Usage | 24 px | 800 | title | `ink` |
| The Settings nav title | 20 px | 800 | title | `ink` |
| Application detail title | 19 px | 800 | panel | `ink` |
| The title of an open row | 18 px | 800 | panel | `ink` |
| A dialog's title | 18 px | 800 | none | `ink` |
| Onboarding step title, an empty state's line, and the title of the dialog that shows a document | 17 px | 800 | none | `ink` |
| Card heading, such as "Fit", a group of Applicant details, and the Casey panel's title | 15 px | 800 | none | `ink` |
| Settings row title | 14.5 px | 600 | none | `ink` |
| The line under a Settings row title | 12.5 px, 1.45 | 400 | none | `ink3` |
| The line under a Settings card | 12 px, 1.5 | 400 | none | `ink3` |
| The title of a job in the list | 14 px | 600 | none | `ink` |
| The title of an application's card | 13.5 px, 1.3 | 600 | none | `ink` |
| In an application's detail, the name of a document or of the employer's form | 13.5 px | 600 | none | `ink` |
| The line under that name | 12 px | 400 | none | `ink3` |
| The posting's text, at most 680 px wide | 14.5 px, 1.6 | 400 | none | `ink2` |
| Sidebar: a screen, Usage and Settings, the selected one | 14 px, 13.5 px | 500, 600, 700 | none | `ink2`, `ink2`, `accText` |
| Primary button: onboarding, a screen, a Settings row | 14 px, 13.5 px, 12.5 px | 700 | none | White |
| Secondary button: a screen, onboarding, a Settings row | 13 px, 13 px, 12.5 px | 600 | none | `ink` |
| A button on the card of a resume file | 13 px | 600 | none | `ink2` |
| A chosen chip of Job search: onboarding, Settings | 13 px, 12.5 px | 600 | none | `accText`, `ink` |
| Text in a field: a screen, a Settings pane | 13.5 px, 13 px | 400, 600 | none | `ink` |
| Counts, times, chips and badges | 11 to 12.5 px | 500 to 800 | none | The tone of what they count |
| On the page of a resume: the name, uppercase | 23 px, normal | 800 | name | `ink` |
| On that page: a section, uppercase | 12 px, normal | 800 | paper | `ink3` |
| On that page: a job, as a heading or as a line that is bold from end to end | 14.5 px, normal | 700 | none | `ink` |
| On that page: the rest | 13 px, 1.55 | 400 | none | `ink2` |
| Group label in Settings, uppercase | 11 px | 700 | group | `mute` |
| Label on a page or over a table's column, uppercase | 11 to 11.5 px | 700 | label | `ink3` |
| Label of a figure on Usage, uppercase | 11 px | 700 | figure | `mute` |

The canvas draws many second lines in `mute`. In light, `mute` on `bg`, `fill`, `rowSel` and `listBg` has a contrast of 3.94 to 4.22, and [R1.18][R1.18] asks for 4.5. So the app draws such a line in `ink3`, and in `ink2` on `fill` and `rowSel`, where `ink3` has 4.42 (Decision taken by the agent).

### 3.3 Shape and motion

- **Radius.** 7 to 8 px for badges and small buttons, 9 to 10 px for nav items, inputs and buttons, 11 to 12 px for rows and status strips, 13 to 14 px for cards, 16 px for the onboarding card and the Fit card, 18 px for modals, 22 px for the Casey panel, and 999 px for chips, pills and switches.
- **Buttons.** A primary button is `acc` with white text, and a danger button `badSoft` with `bad` text. A secondary button has `ink` text, on `fill` or on `panel` with the `flat` ring. In onboarding, a button on a row and on the card of a resume file is `fill` with `ink2` text. Heights run from 30 to 42 px: 38 px in a screen header, 34 px in the live view's header, 31 px inside a step log box.
- **Switches.** On is `good`, and `acc` in onboarding. Off is `segTodo`, and the knob is white.

| Switch | Track | Knob |
|---|---|---|
| A Settings row | 46 by 27 px | 21 px |
| Applications, "Hide rejected" | 32 by 19 px | 15 px |
| The Filters popover and onboarding | 30 by 18 px | 14 px |

- **Segmented control.** The selected segment is `segOn` with the shadow `0 1px 2px rgba(0,0,0,.1)` and `ink` text, on a pill that slides. Other segments are `ink2` text on `fill`.
- **Select.** 34 px tall, radius 9, with a down chevron.
- **Scroll bars.** An area at rest shows no scroll bar. The bar shows while its area scrolls and while the pointer is on the bar, and 1 second later it fades out over 0.24 s. It is a `ringStrong` thumb, 4 px thick, at least 30 px long and round, in a 10 px strip with no track, in light and dark. Every area that scrolls up and down keeps the strip free, also when nothing scrolls, so its content keeps its width. The canvas draws no scroll bar (Decision, maintainer, 2026-12-31).
- **Motion.** Every `button`, `select`, `input` and `a` fades its background, shadow, text colour and opacity over 0.18 s `ease`. A pressed button drops to brightness 0.94.
- A switch's knob slides over 0.22 s `cubic-bezier(.3,.7,.3,1)`, and its track colour fades over 0.22 s `ease`. A segmented control's pill slides over 0.26 s on the same curve (Decision, maintainer, 2026-12-20, the screen review, round 5).
- A working chat's Casey face pulses its halo from opacity 0.22 at scale 1 to opacity 0.9 at scale 1.08 and back, over 1.6 s `ease-in-out`, without end. A tour's ring pulses a `box-shadow` from `0 0 0 0 rgba(255,214,10,.85)` to `0 0 0 14px rgba(255,214,10,0)` over 1.4 s `ease-out`, without end.
- With `prefers-reduced-motion`, every transition, the pressed brightness, a scroll bar's fade and the tour's pulse are off (Requirement).

### 3.4 Icons and Casey

- **Icons** are line icons on a 24-unit grid: no fill, `currentColor` stroke at 1.9, round caps and joins, `aria-hidden`, drawn at 13 to 20 px. The app keeps them as 1 TSX module of inline SVG paths, copied from the canvas's `Icon` board. The set holds these names:

  search, briefcase, people, chart, gear, plus, mic, check, x, more, external, doc, trash, bookmark, down, right, up, filter, wave, car, help, phone, qr, cursor, bus, money, tool, star, chat, coin, map, expand, minus, eye, mail, clock, sidebar, left, spark, sun, info, share, lock, db, stop, flag, alert, refresh, pause, play, activity, link, pin, shield, undo, inbox, globe, upload, key, terminal, window, moon, cal, sortDown, sortUp.

- **Provider marks** come from the `Brand` board: claude, openai, gemini, openrouter, zai, opencode, ollama, key and local.
- **Casey** is a suitcase with arms, legs, stitching, brass latches and a ground shadow (the `Mascot` board). Its outline is `#1F2328`, its latches `#F2C14E` and its blush `#FF5A4A`. It has 6 moods: happy (the logo), joy (done), listen, think (working), wink (the bubble) and calm (an empty state).
- The `carry` pose holds a magnifying lens, and it is the logo. The canvas draws 5 bodies: tan (`#D9955B`, dark side `#B06B3A`, handle `#8A4F27`, stitch `#F7DEC0`), slate, sky, rose and olive. v0.1.0 has 1 workspace, so it uses tan ([design section 13.3][s13.3]).
- The drawing is a placeholder for an illustrator's final art, so the SVG lives in 1 component that a final drawing replaces whole.
- **A Casey face** marks 1 chat: a 64-unit circle with Casey's eyes and smile, filled `oklch(0.88 0.09 hue)`, with a rim `oklch(0.56 0.15 hue)` and a `#1F2328` outline at 3.2. The 12 hues run from 15 to 345 in steps of 30: coral, amber, wheat, lime, fern, teal, sky, denim, iris, violet, orchid and rose. Each chat keeps 1 face for life.

| Face state | What it shows |
|---|---|
| Idle | The face alone, for a chat the candidate isn't in ("Resting" on the `CaseyFaces` board). Its tooltip is the chat's name, as [section 4.8][s-casey] says |
| Open | A 2 px edge ring and a 4 px rim ring, for the chat on screen |
| Unread | A 10 px rim-coloured dot at the top right, for a reply the candidate hasn't read |
| Working | The halo pulse of [section 3.3][s-motion] |

### 3.5 Score tones and labels

| Score | Ring | Badge text | Badge background | Label |
|---|---|---|---|---|
| 85 to 100 | `good` | `goodInk` | `goodSoft` | "Great fit" |
| 70 to 84 | `active` | `warnInk` | `warnSoft` | "Good fit" |
| 0 to 69 | `bad` | `bad` | `badSoft` | "Weak fit" |

- A score under the candidate's minimum adds "Below your 75" under the ring.
- A job with no score shows `–` on a `fill` badge. On an application the candidate logged, its tooltip reads "Not scored. You logged this one yourself".
- A badge's tooltip reads "Score 86 of 100, Great fit".
- A Fit card row reads "Match" at 0.75 or more, "Partly" at 0.5 or more, and "Miss" below. Its mark is a check on `goodSoft`, a `~` on `fill`, or a `!` on `warnSoft`.

## 4. Screens

The boards draw a 1280 by 800 window and its narrowest size, 1024 by 680. The sidebar is the first column on every screen but onboarding.

| Screen | Columns at 1280 | Columns at 1024 |
|---|---|---|
| Discover | sidebar 216, list 380, detail | sidebar 68, list 320, detail |
| Applications, Referrals, Usage, Activity, My resume | sidebar 216, the screen | sidebar 68, the screen |
| A row, with the live view | sidebar 224, the steps 372, the page | sidebar 64, the steps 320, the page |
| Settings | sidebar 216, Settings nav 236, pane | sidebar 68, Settings nav 212, pane |
| Onboarding | the whole window | not drawn |

### 4.1 The sidebar

The sidebar holds search, the screens, the autopilot card, the rows and a bottom row. It is 224 px wide at 1280 and 64 px at 1024, with a padding of 14, 10 and 12 px. Boards: `Shell`, `ShellDark`, `ShellSearch`, `ShellSearchDark`, `SignInSheet`, the 8 `Thread` boards for the widths, the nav and the rows ([canvas of 2027-01-01][canvas-rows]), and every narrow board for the 64 px form.

1. **Logo.** Casey in the `carry` pose, happy, 52 px (44 px narrow), and the wordmark "finds you jobs." beside it at 1280 only.
2. **Search.** A 34 px field, radius 9, `fill`, with the placeholder "Search" and the accessible name "Search jobs, companies, applications, people, chats, documents and activity". With a query in it, the field gets a 1.5 px `acc` ring and a button that clears the search, named "Clear the search" with the same tooltip. The board labels it "Esc", and the app draws the x icon in its place ([section 6][s-notdrawn]).
3. **Nav items.** 38 px tall, radius 10, icon 18 px, text 14 px. The items are "Discover" (search icon, the count of all jobs in the list, whatever the filters and the search box say), "Applications" (briefcase, the count in progress), "Referrals" (people, the count that needs the candidate), "My resume" (doc) and "Activity" (activity). The selected item is `navSel`, `navSh`, `accText` and weight 700. The rest are `ink2` at 600.
4. **The autopilot card.** A `panel` card, radius 12, `cardSh`, that opens the Queue. It holds a dot (`good` on, `mute` paused), "Autopilot on" or "Autopilot paused", a second line, and a right chevron. Its name is "Open the queue, 5 jobs", its tooltip "Queue". A 30 px pause button on the card reads "Pause autopilot" or "Resume autopilot", with the pause or play icon.
5. **The rows.** Each application that the candidate did not archive is a row in 1 of 3 groups ([R8.23][R8.23]). A group is 32 px tall and has its name (12 px, 700), its count and a chevron, and a press folds it. An empty group does not show.

| Group | Colour | Open at first | What is in it | Its hint |
|---|---|---|---|---|
| "Needs you" | `warnInk` | Yes | The rows that wait for the candidate ([the rule](08-tracker.md#r8-23)), except settled ones | "These rows wait for you" |
| "Working" | `blueInk` | Yes | The rest, except settled ones. Those that the app works on now come first | "A blue ring is a browser at work" |
| "Settled" | `ink3` | No | The settled rows | "A row settles 7 days after its last change, or when you mark it" |

   A row is 46 px tall, radius 10. It has a 26 px avatar (radius 8), the company (13 px, 600) and 1 line (11.5 px) that says where it stands, both cut at the end of the row, also where a name runs against the direction of the app's language. Its hint has the whole text. A row that needs the candidate has its line in `warnInk` and a 9 px dot in `active` on its avatar. A blue ring of 2 px in `blue` with a glow in `blueGlow` marks an avatar whose browser works now. It pulses, and it stands still with reduced motion. While the candidate has control there is no ring, and the line reads "You have control". There is no ring either while the run waits for the candidate. That row stands in Needs you, and its line says what it wants, such as "It wants an email code" or "Stopped at a CAPTCHA".

   "More" shows on a row while the pointer is on it or the keyboard focus is in it, and holds "Mark as settled". Its hint reads "Moves it to Settled. A later change brings it back." A settled row has no "More".
6. **The bottom row.** "Usage" (chart icon) with "$4.12 this week" at the right end of its line, named "Usage: $4.12 this week", then "Settings" (gear). The amount is in whole cents, and a spend under 1 cent reads "<$0.01". Words that do not fit beside "Usage", as in French, go on in a second line and are never cut (the manager, 2027-01-01). On Usage or Settings, that item is the selected one.

The card's second line takes 4 forms on the `Shell` board: "5 queued", "5 queued · nothing new starts", "Queue empty" and "Nothing new starts".

**Search results.** While the field holds a query, results replace the nav, the autopilot card and the rows. A line reads `9 matches for "north", newest first`, then the groups follow, each an uppercase label with its count: "Jobs", "Companies", "Applications", "People", "Casey chats", "Documents" and "Activity". A result row is an icon, a title and a line, and "Clear the search" or the Esc key brings the nav back (Decision, maintainer, 2026-12-14, the screen review).

**At 1024 px.** The nav shows icons only, each with its label as a tooltip. The autopilot card becomes a 40 px button with a 9 px dot. The rows of Needs you and Working show as avatars with their ring or dot, and their hint has the company and the line. Settled rows and "More" do not show. While a row needs the candidate, the icon of Applications has an 8 px dot in `active`, and its name holds the count, as in "Applications: Needs you: 1" (the manager, 2027-01-01).

**The banner.** A failure that stops one kind of work raises a banner across the top of the main pane, with `role="alert"`. The `Shell` board draws "**LinkedIn signed you out at 8:12.** Referral asks wait, applications keep going." with "Sign in to LinkedIn" (primary), "Show details" (opens Activity, Risk) and a Dismiss x.

A plan that is used up raises 1 of 2 banners, by the setting "Paid extra usage" of [section 4.11][s-settings]:

- Off: "**Your plan at the AI provider is used up for now, and paid extra usage is off.** Claude Code. Your plan resets: Dec 26, 12:00 AM. Work that waits: 9." with "Open AI models".
- On: "**Your plan is used up, so each AI call now costs extra.** Claude Code. Spent today: $0.56 of $3.00." in warn colours, with "Open AI models". It comes up during the first such call and goes away once the plan covers a call again.

**The sign-in sheet.** A 440 px dialog with a title, a body, a status line and its buttons. While it waits, the status line has a clock in `mute` and the button is "Cancel". Once signed in, it has a check in `goodInk` and the button is "Done".

| Sheet | Body | Waiting | Signed in |
|---|---|---|---|
| "Sign in to LinkedIn" | "LinkedIn's sign-in page opened in the app's own Chrome window. Your everyday Chrome stays as it is." | "Waiting for LinkedIn" | "Signed in. 3 referral asks go out again, at the same slow pace." |
| "Sign in to Gmail" | "Google's sign-in page opened in your browser. Pick asha.raman.jobs@gmail.com and allow reading mail. The app never sends mail." | "Waiting for Google" | "Signed in. The app reads the mail it missed since 6:40." |

Built today, "Sign in to LinkedIn": the sheet holds LinkedIn's own page, so no second window opens and the candidate signs in inside the app. While the page is open the sheet is at most 1040 px wide. Its body reads "This is LinkedIn's own page, in the app's own Chrome. Your everyday Chrome stays as it is, and the app does not keep your password." If nobody signs in for 15 minutes, the app closes the page, and the sheet reads "You are not signed in" with "Try again" ([step 12 section 5.6][s12-built]).

The app shows no toast and has no command palette. A finished run changes the line of its row, and that is its whole report (Decision, maintainer, 2026-12-14, the screen review). v0.1.0 has no sign-in and no account button.

**Built today, the rows.** A press on a row opens its steps beside its browser ([section 4.6][s-live]). The open row has `rowSel` behind it. The line of a row uses the words of its card in Applications ([section 4.5][s-apps]), and a sent application whose receipt the app found reads "Sent, receipt found". A row that waits for a look at a mail which its other words do not name reads "New mail · Interview", with the kind of the mail. That is so for a mail that fits 2 applications. Once the candidate opens the application, the app reads the list again, and the row leaves Needs you. When a row settles by itself while the app is open, the core tells the window at that moment. Search, the autopilot card and the row of LinkedIn are not built yet.

**The job scan** is a row too ([R5.41][R5.41]). It has the search icon on its avatar, the name "Job scan" and the line "38 of 366 sources". It stands in Working under the rows that the app works on, with the blue ring while a job board is open in Chrome. Once the scan ends, the row stands in Settled with "New jobs: 12", or with "Scan failed.", until the next scan starts or the app ends. It has no "More", because the candidate has nothing to settle there.

The first board says that the mark also "stops watching for updates". The app keeps reading the mail of a settled row, because a later change brings it back (the manager, 2027-01-01).

From v0.1.1 the workspace's name joins the bottom row above Usage and opens Workspaces, which the `V11Workspaces` board draws ([design section 13.3][s13.3]). It is the only change v0.1.1 makes to the sidebar.

### 4.2 Onboarding

Onboarding fills the window, with no sidebar, before the candidate first sees Discover. A 56 px header holds Casey (happy, `carry`, 44 px), the wordmark, and "Each finished step is saved" with a check at the right. The canvas draws "Saved as you go", which is false while a picked file waits for "Continue" (Decision taken by the agent). The main column is at most 760 px wide.

Boards: `Onboarding`, `OnbLanguageDark`, `OnbAI`, `OnbAIDark`, `OnbAIKeyBad`, `OnbAIKeyChecked`, `OnbResumeDrop`, `OnbResumeReading`, `OnbResume`, `OnbResumeDark`, `OnbResumeError`, `OnbPrefs`, `OnbPrefsDark`, `OnbChrome`, `OnbChromeDark`, `OnbChromeMissing`, `OnbMailbox`, `OnbMailboxDark`, `OnbMailboxImap`, `OnbLinkedIn`, `OnbLinkedInDark`, `OnbAutopilot`, `OnbAutopilotDark`, `OnbBuildStart`, `OnbBuildJob`, `OnbBuildEdu`, `OnbBuildReview`, `OnbBuildReviewDark`, `OnbBuildResume`.

The title reads "Set up your job search." with "3 of 8 ready." after it in `ink3`, or "3 of 8 ready, 1 skipped.". All the steps sit in 1 card (radius 16) as 46 px rows. A row has a 24 px circle, the step's name (14 px), an "Optional" pill where it applies, a line, and "Change" on a done step or "Set up" on a skipped one.

The circle is a check on `goodSoft` when done, a minus on `fill` when skipped, and the step's number in a `ringStrong` ring when to do. The open step's circle is `acc`, or a warning when Chrome is missing. The open step shows its title (17 px, 800), "Step 4 of 8", and its body. The body ends with the step's button, and a line beside the button says what the press does or what the step still needs. At steps 1, 2, 3 and 5 the card is never taller than the window. Only the open step's body scrolls, so every row, the step's title and its button stay in sight. At steps 4, 6 and 7 the card is as tall as its content, and the page below the header scrolls. The body of the step has no scroll area of its own there, so the list of titles opens over "Continue" and shows all its rows. Step 4 joined them on 2027-01-01, because its body hid "Job types" and cut the list of titles after 4 in a window of 1280 by 800 (the manager). The page stays at its end, so a message above a button moves the rows up and leaves the button in sight. The buttons that connect a mailbox stand inside the step's body, and on 2026-12-30 a body that scrolled cut them in a window of 1280 by 800 (Decision taken by the agent). The reason for a failed save shows above the button, outside the part of the card that scrolls. The bar with the button is not `position: sticky`, because on 2026-12-25 WebKit kept the bar's old words on the screen after they changed (Decision taken by the agent).

- "Change" and "Set up" open a finished step in the card. The card then goes back to the step the candidate was on. That step's row keeps its number in an `acc` ring, with the line "You are here". The button of steps 1 and 3 reads "Save". Step 2 keeps "Continue", because the form of each provider has its own "Save".
- "Cancel" beside the button goes back too. On step 1 it brings back the language and the country from before. On step 2 it closes an open form, and a provider the candidate saved stays connected. Step 3 has no "Cancel" while a new file or an edit waits, because "Keep the old one", or the editor's own "Cancel", drops it.
- If the candidate leaves step 3 for another row, the app first saves the file or the text there. A failed save keeps the step open. While the app reads a file, no other row opens.
- A step that opens takes the focus to its title.
- The last step's button ends the setup, starts the first scan and opens Discover on it ([section 4.3][s-disc]). The app builds no journey screen between 2 steps and no "You're set." screen, which the `OnbPath` and `OnbDone` boards draw (Decision, maintainer, 2026-12-25).

| # | Step | Its line before | Its line when done |
|---|---|---|---|
| 1 | "Language and country" | none | "English · India" |
| 2 | "AI model" | "Found Claude on this Mac, signed in" | "Claude, signed in · Max plan", or "Skipped · jobs get no score" after "Start without AI" |
| 3 | "Your resume" | "PDF, Word, Pages or text, or build one here" | "Asha_Raman_Resume.pdf · 2 pages" |
| 4 | "What you want" | "Titles, places, pay and job types" | "4 titles · 4 places · all job types" |
| 5 | "Google Chrome" | none | "Found on this Mac · version 143" |
| 6 | "Job-search mailbox", optional | "Sign-in codes, receipts and replies" | "asha.raman.jobs@gmail.com · Gmail", or "Skipped · you type sign-in codes yourself" |
| 7 | "LinkedIn", optional | "Referral asks" | "Connected", or "Skipped · no referral asks" |
| 8 | "Autopilot and schedule" | "Auto-apply, scans and the minimum score" | "Auto-apply on · every 4 hours · 75 or more" |

The AI model comes before the resume, so Build my profile can call the model (FlowBuildProfile). A Chrome that answers shows as done from the first step on, and "Continue" in step 4 goes past it. "Change" on its row opens step 5, and "Continue" there goes back to the step the candidate was on.

**Step 1, "Language and country".** 2 selects side by side: "The app's language", which lists the languages of [section 7][s-a11y], and "Your country", which lists every country. The line under them reads "Sets currency, dates and job boards. India, the US, Germany and Australia have their own defaults. Every other country gets the general ones. Change any of them in Settings." The button is "Continue". With no country picked it is disabled, beside "Pick your country to go on."

**Step 2, "AI model".** The line "Your resume goes only to the provider you pick." heads a list with 1 box per company (radius 12). The box names the company, and every way to connect it stands below, its plan above its API key (Requirement, maintainer, 2026-12-26, which wins over the canvas's list). A company with 1 way is a radio row by itself. The boxes are Anthropic, OpenAI, Google, xAI, Z.ai, OpenRouter, OpenCode and "A model on this computer". No box folds, so a user sees every way with no press.

| Option | Its line | Its control |
|---|---|---|
| "Claude Code", signed in | "asha.raman@example.com · Max plan · nothing extra to pay" | A "Ready" pill, and in Settings "Connect". Until it is connected, a line below says what its calls run |
| "Claude Code", signed out | "Installed, but not signed in. To sign in, type this in Terminal:", over `claude auth login` | A "Sign in needed" pill, and "Try again" |
| "Claude Code", signed in with an API key | "Signed in with an API key, which pays for each call. To use your plan, type this in Terminal:", over the same command | A "Sign in needed" pill, and "Try again" |
| "Claude Code", while the app's environment names a key or another address | "{{variable}} is set on this computer, and it points Claude Code away from your plan. Remove it, then open the app again." | A "Not working" pill, and "Remove" once it is connected |
| "Claude Code", missing | "Not on this computer. Install it to use your Claude plan." | A "Not installed" pill, and "How to install" |
| "Claude Code", used up, and "Paid extra usage" is off | "asha.raman@example.com · Max plan · used up for now", over "Your plan at the AI provider is used up for now, and paid extra usage is off. Your plan resets: Dec 26, 12:00 AM. Work that waits: 9." | A "Paused until Dec 26, 12:00 AM" pill, and in Settings "Test" with the line "Until your plan resets, Test does not start a call." "Try again" shows only if Claude did not say when the plan resets |
| "Claude Code", used up, and Claude goes on for money because "Paid extra usage" is on | "asha.raman@example.com · Max plan · used up, so each call costs extra" | A "Ready" pill |
| "Claude Code", connected, and its last call was refused | "Your last call was refused. To sign in again, type this in Terminal:" | A "Not working" pill, "Try again", and in Settings "Connect" and "Remove" |
| "Claude Code", connected, and its last call started on an API key | "Signed in with an API key, which pays for each call. To use your plan, type this in Terminal:" | As in the row above, and an alert says that the app ended the call |
| "Codex on your ChatGPT plan", "Gemini" and "Grok" | None | A "Not supported yet" pill, and no button. The tooltip of the pill says "Its tool can't switch off its own commands, so a job posting could misuse them." ([step 3 section 5.1][s03-command]). The Tab key reaches the pill |
| "API key" | "You pay for each call." | A "Not set up" pill, and "Add a key" |
| "Z.ai Coding Plan" | "Your plan covers each call." | A "Not set up" pill, and "Add a key" |
| "A model on this computer" | "It uses no key." | A "Not set up" pill, and "Set up" |

- Until a plan is connected, its row says "For each AI call, the app runs Claude Code on this computer, with its own tools switched off. Each call counts toward your plan's limits."
- If the tool says that nobody is signed in, or it is missing, a line above the list says "No AI app is signed in on this computer. If you pay for a Claude plan, set up Claude Code below. The app can't use ChatGPT, Gemini or Grok plans yet." If the tool gave no answer, the line stays away, and the row says "The app could not tell who is signed in".
- If the core refuses "Connect" on a plan, an alert says why, and the app asks the tool again who is signed in. The alert goes away once the tool says that the user is signed in to a plan, and on "Try again".
- "Add a key" opens an "API key" field, "Check key" and "Open OpenRouter keys" inside the row. The app saves the key and checks it with 1 call. In Settings, "Advanced" holds the address.
- A bad key shows an alert, "OpenRouter refused this key.", with "Details" over the provider's own words. The field for a new key stays open under it.
- A row shows the last result. "Not working" after a Test that failed turns to "Ready" once a call of real work gets an answer.
- A good key shows "The key works.". In Settings, the tooltip of "Test" then also names the model that answered, its time and the cost of the check. Onboarding has no "Test" beside a good key, so the line under "The key works." names them there.
- Every press that makes a call names the call and its likely cost before it runs, in the button's tooltip (Decision, maintainer, 2027-01-01: "If it's related to a button, make it hover"). [Section 7][s-a11y] says how the tooltip opens. **Built today:** onboarding, "What you want", My resume, Casey's plan card, the mailbox and the 2 questions of an application, "Review and send" and "Write it again", still show these words on the screen. The words come from who pays the provider, so onboarding and Settings say the same:

  | Who pays | The call that reads the resume | The call that checks a provider |
  |---|---|---|
  | The candidate, for each call | "Likely costs less than 2 cents." | "Costs a fraction of a cent." |
  | A plan, while "Paid extra usage" is off | "On your plan. Can cost extra once the plan is used up." | The same |
  | A plan, while "Paid extra usage" is on | "On your plan. Costs extra once the plan is used up." | The same |
  | A plan with a key, such as the Z.ai Coding Plan | "Your plan covers the call." | The same |
  | Nobody, for a model on this computer | "Costs nothing." | The same |

- A press that starts other work names the calls and what each one likely costs, in the same place. So does each "Try again" after such a press. For a plan with a command the words are the same as in the table. For a plan with a key they are "Your plan covers each call.", and for a model on this computer "Each call costs nothing." For the rest they are "Each call likely costs less than $0.17." with the amount of the work:

  | Work | Tokens in and out of 1 call | By the dearest listed model, at $8 and $40 a million | The tooltip says |
  |---|---|---|---|
  | A score, in a plan of Casey's | 5,000 and 800 ([estimate][d-9.1]) | $0.072 | $0.08 |
  | A tailored resume, 1 to 3 calls | 6,000 and 3,000 ([estimate][d-9.1]) | $0.168 | $0.17 |
  | A page of a form | 15,244 and 1,417 ([measured on 1 form][d-9.1]) | $0.179 | $0.18 |
  | A mail | 1,000 and 100, an estimate from the 2,000 characters it sends | $0.012 | $0.02 |
  | The words of a referral ask, 1 to 3 calls | 4,000 and 300, an estimate from the resume and the first 6,000 characters of the posting | $0.044 | $0.05 |

  A test in [`prices.rs`](../../crates/core/src/llm/prices.rs) fails if a listed model costs more than the tooltip says. The Fit card says it for 1 job by the core's price, such as "1 AI call. Each call likely costs less than $0.08." Every other screen shows no likely cost for a score, because the core gives its price for the user's own model and jobs, and the run stops at it ([R6.26][sp6-26]). A plan of Casey's names no jobs yet, so the core has no price for it. The screen of a run says "The app can repeat a failed call. After $0.05 in all, it starts no more. A running call can end above that."
- A call that went beyond a used-up plan says "Your plan is used up, so this call was paid extra usage." and its dollars, in place of "Your plan covers the call."
- The tooltip of "Check key" and, in Settings, of "Test" says "1 small AI call." and its cost. The answer of a test stands on the screen with its real cost.
- While the app keeps a resume that no model was asked to read, each way to a first model says in its tooltip that the model will read it, and the cost. "Check key", "Connect", "Continue with Claude Code", "Use for all work" and the row "Reading your resume" say "The model reads your resume 1 time and suggests job titles." The button that tests a model on this computer says it too, because the test that finds its model also gives it the work.
- The button names the provider that is picked, "Continue with Claude Code". It gives that provider every kind of work. "Start without AI" stays beside it until a provider works.
- The CAPTCHA solver key is in Settings only ([R4.19][R4.19]).

**Step 3, "Your resume".** A drop zone (250 px tall, radius 16) holds an upload circle, "Upload your latest resume", "Drag it here. PDF, Word, Pages or text, up to 20 MB." and "Choose a file". Under it come "or", "Fill in my profile by hand", "Paste the text", and the lock line "Read on this computer. Only its text goes to your AI model."

| State | What the step shows |
|---|---|
| Reading | A file card "Asha_Raman_Resume.pdf", "186 KB · Reading page 2 of 2", "Cancel", a 4 px bar, and skeleton fields Name, Latest role, Experience and Skills |
| Read | The file card with "2 pages · read in 1.4 s" and "Replace file". A note "2 things a recruiter would miss". The profile card (You, Jobs, Education and skills, each with "Edit"). A checks box: "It is a resume.", "9 of 12 bullets carry no number. My resume shows which 9." and "No hidden instructions. No white or 0-size text aimed at an AI reader." |
| Not saved | The reason, above the button. The file stays |
| Pasting | "The text of your resume, in markdown" over "Plain text works too. In markdown, # starts a heading and - starts a bullet point.", a text box for the whole resume, the resume check of the text in it, and "Cancel" |
| Unreadable | An alert: "Asha_Raman_Scan.pdf has no text the app can read." and "Save it again from Word or Google Docs, or paste the text.", with "Paste the text" and "Show details" over the code `pdf_no_text · 2 pages, 0 words found · 1.1 MB`. A good file that is not saved yet stays under the alert, which then offers no "Paste the text" |

"Continue" saves the resume that shows, waits for the save, then opens step 4. The step has no other button that saves. While the button is off, the line beside it says what is missing, because a disabled button takes no keyboard focus. While it is on, its tooltip says what the press does:

| State | "Continue" | The line, or the tooltip |
|---|---|---|
| No file, or an unreadable one with no good file before it | Disabled | "Add your resume to go on." |
| Reading | Disabled | "Reading your resume." |
| Read, or text in the box | On | "Continue saves it, and so does opening another step.", then with an AI model connected "After the save, claude-haiku-5-5 reads your resume 1 time to suggest job titles." and its cost, such as "On your plan. Can cost extra once the plan is used up." A candidate who came back to this step sees "Save keeps it, and so does opening another step." |
| Not saved | On, and it tries again | The same tooltip as Read |

**Build my profile.** "Fill in my profile by hand" opens 4 pages, with a "Profile pages" row of pills ("You", "Jobs", "Education and skills", "Your resume") and "2 pages left", "1 page left" or "Last page".

| Page | Its fields |
|---|---|
| You | "Full name", "Email", "Phone", "City" |
| Jobs, "Your latest job" | "Employer", "Job title", "Started" (a date button that opens the "Pick the start date" calendar), "Ended" with the check box "Currently working here", "Where", "Job type" ("Full time", "Part time", "Contract", "Internship"), "What you did there", then "Add an older job" |
| Education and skills | "Degree", "School", "Grade, with its scale", "Finished", "Add another degree". Skills as chips with "Add a skill". Languages as chips such as "English, C2" with "Add a language and its level". "GitHub", "Portfolio or website" (optional), "Add a project" |
| Your resume | The whole profile, then "Write my resume". The written page shows "**Your master resume is written.** 1 page, from 2 jobs and 11 skills." with "Use this resume" and "Save as PDF" |

The buttons on every page are "Back" and "Next".

**Step 4, "What you want".** 2 columns.

- **Left.** "Job titles" with "4 suggested from your resume" (spark), chips with a remove x named "Remove Platform engineer", and the field "Add a title" with a suggestion list. The first row is the selected one and reads `Add "Platform eng" as you typed it`. The suggestions follow it. Enter, a comma or leaving the box adds the typed title. The canvas's "Enter" hint on the selected row isn't built ([section 6][s-notdrawn]).
- "Places", with the field "Add a city, region or Remote" and a list that asks "Which London?", each option with its population, ending `Keep "London" as you typed it`.
- "Right to work outside India", with a segmented "Allowed to work" or "Needs a visa" per country.
- **Right.** "Where you work" with toggles "Remote", "Hybrid", "On-site".
- "Lowest pay you'd take · optional", with a currency select ("INR", "EUR", "AUD", "USD"), an amount, "a year", and the line "Converted at today's rate: about €30,700, A$54,100 or $35,400. Jobs that list no pay stay in."
- "Job types" with "A job that names no type always stays in." and 8 switches in 4 columns: "Full time", "Part time", "Contract", "Temporary", "Internship", "Volunteer", "Per diem", "Other".
- With no AI model connected, the left column offers no "Suggest titles from my resume". It reads "No AI model is connected, so the app suggests no titles. You can connect one in the row “AI model”, or later in Settings."
- The buttons are "Continue" and "More filters: how fresh, companies and words to skip".

**Step 5, "Google Chrome".** Found, a card reads "Google Chrome 143.0.7499.110", "/Applications/Google Chrome.app · found when the app started" and "Ready", over "Chrome runs in the background on a profile of its own. Your own windows, tabs and sign-ins stay as they are." Missing, an alert reads "Google Chrome isn't on this Mac." and "Install Chrome, and this step checks itself. Other browsers don't work yet.", with "Download Chrome" and "Check again". Under it come "Applications start once Chrome is found." and "Continue without Chrome for now". The canvas says "Scans and applications start once Chrome is found.", which is false: a scan reads the job boards without Chrome (Decision taken by the agent). A Chrome that is there and does not start has a state of its own, which the canvas lacks. It reads "Google Chrome did not start" and "Open Chrome once yourself. If it does not open either, install it again.", with "Check again" and "Continue without Chrome for now". A Chrome that is too old ([`09-browser.md`, R9.9](09-browser.md#r9-9)) has a state of its own too, which the canvas lacks. It reads "Google Chrome 143.0.7499.110 is too old for the app." and "The app needs version 159.0.8154.107 or newer. Update Chrome or download it again, then check again.", with "Download Chrome" and "Check again". Under it come "Applications start once Chrome is updated." and "Continue without Chrome for now".

**Step 6, "Job-search mailbox".** The line reads "The app types sign-in codes for you, confirms each application from its receipt, and moves an application when the employer replies. The app only reads. It opens a mail only when the sender or the subject looks like an answer to an application." Settings, Mailbox says the last 2 sentences in the same words. The code that they describe is `is_wanted` in `crates/core/src/mail/check.rs`.

- A spark card advises "**Best: a new address only for your job search.**", with "Make a Gmail address". If the resume has an address, the card goes on: "Put it on your resume too, or sign in to **x**, the one it shows now." The canvas draws 2 notes here, and they gave opposite advice (the manager, 2027-01-01).
- The buttons are "Sign in with Google", "Sign in with Microsoft" and "Other mailbox".
- "Other mailbox" opens "Other mailbox, with an app password" with "Use Google or Microsoft instead", the fields "Email address", "IMAP server", "Port" and "App password", "Connect and check", and the link "Not your normal password. How to make one". An info line follows: "Your resume says **x**. Put this address on your resume, or sign in to that Gmail instead."
- The footer holds "Skip this step" and "Skip, and you type sign-in codes yourself and move each application by hand."

**Built today** (2026-12-30). The boards draw the first state of this step and its IMAP form. These parts are Decisions taken by the agent, unless the line names another source:

- An address at Gmail or Outlook, typed under "Other mailbox", gets the button of that provider and "Use an app password instead" in place of the server, the port and the password (Decision, maintainer, 2026-12-30).
- While the page of Google is open in the browser, the step reads "Waiting for Google", with "Cancel" and the words of the sheet "Sign in to Gmail" above.
- Once the mailbox is connected, the step shows its address, "Working" or "Reading", "Sign out" and "Continue". It waits for "Continue", so the candidate sees that the sign-in worked.
- A failed sign-in or a refused password shows "The mailbox did not connect" with the reason, over the same buttons. If Google refused the app itself, Google's own words follow.
- The page in the browser says "Your mailbox is connected", or "The mailbox did not connect" with the reason, and "You can close this tab and go back to Finds you jobs."
- If the resume's address is not at Gmail, the last line says "that mailbox" and not "that Gmail".
- "Sign in with Microsoft" answers that this version cannot sign in there yet ([step 10 section 5.7][s10-built]).
- Once the card is past step 6, its row names the mailbox. If the app could not read that mailbox, the row says why.

**Step 7, "LinkedIn".** The cards "What the app does with it" and "What it never does" sit side by side.

| "What the app does with it", each with a check | "What it never does", each with an x |
|---|---|
| "Finds 1 or 2 people at each company you apply to, such as engineers on the team." | "Posts, likes or comments." |
| "Sends each a connection invite. Once they accept, it sends a short message asking for a referral." | "Messages anyone about anything but a referral for a job you're applying to." |
| "Waits up to 2 days for a reply before it applies, then applies anyway." | "Sends your LinkedIn sign-in anywhere. It stays on this computer." |

The build shows `RefOff`'s second line in place of "Sends each a connection invite…" ([section 6][s-notdrawn]). A switch reads "Also find jobs people post on LinkedIn", with "They show in Discover like any other job." A shield line reads "**The risk to your account.** LinkedIn's rules don't allow tools like this. The app keeps a slow, human pace and stops on any warning, but LinkedIn could still limit your account. Turn referrals off any time in Settings." The buttons are "Connect LinkedIn" and "Skip this step", with "Skip, and applications go out without a referral ask."

- The build shows no switch yet, because the app reads no posts ([R12.24][R12.24]).
- "Connect LinkedIn" opens the sign-in sheet of Referrals over the setup ([step 12's list of differences][s12-differs]). The site's own page stands in it.
- Once an account is connected, the step shows its row of Settings, Referrals, with "Check now" and "Disconnect", over "Continue". It waits for "Continue", so the candidate sees that the sign-in worked.
- If the sign-in page does not open, the reason shows above the buttons.
- Step 7 is the last step today, so the title counts 7 steps. The done line and the skipped line of row 7 need a step after it.
- An app built without the module for LinkedIn has no step 7, and its title counts 6 steps ([R12.1][R12.1]).

**Step 8, "Autopilot and schedule".** Radio cards, each with its line.

| Card | Its line |
|---|---|
| "Yes, apply for me" | "At your minimum score or above it tailors your resume, asks for a referral, and submits. You can stop any job." |
| "No, only when I press Apply now" | "The app applies to a job only when you press Apply now on it." |

"Look for new jobs" is a segmented control with "Every hour", "Every 4 hours", "Every day" and "On app open", over "The first scan runs right after setup." "Minimum score" shows its badge and "Great fits only", "Good fits and better" or "Weak fits included" above a slider from "Targeted · 95" to "Broad · 50" in steps of 5, over "Jobs below this score still show in Discover." The button is "Finish setup".

### 4.3 Discover

Discover lists every job the scans found, beside the selected job's detail. Boards: `Discover`, `DiscoverDark`, `DiscoverEmpty`, `DiscoverEmptyDark`, `DiscoverLoading`, `DiscoverLoadingDark`, `DiscoverError`, `DiscoverErrorDark`, `DiscoverNarrow`, `DiscoverOlder`, `DiscoverFilters`.

The list column (`panel`, a `line` border on its right) holds, from the top:

1. The title "Discover" and a line that reads "Scanning, 12 of 19 sources" (`accText`, 700) while a scan runs. Then it names the last scan and the next one, such as "Last scan: Dec 30, 5:00 PM. Next: 9:00 AM." A time of today stands alone, and a time of another day has its date. The line is 1 line in each of the 13 languages, also in the narrow window (the manager, 2027-01-01). Before the first scan it reads "No scan yet.". After a failed scan it reads "Scan failed." (`warnInk`, 700), and the card under it says when the scan failed and why. If only a press or the app's start brings the next scan, the line does not name one, and Settings, Job search says so. The canvas draws no next scan (Decision taken by the agent).
2. A 38 px search field with the placeholder "Search jobs", which keeps the words as typed, with no automatic capital, correction or spell check. Beside it are a "Filters" button with the filter icon and a count badge, and a 38 px "+" button named "Add a job by link", which opens Add a job ([section 4.14][s-add]).
3. The filters that are on, as 28 px chips with an x, such as "Last 30 days", "Score 75+", "No Remote", "Commute 30 min or less" and "Lists pay". Each x is named for its filter, such as "Remove filter: commute 30 minutes or less" or "Remove filter: only jobs that list pay". At the right, a "Sort by" select with "Best match", "Newest" and "Salary", and a 30 px flip button named "Highest first", "Lowest first", "Newest first" or "Oldest first".
4. Tabs named "Job state", each with its count: "All", "New", "Queued", "Applied", "Closed" and "Trashed". The count is on the line of the name, in `mute`. It counts the jobs that the tab shows, so the older jobs are in it only while the fold is open (the manager, 2027-01-01). The chosen tab has a 2 px `acc` line under it. When the tabs find no room, they scroll sideways and stay on 1 line.
5. The job rows.
6. The fold "Show older jobs" with its count, closed by default. Its tooltip reads "Older jobs: posted more than 14 days ago". The Closed tab folds nothing, and no other tab but "Trashed" holds a closed job ([R5.29][R5.29]).

**A job row.** A 40 px avatar (radius 10), the title (14 px, 600), "Company · Place" (12.5 px), and "2d · Greenhouse" (11.5 px) with the row's chips and flag icons in their colours. The score badge sits at the right: at least 38 by 28 px, radius 8, 14 px, 700, in its tone ([section 3.5][s-tones]). The selected row is `rowSel`, and a closed or trashed row that isn't selected shows at 0.6 opacity.

| Chip | Colours |
|---|---|
| "New" | `accText` on `accSoft` |
| "Queued" | `ink2` on `fill` |
| "Applied" | `goodInk` on `goodSoft` |
| "Closed", "Trashed", "Duplicate", "Place unclear", "Posting did not load", "Too little text" | `ink3` on `fill` |
| "Casey asked" | `warnInk` on `warnSoft` |
| "Applying", "Tailoring" | `accText` text with no background |

The list is virtualized, as the old app's list is with `@tanstack/react-virtual`, and Up and Down move the selection. Sort, filters and search are 1 query, so the list, the tab counts and the fold change together (canvas note, 2026-12-20).

**The Filters popover.** A 320 px dialog, radius 14, titled "Filters" (`DiscoverFilters`).

| Filter | Options |
|---|---|
| "Posted within" | "Any" (the default), "24 h", "7 days", "30 days". A job with no date passes each of them. The default was 30 days until 2026-12-26: after 1 first scan it showed 497 of 2,564 jobs (Decision taken by the agent, on SRI-85) |
| "Score at least" | "Any", "60", "75", "85" |
| "Commute at most" | "Any", "30 min", "45 min", "60 min", over "The faster of car and public transport, arriving 9:30. Remote jobs and jobs in other cities stay in." |
| "Where you work" | Toggle pills "Remote", "Hybrid", "On-site", each with a check or a plus |
| "Found on" | Toggle pills "Employer sites", "Job boards", "LinkedIn posts" |
| "Companies to skip" | Chips such as "Corvid Labs You work here" and "Accenture", the field "Add a company", and "The same list as Settings, Postings to skip. A skipped company's jobs leave every list." |
| "Only jobs that list pay" | A switch |
| "Show jobs with an unclear place" | A switch, on by default, over "The app can't tell if their place is one you want." and, when the tab has such jobs, "Jobs with an unclear place: 2,205 · Of these, the app has not read yet: 1,178". The numbers stay when the switch is off |

The footer reads "18 of 23 jobs show", with "Clear all" and "Done" (primary).

**States.**

| State | What it shows |
|---|---|
| Loading | 9 skeleton rows |
| Empty | Casey (calm, 104 px), "No jobs yet", "Your first scan runs at 9:00 tomorrow." and "Scan now". The detail pane shows "What happens at 9:00" as numbered cards, each a title and a line: "Scan 19 job sources" ("Forward Deployed Engineer, AI Engineer and Backend Engineer, in Bengaluru, Remote India, Berlin, Sydney and San Francisco."), "Score every job against your resume" ("0 to 100, with its fits, its gaps and 3 safety checks."), "Apply to jobs that score 75 or more" ("Tailor the resume, ask 2 people for a referral, then fill and submit the form.") and "Tell you only when something needs you" ("Such as a CAPTCHA. The rest shows in Runs.") |
| Error | A card above the old list, `role="alert"`, radius 13: "The 11:00 scan failed: no internet" and "The 23 jobs below are from the 7:02 scan. 2 applications wait for the network.", with "Scan now" and "Show details", which opens Activity |
| Older shown | The fold open, its rows at 0.6 opacity until selected |

**Built today.** The list, its counts, the search, 5 of the filters, the fold and the job's detail work on the jobs of followed companies ([step 5 section 5.6][s5-built]). These parts differ from the boards (Decisions taken by the agent):

- The title row has 2 more buttons, "Companies you follow" and "Scan now". The dialog "Companies you follow" is 620 px wide. It has the field "A company's name, or a link to its job board" with "Follow". A name or a link the app does not know stays in the field, with a line that says what to paste. Then comes each followed company with its board, the count of jobs, the time of the last read or why it failed, with "The next scan reads it again.", and "Stop following".
- The line under the title names a time, in place of "Updated 2h ago". A time stays true in a window that stands open for hours. The app works out which times need a date when it draws the line, so a window that stands open past midnight can show a time of yesterday with no date until the next scan starts.
- Under the filters that are on, "Jobs your filters hide: 2,067" counts the jobs of the tab that match the search and miss a filter. "Show them" takes every filter off and keeps the search. With no row to show, "Clear all" takes its place.
- No line over the list counts the older jobs. The fold at its end does, as on the board [`Shell`][shell] (the manager, 2027-01-01). On 2026-12-26 a first scan for "Software Engineer" in India kept 933 jobs, and the fold held 847 of them, below 86 rows.
- "Jobs: 2,770, and 2,205 with an unclear place" stands under it when the tab shows such jobs, and "Hide them" turns the filter on. The first number leaves the unclear ones out, so the 2 add up to the count of the tab. If every job of the tab is unclear, the line says "Jobs with an unclear place: 506" and no 0. If the app has not read the page of some of them, " · Of these, the app has not read yet: 1,178" follows. Each of them has the chip "Place unclear" and comes after the sure ones ([R5.37][R5.37]). A chip "No unclear places" then turns the filter off. The pane of such a job says "Place unclear." and "The app can't tell if this place is one you want."
- A tab that holds only older jobs shows them with no fold, because a closed fold alone would look like an empty list.
- After a scan, 1 line under the status counts what the app did not read: "Not fully read: 5". Its tooltip reads "3 sources and 2 job boards". The short line takes 1 row in each of the 13 languages in a window of 1024 by 680. The sources are the boards that gave the last scan an error. The job boards are the ones that the app can't read yet ([R5.39][R5.39]), each counted 1 time however many countries it serves. With a source in it, the line has the warning colours, because the next scan can change it. With job boards alone it is `ink2` on `fill`. The names stand in the dialog, so the jobs start higher (the manager, 2027-01-01). The boards of 2026-12-31 draw 2 notes in place of the line: [`Discover`][discover-line], [`DiscoverUnread`][discover-unread] and [`DiscoverCountries`][discover-countries].
- A press on the line opens the dialog "Not fully read" with both lists. "Job boards the app can't read yet" comes first, because it is short: 1 row for each country, such as "Germany: LinkedIn and StepStone". "The next scan reads these sources again" has each source with its company, its kind and its reason, such as "This job board took too long to answer." A list with nothing in it does not show. The dialog of the followed companies names the reason for each of them too.
- After the candidate changes the titles or the places, a line says that the last scan looked for the old ones, and how many jobs left the list. Its "Scan now" takes the place of the one in the title row, until a scan ends.
- A wanted title that no job in the list has gets a line: "No posting has the title “EM”." or "No job for “Cook” matches the rest of your job search. Postings with that title: 7.". Up to 3 buttons such as "Look for Engineering Manager instead" put another title in its place and scan.
- A job that names no place says "No place stated", and a remote job that names no country says "No country stated". While the app has not read the posting's page, both say "Place not read yet".
- When the app reads the page of an open job and moves the job to "Left out", the pane keeps the job. It says "Moved to “Left out”." and which part of the job search the job misses, with "Bring it back". A changed tab, search or filter then opens the first job of the list.
- A scan that reached no board, or read none, failed. The card says "The app could not reach any job board. Check your network." or "The app could not read any of the 356 job boards.", with "Try again" in place of the board's "Scan now". With no job in the list, the card stands alone. "No jobs yet" never shows after a failed scan.
- During the first scan, Casey (44 px) sits over the rows on `accSoft` and says "I'm looking for your first jobs.". "Close" hides the line, and it goes when the list has its first job. A later scan has no such line. The line under the title reads "Scanning, 12 of 19 sources. Jobs found: 76". It says "Jobs found" and never "New jobs", because the tab "New" holds no job of the first scan. That line and the tab "All" hold the live count of the `OnbDone` board, because the app builds no "You're set." screen.
- The tabs are "All", "New", "Closed" and "Trashed". "Left out" joins them while an open job misses the changed job search, and each of its rows has a chip such as "Misses: Places". "Queued" and "Applied" arrive with step 7. "Sort by" has "Best match" and "Newest".
- The "+" button and the filters by commute, source and company arrive with the parts that fill them.
- A bar over the rows reads "Jobs to score: 40, at most about $0.12" with "Score now". The price stays on the screen, because the press can start hundreds of calls (the manager, 2027-01-01). On a plan and on a model of this computer the bar names no dollars, and with a price that nobody knows it reads "Jobs to score: 40, cost not known". The tooltip of "Score now" says "Each job is 1 call to your AI model. The app can repeat a failed call. After $0.12 in all, it starts no more. A running call can end above that." ([section 4.2][s-onb], [R6.26][sp6-26]). If the press can go over a spend limit, a line in the bar says "$2.95 of your $3.00 limit is spent. Scoring pauses after about 1 of these jobs, and can go over the limit.". A call starts while anything is left of the limit, so the last one can end over it. With nothing left the line says "$3.00 of your $3.00 limit is spent. Scoring pauses before these jobs.". It says "about", because the price of a call is an estimate. During a run it reads "Scoring, 12 of 40 jobs, at most about $0.12" with "Stop". A second line has "Score now" for the jobs in sight that the run does not hold. A run that waits for the user has the button that lets it go on, and a run that goes on after a quit says so. A run that the candidate stopped reads "Stopped. Scored: 3. Left: 7." in `ink2` under "Score now". A run that ended early for another reason names it in `warnInk`. After 3 tries with no score the bar stays and says what failed. "Sort the list again" shows in the bar after a run, because the rows keep their places while scores arrive. The bar is at least 76 px high, and 88 px in the narrow window, so the rows below it stay from a press to the end of the run ([R6.26][sp6-26]). A run that ends early, a spend limit and a second set each add a line. With no resume or no model it says which one is missing and, while no run goes on, is as tall as those words, its button opens the screen that sets it, and a job with no score shows no Fit card ([step 6 section 5.5][s6-built]).
- The badge shows "–" for no score, "!" for a failed try, a clock while the job waits, and a dashed outline for an old score.
- The duplicate line has "Show the other one" in place of "Show both", because the detail pane holds 1 job.
- "Start application" is the primary button of a job, and the only one on the screen. "Score now" and "Score this job" are quiet. "Apply with referral" stands beside it once a LinkedIn account is connected and asking is on ([section 4.4][s-job]). The tooltip of "Start application" reads "Writes a resume for this job. Sends nothing. 1 to 3 AI calls.", then what each call likely costs. "Score this job" says its call and cost the same way ([the rule][s-onb]). The button sends nothing, so it does not say "Apply now". A candidate read "Apply now" here and "Apply now" in an application as the same act ([user walk of 2026-12-26][user-walk], S5).
- After a press the job leaves the list, and the detail stays on it with the button off, so a second click does nothing. A box under the buttons reads "Application started." with the state of the resume, "Undo" and "Open it" ([step 7 section 5.6][s7-built]).

### 4.4 Job detail

The detail pane (`bg`, padding 24, 32 and 48 px, gap 16 px) shows the selected job. Boards: `JobDetail`, `JobDetailDark`, `JobSteps`, `JobClosed`, `JobClosedDark`, `JobFlagged`, `JobFlaggedDark`, `JobOutside`, `JobPost`, `ShellRoute`, and `Discover` for the default state.

1. **Header.** A 56 px avatar (radius 14), the title, and "Company · Place · Hybrid". Commute pills follow, with a car and a bus icon, such as "35 min" and "50 min", then "arriving 9:30". Their tooltip reads "Show this route on Google Maps".
2. **Meta line.** "Posted today on Ashby · ★ 4.1 Glassdoor · 201 to 500 people", or "No Glassdoor rating" ([R6.23][R6.23]). Where the candidate applied before at the company, "Also applied here" links to History.
3. **The score ring.** 72 px, a conic gradient of the tone's ring colour over `ring`, filled to the score times 3.6 degrees. The number (22 px, 800) sits on a 58 px disc, with the label under it (12 px, 700) in the tone's text colour, per [section 3.5][s-tones].
4. **Actions,** in a row.
5. **Poster line.** For a job from a LinkedIn post (`JobPost`), with the people icon: "**Kavya S.**, Engineering Manager at Meridian Freight since 2021" and "The post says: message me your resume. The app sends Kavya 1 LinkedIn message with it, counted with your referral asks."
6. **The Fit card.**
7. **Safety checks.**
8. **Autopilot's progress,** only for a job in autopilot's work.
9. **Tabs** "Posting" and "History".

| Action | Label and behaviour |
|---|---|
| First slot | "Apply with referral" (people icon, primary), with the tooltip "Asks 2 people for a referral, then applies within 2 days". On a job already in work it becomes a label with a check: "Queued for autopilot" or "Autopilot is on it", with the tooltip "Already queued for autopilot", or "Applied", with the tooltip "Already applied". Built today: the tooltip reads "Asks 2 people for a referral, then sends the application within 2 days. 1 to 3 AI calls.", then what each call likely costs. With a wait of 0 days the line "“Apply with referral” sends the application at once." stands under the buttons, because nobody can take a sent application back (the manager, 2027-01-01). Any other wait stands in the tooltip alone. The button is hidden while no account is connected or asking is off, because the core would refuse the press ([R12.17][R12.17]) |
| Second slot | "Apply now" (up icon), with the tooltip "Skips the 2-day referral wait". It is primary on a job in work that isn't applying. While applying it reads "Applying now" with the refresh icon and the tooltip "The form is open now". It hides once applied |
| Open posting | The external icon, named "Open posting", with the tooltip "Open posting in your browser" |
| "Ask Casey" | The spark icon. It opens a chat about this job ([section 4.8][s-casey]) |
| Trash | Named "Move to Trash" |
| "…" | Named "More: follow company, rescore, add link, delete forever". A 230 px menu: "Follow Northwind Robotics" or "Stop following Northwind Robotics", "Score it again", "Add another link to it", "Delete forever" (`bad`) |

Either apply button creates the job's application, puts it on Applications and adds it to the Queue ([R7.1][R7.1]).

**The Fit card** (radius 16, padding 16 and 18 px). The heading "Fit" (15 px, 800) carries "Scored by Haiku 5.5 · today at 4:52". Each row has a 15 px icon, the name (112 px wide, 13.5 px, 600), the evidence (13 px), and the label with its mark (86 px wide), per [section 3.5][s-tones].

| Row | Icon |
|---|---|
| "Location" | pin |
| "Salary" | money. It shows the posting's pay, or an estimate with its source ([R6.24][R6.24]) |
| "Skills" | tool |
| "Years" | cal |
| "Level" | chart |
| "Visa and move" | globe |
| "Language" | chat, only when the posting names a language |
| "Nice-to-haves" | star |

**Built today.** The Fit card has the reasons that fit and the gaps, each with the posting's own words under it, then 1 row per factor that the model judged, then "Show the whole breakdown". A line names the factors it did not judge. The rows "Salary" and "Language", the safety checks, the company's rating and its size are not built ([step 6 section 5.5][s6-built]).

**Safety checks.** The label "Safety checks" (12 px, 700) and 3 pills (26 px tall): "Recruiter checked" or "Recruiter unverified", "Paid role" or "Looks unpaid", "No fee asked" or "Fee asked". A clear check shows a check in `goodInk`. A raised flag shows its flag icon in its colour ([section 3.1][s-color]), and a box under the pills explains it, such as "**Fee asked.**" and why. A red flag's box carries "Clear this flag", with the tooltip "Autopilot applies once you clear it" ([R6.22][R6.22]).

**Autopilot's progress.** A 30 px pill reads "Autopilot · Tailoring · step 3 of 5" with a chevron (`JobSteps`). Its middle word is the running step ("Tailoring", "Asking for a referral", "Filling the form"), "Casey asked" for a blocked step, "Applied" when all 5 are done, or "Queued".

Open, the pill shows 5 columns: "Found", "Scored", "Resume", "Referral" and "Apply", each with a 4 px bar, a label (12.5 px, 700) and a line (11.5 px). "Add a referrer" sits under Referral ([section 6][s-notdrawn]). A note and at most 1 action button sit under the steps.

| The job's state | Note | Button |
|---|---|---|
| Queued | "Behind 2 jobs. Starts around 11:00." | "Don't apply to this job" |
| Tailoring, before the asks | "Waits up to 2 days for a referral reply, and starts at once if one lands." | "Don't apply to this job" |
| Filling, after Casey got an answer | "Casey has your notice period from 9:38. The form is going again." | "Stop this application" |
| Casey asked | "An image CAPTCHA stopped the form. Solve it in the live view and the app finishes." | "Open live view" |
| Applied | "The confirmation email arrived Dec 8 at 9:41." or "Applied Dec 7 through Workday, with your job-search email." | "Open application" |
| Stopped | "Stopped before tailoring. Nothing was sent." | none |
| Not applying | "Never started. The job closed on Dec 2." or "It scored under your 75, so autopilot skips it." | none |
| Trashed | "Trashed on Dec 11." | "Restore this job" |
| Held by a red flag | "Held: the posting asks you for money." Once cleared: "You cleared the flag, so autopilot applies when this job's turn comes." | "This flag is wrong", which clears the flag |
| From a LinkedIn post | The rule of [section 6][s-notdrawn] | none |
| The tour's practice job | "The practice form runs on this computer. Nothing is sent." | "End the tour" |

| Step state | Bar colour |
|---|---|
| Done | `good` |
| Running | `active` |
| To do, or skipped | `segTodo` |
| Blocked | `alert` |
| Stopped | `ink3` |

**State lines** (radius 12) sit above the Fit card.

| State | Line | Buttons |
|---|---|---|
| Closed (clock icon) | "**Closed.** Kestrel Data stopped listing this job on Dec 11." | "Restore listing" |
| Duplicate (link icon) | "**Duplicate.** The same role at Kestrel Data came from Lever 12 days ago. 93% of the text is the same." | "Show both", "They're different" |
| Trashed (trash icon) | "**Trashed.** You trashed this job on Dec 11. The next scan will not bring it back.", or "just now" for a job trashed this minute | "Restore this job" |

A job outside autopilot's work (`JobOutside`) shows no progress pill.

**Posting.** Paragraphs at 14.5 px, line height 1.6, at most 680 px wide, then "From Ashby. Read today at 7:02." A brief card follows: "About Northwind Robotics, from the app's brief", the text, and its sources and date. **History** lists each step with a dot, "**Label.** line", and who did it, such as "Autopilot". Other applications at the same company follow, such as "Backend Engineer at Lumen Health: Interviewing".

**The Open posting sheet.** "Open posting" and "The posting opens in your browser, on Ashby.", the link, "Opened in your browser", and "Done".

**The route dialog** (`ShellRoute`, 820 px). The title is "Route by car" or "Route by public transport", with a URL pill (lock, `google.com/maps/dir`) and a close button. A 250 px column at the left holds "Home to Northwind Robotics, Indiranagar", the minutes at 30 px, "Arrive by 9:30 AM, Tuesday", and the note "The live page from the app's own Chrome. Drag to move the map."

### 4.5 Applications and Application detail

Applications is a board of every application by stage. Boards: `Apps`, `AppsDark`, `AppsEmpty`, `AppsEmptyDark`, `AppsLoading`, `AppsLoadingDark`, `AppsError`, `AppsErrorDark`, `AppsNarrow`, `AppDetail`, `AppDetailDark`, `AppDetailManual`, `AppDocs`, `AppDocsDark`, `AppDocsWriting`, `AppDocsFailed`, `AppQ`, `AppQDark`, `AppQEmpty`, `AppQError`.

1. **Header.** "Applications", "5 in progress" or nothing while the board is empty, "Add application" (plus icon, primary, 38 px), and a 38 px "…" named "More: deleted applications, export".
2. **Filter row.** A 240 by 36 px search with the placeholder "Search", named "Search applications by title or company". A "Priority" select ("All", "P0", "P1", "P2", "P3"). A "Found by" select ("Anyone", "You", "Casey", "Autopilot"). The switch "Hide rejected". The board draws it on by default. The app ships it off, because a card moved to Rejected seemed lost ([user walk of 2026-12-26][user-walk], M16). When it is on, a line reads "Rejected, not shown: 2". The switch "Show archived" shows once a card is archived.
3. **The guesses strip.** A db icon tile, "**3 answers the app guessed** on forms it filled for you." and "Check the answers", which opens Questions to answer.
4. **Columns,** 168 to 236 px wide with a gap of 14 px, so 5 of the 6 columns fit a window of 1024 px. The header is the name (14 px, 700) and the count. The board draws a "‹ 2 more" pill for the columns scrolled out of view. The app has no pill yet. The columns scroll sideways, and their bar is quiet like every other ([section 3.3][s-motion]).

| Column | Its empty line |
|---|---|
| "Queued" | "Nothing waiting to go out." |
| "Seeking referral" | "Nothing waiting on a referral." |
| "Applied" | "Nothing sent yet." |
| "Interviewing" | "No interview yet." |
| "Offer" | "Your first offer lands here.", with Casey (calm, 64 px) |
| "Rejected", hidden while "Hide rejected" is on | "No rejection yet." |

An empty column is a dashed `ring` box.

**A card** is a button (`panel`, radius 14, padding 12) with a 30 px avatar (radius 9), the title (13.5 px, 600), the company (12 px, 1 line, whole in its tooltip), and a 34 by 24 px score badge (13 px, 800) in its tone ([section 3.5][s-tones]). In a column under 206 px, the title and the company stand below the avatar and the score and take the card's whole width. Beside them the title would have less than 100 px, and "Deployed" needs 65 px. The board draws no such column. An optional 22 px badge pill names a state, such as "Casey asked · a CAPTCHA" (`warnInk` on `warnSoft`) or "You logged this one" (`ink2` on `fill`). Then come the 4 segments and a footer with the next step (12 px, 700) and the meta (`mute`), such as "P0 · today", "P2 · sent Dec 7" or "Sent Nov 28". A next step longer than the card wraps, because a date of another year, such as "Seeking referral · Dec 30, 2026", needs more than the 144 px of the narrowest card.

**The 4 segments** are 4 px bars for "Tailored resume", "Cover letter", "Referral asks" and "Apply". Each one's tooltip reads its name and state, such as "Apply: stopped".

| Segment state | Colour |
|---|---|
| "done" | `good` |
| "running now" | `active` |
| "stopped" | `alert` |
| "to do" | `segTodo` |
| "not needed" | `line` |

**The next step.** The boards draw these lines, and [section 6][s-notdrawn] adds the coding test and "Stopped" (Decision taken by the agent, implied by the canvas, for the order).

1. A run that waits for the candidate says why in its badge, and the card then has no next step.
2. Else a running segment gives its work, such as "Tailoring…" or "Applying…", in `warnInk`.
3. Else a coding test read from mail gives "Coding test, due Dec 23", as [section 6][s-notdrawn] rules.
4. Else a reply read from mail gives the event and its date, such as "Replied Dec 13" in `goodInk` or "Rejected Dec 9" in `mute`.
5. Else a done Apply gives "Applied" in `goodInk`.
6. A stopped segment with no question waiting gives "Stopped", as [section 6][s-notdrawn] rules.

**States.** Empty shows Casey (calm, 104 px), "No applications yet" and "Open Discover". Loading shows skeleton cards in each column. A mailbox that signed out raises the banner "**Gmail signed you out at 6:40.** Replies and rejections aren't read until you sign in." with "Sign in to Gmail", "Show details" and Dismiss.

**Questions to answer.** A view of Applications (`AppQ`), opened from the guesses strip. A 32 px back button named "Back to Applications", the title "Questions to answer", and "3 waiting · 24 on file".

- "Guesses to check · 3", with a dot, is a table with the columns "The question", "The app's answer", "Where it was asked" and an Edit column. A question's line reads "Asked by 4 forms". An answer's line reads "The model guessed it", "No fact on file, …" or "The option that needs no detail".
- "Edit" turns the answer into a field with "Save" and "Cancel".
- "Answers every later form reuses · 24" has the columns "The question", "Your answer" and "Where it came from" ("You told Casey", "You typed it here", "Your profile" with "Only you set this one"), and ends with "Show all 24 answers".
- Empty shows Casey (calm, 96 px) and "Nothing to check", with "0 waiting · 24 on file".
- A failed save shows "**That answer didn't save.** Macintosh HD has 0 bytes free. Free some space, then press Save." with "Show details".

**Application detail.** A card opens a dialog named "Application", at most 1200 px wide, radius 18, padding 24, over the `scrim`.

- **Header.** A 40 px avatar, the title (19 px, 800), "Lumen Health · Berlin · Hybrid · €70–85k a year · Lever", a stage pill ("Interviewing" on `accSoft`, "Rejected" on `badSoft`), a 40 by 30 px score, "Open posting", a "…" named "More: move to Discover, archive, delete", and Close.
- **Left column.** A card "What autopilot did" with the next step and the 4 segments, each with its name and line, such as "Dec 8, 7:04" or "1 of 2 said yes".
- A proof card "Sent and confirmed" with a 148 by 92 px thumbnail "Confirmation page, 9:40", 2 lines, "Open the mail" and "See the form it sent".
- "What was sent", 1 row per document with a doc icon, its name, a line and "Read it". "Read it" and "Write it again" are quiet, because "Review and send" is the primary button of the application.
- "Your notes", "Saved 8:05", and a text area.
- **Right column.** "History", "12 events", "Newest first". A row has a dot, a title, a quoted line, a chip for who did it ("Autopilot", "Casey", "You", "Your mail", "LinkedIn"), the time and the cost ("Free" or a dollar figure). A total closes it: "$0.13 and 11 minutes of autopilot, with no click from you."

An application the candidate logged (`AppDetailManual`) reads "Tideline Systems · Remote India · you logged it on Nov 28", shows `–` for the score with the tooltip "Not scored. There is no posting on file", "You logged this one" for the step card, lists "The files you sent" with "Open", and ends with "No cost. Autopilot never ran on it."

**Documents.** "Read it" opens a dialog named "Documents": an avatar, "Resume for Lumen Health" and its line, Close, and a segmented "Tailored resume" or "Cover letter".

- A sent line reads "Sent to Lumen Health on Dec 8 at 9:40, as Asha Raman Resume.pdf.", "Nothing sent yet.", "Nothing sent. The fact check held this resume back." or "Oakridge's Workday form had no cover letter field."
- The actions are "Edit", "Export PDF" and "Write it again". While writing, or after a failure, they are "Edit" and "Write it again" (primary).
- The left column is "Your master resume", "Read-only · version 7". The right column is "Tailored for this job", "Being written", or "The resume it wrote, held back", with the legend "Added", "Moved up" and "Left out".
- Under them come "What it changed, and why", "Checked in code before it was sent" with its checks, and "Edit changes the document autopilot sends next."
- No cover letter shows Casey, "No cover letter" and "Write one anyway" (`AppDocsDark`).
- Writing shows "Writing it now", "Started 40 seconds ago on Sonnet 5.5." and "Stop" (`AppDocsWriting`).
- A failed fact check shows the alert "The fact check stopped this resume", `It wrote "led a team of 8". Your master resume says you mentored 2 engineers.` and "Nothing went to Northwind Robotics. It rewrote the resume 3 times.", with "Write it again" and "Open your master resume" (`AppDocsFailed`).

**Built today.** A card shows the job's score and 1 pill in place of the 4 segments: "Writing the resume", "Resume ready" or "No resume". The dialog is named "Tailored resume" and has no cover letter tab ([step 7 section 5.6][s7-built]). The tooltips of "Write it", and of "Try again" after a writing that failed, say "1 to 3 AI calls." and what each call likely costs ([section 4.2][s-onb]). These parts differ from the boards (Decisions taken by the agent):

- The left column is the resume, drawn as the PDF draws it. The right column lists what changed from My resume under "Not in My resume", "Moved up", "Shortened or in a new order" and "Left out", then the model's reasons, the model and the cost. The user's own resume is not beside it, because a list of the changes is shorter to check.
- "Edit" opens the text in markdown with "Save" and "Cancel". The words stay when a save fails or the dialog closes.
- A resume that was held back is not shown. The dialog lists what the check found, and "Try again" sends the same request.

**Built today, the pictures of the form.** Under what became of a run stands "Show the pictures", when the run took one. It opens the folder of that run alone ([step 11 section 5.4][s11-5.4]). The app shows no path, because a path is no help to the candidate (the manager, 2027-01-01).

**Built today, what an application needs.** The core reads the newest try to send a form and answers with 1 state, which nothing stores ([step 11 section 5.5][s11-5.5]). The board, the sidebar and the history show the same words for it. A card that waits for the candidate stands first in its column, and the header counts them, such as "6 in progress · Needs you: 5".

| The badge | What moves it on | When |
|---|---|---|
| "It asks you something" | "Questions to answer: 8" | The form asked what only the candidate knows, or it refused an answer. The last answer sends the form ([section 8.5][s-flow-question]) |
| "All answered, not sent yet" | "Send it now". It asks no second question, but it opens "Review and send" when the resume is old | Every question has an answer, and the app did not go on by itself: the resume was not ready or is old, or the candidate finishes the form themselves |
| "Stopped at a CAPTCHA", "It wants an email code", "It wants an account", "It wants another file" | "Finish it yourself" opens the form in the candidate's browser. "I sent it myself" moves the card to Applied | The page wants what the app does not do yet |
| "Stopped at a CAPTCHA", "It wants an email code", "Press Submit yourself", while the run waits with the page open | No action on the card. The opened application has the field for the code and "Open live view" | The run goes on once the candidate typed the code, or took the page and handed it back. The press is theirs when they may have sent the form ([R11.16][R11.16]) |
| "The posting closed" | "Remove" | The form or the job board says so, and nothing was sent |
| "Was it sent?" | "Tell the app" | The form may have gone out, and the app could not read what became of it |
| What the form waits for, such as "The AI provider got too many requests at once." | No action. The header counts it only when the wait needs the candidate, such as after a refused key | A model call of the form waits |
| "Not sent" | "Try again" opens "Review and send" | The form refused, or the run failed or was cut off |
| "No resume" | "Write it" | The writing of the resume failed |
| "Stopped", in grey, not counted | "Try again" | The candidate stopped it |
| "Test run ended", in grey, not counted | "Review and send" | A test run ended before Submit ([R11.46][R11.46]) |

These parts differ from the boards (Decisions taken by the agent):

- The badge does not say "Casey asked", because the application asks its questions itself. The footer names the action. "Open live view" stands in the window of the card, beside "Stop".
- "Resume ready" shows only while the form needs nothing, because a card that is stopped must not look ready.
- The top of the history holds the state and its action. "Questions to answer" and "Tell the app" go to the first control that takes the answer. Each try to send stands in the history with its reason and the page's own words. So does each reply to a referral ask, such as "Mira K. said yes to a referral" with "They replied:" and its first line, as `AppDetail` draws it. A reply that says neither yes nor no reads "Mira K. wrote back about a referral" ([R12.23][R12.23]).

### 4.6 The live view and the Queue

A row of the sidebar opens a split view in the main area. Its steps stand on one side, and its browser on the other. The live view is that browser: it streams the form the app is filling. The Queue lists every job autopilot will work. Accounts and codes lists the site accounts the app made and the mail it read.

Boards: `Thread`, `ThreadNeeds`, `ThreadControl`, `ThreadReferral`, `ThreadSettled`, `ThreadScan`, `ThreadLight` and `ThreadNarrow` ([canvas of 2027-01-01][canvas-rows]), which replace the `Live` boards, and `Queue`, `QueueDark`, `QueueOpen`, `QueueEmpty`, `QueueLoading`, `QueueError`, `Accounts`, `AccountsDark`, `AccountsReveal`, `AccountsEmpty`, `AccountsError`.

**Windows.** What the left column opens stands in the main area, and never in a window over the app. That also holds for every page of a browser: a form, LinkedIn, a sign-in page and the job scan. A card on a page, such as a queued one in Applications, keeps its window, and its "Open live view" opens the split view of its row (Decision, maintainer, 2027-01-01).

**The sidebar on a row.** No nav item is selected. The open row is the selected item, with `rowSel`, and the group that holds it is open. The split view has no back link (Decision, maintainer, 2026-12-17, the screen review, round 3). "Close" goes back to the screen before it.

**Header** (64 px). A 36 px avatar, the title of the job (18 px, 800), and the company with its place (12.5 px). Then come these controls, each 34 px tall:

| Control | When | Its hint |
|---|---|---|
| "Stop this application" | While a run of this application waits or works. Not after the app's press on Submit | "Close the form and leave it unsent". Once another press may have sent the form, "Close the form. It may have gone out." |
| The stage | Always. It changes the stage | |
| "Open the posting" | When the posting has an address | Its name |
| "Mark as settled", or on a settled row "Move back to Working", or "Move back to Needs you" when it needs the candidate | Always ([R8.23][R8.23]) | Its name |
| "More" | Always. It holds "Open the application", which opens the window of the card, and "Archive", "Bring back" or "Remove" | Its name |
| "Close" | Always | Its name |

**The steps** (372 px, 320 px at 1024). The list shows only what the app knows. A page of the form joins it once it opens, so it never says "page 4 of 5". The core gives the steps of the run ([11-applier.md section 5.5][s11-5.5]), and the history and the mails of the application give the rest.

| A step | Its dot (20 px) | Its title (13.5 px) | At its end |
|---|---|---|---|
| Done | A `goodInk` check on `goodSoft` | 600 | Its time (11.5 px, `mute`), or its day when it is older than today |
| Now | A 2 px ring and a dot in `blue`, which pulses | 700 | "Now" |
| It waits for the candidate | A 2 px ring and a dot in `active`, which pulses | 700 | Its time |
| To come | A 2 px ring in `ring` | 500, `ink3` | |
| The run stopped there | An `ink2` cross on `fill` | 600 | Its time |
| The run could not go on there | A `warnInk` cross on `warnSoft` | 600 | Its time |
| The run ended there, and waits for the candidate or a mail | A 2 px ring in `active` | 600 | Its time |

- **What the app does now.** Under the step that runs stands 1 line (13 px), such as "Writing the answer to: Why do you want to work here?" or "Typing the answer to: Email". A light moves over its words, and it stands still with reduced motion. The line changes with the question, and never with a keystroke. While the candidate has control it reads "Paused while you have control".
- **1 current step.** While the run asks the candidate for something, the step that asks is the only current one, and the page before it is done. Once the candidate hands the page back after a press of theirs, the page is the current step again. Its line is "The app checks if the form went out.", and then "The app fills the form."
- **What is to come.** "Press Submit" stands at the end, or "Stop before Submit" in a test run. A dotted line leads to it, because nobody knows yet how many pages come before it (director, 2027-01-01). Only while the step above asks questions is the line solid, as the board `ThreadNeeds` draws it.
- **The answers.** "See them" on a page that is done opens its questions and answers in a card. Once the run ended, its pages are 1 step, such as "Answers in the form: 21". A run that stopped to ask had put none of the answers of that page in the form yet, so they are a step of their own, such as "Answers ready: 14". If a run ended on a page with no answer in it, the step is "Page 1".
- **How a run ended.** The step that an ended run was at keeps the state that the core gives it, and never a check ([11-applier.md section 5.5][s11-5.5]). The next step says it in words, such as "Not sent" with the reason and "Try again". When the end of the app cut the form off, the reason is "The app closed before it pressed submit." If both have the same words, such as "Stopped at a CAPTCHA", only the next step shows.
- **A form that no press of the app sent.** If the candidate, the last "Continue" or a mailed code sent the form, the step is "The form went out".
- **The receipt.** "Found the receipt" is a step only when the app found it. So is each mail of the employer about an interview, a test, a rejection or an offer. Under it stands the subject of the mail, and the last day of a test, because a press on the row counts as a look at the mail.
- **Settled.** The last step of a settled row, below the steps to come. At its end stands the day of the mark, or the day on which its 7 days ended.
- **A resume that waits.** "Writing the resume" has the reason under it, such as "Your credits at the AI provider ran out.", when its model call waits.
- **A CAPTCHA.** "Stopped at a CAPTCHA" has "Take control" and the line "The app could not pass this one. Solve it here and hand back. Nothing has been sent." After a press on Submit that nothing settled yet, the line is "The app can't tell if the application went out."
- **A press that is theirs.** If the candidate may have sent the form, and the page still shows it, the app does not press Submit ([R11.16][R11.16]). "Press Submit yourself" has the line "The form may have gone out. Press Submit if it has not." Its buttons are "Take control", and "It was not sent" with the hint "The app then presses Submit". While they have control the line stays, both buttons go away, and "Hand back" stands above the page.
- **A code.** While a form waits for a mailed code that the app does not find in a mailbox, the card of `CaseyCode` ([section 4.8][s-casey]) stands in the step, so the candidate can type the code there. It goes away while they have control.
- **Behind another form.** "Open the form" has the line "Queued for autopilot. Autopilot fills 1 form at a time."
- **The questions.** "Only you know these: 2" holds a card (radius 12, 12 px) with each open question of the form and 1 button, "Save and continue" (36 px, `acc`). Its hint reads "Every later form gets these answers too". A question with 2 or 3 short options shows them as buttons (34 px), such as "Yes" and "No". One with more shows a menu, one that takes several shows boxes to tick, and any other shows a field (36 px) that grows with its text. An answer that the form did not take stands in its field, under the words of the form. The app keeps what the candidate types as they type it. So half an answer still stands there after another row, another screen or a quit, and in the card of the application too. It goes in no form before "Save and continue". After the last answer the app fills and sends the form. A line says so when the answers also send the application to another company.
- **Was it sent?** When the app can't tell if a form went out, the step asks it with 2 buttons, "Yes, they have it" and "No, it did not arrive".
- **The resume.** "Read it" stands on the newest step that wrote or changed the resume. It shows the resume in place of the page, with "Back to the page" beside its title. The app goes on meanwhile.
- **A pause.** "Pause here" (22 px) shows on the coming "Press Submit" while the pointer or the keyboard focus is on that step. Its hint reads "The app stops before this step and waits for you". Once pressed, the step says so in a line, with "Don't pause", also while the form asks its questions and after a quit. At the press the app gives the page to the candidate ([R9.17][R9.17]), and the row moves to Needs you with the line "Ready for Submit". The step then reads "The form is full. Check it, and the app presses Submit when you say so." with the button "Press Submit". If the page closed while the candidate had it, the next run stops there too, and the step reads "You had the page when it closed. Check it, then press Submit." If the candidate presses Submit in the page themselves, that step goes away, and "Hand back" stands above the page until the page says that the employer has the form. A pause outlasts a visit to another screen. When it begins, its step takes the keyboard focus if the focused button went away, so that no key presses Submit.
- **Anything else the application needs** is a step with the words of its card ([section 4.5][s-apps]). Its button acts in the step, and opens no window over the app (director, 2027-01-02). The list scrolls until all of what it opens shows, or its end with the buttons where it is higher than the list:
  - "Review and send" and "Try again" show in the step what the dialog "Send this application?" shows ([section 8.3][s-flow-now]), with "Cancel" and "Send to Tideline". So does "Send it now" when the resume is old.
  - "Send it now", "Remove" and "Finish it yourself" act at once. "I sent it myself" stands beside "Finish it yourself", and moves the card to Applied.
  - "Write it", and "Write it again" for an old resume, ask in the step what the version should do differently, with what the candidate asked for before. If the last writing failed, the reason stands over it.
  - A form that the app must not open again has the reason in place of the button.

**Under the steps** stand 2 parts that do not scroll:

- "Your notes" (30 px, a chevron) opens the notes of the application. The app saves them as the candidate types.
- The field for Casey (46 px, radius 14) has Casey (wink, 26 px) at its start and "Send to Casey" (34 px, radius 10) at its end. It reads "Ask Casey about these questions" while the form asks something. While the app fills the form, it reads "Tell Casey what to change", because Casey can put another answer in a field ([R11.48][R11.48]). At any other time it reads "Ask Casey about this application". In the narrow window these words have 12 px, so all of them show. Half a message stays in the field of its own row while the candidate looks at another one. The message goes to the chat about this job, and Casey's window opens on it. A message that did not go stays in the field. A press on Casey opens his window with no message.

**The live view** takes the rest of the width, with a padding of 14 and 16 px.

- The bar above the page (36 px, radius 10) holds the lock, the address, and "Live" in `blueInk` with a dot that pulses. "Live" goes away while the run waits for the candidate. "Take control" stands beside it once the form can take input. Its hint reads "Type into the page yourself. Autopilot waits."
- The page is named "The page the app is working on". It has a radius of 12 and, while the app works on it, a ring of 3 px in `blue` with a glow of 26 px in `blueGlow`. The ring pulses, and it stands still with reduced motion. There is no ring while the run waits for the candidate, as on its avatar.
- While the app works on the page, it takes no click, no wheel, no key and no paste of the candidate (director, 2027-01-02: "you have to interrupt to make any changes. Otherwise, it's locked"). While the pointer is over it, a pill in the corner of the page says why: "Take control to change something". A page that the candidate can't take, such as a job board, shows no pill.
- The picture shows all of the page's own window, and its frame has the shape of that window. So the frame ends where the page ends, and the space under it is empty. Until the first picture the frame takes the whole view.
- While the candidate has control, the ring is off, the bar reads "You are typing", and a pill over the page reads "Your keys and clicks go to this page". The button is "Hand back" in `acc`, with the hint "Give the page back to autopilot".
- A test run keeps its page ([R11.46][R11.46]). If the candidate presses "Take control", the button goes away, and a line under the bar reads "This is a test run. You can't take control, because a click of yours could send the application."
- With no page open, it shows the last picture of the form, with "Picture of the page, 9:42 AM" in the bar. An application with no such picture shows its tailored resume. One with neither shows Casey (calm, 96 px) and "Nothing to show."
- A page that nobody watches streams no pictures ([R9.4][R9.4]).

These parts differ from the boards, or are not built yet (Decisions taken by the agent):

- "Stop this application" is not on the boards. It stands in the header, because the candidate can stop a run at any time.
- The app leaves out the moments when the candidate took control and gave it back, because neither changes what the form holds.
- A row shows no bubble of Casey, because his field stands under the steps ([section 4.8][s-casey]).
- The row of LinkedIn is not built yet.

**The job scan** opens the same split view ([R5.41][R5.41]). The candidate watches it and controls nothing. It differs in these parts:

- The header has the search icon on its avatar, "Job scan", "New jobs so far: 12" and "Close", which leads to Discover. After the scan the line reads "New jobs: 12".
- "Company job boards" is the first step. It holds every source that the app reads with no browser. While the app reads them, the line says "38 of 356 sources". A card under it has each kind of board with its new jobs, such as "Greenhouse" and "New: 6", the most first.
- Each job board in Chrome is a step, such as "Indeed". If 2 of them have 1 name, the country follows, such as "Indeed, Germany". The app reads several at once, so more than 1 step can read "Now". The page on the right is the first of them that has loaded its results. Until one has, the live view shows the placeholder of a page that opens.
- Under a board that the app reads stands "Reading the AI Engineer results", or "Reading the job: Data Engineer" while the app opens the jobs that it found. Under a board that is done stands "New: 5", if it had new jobs.
- A board that the app could not read to its end has the cross of a step that failed, named "Not fully read". Under it stand the new jobs that it gave, such as "New: 27", and the reason. If some company boards failed, their step says how many, in the words of Discover.
- A scan that ends early keeps the boards that it read. The last step reads "The scan ended early", with the reason, and the boards to come go away.
- With no board open in Chrome, the live view says "Company job boards need no browser." while the app reads those alone.
- There is no "Take control", no notes and no "More". The field for Casey reads "Tell Casey what to look for", and a message starts a new chat.
- The board has a last step "Score the new jobs". The app leaves it out, because no scan starts a paid call ([R6.26][R6.26]). The candidate starts the scoring in Discover.

**The Queue.** The autopilot card opens it. A back link "Applications" (named "Back to Applications"), the title "Queue", and "5 jobs. Autopilot fills 1 form at a time." A pill reads "Autopilot on" (`good`) or "Autopilot stopped" (warn), beside "Pause autopilot".

- Sections: "Now", "Queue", "Waiting for referral replies" and "Casey asked", each with its count.
- A row has a chevron ("Show the steps" or "Hide the steps"), an avatar, the title, a line such as "Halcyon Labs · Filling the form, page 4 of 5", and a time such as "2m 32s", "starts 12:00" or "applies 11:00".
- Its buttons are "Apply next" (tooltip "Move this job to the top of the queue"), "Move up", "Move down", "Watch" (primary) or "Solve it", and an x named "Take this job out of the queue" or "Stop this application and leave it unsent".
- An open row (`QueueOpen`) lists 4 steps, each marked done, running, waiting or skipped: "Tailor the resume", "Ask 3 people at Lumen Health", "Wait up to 2 days for a reply", "Fill and submit the form".
- Empty shows Casey, "Nothing in the queue. The next scan runs at 11:00." and "Find jobs". Loading shows 4 skeleton rows.
- An error reads "Chrome quit at 9:44, so nothing is typing." with "Start Chrome", and the line becomes "5 jobs, none running until Chrome starts."

A job in the Queue reads "Queued for autopilot", and the job being worked reads "Autopilot is on it" (Decision, maintainer, 2026-12-20, the screen review, round 5).

**Accounts and codes.** A back link "Applications", the title "Accounts and codes", "2 accounts. 6 messages read." and "Settings, Applying".

- "Site accounts", "2 accounts", is a table: "Site", "Email", "Password", "State", "Made", "Last used". A site row names its host and its family, such as "Workday, 1 account for each employer". The password shows dots with "Reveal" or "Hide", "Copy", and "Hidden again in 20 seconds." The state is "Active", or "Not verified" with why.
- Its foot reads "2 accounts for 5 applications. Greenhouse, Lever and Ashby took the form with no account. Each password sits in your Mac keychain, never in the app database." Empty reads "No account yet. The app makes one when a form demands it."
- "From your job-search mailbox", "6 messages, newest first", with the address, is a table: "When", "From", "Subject", "What it was" (chips "Code", "Interview", "Rejection", "Receipt", "Link") and "What the app did with it". Empty reads "Nothing read yet." and "The app checks every 10 minutes once your mailbox is connected."
- An error reads "Nothing read since 6:40." and "Sign in to Gmail and the app reads what it missed. Applications that need no code keep going out.", under the banner "**Gmail signed you out at 6:40.** The account it made at 9:07 is still unverified."
- The footer reads "The app reads only mail from job-application systems and keeps no message text. A code or a link goes once it is used, or after 7 days."

### 4.7 Referrals

Referrals lists the people the app found at each company and every referral ask. Boards: `Ref`, `RefDark`, `RefAsks`, `RefAsksDark`, `RefAsk`, `RefAskDark`, `RefAskPending`, `RefWait`, `RefQuota`, `RefEmpty`, `RefEmptyDark`, `RefLoading`, `RefLoadingDark`, `RefSignedOut`, `RefSignedOutDark`, `RefOff`, `RefRestricted`, `RefRestrictedDark`, `RefNarrow`, `RefCasey`.

1. **Header.** "Referrals" and "10 people at 4 companies · 3 asks go out today · 1 reply waiting on you", or "nobody yet" or "3 asks paused". With no account it says nothing, because the screen below says so. The buttons are "Read replies" (refresh) and a "…" named "More: archived people, people you never want asked".
2. **Account strip.** The people icon, "Asha Raman on LinkedIn" and "Free account · replies read 2 hours ago". Signed out, it reads "LinkedIn signed you out" and "Free account · last read 6:12". Restricted, it reads "LinkedIn paused until Dec 20, 21:40" and "Free account · invitations limited". Once that time has passed and the app has not read LinkedIn yet, it reads "LinkedIn paused until the app can read it".
3. **3 meters,** each a label, "2 left" or "none left", a bar, and a line. The bar is `good` under 67%, `active` from 67%, and `bad` at 100%. The meters are "Invite notes" ("2 of 3 this month · resets Jan 1"), "Invites" ("6 of 13 today · 21 of 50 this week") and "Messages" ("4 of 17 today · 31 of 83 this week"). A link reads "Where these limits come from".
4. **Tabs,** a segmented control named "Referrals view": "People" and "Asks".
5. **Filter row.** "Search people" (named "Search people by name or role"), a "Company" select ("All 4" and each company), and a "State" select ("Any", "Waiting on you", "Waiting on them", "Finished").

With no invite notes left (`RefQuota`), an info line reads "No invite notes left until Jan 1. A free account gets 3 a month. Until Jan 1 every invite goes bare and the ask follows the accept."

**People.** 1 group per job: an avatar, the title, "Northwind Robotics · Bengaluru · Queued, tailoring the resume", the score badge, and a wait pill such as "Applies Dec 17 at 10:05, 2 days after the first ask" with "Apply now". A table follows: "Person", "Years there", "How you connect", "Why the app picked them", and "The ask" (a chip, the next step, and "Read the note"). The group ends with "+ Find 10 more people at Northwind Robotics". The button is disabled while the site takes no work or no people search, and the time of the next search stands beside it.

**The company question,** which no board draws ([R12.13][R12.13]). If LinkedIn lists 2 or more companies that an employer can be, a card takes the place of "+ Find 10 more people". It reads "Which company is Kelpie Pay on LinkedIn?" and "The app looks for people only at the company you pick. It keeps your answer for every job at Kelpie Pay." Under them stand 1 button per company with its trade and its city, and "None of these". The header and the sidebar count an open question with the replies that wait on the candidate, 1 time per employer.

**The wait popover** (`RefWait`). "The 2-day wait", "The resume and the cover letter are written during the wait. A reply ends it early, as Arun M.'s did at 9:50." and "Apply now sends the application at once. Nothing sent can be taken back.", with the tooltip "The form goes to the employer". The buttons are "Apply now", "Change the wait in Settings, Referrals" and "Keep waiting", in this order.

| Ask chip | Colours |
|---|---|
| "Found", "No reply yet", "Declined" | `ink2` on `fill` |
| "Invite queued", "Replied, needs you", "Not confirmed" | `warnInk` on `warnSoft` |
| "Invite sent", "Message sent" | `accText` on `accSoft` |
| "Accepted", "Referred" | `goodInk` on `goodSoft` |
| "Paused" | `bad` on `badSoft` |

**Asks.** A table: "Person and job", "State" (a chip and when), "What went out" (with "Read the note"), and "Next step" (with its time and "Stop this ask").

**The ask dialog,** named "Referral ask" (`RefAsk`), opens with an avatar, the name, "Backend Engineer, payments · Lumen Health · 6 years there · 2nd degree", the chip, "Open on LinkedIn" and Close. "The exact words that went out" lists each message card with its title, a line, the text and a note. "What happened, oldest first" lists the history with dots.

| Card | Line | Note |
|---|---|---|
| "Invite note" | "Dec 8, 8:12 · 161 of 200 characters" | "The last of your 3 notes for December. Every fact in it is on your master resume." |
| "More detail, after she accepted" | "Dec 8, 9:12 · 207 characters, no limit after an accept" | "The opener comes from a pool. No other profile was read to write it." |
| "Invite, with no note" (`RefAskPending`), whose text reads "No note. All 3 for December had gone out by Dec 8." | "Dec 8, 8:14 · read back on the Sent list at 8:15" | "The ask goes out as a message the moment Jonas accepts, with no 200-character limit." |

The foot box reads "Nothing is left to do here" (`good`). For a pending invite (`RefAskPending`), it reads "Taking it back is yours to do, in LinkedIn" (warn, undo icon) and "Withdraw opens LinkedIn's own Sent page in your Chrome, where you press Withdraw yourself. LinkedIn then blocks a new invite to Jonas for up to 3 weeks." Its buttons are "Withdraw it in LinkedIn" and "Never ask this person again".

**States.**

| State | What it shows |
|---|---|
| Empty | Casey, "Nobody found yet", "Apply with referral on a job starts the first ask." and "Open Discover" |
| Not connected (`RefOff`) | The people icon, "LinkedIn is not connected", "Applications still go out, with no referral and no 2-day wait.", the 2 lists below, the shield risk line, and "Connect LinkedIn" |
| Loading | Skeleton groups |
| Signed out | The banner "**LinkedIn signed you out at 6:12.** It does that when you sign in on another device. Nothing is lost: 3 asks wait, and applications still go out after their 2-day wait." with "Sign in to LinkedIn" and "Show details". A paused row reads "Paused since 6:12. It goes out about 20 minutes after you sign in again." |
| Restricted | The banner (`bad`, shield) "**LinkedIn limited invitations on your account on Dec 13 at 21:40.** Every LinkedIn action is paused until Dec 20 at 21:40, the week LinkedIn named. After it the daily invite cap is 10, not 13. Applications keep going out." with "Show details" |
| Narrow | The 64 px sidebar ([section 4.1][s-side]) |

**Built today, where the screen differs from its boards:**

- "Years there" reads "Not known". LinkedIn shows the years only on a person's own page, and the app opens no page to look at a person.
- Each time is a clock time, such as "replies read 10:09 AM", in place of "2 hours ago". It stays true while the screen stands open.
- The meter "Invite notes" names the day the next note is free in place of "resets Jan 1". The limit counts the last 31 days.
- The wait popover names only the resume, because the app writes no cover letter yet. Its title and `RefOff` name the wait that the candidate chose: "The 24-hour wait", "The 3-day wait", or "No wait".
- A job's stage is "Seeking referral" from the press on, as [section 8.4][s-apply-referral] says, so no job reads "Queued" while it waits. After the stage stands what its card on Applications says of the work, such as "Seeking referral · Writing the resume" and "Seeking referral · Applying…". `Ref` reads "Queued, tailoring the resume" and "Seeking referral, form running". 1 piece of work has the same words on both screens.
- An invite note that took the last one reads "The last note for the month, 3 of 3. Every fact in it is on your resume." An invite that found none reads "No note. 3 of 3 for the month had gone out by Dec 8." The boards name December, but the limit counts the last 31 days. "3 of 3" also reads well for a limit of 1. The app calls the resume "My resume" and never "master resume".
- A bare invite reads "The ask goes out as a message once Jonas B. accepts, with no 200-character limit." The board says "the moment Jonas accepts", but the app reads who accepted every 6 hours. The app writes whole names, because it can't tell the first name of "G Arun Kumar".
- The chip of a person reads the same on their row and in their ask. For Jonas B., `Ref` says "No reply yet" and `RefAskPending` says "Invite sent". The app says "Invite sent" while the application waits, and "No reply yet" once the wait has ended.
- The history of an ask has 1 line for each thing that happened. The line of an invite also names when the app read it back, so the card above it does not repeat that. What the app does next stands on the person's row, so the history has no "No accept in 7 days".
- "Withdraw opens LinkedIn's own Sent page in your browser", because the button opens the candidate's default browser.
- While the screen loads, it shows no account strip. The account comes in the same answer as the people.
- The card of a message after the accept is named "More detail, after they accepted". The app knows nobody's pronouns.
- "Where these limits come from" opens Settings, Referrals.
- "Read replies" is off while the account is signed out, paused or waits for a check.
- The banner stands on every screen. On Referrals it has no "Show details", because "Show details" opens Referrals.
- The inbox has no row for a referral ask yet. The sidebar's "Referrals" counts what needs the candidate.
- `RefCasey` shows a rule for 1 job, "5 years or more", and a card "Referral ask, queued for 10:05" with "Stop" in Casey's chat. Neither is built. The app knows nobody's years, for the reason above, and "Stop this ask" stands on Referrals.

`RefOff`'s 2 lists, each line with a check or an x:

| "What the app does with it" | "What it never does" |
|---|---|
| "Finds 1 or 2 people at each company you apply to, such as engineers on the team." | "Posts, likes or comments." |
| "Sends each an invite with the referral ask in its note. With no note left, the ask follows the accept." | "Messages anyone about anything but a referral for a job you are applying to." |
| "Waits up to 2 days for a reply before it applies, then applies anyway." | "Sends your LinkedIn sign-in anywhere. It stays on this computer." |

`RefCasey` draws Casey over Referrals, saving a referral rule. Its footer line reads "Casey sends invites and referral messages on autopilot. Change it in Settings, Referrals."

### 4.8 Casey

Casey floats at the bottom right of every screen, the live view included. Docking it beside the live view is a v0.1.1 question for testers (Decision, maintainer, 2026-12-14, the screen review). Boards: `Shell`, `CaseyJob`, `CaseyOlder`, `Casey`, `CaseyDark`, `CaseyBig`, `CaseyBigDark`, `CaseyChats`, `CaseyChatsDark`, `CaseyJobChat`, `CaseyJobChatDark`, `CaseyNew`, `CaseyNewDark`, `CaseyRule`, `CaseyRuleDark`, `CaseyAuto`, `CaseyAutoDark`, `CaseyModel`, `CaseyModelDark`, `CaseyWorking`, `CaseyWorkingDark`, `CaseyNeeds`, `CaseyNeedsDark`, `CaseyFailed`, `CaseyFailedDark`, `CaseyNoModel`, `CaseyNoModelDark`, `CaseyLoading`, `CaseyLoadingDark`, `CaseyNarrow`, `CaseyLimit`, `CaseyCode`, `CaseyNotice`, `CaseyNudge`, `CaseyNudgeDark`, `CaseyNudgeFit`, `CaseyNudgeNew`, `CaseyStopped`, `CaseyStoppedDark`, `CaseyStoppedWork`, `CaseyStoppedWorkDark`, `CaseyHelp`, `Tour`, `TourFirst1` to `TourFirst5`, `TourApply4`, `TourApply5`, `CaseyFaces`.

**The bubble.** A 64 px circle, 22 px from the right and the bottom, `accSoft`, with the shadow `0 8px 24px rgba(22,122,144,.28), 0 0 0 3px` in `bg`. Casey (wink, 46 px) sits inside. A badge of at least 20 px counts the unread chats, named "2 unread Casey chats" or "1 unread Casey chat" ([R13.16][R13.16]).

A page that scrolls under the bubble ends with 98 px of space: the bubble's 22 px and 64 px, and 12 px more. So the last row of each page scrolls clear of the bubble. The board `Shell` ends the job's page with 48 px, and there the bubble covers the end of a long last line (Decision taken by the agent). A row of the sidebar shows no bubble, because Casey's field stands under its steps ([section 4.6][s-live]).

**The nudge** ([13-chat-agent.md section 5.4][s13-ui]). A note beside the bubble tells 1 piece of news, and a press opens what it is about. While the window is open, the note does not show. Boards: [`CaseyNudge`][casey-nudge], [`CaseyNudgeFit`][casey-nudge-fit] and [`CaseyNudgeNew`][casey-nudge-new].

- **The note** is 272 px wide and stands 14 px from the bubble, on `win` with `winSh`. Its lower edge is level with the bubble's. Its radius is 18 px, and 6 px at the lower corner beside Casey.
- **The words** are in 13.5 px, 600. A second line says what a press opens, in `accText`, 12.5 px, 700.
- **The x** is named "Hide this message" and closes the note.

| News | Words | Second line | A press opens |
|---|---|---|---|
| A reply | "Halcyon Labs replied to your application." | "Open the application" | Applications, with that application open |
| A great fit | "AI Engineer at Halcyon Labs is a great fit. Its score is 91." | "Open the job" | Discover, with that job open |
| New jobs, after the first scan | "New jobs since yesterday: 12" | "Show the new jobs" | Discover, the tab "New" |

**The panel.** A dialog named "Casey", 12 px from the top, the right and the bottom, radius 22, `win`, `winSh`. It is 452 px wide with the face rail, 600 px with the chat list, and 916 px expanded. At 1024 px the panel stays at 452 px and has no expand button.

| Part | What it holds |
|---|---|
| Face rail (68 px, `listBg`) | "New chat" (a 40 px plus button, radius 12), 1 face per chat (40 px) named by its chat and state, such as "Today, working", "Referral asks, 1 unread", "Forward Deployed Engineer at Northwind Robotics, open", "Resume edits" for an idle chat, or "Berlin search, Dec 11" for an older one, then "Show older" over 2 lines (named "Show older conversations", with the count), the older faces (36 px, opacity 0.75) when shown, and "Help and tours" (help icon) at the bottom. Loading shows 4 skeleton faces |
| Chat list (216 px, `listBg`, in the 600 px panel) | "Chats", a "…" named "More: rename, delete", a collapse button named "Collapse the chat list" with the tooltip "Collapse the list" (sidebar icon), and "New chat". A row has the face, the title, the time, a line, a tag chip ("Working" with refresh on `accSoft`, or "This job" with briefcase on `fill`), and a thumbnail when the chat made something, such as "Resume edits". "Show older conversations 3" folds the older rows, closed until opened |
| Header | A 34 px face, the title (15 px, 800), a line with a 7 px dot, "Expand Casey" (expand) or "Shrink Casey back to the side" (minus), and "Minimize Casey" (minus), each 32 px |
| Messages | The candidate's bubble (`mine`, white text, radius 18, 6, 18, 18), Casey's text (`bubble`, radius 6, 18, 18, 18), 13.5 px. They stand 8 px apart. The last one ends 10 px above the composer, as [`CaseyStopped`][casey-stopped] draws it |
| Footer | "Casey sees: Discover, Forward Deployed Engineer at Northwind Robotics" (eye icon), the composer, and the footer line |

A chat about 1 job (`CaseyJob`, `CaseyJobChat`) opens from "Ask Casey". Its header reads "Forward Deployed Engineer" and "Northwind Robotics · a chat about this job". Casey opens it with "This chat is about Forward Deployed Engineer at Northwind Robotics. Ask me for a plan, or for something of your own." and offers the chips "Plan this application", "Who can refer me?" and "Is the pay fair?".

The Help chat's header reads "Help" and "Tours and how-to".

| Header line | When |
|---|---|
| "Casey · working on 1 thing" | Work runs |
| "Casey · nothing running" | Idle |
| "Casey · working for 6s" | A turn runs |
| "Casey · 1 rule saved at 10:12" | After a rule |
| "Casey · waiting for you" (`active` dot) | A question waits |
| "Casey · waiting for a code" | A code waits |
| "Casey · paused, the spend limit is reached" | A spend limit stopped the work |
| "Casey · stopped, the key was refused" (`bad` dot) | The key failed |
| "Casey · no model set" | No provider |
| "Casey · opening the chat" | Loading |

**Blocks in a chat.**

- **Work log.** A fold that reads "Worked for 41s · 6 actions", or "Working for 6s · 3 actions" with the live last step in `accText`. Each step is 1 line with an icon.
- **Action card** (radius 14). A 30 px icon tile, a kicker (12 px), such as "Added to your facts", "Queued, 10:02", "Application started, 10:02", "Setting changed, Scoring", "Job board turned off, 10:20", "Rule saved, 10:12", "Referral ask queued for 10:05" or "Application stopped, 10:12". A kicker too long for 1 line keeps its time in 1 piece. Then the title (13.5 px, 600), a line, and "Undo" (undo icon), "Stop" or "Apply anyway". A card with "Stop" or "Apply anyway" carries its line: "Nothing is sent for 2 days, while it waits for a referral reply." (application started), "Sent from your own LinkedIn account. Stop takes both out of the queue." (referral ask queued) and "Apply anyway starts the form again and leaves the rule in place." (application stopped). A value that ends with a full stop, such as "Acme Inc.", gets no second one.
- **Plan card.** "Here is my plan", "1 of 4 done", 1 row per step (done, running or to do) with its right-hand text. The foot reads "About $0.06 in all, at Sonnet 5.5 prices. Nothing leaves your machine until step 2." with "Stop". The plan runs at once, with no Start button ([R13.5][R13.5]).
- **Rules card** (`CaseyRule`). A gear, "Where this lives", "Settings, Applying, Your rules", each rule with "Edit" and "Remove", and "Change or remove either one here or in Settings."
- **Notice card** (`CaseyNotice`). Its fields are these:
  - "Serving notice now?", Yes or No.
  - "Last working day", a date button, with "56 days from today. Each form gets the days left on its day."
  - "Notice period", in days.
  - "Can you buy it out?", Yes or No.
  - "Earliest start after buyout", in days.
  - "Save", which turns to "Saved".
- **Empty chat** (`CaseyNew`). Casey, "A new chat. Ask me anything about your search." and "I do anything the app's buttons do.", with the chips "Find backend jobs in Bengaluru", "Why did Marlow & Finch score 71?", "Apply to Halcyon Labs now" and "What did this week cost?".
- A note under a working turn reads "Stop ends the turn. Nothing is sent."
- **A turn that the user stopped** ([`CaseyStopped`][casey-stopped], [`CaseyStoppedWork`][casey-stopped-work]). It ends with the line "You stopped Casey." ([13-chat-agent.md section 5.1][s13-loop], item 5). The line has the stop icon (14 px) and is `ink3`, 12.5 px, 600. It stands outside Casey's bubble, because the app says it and not Casey.
  - The work log stays open. The step that Stop cut off has the stop icon and the word "Stopped", such as "Score the 9 jobs · Stopped".
  - In the plan, that step has the stop icon in its ring and reads "Stopped". A step that never began reads "Not started". In any other turn, such a step has no word.

**Alert cards** carry a tone, an icon, a title, a body, buttons and a foot.

| Alert | Title and body | Buttons | Foot |
|---|---|---|---|
| A question (`CaseyNeeds`) | "Your turn", "Brightwave shows an image puzzle I cannot pass. Solve it in the live view and I finish the form from there." | "Open the live view", "Stop this application" | "14 of 15 fields are filled and nothing was sent. Your other 2 runs keep going." |
| Spend limit (`CaseyLimit`) | "Your daily spend limit is reached", "You set $3.00 a day, and today used $3.02. Raise the limit, or the work waits until midnight." | "Raise the limit", "Wait until midnight" | "Scans go on, and new jobs get a keyword score. Scoring with a model, tailoring and applying wait. Nothing in the queue is lost." |
| A code (`CaseyCode`, mail icon) | "Your turn: the code from Workday", "Workday sent a code to the email on your account. Type it below and I finish the form." | "Connect your mailbox" | |
| Key refused (`CaseyFailed`, `bad`) | "Your Anthropic API key was refused", "The key was deleted or turned off at console.anthropic.com. Nothing was charged. Paste a new key, or answer with the Claude Max plan on this Mac." | "Paste a new key", "Use Claude Max instead", "Show details" | "Autopilot paused 3 runs. They go again once a key works." |
| No model (`CaseyNoModel`, spark) | "Casey needs a model to answer", "No provider is set. Pick a model and this chat goes on, with what you typed kept." A note follows the card: "The app found the claude command on this Mac. Signing in takes about a minute." | "Pick a model", "Open Settings, AI providers" | "Jobs still get a keyword score. Scoring with a model, tailoring and applying wait for one." |

**Built today.** 4 alerts are built: a spend limit, a refused key, any other hold of a provider, and no model. These parts differ from the boards, each by its row:

- A spend limit holds the work that Casey queued, such as a run of scores, and never Casey's own answer. So the alert stays in the chat after the turn ended, until that work goes on.
- The alert of a spend limit has no "Wait until midnight", because the work waits without a press. Its line says when the limit resets, and its foot says how much work waits ([R13.20][R13.20], [R13.24][R13.24]).
- The alert of a refused key reads "OpenRouter refused this key.", as Settings does ([R13.21][R13.21]). Its buttons are "Paste a new key" and "Pick a model", which opens the menu of the models ([R13.22][R13.22]). Its title is `bad`, because `ink3` on `badSoft` has a contrast of 4.31 in light, and [R1.18][R1.18] asks for 4.5.
- The alert of a missing model has no foot, because the app gives no keyword score ([R13.24][R13.24]). Its second button is "Open AI models", the name of that section in Settings ([R13.23][R13.23]).
- The times, the counts and "Show older conversations" are `ink3` on `listBg`, where the boards draw `mute` with a contrast of 4.22 ([R1.18][R1.18]).

**The composer** (radius 18) is named "Message Casey". Its placeholder reads "Ask Casey to do something…", "Casey is working. Type to add something.", "Type the answer, or open the live view" or "Type the code from Workday". It holds 2 chips and a 32 px round button.

- The model chip (spark, tooltip "Which model answers in this chat") reads "Sonnet 5.5", "Sonnet 5.5 · API key" with a `bad` ring and dot when the key failed, or "No model" (warn).
- The autonomy chip (shield, tooltip "What Casey may do without asking") reads "Autopilot", "No sending" or "Read only".
- The button is "Send" (up icon, grey and off with no model). While a turn runs it is "Stop Casey".
- The footer line reads "Autopilot submits once every field is filled and read back. Change it in Settings, Applying." With no model, it adds "It waits for a model."

**The autonomy menu** (`CaseyAuto`) is named and titled "What Casey may do without asking". Its radio rows are "Autopilot" ("Everything the app does, submits included."), "No sending" ("Plans, tailors and fills. Sends no invite, message or application, and says so.") and "Read only" ("Reads your data and writes documents. Opens no site."). Its line reads "This changes Casey only. Autopilot keeps its own switches in Settings, Applying and Referrals."

**The model menu** (`CaseyModel`, 356 px, 420 px expanded) is named "Which model answers in this chat". Each provider row has its mark, its name, its state, and a fix button.

| Provider | State | Models or fix |
|---|---|---|
| "Claude · your Max plan, through the claude command" | "Ready · signed in, checked with 1 call" | "Sonnet 5.5" ("Answers in about 3s. What Casey uses."), "Opus 5.5" ("Slower, better on long plans."), "Haiku 5.5" ("Fastest, for short questions.") |
| "An Anthropic API key" | "Key saved · paid per call" | "Sonnet 5.5" ("Paid per call, about $0.01 a turn.") |
| "OpenRouter" | "Key saved · 320 models, paid per call" | "Choose" |
| "A model on this computer" | "Not set up. Nothing leaves your machine with one." | "Set up" |

The menu ends with "Scoring, tailoring and form filling pick their own in Settings, AI providers."

**Help and tours** (`CaseyHelp`). A field "Ask how to do something", then "Tours" and "You click the real buttons on a practice job. Nothing leaves this computer." 6 tours follow: "The app in 2 minutes" (5 steps), "Apply to a job and watch it" (5), "Ask for a referral" (4), "When the app needs you" (4), "Change which jobs you get" (4) and "See what it cost" (3). "Or ask Casey" offers chips, and the line reads `In any chat, "show me how" starts the tour that fits.`

**A tour step** (`Tour`) puts a spotlight (radius 12) on the real control and a `tour` ring 4 px outside it (radius 14), which pulses on a step that waits for a click. A card is named "The app in 2 minutes, step 1 of 5: Your best job is on top".

- The card holds "The app in 2 minutes · 1 of 5", the title, the text, and on a click step the action with the cursor icon.
- Its buttons are "Skip the tour", "Back" from step 2, and "Next", or "Done" on the last step. A read step waits for "Next". A click step waits for the click.
- 1 progress bar per step: `tour` up to this one, `rgba(255,255,255,.18)` after.

| Board | Title |
|---|---|
| `TourFirst1` | "Your best job is on top" |
| `TourFirst2` | "Why it fits" |
| `TourFirst3` | "Apply in 1 click" |
| `TourFirst4` | "Every run shows here" |
| `TourFirst5` | "Find every tour in Help" |
| `TourApply4` | "Watch, or take the wheel" |
| `TourApply5` | "Hand it back" |

### 4.9 Usage

Usage shows what the app's work cost, and sets the spend limits. "Usage" is the selected item in the sidebar's bottom row. Boards: `Usage`, `UsageDark`, `UsageMonth`, `UsageEmpty`, `UsageEmptyDark`, `UsageLoading`, `UsageLoadingDark`, `UsageError`, `UsageErrorDark`, `UsageNarrow`.

1. The title "Usage" and a segmented control named "How to group the spend": "By day", "By week", "By month".
2. The tiles below (2 columns at 1024 px).
3. A column chart.
4. "Where it went, by operation".
5. "Where it went, by provider and model".
6. "What your plans covered".
7. "Your limits".

| Tile | Figure | Line |
|---|---|---|
| "Spend" | "$7.78" | "December 1 to 14. $4.12 of it in the last 7 days." |
| "Model calls" | "1,611" | "1,459 paid, 140 on a plan, 12 with no price." |
| "Runs" | "1,526" | "Every scan, score, document, application and chat turn." |
| "An application cost" | "$0.71" | "Everything counted, over the 11 sent in these 14 days." |

**The chart.** "Spend a day, December 1 to 14", "Spend a week, the last 4 weeks" or "Spend a month, since you set the app up", with "$7.78 in all". The y axis reads "$1.00", "$0.50" and "$0". Columns are `acc`, and today's column is `accSoft`.

A column's tip reads "14: $0.56, so far". The axis line reads "Dollars a day. The last column is today and is still filling." The chart's accessible name states its lowest and highest values.

**By operation.** The columns are "Operation", "Runs", "Calls", "Tokens in", "Out" and "Spend". Rows name the operation and its model: "Score a job" (Haiku 5.5, your key, with "12 calls had no price"), "Fill and submit a form", "Tailor a resume or letter", "Write a referral ask", "Casey answered" ("On your plan"), "Find jobs" ("No model call", $0.00) and "Clean up old data". The footer row is "All operations".

**By provider and model.** The columns are "Provider and model", "Calls", "Tokens in", "Out", "Spend" and "Cost from". Rows: "Your Anthropic key" (each model, "The app's price list, checked Dec 1"), "Your Claude Max plan" (Sonnet 5.5, through the claude command, "On your plan", "The plan charges no money per call"), and "OpenRouter" (z-ai/glm-4.6, "Reported by OpenRouter"). The footer row is "All providers", with "12 calls of the 1,611 have no price".

**What your plans covered.** A Claude row: "Claude Max, through the claude command", "This week 41% used · resets Sunday 3:40 am" with a bar, "Reported by the claude command at 11:02 today.", "140 calls, about $3.26 at your key's prices. They are not in the $7.78 above." and "About 12,000 of the 16,000 input tokens in a call are the command's own prompt. Straight through your key the same work would be about $2.76." The line reads "A plan reports a share used, not dollars."

**Your limits.** "Stop the app's own work at" a "$25.00" field "a month" (named "Spend limit a month, in dollars"), with "$7.78 of $25.00 used in December. It resets on January 1." Then "and at" a "$3.00" field "a day", with "$0.56 of $3.00 used today. It resets at midnight where you are." The switch "Tell me at 80% of a limit" reads "1 notification, once per limit per month." The section ends with "At a limit, autopilot stops starting paid model work. Scans, reads and anything you press keep going."

**States.** Empty shows Casey, "Nothing has cost anything yet" and "Scan now". Loading shows 4 skeleton tiles and rows. An error (`bad`) reads "Usage cannot be read. The data folder is gone" and "The disk Jobs SSD is not plugged in. Plug it back in and press Try again.", with "Try again", "Change the data folder" and the code `data_folder_missing · /Volumes/Jobs SSD/findsyoujobs`.

**Built today.** Usage has 3 tiles, the chart, the 2 tables and "Your limits" ([step 3 section 5.7][s3-built]). These parts differ from the boards (Decisions taken by the agent):

- The tables are "Where it went, by kind of work" and "Where it went, by provider and model". A kind that calls no model, such as "Finding jobs", reads "No model call".
- "Cost from" reads "The app's price list" with no date, because the app does not keep when it last checked the list.
- Each limit says what it used and how many calls it does not count, because nobody knows their cost. An empty field means no limit. A limit of 0 stops all of the app's own paid work.
- Raising a limit, or the end of its day or month, starts the waiting work again.
- The empty screen offers "Open Discover". It does not start a scan by itself.
- "An application cost", "What your plans covered" and the switch "Tell me at 80% of a limit" are not built.

### 4.10 Activity

Activity keeps every run, every send, and each site's risk signals ([step 2 section 5.9][s2-5.9], [design sections 7.8][s7.8] and [7.9][s7.9]). Boards: `Activity`, `ActivityDark`, `ActivityRun`, `ActivityRunDark`, `ActivityFiltered`, `ActivityEmpty`, `ActivityEmptyDark`, `ActivityLoading`, `ActivityLoadingDark`, `ActivityError`, `ActivityNarrow`, `Sends`, `SendsDark`, `SendsOpen`, `SendsEmpty`, `SendsEmptyDark`, `SendsLoading`, `SendsError`, `Risk`, `RiskDark`, `RiskPaused`, `RiskEmpty`, `RiskEmptyDark`, `RiskLoading`, `RiskError`.

The title "Activity" heads the tabs named "What to look at", underlined in `accText`: "Runs" (activity icon, "2,306"), "Sends" (upload, "61") and "Risk" (shield).

**Filters.** Buttons with a down chevron: "Kind: All" and "How it ended: All" on Runs, "Action: All" and "Settled: All" on Sends. An active filter is `accSoft`, and "Clear filters" clears them. A note reads "2,306 runs · kept for 90 days" or "61 actions · all kept".

**Runs.** A table with the columns "What ran" (title and line), "Who started it" ("Autopilot", "You", "A schedule"), "Started", "Took", "Cost" and "How it ended". At 1024 px it keeps "What ran", "Who", "Started", "Cost" and "How it ended". Paging reads "1 to 10 of 2,306" with "Older" and "Newer".

| How it ended | Tone |
|---|---|
| "Working" | `acc` |
| "Stopped", "Interrupted" | `mute` |
| "Done" | `good` |
| "Casey asked" | warn |
| "Failed" | `bad` |

**Sends.** A table with "Action" ("Submit", "Invite with a note", "Invite, no note", "Message"), "Who started it", "When", "Settled" ("Sent" `good`, "Not confirmed" warn, "Not sent" `mute`) and "What proved it".

**The run pane.** A selected row opens a pane at the right, and the list shrinks to 430 px (340 px narrow) with "What ran" and "How it ended".

- The pane, named by its title, holds an icon tile, the title, a line and Close.
- A facts list follows: "Started by", "Queued", "Started", "Finished", "Waited, then ran", and "Cost" in bold.
- A note box reads "Sent and confirmed" (`good`), "No step log for this run" (warn, clock) or "Nothing has proved this yet" (warn).
- The buttons are "Open the application" (primary) and "See what went out", or "Read the page again" and "I know it went in".
- "Step log" with "8 of 21 steps" lists the timeline, or "What the app has read since" with "5 reads".
- The foot reads "Step logs are kept for 30 days, the run itself for 90. Change both in Settings, Data."

**Risk.** A banner (shield) reads "Back off after a signal, Safest. A cap drops to 80% of the count that drew the signal, and climbs back 10% a month." with "Change it". 1 card per site: "LinkedIn", "Greenhouse", "Workday" and "Your mailbox".

- A card holds an icon, the name, a line, and a state pill with a dot: "Working · last read 2 hours ago" (`good`) or "Paused to Dec 20, 21:40" (`bad`).
- "Caps, and where each came from" lists each cap's label, source and value, such as "Invites, a day", "The app's own default." and "6 of 13".
- "Signals, newest first" lists each signal's dot, title, line, proof and "See it". A clean site reads "No signal in 90 days." with its detail.
- The footer reads "5 more sites have shown no signal in 90 days: Ashby, Lever, SmartRecruiters, Workable and Teamtailor." with "Show them".

**States.**

| State | Runs | Sends | Risk |
|---|---|---|---|
| Empty | "Nothing has run yet", "Scan now" | "Nothing has been sent", "Open Applications" | "No site has pushed back", "See the caps" |
| Loading | Skeleton rows | Skeleton rows | Skeleton cards |
| Error | A run older than the 30-day log window opens with "No step log for this run" (`ActivityError`) | "Your mailbox signed out, so the second proof cannot be read", "1 submit is waiting on a receipt mail. Sign in to Gmail and it settles by itself." and "The app never presses Submit a second time.", with "Sign in to Gmail", "Show the waiting action" and the code `mailbox_signed_out · asha.raman.jobs@gmail.com · 11:02`. "Waiting on a proof" rows follow, such as "Quokka Systems, AI Engineer, Agents" with "Submitted 11:09:31. The page gave no answer either" | "The read before LinkedIn resumes has not gone through", "This Mac has no internet, so the read failed. It tries again every 5 minutes." and "Nothing was sent.", with "Try the read now", "Open the risk setting" and the code `network_unreachable · last tried 21:45`. "What the app knows" rows follow: "Pause ended" ("Dec 20, 21:40, the week LinkedIn named"), "Reads tried" ("2, at 21:40 and 21:45. Next at 21:50") and "Cap after the pause" ("10 invites a day, down from 13") |

### 4.11 Settings

<a id="44-settings"></a>

Settings is a screen beside the window's sidebar, never a modal, because a modal can't hold Applicant details' 2 tables (Decision, maintainer, 2026-12-14, the screen review). "Settings" is the selected item in the sidebar's bottom row. Boards: `SetGeneral`, `SetGeneralDark`, `SetModels`, `SetModelsDark`, `SetModelsBad`, `SetSearch`, `SetSearchDark`, `SetSearchSave`, `SetSources`, `SetSourcesOff`, `SetSourcesOffDark`, `SetSourcesCountries`, `SetSourcesSignIn`, `SetApplying`, `SetApplyingDark`, `SetRules`, `SetRef`, `SetRefDark`, `SetMail`, `SetMailDark`, `SetBrowser`, `SetBrowserDark`, `SetBrowserGone`, `SetAccounts`, `SetLimits`, `SetLimitsDark`, `SetPrivacy`, `SetPrivacyDark`, `SetPrivacyWindows`, `SetPrivacyLinux`, `SetDelete`, `SetAbout`, `SetAboutDark`, `SetFind`, `SetLoading`, `SetLoadingDark`, `SetNarrow`.

**The Settings nav** (236 px, 212 px narrow, `panel`) is named "Settings sections". It holds the title "Settings" (20 px, 800), a search button named "Find a setting", and the groups below, each with an uppercase label.

| Group | Items, with their icons |
|---|---|
| "Start here" | "General" (gear), "AI models" (spark) |
| "Your job search" | "Job search" (search), "Applying" (briefcase), "Applicant details" (doc), "Referrals" (people), "Mailbox" (mail) |
| "This Mac" | "Browser" (window), "Accounts and codes" (key), "Limits" (chart), "Privacy and data" (lock), "About" (info) |

The selected item is `accSoft` with `accText` text at 700, and the rest are `ink2` at 600. "This Mac" reads "This PC" on Windows and "This computer" on Linux ([R1.20][R1.20]). "Applicant details" carries a `warnInk` dot while a guess waits for the candidate, the only badge in Settings.

**The pane.** The content is at most 720 px wide, and 920 px for Applicant details. The header holds the section's title (26 px, 800), a line where the section has one, and "Saved as you change it" with a check at the right. "About" has no such line, because it has nothing to change. Every change saves at once, so no pane has a Save button, and no pane has a button that resets it to its defaults ([R1.19][R1.19]).

A group is an optional uppercase label, a `panel` card of rows, and an optional foot line. A row is a title (14.5 px, 600), an optional line under it (`ink3`), and a control at the right: a switch, a select, a segmented control, a text field, chips or buttons. A row may carry an icon tile or a provider mark at its left, a state pill with a dot, and a reason in its tooltip.

A change that fails to save raises a banner at the top of the pane: an icon, a bold title, a line, the buttons, and the code in mono.

**General.**

| Row | Control | Line or tooltip |
|---|---|---|
| "The app's language" | A select of the languages of [section 7][s-a11y] | |
| "Your country" | A select of every country | "Sets the defaults below. A value you changed stays. A country without its own defaults gets the general ones." |
| "How it looks" | Segmented "Light" (sun), "System" (gear), "Dark" (moon). System by default | |
| "Start when I log in" | Switch | Tooltip "The window opens hidden, so the 7:00 scan has run before you sit down." |
| "Keep running when the window closes" | Switch | "Quit stops everything." |

The group "Set by your country" follows.

| Row | Options | Line |
|---|---|---|
| "Pay" | "INR, lakh a year (LPA)", "USD a year", "EUR gross a year", "AUD a year, base plus super", "Your country's currency a year" | "A job in another currency shows its own figure beside it." |
| "Numbers" | `12,50,000`, `1,250,000`, `1.250.000`, "As your computer shows them" | |
| "Dates" | `21/12/2026`, `12/21/2026`, `21.12.2026`, "As your computer shows them" | |
| "Clock" | "12 hour", "24 hour" | |
| "Phone code" | "+91", "+1", "+49", "+61" | |
| "Grades" | "CGPA of 10, or percent", "GPA of 4.0", "1.0 (best) to 5.0", "GPA of 7", "As your resume writes it" | "How Build my profile asks a grade." |
| "Pay and notice on Indian forms" | A doc tile and "Change in Your facts" | "Current CTC 28,00,000 · Expected CTC 30,00,000 · Notice 60 days, buyout to 30. Casey asked each once." |

**AI models.** The group "Providers" ends with "If a provider stops answering, its work waits. The app never moves it to another provider."

| Provider row | Line | Pill and buttons |
|---|---|---|
| "Claude" | "Your Max plan, through the claude command 2.1.340." | "Ready", "Test", "Remove" |
| "An Anthropic API key" | "sk-ant-…4f2a, in your Keychain. $7.78 in December." | "Ready", "Test", "Remove" |
| "OpenRouter" | "sk-or-v1-…3c7e, in your Keychain. 320 models." | "Ready", "Test", "Remove" |
| "Codex", "Gemini" and "Grok" | Why the app can't use the plan ([section 4.2][s-onb]) | "Not supported yet" (`fill`) |
| "A model on this computer" | "No server address set." Tooltip "Nothing leaves your Mac with a model that runs on it." | "Not set up" (`mute`), "Set up" |

A refused key (`SetModelsBad`) reads "Refused 5 calls in a row, so the app stopped calling it.", with the pill "Paused 42 s" (`bad`), "Paste a new key" (primary), "Remove", and the code `auth_failed · 401 invalid x-api-key · 5 calls, 10:19 to 10:21 · sk-ant-…4f2a`. The banner (`bad`, alert icon) reads "Your Anthropic key was refused 5 calls in a row, so paid model work stopped" and "Paste a fresh key and the 3 queued scoring runs and 1 tailor start where they left off. Casey keeps answering on your Max plan.", with "Paste a new key", "Route this work to your Max plan" and the code `auth_failed · 401 invalid x-api-key · 5 calls, 10:19 to 10:21`.

The group "Which model does each job" gives each kind of work 2 selects: the provider, then the model, named like "Scoring jobs, provider" and "Scoring jobs, model". With 1 provider the provider select is off, and the provider "Off" leaves "No model". The group ends with "With scoring off, a job gets a keyword score. With filling off, autopilot stops before the form."

| Work | Line |
|---|---|
| "Scoring jobs" | "1 call a job. 1,290 jobs in December, $4.22." |
| "Tailoring resumes" | "1 call a job. About $0.02 a resume." |
| "Cover letters" | "3 of your 17 applications asked for one." |
| "Company briefs" | "1 call a company. 9 companies in December, $0.14." |
| "Reading your resume" | "Runs on import and on every edit." |
| "Referral messages" | "About $0.006 each." |
| "Filling applications" | "About $0.04 a form." |
| "Casey" | "Every chat turn, covered by your plan." |

The group "A puzzle on a form" holds "CAPTCHA solver key" (warn shield), "Not set. 1 application is waiting on you now.", and "Add a key". The row's tooltip reads "Autopilot asks you when a form shows a puzzle it cannot pass on its own." The group "How AI work waits" holds "Calls at once", a select of "4", "1", "2", "8", "20" and "No limit", with the tooltip "Jobs the app scores at the same time. Above 8, your provider may refuse some calls." While a plan scores the jobs, the select offers "1", "2" and "4", and the tooltip reads "Jobs the app scores at the same time. Your plan runs 4 AI calls at once at most." Once Claude Code is connected, the group also holds the switch "Paid extra usage", off at install, with the line "Once your plan is used up, the app goes on and each call costs money, if your account allows it. While this is off, the work waits until your plan resets. The calls that find out can still cost a part."

**Built today, AI models.** A provider that a hold stops has the pill "Paused until" with the time, or "Paused" when it waits for the user. Its row has the reason, the provider's own words as a code line, and "Try again". If work waits, the tooltip of "Try again" says that it is 1 call and what that likely costs. A refused key keeps the field for a new key open on its row. The providers show as in step 2 of [onboarding][s-onb], with "Connect" on a plan and "Use for all work" on a provider that lacks some work ([step 3 section 5.7][s3-built]).

**Job search.**

| Group | Row | Control and line |
|---|---|---|
| "What you want" | "Job titles" | Chips with a remove x, "Add a title", "Suggest from my resume" (spark) |
| | "Places" | Chips, "Add a city, region or Remote" |
| | "Where you work" | "Remote", "Hybrid", "On-site", each on or off |
| | "Expected CTC" | A field "30,00,000" with "INR a year". "The lowest pay Discover shows, and the figure a form gets when it asks. About €30,700, A$54,100 or $35,400 today." Tooltip "A job that lists less is left out. A job that lists no pay stays in." |
| | "Job types" | Chips of the 8 job types of onboarding's step 4. Tooltip "A job whose source names no type stays in." |
| "Commute" | "Home address" | A field. "It stays on this computer, encrypted in your keychain. Google Maps sees it only when the app times a trip. No key or account needed." |
| | "How you get there" | "Car or public transport, whichever is faster", "Car", "Public transport" |
| | "Arrive by" | "9:30", "8:30", "9:00", "10:00", "11:00". "On the next weekday." |
| "Where it looks" | "Sources" | A globe tile and "Change the 19". "19 of 30 are on: 11 company board systems, 5 job boards, 2 searches and your 1 RSS feed." |
| | "Companies you follow" | A bookmark tile and "Change". "6 boards. A new job on any of them reaches you within the hour." |
| | "Postings to skip" | A minus tile and "Change". "3 companies and 2 words, such as Accenture and no-pay." |
| | "Also find jobs people post on LinkedIn" | Switch, off by default. Not drawn here, per [section 6][s-notdrawn] |
| "How often" | "Look for new jobs" | Segmented "Every hour", "Every 4 hours", "Every day", "On app open", "Never". "Next scan: Dec 28, 3:00 PM. The last scan read 19 sources in 7 minutes 24 seconds. Jobs found: 23." The canvas has no "Never". The 2 counts stand after a colon, because 13 languages count in different ways (Decisions taken by the agent) |
| | "Skip a posting older than" | "Any age", "1 day", "3 days", "7 days", "14 days", "30 days". Tooltip "The app reads a posting again just before it applies, in case it closed." |

The group "Commute" ends with "Filters can then leave out an office job over 30, 45 or 60 minutes away. Remote jobs and jobs in other cities stay in." A save that failed (`SetSearchSave`) raises "Every hour did not save: Macintosh HD has 0 bytes free" and "The interval is still Every 4 hours. Free some space and press Save again.", with "Save again", "Reveal the disk in Finder" and the code `disk_full · Macintosh HD · 0 bytes free · 11:16`.

**The Sources row and its window** ([R5.40][R5.40]). The row's line reads "17 of 18 are on. Company board systems: 11 · Job boards: 5 · RSS feeds: 1", and its button "Change the 17". The counts stand after a colon, because 13 languages count in different ways. A count of 0 job boards that are on stays, and the line leaves out the feeds when the candidate follows none (Decisions taken by the agent).

The button opens the window that the boards of 2026-12-31 draw: [`SetSources`][sources-on], [`SetSourcesOff`][sources-off], [`SetSourcesOffDark`][sources-off-dark] and [`SetSourcesCountries`][sources-countries].

- At the top stand a globe, the title "Where the app looks", "Boards come from your countries. A change counts from the next scan." and Close.
- Above the rows stand "Job boards", then "7 of 10 are on", and at the end of that line "Last scan: Dec 14, 11:00 AM". Before the first scan the last part does not show.
- The job boards stand in 2 columns, 32 px apart, in the order of the rows. Each row has a line above it, the board's name, its countries or "Every country", 1 line about its jobs, and its switch. A press anywhere on the row turns the switch.
- The line of a board that is on is "37 jobs read, 2 in your list", or "Not read yet" when the last scan did not include it. If the last scan could not read it whole, the reason stands under that line in `bad`.
- The line of a board that is off is "Off. Its 3 jobs stay in your list.", "Off. Its 1 job stays in your list." or "Off". It shows from the press on.
- At the foot stands 1 box on `fill` with 2 rows. "Each scan also reads" has "Company board systems: 11 · RSS feeds: 1". "Job boards the app can't read yet" has 1 row for each country, such as "Germany: LinkedIn and StepStone" ([R5.39][R5.39]). If no such board is left, the second row does not show.
- If the core refuses a change, the switch goes back and "Naukri did not change" stands over the job boards, with the reason. No board draws this (Decision taken by the agent).

**The window with the sign-in, for later.** No part of the app signs in to a job board yet, and no web search is built. [`SetSourcesSignIn`][sources-sign-in] draws the window with both, and its state, its button and its foot come with the sign-in ([section 8.12](#812-sign-in-to-a-job-board)). There the line under the title is "Boards come from your countries. Sign in where a board has its own Apply."

| Board | Countries | Line | State and button |
|---|---|---|---|
| LinkedIn | India, Germany, Australia | "Asha Raman, a free account. Also used for referral asks." | "Signed in", "Open" |
| Naukri | India | "Search works signed out. Naukri's own Apply needs your account." | "Not signed in", "Sign in" |
| Indeed | India, Germany, Australia | The account's address | "Signed in", "Open" |
| Seek | Australia | "Search works signed out. Quick apply needs your account." | "Not signed in", "Sign in" |
| StepStone | Germany | "Refused the scan from this computer on Dec 21. Berlin jobs still come from Xing, Arbeitsagentur and career pages." | "Refused this computer", "Details" |

Under the "JOB BOARDS" group come the counts "11 company board systems", "2 web searches" and "1 RSS feed". The foot reads "Sign in opens the board's own page in a window over the app. The app keeps the sign-in in its Chrome and never sees your password."

**Applying.**

| Group | Row | Control and line |
|---|---|---|
| "Autopilot" | "Fill application forms" | Switch. Tooltip "Opens the posting in the app's own Chrome and fills every field it can from your facts." |
| | "Submit on autopilot" | Switch. "Applications go out under your name with no click." |
| | "Minimum score" | The score badge, its words ("Great fits only", "Good fits and better", "Weak fits included"), and a slider named "Minimum score, from targeted at 95 to broad at 50", from "Targeted · 95" to "Broad · 50" |
| | "Applications in 24 hours" | A field "12" with "at most". "11 sent in the last 14 days." |
| "The documents it sends" | "Tailor a resume for each job" | Switch. "3 checks block an invented number, a title above your level and jobs out of order." |
| | "Write a cover letter" | Switch. "3 of your 17 applications asked for one." |
| | "Company briefs" | Switch. "Half a page on each company, from its own site and the news. It feeds the cover letter and the referral ask." |
| | "Write briefs during scans" | Switch. "Off: a brief waits until the app applies there." |
| | "The city on your documents" | "Your own city, Bengaluru", "The job's city", "Leave it out" |
| "Your rules" | 1 row per rule, such as "Never apply to agencies" | A db tile (`acc`), "You told Casey today at 10:12. It stopped the Kestrel Data application the same minute.", "Edit", "Remove" |
| | "Add a rule" | A plus tile and "Write one". Tooltip "Write it as a sentence, or tell Casey. Both write the same rule." |
| "The facts a form asks" | "Applicant details" | A warn doc tile and "Open Applicant details". "26 answers on file. 3 guesses are waiting for you to check, from Questions to answer." |

An open rule (`SetRules`) shows a text area named "The rule, in your words", with "Saved as you type. The next scan checks every job against it." and "Remove". Its tooltip reads "An application already running stops if the rule now blocks it."

**Referrals.**

| Group | Row | Control and line |
|---|---|---|
| "Your LinkedIn" | "Connected as Asha Raman" | "A free account, read 2 hours ago.", "Working", "Check now", "Disconnect". Tooltip "Your sign-in stays on this Mac." |
| "What it asks" | "Ask referrals before applying" | Switch |
| | "What the invite says" | "The invite note carries the ask", "A bare invite, then the ask after they accept". Tooltip "By default the invite note asks for the referral." |
| | "People per job" | "2", "1", "3", "4". Tooltip "It looks for engineers on the team and for people who held your job there." |
| | "Wait before applying" | "2 days", "1 day", "3 days", "Don't wait". "Apply now on a job skips the wait." |
| | "Invite notes a month" | A mail tile and "2 of 3 used". "LinkedIn allows 3 a month on a free account. After 3, an invite goes out with no note and the ask follows the accept." |
| "The risk to your account" | "Back off after a signal" | A shield tile and "Change it". "A cap drops to 80% of the count that drew the signal and climbs back 10% a month." Built: a select with "Safest", "Moderate" and "Most aggressive" in place of "Change it" |
| | "What each site has shown" | An activity tile and "Open Risk". "LinkedIn paused itself once, on Dec 13, after its invitation restriction screen." Not built, because Activity has no Risk yet |

[R12.5][R12.5] adds 2 rows that the board does not draw. "Your LinkedIn plan" has "Free account", "Premium account", "Sales Navigator account" and "Recruiter Lite account", and the limits follow it. "How much of the limits to use" has "100%", "75%", "50%" and "25%".

A last group, "Your own limits", has 1 number field for each limit that the app counts, such as "Invites in 1 day" and "Messages in 1 week" (Decision taken by the agent, because no board draws the limits that [R12.5][R12.5] lets the candidate set). An empty field stands for the app's estimate, which its line names: "The app's estimate is 13." With a number in it, the line reads "Your own number. Empty the field, and the app's estimate counts again." The field takes 1 to 1,000. The group ends with "Above the app's estimate, LinkedIn is more likely to limit your account. A change of your LinkedIn plan takes your own numbers away."

The risk group ends with "LinkedIn's rules do not allow tools like this. The app keeps a slow, human pace and stops on any warning, and LinkedIn could still limit your account."

**Mailbox.** The line under the title reads "The 1 address your whole job search uses." Until a mailbox is connected, 4 paragraphs stand over the ways to connect: "What it reads", "What it keeps", "What leaves this computer" and "Which mailbox" ([step 10 section 5.4][s10-consent]).

| Group | Row | Control and line |
|---|---|---|
| "Your mailbox" | The address | "Gmail, signed in Nov 18. Last read today at 11:14. Every job site and every application uses this address.", "Working", "Check now", "Sign out". Built: "Last read today at 11:14.", the other controls, and "Sign out" on a row of its own that says what it deletes |
| "What it reads" | "What it reads" | "All mail", "Only the label findsyoujobs". Tooltip "With all mail, the app finds every receipt, whatever address it comes from." |
| | "Sign-in codes" | Switch. "16 read from your mailbox and typed in." |
| | "Receipts and replies" | Switch. "A receipt mail is what confirms a submit." |

The second group ends with "The app never sends mail from your address."

**Browser.**

| Group | Row | Control and line |
|---|---|---|
| "Google Chrome" | "Google Chrome 143.0.7499.110" | `/Applications/Google Chrome.app`, "Ready", "Check again" |
| "The app's own profile" | "Its own Chrome profile" | `~/Library/Application Support/findsyoujobs/chrome · 214 MB`, "Your own Chrome is never touched.", "Reveal in Finder", "Clear it" |
| | "Sites it is signed in to" | "2 employer sites.", "Open Accounts and codes". Tooltip "Clearing the profile signs them out. The next application signs in again from your Keychain." |
| | "Watch an application live" | Switch. Tooltip "A job's Open live view streams the page into the window and lets you take over at any point." |

The Chrome group ends with "v0.1.0 drives Google Chrome only." With Chrome gone (`SetBrowserGone`), the row reads "Google Chrome is not on this Mac" and "/Applications/Google Chrome.app is gone. The app looks again every 5 seconds.", with "Not found", "Download Chrome" and "Check again". The banner (`warnInk` on `warnSoft`, alert icon) reads "Google Chrome is gone, so nothing can be read or filled" and "Install it, or drag it back, and the app finds it within 5 seconds. Scans and applications wait until then.", with "Download Chrome" (primary), "Check again" and the code `browser_missing · last seen 143.0.7499.110 at 07:01`.

**Accounts and codes.**

| Row | Line | Button |
|---|---|---|
| "2 accounts, 1 for each site that demanded one" | "Workday and Teamtailor." | "Open Accounts and codes" |
| "Where the passwords live" | "Your Mac's Keychain, never the app's database and never a log." | "Reveal a password" |
| "Sign-in codes" | "16 read from your mailbox and typed in." | "See the 16" |

**Limits.** The group "Your spend limits" is read-only here, and Usage sets the limits.

| Row | Pill | Line and bar note |
|---|---|---|
| "A month" | "31% used" | "$7.78 of $25.00 used in December. It resets on January 1." Bar note "At $25.00 autopilot stops starting paid model work." |
| "A day" | "19% used" | "$0.56 of $3.00 used today. It resets at midnight where you are." Bar note "The busiest day in December was $0.82, on the 13th." |
| "Tell me at 80% of a limit" | Switch | "Once per limit per month." |
| "Change a limit" | "Open Usage" | "Usage shows both limits." |

**Privacy and data.**

| Group | Row | Control and line |
|---|---|---|
| "Your data folder" | The folder's path | "1.2 GB. 1,284 jobs, 17 applications, 2,306 runs and 4,180 screenshots.", "Reveal in Finder", "Move it" |
| | "What leaves this Mac" | "Your resume and each job's text go to the AI provider you picked. Your titles and places go to Brave and DuckDuckGo as web searches. Your home address and each office address go to Google Maps, to time your commute. Each application goes to the employer's own form, and each invite and referral message to LinkedIn. Nothing else: no telemetry, no crash report, no usage figure." |
| "How long things are kept" | "Step logs" | "30 days", "7 days", "90 days", "For good". Tooltip "A run older than this keeps its time, its cost and how it ended." |
| | "Runs" | "90 days", "30 days", "1 year", "For good". "2,306 now." |
| | "Screenshots of a run" | "30 days", "7 days", "90 days", "For good". "4,180 of them, 780 MB." |
| | "Jobs you trashed" | "7 days", "1 day", "30 days", "For good". Tooltip "The next scan never brings a trashed job back." |
| "Take it or erase it" | "Export everything" | An upload tile and "Export". "1 zip: the database, your documents, your profile and every screenshot. About 1.2 GB." |
| | "Delete everything" (`bad`) | A trash tile and "Delete everything" (danger). "Erases the whole data folder. It cannot be undone." |

**The delete dialog** (`SetDelete`) is named "Delete everything". Its title is "Delete everything on this Mac" with a trash icon, over "This erases the data folder: 1,284 jobs, 17 applications, every tailored resume and cover letter, every run and its screenshots, your profile and your master resume. It cannot be undone." These lines say what stays:

- "The 2 site passwords and your API keys stay in your Mac's Keychain. Remove each one there." (key icon)
- "The 17 applications already sent stay with the employers. This withdraws none of them." (mail icon)
- "The 9 LinkedIn invites and messages that went out stay on LinkedIn." (people icon)

 The field "Type delete to confirm" arms "Delete everything", beside "Keep my data".

**About.**

| Row | Control | Line |
|---|---|---|
| "finds you jobs 0.1.0" | An info tile (`acc`) and "What changed" | "Built Dec 14, 2026. This Mac runs macOS 26.1 on Apple silicon." |
| "Updates" | A select: "Install them for me", "Tell me, and I decide", "Never check" | "Checked today at 11:02. You are on the newest version." |
| "Licence" | A doc tile, "Open the source", "Report a bug" | "AGPL-3.0." |
| "Credits" | A people tile and "All notices" | "Place names from GeoNames and job titles from O*NET, both CC BY 4.0. The 2 fonts are SIL OFL 1.1." |

The group ends with "No sign-in, no account and no server of ours." The "Updates" row and "Open the source" follow [section 6][s-notdrawn]. The app draws the first and the last row in its own way ([section 6][s-notdrawn]).

**Find a setting** (`SetFind`). The pane's title becomes "Find a setting", over a search field of the same name, "4 settings", and the results. A result has its section's icon, the setting's name, its value or line, and where it lives. Results include rows outside Settings, such as "Sends" on Activity.

| Result | Value or line | Where |
|---|---|---|
| "Submit on autopilot" | "Applications go out under your name with no click" | "Applying" |
| "Applications in 24 hours" | "At most 12" | "Applying" |
| "Sends" | "Every action the app cannot take back, with the read that settled it" | "Activity" |
| "The city on your documents" | "Your own city, Bengaluru" | "Applying" |

Loading (`SetLoading`) shows 5 skeleton blocks and no words. At 1024 px (`SetNarrow`) the columns are 68, 212 and the pane.

### 4.12 My resume

My resume holds the candidate's profile, which is the source, and the master resume written from it. Its pane sits beside the sidebar with no Settings nav, and "My resume" is the selected nav item. Boards: `Resume`, `ResumeDark`, `ResumeEdit`, `ResumeMaster`, `ResumeMasterDark`, `ResumeMasterError`, `ResumeEmpty`, `ResumeEmptyDark`, `ResumeLoading`, `ResumeNarrow`.

The header holds "My resume" and, on the profile tab, "Import a resume file". 2 tabs follow, named "What to show": "Your profile" (people icon) and "Master resume" (doc icon), underlined in `accText`.

**Your profile.** The pane is at most 720 px wide.

- A profile card: the initials "AR", the name, "Senior Backend Engineer · 6 years · Bengaluru, India", the address and the phone, and "Edit".
- "Jobs": 1 card per job with the title, "Corvid Labs · Bengaluru, India", "Mar 2022 to now · Full time", the bullet points, and "Edit". "Add a job" ends the list.
- An open job (`ResumeEdit`) wears a 1.5 px `acc` ring, and "Edit" turns to "Done". It shows "Started" and "Ended" month fields, the check box "Currently working here" (which dims Ended), 1 field per bullet point, "Add a bullet point", and "Saved as you type. The master resume is written again."
- A bullet point with no number carries a `warnInk` mark and, while open, a 1.5 px `warnInk` ring. Its tooltip reads "The ringed bullet point carries no number."
- "Education and skills": "B.E. Computer Science PES University, Bengaluru · 2015 to 2019" with "Edit", then "Skills 11" (tooltip "A tailored resume picks from these."), chips with a remove x, and "Add a skill".

**Master resume.** The pane is at most 920 px wide.

- A warn banner reads "3 checks ran on this resume, and 1 of them warns".
- 3 check rows: "Every job has an employer, a title and dates." ("Newest job first, as employers expect."), "1 of 5 bullet points carries no number." ("It is marked in the page below.", with "Show the 1"), and "No hidden instructions." ("No white text, no 0-size text, no comment aimed at a screener.").
- "Download the PDF" (doc icon) and "Copy as text".
- The note "Version 7 · written today at 10:40 · 1 page, A4 · Asha Raman Resume.pdf", then the page itself.

**States.** Empty reads "Your profile has you, and no jobs yet" with "Add your latest job". Loading shows skeleton blocks. A failed PDF (`ResumeMasterError`) reads "The PDF could not be made: Google Chrome is gone" and "Install Chrome and press Download again. Copy as text works without it.", with "Download Chrome", "Copy as text instead" and the code `browser_missing · export_pdf · 11:17`.

### 4.13 Applicant details

Applicant details is a Settings section, after Applying. It holds the facts a form asks that a resume doesn't hold, only for the candidate's country and for questions a form has asked ([R11.1][R11.1], [R11.5][R11.5]). Boards: `Facts`, `FactsDark`, `FactsNew`, `FactsEmpty`, `FactsError`, `FactsNarrow`.

The title "Applicant details" has the line "The facts a form asks that your resume does not hold.", and the pane is at most 920 px wide. An info line reads "A form never waits for you. An answer you change here goes on every later form."

Each group is a table with the columns "The question a form asked", "Your answer" and "Where it came from", and an "Edit" button per row. A question carries "Asked by 4 forms", and an answer may carry a line, such as "No fact was on file." in `warnInk`. "Where it came from" names the source and when: "Questions to answer", "You told Casey", "Your profile", "Your search settings", "You typed it here" or "The app's default", with "Only you set this one" or "Never set by you".

| Group | Its count | Its rows on the board | Its foot |
|---|---|---|---|
| "Facts a form asked you for" | "9 of 27 answers · India only" | Office days, notice period, right to work in India, expected CTC, current CTC, a relative at the employer or in a government, PAN, postal address, an agreement that limits where you may work | "Your PAN shows because 2 Indian forms asked for it. A United States form never sees it." |
| "Voluntary self-identification" | "Asked by 2 United States forms" | "Gender", "Race or ethnicity", "Veteran status", "Disability", each "I don't wish to answer" from "The app's default" in `ink3` | "A form with a decline option gets I don't wish to answer. A form with none gets the nearest true answer, and the question lands in Questions to answer." |

A card under the tables reads "7 more facts no form has asked for yet. Your citizenship, your date of birth and 5 more." with "Show them". Its tooltip reads "They stay on this Mac until a form asks."

"Edit" turns the answer into a field named "Your answer to: Can you work from the office 3 days a week?" with "Saved as you type.", and the button turns to "Done". A correction from Questions to answer (`FactsNew`) highlights its row in `accSoft`, and the info line reads "This change came from Questions to answer. Every later form gets Yes, in Bengaluru only. The 4 forms already sent keep the No they got."

**States.** Empty reads "No form has asked you anything yet" with "Open Applications". A failed save (`FactsError`) reads "That answer did not save: Macintosh HD has 0 bytes free" and "What you typed is still in the box below. Free some space and press Save again.", with "Save again", "Reveal the disk in Finder" and the code `disk_full · Macintosh HD · 0 bytes free · 11:18`.

**Built today, what forms asked.** The section "What forms asked you" lists each question in the form's own words, and an application shows those of its own form. A question that takes any text has a text box and "Save". A question that takes 1 option has a list, and a pick saves at once. A question that takes several options has a check box for each, and "Save" keeps every ticked one ([R11.36][R11.36]). It waits for "Save", because 1 tick may be half of the answer.

### 4.14 The 2 add modals

Both are 620 px dialogs (radius 18) with "Cancel" and a primary button. Boards: `AppAddJob`, `AppAddJobError`, `AppAddApp`, `AppAddAppDark`, `AppAddAppError`.

**Add a job** opens from Discover's "+".

- The title "Add a job". "Link to the posting" is a field with the placeholder `https://boards.greenhouse.io/company/jobs/1234`, and "Read it".
- A read link shows a card: an avatar, "AI Engineer · Halcyon Labs", "Remote India · Greenhouse · posted Dec 12 · ₹38–52 L a year", and "Edit".
- A link that won't open shows "Dovetail Pay answered 403, so the page did not open. Paste the posting text below." over "Or paste the posting text", a text area with the placeholder "Paste everything the page says about the job."
- A spark line reads "The job lands in Discover, scored like one the app found itself." The foot reads "The app reads the page in your own Chrome." The buttons are "Cancel" and "Add job".

**Add application** opens from Applications' "Add application".

- The title "Add an application you sent yourself", with "Nothing is sent. This records what you did."
- "Link to the posting, or paste the text below", then a text area for the pasted text.
- "Job title", "Company", "Where it stands" ("Applied", "Interviewing", "Offer", "Rejected") and "Date you sent it".
- "The files you sent, if you still have them": "Resume: Asha_Raman_Resume.pdf" with upload, and "Add a cover letter" with upload, over "PDF or DOCX, up to 20 MB each."
- "Notes, if any", with the placeholder "What you want to remember about this one."
- The foot reads "Files stay on your machine." The buttons are "Cancel" and "Add application".
- With nothing that names the job, the error reads "Nothing here names the job. Add the link, or paste the posting text." `AppAddAppError` draws a date that isn't a date.

**Built today: 1 page of markdown, with no profile yet.** The 2 tabs need the profile, which `crates/store` does not hold. Until then the screen works on the markdown that `resume.import` returns.

- With no resume kept, an upload box names the 5 kinds of file the app reads: PDF, DOCX, ODT, Markdown and TXT.
- A picked file shows as a page under the resume check. The app saves nothing until the candidate presses "Use this resume". The check of an import knows that a PDF page is a picture, and the check of a save does not, because the markdown does not hold that fact.
- "Check these in your resume" lists each finding of [R4.5][R4.5] with the words of its line.
- "Edit" opens the markdown in a text field, and "Save" keeps it as the next version. Each save adds 1 to the version, so the app does not save while the candidate types. A change that is not saved stays while the candidate visits Settings, and quitting the app drops it.
- The editor shows no finding, because the check has not read the text the candidate is typing. The check reads the text on "Save", and its findings then show over the page.

## 5. States every screen shows

Each screen spec names these states, and the screen tests take a screenshot of each, light and dark (Requirement). [Section 4][s-screens] names the boards that draw each state.

| State | What the candidate sees |
|---|---|
| Loading | The layout with skeleton blocks in `fill`. No spinner over the window, and no words |
| Empty | Casey (calm, 96 to 104 px), 1 line and 1 button, such as "No jobs yet" and "Scan now" |
| Error | A banner or a card, `role="alert"`, that names what failed in 1 line, then the fix as buttons, then "Show details" or the raw code in mono. The data already on screen stays, such as Discover's list from the last scan ([design section 19.7, coded errors][browser-6]) |
| Working | The item's own progress, such as a segment, a step, "Tailoring…" or "Scanning, 12 of 19 sources". The rest of the screen stays usable |
| Narrow | The 1024 by 680 window, with the 64 px sidebar |
| Dark | The dark tokens of [section 3.1][s-color] |

**The words on every screen.** A label that names its control carries no line under it. An empty state is 1 line and 1 button, and an error names what failed in 1 line, then the action. The text that stays is facts: numbers, times, names, sources, and what the app does next (Decision, maintainer, 2026-12-15, the screen review, round 2). The skill [`ux-review`](../../.claude/skills/ux-review/SKILL.md) holds the steps that decide where each text goes.

A reason belongs in a tooltip, and so does what a button does, costs or calls (Decision, maintainer, 2027-01-01). A reason that guards the candidate's trust stays on screen, 1 clause each, such as "Applications go out under your name with no click" and "The app never sends mail from your address" (canvas note, Settings, round 2). The words that name the computer follow the running system ([R1.20][R1.20]).

## 6. Not drawn

The canvas leaves these out, or draws them 2 ways. Each rule is a Decision taken by the agent, implied by the canvas, unless its row names a maintainer ruling or the build coordinator's ruling. The build coordinator is an agent, so its rulings are not the maintainer's.

| What | The build rule | Why |
|---|---|---|
| A Notifications screen | No such screen. A notification in v0.1.0 is an unread Casey thread plus an OS notification. The OS notification opens Casey on that thread | The canvas draws no Notifications screen. Anything that needs the candidate is a Casey message ([R13.16][R13.16]), and Usage draws "Tell me at 80% of a limit" as "1 notification" |
| A confirm dialog | Only "Delete everything" asks to confirm with typed text, as `SetDelete` draws it. "Delete forever" on a job and deleting a Casey chat open a dialog in `SetDelete`'s layout, without the typed field: the title names the action, 1 line says what it erases, and the buttons are the action (danger) and "Keep it". Every other button acts at once, and an action that can be undone carries Undo, as Casey's action cards do | `SetDelete` is the only confirm the canvas draws. The 2 other deletes erase data the app can't restore |
| The document editor | "Edit" in the Documents modal turns the "Tailored for this job" column into an editable page in place, with "Done" in place of "Edit" and "Saved as you type." under it. The master column stays read-only | The canvas draws Edit with "Edit changes the document autopilot sends next." My resume draws the same pattern for a job: Edit turns to Done, fields open in place, and changes save as the candidate types |
| The window's title bar | On macOS, an overlay title bar: the traffic lights sit over the sidebar's top left, and the sidebar's top padding grows to clear them. On Windows and Linux, the system's own frame | The boards draw the window's content with no title bar. T3 Code and other macOS desktop apps draw the traffic lights over the sidebar |
| The first screen | The app opens on Discover. The sidebar holds Discover, Applications, My resume and Settings, and gains each other screen with its step | `Shell` opens on Discover |
| The language list | Both language selects list the 13 languages of [section 7][s-a11y], in that order, each in its own name | Onboarding's select lists 13 with Korean and Turkish and without Polish and Russian. General's lists 8. The app ships the old app's 13 translations |
| The update states | The "Updates" row in About carries 1 "Check for updates" button, and the row's line holds the result, as the canvas draws "Checked today at 11:02. You are on the newest version." A found update puts its version and notes in the line, and the button turns into "Install and restart". On a `.deb` or `.rpm` install, the line reads "A newer version is out" with the release page link, and no install button shows ([R1.14][R1.14]). "Install them for me" and "Tell me, and I decide" aren't built in v0.1.0. "Open the source" appears from v0.2.0 | Maintainer, [step 1 plan ruling 10][plan-rulings], and [section 2][s-values]. The row and its line are drawn |
| The update error states | A failed check or install raises the Settings failure banner at the top of About: 1 line naming what failed, "Try again", and the code in mono | Every Settings failure the canvas draws uses that banner, such as `SetSearchSave` |
| The "Press /" tooltip | Find a setting's tooltip reads "Find a setting". No screen shows a keyboard shortcut | [R1.19][R1.19] |
| The "Esc" button and the "Enter" hint | The sidebar search's clear button shows the x icon in place of the text "Esc", and keeps its name and tooltip "Clear the search". The title suggestions in onboarding's step 4 show no "Enter" hint. The Esc and Enter keys still work | The `Shell` board draws a button named "Clear the search" that clears the query, with the text "Esc", and `OnbPrefs` draws "Enter" on the first title suggestion. Each shows a key on screen ([R1.19][R1.19]). Only the key's text goes, so the button keeps the board's name |
| The typed title's place in the list | `Add "Platform eng" as you typed it` is the first row of the title suggestions, and the selected one. A line parts it from the suggestions | The coordinator's ruling, 2026-12-25. `OnbPrefs` draws the row last, so Enter added a title the user had not typed ([R4.9][R4.9]) |
| A title, a place, a company or a word over 100 characters | It stays in its box, and a red line under the box says that an entry can have 100 characters at most | No board draws it. The box used to cut the text at 100 characters and say nothing, so a paste of 30 titles added 5 ([R4.9][R4.9]) |
| The sidebar search's accessible name | "Search jobs, companies, applications, people, chats, documents and activity" on every screen | The `Shell` board draws that name. The other screen components draw "Search your jobs, companies, applications, people, chats, documents and activity". The shell is the component that owns the sidebar |
| An application that stopped with no question waiting | Its card's next step reads "Stopped" in `bad`, and Application detail's "What autopilot did" gives the reason in the stopped segment's line | The canvas draws no such card. Its next-step tones include `bad`, which no drawn card uses |
| A run past its point of no return, in Activity's Runs | While the run holds an unsettled step, "How it ended" reads "Not confirmed" in warn, and the run pane's note box reads "Nothing has proved this yet". While its read waits or runs, the line under the note reads "The app is checking whether it went in. It never sends this twice.", with "I know it went in". Once a read ends with no answer, the line reads "The app reads the page again when it starts, when the network comes back, and when a mail about it arrives. It never sends this twice.", with "Read the page again" and "I know it went in". A read that proves the act ends the run "Done" with "Sent and confirmed". The candidate's word ends it "Done" with "You said it went in" and "No read proved it. The app counts it as sent." A read that proves nothing went out ends it "Failed" with "Not sent" in `mute`, "A read proved this did not go out. You can send it again." and "Try again now" ([step 2 section 5.9][s2-5.9], [R2.41][s2-r2-41]) | Decision taken by the agent, implied by the canvas. Runs' "How it ended" draws no word for this state, and "Interrupted" says nothing about what went out. The canvas draws "Not confirmed" in warn for the same state in Sends' "Settled" column and in the live view, the run pane's note "Nothing has proved this yet" with "Read the page again" and "I know it went in", and "Not sent" in `mute` in Sends. No board draws a line that says what the app does next |
| A request for an act that already ran or runs | From step 11, a button or a Casey request for an act whose act key another run holds shows the words for that run's state, with "Open the run": "This is already in progress." for a run that waits or runs with no step, "This may have gone in already, and the app never sends it twice." for a run that holds an unsettled step, and "This already went in." for a run that ended Done. The words show where the button's failure line shows, and in Casey's reply ([step 2 section 5.9][s2-5.9], [R2.43][s2-r2-43]) | Decision taken by the agent. No board draws a refused second request. Each line names what the other run did, so the candidate can open it |
| How long things are kept | Under "Step logs" and "Runs" in Settings, Privacy and data, the line "Counted in time the app was running, so a wrong clock never deletes anything early." in `mute` ([R2.44][s2-r2-44]) | The build coordinator's ruling on the third review of step 2's plan: deletes by age count running time. The canvas draws "kept for 90 days", and a run stays longer than 90 calendar days when the app was not running, so the line says why |
| "Add a referrer" | Under the job's Referral step, it opens a form with a name, an email or phone, the box "They said I may use their name", and "Save". The referrer is kept for this job only. Without the tick, the form's referral question gets No ([R12.26][R12.26]). Built on the job's detail, above the Fit card, because the 5 steps are not built yet. A saved referrer shows as a line with "Change" | The canvas draws the button. FlowReferral step 5 names the fields and the tick |
| The progress note on a job from a LinkedIn post | "From a LinkedIn post. The app sends the poster 1 LinkedIn message with your resume, as the post asks." | `JobPost`'s note says the app emails the poster from the job-search address. Its own poster line, FlowPostJob step 4 and [R11.21][R11.21] send 1 LinkedIn message, and the app never sends mail from the candidate's address |
| Mail that matches no application | It becomes an unread Casey thread for the company it came from. Casey names the sender and the subject and offers "Attach to an application". Attaching it moves that application, and later mail from that sender matches. Activity gains no tab | Decision taken by the agent, implied by the canvas. Anything that needs the candidate is an unread Casey thread (Decision, maintainer, 2026-12-21, [R13.16][R13.16]). FlowMail step 5 and [R10.17][R10.17] name a list in Activity, which no board draws. This row wins over R10.17, and step 10's plan rewrites R10.17 to agree |
| A coding test on a card | The card's next step reads "Coding test, due Dec 23" in `warnInk`, and it comes before a reply's event in the next-step order of [section 4.5][s-apps] ([R10.18][R10.18]) | FlowMail step 4 and `FlowAutopilot` name it. No screen board draws an assessment |
| The post switch in Settings | Settings, Job search, "Where it looks" ends with the switch "Also find jobs people post on LinkedIn", with onboarding's line "They show in Discover like any other job." | FlowPostJob step 1 turns it on in "Job search, sources", and only onboarding's step 7 draws the switch |
| Onboarding's second "What the app does with it" line | "Sends each an invite with the referral ask in its note. With no note left, the ask follows the accept.", as `RefOff` draws it | `OnbLinkedIn` draws "Sends each a connection invite. Once they accept, it sends a short message asking for a referral.", which holds only for a bare invite. The default of `SetRef`'s "What the invite says" and FlowReferral step 2 put the ask in the note |
| Settings names in other text | Text that names a Settings section uses the section's nav label. "Settings, Job discovery" becomes "Settings, Job search". "Settings, AI providers" becomes "Settings, AI models". "Settings, Data" becomes "Settings, Privacy and data". "Change in Your facts" and "in Job discovery" name "Applicant details" and "Job search". Casey's kicker "Setting changed, Job discovery" reads "Setting changed, Job search" | `DiscoverEmpty`, `Casey`, `CaseyNoModel`, `CaseyModel`, the Activity run pane, General's Indian forms row and Applicant details' expected CTC row use names the Settings nav doesn't have. The nav is the 1 place that draws the sections |
| The autopilot card's second line | The 4 forms of the `Shell` board, listed in [section 4.1][s-shell] | The screen components draw other lines, such as "Applies at 75+ · next scan 9:00". The shell is the component that owns the sidebar |
| Where the narrow layout starts | Below a window width of 1180 px, every screen uses its 1024 px layout | The canvas draws 1280 and 1024 only. At 1180 px the 224 px sidebar and the 380 px list leave too little for the detail pane |
| Casey's footer with "Submit on autopilot" off | "Submit on autopilot is off, so an application waits for your click. Change it in Settings, Applying." | The canvas draws only the "on" line. The app has no button named "Apply now" |
| Casey's halo with Reduce Motion | The halo holds still at opacity 0.9 | The canvas stops every transition and the tour's pulse, and leaves the halo running. An endless pulse is the motion Reduce Motion asks to stop |
| An offline banner | No banner. Each screen shows the failure where the work failed, such as Discover's error card and the inbox's "Offline" badge | The canvas draws the offline case as "The 11:00 scan failed: no internet" |
| The focus ring | A visible 2 px `acc` ring with a 2 px offset on every control | The canvas draws no focus style, and [section 7][s-a11y] needs one |
| The app's name in About | The first row shows the wordmark "finds you jobs." and, at its right end, "Version 0.1.0" | Maintainer, 2027-01-01. The logo carries the name, so the number stands apart |
| "Credits" in About | The row is named "Fonts and data" and keeps each notice | Maintainer, 2027-01-01. The row names fonts, places and job titles |
| A tooltip | A `win` box with `winSh`, radius 9, at most 280 px wide, in 12 px, 500, `ink2`. It stands 6 px under its control, or over it at the window's end, and never covers it | The canvas draws a tooltip only as the browser's `title`, which the keyboard does not open ([section 7][s-a11y]) |
| The spend limit in `CaseyLimit` | The card names the limit that was reached, a month or a day, for all paid work: "Your daily spend limit is reached", "You set $3.00 a day, and today used $3.02. Raise the limit, or the work waits until midnight.", with "Raise the limit" and "Wait until midnight". At the monthly limit it reads "monthly", "this month" and "until the 1st" | The coordinator's ruling, 2026-12-23. `CaseyLimit` drew "$10 a week for your Anthropic key", and Usage and Settings' "Your spend limits", the 2 screens that set and show the limits, draw only a month and a day for all paid work ([R3.20][R3.20]). No screen can set a weekly limit for 1 key |
| The Codex, Gemini and Grok plans | Their rows say "Not supported yet" and why. The boards draw Codex signed out and Gemini not installed. The menu of Casey's model and Usage have no row for them | The coordinator's ruling, 2026-12-26. No maker of the 3 tools documents a way to switch off every tool, and a job posting can ask one to run a command ([step 3 section 5.1][s03-command]) |
| "Cost from" for OpenRouter, and for a model on this computer | An OpenRouter row reads "Reported by OpenRouter", and a model on this computer reads "On this computer". A call with no cost reads "Not known", and the footer counts it | The coordinator's ruling, 2026-12-23. Usage drew OpenRouter's z-ai/glm-4.6 as "Not known". OpenRouter reported `usage.cost` on every call that ended, GLM-5.3 Flash included, and the cost of each killed call by its lookup ([run log][or-cost], [kill runs][or-kill]) |
| A run that waits with no question | A run that waits on a provider's hold that posts no Casey message, such as the circuit, a plan's cap or a lost network, reads "Working" in Activity's "How it ended" | Activity draws "Casey asked" for a run that waits, and these holds ask the candidate nothing ([spec 03 section 5.4][s03-holds]) |
| A key past its own limit | Casey's card takes `CaseyFailed`'s form in warn: "Your OpenRouter key reached its own limit", "The key's limit at openrouter.ai is used up. Raise it there and press Try again, or paste another key.", with "Try again", "Paste a new key" and "Show details" | The canvas draws a refused key and a spend limit of the app, and no limit that the provider keeps for 1 key. The words name the provider and its site ([R3.21][R3.21]) |

## 7. Accessibility and language

- Every control is a real `button`, `input` or `select` with an accessible name. An icon-only button has an `aria-label` and a tooltip, as the boards draw them.
- A tooltip that says what a press does or costs opens after the pointer rested on the control for half a second, and at once when the keyboard reaches it. Escape, a press and leaving the control shut it. The control names it in `aria-describedby`, so a screen reader reads it after the name. `ui/src/Hint.tsx` is its 1 component.
- A visible focus ring on every control: 2 px `acc` with a 2 px offset ([section 6][s-notdrawn]).
- The screen tests run axe-core on every screen state and fail on a WCAG 2.2 AA violation (Requirement).
- No string is hard-coded in a component. Arabic sets `dir="rtl"`, and every layout uses logical CSS properties (`margin-inline-start`, `inset-inline-end`) so the mirror is free.
- Every screen works with the keyboard alone.

The app ships 13 UI languages, the old app's locale files in `~/dev/finds-you-jobs/frontend/src/i18n/locales/`. Each select shows a language in its own name, in this order, which follows the canvas's: English first, then by code, then Arabic.

| Code | Name shown |
|---|---|
| `en` | English |
| `de` | Deutsch |
| `es` | Español |
| `fr` | Français |
| `hi` | हिन्दी |
| `it` | Italiano |
| `ja` | 日本語 |
| `nl` | Nederlands |
| `pl` | Polski |
| `pt` | Português |
| `ru` | Русский |
| `zh` | 中文 |
| `ar` | العربية |

## 8. User flows

Each flow is numbered steps that name the screens and controls of [section 4][s-screens]. The canvas draws them as the flow boards `FlowFirstRun`, `FlowBuildProfile`, `FlowAutopilot`, `FlowApplyNow`, `FlowNeedsYou`, `FlowReferral`, `FlowMail`, `FlowPostJob`, `FlowCasey`, `FlowCrash` and `FlowBoards`.

### 8.1 First run

1. Onboarding opens on step 1 ([section 4.2][s-onb]). The candidate picks "The app's language" and "Your country", then presses "Continue".
2. Step 2, "AI model", lists each company with its plan and its API key. The candidate presses "Continue with Claude", or adds a key under "An API key" and presses "Check key".
3. Step 3, "Your resume". The candidate drops a file or presses "Choose a file". The step shows "Reading page 2 of 2", then the profile it read and its 3 checks, and the candidate presses "Continue".
4. A candidate with no resume presses "Fill in my profile by hand" instead. Build my profile's 4 pages end with "Write my resume", then "Use this resume".
5. Step 4, "What you want". The candidate sets titles, places, the right to work, "Where you work", the lowest pay and the job types, then presses "Continue".
6. Step 5, "Google Chrome", shows as done when Chrome was found, and the card goes past it. Otherwise the candidate presses "Download Chrome", installs it, and the step checks itself. "Continue without Chrome for now" goes on with no Chrome.
7. Step 6, "Job-search mailbox", is optional. The candidate presses "Sign in with Google", "Sign in with Microsoft" or "Other mailbox", or "Skip this step". A sign-in opens the provider's page in their browser. That page then says how the sign-in ended, and the step shows the mailbox.
8. Step 7, "LinkedIn", is optional. The candidate presses "Connect LinkedIn" or "Skip this step".
9. Step 8, "Autopilot and schedule". The candidate picks "Yes, apply for me" or "No, only when I press Apply now", how often to look, and the minimum score, then presses "Finish setup". Discover opens, and the first scan starts ([section 8.2][s-flow-scan]).

If the candidate quits during onboarding, the next launch reopens it at the first unfinished step with the answers kept ([R4.28][R4.28]).

### 8.2 A scan fills Discover

1. A scan starts on its schedule, or from "Scan now" on an empty Discover ([section 4.3][s-disc]).
2. Discover's header reads "Scanning, 12 of 19 sources", and the sidebar's Working group shows the row "Job scan" with "12 of 19 sources" ([section 4.1][s-shell]). A press on it shows the steps of the scan beside the page that it reads ([section 4.6][s-live]).
3. Each new job lands in the list with a "New" chip and its score badge.
4. A job at or above the minimum score gets "Queued" and joins the Queue. A job below it stays in Discover.
5. The header turns to "Last scan: 9:00 AM.", and the scan's row moves to Settled.
6. If the scan fails, the header reads "Scan failed.", and the error card sits above the old list with "Scan now" and "Show details".

### 8.3 Apply now

**Built today.** The boards send a form from 1 press. The app takes 2, because a candidate could not tell which press sends ([user walk of 2026-12-26][user-walk], S5). "Start application" in Discover makes the application and its resume, and sends nothing. "Review and send" in the application opens the dialog "Send this application?". It names the job, the company and the site of the form, says what goes out, and says that nobody can take it back after the submit. If My resume changed after the app wrote this one, it says so with "Write it again". "Send to Northwind Robotics" starts the form. Its tooltip says that the app can call the AI model for some answers, and what each call likely costs. "Cancel" sends nothing. The steps below are the boards'.

1. On Discover, the candidate selects a job. Job detail shows the ring, the Fit card and "Safety checks" ([section 4.4][s-job]).
2. The candidate presses "Apply now". The job goes to the top of the Queue, and its application lands in Applications' "Queued" column ([section 4.5][s-apps]).
3. Job detail shows "Autopilot · Tailoring · step 3 of 5" while the resume is tailored, and the card's segments fill.
4. When the form ahead of it ends, the run starts, and its row in Working gets a blue ring. The button reads "Applying now".
5. Autopilot fills the form and reads each answer back, as the live view shows ([section 8.6][s-flow-watch]).
6. Autopilot presses Submit, the point of no return. The status reads "Sent and confirmed" once the confirmation page and the receipt mail prove it.
7. The card moves to "Applied", and its next step reads "Applied".

"Apply now" works the same on a job under the minimum score. The score decides only what autopilot picks by itself (FlowApplyNow).

### 8.4 Apply with referral

1. On Job detail, the candidate presses "Apply with referral". The slot turns to "Queued for autopilot".
2. The application lands in "Seeking referral" on Applications.
3. Referrals, People, lists the people the app found at the company, with a wait pill such as "Applies Dec 17 at 10:05, 2 days after the first ask" ([section 4.7][s-ref]).
4. The asks go out as in [section 8.7][s-flow-ask]. The resume and the cover letter are written during the wait.
5. A yes ends the wait early, and the form names the referrer. With no yes after the wait, the application goes out without a referral.
6. The candidate can press "Apply now" on the wait pill to skip the wait. The popover says "Apply now sends the application at once. Nothing sent can be taken back."
7. The application then runs as in [section 8.3][s-flow-now], from step 4.

### 8.5 A question for the candidate

**Built today.** The application asks its questions itself, because no chat of Casey's exists yet. The questions keep the order of the form through every answer, and a line says how many are left. The last answer queues the form in the same write that keeps the answer, so the app fills in and sends the form with no further press. 1 answer moves every application that waited for that answer alone, and the question names those employers above the press: "Saving an answer also sends your application to Kelpie Pay." Settings, Applicant details says the same. After the save, it names the employers whose form that save sends, as the core read them in the same write: "Saving an answer also sends your application to Kelpie Pay. It starts soon." If the last answer comes while a run ends, the write that ends the run queues the form again. The run starts from the top of the form and not on the same page, because no page stays open while it waits.

A question is its words, its kind of answer, its list of answers and its place among the same words in 1 form. The kinds are text, number, date, month, week, time, date with time, 1 choice and several choices. If 1 of these differs, it is another question with an answer of its own. The field in the app takes the same kind of answer. The second field of a form with the same words carries " (2)". The app never clears or changes an answer that the candidate gave.

If the form refuses an answer, the question opens again with "The form did not take it", the refused answer and the form's own words. The candidate can answer again, or press "Finish it yourself" and then "I sent it myself". From the press on "Finish it yourself", the form is the candidate's: no answer sends it, and the application says so. While the app fills the form, "Finish it yourself" fails with "The app is on this form now. Stop it first, then finish the form yourself." If My resume changed after the app wrote this one, no answer sends the form either. The application says so, with "Write it again". No answer sends an archived application.

The app ticks a required box, such as "I agree to the privacy policy" or "I certify that my answers are true". A box about the right to work, a visa or citizenship gets the answer that the candidate gave, or it is a question for the candidate. The words that the app knows are English only. A required list that asks for consent works the same. It has 1 answer, or a yes and its refusal, such as "I acknowledge" and "I do not acknowledge".

The questions stand in the step of the row that waits too, with 1 button for all of them ([section 4.6][s-live]).

The app also asks when the form refused every answer of its own, so a refused field ends no application. A refused file still ends the run with "Not sent". The steps below are the boards'.

1. The form asks a fact the app doesn't hold, such as the notice period, or shows a puzzle it can't pass. The run stops before it guesses, and its row moves to Needs you with the reason, such as "Stopped at a CAPTCHA".
2. The Casey bubble's badge counts 1 more unread chat, and that chat's face carries the rim dot ([section 4.8][s-casey]).
3. The candidate opens Casey and that chat. Casey shows the question as a card, such as the notice card, or the "Your turn" alert with "Open the live view" and "Stop this application".
4. The candidate answers in the card and presses "Save". An action card reads "Added to your facts", with Undo.
5. The answer lands in Applicant details ([section 4.13][s-facts]), and the run resumes on the same page.
6. For a puzzle, the candidate presses "Open the live view", takes control, solves it, and hands back ([section 8.6][s-flow-watch]).
7. A guess on a sent form shows in Applications' guesses strip. "Check the answers" opens Questions to answer, where "Edit" corrects it for every later form. The sent form keeps the guess.

### 8.6 Watch and take control

1. The candidate opens a run: its row in the sidebar, "Open live view" on a card, or "Watch" on the Queue ([section 4.6][s-live]).
2. The steps stand beside the page. The page has the blue ring, and the line under the step that runs names the question that the app answers.
3. The candidate presses "Take control". The ring goes off, the line reads "Paused while you have control", and the page shows "Your keys and clicks go to this page". Autopilot stops after the field it was on.
4. The candidate types into the page or solves a puzzle.
5. The candidate presses "Hand back". Autopilot reads the page again and carries on from there.
6. "Stop this application" closes the form and leaves it unsent.

### 8.7 A referral ask

1. Referrals, People, lists the people at each queued employer, with "Why the app picked them" and "The ask" ([section 4.7][s-ref]).
2. Autopilot sends each invite with its note. The ask's chip moves from "Found" to "Invite queued", "Invite sent", "Accepted", "Replied, needs you" and "Referred".
3. The candidate presses "Read the note" to open the "Referral ask" dialog, with "The exact words that went out" and its history.
4. Asks lists every ask with its state and next step, with "Stop this ask".
5. With no invite notes left this month, the quota line shows, and each invite goes bare. The ask follows the accept.
6. A pending invite's dialog offers "Withdraw it in LinkedIn" and "Never ask this person again".
7. If LinkedIn signs the candidate out, the banner offers "Sign in to LinkedIn", which opens the sign-in sheet. The waiting asks go out again after the sign-in.
8. If LinkedIn restricts the account, every LinkedIn action pauses until the date LinkedIn named. Applications keep going out without referrals.

"+ Find 10 more people at Northwind Robotics" adds people to a job's group.

### 8.8 Ask Casey

1. The candidate presses the Casey bubble, or "Ask Casey" on Job detail, which opens a chat about that job ([section 4.8][s-casey]).
2. The candidate types in the composer, or presses a chip such as "Who can refer me?", then presses "Send".
3. Casey works. The header reads "Casey · working for 6s", the work log grows, and "Stop Casey" replaces "Send". After a press on it, the chat reads "You stopped Casey."
4. Before work that spends money, Casey shows its plan card and runs it. Each action shows as an action card with "Undo" or "Stop".
5. A rule, such as "never apply to staffing agencies", saves as an action card "Rule saved, 10:12" and a rules card that names "Settings, Applying, Your rules".
6. The model chip picks which model answers this chat. The autonomy chip picks "Autopilot", "No sending" or "Read only" for Casey alone.

### 8.9 Mail changes an application

`FlowMail` draws this flow. The candidate does nothing until step 4.

1. The app reads new mail from senders tied to an application or a sign-in, and lists it in Accounts and codes ([section 4.6][s-live]).
2. During an apply, the app reads a sign-in code from the mailbox and types it. The row shows the step "It wants an email code", and the app gives up after 3 minutes.
3. A receipt confirms the application as applied. A rejection moves its card to "Rejected". An interview invite moves it to "Interviewing" and notifies the candidate ([section 4.5][s-apps]).
4. A coding test becomes the card's next step, "Coding test, due Dec 23", and its notification names the date ([section 6][s-notdrawn]). The candidate takes the test by that date. The app never opens it ([R10.18][R10.18]).
5. Mail the app can't place becomes an unread Casey thread with "Attach to an application" ([section 6][s-notdrawn]). The candidate presses it and picks the application. The application moves, and later mail from that sender matches. [R10.17][R10.17] puts this list in Activity, and section 6 wins.

### 8.10 A job from a LinkedIn post

`FlowPostJob` draws this flow.

1. The candidate turns on "Also find jobs people post on LinkedIn", which is off by default ([section 6][s-notdrawn]).
2. Each scan searches LinkedIn posts for the candidate's titles. A post that links a job the app has adds the poster to that job. A post with no link makes a new job ([R12.24][R12.24]).
3. Discover drops a post that asks for a fee, asks for ID or bank details before an interview, or moves the talk to a chat app. A model check reads the rest.
4. Job detail shows the poster line: "Kavya S.", "Engineering Manager at Meridian Freight since 2021", and the way the post asks the candidate to apply ([section 4.4][s-job]).
5. A link in the post sends the Applier to that page. "Message me" sends the poster 1 LinkedIn message with the resume, counted with the referral asks. A post that asks for email gets the same LinkedIn message, because the app never sends mail from the candidate's address ([R11.21][R11.21]).

### 8.11 A crash or lost network mid-apply

`FlowCrash` draws this flow.

1. The live view shows a page half filled, and the app quits or the network drops.
2. After the restart, the run is still in the Queue at its last confirmed step. The form is gone, so autopilot opens it again and fills from page 1.
3. If Submit was pressed with no proof yet, the row asks "Was it sent?" ([section 4.5][s-apps]). The app never presses Submit again. It reads the mailbox and the site account first, and the candidate can press "Read the page again" or "I know it went in".
4. With no mailbox and no site account, the job stays "Not confirmed" and is never submitted twice (Decision, maintainer, 2026-12-20, the screen review, round 6).
5. In Activity, the candidate opens the run. Its step log shows where it stopped and what the app read after ([section 4.10][s-activity]).

### 8.12 Sign in to a job board

`FlowBoards` draws this flow. It drives the "Sign in" button of the Sources modal.

1. In onboarding's step 1, the candidate picks India as "Your country". That turns on LinkedIn, Naukri and Indeed for India.
2. In Settings, Job search, "Change the 19" opens the Sources modal ([section 4.11][s-settings]). The candidate presses "Sign in" on Naukri. Naukri's sign-in page opens in the modal browser view, and the sign-in stays in the app's Chrome ([R9.11][R9.11]).
3. A board job whose only Apply is the board's own form waits while the candidate is signed out. Casey asks in that job's chat ([R13.16][R13.16]), and the candidate signs in from Casey's message or skips the job.
4. Once signed in, autopilot applies through Naukri's own Apply with the board account, at Easy Apply's pace. It settles by reading Naukri's applied state ([R11.45][R11.45]).
5. The application joins Applications like any other.

<!-- link targets -->
[canvas]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r
[casey-nudge]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/CaseyNudge.dc.html
[casey-nudge-fit]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/CaseyNudgeFit.dc.html
[casey-nudge-new]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/CaseyNudgeNew.dc.html
[casey-stopped]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/CaseyStopped.dc.html
[casey-stopped-work]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/CaseyStoppedWork.dc.html
[discover-countries]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/DiscoverCountries.dc.html
[discover-line]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/Discover.dc.html
[discover-unread]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/DiscoverUnread.dc.html
[sources-countries]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/SetSourcesCountries.dc.html
[sources-off]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/SetSourcesOff.dc.html
[sources-off-dark]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/SetSourcesOffDark.dc.html
[sources-on]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/SetSources.dc.html
[sources-sign-in]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/SetSourcesSignIn.dc.html
[plan-rulings]: ../plans/2026-12-23-step-01-skeleton.md#rulings
[adr-0001]: ../adr/0001-desktop-stack.md
[chatagent]: ../docs/design/product-and-build.md#131-casey-the-chat-agent
[values]: ../VALUES.md
[values-items]: ../VALUES.md#what-we-stand-for
[R1.12]: 01-skeleton.md#r1-12
[R1.14]: 01-skeleton.md#r1-14
[R1.18]: 01-skeleton.md#r1-18
[R1.19]: 01-skeleton.md#r1-19
[R1.20]: 01-skeleton.md#r1-20
[R4.5]: 04-onboarding.md#r4-5
[R4.9]: 04-onboarding.md#r4-9
[R4.28]: 04-onboarding.md#r4-28
[R4.19]: 04-onboarding.md#r4-19
[R5.29]: 05-discovery.md#r5-29
[R5.37]: 05-discovery.md#r5-37
[R5.39]: 05-discovery.md#r5-39
[R5.40]: 05-discovery.md#r5-40
[R5.41]: 05-discovery.md#r5-41
[R6.26]: 06-scoring.md#r6-26
[R6.22]: 06-scoring.md#r6-22
[R6.23]: 06-scoring.md#r6-23
[R6.24]: 06-scoring.md#r6-24
[sp6-26]: 06-scoring.md#r6-26
[R7.1]: 07-tailoring.md#r7-1
[R9.11]: 09-browser.md#r9-11
[R9.17]: 09-browser.md#r9-17
[R10.17]: 10-mail.md#r10-17
[R10.18]: 10-mail.md#r10-18
[s10-built]: 10-mail.md#57-what-is-built
[s10-consent]: 10-mail.md#54-consent
[R11.1]: 11-applier.md#r11-1
[R11.5]: 11-applier.md#r11-5
[R11.21]: 11-applier.md#r11-21
[R11.36]: 11-applier.md#r11-36
[R11.16]: 11-applier.md#r11-16
[R11.46]: 11-applier.md#r11-46
[R11.48]: 11-applier.md#r11-48
[R11.45]: 11-applier.md#r11-45
[R12.1]: 12-linkedin-plugin.md#r12-1
[s12-differs]: 12-linkedin-plugin.md#56-the-ui
[R12.5]: 12-linkedin-plugin.md#r12-5
[R12.13]: 12-linkedin-plugin.md#r12-13
[R12.17]: 12-linkedin-plugin.md#r12-17
[R12.23]: 12-linkedin-plugin.md#r12-23
[R12.24]: 12-linkedin-plugin.md#r12-24
[R12.26]: 12-linkedin-plugin.md#r12-26
[R13.5]: 13-chat-agent.md#r13-5
[s13-ui]: 13-chat-agent.md#54-the-ui
[R13.16]: 13-chat-agent.md#r13-16
[R13.20]: 13-chat-agent.md#r13-20
[R13.21]: 13-chat-agent.md#r13-21
[R13.22]: 13-chat-agent.md#r13-22
[R13.23]: 13-chat-agent.md#r13-23
[R13.24]: 13-chat-agent.md#r13-24
[s13-loop]: 13-chat-agent.md#51-the-loop
[s2-5.9]: 02-store-and-runner.md#59-the-ui
[R3.20]: 03-llm.md#r3-20
[R3.21]: 03-llm.md#r3-21
[s03-command]: 03-llm.md#51-the-module
[d-9.1]: ../docs/design/product-and-build.md#91-the-model-is-the-main-cost
[s03-holds]: 03-llm.md#54-retries-holds-and-the-circuit
[or-cost]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/live-run.txt
[or-kill]: https://github.com/findsyoujobs/findsyoujobs-lab/tree/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/kill
[shell]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/Shell.dc.html
[s7.8]: ../docs/design/browser-and-safety.md#78-risk-signals-and-pauses
[s7.9]: ../docs/design/browser-and-safety.md#79-limits-learned-respected-and-shared
[s13.3]: ../docs/design/product-and-build.md#133-workspaces-in-v011
[browser-6]: ../docs/design/product-and-build.md#1975-coded-errors
[s-values]: #2-where-the-design-disagrees-with-the-values
[s-color]: #31-color
[s-motion]: #33-shape-and-motion
[s-tones]: #35-score-tones-and-labels
[s-screens]: #4-screens
[s-shell]: #41-the-sidebar
[s-onb]: #42-onboarding
[user-walk]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-26-user-walk/report.md
[s7-built]: 07-tailoring.md#56-the-ui
[s6-built]: 06-scoring.md#55-the-ui
[s12-built]: 12-linkedin-plugin.md#56-the-ui
[s5-built]: 05-discovery.md#56-the-ui
[s3-built]: 03-llm.md#57-the-ui
[s-disc]: #43-discover
[s-job]: #44-job-detail
[s11-5.4]: 11-applier.md#54-actions
[s11-5.5]: 11-applier.md#55-the-ui
[s-apps]: #45-applications-and-application-detail
[s-side]: #41-the-sidebar
[R8.23]: 08-tracker.md#r8-23
[R9.4]: 09-browser.md#r9-4
[canvas-rows]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2027-01-01/README.md
[s-live]: #46-the-live-view-and-the-queue
[s-ref]: #47-referrals
[s-casey]: #48-casey
[s-activity]: #410-activity
[s-settings]: #411-settings
[s-facts]: #413-applicant-details
[s-add]: #414-the-2-add-modals
[s-notdrawn]: #6-not-drawn
[s-a11y]: #7-accessibility-and-language
[s-flow-scan]: #82-a-scan-fills-discover
[s-flow-now]: #83-apply-now
[s-apply-referral]: #84-apply-with-referral
[s-flow-question]: #85-a-question-for-the-candidate
[s-flow-watch]: #86-watch-and-take-control
[s-flow-ask]: #87-a-referral-ask
[s2-r2-41]: 02-store-and-runner.md#r2-41
[s2-r2-43]: 02-store-and-runner.md#r2-43
[s2-r2-44]: 02-store-and-runner.md#r2-44
