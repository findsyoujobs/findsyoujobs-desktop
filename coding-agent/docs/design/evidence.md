# Finds you jobs: the old app, the experiments and the references

This file holds sections [3][s3], [14][s14], [15][s15], [16][s16], [17][s17], [23][s23] of the design. Read [the hub][hub] first: it holds the labels, the decisions, the open areas and the terms. The section numbers are the same in every file.

## 3. What the old app taught

The old app, `finds-you-jobs`, is a Tauri desktop shell over a Python backend, with a React frontend that talks to the backend over a local HTTP API [[E1]][ev1]. It works, it keeps shipping, and it shows what each feature must do. It also shows where the hard parts are.

### 3.1 Its numbers

The old app measured these numbers on v0.5.9-beta on macOS (Fact, the old app's own measurements [[E1]][ev1]):

| Measure | Value |
|---|---|
| `.app` size | 252 MB of files, from a 103 MB download. The Python backend is 237 MB of it, and Playwright's bundled Node.js is 128 MiB of that ([[E37]][ev37]) |
| Launch until the backend answers | 1.0 to 1.24 s |
| Backend idle memory, before any browser | 190 to 208 MB |
| Idle CPU per live LinkedIn browser, nobody watching | 12.6% of 1 core |
| Code that only spawns, supervises and cleans up the backend | About 1,300 lines |
| Applier runs on real employer forms | 8 tried, 0 submitted: 2 captchas, 1 LinkedIn login wall, 2 engine errors, 1 click timeout, 2 stuck |
| Fill engines on 140 captured forms, offline | Code alone filled 135 of 140 at $0. A vision model filled 137 at $0.48 a form. The shipped app used neither [[E25]][ev25-roadmapmd64phase3model] |
| Enterprise ATS postings that reach a form with no account | 0 of 167 |
| Reached forms with a captcha widget | 81%, mostly invisible ones |
| Job sources | 20 adapters and a registry of 315 company ATS boards. A full scan made 33,724 fetches and kept 1,346 jobs ([[E1]][ev1] [`status.md`][status] S-C51) |

3 lessons follow, and each is a Requirement here:

1. The engine that wins the benchmark is the engine that ships, and a test asserts the product path calls it.
2. Every document the app writes reaches the employer. The old app wrote a cover letter for every application and attached it to none.
3. The Applier isn't done until it submits on real forms, account walls and captchas included.

### 3.2 Its modules

A read of the old app at commit `b8d05a4` mapped it as 24 modules [[E2]][ev2]. A deep module has a small interface over a lot of behaviour. A shallow module has an interface nearly as big as what it hides.

| Part | Lines | Job |
|---|---|---|
| Tauri shell, Rust | 1,021 | Spawns and supervises the Python backend |
| Python backend `app/` | 23,342 | Routes, runner, store, browser host, chat agent, secrets |
| Python backend `modules/` | 9,364 | Scraper, scorer, tailorer, cover letterer, networker, geo, titles |
| Python backend `packages/` | 11,745 | The Applier loop (4,390) and the GPL LinkedIn worker (7,252) |
| React frontend | 60,329 | 13 locale files are about 23,000 of it. The API client and its generated schema are 13,583 |

9 findings shape the new design:

1. **Every action is inside 1 of 123 HTTP routes.** The new app has 1 actions module with no transport. The UI, Casey, the tests and the phone sync call it the same way.
2. **The process seam is the shallowest thing in the app.** Routes, request types, the TypeScript client and supervision add up to about 23,000 lines, plus 237 MB of frozen Python.
3. **The facts about each of 17 kinds of background work are in at least 9 tables in 5 files.** The new runner takes 1 spec per kind.
4. **The browser has no deep module.** It has no deadline per action, 2 outcomes where 3 are needed, and 3 browser stacks on 2 concurrency models. The deep version is `run(profile, task, deadline) -> outcome`, where the outcome is sent, not sent or unconfirmed.
5. **The old app has 5 copies of its LLM call code.** The writing modules share 1 shape and become 1 writer module.
6. **The scorer makes its caller pick a method.** The deep version is `score(job, candidate, method) -> score`.
7. **The store is a loose set of 155 queries, called from 28 files.** In the new app only the actions and the runner open a transaction.
8. **The old Applier never clicked Submit.** Its loop's terminal states end at `READY_FOR_HUMAN`, and its own comment reads "P1 success is READY_FOR_HUMAN — never 'submitted'" (`packages/jobapplier/types.py:85` at v0.5.9-beta). The app layer marks a run `submitted` only after the candidate's own click is confirmed (`app/registry/apply_op.py:665`). An earlier version of this item said the statuses stop at `ready_for_human` "with no `submitted`", which was wrong for the app layer. The new app submits every clean fill itself: with "Apply on its own" on, autopilot does it, and with the switch off the candidate's Apply now fills and submits in 1 go. v0.1.0 has no `ready_for_review` state and no review mode ([section 18][s18], [spec 11 R11.15][R11.15], maintainer 2026-12-14). <!-- voice-ok -->
9. **Some parts are deep already and worth keeping as product rules:** `Engine.complete`, `scan(config, prefs)` over the source adapters, the place and title pickers, `extract_markdown`, `authorize(action, caller)`, and Casey's tools derived from the action list.

### 3.3 The assumptions under test

The old app, the maintainer's experience and common practice left the project with beliefs about where the hard parts are. Each one shaped a design choice before the project measured anything. So this section lists each one with the test that could refute it.

Each assumption stays on the list after its test, whatever the test found. Sections 4 to 9 take each problem in turn and reports what happened to its assumptions. [Section 17.2][s17.2] counts what changed.

The last column uses 5 states:

- **Held.** A test that could have refuted it didn't.
- **Overturned.** A test refuted it.
- **Narrowed.** It holds only under a condition the test found.
- **Open.** A test ran, and the result doesn't decide it.
- **Untested.** No test has run yet.

**Finding jobs ([section 4][s4])**

| # | We assumed | Why we believed it | What would refute it | What the test found | Now |
|---|---|---|---|---|---|
| <a id="as1"></a>AS1 | The large job boards (Indeed, Glassdoor, Naukri) block a program, so the app needs a borrowed key or a hosted scraper | Indeed answered 403 and Naukri's API 406 to the old app [[E22]][ev22] | A program reads their pages without a block | Plain HTTP got 403 on every job page. Real Chrome read 150 pages on each job board with no pause and 0 blocks, and every Cloudflare box cleared with 1 click ([X30][x30]). Indeed's first signed-in run stopped at 100 pages only because the runner was started with a cap of 100. Its rerun of 2026-11-04 read 150 of 150 with 0 blocks ([section 4.4][s4.4]) | Narrowed: real Chrome, not HTTP. 1 day measured |
| <a id="as2"></a>AS2 | LinkedIn's signed-out tier is too rate-limited for daily volume | An HTTP 429 on 1 or 2 of 5 pages after a signed-in run ([L9][l9]) | 1,000 job pages a day from 1 IP with few refusals | 904 of 916 job pages answered on day 1, 644 of 667 on day 2, 0 walls ([X27][x27]) | Overturned, for 2 days |
| <a id="as3"></a>AS3 | A job found on LinkedIn leads the app to the employer's form | The old app's discovery design [[E22]][ev22] | Signed-out pages that hide the employer's address | 0 of 664 off-site jobs show it signed out ([X27][x27]) | Overturned, signed out |
| <a id="as4"></a>AS4 | A hand-picked registry of 315 ATS boards covers a candidate's market | The old app's registry [[E22]][ev22] | A coverage sample that finds many jobs outside it | No sample yet ([section 4.6][s4.6]) | Untested |
| <a id="as32"></a>AS32 | Following a job board's Apply link to learn the employer's address has no side effect | It only opens a page | A job board that records the click | Naukri logged 4 applies from 5 clicks and scored them against the profile ([X30][x30]) | Overturned, on Naukri |
| <a id="as33"></a>AS33 | Every link on a result page is a job a person could open | The page lists jobs | Links no person can see | Each Indeed result page holds 1 hidden job link with a patterned key, 7 seen ([X30][x30]) | Overturned, on Indeed |
| <a id="as5"></a>AS5 | A search engine can replace a site's own search | The old app's Brave lane [[E22]][ev22] | Engines that refuse, or return closed jobs | Google refused, Bing ignored `site:`. Brave's job results: 1 of 59 on the job boards' first pages, 3 of 10 still live ([X28][x28], [X30][x30]) | Overturned, for job board jobs |

**Submitting forms ([section 5][s5])**

| # | We assumed | Why we believed it | What would refute it | What the test found | Now |
|---|---|---|---|---|---|
| <a id="as6"></a>AS6 | Bot detection is what stops a program from submitting | The old app's 8 live runs: 2 captchas, 1 login wall, 0 submits ([section 3.1][s3.1]) | Real forms that submit with no challenge, and stops for other reasons | 4 of 9 submitted with 0 challenges. The other 5 stopped on a missing fact ([X26][x26]) | Overturned, for this sample |
| <a id="as7"></a>AS7 | A resume holds the facts a form needs | The old app's profile held name, contact, links, authorization, pay and notice | Required questions the resume can't answer | 170 of 300 Greenhouse jobs require such a fact ([X29][x29]) | Overturned |
| <a id="as8"></a>AS8 | Lever scores the input before the submit, so a program draws its hCaptcha | 1 program submit drew it, and the maintainer's click didn't ([X12][x12] round 2) | Program submits with no challenge | 1 challenge in 6 program submits ([X24][x24], [X26][x26]) | Overturned |
| <a id="as9"></a>AS9 | Workday's account per employer is a wall | 0 of 167 enterprise postings reached a form with no account ([section 3.1][s3.1]) | A program that creates and uses the accounts | 4 of 4 accounts created, and 1 Workday application submitted ([X10a][x10a], [X26][x26]) | Overturned |
| <a id="as10"></a>AS10 | Code fills most of a form for $0 | 135 of 140 captured forms, offline [[E25]][ev25-roadmapmd64phase3model] | Live forms where code misfills | 9 fill faults on 9 live forms, each found by read-back ([X26][x26]) | Narrowed: offline counts don't carry to live forms |
| <a id="as11"></a>AS11 | A page that shows success means the action succeeded, and a page that doesn't means it failed | The usual way to read a web form | An action whose page and outcome disagree | A Workday create showed only the sign-in form after it succeeded ([X10a][x10a]) | Overturned |

**Asking for referrals ([section 6][s6])**

| # | We assumed | Why we believed it | What would refute it | What the test found | Now |
|---|---|---|---|---|---|
| <a id="as12"></a>AS12 | A search card's Connect lets the app invite with no profile view | 8 of 8 Connect links on 1 search page opened the form ([X17][x17]) | Members whose cards carry no Connect | 0 of 5 named 3rd-degree members had Connect on a card. The profile's "..." menu had it for 4 of 5 ([section 6.4][s6.4]) | Narrowed |
| <a id="as13"></a>AS13 | If the driver dies before it reads the result, the send didn't happen | A send isn't done until it's confirmed | A send that lands after a crash | The invite landed with the driver killed 300 ms after the click ([section 6.4][s6.4]) | Overturned |
| <a id="as14"></a>AS14 | LinkedIn takes only trusted input, so a content script can't send | Untrusted events are a known bot signal, and a detector flagged them ([X21b][x21b]) | An invite sent by untrusted clicks | 1 invite sent and settled ([section 6.4][s6.4]) | Overturned, for 1 invite |
| <a id="as15"></a>AS15 | Search attribution needs a real human click | It is made at the click ([X15][x15]) | A program that makes the same 3 parts | `window.open` with CDP's user activation matched a Cmd-click on every field ([X22][x22]) | Narrowed: whether LinkedIn compares the parts is unknown |
| <a id="as16"></a>AS16 | Any invite needs only the Connect button | The usual LinkedIn flow | A form that demands more | 1 of 5 members' forms demanded their email ([section 6.4][s6.4]) | Narrowed |
| <a id="as17"></a>AS17 | A search engine can find people at a company signed out | It finds public profiles | Engines that refuse | Google found 12 to 13 a company, mostly people LinkedIn's own search didn't list. Bing and DuckDuckGo refused ([X28][x28]) | Narrowed: Google only |

**Keeping accounts safe ([section 7][s7])**

| # | We assumed | Why we believed it | What would refute it | What the test found | Now |
|---|---|---|---|---|---|
| <a id="as18"></a>AS18 | Job sites catch headless Chrome | Indeed, Glassdoor and SmartRecruiters blocked stock headless | A headless setup that passes | With 3 defects fixed, headless matched real Chrome on every check ([L5][l5]), and walked LinkedIn with 0 walls ([section 15.11][s15.11]) | Narrowed: the sites caught the defects, not headless itself |
| <a id="as19"></a>AS19 | Stealth patches lower detection | Common practice in scraping | A patched browser that reads worse | Electron with "Electron" removed from its user agent got a challenge, and plain Electron passed ([L6][l6]) | Overturned, for 1 site |
| <a id="as20"></a>AS20 | An engine inside the app can hold the LinkedIn session | It runs the same pages | LinkedIn ending the session | LinkedIn ended it within 10 s in Electron and in WKWebView ([L7][l7]) | Overturned |
| <a id="as21"></a>AS21 | Stock Playwright is safe to drive Chrome | The old app shipped it | A detector that catches it | 1 public detector caught its `Runtime.enable` ([L2][l2]) | Overturned |
| <a id="as22"></a>AS22 | An extension is invisible to LinkedIn | Extensions run inside Chrome | A list of extensions LinkedIn checks | LinkedIn's feed script lists 4,934 IDs, 16 of 22 job-tool extensions among them ([X21p][x21p]) | Overturned, for store extensions |
| <a id="as23"></a>AS23 | A VPN protects the candidate | Common advice | More challenges over the VPN than from home | Cloudflare challenged 6 to 8 job boards over the VPN that loaded from home ([L13][l13]) | Overturned |
| <a id="as24"></a>AS24 | A session copied into the app's own Chrome profile gets signed out | Copying moves the session to a new client | Copies that keep working | Copies in Chrome and Chromium kept working ([R4][arm-r4], [R6][arm-r6]). [X14][x14] checks it daily | Held so far |
| <a id="as25"></a>AS25 | DataDome is a large risk | It blocked [R1][arm-r1] after a busy day ([L14][l14]) | A census that finds it rare | 0 of 46 job hosts, 0 of 13 APIs and 0 of 37 ATS pages ([L14][l14]) | Narrowed |

**Leaving the screen alone ([section 8][s8])**

| # | We assumed | Why we believed it | What would refute it | What the test found | Now |
|---|---|---|---|---|---|
| <a id="as26"></a>AS26 | Hidden browser work stalls | Chrome's documented throttling [[20]][r20] | Hidden pages at full speed | True by default. 1 flag or 1 CDP command keeps 60 frames a second ([L18][l18], [X25][x25]) | Held, and fixed |
| <a id="as27"></a>AS27 | Headless avoids the throttling | It draws no window | Headless slowing down | Headless slowed when the display slept ([X5][x5]) | Overturned |
| <a id="as28"></a>AS28 | Only a browser fork can keep the screen free | BrowserOS did it with a patch ([section 8.3][s8.3]) | Stock Chrome doing the same | Stock Chrome does 3 of BrowserOS's 4 mechanisms. A tab opened by a page action still takes the screen ([X25][x25] to [X25d][x25d]) | Narrowed |

**Cost and product form (sections [9][s9] and [10][s10])**

| # | We assumed | Why we believed it | What would refute it | What the test found | Now |
|---|---|---|---|---|---|
| <a id="as29"></a>AS29 | The model costs about $0.78 a resume | The old app's measured tailor cost [[E23]][ev23] | A direct call that costs much less | A token estimate gives about $0.09 on Opus 5.5. The CLI adds 2 to 3 times the prompt ([section 9.1][s9.1]). No direct call measured | Open |
| <a id="as30"></a>AS30 | A ready-made agent in the candidate's browser can do the job | Claude in Chrome and others act on any page | Gaps on real forms | 5 real submits, but it took the screen, couldn't attach a file, and kept no record ([X12][x12]) | Narrowed |
| <a id="as31"></a>AS31 | A desktop app is the right form | The maintainer's decision | A form that meets more needs | Only the desktop app is measured to meet [N4][n4], [N6][n6], [N7][n7], [N8][n8] and [N10][n10] together ([section 10.1][s10.1]) | Held, on the needs measured |
| <a id="as34"></a>AS34 | Applying on the large job boards (LinkedIn Easy Apply, Indeed, Naukri, Seek) needs code written per job board, because a general browser agent gets blocked or fails there | The old app wrote 1 adapter per source, and its Applier submitted 0 of 8 forms [[E1]][ev1] | General agents that apply on the job boards at volume, with few blocks, settled submits and a record | OpenClaw's "job-auto-apply" skill lists about 6,000 downloads for LinkedIn, Indeed, Glassdoor, ZipRecruiter and Wellfound (Fact (vendor)). [X34][x34]: 10 public reports of own use, 6 with a number, 0 restrictions, 0 that say how a submit was confirmed. Real Chrome read 4 job boards with 0 blocks ([X30][x30]). General agents submitted 7 ATS forms ([X12][x12]), and none was tried on a job board's own apply flow in the lab | Open: "blocked" is not supported, "fails" is untested ([X33][x33]) |

**Assumptions the design relied on without stating them (found by the review of 2026-11-02)**

| # | We assumed | Why we believed it | What would refute it | What the test found | Now |
|---|---|---|---|---|---|
| <a id="as35"></a>AS35 | The candidate's machine behaves like the lab's | Every run used 1 Mac, an M4 Pro with 14 cores ([section 16][s16]) | A 4-core Windows laptop with 8 GB where fills, guards or hidden windows fail | No run off this Mac | Untested |
| <a id="as36"></a>AS36 | A mailbox made fresh for the job search costs the candidate nothing | It keeps job mail apart ([section 5.2][s5.2]) | An ATS that trusts an old address more | Greenhouse names "an email address older than one year" as a sign of a real person (Fact (vendor) [[44]][r44]). The maintainer ruled the age irrelevant on 2026-11-04 | Untested in the lab |
| <a id="as37"></a>AS37 | Signed-out discovery on the home IP puts no account at risk | No account is signed in ([section 4.3][s4.3]) | A signed-in account that draws more checks after a busy signed-out day on the same IP | [L9][l9] tied signed-out 429s to a signed-in run on 1 IP | Untested |
| <a id="as38"></a>AS38 | A fresh browser profile scores like an old one at an invisible captcha | Every lab profile was fresh, and [X2][x2] gave every arm 0.9 on a demo key | Lower scores for a new profile on a real site's key | [X38][ev-x38], on a production reCAPTCHA v3 key from the home IP: profiles with the aged profile's cookies scored 0.9 in 6 of 6 checks, and profiles without them in 1 of 6 (fresh: 0.3, 0.3, 0.7, 0.7) | Overturned, for reCAPTCHA v3 on 1 key |
| <a id="as39"></a>AS39 | Every install looks like a different person | Each runs on its own machine and IP | The same key rhythm across installs: the input generator fits 1 person's hand ([L12][l12]) | Not measured. A builder with 150 users names this exposure ([section 7.5][s7.5]) | Untested |
| <a id="as40"></a>AS40 | Every second factor arrives by email | The mailbox reads codes ([section 4.9][s4.9]) | A form or sign-in that sends a code by SMS or asks for an authenticator app | Not searched | Untested |

**Assumptions found by the audit of 2026-11-04**

The maintainer asked on 2026-11-04 whether the design had left any area unexplored before the architecture lean. The audit read every section against what the lab had measured, and found these 8.

| # | We assumed | Why we believed it | What would refute it | What the test found | Now |
|---|---|---|---|---|---|
| <a id="as41"></a>AS41 | Each application the app sends raises the candidate's odds of an interview | The design counts submits, and [`VALUES.md`][values] sets no limit on them | Fewer interviews per application than the candidate gets by hand, or an employer that turns the candidate down for applying often | In about 24 hours after [X36][ev-x36] and [X39][ev-x39], 69 Greenhouse submits drew 2 assessment invites (HackerRank, Agoda) and 5 rejections at 3 employers. Both of BitGo's rejections came at 00:30 UTC, and Sigmoid's 2 came 4 minutes apart (Fact (lab), the agent's read of the mail subjects on 2026-11-04). No by-hand baseline exists | Untested |
| <a id="as42"></a>AS42 | The app applies to each job once, wherever it found it | Duplicates are marked and never merged ([section 4.5][s4.5]) | 1 job applied to twice, such as through LinkedIn Easy Apply and the employer's ATS | No rule ties a duplicate's apply to its twin. Not measured | Untested |
| <a id="as43"></a>AS43 | Several applications at 1 employer do no harm | X36 sent up to 3 per employer | An employer that caps applications per candidate, or rejects them together | BitGo and Sigmoid each rejected 2 applications together (AS41). 2 is too few to say whether a second application costs anything | Untested |
| <a id="as44"></a>AS44 | No form holds a question meant to catch a program | Not stated anywhere | A question that tells an AI to reveal itself, or a hidden field only a program fills | 0 of 2,115 stored fields ask it: X36's 1,863 Greenhouse questions and X42's 252 fields. 15 ask about the candidate's own AI skills. The app's page reader skips undrawn fields, where such a trap would sit (Fact (lab), 2026-11-04) | Held, for this sample |
| <a id="as45"></a>AS45 | The model's answers on a form are as true as its documents | The fact gate checks documents ([section 5.6][s5.6]) | A planned answer that states a skill, number or date the resume and facts don't hold | No code gate checks form answers. The agent read X39's and X42's plans by hand, and found the 1 suspect claim, "LLM providers: Gemini, Llama", in the resume | Untested |
| <a id="as46"></a>AS46 | A field keeps its id between the plan and the submit | Greenhouse's API names held from plan to submit in [X36][ev-x36] | An id that changes on each page load | Workday and SmartRecruiters number their ids per page load ([X42][ev-x42]) | Overturned, on 2 ATSs |
| <a id="as47"></a>AS47 | A form shows all its fields when it opens | Greenhouse's API lists every question ([X29][x29]) | A field that appears only after an earlier answer or the resume upload | SmartRecruiters drew a required "Title" only after the resume upload, and Workday draws its experience blocks from its own resume parse ([X42][ev-x42]) | Overturned |
| <a id="as48"></a>AS48 | The ATSs the lab tested stand for the market | Greenhouse, Workday and Lever hold 52.1% of Jobscan's sample [[10]][r10] | A large ATS whose form the loop can't finish | iCIMS holds 14.4% of the same sample [[10]][r10], and the lab has never opened an iCIMS form. Nor has it opened SuccessFactors, Oracle, Taleo, Eightfold, Phenom, Workable, BambooHR, or the Indian ATSs Darwinbox, Keka and Zoho Recruit ([section 5.1][s5.1]) | Untested |

## 14. Method

The lab asked 1 question per experiment: what does a site see when a program drives the browser, and which of those signals costs the candidate an application or an account?

**The setup.** 1 Mac (Apple M4 Pro, macOS 26.6), Chrome 155 and then 156, the maintainer's home IP in India, and 1 commercial VPN for [X8][x8]. LinkedIn runs used a test account made for the lab, never the maintainer's own. Real applications used the maintainer's real details and a lab mailbox the app's mail reader can read. The runner scripts are in [`evidence/2026-10-19-browser-detection-lab/runner/`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/runner). Raw output that holds the home IP or the test account stays out of the repo, in `~/.findsyoujobs-lab/out/`.

**What the lab sent.** On LinkedIn, 5 connection requests, each withdrawn, with the maintainer's go ([section 15.5][s15.5]). On 2026-11-03, 10 more invites with no note, kept and not withdrawn, from the test account, and on 2026-11-04 1 referral message to a member who accepted ([X37][ev-x37]). On employer forms, real applications to jobs the maintainer would take, with the maintainer's go, each listed in sections [5.3][s5.3], [15.2][s15.2] and [15.6][s15.6], and 1 Seek Quick apply ([section 13.4][s13.4]). In Workday, 4 accounts ([section 5.2][s5.2]). On Naukri, 5 clicks on "Apply on company site", which Naukri recorded as 4 applications ([section 4.4][s4.4]). Nothing else.

### 14.1 The experiments

An experiment (X) tests 1 question. The lab numbered the experiments in the order it planned them.

| X | What it measures | State | Proof |
|---|---|---|---|
| [X1][x1] | The values page scripts and detector pages read, per arm | Ran | [[E6] section 6][ev6-6], [`x1-results.md`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/x1-results.md) |
| [X2][x2] | Invisible bot scores (reCAPTCHA v3, Turnstile) | Ran. Every arm scored 0.9 | [[E6] section 6.3][ev6-6.3] |
| [X3][x3], [X3w][x3w] | The first load on 11, then 95 job and ATS pages | Ran | [[E6] section 6.2][ev6-6.2], [`x3-results.md`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/x3-results.md) |
| [X4][x4], [X4r][x4r] | The mouse, wheel and key event stream. [X4r][x4r] reran it with the hand's numbers | Ran. [X4r][x4r] passed the login test 2 of 2 | [[E6] section 6.4][ev6-6.4] |
| [X4h][x4h] | The maintainer's own hand on the same detector, as the human baseline | Ran. "You are human!" | [[E6] section 6.4][ev6-6.4] |
| [X4p][x4p] | [AR7][ar7]'s primer step for OS mouse input | Ran. 10 of 10 background clicks arrived, cursor unmoved | [[E26]][ev26-ar7primerjson] |
| [X5][x5] | The frame rate when another app covers the agent's window, under the macOS full-screen mode, and under the screen lock | Ran | [[E6] section 6.1][ev6-6.1], [[E17]][ev17] |
| [X6][x6] | LinkedIn signed in, per arm | Ran | [[E6] section 6.5][ev6-6.5] |
| [X7][x7] | LinkedIn's signed-out job search, 3 clients | Ran | [[E6] section 6.6][ev6-6.6] |
| [X8][x8] | The VPN against the home IP, and what leaks | Ran | [[E6] section 6.7][ev6-6.7] |
| [X9][x9] | A Linux container browser's machine values | Ran | [[E6] section 6.8][ev6-6.8] |
| [X10][x10], [X10a][x10a] | Workday sign-in and account creation | Ran. 4 of 4 creates | [[E6] section 6.9][ev6-6.9] |
| [X11][x11] | LinkedIn signed in over a VPN | Deferred by the maintainer | |
| [X12][x12] | Ready-made agents filling and submitting real forms | Ran in 3 rounds. 7 agent submits, 1 by the maintainer's click | [[E10]][ev10] |
| [X13][x13] | What a run does when the candidate touches its page | Ran. 4 guards caught 5 kinds of touch | [[E33]][ev33-x13candidatetouchesaru], [section 8.4][s8.4] |
| [X14][x14] | A copied LinkedIn session while the machine changes, over 14 days | Running since 2026-10-24. On 9 of the 11 days to 2026-11-03, the daily check read the session alive with no restriction. On 2026-11-01 and 2026-11-02 the check's probe hung on a window that drew no frames and failed with `SyntaxError: "[object Object]" is not valid JSON`, so those 2 days are unread. Fixed on 2026-11-04, and the 2 lost drifts run again: 6 ticks remain, back, resize, tz, none, update and update [[E37]][ev37] | [[E9] section 9][ev9-9] |
| [X15][x15] to [X20][x20] | How LinkedIn sees the referral, posts and job-search flows | Ran, read-only | [[E9] section 10][ev9-10] |
| [X16r][x16r], [X17c][x17c], [X18b][x18b] | [X16][x16] and [X17][x17] rerun with screenshots, and the post's link 3 ways | Ran | [[E20]][ev20-x17longwaitsmd] |
| [X21][x21], [X21p][x21p] | An extension with `chrome.debugger` ([AR4][ar4]), and LinkedIn's extension list | Ran | [[E11]][ev11] |
| [X21b][x21b] | An extension with content scripts only ([AR5][ar5]) | Ran | [[E12]][ev12] |
| [X22][x22] | Search attribution produced by a program | Ran | [[E19]][ev19] |
| [X24][x24] | Whether Lever's captcha depends on who clicks Submit | Ran. 4 real submits, 0 challenges | [[E13]][ev13] |
| [X25][x25], [X25b][x25b], [X25c][x25c], [X25d][x25d] | Focus emulation, minimized windows, and following links without taking the screen | Ran | [[E14]][ev14], [`runner/x25*.mjs`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/runner) |
| [X26][x26] | The app's own path on real forms | Ran. 4 of 9 submitted | [[E15]][ev15] |
| [X27][x27] | LinkedIn's signed-out job search at 1,000 job pages a day | Days 1 and 2 ran | [[E21]][ev21] |
| [X28][x28] | Search engines as a signed-out way to find people | Ran | [[E16]][ev16] |
| [X29][x29] | The required questions on 300 Greenhouse forms in India | Ran | [[E15]][ev15-x26ownpathsubmitsmdx29] |
| [Q-CONNECT-TEST][q-connect], the 5 invites | 6 invites over 5 send paths, each settled by reading and withdrawn | Ran | [[E18]][ev18] [[E28]][ev28] |
| [X30][x30] | The large job boards (Indeed, Glassdoor, Naukri, Seek) in real Chrome signed in and signed out, and 8 search engines' `site:` results for the same jobs | Ran | [[E29]][ev29] |
| [AR3][ar3], [AR8][ar8] | The attach path, and AppleScript reads | Ran | [[E26]][ev26-ar8appleeventslog] |
| [AR3][ar3] daily | The attach path on the maintainer's real daily Chrome | Ran, detector pages only. LinkedIn refused by the permission check | [[E33]][ev33-ar3dailychromemd] |
| [X31][x31] | 10 application forms at once as tabs of 1 window in 1 profile | Ran | [[E30]][ev30] |
| [X32][x32] | What a page's own scripts can read of [X31][x31]'s setup | Ran | [[E30]][ev30] |
| [X33][x33] | Job board apply flows, code per job board against a general loop | Not run. It sends real applications | [Section 13.4][s13.4] |
| [X34][x34] | How many people say they apply through general agents | Ran on Reddit and X. 10 reports of own use | [[E34]][ev34], [section 13.4][s13.4] |
| X29b | [X29][x29] rerun live against the maintainer's new facts | Ran 2026-11-03. 112 of 321 jobs need nothing the profile lacks | `runner/py/x29b.py`, [section 5.4][s5.4] |
| X35 | [L14][l14] alone: CareerBuilder's search in real Chrome from the home IP, 1 load every 15 s, until DataDome's first block | 2026-11-03: 0 blocks in 600 loads. 29 loads in a row hit Chrome's error page, cause unknown |  `runner/x35.mjs` |
| X36 | The app's own loop on Greenhouse, unattended: the model plans every answer before the page opens, and code fills, reads back and submits | Ran 2026-11-03. 63 of 64 submitted, 49 on the first try, 0 captchas | [X36 evidence][ev-x36], [section 5.3][s5.3] |
| X37 | Invites kept with no withdraw, then the referral ask after each accept | 10 invites sent 2026-11-03. 4 accepted within 21 hours. 1 ask sent and seen in its thread. 3 asks did not go out: each was typed into a second chat box beside the window left open from the first send, and its Send click did not send it | [X37 evidence][ev-x37], [section 17.3][s17.3] |
| X38 | The reCAPTCHA v3 score and the sign-ins per profile route: fresh, aged, a full copy, AR2 and X36's profile | Ran 3 times on 2026-11-04. Fresh 0.3 or 0.7 in 6 checks, and every profile with the aged cookies 0.9 in 8 checks | [[E41]][ev41] |
| X39 | Greenhouse submits through the aged profile and its copy | Ran 2026-11-04. 6 of 6 submitted, 3 per route, each with its receipt mail. AR3's submits wait for an allow rule | [[E41]][ev41] |
| X40 | The lab's CDP client on Chrome, Brave, Edge, Opera, Vivaldi and Arc | Ran 2026-11-04. 5 of 6 pass every check. Arc needs an account sign-in first | [[E41]][ev41] |
| X42 | X36's loop on Lever, Ashby, SmartRecruiters and Workday, read from the page, through the aged profile | Ran 2026-11-04. 5 of 5 submitted on Lever and 5 of 5 on Ashby, each confirmed by its page. 0 on SmartRecruiters and Workday, whose dry runs stopped on page 1 and page 4 | [X42 evidence][ev-x42], [section 5.3][s5.3] |
| X30 rerun | Indeed signed in, to 150 pages | Ran 2026-11-04. 150 of 150, 0 blocks, 3 boxes each cleared by 1 click | [Section 4.4][s4.4], `~/.findsyoujobs-lab/out/x30-indeed-150.log` |
| The audit's checks | A scan of 2,115 stored form fields for questions meant to catch a program, the mailbox's replies to 69 submits, and 1 form's model cost | Ran 2026-11-04. 0 traps, 2 assessment invites and 5 rejections in about 24 hours, $0.065 to $0.080 a form through the CLI | [AS41][as41], [AS44][as44], [section 9.1][s9.1] |

### 14.2 The arms

An arm is 1 way to run a browser: 1 engine, started 1 way, controlled 1 way. R is real Chrome and other Chromium browsers, E an engine inside an app, H an HTTP client, D a container. 25 arms ran. The full flag set per arm is in [`runner/arms.mjs`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/runner/arms.mjs).

| Arm family | What it is | Architecture |
|---|---|---|
| R0 | Chrome opened by a person, with no debugging port. The control arm | None |
| R1, R2, R2f | The lab's CDP client driving real Chrome: a normal window, then off-screen windows, then off screen with the full-speed flag | [AR1][ar1] |
| R1fe | R1 with focus emulation on each tab | [AR1][ar1] |
| R3, R3b, R3c, R3x | The old app's headless engine, its variants, and the fixed version R3x | [AR1][ar1] headless |
| R4 | Real Chrome through stock Playwright | The old Applier |
| R5, R6 | Playwright's bundled Chromium, with browser-use's flags and stock | browser-use, Skyvern |
| R7, R8 | `chrome-headless-shell` and `--headless=new` | Scrapers |
| R9a, R9b, R9c | nodriver, Patchright, Camoufox | Stealth drivers |
| R1d | The lab's client attached to a running Chrome | [AR3][ar3] |
| R11, R12, R13 | Brave, Comet, BrowserOS | [AR12][ar12], or a fork |
| E1, E1u, E2 | Electron, Electron with "Electron" removed from its user agent, WKWebView | [AR9][ar9] |
| H1 | Plain `curl`, and `curl_cffi` copying Chrome's handshake | [AR10][ar10] |
| [D1][arm-d1] | Chrome in a Linux container | [AR11][ar11]'s machine |

## 15. Results

### 15.1 The 18 findings

The findings keep the lab report's numbers, [L1][lab-l1] to [L18][lab-l18] [[E6]][ev6].

1. <a id="l1"></a>**Real Chrome driven by the lab's own CDP client looks like a person's Chrome ([L1][lab-l1]).** [R1][arm-r1] and [R2][arm-r2] match [R0][arm-r0] on every value a page can read except the window size. They pass every detector page and all 11 first loads, and [R1][arm-r1] walked LinkedIn on 3 days with no wall. Fact (lab), 1 machine, 1 load per page.
2. <a id="l2"></a>**Stock Playwright is caught by a CDP check ([L2][lab-l2]).** Playwright turns on CDP's Runtime domain for every page, which 1 public detector catches on Chrome 155. The lab's client, nodriver and Patchright never turn it on, and they pass. Fact (lab), 1 detector.
3. <a id="l3"></a>**A first load blocks on 2 things: a `HeadlessChrome` user agent, and a handshake no browser sends ([L3][lab-l3]).** The values detector pages print blocked nothing at the first load. Fact (lab), 11 pages.
4. <a id="l4"></a>**Discovery on these 11 pages needed no browser ([L4][lab-l4]).** [X30][x30] later found that the large job boards refuse a copied handshake on job pages ([section 4.4][s4.4]). `curl_cffi`, copying Chrome's handshake, passed all 11 first loads and lost 8 of 86 pages from home, where [R1][arm-r1] lost 8 of 93. Over the VPN it lost 16 of 86. Fact (lab).
5. <a id="l5"></a>**The old app's headless engine had 3 defects. With them fixed, [R3x][arm-r3x] matches real Chrome on every check ([L5][lab-l5]).** The fixes: the lab's CDP client in place of Playwright, Chrome's component updater left on, and a real screen size set with `--screen-info`. 1 difference remains: on a 120 Hz display [R3x][arm-r3x] draws 60 frames a second where [R1][arm-r1] draws 120. [R3x][arm-r3x] later walked LinkedIn with 0 walls ([section 15.11][s15.11]). Fact (lab).
6. <a id="l6"></a>**A partial disguise read worse than none ([L6][lab-l6]).** Electron with "Electron" removed from its user agent got a challenge, and plain Electron passed. [E1u][arm-e1u]'s other values still said Chromium and Electron. Fact (lab) for the 1 site.
7. <a id="l7"></a>**LinkedIn ended the session when Electron or WKWebView presented a copy of it ([L7][lab-l7]).** [Section 7.4][s7.4]. Fact (lab), 1 run each.
8. <a id="l8"></a>**A copied session carries the old device's ID ([L8][lab-l8]).** [R1][arm-r1], [R4][arm-r4] and [R6][arm-r6] sent LinkedIn the same HUMAN device ID and the same `DFP_WEB` session ID. Fact (lab) for the shared ID, Hypothesis for the risk.
9. <a id="l9"></a>**LinkedIn's signed-out job search limits by IP and request rate ([L9][lab-l9]).** Right after a signed-in run, real Chrome, `curl_cffi` and plain `curl` each got an HTTP 429 on 1 or 2 of 5 pages. At other times all 5 pages answered. The client made no difference. Fact (lab), 15 requests a run.
10. <a id="l10"></a>**Public score pages can't separate the arms ([L10][lab-l10]).** reCAPTCHA v3's demo gave 0.9 to every arm. Fact (lab).
11. <a id="l11"></a>**A cloud-style container fails on its machine values alone ([L11][lab-l11]).** Software WebGL, `HeadlessChrome`, `webdriver` true, an 800x600 screen. Fact (lab), 1 container.
12. <a id="l12"></a>**The human-shaped input stream passes 1 detector once it takes the hand's numbers ([L12][lab-l12]).** The first version passed the mouse-leak check, and a server-side rule at 1 detector flagged it. The maintainer's own input passed that rule. The generator then took the hand's whole-number wheel deltas, 136 ms key holds and 40% key overlap, and passed with every flag false, 2 of 2. Which change the rule reads is unknown. Fact (lab), 1 detector.
13. <a id="l13"></a>**Over the VPN, Cloudflare challenged real Chrome at 6 to 8 job boards that loaded from home ([L13][lab-l13]).** Every ATS page loaded on both exits. Fact (lab).
14. <a id="l14"></a>**DataDome blocked [R1][arm-r1] after a busy day on the home IP ([L14][lab-l14]).** About 400 lab page loads went out from that IP that day. A census then found DataDome on 0 of 46 hosts in the old app's 1,637 jobs, 0 of 13 source APIs and 0 of 37 ATS pages. That puts DataDome's share of target hosts at about 6.5% at most, with 95% confidence. Fact (lab).
15. <a id="l15"></a>**The VPN leaked nothing, and the IP databases disagreed on where it is ([L15][lab-l15]).** Fact (lab), 1 exit.
16. <a id="l16"></a>**Chrome 155 crashes on a fresh profile unless it starts with `--no-first-run` ([L16][lab-l16]).** 4 of 8 launches crashed without the flag, 0 of 8 with it. Fact (lab), with a Fisher's exact test.
17. <a id="l17"></a>**The lab's driver creates Workday accounts ([L17][lab-l17]).** [Section 5.2][s5.2]. Fact (lab), 4 tenants.
18. <a id="l18"></a>**A covered window slows down, and 1 Chrome flag or 1 CDP command prevents it ([L18][lab-l18]).** [Section 8.2][s8.2]. Fact (lab).

### 15.2 X12: ready-made agents on real forms

Each agent got the maintainer's facts and a real job (Fact (lab) [[E10]][ev10]):

| Round | Agent | Submitted | Note |
|---|---|---|---|
| 1 | Claude in Chrome, in the maintainer's Chrome profile | MongoDB, Databricks, Okta (all Greenhouse) | The extension can't attach a local file, so the lab attached the resume by a real click |
| 1 | Comet, Opera Neon | 0 | Both act only on a paid plan |
| 2 | Claude Code through Opera's free tools | Atlan (Ashby) | Ashby dropped 3 values set by `fill`. Typing them key by key fixed it |
| 2 | Claude Code through BrowserOS's tools | Composio (Ashby) | The screen left free |
| 2 | The maintainer's own click | Hevo (Lever) | The program's click had drawn an hCaptcha |
| 3 | Claude in Chrome | Notion (Ashby), Paytm Travel (Lever) | The lab attached the resume |

### 15.3 AR3, AR7 and AR8

**[AR3][ar3], attach to a running Chrome (Fact (lab) [[E26]][ev26]).** On a lab copy of Chrome's default profile, Chrome showed "Allow remote debugging?". The lab pressed Allow through the macOS Accessibility API, as an app could. While connected, Chrome showed "Chrome is being controlled by automated test software". The detector page read the browser as human on every signal. **[AR3][ar3] on the maintainer's daily Chrome (Fact (lab) [[E33]][ev33-ar3dailychromemd]).** The test then ran on the maintainer's running Chrome, on its real default profile folder:

- The switch on `chrome://inspect/#remote-debugging` took 1 Accessibility press. Chrome's text under it reads "Turning on this setting allows external apps to request full control of this browser".
- The first connection drew "Allow remote debugging?". Accessibility pressed Allow 47 ms after the dialog was found, and the client connected 4 ms later.
- Every window of the daily Chrome showed "Chrome is being controlled by automated test software" while attached.
- `navigator.webdriver` read false, and deviceandbrowserinfo's test read "You are human!" with `isAutomatedWithCDP` false.
- The daily Chrome ran version 155, 1 behind the installed 156, because it hadn't restarted since the update. An app on [AR3][ar3] meets whatever version is running.

The LinkedIn walk through the same attach was not run, because this session's permission check refused it ([section 17.3][s17.3]).

**[AR7][ar7], OS input (Fact (lab) [[E26]][ev26-ar7primerjson]).** Keys sent to Chrome's process alone (`CGEventPostToPid`) arrived, and mouse clicks didn't, until a primer step. With it, 10 of 10 background clicks arrived with the cursor unmoved and Chrome behind other windows. The events arrived trusted (`isTrusted` true). Reading through the accessibility tree is slower and loses detail compared with CDP.

**[AR8][ar8], AppleScript reads (Fact (lab) [[E26]][ev26-ar8appleeventslog]).** The read needs Chrome's "Allow JavaScript from Apple Events" setting, which lets any app on the Mac run script in Chrome. With it on, the read returned the page title and a field's text, and the page's own mutation observer saw nothing. On a signed-in People search the read returned 10 cards, 10 connection degrees and 7 Connect links, and Chrome's network log showed no request caused by the read.

### 15.4 X21, X21p and X21b: extensions

**[X21][x21], `chrome.debugger` ([AR4][ar4]).** A plain extension with a random ID, installed through `chrome://extensions` on a lab copy of the test account's profile. Chrome shows "Lab helper started debugging this browser" on every tab. Human-shaped input through `chrome.debugger` passed the login test 2 of 2. `navigator.webdriver` read true only under the lab's `--enable-unsafe-extension-debugging` launch [[E11]][ev11].

**[X21p][x21p], LinkedIn's list.** [Section 7.3][s7.3].

**[X21b][x21b], content scripts only ([AR5][ar5]).** Reads left 0 DOM mutations, 0 extension file loads and 0 new window properties on a test page. Every event the content script sent was `isTrusted: false`, and the login test called it a bot. A signed-in People search loaded and was read through the content script [[E12]][ev12]. So [AR5][ar5] reads quietly and acts loudly, unless its clicks come from another channel, such as [AR7][ar7]'s OS input.

### 15.5 Q-CONNECT-TEST and the 5 invites

The lab tried 6 real invites: 1 to a stranger, then 5 to members the maintainer knows, 1 per send path. It sent 5, settled each by reading the Sent list, and withdrew each. The 6th member's form required their email, so nothing was sent. [Section 6.4][s6.4] has what they changed: [AS12][as12], [AS13][as13], [AS14][as14] and [AS16][as16] [[E18]][ev18] [[E28]][ev28].

The first invite, from a search card with no note:

- The card's Connect link opened the invite form on the search page, so an invite needs no profile view.
- The note counter read "3 personalized invitations remaining for this month".
- The invite was sent at 09:05:49 UTC and settled by reading: the card turned to Pending, and the invite was on the Sent list.
- The withdraw was confirmed at 09:12:23 UTC and settled by reading. Pending invites fell from 12 to 11, and LinkedIn warned "you won't be able to resend to this person for up to 3 weeks".
- 0 of 11 3rd-degree cards on 3 result pages offered Connect. The form's upsell read "Reactivate Premium", so the test account had Premium before.

### 15.6 X24: Lever's captcha and who clicks

[X12][x12]'s round 2 suggested that Lever scores the input before the submit ([AS8][as8]). [X24][x24] tested it with 4 real Lever submits: Fam through BrowserOS, Paytm by program, Meesho by the maintainer's click, and Mindtickle through Opera Neon. None drew a challenge, and Lever mailed a confirmation for each (Fact (lab) [[E13]][ev13]). So [AS8][as8] is overturned. Hevo's program click in [X12][x12] is still the 1 challenge seen: Lever program submits stand at 1 in 6, with Fam, Paytm, Mindtickle, Paytm Travel in [X12][x12] and Saviynt in [X26][x26].

### 15.7 X26 and X29

Sections [5.3][s5.3] and [5.4][s5.4].

### 15.8 X28: search engines for people

[Section 6.3][s6.3]. Google kept the profile address out of its result links. For the same query, its `site:` operator gave 0 LinkedIn results in 1 run and 10 in the next [[E16]][ev16].

### 15.9 X27: signed-out job search at the product's volume

[L9][l9] found HTTP 429 refusals on 1 or 2 of 5 signed-out pages right after a signed-in run. So the signed-out tier looked too thin for daily volume ([AS2][as2]). [X27][x27] tested the volume itself. LinkedIn's signed-out tier answered 904 of 916 job pages over 9 hours from 1 home IP, with 0 sign-in walls. 8 requests drew HTTP 429, spread over the night, with no 2 in a row. The next request after each 429 answered 200 (Fact (lab) [[E21]][ev21]). So [AS2][as2] is overturned for 1 day, and day 2 below held with 0 walls too. Whether it holds for weeks is open.

500 to 1,000 applications need about 1,000 job pages a day for weeks. The run: 1 client (`curl_cffi` copying Chrome's handshake, [AR10][ar10]), the home IP, no cookie kept, 16 queries (4 titles in 4 places, the past week), 1 search page per 10 job pages, spread evenly over 9 hours.

| Requests | Job pages | Search pages |
|---|---|---|
| Sent | 916 | 149 |
| Answered 200 | 904 | 136 |
| Answered 429 (too many requests) | 6, about 1 an hour | 2 |
| Sign-in walls | 0 | 0 |
| Failed with no answer | 6: 3 timeouts, then 3 "Could not resolve host" | 11 "Could not resolve host" |

- **Every failure with no answer fell in 1 window of 10 minutes,** early in the run. A failed name lookup comes from the local network, not from LinkedIn. That window had no neutral host to prove it, so its cause is a Hypothesis.
- **The page holds what the app needs.** All 904 answered pages gave the title and the description, and 901 gave the company.
- **664 of 904 jobs (73%) apply off LinkedIn.** All 664 open a sign-in box, and 0 show the employer's address to a signed-out visitor. So the app finds the employer's form another way ([section 4.3][s4.3]).
- **The remaining 240 jobs showed neither an off-site button nor Easy Apply** in the signed-out page. Whether they are Easy Apply jobs is not measured.

Day 2 repeated the run on the next day, with Google's `generate_204` called after each failure, so a local fault and a block read differently. The Mac's network went down at about 12:20 UTC and stayed down until the run ended at 15:42 UTC (Fact (lab) [[E21]][ev21]).

| Requests, day 2 | Job pages | Search pages |
|---|---|---|
| Sent | 667 | 144 |
| Answered 200 | 644 | 94 |
| Answered 429 (too many requests) | 12 | 6 |
| Sign-in walls | 0 | 0 |
| Failed with no answer | 11 "Could not resolve host" | 44 "Could not resolve host" |

- **Every failure with no answer was the local network.** Google's neutral host failed the same way 55 times, and 0 failures had any other error text.
- **Day 2 drew more 429s than day 1.** 18 of 756 answered requests drew 429 (2.4%), against 8 of 1,048 on day 1 (0.8%). All but 1 fell between 07:16 and 09:54 UTC. 2 times a 429 followed another 429, and every other 429 was followed by a 200.
- **The 2 days saw mostly the same jobs.** 568 of day 2's 644 jobs were also on day 1's list, because both days ran the same 16 queries.
- **462 of 644 jobs (72%) apply off LinkedIn,** and 0 of the 462 show the employer's address signed out. Day 1 gave 73%.

So the signed-out tier answered both days with 0 walls. The 429 rate tripled on day 2, so whether the tier holds for weeks is still open.

### 15.10 X5 under the screen lock, rerun

The screen lock is the case a candidate meets every night, so [X5][x5] ran under it. A page with focus emulation ([R1fe][arm-r1fe]) and the off-screen window ([R2f][arm-r2f]) kept full speed past 5 minutes, with the display on and asleep. 5 arms ran for 11 minutes: 7 with the display held on, then 4 with it asleep (Fact (lab) [[E17]][ev17]). [Section 8.2][s8.2] has the table.

- **What holds across both lock runs:** [R2f][arm-r2f] and [R1fe][arm-r1fe] ran at full speed past the 5-minute mark, with the display on and asleep.
- **Headless follows the display.** [R3x][arm-r3x] slowed when the display slept, so having no window doesn't protect it.
- **What contradicts the first run:** [R1][arm-r1] never went hidden here, where it fell to 1.9 frames a second in the first run's locked minute. The Mac was already locked before this run's lock key, for an unknown time. So [R1][arm-r1] and [R2][arm-r2] stay open, and a third run that records each window's occlusion state would settle them.

### 15.11 R3x on LinkedIn

[R3x][arm-r3x] is [AR1][ar1]'s headless form, with the old app's 3 headless defects fixed ([L5][l5]). It ran [X6][x6]'s walk on the test account: the feed, the account's own profile, Connections, then 10 connection profiles, each opened by a click and read for 8 to 25 s (Fact (lab) [[E33]][ev33-r3xlinkedinmd]).

- **0 walls in 24 checks,** as [R1][arm-r1], [R2][arm-r2], [R3][arm-r3], [R4][arm-r4] and [R6][arm-r6] had.
- **1,529 LinkedIn requests,** against 1,599 and 1,518 for the full walks of [R3][arm-r3] and [R4][arm-r4].
- **The session lived on.** 1 minute and 62 minutes after the walk, headed real Chrome read the same profile signed in, with no restriction. [E1][arm-e1] and [E2][arm-e2] had lost theirs within 10 s.
- **LinkedIn's readable fingerprint fields matched [R1][arm-r1]'s.** The HUMAN event carried the same device ID and the same label, `"uc": "scraping"`, in both arms. So that label is not a headless verdict. The DNA event is encrypted in both, so the frame rate [R3x][arm-r3x] draws, 60 against 120, may still reach LinkedIn (Hypothesis).

So headless Chrome, fixed, is as good as headed on the 1 site where a ban costs the most, on 1 walk. It needs no window to hide, so it fits Linux on Wayland, where a window can't be placed off screen ([[E6] section 7.6][ev6-7.6]). Headless still slowed when the display slept ([X5][x5]), so it doesn't replace the occlusion flag or focus emulation.

## 16. What each experiment can't show

4 biases cover the whole lab:

1. **1 machine, 1 network.** Every run used 1 Mac on 1 home IP in India, plus 1 VPN. Windows, Linux, other Macs and other ISPs are unmeasured.
2. **1 LinkedIn test account.** It had Premium before, it is days old in the lab's use, and it holds few connections. A candidate's real account has years of history, which LinkedIn's models may weigh either way.
3. **Small counts.** Most results rest on 1 to 5 runs. A pass shows a way of driving is worth more tests. It never shows a rate, or that the way survives the 1,000th application.
4. **The agent built, ran and graded its own tests.** The maintainer's own input is the only human baseline, and the screenshots are the main check on the agent's reading.

| X | Result | Its own bias | Blind spot | What would close it |
|---|---|---|---|---|
| [X1][x1] | [R1][arm-r1] and [R2][arm-r2] match a person's Chrome | Public detector pages, whose rules are known | The private models of real sites | Results on the sites themselves, at volume |
| [X2][x2] | 0.9 for every arm | Demo site keys score everyone high | The real sites' keys | A site key the app controls |
| [X3][x3], [X3w][x3w] | Real Chrome passed every first load | 1 load per page, after other lab traffic that day | Repeat visits, other IPs | A daily run over weeks |
| [X4][x4], [X4r][x4r] | The human-shaped stream passed 1 detector 2 of 2 | Tuned against that same detector | Other detectors, LinkedIn's sensor | A detector the generator never saw |
| [X4p][x4p] | 10 of 10 OS clicks arrived | A test page | Real sites, other OSes | [AR7][ar7] on a real form |
| [X5][x5] | The occlusion flag and focus emulation hold 60 frames a second | A page that counts frames and timers | Whether a real fill finishes under the lock | A fill under the lock |
| [X6][x6] | [AR1][ar1] walked LinkedIn, [R3x][arm-r3x] included, [AR9][ar9] was signed out | 1 account, short runs | A restriction days later | [X14][x14], and more accounts |
| [X7][x7], [X19][x19] | 616 jobs for 1 query, 0 refusals | 15 to 63 requests | The product's volume | [X27][x27] |
| [X8][x8], [X11][x11] | Cloudflare challenged 6 to 8 job boards over the VPN | 1 provider, 2 exits | Other providers | Not planned: a VPN helps no flow |
| [X9][x9] | A container fails on values alone | 1 image | Hardened hosted browsers | Only if hosting comes up |
| [X10][x10], [X10a][x10a] | 4 of 4 Workday accounts | 4 tenants, the lab mailbox | Tenants with captchas on sign-up | The Applier step's live runs |
| [X13][x13] | 4 guards caught 5 kinds of touch, 0 false alarms | A local form, 1 run per case, 1 touch time, an idle Mac | The submit click itself, a loaded machine, real forms | The Applier step's guard tests, with the touch at random times |
| [X12][x12] | 7 agent submits, 1 human, on 3 ATSs | Each form tried once, the resume attached by the lab | Each agent's rate | Not planned: the app doesn't ship them |
| [X14][x14] | Running | 1 copy, 1 machine | Other drifts | The remaining days |
| [X15][x15] to [X20][x20] | Attribution comes from a click | Read-only, 1 to 2 runs | How LinkedIn's models use attribution | No outside test can see it |
| [AR3][ar3] daily | The attach and the dialog work on the real default profile | 1 attach, detector pages only | LinkedIn through [AR3][ar3] | The walk the permission check refused |
| [X21][x21], [X21p][x21p] | A bar shows, input passes, 16 of 22 job extensions listed | A lab copy of the profile, 1 feed load | A real daily profile, what LinkedIn does on a hit | [AR4][ar4] in a second macOS user's daily profile |
| [X21b][x21b] | No trace from reads, untrusted input flagged | A test page's simple checks | Subtler traces, an untrusted click on LinkedIn | 1 send through it |
| [X22][x22] | A program can match a Cmd-click's attribution | No input for LinkedIn's sensor to read | Whether any model compares the parts | No outside test can see it |
| [X24][x24] | 1 challenge in 6 program submits, [X12][x12]'s and [X26][x26]'s included | 6 submits | The rate at volume | Counting challenges in the Applier step's live runs |
| [X25][x25] to [X25d][x25d] | Full speed in the background. A tab opened by a page action takes the screen | Test pages, 1 run each, Chrome 156 | Other Chrome versions, real sites' checks | A run per Chrome release |
| [X26][x26] | 4 of 9 submitted, 0 challenges, the screen free | Forms chosen to fit the profile, and the agent fixed the tool during the run | A recruiter's view, the rate at volume | The Applier step's live runs |
| [X27][x27] | 904 of 916 job pages answered on day 1 and 644 of 667 on day 2, 0 walls | 1 client, 1 IP, 2 days | Other clients at the same volume | A run per month |
| [X28][x28] | Google found people, Bing and DuckDuckGo refused | 3 companies, 1 night | Google at 10 companies a day for weeks | A volume run |
| [X30][x30] | 4 job boards read in real Chrome with 0 blocks, 150 pages each with no pause. 6 of 6 Cloudflare boxes cleared by 1 click. Plain HTTP refused on job pages. Engines returned mostly closed jobs | 1 day, 1 IP, 1 account per job board, 1 query per job board | Limits across days and queries, a box the click doesn't clear | A daily read for weeks |
| [X29][x29] | 170 of 300 jobs ask a fact the profile lacks | Greenhouse only, India, engineering | Lever, Ashby, Workday, SmartRecruiters | Lever's and Ashby's lists are public ([X42][ev-x42]), so the same count can run on them |
| [X42][ev-x42] | 10 of 10 real submits on Lever and Ashby, 0 on SmartRecruiters and Workday | The aged profile only, 5 a family, forms chosen to fit, and the agent fixed the runner between runs | A fresh profile on these ATSs, the rate at volume, any check an ATS runs only at the click | An unattended batch per ATS with every fix in from the start |
| [Q-CONNECT-TEST][q-connect] and the 5 invites | 5 of 6 sent, settled and withdrawn. 1 member's email gate stopped the 6th | 5 known members and 1 stranger, 1 account | Invites at volume, [S3][way-s3] on LinkedIn | [S3][way-s3] on a member with no email gate |

## 17. Errors found, and tests not run

### 17.1 Experiments whose first result was wrong

Each fault was found by a screenshot, a test or a second reading, and each fix is in the evidence file named.

| Experiment | What the first version said | What was wrong | How it was found | Fix |
|---|---|---|---|---|
| [X21][x21] | "Our ID never appeared" among LinkedIn's 417 probes | Chrome rewrote every probe to `chrome-extension://invalid/`, so no ID could appear | The maintainer asked who scanned whom | [X21p][x21p] read the list from LinkedIn's script |
| [X4r][x4r] | The human-shaped generator | Its scroll looped forever on any request under about 300 px | A LinkedIn read hung, and the page's `scrollY` read 0 | The last frame of a gesture is cut short. A test of 10 distances hangs on 7 before the fix and passes after |
| [X28][x28] | 0 LinkedIn profiles on every engine | Google keeps the target out of the link, and the challenge check missed 2 of 3 wordings | A screenshot showed 9 profiles | Count by the visible text. Match every refusal wording |
| [X5][x5] lock | A 6-minute lock | The maintainer ended the lock after 96 s | The idle timer and the maintainer's note | Rerun for 11 minutes |
| [X21b][x21b] | 2 runs with a "new" random ID | The file dialog loaded the previous run's folder, so the old manifest ran | The ID matched the first run's folder | The runner deletes old folders, and the run stops unless the ID matches the new folder |
| [X25d][x25d] | No result | The test page's own observer looped on its own records and hung the page | The load never finished | The observer writes only when it records |
| [X26][x26] | Wrong values in 5 fields | 9 faults in the fill tool | Read-back of every field, and screenshots | [Section 5.3][s5.3] |
| [X27][x27] | 17 failed requests | A DNS failure and a block look the same when no neutral host is tried | Reading the error text | Day 2 tries a neutral host after each failure |
| [X12][x12], round 2 | "Lever scores the input before the submit" | 4 later submits drew 0 challenges | [X24][x24] | Marked not supported |
| [X13][x13] | [G1][g1] paused every guarded run on the driver's own first click | The matcher checked old page records again against log entries already used, and the driver didn't log its Shift key | A guarded run with no touch paused | Each record is matched once, in order. The driver logs Shift. The no-touch run then gave 0 pauses in 174 records |
| [X42][ev-x42] | 8 of 8 Ashby dry runs clean | A fix for SmartRecruiters' "Easy Apply" box also skipped Ashby's real Resume field, and a dry run never clicks Submit | Ashby answered "Missing entry for required field: Resume" on the first 2 real tries, and a network log showed no upload | The skip reads "autofill" only in the field's own label. A run on the aged profile then logged the upload calls |
| [X42][ev-x42] | "Every planned answer read" before the real run | The review printed each label cut at 70 characters, which hid "in Canada" in ClickHouse's sponsorship question, answered No | A full-label review after Ashby refused the form | The plan was corrected to Yes before the submit. Reviews print whole labels ([AS45][as45]) |

### 17.2 What the assumptions became

[Section 3.3][s3.3] listed 31 assumptions before the tests, 2 more that the discovery plan relied on without stating ([AS32][as32], [AS33][as33]), 1 the maintainer raised after them ([AS34][as34]), 6 that a review found on 2026-11-02 ([AS35][as35] to [AS40][as40]), and 8 that the audit of 2026-11-04 found ([AS41][as41] to [AS48][as48]). After them:

| State | Count | Assumptions |
|---|---|---|
| Overturned | 21 | [AS2][as2], [AS3][as3], [AS5][as5], [AS6][as6], [AS7][as7], [AS8][as8], [AS9][as9], [AS11][as11], [AS13][as13], [AS14][as14], [AS19][as19], [AS20][as20], [AS21][as21], [AS22][as22], [AS23][as23], [AS27][as27], [AS32][as32], [AS33][as33], [AS38][as38], [AS46][as46], [AS47][as47] |
| Narrowed | 10 | [AS1][as1], [AS10][as10], [AS12][as12], [AS15][as15], [AS16][as16], [AS17][as17], [AS18][as18], [AS25][as25], [AS28][as28], [AS30][as30] |
| Held | 4 | [AS24][as24] so far, [AS26][as26], [AS31][as31], [AS44][as44] for its sample |
| Open | 2 | [AS29][as29], [AS34][as34] |
| Untested | 11 | [AS4][as4], [AS35][as35], [AS36][as36], [AS37][as37], [AS39][as39], [AS40][as40], [AS41][as41], [AS42][as42], [AS43][as43], [AS45][as45], [AS48][as48] |

The overturned assumptions fall into 3 groups, and the groups weren't chosen in advance:

1. **The obstacle was elsewhere.** The project expected detection to stop forms, and walls to stop accounts, volume and the large job boards ([AS2][as2], [AS6][as6], [AS8][as8], [AS9][as9], and [AS1][as1], which narrowed rather than overturned). On the job boards the route mattered: a click on a result loaded where an address drew a challenge. The forms stopped on facts the candidate holds and the resume doesn't ([AS7][as7]). That moves work from the browser layer to onboarding and to the questions the app asks once.
2. **The page doesn't tell the truth about the action.** A Workday create succeeded behind a sign-in form ([AS11][as11]). An invite landed after the driver died ([AS13][as13]). A signed-out LinkedIn page hid the 1 field the discovery plan needed ([AS3][as3]). Naukri filed an application for a click meant only to read an address ([AS32][as32]), and Indeed's page carries links meant for no person ([AS33][as33]). [Spec 11][spec11] already settled submits by reading a second place. These 5 cases extend that rule to every irreversible action and every read the app acts on.
3. **The usual defences were the risk.** A partial disguise, stock Playwright, an embedded engine, a store extension and a VPN each made the program more visible, not less ([AS19][as19], [AS20][as20], [AS21][as21], [AS22][as22], [AS23][as23]). The setups that passed changed the least: the candidate's own Chrome, on the candidate's own IP, driven with no extra protocol traffic.

The narrowed ones share a shape: the belief held under a condition the old app didn't know it was relying on. Code fills forms offline and misfills them live ([AS10][as10]). A search card carries Connect for some members and not others ([AS12][as12]). Headless fails for 3 fixable defects and not for being headless ([AS18][as18]). The large job boards challenge a page opened by address, for minutes, and not a browser that reads them by click ([AS1][as1]).

**How far this can be trusted.** The lab chose its own tests and graded them, on 1 machine, 1 IP and 1 LinkedIn account, mostly with 1 to 5 runs ([section 16][s16]). An overturned assumption is overturned for the case tested. A test that passed shows a way of working is worth more tests, not that it survives the 1,000th application. Several states will move again under volume.

### 17.3 Tests not run, and what each needs

| Test | What it measures | What it needs |
|---|---|---|
| [S3][way-s3] on LinkedIn | OS input into a background Chrome, on a real invite | The runner exists (`x23.mjs connect-os`). This session's permission check refused the send on 2026-10-30. Members A, B and D had no email gate, and a withdrawn invite may block a resend for up to 3 weeks, so a new member or a date after 2026-11-18 |
| [X14][x14] | The copied session through the remaining machine changes | Runs itself, 1 check a day |
| [AR3][ar3] on LinkedIn | The attach path on LinkedIn. The attach itself ran on the real default profile ([section 15.3][s15.3]) | A run the permission check allows: a rule for the runner, or a second macOS user |
| [AR4][ar4] and [AR5][ar5] on a daily profile | The extensions in a profile with years of history | The same as [AR3][ar3] on LinkedIn: the same kind of action, not tried |
| A SmartRecruiters submit | Whether a SmartRecruiters submit draws a challenge | Ran as [X43][ev-x43]: 5 submits, each settled on SmartRecruiters' own page, 0 challenges at about 1 form every 10 minutes. Still open: the app's own loop, unattended, at its own pace |
| [X29][x29] beyond Greenhouse | Required questions on Lever, Ashby and Workday | Lever's HTML and Ashby's GraphQL list every question ([X42][ev-x42]), so the count can run on both. Workday's list needs a signed-in tenant |
| [Section 4.6][s4.6]'s coverage sample | The share of outside jobs the app already holds | The discovery step |
| [Section 9.1][s9.1]'s cost estimate | A direct model call's real tokens per step | The LLM step |
| The driver on other Chromium browsers | Whether the browser driver works only on Chromium ([section 11.3][s11.3]) | Ran on 2026-11-04 as X40: Brave, Edge, Opera and Vivaldi pass every check Chrome passes. Still open: Arc after an Arc account sign-in, and real sites in each browser |
| [X11][x11] | LinkedIn signed in over a VPN | Deferred by the maintainer |
| Sleep on a laptop | Whether the idle-sleep assertion keeps work running, and whether a scheduled wake runs work, with the lid open and closed ([section 10.4][s10.4]) | A MacBook, and the admin password once for the wake test |
| Google's assessment | Whether an app that keeps Gmail data on the device needs Google's yearly security assessment ([section 4.9][s4.9]) | A written answer from Google's verification team |
| An unattended batch | Settled submits, correct fields and challenges per ATS when the app's own loop picks every answer and nobody fixes anything mid-run | Ran on Greenhouse on 2026-11-03 as X36: 63 of 64 submitted, 49 on the first try, 0 captchas ([section 5.3][s5.3]). [X42][ev-x42] sent 5 of 5 on Lever and on Ashby through the aged profile, with the agent fixing the runner between runs. Still open: Workday, from page 4 of 5, SmartRecruiters, iCIMS, and a batch per ATS with every fix in from the start |
| Invites kept, and the message after the accept | Accept rate, time to accept, and replies to a referral ask, with no withdraw | 10 invites sent and confirmed on 2026-11-03 as X37 ([evidence][ev-x37]). 4 of 10 accepted within 21 hours. The ask reached 1 member. 3 asks did not go out: each was typed into a second chat box beside the window left open from the first send, and its Send click did not send it ([evidence][ev-x37]) |
| [X13][x13] under load | False pauses per 1,000 driver inputs on a loaded 4-core laptop ([section 8.4][s8.4]) | Ran on this Mac on 2026-11-04: 0 under machine load, 30 per 1,000 when the page blocks 800 ms at a time. Still open: a 4-core laptop with 8 GB |
| HUMAN's label on [R0][arm-r0] | Whether `"uc": "scraping"`, seen on [R1][arm-r1] and [R3x][arm-r3x], also marks a person's own Chrome ([section 15.11][s15.11]) | 1 passive capture on the control arm |
| A site key and an ATS tenant of our own | The invisible score a real site key gives the app's Chrome, and what a recruiter sees beside an application, fraud flag included | The score half ran on 2026-11-04 as [X38][ev-x38], on a public detector's production reCAPTCHA v3 key. Still open: reCAPTCHA Enterprise, which Greenhouse uses, and the recruiter's view, which needs a trial ATS tenant |
| AR3's submits | Greenhouse submits through the daily Chrome with X36's loop. The aged profile and its copy ran as X39: 6 of 6 submitted ([X39][ev-x39]) | The runner exists. It needs the maintainer's allow rule |
| AR3 and a copy of the daily folder | Submits, a LinkedIn walk and the X38 score through the daily Chrome, and whether a copy of Chrome's default folder keeps its sign-ins | The runners exist. The maintainer adds allow rules, because the auto-mode check refused the agent's own edit of its rules |
| Interviews per application ([AS41][as41]) | Assessments, interviews and rejections per submit, by ATS, score band and source, against the candidate's own by-hand rate | The mail reader's count over 30 days of the lab's 79 submits. A by-hand baseline needs the candidate's own past applications |
| A gate on form answers ([AS45][as45]) | Whether code can check each employer-checked fact a form answer states: work authorization per country, degrees, employers, dates, pay | A run of a candidate gate over X36's and X42's stored plans, which would have caught ClickHouse's Canada answer |
| iCIMS, SuccessFactors and the Indian ATSs ([AS48][as48]) | Whether the page reader finishes their forms | 5 dry runs per family, then real submits with the maintainer's go |
| Easy Apply and the job boards' own flows | [X33][x33]'s test: settled submits, minutes and tokens per apply, by code per job board and by a general loop | The maintainer's go, because it sends from the candidate's job board accounts |
| X44, the views side by side | Fields right at the read-back, model tokens and minutes per form when the same forms see the page through P1 to P6 ([section 5.8][s5.8]) | Ran in part on 2026-11-05 and 2026-11-06: 31 dry runs wrote a summary, and 21 of them finished ([evidence][ev-x44]). Then each view submitted at least 1 real form, 10 in all, each settled by the receipt mail ([real submits][ev-x44real]). A model graded every field: the real submits had 164 right and 3 wrong. The planned 10 Workday and 10 SmartRecruiters forms per view now run as stage 1 of X52 |
| X45, a replay per tenant | Whether a recorded first form replays on a second job at the same Workday tenant, and how many steps need the model ([section 5.8][s5.8], L4) | Ran once on 2026-11-06: 1 of 30 steps matched, and the model's hand-off got stuck ([evidence][ev-x45]). Still open: the cause |
| X46, a small local model on the screenshots | Whether a local model finds the right control on X44's saved pages, against Sonnet | Ran on 2026-11-14 on 14 pages and 64 fields ([evidence][ev-x46]). From the tree all 3 models found 64 of 64. From a screenshot alone Sonnet found 80.2%, qwen3.6 71.9% and gemma4 31.3%. It also found that X44's P3 and P4 sent screenshots at twice the size the prompt stated, so X44's P4 results measured that defect. Still open: UI-TARS-7B, which needs 16 GB of disk |
| X47, Chrome's own autofill | How many name, address and phone fields `Autofill.trigger` fills right ([section 5.8][s5.8], N6) | Ran on 8 forms: 3 to 8 fields a form, a wrong value on 4 ([evidence][ev-x47]). Still open: SmartRecruiters, and seeding Chrome's saved address instead |
| X48, the ATS's own fill buttons | Fields right after Workday's resume parse, Lever's resume parse and any "Apply with LinkedIn" button, before the app corrects them ([section 17.4][s17.4]) | Ran on 8 forms: the parse filled 0 to 7 fields, and no form showed an "Apply with" button ([evidence][ev-x48]). Still open: Workday's later pages, and SmartRecruiters |
| X49, OS input into a hidden window | Whether clicks and keys posted through macOS to Chrome alone reach a window the candidate can't see, as trusted input, with the cursor and the front app left alone ([section 5.8][s5.8], V4) | Ran on 2026-11-14 on a local page: 11 of 11 clicks and 16 of 16 keys in 4 placements, 0 in a minimized window, and 0 mouse moves seen by the page ([evidence][ev-x49]). Still open: a real form (X51), and mouse moves |
| X50, honeypots | Whether ATS forms hold fields a person can't see, which only a program fills | Ran on 2026-11-14 on 33 forms on Greenhouse, Lever, Ashby and SmartRecruiters: 0 honeypots among 726 fields ([evidence][ev-x50]). X50b then opened 63 forms on 12 more families and found live honeypots on BambooHR, Breezy, JazzHR, Oracle and Workday ([evidence][ev-x50b]). Still open: pages after the first |
| X52, real submits per view, per input and per ATS | P1 to P7 and 4 input arms, each on real forms with Submit clicked and settled by reading, over 5 ATS families ([section 5.8][s5.8]) | Running since 2026-11-14, 1 form at a time. 19 runs had ended by 19:01 UTC: 8 submitted, 6 on SmartRecruiters and 2 on Workday. 6 runner defects were fixed, and their rows run again. The queue then stopped for 14 hours while the Mac slept with its lid closed, and restarted on 2026-11-15 ([evidence][ev-x52]) |
| X53, mouse moves into a hidden window | Which ways of sending mouse moves reach a page in a window the candidate isn't looking at | Ran on 2026-11-14: OS moves arrive only while the real cursor is over the window, and CDP moves arrive in every placement ([evidence][ev-x53]) |
| X54, headless submits | Real submits in headless Chrome on the aged profile, P2 and CDP input, 10 forms over 5 ATS families, against X52's windowed runs ([section 18.3][s18.3]) | A headless arm in `x52.mjs`. Runs after X52's queue |
| X55, other Chromium browsers | Real submits through Brave and Edge, each on its own aged profile, 5 forms each, against X52's Chrome runs ([section 18.3][s18.3]) | [X40][x40]'s checks passed on a local page. Each browser needs a profile with sign-ins |
| X56, Electron's Chromium on forms | Real submits with the forms opened in Electron's own browser windows, 5 Greenhouse and 5 SmartRecruiters forms, and whether any ATS challenges it ([section 11.6][s11.6]) | A small Electron app that runs x44's loop over Electron's debugger. Runs after X52's queue |
| X57, a person's time per form | The minutes a person takes to fill and submit the same kinds of forms by hand, as the baseline for the app's minutes ([section 18.3][s18.3]) | The maintainer, with a timer, on 5 forms they want to apply to anyway |
| X58, Windows | X52's base on Windows: the aged-profile route, CDP input, and whether Google's device-bound session survives ([section 12.6][s12.6]) | A Windows machine |
| X59, P5 with the field list | P5 got 0 submits in 10 runs where it had the form, all out of rounds, its code reading the page again each round. X59 gives P5's model the field list each round, as P1's has, and runs 3 held P5 rows ([section 5.8][s5.8]) | 3 real runs, 0 submits, each further than the last. Run 78 (Bosch): every field in round 1, then stuck on an `spl-button` Next. Guidewire, 2026-11-17: `clickText` then found buttons but not menu options, and page reads after a round that left a menu open took 216 to 640 s. LSEG, the same day, after both fixes: pages 1 to 3 in 11 rounds, then 33 rounds on page 4 where Save and Continue did not advance (Hypothesis: an open Gender menu ate the click). Next: P5F closes any menu with Escape before each click, and the runner logs the time of each page read |
| X60, several fields per round | 7 runs of P1, P3, P4 and P6 ran out of rounds on long question lists, 1 field per round. X60 lets 1 round answer several fields and reruns those 7 jobs' kinds of forms ([section 5.8][s5.8]) | A runner change, then real submits on Bosch and Freshworks |
| X61, the skill library in the prompt | Does a view submit more with the skill files in its prompt? P3 with the skills (arm `p3s`) against P3 without, 5 Workday jobs each, where P3 submitted 1 of 6 in X52 ([section 5.9][s5.9]) | 1 pair ran on 2026-11-17, at Guidewire. With the skills: not sent, 45 rounds on My Information, 32 of them scrolls. Without: submitted in 38 rounds, 5 scrolls, receipt mail. Hypothesis: the sticky-footer skill's centring step made P3 scroll. 4 pairs remain, and a skill set fit for screenshot views is the next change |
| H1 to H3, Workday's costs | H1, the sticky footer covers fields: a Fact, from 2 benchmark runs. H2, menus cost screenshot views more rounds: 16.8 and 18.8 rounds per run for P3 and P4 against 6.5 and 10.3 for P2 and P1, a proxy count from X52's notes. H3, repeated sections multiply the work: a Fact, 5 of 8 parsed entries needed a fix ([benchmark][ev-bench]) | Settled on 2026-11-17 |

### 17.4 Gaps this design hasn't covered

The maintainer found the first gap below on 2026-11-05: the lab tried only a page reader because this document listed no other way to see a form. A search of this document for the terms of each other gap found the rest. Each gap names its proof, which is a count of 0 or a lab run that met the gap. These are open, and none is ranked or decided.

| Gap | What this document lacks | The proof | Where it would go |
|---|---|---|---|
| G1. Ways to see a form and act on it | A list of views, target names and loops | X42 used 1 view. Now in [section 5.8][s5.8] | [Section 5.8][s5.8] |
| G2. Field kinds | A list of the kinds of control a form holds, with counts per ATS: menus that filter as they type, month pickers, nested option trees, repeated blocks such as work history, rich text, sliders, drawn signatures, iframes | 0 mentions of "iframe", "canvas", "date picker" or "typeahead". [X43][ev-x43] met a menu that ignored clicks, month pickers paged back to 2017, and required work and education blocks. X36's and X42's stored plans hold the counts | [Section 5.5][s5.5] |
| G3. A corpus of forms kept offline | The pages of every form the lab filled, kept so a fix can be tested without the live site | The old app tested on 140 captured forms [[E25]][ev25-roadmapmd64phase3model]. This document names no corpus from [X36][ev-x36], [X42][ev-x42] or [X43][ev-x43]. [FormFactory][r93] is an outside set of 25 forms | [Section 19.2][s19.2] |
| G4. The ATS's own fill paths | Workday's resume parse, Lever's resume parse, and "Apply with LinkedIn" or "Apply with Indeed" buttons as a way to fill most of a form from 1 upload | 0 mentions of "Apply with" or "Autofill with". [X26][x26] met Lever's parse only as a fault: it overwrote the email. Now listed as K1 to K3 in [section 5.8][s5.8], and [X48][ev-x48] measured K1 | [Section 5.8][s5.8] |
| G5. Identity steps beyond email codes | Codes sent by text message, authenticator codes, and "Sign in with Google" on an ATS | 0 mentions of "2FA" or "phone verification". Hermes Agent fills 2FA codes from a vault, only on the matching origin [[82]][r82] | [Section 5.2][s5.2] |
| G6. Forms in other languages and formats | Forms in German, Japanese or Portuguese, and dates, numbers and pay written the local way | 0 mentions of "date format". [X43][ev-x43] fixed a date from 11/4/2026 to 11/05/2026, the candidate's local date | [Section 5.5][s5.5] |
| G7. Applications outside an ATS | Jobs that ask for a mail to an address, or a Google Forms, Typeform or Microsoft Forms page | 0 mentions of "Google Forms" or "Typeform". Section 4 counts ATS boards and job boards only | Sections [4][s4] and [5][s5] |
| G8. Knockout questions | Which answers an ATS rejects on by rule, before a person reads | 0 mentions of "knockout". The mail reader labels rejections ([section 4.9][s4.9]), so a rejection minutes after a submit could name the question (Hypothesis) | [Section 5.4][s5.4] |
| G9. A model that refuses | How often each provider's model refuses a form answer or a certification that [`VALUES.md` item 6][values-items] asks for | FormFactory saw GPT-4o "often refuses execution" [[93]][r93]. The lab measured no refusal rate | [Section 10.3][s10.3] |
| G10. A form that changes overnight | A daily check that catches an ATS release before a batch runs into it | 0 mentions of "canary". 1 ATS release changes every employer's form on that ATS at once (Hypothesis) | [Section 19.1][s19.1] |
| G11. The cost of the step loop | Tokens and minutes per form when the model sees screenshots at every step | [X43][ev-x43] counted no tokens. [Section 9.1][s9.1] prices text calls. [X44][ev-x44] counted them: $0.03 to $0.78 a finished form at API prices, and up to $1.37 for a form that hit the cap | [Section 9.1][s9.1] |
| G12. Limits per employer | Employers that cap applications per candidate in a period, and what a recruiter sees when 1 candidate applies to 30 jobs at 1 employer | 0 mentions of "cooldown". [Section 7.9][s7.9] covers limits per site, not per employer | [Section 7.9][s7.9] |
| G13. What the employer's own AI reads | What screening tools such as Workday's HiredScore or Eightfold score in an application, and whether they compare 1 candidate's applications | 0 mentions of "HiredScore". [Section 4.7][s4.7] scores jobs for the candidate, never the reverse | [Section 2][s2] |
| G14. The candidate's own fill as a recording | A take-over ([section 8.4][s8.4]) recorded as steps the app replays at the same tenant | No agent in the survey does it ([section 5.8][s5.8], L6). The app already saves facts from a take-over ([section 5.4][s5.4]) | [Section 5.8][s5.8] |
| G15. Instructions hidden in a posting | Text in a job posting written for an AI reader, such as an order to add a word to the cover letter | [Section 7.6][s7.6] lists page text as instructions as "Not measured here". The audit scanned 2,115 form fields for traps and found 0. Its row names form fields only, not posting text | [Section 7.6][s7.6] |
| G16. A mail that contradicts a newer one | An interview invite, then a late rejection for another role at the same employer | Now in [section 4.9][s4.9]: each mail keeps its own row, and the newest never wins by default | [Section 4.9][s4.9] |
| G17. 1 command that runs twice | The phone repeats a swipe made offline, or 2 devices act on 1 job | 0 mentions of a command ID in [section 13.2][s13.2]. The desktop stays the 1 source of truth, so each phone command needs an ID the desktop applies once | [Section 13.2][s13.2] |
| G18. Deleted data that comes back | A job or a fact the candidate deleted returns through phone sync or an import | 0 mentions of a deletion record in sync. Import never repeats an outside action ([section 19.6][s19.6]) | Sections [13.2][s13.2] and [19.6][s19.6] |
| G19. A secret in a log | A log line, a screenshot or a support file that holds a password or a session cookie | [Section 5.3][s5.3] fault 9: a password in a command would appear in a log | [Section 19.1][s19.1] |
| G20. Code that changes during a pause | A form paused overnight, and an app update in between changes the fill code | 0 mentions of a code version on an operation | [Section 19.1][s19.1] |

**These gaps as tests (Requirement).** Each gap above, and each case below from the Google Doc review of 2026-11-09, becomes 1 test with a recorded input: a board that returns a partial list, 1 posting for 3 cities, pay asked per month when the store holds a year, a resume parse that overwrites a typed field, a field that appears after an earlier answer, 2 fields with 1 label in 2 sections, a frame that replaces the page's controls, the candidate typing during a run, a driver that dies after the click, a receipt that arrives a day late, and a copyleft licence in a beta build.

## 23. References

Every source below was opened again on 2026-11-04 and checked against the claim that cites it, and each failed claim was corrected in place ([[E37]][ev37]). 9 pages could not be read: [[26]][r26], [[39]][r39], [[40]][r40], [[49]][r49], [[51]][r51], [[64]][r64] and [[67]][r67] refused or showed no text, and [[9]][r9] and [[48]][r48] were read only in part. Grades follow the lab report [[E6]][ev6]: A is peer-reviewed or measured here, B is vendor documentation, a preprint, or source code at a fixed commit, C is a vendor or press claim, D is a listing. No finding rests on a C or D source alone. Months are when the source was published or last read.

### 23.1 Outside sources

**Job sources and markets**

1. Google Search Central. [Job posting (JobPosting) structured data](https://developers.google.com/search/docs/appearance/structured-data/job-posting). Read 2026-10-28. B.
2. Summary of Brinkmann and co-authors, the Web Data Commons schema.org extraction of 2022 (WWW 2023), on the W3C [public-vc-edu list](https://lists.w3.org/Archives/Public/public-vc-edu/2023Sep/0002.html). September 2023. C. The primary paper was not opened.
3. Greenhouse. [Job Board API](https://developers.greenhouse.io/job-board.html). B.
4. Lever. [Postings API](https://github.com/lever/postings-api). B.
5. Ashby. [Public job posting API](https://developers.ashbyhq.com/docs/public-job-posting-api). B.
6. Udani. [Workday job boards have a JSON API too](https://dev.to/udaninn/workday-job-boards-have-a-json-api-too-its-just-better-hidden-23fl), and scraper vendors' pages on Apify. 2026. C.
7. JobsPipe. [Indeed Publisher API](https://jobspipe.dev/blog/indeed-publisher-api). 2026. C, from a vendor that sells a replacement.
8. [JobSpy](https://github.com/speedyapply/JobSpy), open-source job scraper, MIT. B.
9. Hacker News. [Algolia search API](https://hn.algolia.com/api). B.
10. Geekflare. [ATS statistics 2026](https://geekflare.com/guides/ats-stats/). 2026. C.
11. ResumeGeni. [ATS market share 2026: what 800 top employers run](https://resumegeni.com/research/ats-market-share-2026). June 2026. C.
12. [Common Crawl](https://commoncrawl.org/). B.

**Product forms and models**

13. Model Context Protocol. [Specification](https://modelcontextprotocol.io/specification). B.
14. [Agent Skills](https://agentskills.io/), the open format published by Anthropic in December 2025. B.
15. Anthropic. [Claude Code plugins](https://code.claude.com/docs/en/plugins). B.
16. Fernández. [career-ops](https://github.com/career-ops-hq/career-ops), MIT, formerly `santifer/career-ops`. Read at `46fb5ac` on 2026-10-20 [E7], and at `4cd1863` on 2026-10-29 [E32]. B.
17. Anthropic. [Pricing](https://www.anthropic.com/pricing), list prices of 2026-10-06. B.

**Chrome and the operating system**

18. Chrome for Developers. [Changes to remote debugging switches](https://developer.chrome.com/blog/remote-debugging-port). March 2025. B.
19. Chrome for Developers. [Let your coding agent debug your browser session with Chrome DevTools MCP](https://developer.chrome.com/blog/chrome-devtools-mcp-debug-your-browser-session). December 2025. B.
20. Chrome for Developers. [Timer throttling in Chrome 88](https://developer.chrome.com/blog/timer-throttling-in-chrome-88). January 2021. B.
21. Chrome for Developers. [Manifest: web_accessible_resources](https://developer.chrome.com/docs/extensions/reference/manifest/web-accessible-resources). B.
22. Chrome for Developers. [The extension service worker lifecycle](https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle). B.
23. Chromium. [`components/crx_file/id_util.h`](https://chromium.googlesource.com/chromium/src/+/HEAD/components/crx_file/id_util.h). B.
24. Chrome for Developers. [Chrome's two-week release cycle](https://developer.chrome.com/blog/chrome-two-week-release). March 2026. B.
25. StatCounter. [Desktop browser market share, worldwide](https://gs.statcounter.com/browser-market-share/desktop/worldwide/). September 2026. C.
26. Apple. [Passing control from one app to another with cooperative activation](https://developer.apple.com/documentation/appkit/passing-control-from-one-app-to-another-with-cooperative-activation). B.

**LinkedIn**

27. BleepingComputer. [LinkedIn secretly scans for 6,000-plus Chrome extensions](https://www.bleepingcomputer.com/news/security/linkedin-secretly-scans-for-6-000-plus-chrome-extensions-collects-data/). April 2026. C.
28. Benton Institute. [LinkedIn beats "BrowserGate" lawsuits over scanning users' Chrome extensions](https://www.benton.org/headlines/linkedin-beats-%E2%80%9Cbrowsergate%E2%80%9D-lawsuits-over-scanning-users%E2%80%99-chrome-extensions). September 2026. C.
29. LinkedIn Help. [46662, personalized invitations](https://www.linkedin.com/help/linkedin/answer/46662). Read 2026-10-25. B.
30. LinkedIn Help. [a550555, invitation limits](https://www.linkedin.com/help/linkedin/answer/a550555). B.
31. LinkedIn Help. [a551012, types of restrictions for sending invitations](https://www.linkedin.com/help/linkedin/answer/a551012/types-of-restrictions-for-sending-invitations). B.
32. LinkedIn Help. [a541643, InMail credits](https://www.linkedin.com/help/linkedin/answer/a541643). B.
33. LinkedIn Help. [a541684, Open Profile](https://www.linkedin.com/help/linkedin/answer/a541684/manage-your-open-profile-settings). B.
34. LinkedIn Help. [a564226, search limits](https://www.linkedin.com/help/learning/answer/a564226). B.
35. LinkedIn Help. [a548094, connecting out of network](https://www.linkedin.com/help/linkedin/answer/a548094). B.
36. LinkedIn Help. [a1341387, prohibited software and extensions](https://www.linkedin.com/help/linkedin/answer/a1341387), and the User Agreement section 8.2. B.

**The law and outreach vendors**

37. US Court of Appeals, 9th Circuit. [*hiQ Labs v. LinkedIn*](https://cdn.ca9.uscourts.gov/datastore/opinions/2022/04/18/17-16783.pdf). April 2022. A.
38. US Court of Appeals, 9th Circuit. [*Facebook, Inc. v. Power Ventures, Inc.*](https://cdn.ca9.uscourts.gov/datastore/opinions/2016/12/09/13-17102.pdf), 844 F.3d 1058. July 2016, amended December 2016. A.
39. MediaPost. [Appeals court again rejects Amazon bid to block Perplexity](https://www.mediapost.com/publications/article/417793/appeals-court-again-rejects-amazon-bid-to-block-pe.html). September 2026. C.
40. *LinkedIn Corp. v. Mantheos Pte. Ltd.*, [complaint](https://infobytes.orrick.com/wp-content/uploads/pdf/Buckley%20InfoBytes%20-%20LinkedIn%20Corp.%20v.%20Mantheos%20Pte.%20Ltd.%20et%20al%20-%20Complaint%202022.02.01.pdf). February 2022. A.
41. LinkedIn. [LinkedIn takes legal action to defend member privacy](https://news.linkedin.com/2025/linkedin-takes-legal-action-to-defend-member-privacy). 2025. B.
42. Digital Policy Alert. [Final judgment in LinkedIn v. ProAPIs](https://digitalpolicyalert.org/event/43954-us-district-court-issued-final-judgment-in-linkedin-v-proapis-data-scraping-lawsuit). 2026. C.
43. HeyReach. [HeyReach ban](https://www.heyreach.io/blog/heyreach-ban). August 2026. C.
44. Greenhouse. [Fraud detection and spam blocklist FAQ](https://support.greenhouse.io/hc/en-us/articles/45397259312027-Fraud-Detection-and-Spam-Blocklist-Security-Privacy-FAQ). January 2026. B.

**Detection and agents, research**

45. Vastel, Laperdrix, Rudametkin, Rouvoy. [FP-Scanner: the privacy implications of browser fingerprint inconsistencies](https://www.usenix.org/conference/usenixsecurity18/presentation/vastel). USENIX Security 2018. A.
46. Fayolle and co-authors. [On the Internet, nobody knows you're an LLM bot: unmasking web agents with multi-layer fingerprinting](https://arxiv.org/abs/2606.30119). June 2026. B.
47. Choudhary and co-authors. [What does it take to detect an AI agent? Minimal feature sets for behavioral detection under browser automation](https://arxiv.org/abs/2607.26935). July 2026. B.
48. Vastel, Rudametkin, Rouvoy, Blanc. [FP-Crawlers: studying the resilience of browser fingerprinting to block crawlers](https://www.ndss-symposium.org/wp-content/uploads/2020/02/23010.pdf). MADWeb at NDSS 2020. A.
49. Amin Azad, Starov, Laperdrix, Nikiforakis. [Web Runner 2049: evaluating third-party anti-bot services](https://link.springer.com/chapter/10.1007/978-3-030-52683-2_7). DIMVA 2020. A.
50. Li, Amin Azad, Rahmati, Nikiforakis. [Good bot, bad bot: characterizing automated browsing activity](https://www.securitee.org/files/goodbotbadbot_oakland2021.pdf). IEEE S&P 2021. A.
51. Khan and co-authors. [An empirical analysis of the commercial VPN ecosystem](https://doi.org/10.1145/3278532.3278570). IMC 2018. A.
52. Mi and co-authors. [Resident evil: understanding residential IP proxy as a dark service](https://cse.buffalo.edu/faculty/xmi/publication/resi_sp/). IEEE S&P 2019. A.
53. Mark, Gudith, Klocke. [The cost of interrupted work: more speed and stress](https://www.ics.uci.edu/~gmark/chi08-mark.pdf). CHI 2008. A.
54. Zhang, Yu, Yang. [Attacking vision-language computer agents via pop-ups](https://arxiv.org/abs/2411.02391). ACL 2025. A.
55. Evtimov and co-authors. [WASP: benchmarking web agent security against prompt injection attacks](https://arxiv.org/abs/2504.18575). NeurIPS 2025. A.

**Hosting and tools**

56. Simular. [Browserbase alternatives](https://www.simular.ai/alternatives/browserbase-alternatives), managed browser prices. October 2026. C.
57. AIMultiple. [ISP proxies](https://research.aimultiple.com/isp-proxies). October 2026. C.
58. AWS. [EC2 Mac FAQ](https://aws.amazon.com/ec2/instance-types/mac/faqs/). B.
59. AIMultiple. [CAPTCHA solving services](https://aimultiple.com/captcha-solving-services). August 2026. C.
60. Cloudflare. [Signed agents](https://blog.cloudflare.com/signed-agents/). August 2025. B.
61. OpenClaw. [Browser docs](https://docs.openclaw.ai/tools/browser). B.
62. [BrowserOS](https://github.com/browseros-ai/BrowserOS), AGPL-3.0, read at `03e05f4`, 2026-10-27. B.
63. Cua. [The no-foreground contract](https://cua.ai/docs/explanation/the-no-foreground-contract). B.
64. OpenAI. [Codex computer use](https://x.com/OpenAI/status/2044827932145897652). April 2026. C.
65. [Apify](https://apify.com/), hosted scrapers run on the user's own token. B.
66. [Web Data Commons, schema.org subsets of the October 2022 corpus](https://webdatacommons.org/structureddata/2022-12/stats/schema_org_subsets.html): `JobPosting` on 50,466 hosts and 4,126,373 URLs. B.
67. IAPP. [Operational impacts of India's DPDPA](https://iapp.org/resources/article/operational-impacts-of-indias-dpdpa-part1). C.
68. Apple. [Scheduling timed jobs](https://developer.apple.com/library/mac/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/ScheduledJobs.html), launchd's `StartCalendarInterval` across sleep. Read 2026-10-29. B.
69. Apple Developer Forums. [Scheduling power-on from a sandboxed app](https://developer.apple.com/forums/thread/851231), on `IOPMSchedulePowerEvent` needing root. Read 2026-10-29. C.
70. Google. [Restricted scope verification](https://developers.google.com/identity/protocols/oauth2/production-readiness/restricted-scope-verification). Read 2026-10-29. B.
71. BlueMail. [Gmail app passwords](https://bluemail.me/app-password/gmail/), on Workspace accounts and password changes. Read 2026-10-29. C.
72. [JSON Resume schema](https://jsonresume.org/schema). B.
73. OpenClaw skill catalog, ["Job Auto Apply"](https://openclaw-easy.com/skills/job-auto-apply.html), mirrored from ClawHub. Undated, read October 2026. D.
74. umerkha2007, [Linkedin-easy-apply-skill](https://github.com/umerkha2007/Linkedin-easy-apply-skill), README and `skill/SKILL.md`. Undated, read October 2026. B.
75. Tauri. [Updater plugin](https://v2.tauri.app/plugin/updater/), "Static JSON File". Undated, read November 2026. A.
76. Apple. [`NSApplication.applicationIconImage`](https://developer.apple.com/documentation/appkit/nsapplication/applicationiconimage), the Dock icon an app sets while it runs. The page needs script, so only its title was read. B.
77. Google Workspace Updates. [Prevent account takeovers with DBSC, now generally available in the Chrome browser for Windows](https://workspaceupdates.googleblog.com/2026/05/prevent-account-takeovers-with-DBSC-now-generally-available-in-the-Chrome-browser-for-Windows.html). May 2026. B.

**How agents see a page and act on it**

78. Harness. [Reverse engineering Comet](https://www.harness.io/blog/reverse-engineering-comet), Comet's own answers about how it reads a page. September 2025, updated August 2026. C. <!-- voice-ok -->
79. Polar. [Introducing Polar](https://polarbrowser.com/blog/introducing-polar). July 2026. C.
80. Polar. [Introducing Composer](https://polarbrowser.com/blog/introducing-composer). January 2026. C.
81. Digital Trends. [Polar, an AI browser from a former Perplexity engineer](https://www.digitaltrends.com/cool-tech/former-perplexity-engineer-launches-new-polar-ai-browser-which-aims-to-automate-repetitive-tasks/). July 2026. C.
82. Nous Research. [Hermes Agent browser docs](https://hermes-agent.nousresearch.com/docs/user-guide/features/browser). Read November 2026. B.
83. sshh12. [Claude for Chrome extension internals, v1.0.56](https://gist.github.com/sshh12/e352c053627ccbe1636781f73d6d715b), a reading of the extension's code. March 2026. C.
84. Microsoft. [Playwright MCP snapshots](https://playwright.dev/mcp/snapshots). Read November 2026. B.
85. Browserbase. [Stagehand `act()`](https://docs.stagehand.dev/v4/basics/act), version 4. Read November 2026. B.
86. [Skyvern README](https://github.com/Skyvern-AI/skyvern). Read November 2026. B.
87. [browser-use README](https://github.com/browser-use/browser-use). Read November 2026. B.
88. [browser-harness README](https://github.com/browser-use/browser-harness), with its benchmark measured 2026-10-14. Read November 2026. B.
89. [workflow-use README](https://github.com/browser-use/workflow-use). Read November 2026. B.
90. [Midscene README](https://github.com/web-infra-dev/midscene). Read November 2026. B.
91. OpenAI. [Computer-Using Agent](https://openai.com/index/computer-using-agent/). January 2025. Seen through a search summary, not opened. B.
92. Google. [Gemini Computer Use](https://docs.cloud.google.com/vertex-ai/generative-ai/docs/computer-use), and press on Gemini in Chrome's auto browse, January 2026. Seen through a search summary, not opened. B.
93. Li and co-authors. [FormFactory: an interactive benchmarking suite for multimodal form-filling agents](https://arxiv.org/abs/2506.01520). June 2025. B.
94. Lu, Yang, Shen, Awadallah. [OmniParser for pure vision based GUI agent](https://arxiv.org/abs/2408.00203). August 2024. Seen through a search summary, not opened. B.
95. Qin and co-authors. [UI-TARS: pioneering automated GUI interaction with native agents](https://arxiv.org/abs/2501.12326). January 2025. Seen through a search summary, not opened. B. <!-- voice-ok -->
96. Google. [Enhanced autofill](https://support.google.com/chrome/a/answer/16278400). Seen through a search summary, not opened. B.
97. Chrome DevTools Protocol. [The `Autofill` domain](https://chromium.googlesource.com/devtools/devtools-frontend/+/main/node_modules/devtools-protocol/pdl/domains/Autofill.pdl), experimental. Seen through a search summary, not opened. B.
98. DEV. [WebMCP in Chrome 149](https://dev.to/thousand_miles_ai/webmcp-in-chrome-149-web-pages-get-a-tool-api-for-ai-agents-bfi). 2026. Seen through a search summary, not opened. C.
99. Google. [Transition from less secure apps to OAuth](https://knowledge.workspace.google.com/admin/sync/transition-from-less-secure-apps-to-oauth), Workspace Admin Help, last updated 2026-10-26. Read 2026-11-09. A.

### 23.2 Evidence in this repo and the old repo

Paths under `evidence/` are in the lab repo, `SrinivasRavi/findsyoujobs-lab`, under `coding-agent/evidence/`, and each link here is a URL into it. The old app's code is public, and its `docs/internal/` is on the maintainer's machine only, so links into that folder work only there. Raw output that holds the home IP or the test account stays in `~/.findsyoujobs-lab/out/`.

| Code | File | What it holds |
|---|---|---|
| E1 | The old app, `~/dev/finds-you-jobs`, tag `v0.5.9-beta`, and its `docs/internal/` | Its measurements, its audit of 2026-10-14, its scraper and Applier |
| E2 | [`evidence/2026-10-18-old-app-modules/`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-old-app-modules/README.md) | The old app as 24 modules, and 9 findings |
| E3 | [`evidence/2026-10-17-ui-stack-spike/`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-17-ui-stack-spike/README.md) | The SwiftUI, Slint and Tauri first-frame and memory measurements |
| E4 | [`evidence/2026-10-18-stack-comparison/`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/README.md) | 9 engine setups, TLS, throttling, focus, the ATS defences, parallel load, the plugin boundary, the live view |
| E5 | [`evidence/2026-10-18-stack-comparison/browser-agents.md`][browseragents] | 40-plus agents and tools, ranked, with sources |
| E6 | [`evidence/2026-10-19-browser-detection-lab/lab-report.md`][labreport] | The lab report: [L1][l1] to [L18][l18], the arms, the source tables with grades |
| E7 | [`evidence/2026-10-20-prompts-vs-career-ops/prompts-vs-career-ops.md`][promptsvscareerops] | The old prompts against career-ops |
| E8 | [`evidence/2026-10-22-job-tool-census/`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-job-tool-census/README.md), with the ranked table in [`browser-agents.md` section 10](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/browser-agents.md#10-every-job-search-tool-we-found-ranked-by-mentions) | 100 job tools, their mentions, users and where they run |
| E9 | [`evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md`][linkedinautomationtools] | LinkedIn's limits, the outreach vendors, [X15][x15] to [X20][x20], the pacing and action ledger |
| E10 | [`evidence/2026-10-26-pending-tests/x12-off-the-shelf-agents.md`][x12offtheshelfagents] | [X12][x12] |
| E11 | [`evidence/2026-10-26-pending-tests/x21-extension.md`][x21extension] | [X21][x21] and [X21p][x21p] |
| E12 | [`evidence/2026-10-26-pending-tests/x21b-content-script.md`][x21bcontentscript] | [X21b][x21b] |
| E13 | [`evidence/2026-10-26-pending-tests/x24-lever-captcha.md`][x24levercaptcha] | [X24][x24] |
| E14 | [`evidence/2026-10-26-pending-tests/x25d-same-tab.md`][x25dsametab] | [X25d][x25d] |
| E15 | [`evidence/2026-10-26-pending-tests/x26-own-path-submits.md`][x26ownpathsubmits] | [X26][x26] and [X29][x29] |
| E16 | [`evidence/2026-10-26-pending-tests/x28-people-search-engines.md`][x28peoplesearchengines] | [X28][x28] |
| E17 | [`evidence/2026-10-26-pending-tests/x5-full-screen.md`][x5fullscreen] | [X5][x5] under the full-screen mode and the screen lock |
| E18 | [`evidence/2026-10-26-pending-tests/connect-test-and-withdraw.md`][connecttestandwithdraw] | [Q-CONNECT-TEST][q-connect] |
| E19 | [`evidence/2026-10-26-pending-tests/x22-program-made-attribution.md`][x22programmadeattribution] | [X22][x22] |
| E20 | [`evidence/2026-10-26-pending-tests/x18-posts-and-post-links.md`][x18postsandpostlinks], [`x16r-name-search.md`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x16r-name-search.md), [`x17-long-waits.md`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x17-long-waits.md) | [X16r][x16r], [X17c][x17c], [X18b][x18b] |
| E21 | [`runner/py/x27.py`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/runner/py/x27.py), raw in `~/.findsyoujobs-lab/out/x27/` | [X27][x27] |
| E22 | The old app's [`docs/internal/archived/discovery.md`][discovery] and `sidecar/modules/scraper/` | The 6 discovery lanes, 20 adapters, the 315-board registry, the Indeed and Naukri record |
| E23 | The old app's `docs/internal/evidence/2026-10-15-tailor-format/` | Tailoring cost per resume, and the subscription cap in `run.log` |
| E24 | The old app's `docs/internal/evidence/2026-09-25-scoring-bench/` | The scoring bench: 114 postings, 3 methods |
| E25 | The old app's [`docs/internal/applier/roadmap.md` section 6.4][roadmap-6.4], and [`docs/internal/audit-2026-10-14.md`][audit20261014] | Fill engines on 140 captured forms: the code pass and the vision loop |
| E26 | [`evidence/2026-10-26-pending-tests/data/`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/data) | `ar3-attach.json`, `ar7-primer.json`, `ar8-apple-events.log` |
| E27 | [`evidence/2026-10-18-gdpr-and-tos/`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-gdpr-and-tos) | GDPR and terms of service, from secondary sources |
| E28 | [`evidence/2026-10-26-pending-tests/invites-send-paths.md`][invitessendpaths] | The 5 invites: [S1][way-s1] with a note, [S1][way-s1] with a crash, [S2][way-s2], [S3][way-s3] and [S4][way-s4] |
| E29 | [`evidence/2026-10-26-pending-tests/x30-walled-boards.md`][x30walledboards] | [X30][x30]: Indeed, Glassdoor, Naukri and Seek in real Chrome, and 8 search engines |
| E30 | [`evidence/2026-10-29-parallel-apply/`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-parallel-apply/README.md) | [X31][x31]: 10 forms at once in 1 profile. [X32][x32]: what a page can read of it |
| E31 | [`evidence/codex/design.md`][design], with the verdict per point in [`evidence/codex/review.md`][review] | A Codex session's critique of this design, and which points it changed |
| E32 | [`evidence/2026-10-29-competitor-analysis/`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-competitor-analysis/README.md), with [`career-ops.md`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-competitor-analysis/career-ops.md) and [`career-ops-discord.md`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-competitor-analysis/career-ops-discord.md) | The competitors, career-ops read from its code, and 3 months of its users' Discord messages |
| E33 | [`evidence/2026-10-30-architecture-tests/`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-30-architecture-tests/README.md) | [X13][x13], [R3x][arm-r3x] on LinkedIn, [AR3][ar3] on the daily Chrome, and the runs refused |
| E34 | [`evidence/2026-10-30-board-agents/`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-30-board-agents/README.md) | [X34][x34]: public reports of applying through general agents, on Reddit and X |
| E35 | [`evidence/2026-11-03-limits-and-facts/`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-03-limits-and-facts/README.md) | Greenhouse's limits, X29b, X35, [X36][ev-x36] and [X37][ev-x37] |
| E36 | [`evidence/2026-10-29-launch-and-usage/`](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-launch-and-usage/README.md) | The launch prototype: the Discover list at 1,000 and 10,000 jobs, and idle use ([section 11.1][s11.1]) |
| E37 | [`evidence/2026-11-04-audit-checks/`][ev37] | The old app's measured size, X14's 2 lost days and their fix, and X13 under load |
| E38 | [`evidence/2026-11-04-rust-ui/`][ev38] | 5 Rust UI toolkits drawing the 13 languages, against Chrome ([section 11.7][s11.7]) |
| E39 | The old app's `docs/internal/rust-rebuild/docs/`, on the maintainer's machine: `browser.md`, `linkedin-plugin.md`, `chat-agent.md` and `brief.md` | The old app's design for its Rust rebuild, carried into sections [13.1][s13.1], [19.4][s19.4] and [19.7][s19.7] |
| E40 | [`evidence/2026-11-04-outside-checks/`][ev40] | Outside reports per lab experiment: issue trackers, vendor posts and user reports |
| E41 | [`evidence/2026-11-04-profile-routes/`][ev41] | X38: the reCAPTCHA v3 score and sign-ins per profile route. X39: Greenhouse submits per route. X40: the CDP client on 6 Chromium browsers |
| E42 | [`evidence/2026-11-05-agent-form-filling/`][ev42] | How 23 outside agents and tools see a form and act on it, with quotes and how each source was read |
| E43 | [`evidence/2026-11-09-duplicate-postings/`][ev43] | Stripe's and Databricks' Greenhouse boards on 2026-11-09: 1 posting for several cities, identical texts under 2 IDs, and 2 Seattle teams under 1 title |

<!-- link targets -->
[s3]: #3-what-the-old-app-taught
[s14]: #14-method
[s15]: #15-results
[s16]: #16-what-each-experiment-cant-show
[s17]: #17-errors-found-and-tests-not-run
[s23]: #23-references
[hub]: README.md
[ev1]: https://github.com/SrinivasRavi/finds-you-jobs/tree/v0.5.9-beta
[ev37]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-audit-checks/README.md
[ev25-roadmapmd64phase3model]: ../../../../finds-you-jobs/docs/internal/applier/roadmap.md#64-phase-3-model-rung-measured-the-vision-loop
[status]: ../../../../finds-you-jobs/docs/internal/status.md
[ev2]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-old-app-modules/README.md
[s18]: README.md#18-decisions-made
[R11.15]: ../../specs/11-applier.md#r11-15
[s17.2]: #172-what-the-assumptions-became
[s4]: finding-jobs.md#4-finding-every-job
[ev22]: ../../../../finds-you-jobs/docs/internal/archived/discovery.md
[x30]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x30-walled-boards.md
[s4.4]: finding-jobs.md#44-the-large-job-boards
[l9]: #l9
[x27]: #159-x27-signed-out-job-search-at-the-products-volume
[s4.6]: finding-jobs.md#46-measuring-coverage
[x28]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x28-people-search-engines.md
[s5]: applying.md#5-submitting-the-employers-form
[s3.1]: #31-its-numbers
[x26]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md
[x29]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md#x29-required-questions-on-300-greenhouse-forms
[x12]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x12-off-the-shelf-agents.md
[x24]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x24-lever-captcha.md
[x10a]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#2026-10-24-the-rerun-x10a
[s6]: linkedin.md#6-referral-asks-on-linkedin
[x17]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#103-x17-the-maintainers-referral-flow
[s6.4]: linkedin.md#64-ways-to-send-the-ask
[x21b]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21b-content-script.md
[x15]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#101-x15-what-linkedin-learns-about-how-a-member-reached-a-page
[x22]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x22-program-made-attribution.md
[s7]: browser-and-safety.md#7-keeping-the-candidate-safe
[l5]: #l5
[s15.11]: #1511-r3x-on-linkedin
[l6]: #l6
[l7]: #l7
[l2]: #l2
[x21p]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21-extension.md#x21p-the-list-linkedin-looks-for-2026-10-28
[l13]: #l13
[arm-r4]: #142-the-arms
[arm-r6]: #142-the-arms
[x14]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#9-does-the-users-own-machine-hold-while-the-machine-changes
[arm-r1]: #142-the-arms
[l14]: #l14
[s8]: browser-and-safety.md#8-leaving-the-candidates-screen-alone
[r20]: https://developer.chrome.com/blog/timer-throttling-in-chrome-88
[l18]: #l18
[x25]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/data/x25-focus-emulation.json
[x5]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x5-full-screen.md
[s8.3]: browser-and-safety.md#83-browseros-the-setup-that-showed-it-can-be-done
[x25d]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x25d-same-tab.md
[s9]: product-and-build.md#9-what-it-costs-to-run
[s10]: product-and-build.md#10-the-product-forms
[ev23]: ../../../../finds-you-jobs/docs/internal/evidence/2026-10-15-tailor-format
[s9.1]: product-and-build.md#91-the-model-is-the-main-cost
[n4]: README.md#n4
[n6]: README.md#n6
[n7]: README.md#n7
[n8]: README.md#n8
[n10]: README.md#n10
[s10.1]: product-and-build.md#101-each-form-against-the-candidates-needs
[x34]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-30-board-agents/README.md
[x33]: product-and-build.md#134-casey-on-any-job-board-with-a-general-browser-loop
[s5.2]: applying.md#52-accounts
[r44]: https://support.greenhouse.io/hc/en-us/articles/45397259312027-Fraud-Detection-and-Spam-Blocklist-Security-Privacy-FAQ
[s4.3]: finding-jobs.md#43-linkedin-as-a-source
[x2]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#63-invisible-scores-x2
[ev-x38]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-profile-routes/README.md
[l12]: #l12
[s7.5]: browser-and-safety.md#75-the-terms-and-the-law
[s4.9]: finding-jobs.md#49-the-job-search-mailbox
[values]: ../../VALUES.md
[ev-x36]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-03-limits-and-facts/README.md#x36-the-unattended-batch-on-greenhouse
[ev-x39]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-profile-routes/README.md#2-x39-real-submits-through-the-aged-profile-and-its-copy
[s4.5]: finding-jobs.md#45-fresh-alive-and-stored-once
[s5.6]: applying.md#56-the-documents
[ev-x42]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-ats-loop/README.md
[r10]: https://geekflare.com/guides/ats-stats/
[s5.1]: applying.md#51-who-guards-each-ats
[x8]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#67-the-place-ip-vpn-and-what-leaks-x8
[s15.5]: #155-q-connect-test-and-the-5-invites
[ev-x37]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-03-limits-and-facts/README.md#x37-invites-kept-and-the-referral-ask
[s5.3]: applying.md#53-the-apps-own-path-on-9-real-forms-x26
[s15.2]: #152-x12-ready-made-agents-on-real-forms
[s15.6]: #156-x24-levers-captcha-and-who-clicks
[s13.4]: product-and-build.md#134-casey-on-any-job-board-with-a-general-browser-loop
[x1]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#61-the-page-environment-x1-x5
[ev6-6]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#6-what-we-measured
[ev6-6.3]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#63-invisible-scores-x2
[x3]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#62-the-first-load-x3-and-x3w-on-95-pages
[x3w]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#62-the-first-load-x3-and-x3w-on-95-pages
[ev6-6.2]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#62-the-first-load-x3-and-x3w-on-95-pages
[x4]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#64-the-input-stream-x4
[x4r]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#64-the-input-stream-x4
[ev6-6.4]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#64-the-input-stream-x4
[x4h]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#64-the-input-stream-x4
[x4p]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/data/ar7-primer.json
[ar7]: browser-and-safety.md#ar7
[ev26-ar7primerjson]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/data/ar7-primer.json
[ev6-6.1]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#61-the-page-environment-x1-x5
[ev17]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x5-full-screen.md
[x6]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#65-linkedin-signed-in-x6
[ev6-6.5]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#65-linkedin-signed-in-x6
[x7]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#66-linkedin-signed-out-x7
[ev6-6.6]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#66-linkedin-signed-out-x7
[ev6-6.7]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#67-the-place-ip-vpn-and-what-leaks-x8
[x9]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#68-a-cloud-browsers-machine-run-locally-x9
[ev6-6.8]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#68-a-cloud-browsers-machine-run-locally-x9
[x10]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#69-workday-accounts-x10
[ev6-6.9]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#69-workday-accounts-x10
[x11]: #141-the-experiments
[ev10]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x12-off-the-shelf-agents.md
[x13]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-30-architecture-tests/x13-candidate-touches-a-run.md
[ev33-x13candidatetouchesaru]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-30-architecture-tests/x13-candidate-touches-a-run.md
[s8.4]: browser-and-safety.md#84-when-the-candidate-touches-a-run
[ev9-9]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#9-does-the-users-own-machine-hold-while-the-machine-changes
[x20]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#106-x20-does-google-list-linkedin-job-pages-today
[ev9-10]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#10-the-experiments-x15-to-x20
[x16r]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x16r-name-search.md
[x17c]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x17-long-waits.md
[x18b]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x18-posts-and-post-links.md
[x16]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#102-x16-a-name-search-from-linkedins-top-search-box
[ev20-x17longwaitsmd]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x17-long-waits.md
[x21]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21-extension.md
[ar4]: browser-and-safety.md#ar4
[ev11]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21-extension.md
[ar5]: browser-and-safety.md#ar5
[ev12]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21b-content-script.md
[ev19]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x22-program-made-attribution.md
[ev13]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x24-lever-captcha.md
[x25b]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/data/x25b.json
[x25c]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/data/x25c.json
[ev14]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x25d-same-tab.md
[ev15]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md
[ev21]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/runner/py/x27.py
[ev16]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x28-people-search-engines.md
[ev15-x26ownpathsubmitsmdx29]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md#x29-required-questions-on-300-greenhouse-forms
[q-connect]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/connect-test-and-withdraw.md
[ev18]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/connect-test-and-withdraw.md
[ev28]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/invites-send-paths.md
[ev29]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x30-walled-boards.md
[ar3]: browser-and-safety.md#ar3
[ar8]: browser-and-safety.md#ar8
[ev26-ar8appleeventslog]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/data/ar8-apple-events.log
[ev33-ar3dailychromemd]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-30-architecture-tests/ar3-daily-chrome.md
[x31]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-parallel-apply/README.md
[ev30]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-parallel-apply/README.md
[x32]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-parallel-apply/README.md#x32-what-a-page-can-see-of-10-tabs-at-once
[ev34]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-30-board-agents/README.md
[s5.4]: applying.md#54-missing-facts-decide-more-than-detection
[s17.3]: #173-tests-not-run-and-what-each-needs
[ev41]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-profile-routes/README.md
[as41]: #as41
[as44]: #as44
[ar1]: browser-and-safety.md#ar1
[ar12]: browser-and-safety.md#ar12
[ar9]: browser-and-safety.md#ar9
[ar10]: browser-and-safety.md#ar10
[arm-d1]: #142-the-arms
[ar11]: browser-and-safety.md#ar11
[lab-l1]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-1
[lab-l18]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-18
[ev6]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md
[arm-r2]: #142-the-arms
[arm-r0]: #142-the-arms
[lab-l2]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-2
[lab-l3]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-3
[lab-l4]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-4
[arm-r3x]: #142-the-arms
[lab-l5]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-5
[lab-l6]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-6
[arm-e1u]: #142-the-arms
[lab-l7]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-7
[s7.4]: browser-and-safety.md#74-what-linkedin-did-to-engines-other-than-chrome
[lab-l8]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-8
[lab-l9]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-9
[lab-l10]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-10
[lab-l11]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-11
[lab-l12]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-12
[lab-l13]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-13
[lab-l14]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-14
[lab-l15]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-15
[lab-l16]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-16
[lab-l17]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#finding-17
[s8.2]: browser-and-safety.md#82-keeping-hidden-work-at-full-speed
[ev26]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/data/ar3-attach.json
[s7.3]: browser-and-safety.md#73-linkedins-extension-scan
[as12]: #as12
[as13]: #as13
[as14]: #as14
[as16]: #as16
[as8]: #as8
[s6.3]: linkedin.md#63-ways-to-find-people
[as2]: #as2
[arm-r1fe]: #142-the-arms
[arm-r2f]: #142-the-arms
[ev33-r3xlinkedinmd]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-30-architecture-tests/r3x-linkedin.md
[arm-r3]: #142-the-arms
[arm-e1]: #142-the-arms
[arm-e2]: #142-the-arms
[ev6-7.6]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#76-background-work-on-macos-windows-and-linux
[x19]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#105-x19-linkedins-logged-out-job-search
[way-s3]: linkedin.md#64-ways-to-send-the-ask
[g1]: browser-and-safety.md#84-when-the-candidate-touches-a-run
[as45]: #as45
[s3.3]: #33-the-assumptions-under-test
[as32]: #as32
[as33]: #as33
[as34]: #as34
[as35]: #as35
[as40]: #as40
[as48]: #as48
[as3]: #as3
[as5]: #as5
[as6]: #as6
[as7]: #as7
[as9]: #as9
[as11]: #as11
[as19]: #as19
[as20]: #as20
[as21]: #as21
[as22]: #as22
[as23]: #as23
[as27]: #as27
[as38]: #as38
[as46]: #as46
[as47]: #as47
[as1]: #as1
[as10]: #as10
[as15]: #as15
[as17]: #as17
[as18]: #as18
[as25]: #as25
[as28]: #as28
[as30]: #as30
[as24]: #as24
[as26]: #as26
[as31]: #as31
[as29]: #as29
[as4]: #as4
[as36]: #as36
[as37]: #as37
[as39]: #as39
[as42]: #as42
[as43]: #as43
[spec11]: ../../specs/11-applier.md
[s15.3]: #153-ar3-ar7-and-ar8
[ev-x43]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-ats-loop/README.md#6-x43-the-agent-in-the-loop
[s11.3]: product-and-build.md#113-chrome-its-version-and-its-updates
[s10.4]: product-and-build.md#104-when-the-computer-sleeps
[s5.8]: applying.md#58-how-other-agents-see-a-form-and-act-on-it
[ev-x44]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-06-ways-to-fill/README.md#1-x44-6-views-of-the-same-forms
[ev-x45]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-06-ways-to-fill/README.md#2-x45-a-recorded-fill-replayed-at-the-same-workday-tenant
[ev-x47]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-06-ways-to-fill/README.md#3-x47-chromes-own-autofill
[s17.4]: #174-gaps-this-design-hasnt-covered
[ev-x48]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-06-ways-to-fill/README.md#4-x48-the-atss-own-fill-paths-and-webmcp
[s5.5]: applying.md#55-ways-to-fill-the-form
[r93]: https://arxiv.org/abs/2506.01520
[s19.2]: product-and-build.md#192-budgets-and-the-done-bar
[r82]: https://hermes-agent.nousresearch.com/docs/user-guide/features/browser
[values-items]: ../../VALUES.md#what-we-stand-for
[s10.3]: product-and-build.md#103-the-candidates-own-key-subscription-agent-and-workflow
[s19.1]: product-and-build.md#191-rules-that-hold-under-any-architecture
[s7.9]: browser-and-safety.md#79-limits-learned-respected-and-shared
[s4.7]: finding-jobs.md#47-putting-the-right-jobs-first
[s2]: README.md#2-what-the-candidate-needs
[s7.6]: browser-and-safety.md#76-what-a-general-browser-agent-exposes
[s13.2]: product-and-build.md#132-the-phone-companion
[s19.6]: product-and-build.md#196-export-and-import
[r26]: https://developer.apple.com/documentation/appkit/passing-control-from-one-app-to-another-with-cooperative-activation
[r39]: https://www.mediapost.com/publications/article/417793/appeals-court-again-rejects-amazon-bid-to-block-pe.html
[r40]: https://infobytes.orrick.com/wp-content/uploads/pdf/Buckley%20InfoBytes%20-%20LinkedIn%20Corp.%20v.%20Mantheos%20Pte.%20Ltd.%20et%20al%20-%20Complaint%202022.02.01.pdf
[r49]: https://link.springer.com/chapter/10.1007/978-3-030-52683-2_7
[r51]: https://doi.org/10.1145/3278532.3278570
[r64]: https://x.com/OpenAI/status/2044827932145897652
[r67]: https://iapp.org/resources/article/operational-impacts-of-indias-dpdpa-part1
[r9]: https://hn.algolia.com/api
[r48]: https://www.ndss-symposium.org/wp-content/uploads/2020/02/23010.pdf
[browseragents]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/browser-agents.md
[labreport]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md
[l1]: #l1
[promptsvscareerops]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-20-prompts-vs-career-ops/prompts-vs-career-ops.md
[linkedinautomationtools]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md
[x12offtheshelfagents]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x12-off-the-shelf-agents.md
[x21extension]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21-extension.md
[x21bcontentscript]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21b-content-script.md
[x24levercaptcha]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x24-lever-captcha.md
[x25dsametab]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x25d-same-tab.md
[x26ownpathsubmits]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md
[x28peoplesearchengines]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x28-people-search-engines.md
[x5fullscreen]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x5-full-screen.md
[connecttestandwithdraw]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/connect-test-and-withdraw.md
[x22programmadeattribution]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x22-program-made-attribution.md
[x18postsandpostlinks]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x18-posts-and-post-links.md
[discovery]: ../../../../finds-you-jobs/docs/internal/archived/discovery.md
[roadmap-6.4]: ../../../../finds-you-jobs/docs/internal/applier/roadmap.md#64-phase-3-model-rung-measured-the-vision-loop
[audit20261014]: ../../../../finds-you-jobs/docs/internal/audit-2026-10-14.md
[invitessendpaths]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/invites-send-paths.md
[way-s1]: linkedin.md#64-ways-to-send-the-ask
[way-s2]: linkedin.md#64-ways-to-send-the-ask
[way-s4]: linkedin.md#64-ways-to-send-the-ask
[x30walledboards]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x30-walled-boards.md
[design]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/archive/evidence/codex/design.md
[review]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/archive/evidence/codex/review.md
[s11.1]: product-and-build.md#111-the-ui-stacks
[ev38]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-rust-ui/README.md
[s11.7]: product-and-build.md#117-a-ui-drawn-in-rust-and-the-13-languages
[s13.1]: product-and-build.md#131-casey-the-chat-agent
[s19.4]: product-and-build.md#194-the-linkedin-module
[s19.7]: product-and-build.md#197-the-browser-host
[ev40]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-outside-checks/README.md
[ev42]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-05-agent-form-filling/README.md
[ev43]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-09-duplicate-postings/README.md
[ev-x44real]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-form-views-and-input/README.md#1-x44-submitted-10-real-applications-on-2026-11-06
[ev-x49]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-form-views-and-input/README.md#3-x49-os-input-into-a-chrome-window-the-candidate-cant-see
[ev-x50]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-form-views-and-input/README.md#4-x50-0-honeypots-on-33-forms
[ev-x50b]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-real-runs/README.md#x50b-honeypots-on-the-families-where-the-old-app-found-them
[ev-x46]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-form-views-and-input/README.md#5-x46-which-model-finds-the-right-field-and-a-defect-in-x44s-screenshots
[ev-x52]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-real-runs/README.md
[ev-x53]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-real-runs/README.md#x53-which-mouse-moves-reach-a-page-in-a-window-the-candidate-isnt-looking-at
[s18.3]: README.md#183-every-dimension-of-filling-a-form-and-which-combinations-ran
[x40]: product-and-build.md#113-chrome-its-version-and-its-updates
[s11.6]: product-and-build.md#116-the-plans
[s12.6]: browser-and-safety.md#126-which-profile-the-app-drives
[s5.9]: applying.md#59-how-the-form-skills-learn
[ev-bench]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-17-form-fill-benchmark/README.md
