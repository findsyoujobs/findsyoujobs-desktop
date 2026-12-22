# Finds you jobs: design review

This is the short version of the whole design, for your review in the Google Doc "FYJ Design 2". The Doc and this file hold the same text. Each heading is the design's own heading with its section number, and each section starts with a link to its long form in `coding-agent/docs/design/`.

**How a comment flows.** A comment on the Doc changes the long form first, then this short version, then the Doc. The long form keeps every source and measurement, and this version keeps the numbers that matter.

**Labels.** A **Decision** is your call, with its date. **Open** means you haven't decided: the section lists every option side by side, each with what was measured for it and against it. A **Lean** then gives each option, in 1 line, the agent's estimate of the chance the design converges on it, in percent, summing to 100. A **Hypothesis** is a claim no test has checked. Where you leaned toward an option without deciding, the section says so with the date.

**What to review first.** The browser operations: job search (section 4), form filling (section 5), referral asks (section 6), the candidate's safety and screen (sections 7 and 8) and the browser architectures (section 12). These sections changed most since your last read, and most of their questions are Open.

## Decisions made

These are all of your decisions, grouped by area, 1 line each. The long form is [design section 18.1](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/README.md#181-decisions-the-maintainer-made), with the date and the source of each.

**The promises to the candidate.** We never stop a candidate from breaking a company's terms of service. We never refuse a candidate service, or cite a company's rules as our reason. We never limit how many relevant jobs a candidate applies to. The only work the app declines is help after the submit and a false fact in a document.

**How the design is written (2026-11-14).**

- The design stays divergent. Every area without a Decision lists its options side by side until you ask to converge, then 1 Lean line in percent per option (2026-11-15).
- A form test fills a real form, clicks Submit and settles by reading. A run that stops before Submit is never a result.
- How the app sees a form, and how it clicks and types, wait on real submits measured per view, per input and per ATS family (X52).

**The product and its releases.**

- A desktop app. v0.1.0 needs no server of ours. v0.1.1 adds a server we host for managed AI, managed scraping and the phone relay. Shared limits and shared appliers come later.
- The repo is private through v0.1, and its signed builds go only to beta testers. The code goes public at v0.2.
- v0.1 ships through a public `findsyoujobs-releases` repo that holds only installers and the update manifest.
- Every version keeps every feature of the one before.
- v0.1 is the complete app, with all 14 build steps and real submits. The new app replaces the old one at v0.2, at parity or better.
- v0.1 has no telemetry, and v0.1.1 may add opt-in telemetry. Test first, always, with mutation testing on changed code.
- CI costs $0: an enterprise trial during v0.1, then a public repo after v0.1.1.
- The MCP door and agent skills come in v0.3. Voice input for Casey comes in v0.2. Casey on any job board, with a 1-click button per job board, comes in v0.2.
- No architecture is chosen until every architecture test has run.
- v0.1 requires Google Chrome. v0.2 adds every Chromium browser.
- We write the simplest code that works for all planned user journeys. No fallbacks by default. AI coding agents are known to write fallback code that makes it difficult to diagnose issues. Failing loudly is okay. But that doesn't mean you don't think of user journeys. AGENTS.md rule 1 holds it.

**Finding jobs.**

- Discovery reads LinkedIn's signed-out tier in v0.1, and adds a cookieless Apify actor in v0.2.
- Autopilot clicks Cloudflare's box itself and never stops to ask. Indeed is read signed in.
- Onboarding asks language first, then country. Titles come from the resume and are added at once. Each job type has 1 toggle, all on.
- 1 job-search mailbox, managed in the app per workspace, and 2 workspaces may share 1. A candidate may add none, and every journey then still works by hand. Mail moves each application's stage, and job alert mails are a source from v0.1.1. OAuth first, IMAP with an app password for the rest.
- 1 job-search email address goes on every job board, ATS account and form. The resume's email must match it, and the app says so when it doesn't.
- Scoring ships 3 methods in v0.1, LLM, Jev and keywords, each with its price.
- Each job carries 3 protection flags: yellow, orange and red. A flag warns and never hides a job. A green flag for a checked, clean job is Open.

**Applying.**

- Under auto-apply, every action a form needs is allowed. An exception needs your approval. Auto-apply is on by default, and with it off a clean fill waits for the candidate's Submit.
- The app's own code fills first, and the model fills what the code declines. Shared appliers come in v0.3.
- Answers come from the store or reasoning on it. A question the store can't answer gets the nearest true answer, the form goes on, and the question goes once to the "Questions to answer" list. Skipping a form is a counted failure, never a setting.
- Each stored answer is Direct, by default, or Deduce. No answer crosses workspaces.
- The store fills as forms ask. The country questionnaire comes in v0.2.
- Identification documents, such as the PAN card, go only to an employer on its own domain or a known ATS.
- The app signs NDAs and attestations in the candidate's name, and keeps each signed form.
- ATS accounts: create first, then sign in if the account exists. 1 default password per install. The app verifies email itself, never signs out, and signs in only when a page asks.
- A form is resubmitted only on proof the first try failed. A failed step gets its fix, then at most 2 retries.
- Applying waits up to 2 days for a referral reply. That wait is for full automation only. The candidate can start applying at any time, by moving the card to Apply or pressing Apply on it.
- Up to n forms open (n is 10 today and may grow), at most 1 per site, 1 typed into at a time because a page can see other tabs of its site typing at once (X32), each with its answers built before its page opens on Greenhouse, Lever and Ashby, which publish their questions. Where the window sits was reopened on 2026-11-14.
- Every file and form looks hand-made, with no tool name and no hidden text.
- Everything after the submit is out of scope.

**Documents.**

- A setting turns tailored resumes on or off, and another turns cover letters on or off. With tailoring off, the app sends the master resume.
- v0.1 checks documents with the fact gate in code only. No second model checks them. The fact gate is ordinary code with no model call. It blocks a document holding a number, employer, title or tool that the master resume and the stored facts lack.
- A document that fails a gate in code is never used. The app regenerates it with the failure named. The retry may use only the master resume and the stored facts, each as its Direct or Deduce setting allows.

**LinkedIn.**

- The session never leaves the device.
- v0.1 ships the LinkedIn code inside the private binary. v0.2 moves it, and the auto-apply code, to their own public repos as opt-in downloads.
- The 3 monthly notes go to the 3 best-scored asks. If LinkedIn changes the limit of 3, the app uses the account's current limit. Every other ask is a bare invite, then a message.
- Every result, pick and send is a row with a state.
- Each opener comes from a pool, and the model gets no other member's data.
- LinkedIn's mobile endpoints are out, untested.
- For reachout, prioritize a lesser degree of connection first. For example, a 2nd degree is better than 3rd and so on.

**Safety.**

- The app recognizes each risk signal, pauses only what it touches, and lifts the pause itself. After a LinkedIn checkpoint, sends resume once the session works again and the candidate clicks Continue on 1 prompt. A risk signal is an answer the app can name for sure, such as HTTP 429, and never a slow answer.
- The candidate sees every signal in a risk view, cleared ones included. The risk view sits in the Analytics tab.
- 3 risk positions, Safest by default, set how far the app backs off after a signal.

**The app and its data.**

- 1 person per install. Workspaces come in v0.1.1, up to 5, sharing only the browser profile and the limit ledgers.
- The UI is design 2a light and 2b dark. (https://claude.ai/artifact/RWm5MRGuAYfeWUMbYAc1iK#artboard-9c0c4fe6d695)
- The app keeps the Mac awake only while work runs.
- v0.1 exports all data as plain files, and imports them.
- No fixed launch, size or memory target. CI fails a build more than 20% worse than the last release.
- v0.1.0 has no phone app. v0.1.1 syncs the phone by QR on the same Wi-Fi and through our end to end encrypted relay.
- Each application card has a History tab. The app logs at 4 levels.

**v0.3: shared appliers.** If candidate A applies at 1 employer, candidate B's app a month later should already hold code that fills that form. Apps send anonymized fill logs, opt-in, to a server of ours, and we write the applier from them.

## Work running now

This section is the live log of the runs you authorized on 2026-11-14. It changes as each result lands, and the design text below changes when a stage ends. The full record is the evidence file `evidence/2026-11-14-real-runs/README.md`.

**X63 and the learnings crate, 2026-11-20.** browser-use 1.0.6 ran 15 rows on the lab Chrome, on Claude through a local bridge. By each job's last row, it submitted 7 of 11 jobs, on all 5 ATS families. Mastercard Pune waits for a 4th try, after a bridge defect, a quit with no readable cause and the Claude session limit. Each lab failure is now Rust code with a test on the recorded case: 56 tests, and 22 old defects put back, all caught. x44's results file holds 82 jobs that end in a submit. The full record is `evidence/2026-11-20-browser-use-tools/README.md`, and the retro is `evidence/2026-11-20-session-retro/README.md`.

**Paused for a retrospective, 2026-11-17.** You asked for a look back instead of more runs of the same plan. The queue stopped after its 78th run, at 04:58 UTC, and its 196 remaining rows wait in `plan-paused.json`. The retrospective is `evidence/2026-11-17-form-fill-retro/README.md`. It finds 3 faults in the method. X52 ran a fixed plan, so a failure never changed the next run. No run learned from an earlier one. No off-the-shelf agent ran on the same jobs. The next session benchmarks BrowserOS neo, Hermes Agent, Comet, Polar, Opera Neon, Claude in Chrome and OpenClaw on a fixed job set, logs every strategy their traces show, and tests 1 fix per cause.

**X52, real submits per view, per input and per ATS.** The queue runs 1 real form at a time, and each run clicks Submit and settles by the confirmation page or the receipt mail. The Chrome window sits almost off the left edge of the screen, at x = -1360, and macOS keeps 40 px of it on screen. The Mac stays awake while its lid is open. A closed lid sleeps the Mac, which stopped the queue for 14 hours on the night of 2026-11-14.

<!-- x52:live -->
| | Runs |
|---|---|
| In the plan | 78 |
| Ended | 78, to 2026-11-17 04:58 UTC |
| Submitted | 44: 31 on SmartRecruiters, 13 on Workday |
| Not sent | 34 |
| Workday runs that reached Submit | 13 of 31 |
| Paused | 196 rows, for the retrospective |
| Held | 19 Barclays rows, which run last, after a password reset |
| Held | 19 P5 rows, until P5 changes |
<!-- /x52:live -->

**At 09:55 UTC on 2026-11-15,** the queue restarted with 287 rows left. Cisco's P1 run had clicked Submit at 19:01 UTC and shown "Application Submitted". 2 minutes later the lid closed and the Mac slept until 09:38 UTC. The queue halted on that open click, as designed, and the agent settled it from the page. Cisco sent no receipt mail.

**The runner defects.** Defects 1 to 6 and 9 to 14 each sent nothing. Defect 8 sent 1 job a second application:

1. A shared count of failed clicks and unreadable replies ended a run early.
2. Bosch's "I'm interested" link wasn't drawn at 4 s.
3. Accenture's "Sign in with email" page read as signed in.
4. P1 couldn't click SmartRecruiters' Next, a custom `spl-button`.
5. Workday's "verification email sent" notice drew after the runner looked.
6. The verify check matched the form's own label, "Verify New Password".
7. The lid closed 2 minutes after Cisco's Submit, and the Mac slept for 14 hours.
8. 2 agent sessions each ran a queue at 09:44 UTC on 2026-11-15, and both sent ServiceNow job 744000161222109 an application, 1 minute apart. The receipts came at 09:49:21 and 09:50:18 UTC. The queue now refuses to start while another queue runs, and x44 reads the results again right before it clicks Submit.
9. Cisco's school list lacks University at Buffalo, and the rules gave no fallback, so P3 and P4 ran out of rounds on the search. Since 11:10 UTC on 2026-11-15 the rules say: after 3 search terms, pick "Other", else delete the entry.
10. Guidewire drew its "verify your account" notice after it swapped in its sign-in form, and the runner had stopped waiting at the swap. It now waits on the sign-in form too, and the row runs again.
11. Barclays had an account for this email from the old app, made on 2026-08-10, and no stored password. The Create Account click led back to sign-in, and the runner took it as signed in. The runner now checks the settled page. Barclays' 19 rows run last: you decided on 2026-11-15 that the agent resets the password through Barclays' "Forgot your password?" link after the other rows end.
12. The lid closed again, on battery, from 12:11 to 18:06 UTC. A page read after the wake crashed a Bosch run before Submit, and nothing was sent. Page reads now retry, and the row runs again.
13. The runner's reply parser failed 4 of 8 model answers on a Cisco run, and the run ended early. The parser now tries each JSON block in a reply, and the row runs again.
14. P5's model sometimes answers as a tool call instead of JSON. That lost 1 to 4 rounds per P5 run and ended 1 run. The parser now reads it, and the row runs again.
15. The lid closed a third time, at 05:44 UTC on 2026-11-16, and the Mac slept on battery. The runner killed CrowdStrike's P3 run after 496 minutes, and the queue halted for 14 hours. The run never clicked Submit. A killed run with no Submit click now runs again once, and the queue goes on.

**The Workday outage.** On 2026-11-14 at 14:52 UTC, 31 of 35 Workday tenants answered with Workday's outage page, [static.community.workday.com/maintenance-page.html](https://static.community.workday.com/maintenance-page.html): "Workday is currently unavailable. We are experiencing a service interruption." These are the pages tried, with the HTTP answer to a plain request:

- **302 to Workday's outage page, 19 tenants:** [adobe](https://adobe.wd5.myworkdayjobs.com/en-US/external_experienced), [intel](https://intel.wd1.myworkdayjobs.com/en-US/External), [autodesk](https://autodesk.wd1.myworkdayjobs.com/en-US/Ext), [mastercard](https://mastercard.wd1.myworkdayjobs.com/en-US/CorporateCareers), [paypal](https://paypal.wd1.myworkdayjobs.com/en-US/jobs), [workday](https://workday.wd5.myworkdayjobs.com/en-US/Workday), [broadcom](https://broadcom.wd1.myworkdayjobs.com/en-US/External_Career), [hpe](https://hpe.wd5.myworkdayjobs.com/en-US/Jobsathpe), [target](https://target.wd5.myworkdayjobs.com/en-US/targetcareers), [analogdevices](https://analogdevices.wd1.myworkdayjobs.com/en-US/External), [micron](https://micron.wd1.myworkdayjobs.com/en-US/External), [ciena](https://ciena.wd5.myworkdayjobs.com/en-US/Careers), [motorolasolutions](https://motorolasolutions.wd5.myworkdayjobs.com/en-US/Careers), [citi](https://citi.wd5.myworkdayjobs.com/en-US/2), [blackrock](https://blackrock.wd1.myworkdayjobs.com/en-US/BlackRock_Professional), [statestreet](https://statestreet.wd1.myworkdayjobs.com/en-US/Global), [fmr](https://fmr.wd1.myworkdayjobs.com/en-US/FidelityCareers), [thomsonreuters](https://thomsonreuters.wd5.myworkdayjobs.com/en-US/External_Career_Site), [athenahealth](https://athenahealth.wd1.myworkdayjobs.com/en-US/External).
- **500, and the page's script sends the browser to Workday's maintenance page, 12 tenants:** [walmart](https://walmart.wd5.myworkdayjobs.com/en-US/WalmartExternal), [kla](https://kla.wd5.myworkdayjobs.com/en-US/Search), [amd](https://amd.wd1.myworkdayjobs.com/en-US/External), [qualcomm](https://qualcomm.wd5.myworkdayjobs.com/en-US/External), [dell](https://dell.wd1.myworkdayjobs.com/en-US/External), [arm](https://arm.wd3.myworkdayjobs.com/en-US/Careers), [nxp](https://nxp.wd3.myworkdayjobs.com/en-US/careers), [wellsfargo](https://wellsfargo.wd1.myworkdayjobs.com/en-US/WellsFargoJobs), [morganstanley](https://morganstanley.wd5.myworkdayjobs.com/en-US/External), [ge](https://ge.wd5.myworkdayjobs.com/en-US/GE_ExternalSite), [gehealthcare](https://gehealthcare.wd5.myworkdayjobs.com/en-US/GEHC_ExternalSite), [honeywell](https://honeywell.wd5.myworkdayjobs.com/en-US/Honeywell).
- **200, with a job API that answered, 4 tenants:** [cisco](https://cisco.wd5.myworkdayjobs.com/en-US/Cisco_Careers), [salesforce](https://salesforce.wd12.myworkdayjobs.com/en-US/External_Career_Site), [db](https://db.wd3.myworkdayjobs.com/en-US/DBWebsite), [zoom](https://zoom.wd5.myworkdayjobs.com/en-US/Zoom).

Others reported the same outage:

- [LiveNOW from FOX](https://www.livenowfox.com/news/workday-outage-means-employees-across-thousands-businesses-cant-access-accounts), published 2026-11-13 21:34 EST: "An outage on the human resources platform Workday began Friday", with "nearly 3,000 outage reports" on Downdetector "shortly after 5 p.m. Friday". A Workday spokesperson said: "Some of our customers are experiencing a service disruption and we're working urgently to investigate and resolve the issue."
- [Fox Business](https://www.foxbusiness.com/technology/software-company-thousands-fortune-500-clients-joins-microsoft-experiencing-major-outage), published 2026-11-14 08:13 EST: customers were "still unable to access the platform Saturday". It quotes the page text the lab's requests got.
- [StatusGator](https://statusgator.com/services/workday) listed "Nov 14, 2026 11:14 AM, Service unavailable due to server issues", with India among the top reporting places.
- [Instatus](https://instatus.com/now/workday.com) and [IsDownNow](https://isdownnow.com/status/workday/) counted 932 and 3,261 user reports in the hour before about 15:05 UTC. These count crowd reports, so they show people saw the outage, not its cause.
- Workday's own status page, [community.workday.com/trust/status](https://community.workday.com/trust/status), needs a Workday customer login, so the agent couldn't read it.

The runs did not wait. The agent tested 87 Workday employers, and 18 answered: Accenture, Barclays, LSEG, Cisco, Deutsche Bank, Salesforce, PwC, Guidewire, CrowdStrike, Visa, Trimble, Philips, Gartner, Motorola Solutions, Zoom, Expedia, Sprinklr and Red Hat. Their 870 India engineering jobs went into X36's scorer, and the jobs that fit went into the plan. Salesforce stays out, because the candidate applied there before.

**Done today.**

- **Honeypots, recounted (X50b).** Live hidden traps on BambooHR, Breezy, JazzHR, Oracle and Workday. A check of each field's drawn box missed Oracle's and Workday's, and a check of names and labels caught them.
- **Mouse moves (X53).** OS mouse moves reach the page only while the real cursor is over the window. CDP moves always arrive.
- **P7 is built.** It sees only the window as macOS draws it, and acts with the real cursor and keyboard.

## 1. The candidate and the work

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/README.md#1-the-candidate-and-the-work)

**What it says.** The candidate is 1 person looking for a job, often under stress, who sends 50 to 5,000 applications before an offer. 500 to 1,000 is typical. The work before an interview is 6 jobs: find the openings, judge each one, write the documents, fill the employer's form, ask for a referral, and track it.

At 1,000 applications this is a second full-time job, with no pay and no team. LinkedIn's signed-out page shows at most "Over 200 applicants", and 439 of 980 jobs in X27 showed that cap. Signed in, the maintainer sees "Over 100 applicants".

**The bar (Requirement).** Once the app is set up and auto-apply is on, the candidate spends 0 seconds on submitting applications. Every application still gets a tailored resume, a cover letter and referral asks. Real submits on real forms are the test.

## 2. What the candidate needs

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/README.md#2-what-the-candidate-needs)

**What it says.** 12 needs drive the design, and sections 4 to 9 take them 1 at a time:

| # | The need | Section |
|---|---|---|
| N1 | Every relevant job, found within a day or the scan interval the candidate sets, and stored once | 4 |
| N2 | The right jobs first, by a score with reasons where the method gives them | 4.7 |
| N3 | True documents, holding only the candidate's facts | 5.6 |
| N4 | Forms submitted, start to end, accounts and email codes included | 5 |
| N5 | Referral asks, inside LinkedIn's limits | 6 |
| N6 | Safe accounts: record each risk signal, pause only that site, keep other work running, never lose data | 7 |
| N7 | A free screen while the work runs | 8 |
| N8 | A low bill: only model tokens | 9 |
| N9 | The candidate's own key, subscription, agent and workflow | 10.3 |
| N10 | Privacy: data stays on the machine | 10.1 |
| N11 | Honesty: what ran, what it cost and what it risks, and nothing irreversible from a guess | 5.7, 7.8 |
| N12 | Calm: no streaks, fewer than 5 notifications a day | 19.5 |

The old app's v0.5.9 has every feature except these new ones: suggested titles, job types, autopilot submit, stage updates from mail, alert mails as a source, Casey, the phone companion, export and import, and workspaces.

## 3. What the old app taught

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/evidence.md#3-what-the-old-app-taught)

**What it says.** The old app is a Tauri shell over a 237 MB Python backend. Its Applier tried 8 real forms and submitted 0: 2 captchas, 1 login wall, 2 engine errors, 1 click timeout and 2 stuck. Offline, its code alone filled 135 of 140 captured forms at $0, and a vision model filled 137 at $0.48 a form, but the shipped app used neither.

3 lessons are Requirements here. The engine that wins the benchmark is the one that ships. Every document the app writes reaches the employer. The Applier isn't done until it submits on real forms.

The project listed 48 assumptions about where the hard parts are. The tests overturned 21, narrowed 10 and confirmed 4, and 13 are still open or untested (section 17.2).

## 4. Finding every job

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/finding-jobs.md#4-finding-every-job)

If a posting exists on the internet, the app finds it within a day by default, or at the scan interval the candidate sets: every hour, every few hours or on each app open, stores it once and shows its age. Each job the app misses hurts the candidate. Fit is judged when a job is scored, never when it is scanned, and a poor fit is ranked lower, never hidden.

### 4.1 Where a posting appears

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/finding-jobs.md#41-where-a-posting-appears)

**What it says.** A posting can appear in 9 kinds of place:

| Place | How a program reads it | What's measured |
|---|---|---|
| A hosted ATS board, such as Greenhouse, Lever or Ashby | A public JSON endpoint, no key | 1 request returns every job with its full text. X29 read 300 Greenhouse jobs and every required question on those jobs' application forms |
| An enterprise ATS, such as Workday or iCIMS | Workday's undocumented jobs endpoint. The others: the page, found by a web search for the employer's careers page | The old app's Workday adapter. The others unmeasured |
| An employer's own careers page | JSON-LD, else the HTML | Not measured |
| LinkedIn | 2 signed-out guest endpoints | 904 of 916 job pages in 9 hours, 0 sign-in walls (X27). HTTP 429 on 8 of 1,048 requests on day 1 and 18 of 756 on day 2. The maintainer's Lean for signed-out reads: 80% |
| Large job boards: Indeed, Glassdoor, Naukri, Seek | Pages in a real browser | Plain HTTP, meaning curl and curl_cffi copying Chrome's handshake, got 403 on every job page. Real Chrome read 150 pages each with 0 blocks (X30). The maintainer's Lean for real Chrome: 90% |
| Aggregators: The Muse, RemoteOK, Remotive, Arbeitnow | Public APIs, or pages in a real browser (Open, below) | The old app reads 4 |
| Search engines | `site:` queries | For the job boards, 3 of 10 engine-found jobs were still open |
| Social posts: HN "Who is hiring?", LinkedIn posts | HN's API, LinkedIn's posts search | The old app reads HN's monthly thread. People add to it all month, so the app reads it at the scan interval. LinkedIn's posts search comes first in priority |
| Never posted | No program can read them | Only a referral ask reaches them, or the candidate adds the job by hand |

Job alert mails are 1 more source, read from the job-search mailbox from v0.1.1. The app also finds the saved search behind each alert and runs it itself, so the candidate need not sign up for alerts. Market share decides which adapters matter: Greenhouse 19.0%, Workday 17.5%, Lever 15.6% and iCIMS 14.4% in Jobscan's sample of 13,000 companies.

**How the app reads an employer's own page (Open).** Nothing is measured. The options are JSON-LD with no browser, the rendered DOM, the page text to a model, a screenshot to a vision model, a parser per site, or the first 4 in order, stopping at the first that gives a job.

**Lean.** E6 50%, E2 15%, E3 15%, E1 10%, E4 5%, E5 5%.

**How the app reads each place (Open).** The maintainer asked why pages in a real browser are not an option for every place. R1 is an API or endpoint from the app's own HTTP client: 1 request returns many jobs, but an undocumented endpoint such as Workday's can change without notice. R2 is the pages in the candidate's real Chrome: slower, and it keeps working when an endpoint changes. No maintained open list of Workday sites exists, so the app builds its own and opens only Workday hosts.

**Lean.** Large job boards: R2 90%, R1 10%. Workday: R2 50%, R1 50%. Official APIs: R1 90%, R2 10%.

### 4.2 Employers the app doesn't know yet

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/finding-jobs.md#42-employers-the-app-doesnt-know-yet)

**What it says.** The old app's registry held 315 ATS boards, picked by hand for 1 candidate in India. A new candidate in another city starts with the wrong list. The app can grow the list in 9 ways (Open):

| Way | Measured | Cost and limit |
|---|---|---|
| D1. Follow a job board's link to the employer's form | 0 of 664 off-site LinkedIn jobs show the address signed out | Needs the signed-in session |
| D2. A search engine, scoped to ATS hosts | The old app's Brave lane | 2,000 free Brave queries a month. Google is unstable for `site:` |
| D3. Common Crawl's job markup | Not measured | Weeks old, so it finds employers, never fresh jobs |
| D4. Guess the ATS board's address from the company name | Not built | 1 cheap request per guess |
| D5. Certificate logs | Not measured | Hosted ATSs share hosts, so the logs likely miss them |
| D6. The candidate names a company | The old app's watchlist | Depends on the candidate |
| D7. A shared registry across installs | Not built | Needs a server of ours |
| D8. A registry shipped in each release | Not built | No server. As fresh as the last release |
| D9. A paid dataset, such as TheirStack or Coresignal | Not checked | Price and licence unknown |

**Lean.** As the main way in v0.1, D8 35%, D4 20%, D2 15%, D1 10%, D6 10%, D3 5%, D9 5%, D5 0%, D7 0%.

**Scam boards (Open).** HTTPS doesn't stop a scam board, because certificates are free. The options are a host rule that keeps only known ATS hosts and the employer's own domain, a model check per posting, and the 3 protection flags, which are a Decision and warn without dropping the job.

**Lean.** The host rule 45%, the flags alone 40%, a model check per posting 15%.

**To review.** Q-REGISTRY: how a new candidate starts with a list of employers with no server of ours, and whether to sell the list as a service. Q-DATASETS needs a research pass first.

### 4.3 LinkedIn as a source

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/finding-jobs.md#43-linkedin-as-a-source)

**What it says.** LinkedIn shows jobs signed out, so the app reads them with no account at risk. Signed out, LinkedIn hides exactly what the old app's plan needed: in X27, all 664 off-site jobs opened a sign-in box with no employer address. So LinkedIn finds the job, and the app finds the employer's form another way: D4, D2, or 1 signed-in click.

**Status.** Decision: v0.1 reads the signed-out search, and v0.2 adds a cookieless Apify actor on the candidate's own token.

### 4.4 The large job boards

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/finding-jobs.md#44-the-large-job-boards)

**What it says.** The old app gave up on Indeed and Naukri after plain HTTP got 403. X30 tried real Chrome, signed in and signed out:

| Job board | Pages read with no pause | Blocks | Where Apply leads, signed in |
|---|---|---|---|
| Naukri | 150 | 0 | The employer's page. Naukri logs the click as an apply |
| Seek | 150 | 0 | Seek's own Quick apply, 17 of 20 |
| Glassdoor | 150 | 0 | The employer's page |
| Indeed, signed in | 150 | 0, and 3 of 3 Cloudflare boxes cleared with 1 click | The employer's page, 5 of 5 |
| Indeed, signed out | 16, then a sign-in wall on page 2 | By rule | Indeed's sign-in |

The route decided whether a page loaded: a job opened by a click on its result card always loaded, and only jobs opened by address showed Cloudflare's box. Both challenges were gone within a minute. A day of discovery needs about 1,000 pages across all sources, far under these runs.

**What a person never sees (Open).** Each Indeed results page holds 1 hidden job link with a fake key, such as `a1b2c3d4e5f67890`, which answers "Not Found". It looks like a trap for scrapers (Hypothesis). The options are to open only links the page draws, or every link in the page's code. Opening it drew no check in 1 trial.

**Lean.** Drawn links only 80%, every link 20%.

**A click records an apply (Open).** On Naukri, 5 clicks on "Apply on company site" filed 4 applications in the candidate's record. The options are to follow Apply only for a job the app means to apply to, to follow it for every job, or to find the form through D2 or D4.

**Lean.** Follow Apply only for a job the app means to apply to 60%, find the form through D2 or D4 30%, follow it for every job 10%.

### 4.5 Fresh, alive and stored once

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/finding-jobs.md#45-fresh-alive-and-stored-once)

**What it says.** The app reads every source at least once a day and shows each job's age. Before it spends money on tailoring, it reads the posting once more.

The posting ID is the only safe key (Fact). Stripe's board lists "Software Engineer, New Grad" 8 times with 8 IDs, and the Dublin and London texts are identical. 2 Seattle postings with 1 title share 41% of their text, so they are 2 teams.

**1 job, many postings (Open).** The options are to keep every posting and mark near-duplicates, as the old app does, to merge them into 1 job, to group by the employer's requisition ID, or to keep a graph of likely pairs. A merge by text would have joined Stripe's Dublin and London jobs.

**Lean.** Mark near-duplicates 60%, a graph of likely pairs 20%, group by requisition 15%, merge 5%.

**When a job closes (Open).** The options are the job's own page, or 2 days absent from complete scans and then a failed page. A partial scan never closes a job (Requirement): if a board that listed 300 jobs returns 20, the 280 stay open.

**Lean.** Its own page or 2 days absent and a failed load 80%, its own page alone 20%.

Each job keeps 4 times: posted, first seen, last listed and last checked.

### 4.6 Measuring coverage

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/finding-jobs.md#46-measuring-coverage)

**What it says.** "Every job" needs a number (Hypothesis). Each week the app samples jobs for the candidate's titles and places from LinkedIn and Google's job results. The share it already holds is its recall, and each missed job names the next adapter to build.

### 4.7 Putting the right jobs first

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/finding-jobs.md#47-putting-the-right-jobs-first)

**What it says.** A score is a 0 to 100 number on each job, with reasons and gaps. The Discover screen sorts by it, and autopilot applies above a threshold.

| Method | Rank agreement with the reference | Cost a job |
|---|---|---|
| LLM scoring | The reference | About $0.24 on Opus through the CLI, far less on a cheap direct call |
| Jev, a hosted decision model | +0.911 | $0.000223 |
| Keywords | +0.484 | $0 |

Jev is steadier: on identical postings the LLM varied by 6 points and Jev by 1. A small local model failed, with every job scored 56 to 62.

**Status.** Decision: the 3 methods in v0.1, each with its price. The prompts take career-ops's newer guards: a two-pass match table, the posting as untrusted data, and the fact gate in code.

### 4.8 Titles and job types

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/finding-jobs.md#48-titles-and-job-types)

**Status.** Decision: onboarding suggests titles from the resume and adds them at once. 1 toggle per job type, all on, and a job with no stated type passes every filter. A remote job can still require a country or a time zone, so the score reads the posting's own text.

### 4.9 The job-search mailbox

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/finding-jobs.md#49-the-job-search-mailbox)

**What it says.** The app reads 3 kinds of mail: codes and receipts, which settle accounts and submits, employer replies, which move each application's stage, and job alerts, which are a source.

| Way in | Setup | Limit |
|---|---|---|
| OAuth through the project's Google client | 1 click | Gmail's read scopes need Google's verification |
| IMAP with an app password | 2-step verification, then paste a 16-character code | A password change revokes it |
| OAuth through the candidate's own Google client | A Cloud project and a client | Too many steps for most candidates |

**Status.** Decision: OAuth first, IMAP for the rest. The earlier claim that Workspace accounts "can't create app passwords at all" was wrong: Google's page names app passwords as the exception to its March 2025 change.

## 5. Submitting the employer's form

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/applying.md#5-submitting-the-employers-form)

The app fills the employer's own form and submits it, account and email code included, then proves the submit went through. The old app submitted 0 of 8 real forms. Under auto-apply every action a form needs is allowed, so the open questions are how to read a form, where each answer comes from, and how to prove the result.

### 5.1 Who guards each ATS

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/applying.md#51-who-guards-each-ats)

**What it says.** Cloudflare sits in front of Workday, Lever, Ashby, SmartRecruiters and SuccessFactors. Greenhouse runs an invisible reCAPTCHA Enterprise, Lever an invisible hCaptcha and Ashby an invisible reCAPTCHA. An invisible captcha scores the browser and the input, and the site reads the score at the submit.

**Direct HTTP gets refused (Fact, X63, 2026-11-20).** Workday answered HTTP 429 to Python's `urllib` on a job's JSON address and 200 to `curl` with the same headers. Ashby's API answered 403 to Python's default user agent. The app reads an ATS through the browser only (Decision, maintainer, 2026-11-20).

The lab's real submits per ATS so far:

| ATS | Share | Real submits |
|---|---|---|
| Greenhouse | 19.0% | 70: 1 in X26, 63 in X36, 6 in X39 |
| Workday | 17.5% | 6: 1 in X26, 2 in X42, 3 in X43 |
| Lever | 15.6% | 12 |
| iCIMS | 14.4% | 0. Never opened |
| Ashby | Not named | 9 |
| SmartRecruiters | Not named | 5 in X43, and 5 at Bosch in X52 |

X44's 10 real submits of 2026-11-06, at least 1 per view, are counted in section 5.8.

**Submits since 2026-11-04 (Fact, to 2026-11-20).** x44's results file holds 82 jobs that end in a submit: 39 on SmartRecruiters, 21 on Workday, 8 on Greenhouse, 7 on Lever and 7 on Ashby. They come from our x44 views, BrowserOS neo and browser-use.

Greenhouse's fraud check scores the IP, the email address and the phone through IPQS. A datacenter IP is high risk, and an email over 1 year old is a sign of a real person. Greenhouse publishes no count or rate that sets off a flag, and a flag goes to a person, who decides.

### 5.2 Accounts

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/applying.md#52-accounts)

**What it says.** Workday needs an account per employer, each with its own password rules. The lab's driver created 4 of 4 accounts. Workday can show only a sign-in form after a create that worked, and it refuses a second account with HTTP 200 and `"state":"signIn"`, with no error. So the app learns whether an account exists from the ATS's answer, never from which page shows.

**Status.** Decision: create first, then sign in. 1 default password per install, and an exception per site that refuses it, all in the keychain. The app verifies email itself, hands phone setup to the candidate, never signs out and signs in only when a page asks.

### 5.3 The app's own path on 9 real forms (X26)

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/applying.md#53-the-apps-own-path-on-9-real-forms-x26)

**What it says.** X26 tested the old belief that detection blocks the forms. On 9 real forms, 4 submitted, 5 stopped on a fact the resume lacks, and 0 stopped on a captcha.

Then the app's own loop ran unattended. X36 sent 63 of 64 Greenhouse forms in 1 day from the home IP, with 0 captchas, which puts the challenge rate below about 5% at that pace. X42 sent 5 of 5 on Lever, 5 of 5 on Ashby and 2 on Workday. SmartRecruiters put a slider challenge on every form after about 63 loads from 1 IP in 6.5 hours.

X43 put the agent in the loop with screenshots, and sent 3 Workday and 5 SmartRecruiters forms the DOM reader had failed on. Every fault in these runs ended as a named stop before Submit, never as a wrong submit. 3 false answers reached dry-run plans and were caught, such as "Yes" to "relatives working at Citi".

### 5.4 Missing facts decide more than detection

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/applying.md#54-missing-facts-decide-more-than-detection)

**What it says.** 170 of 300 Greenhouse jobs in India ask at least 1 fact a resume doesn't hold, such as a relative's job, a home address or an employment agreement. After you gave 7 more facts, 112 of 321 jobs needed nothing more. Relatives and government ties blocked most of the rest, and you have since answered those too.

"Unknown", "not applicable" and "decline to answer" stay 3 different answers (Requirement). Sensitive questions get the stored answer, else the form's decline option.

**Status.** Decision: the store fills as forms ask, each new question goes once to the "Questions to answer" list, and each answer is Direct or Deduce. The app keeps every question and answer per workspace, and exact labels at other employers answered about 31% of X36's questions.

### 5.5 Ways to fill the form

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/applying.md#55-ways-to-fill-the-form)

**What it says.** 5 products and channels can fill a form. F1 is the app's own client in a hidden Chrome, with 4 real submits on 4 ATS families. F2 is a ready-made agent in the candidate's Chrome, which took the screen. F3 is an outside model through BrowserOS's tools. F4 reads the ATS's public question list first, which Greenhouse, Lever and Ashby publish. F5 replays a saved recipe, in v0.3.

**When the model answers (Open).** You leaned toward W2 on 2026-11-09, with no Decision:

| Option | For it | Against it |
|---|---|---|
| W1. The whole form before any page opens | X36's 63 of 64 on Greenhouse. Lever and Ashby publish their questions too | Workday shows its questions only after a sign-in |
| W2. Each page before typing on it | X42's 12 real submits. A crash replays the stored answers | A field that appears late needs a second read |
| W3. Each section of a page | Smaller calls | No gain measured over W2 |
| W4. 1 call per step, after seeing the last result | X43's 8 and every X44 and X52 submit | Often 50 or more calls on Workday |
| W5. Each field | The smallest prompt | Related answers can disagree |
| W6. The employer's last plan, replayed | 0 model calls on a match | X45 matched 1 of 30 steps |

**Lean.** W2 45%, W4 25%, W1 15%, W6 10%, W3 5%, W5 0%.

**Which controls the app acts on (Open).** You leaned on 2026-11-09 toward acting only on controls drawn on screen. X50b found that a check of each field's drawn box missed 2 of the 5 live honeypot kinds, and a check of names and labels caught all 5. The options are the drawn box alone, the drawn box with names and labels, the screen alone with no DOM, and every DOM field with a name and label check.

**Lean.** The drawn box with names and labels 50%, every DOM field with a name and label check 25%, the screen alone 15%, the drawn box alone 10%.

**A captcha on a form (Open).** The options combine: avoid it with a clean, aged browser, which drew 0 in 63 Greenhouse submits, click it as a person does, which cleared 6 of 6 Cloudflare boxes, a solver service on the candidate's key at $0.10 to $10 per 1,000, or the candidate after 1 notification. The click on Cloudflare's box is a Decision.

**Lean.** For a challenge that avoiding and clicking don't clear, a solver service 60% and the candidate 40%.

### 5.6 The documents

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/applying.md#56-the-documents)

**What it says.** A tailored document holds only the candidate's facts, picked and ordered for the posting. The fact gate checks that every number, employer, title and tool appears in the master resume. It can't check how they combine: "managed a 5-person Python team at Company A" can pass when the 2 facts came from 2 jobs.

The old app's tailor cost $0.55 to $0.91 a resume through the CLI. The app removes its own tells, such as `HeadlessChrome` in a PDF's metadata and a tool's name in a file name.

**Status.** Decision: settings for tailored resumes and cover letters, and the fact gate in code only in v0.1. Each application keeps the exact files it sent.

### 5.7 Settle every submit by reading

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/applying.md#57-settle-every-submit-by-reading)

**What it says.** A submit is irreversible. The point of no return is the click, and the proof is the confirmation page, else the employer's status page, else the receipt mail. Each outcome is `sent`, `not_sent` or `unconfirmed`, and the same rule covers invites, messages, sign-ups, codes and e-signatures.

An invite landed after the driver died 300 ms past the click, and Workday created an account behind a sign-in page. So a retry after an unclear click can send twice.

**What the lab's settle checks learned (Fact, X52 and X63, 2026-11-20).** The confirmation URL has no fixed spelling: Lever's /thanks, Rubrik's /thank-you and Okta's /thankyou/. Ashby's Success box holds where its wording changes. A mail counts only if its subject is the application's receipt. A runner reads only the job's own tab. browser-use's own report was wrong in both directions. Each check has a test on the recorded case in the learnings crate.

**Status.** Decision: resubmit only on proof the first try failed, ask on `unconfirmed`, and never repeat a click on a page that hasn't answered.

### 5.8 How other agents see a form and act on it

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/applying.md#58-how-other-agents-see-a-form-and-act-on-it)

**What it says.** A fill makes about 11 choices, and each has several options. Every lab submit so far used CDP input. Every option below is Open, and you are waiting on X52's table of real submits before you converge.

**Terms.** These words recur in this section:

- **DOM.** The page's own list of elements, as the browser holds it. A program reads each field, its label and its value as text.
- **Accessibility tree.** The browser's list of controls for screen readers: each control's role, name and state.
- **Read-back.** After the fill, code reads each field's value and compares it with the planned answer. A mismatch stops the run before Submit.
- **CDP input.** Clicks and keys sent through Chrome's debugging connection. The page sees them as real input, and they never pass through macOS.
- **OS input.** Clicks and keys posted through macOS, the path a physical mouse and keyboard take.
- **Honeypot.** A field a person can't see, which only a program fills. A filled honeypot marks the sender as a bot.

**How the model sees the form (Open, Q-VIEW).** These are the 7 views:

| View | What the model gets | For it | Against it |
|---|---|---|---|
| P1 | The DOM as text | Exact values for the read-back | SmartRecruiters' menu options have no text. It lists every honeypot |
| P2 | The accessibility tree, with a ref per control | Few tokens. X46: 3 models found 64 of 64 fields | A control with no name. Refs go stale |
| P3 | A screenshot with a number on each control | X43's 8 forms the DOM reader failed | Only controls the code found get a number |
| P4 | A screenshot alone, x and y out | Reaches canvas and icon-only buttons | X46: 31.3% to 80.2% of fields. FormFactory's models clicked a menu or date right at most 1.7% of the time |
| P5 | The output of code the model writes | 40 fields in 1 call | Any CDP call the model picks, including those that show automation |
| P6 | A mix, chosen per step | The cheapest view that works | The model must know when its view is wrong |
| P7 | Only the window as macOS draws it, with the real cursor and keyboard | Sees native menus and the file dialog, as a person does | No read-back. It takes the screen and the mouse while it runs |

**Lean.** P2 30%, P6 25%, P3 15%, P1 10%, P7 10%, P4 5%, P5 5%.

**Honeypots.** X50 found 0 on 33 forms on Greenhouse, Lever, Ashby and SmartRecruiters. X50b found them live on BambooHR (3 of 3 forms), Breezy (5 of 5), JazzHR (3 of 3), Oracle's email gate (5 of 5) and Workday's create-account page (3 of 5). Workday's field reads "Enter website. This input is for robots only, do not enter if you're human."

**How the app clicks and types (Open, Q-INPUT).** These are the 5 input arms:

| Arm | Measured |
|---|---|
| CDP input with mouse moves | Every lab submit so far |
| CDP input with no moves | Not run on a real form |
| OS input with moves | macOS delivers OS moves only while the real cursor is over the window (X53). So this arm sends OS clicks and keys with CDP moves |
| OS input with no moves | X49: 11 of 11 clicks reached a hidden window. X51 filled 2 forms. A minimized window got nothing |
| The real cursor and keyboard | P7. It needs the window in front |

**Lean.** CDP input with mouse moves 45%, OS clicks and keys with CDP moves 25%, the real cursor 15%, OS input with no moves 10%, CDP input with no moves 5%.

**The other choices.** Each has its options and its Lean in the long form:

- How an action names its target: a selector, a ref, an index, x and y, a sentence, or none.
- Which loop decides each step: a plan per page, 1 call per step, a large model with a small one, a replay, helpers the agent writes, or the candidate's own recording.
- Filling many fields at once: the ATS's resume parse filled 2 to 7 fields on Lever, Ashby and Workday, Chrome's autofill 3 to 8 with a wrong value on 4 of 8 forms, and 0 of 8 pages offered "Apply with" or WebMCP.
- How a value enters a field: 13 ways, from a script that sets the value to the OS file dialog.
- What a fill keeps for the next form, who checks the fill, and where the model runs.

**What the real runs measure (X52).** 4 stages, each a real form with Submit clicked:

1. P1 to P6 on 10 Workday and 10 SmartRecruiters jobs each.
2. The 4 input arms on at least 10 forms each, over 5 ATS families, with the view fixed at P2.
3. P7 on at least 10 forms per ATS family.
4. P1 to P6 on Greenhouse, Lever and Ashby, 5 forms each.

The real submits so far, as runs that submitted of runs that ended. The views use CDP input with curved mouse moves:

<!-- x52:views -->
| View | SmartRecruiters | Workday | Greenhouse | Lever | Ashby |
|---|---|---|---|---|---|
| P1 | 6 of 8 | 4 of 7 | Not run yet | Not run yet | Not run yet |
| P2 | 8 of 8 | 4 of 5 | Not run yet | Not run yet | Not run yet |
| P3 | 7 of 8 | 1 of 6 | Not run yet | Not run yet | Not run yet |
| P4 | 4 of 8 | 2 of 4 | Not run yet | Not run yet | Not run yet |
| P5 | 0 of 7 | 0 of 5 | Not run yet | Not run yet | Not run yet |
| P5F | 0 of 1 | Not run yet | Not run yet | Not run yet | Not run yet |
| P6 | 6 of 7 | 2 of 4 | Not run yet | Not run yet | Not run yet |
| P7 | Not run yet | Not run yet | Not run yet | Not run yet | Not run yet |

| Input | SmartRecruiters | Workday | Greenhouse | Lever | Ashby |
|---|---|---|---|---|---|
| CDP with moves | Not run yet | Not run yet | Not run yet | Not run yet | Not run yet |
| CDP, no moves | Not run yet | Not run yet | Not run yet | Not run yet | Not run yet |
| OS with moves | Not run yet | Not run yet | Not run yet | Not run yet | Not run yet |
| OS, no moves | Not run yet | Not run yet | Not run yet | Not run yet | Not run yet |
<!-- /x52:views -->

<!-- x52:causes -->
| Why it failed | P1 | P2 | P3 | P4 | P5 | P5F | P6 | All |
|---|---|---|---|---|---|---|---|---|
| Rounds ran out | 1 | 0 | 3 | 3 | 10 | 0 | 1 | 18 |
| Candidate data | 0 | 0 | 2 | 1 | 0 | 0 | 0 | 3 |
| Actions failed | 1 | 0 | 0 | 0 | 0 | 1 | 0 | 2 |
| View stopped early | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 1 |
| Account step | 2 | 1 | 0 | 1 | 0 | 0 | 1 | 5 |
| Runner or Mac | 1 | 0 | 1 | 1 | 2 | 0 | 0 | 5 |

| View | Submitted, of runs where the view had the form |
|---|---|
| P1 | 10 of 12 |
| P2 | 12 of 12 |
| P3 | 8 of 13 |
| P4 | 6 of 10 |
| P5 | 0 of 10 |
| P5F | 0 of 1 |
| P6 | 8 of 10 |
<!-- /x52:causes -->

**What the runs show so far.** P2 submitted 12 of the 12 runs where it had the form, and P1 submitted 10 of 12. P5 submitted 0 of 10, and all 10 ran out of rounds. 10 of the 32 failures came before any view saw the form, at the account step or from the runner and the Mac.

**How each failure becomes a fix.** The agent gives every failed run 1 cause in `causes.json`, from its screenshots and logs. Each cause has its own next step:

| Cause | Next step |
|---|---|
| Rounds ran out | P5's code read the page's buttons and fields again in nearly every round. X59 gives P5 the field list each round, as P1 has, with each field's CSS selector, as the view P5F. Its first 3 rows are queued: Bosch on SmartRecruiters, and Guidewire and LSEG on Workday. P1, P3, P4 and P6 ran out on long question lists, 1 or 2 actions per round. P3, which sees only the screen, spent 38% and 55% of its actions scrolling on 2 Workday runs. Waits took up to 32% of a run's actions. Proposed X60 lets 1 round answer several fields. |
| Candidate data | 1 rule per gap: Cisco's school list (defect 9), and a past-employer ID such as Accenture's enterprise ID, which takes "Not applicable" (rule added 2026-11-17). |
| Account step | Workday's sign-in, create and verify steps (defects 5, 10, 11). The app owns this step, apart from the view. |
| Runner or Mac | Defects 7 and 12 to 15. |
| Actions failed, view stopped early | 1 run each, too few to act on yet. |

**The stop rule.** A view that submits 0 of 5 runs, all for 1 cause, gets no more rows until the view changes. More runs of the same view would repeat the cause and spend real job postings. P5 met the rule on 2026-11-17, so its 22 rows wait in `plan-p5-hold.json`.

**An off-the-shelf agent on the same kind of jobs (2026-11-17).** Claude Code drove BrowserOS neo through its MCP tools on 10 jobs from X52's plan, 2 per ATS. It read each page as the accessibility tree and acted on refs. It submitted 10 of 10, each settled by the page and a receipt mail, Workday 2 of 2 among them. Each lesson became a skill file with its proof ([benchmark](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/evidence/2026-11-17-form-fill-benchmark/README.md), [skills](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/evidence/2026-11-17-form-skills/README.md)). These runs measure a strong agent with good tools and a person's judgment on each step, not X52's unattended runner.

**browser-use on the same kinds of jobs (X63, 2026-11-20).** browser-use 1.0.6 on Claude submitted 7 of 11 jobs, on all 5 ATS families, Workday included. 2 jobs had closed and 1 was a duplicate. It deleted the resume's gap year at Bosch. At ServiceNow, 1 task line to read the page after Submit turned a failed form into a submit on the repeat.

**browser-use, 2026-11-21 (X63 bu15 to bu17).** Mastercard Pune submitted on its 5th try, after the bridge began passing on only the 1st tool call of each reply. The model writes all its calls in 1 turn, so a later call, such as a `finish`, never saw a result. That submit carried 1 wrong fact: Workday's resume parse marked the current role as ended, and browser-use kept it. Intel's Workday went down mid-form, and the row polled the outage page for at least 15 minutes. By each job's last row, browser-use has submitted 8 of 12 jobs.

**The Workday hypotheses, settled.** H1: Workday's sticky footer covered fields in 2 runs, and a scroll to the window's centre fixed each one. H2: in X52's Workday logs, the screenshot views P3 and P4 spent 16.8 and 18.8 rounds per run on menus and lists, and the text views P2 and P1 spent 6.5 and 10.3. H3: Workday's resume parse left 5 of 8 work entries with an empty or wrong title or company.

### 5.9 How the form skills learn

A skill is a short, tested procedure for 1 ATS, 1 widget or 1 trap. It counts after 2 real submits used it. The long form is [design section 5.9](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/applying.md#59-how-the-form-skills-learn).

**On 1 machine.** SL1: each settled submit adds itself as proof to the skills it used. SL2: a failure rewrites a skill's steps. SL3: code helpers per site. SL4: a recorded flow, replayed.

**Lean.** SL1 45%, SL2 35%, SL3 15%, SL4 5%.

**Across candidates.** SG1: skills built from our lab runs, shipped in each release. SG2: a signed public skills repo that takes opt-in, anonymized proposals with their run evidence. SG3: a server that gathers fill logs, which goes against the Decision that no version needs a server of ours. SG4: no sharing.

**Lean.** SG2 45%, SG1 35%, SG4 15%, SG3 5%.

**Against poisoning.** Only a submit settled by a receipt mail counts. A shared skill changes only after 3 or more installs confirm it on different employers. Skill text is data and never runs as code, so SL3's helpers never leave their machine. Fixture forms run on each proposed change.

A run that a runner defect stopped sent nothing, and its row runs again after the fix.

**To review.** Does the view table above, with input and window placement as separate tables, give you what you need to converge Q-VIEW and Q-INPUT once it fills? Is a per-ATS table the right cut, or do you also want it per employer?

## 6. Referral asks on LinkedIn

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/linkedin.md#6-referral-asks-on-linkedin)

For each job, the app finds people at the company and asks some of them for a referral, inside the limits of 1 LinkedIn account.

### 6.1 What 1 account allows

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/linkedin.md#61-what-1-account-allows)

**What it says.** These are a free account's limits, from LinkedIn's help pages and the lab:

| Limit | Free account |
|---|---|
| Connection requests | No published number. About 100 a week, by user reports |
| Requests with a note | 3 a month, 200 characters |
| Pending requests | Users report a cap near 700 |
| Re-invite after a withdraw | Blocked for up to 3 weeks |
| InMail | 0. Premium Career gets 5 a month |
| People searches | A monthly limit with no published number. Users estimate 250 to 350 |
| A restriction | "Typically lasts one week". Repeated suspensions "may result in permanent restriction" |

**The arithmetic (Estimate).** 1 free account sends 215 to 430 requests a month, and 45 to 215 get accepted. A goal of 300 jobs at 10 asks each is 3,000 asks a month, 7 to 14 times what 1 account sends.

**How to spend the budget (Open).** The options are the best-scored jobs first, the newest jobs first, an even spread over every job applied to, or the candidate's own picks. Messages to 1st-degree connections and to Open Profile members add asks beyond the budget.

**Lean.** The best-scored jobs first 50%, the newest first 20%, an even spread 15%, the candidate's picks 15%.

**Status.** Decision: the 3 monthly notes go to the 3 best-scored asks. If LinkedIn changes the limit of 3, the app uses the account's current limit. The app asks the nearest degree of connection first. Every other ask is a bare invite, then a message after the accept.

### 6.2 The referral and posts flows

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/linkedin.md#62-the-referral-and-posts-flows)

**What it says.** The referral flow opens LinkedIn's People search for the company, keeps the tab open, and reads the result cards with no profile opened. For each pick, the app clicks the card in the open tab and sends the ask. The posts flow runs a daily search such as "hiring software engineer bangalore", and asks each post's author.

The lab found 4 things, read-only:

- The search page holds every card's name, link, degree, headline, city and Connect link.
- A click inside LinkedIn creates search attribution, LinkedIn's record that a profile view came from 1 of its search pages. A stored link opened later doesn't. A tab left open 60 minutes and a Chrome restart both kept it.
- A name search from the top box also creates it, and LinkedIn says a name search doesn't count toward the monthly limit.
- A program can produce the same attribution with `window.open` and CDP's user activation. Opening the profile with `Page.navigate` sends a header pair no click makes.

### 6.3 Ways to find people

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/linkedin.md#63-ways-to-find-people)

**What it says (Open).** The 5 ways are People search, a name search, the posts search, a Google search then a name search, and an extension's content script. Google found 12 to 13 people per company, and only 0 to 4 of them were in People search's list, so the 2 find mostly different people. Bing challenged 2 of 3 queries and DuckDuckGo refused all.

**Lean.** As the main way, P1 40%, P4 25%, P2 15%, P3 10%, P5 10%.

### 6.4 Ways to send the ask

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/linkedin.md#64-ways-to-send-the-ask)

**What it says (Open).** 5 send paths exist: a CDP click on Connect, the profile's "..." menu, OS input, an untrusted click from a content script, and a message to a 1st-degree connection. The lab sent 4 invites on 4 paths, settled each by reading LinkedIn's Sent list, and withdrew each. It learned 4 things:

1. **The click alone completes a send.** With the driver and Chrome killed 300 ms after the click, the invite still reached the Sent list. So a send stays `Sending` until a read settles it.
2. **Some members require their email.** 1 of 5 did. The app reads the form first, records the gate and moves on.
3. **The profile is the main route.** 0 of 5 members, all 3rd-degree or further, offered Connect on a search card.
4. **A loose match can invite the wrong person.** The app clicks only LinkedIn's label "Invite NAME to connect", or an item in the menu it just opened.

**Lean.** S1 35%, S2 30%, S3 15%, S5 15%, S4 5%.

**X37, invites kept and the ask after the accept (2026-11-03 and 2026-11-04).** 10 invites with no note, 1 per employer X36 applied to, none withdrawn:

| Measure | Result |
|---|---|
| Accepted within 21 hours | 4 of 10 |
| Referral asks that reached the member's thread | 1 of 4 |
| Asks that did not go out | 3, at Everpure, InMobi and BitGo. Each was typed into a second chat box beside the window left open from the first send |
| Restrictions or sign-outs | 0 |

No ask went twice, because the runner writes an intent row first. The Everpure ask opened "Hi G," because the runner split "G Arun Kumar" on its first space. So a message step closes every open chat window first, confirms the send by reading the thread, and never splits a name on its first space.

**To review.** Q-X37-RESEND: should the lab send the 3 lost asks once each, after reading each thread to check it is empty?

### 6.5 What the app stores

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/linkedin.md#65-what-the-app-stores)

**What it says.** Every result, pick and send is a row, and each ask moves through these states: Listed, Picked, Sending, Sent, then Accepted, Messaged and Replied. After a crash in Sending, the app reads the Sent list up to 3 times, 10 minutes apart, then marks the ask `unconfirmed`. It never clicks Connect again for that person.

The closest public case is 1 user's own Playwright script: 601 requests in 3 weeks, 299 accepted, 35 replies, no ban. They sent 1 request twice because they wrote "sent" only after the send, and their fix was the Sending state.

**Status.** Decision: the rows and the states.

### 6.6 The message, and the people who receive it

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/linkedin.md#66-the-message-and-the-people-who-receive-it)

**What it says.** Your template has 93 fixed characters, and 180 to 222 once filled. A note over 200 characters is shortened at the experience field. The model never sees another member's data, and each opener comes from a pool (Decision).

Recipients already notice repeated asks. A reply with 63 votes reads: "now it happens so often I dont even open the messages". An ignored invite also counts against the sender's account. 5 fixes exist, and which ship is Open:

1. Prefer people with a real tie: a shared school, employer or connection.
2. Draw at random among the eligible people.
3. Draw each opener from a pool.
4. Cap asks per company per week, and never ask 1 person twice.
5. Keep a shared registry of who was asked. It needs a server, so it is out of v0.1.

**Lean.** Fixes 1 to 4 all ship in v0.1 70%, a subset of them 30%.

**Who is asked first (Open).** No degree limits who is eligible (Requirement). The orders are by tie then by role, at random among the eligible, by role only, or the candidate's own picks. Spec 12 was drafted with the first.

**Lean.** By tie then role 55%, the candidate picks 20%, by role only 15%, at random 10%.

### 6.7 Who clicks

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/linkedin.md#67-who-clicks)

**What it says.** Each LinkedIn feature runs on the candidate's click or under autopilot: finding people, sending the ask, contact sync and the signed-out job search each have their own switch. LinkedIn's User Agreement section 8.2 names "bots or other unauthorized automated methods to ... send or redirect messages", and the risk notice says what each switch risks.

**To review for section 6.**

- Should fixes 1 to 4 of 6.6 all ship in v0.1? They need no server.
- At 21% to 50% acceptance, pending invites reach the reported cap of 700 in 2 to 6.5 months. Should autopilot withdraw the oldest, given the 3-week block on re-inviting each person?

## 7. Keeping the candidate safe

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#7-keeping-the-candidate-safe)

The candidate's LinkedIn, email and ATS accounts must survive 1,000 applications.

### 7.1 How a site tells a person from a program

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#71-how-a-site-tells-a-person-from-a-program)

**What it says.** A job board shows a block page, which costs 1 retry. An ATS can accept an application and drop it silently. LinkedIn can end a session at once, or restrict the account days later.

A site reads 6 layers:

| Layer | What the site reads |
|---|---|
| A1 Network | The TLS handshake and the HTTP/2 settings |
| A2 Headers | The user agent, client hints and header order |
| A3 Page values | About 100 values a script reads, such as `navigator.webdriver` and the screen size |
| A4 Control channel | Side effects of the automation protocol, such as CDP's `Runtime.enable` |
| B Behaviour | The input stream, and the order and pace of requests |
| C Place | The IP's type and history, and whether it agrees with the clock and language |

Real Chrome on the candidate's own machine and home IP sends real values for A1 to A3 and C. So the open layers are A4 and B. The lab's CDP client never sends `Runtime.enable`, and its human-shaped input passed 1 detector after the lab fitted it to your own hand. That 1 detector is the limit of the evidence.

### 7.2 What other tools ship at each layer

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#72-what-other-tools-ship-at-each-layer)

**What it says.** Each layer has at least 1 shipped approach, and the app gives up no defence (Decision). Sites already block agents by name: Amazon blocked Meta's Muse agent and ChatGPT's shopping agent in September 2026, and Cloudflare added an "Agent" block switch on every plan in July 2026.

### 7.3 LinkedIn's extension scan

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#73-linkedins-extension-scan)

**What it says.** LinkedIn's feed script holds 4,934 extension IDs and probed 298 to 417 of them in 1 feed load. 16 of 22 job-tool extensions are on the list, and Claude in Chrome isn't. An extension loaded unpacked from a new folder gets an ID no list holds (Hypothesis for LinkedIn).

### 7.4 What LinkedIn did to engines other than Chrome

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#74-what-linkedin-did-to-engines-other-than-chrome)

**What it says.** The lab gave Electron and WKWebView a copy of a Chrome session. LinkedIn ended the session within 10 to 13 s in both. In the WKWebView run, it also signed out the Chrome profile the copy came from. Copies in Chrome kept working, so an engine inside the app is ruled out.

### 7.5 The terms and the law

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#75-the-terms-and-the-law)

**What it says.** LinkedIn's User Agreement bans software "to scrape or copy the Services". Every LinkedIn lawsuit the project found targets a scraper or fake accounts. Against tools that act through a customer's real account, LinkedIn restricts customers 1 at a time. The remaining risks are a restriction on the candidate's account and a cease-and-desist letter to you (Hypothesis, not legal advice).

### 7.6 What a general browser agent exposes

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#76-what-a-general-browser-agent-exposes)

**What it says.** General agents such as Claude in Chrome, Comet and ChatGPT agent expose the candidate in these ways:

- They work in the daily Chrome profile, so 1 bad step hits the account the candidate uses every day.
- They take the screen while they work.
- Their extension can be on LinkedIn's list, or show a debugging bar on every tab.
- A hosted agent submits from a datacenter IP, which Greenhouse scores as high risk.
- They read page text as possible instructions.
- They keep no record of what they sent, so a retry can send twice.

### 7.7 What an app built for this job adds

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#77-what-an-app-built-for-this-job-adds)

**What it says.** The app answers each exposure. Items 1 and 3 differ by architecture, which is Open:

1. A bad step never touches the daily tabs: a profile of the app's own under AR1 and AR2, or the guards of section 8.4 under AR3 to AR8.
2. A driver with no automation tells it can avoid.
3. No extension LinkedIn can list: AR1 to AR3, AR7 and AR8 need none.
4. The home IP, never a proxy, and a warning on a VPN.
5. An account budget, with caps in code.
6. Every irreversible action settled by reading, and never run twice.
7. Page text is data, never an instruction.
8. A record of every form and every send.
9. The screen left alone.

### 7.8 Risk signals and pauses

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#78-risk-signals-and-pauses)

**What it says.** The app recognizes each risk signal itself, pauses only the site and the kind of work it touches, and lifts the pause on its own. Before sends resume, it makes 1 read, and if the signal shows again, the wait doubles.

| Signal | What pauses | Default end |
|---|---|---|
| HTTP 429, or LinkedIn's HTTP 999 | All work on that site | The site's `Retry-After`, else 1 hour, doubled on each repeat up to 24 hours |
| A limit message, such as the weekly invite limit | That kind of send | The site's time, else 7 days |
| An "unusual activity" or restriction screen | Every operation on the account | The site's time, else 7 days. A repeat within 30 days doubles it, up to 30 days |
| A captcha that stays after the click | Sends on that site | 1 hour, doubled up to 24 hours |
| A sign-out or an identity check | All work on that site | When the session works again. The app notifies the candidate once |

**Status.** Decision: the rule and the risk view. The lengths are defaults for steps 11 and 12 to settle.

### 7.9 Limits learned, respected and shared

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#79-limits-learned-respected-and-shared)

**What it says.** Most sites publish no limit, so the app learns each one from what the site answers and stays under it. 3 numbers act on 1 site and 1 kind of work: the default cap D that ships with the app, the learned cap C of this install, and the sending rate.

| Position | C after a signal at N | Sending rate after the pause |
|---|---|---|
| Safest, the default | 80% of N | C at once |
| Moderate | 90% of N | C at once |
| Most aggressive | N | C at once, and the pause doesn't double |

In v0.2, installs that opt in share their observations, with no name, email, IP or employer, and the project sets new defaults from them.

**Status.** Decision: the 3 positions, set on 2026-11-04 as a rough draft.

**To review.** No default position backs off more than 20% below N (maintainer, 2026-11-26). 1 detail is the agent's reading of your draft: the monthly 10% rise applies in all 3 positions.

## 8. Leaving the candidate's screen alone

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#8-leaving-the-candidates-screen-alone)

The app works while the candidate uses the same computer. A window that comes to the front 500 times is a defect, even if every application goes through.

### 8.1 What the candidate sees

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#81-what-the-candidate-sees)

**What it says.** Only 3 setups leave the screen alone: the app's own Chrome off screen or headless, an engine inside the app, and a cloud browser. Every setup that works in the candidate's own Chrome works in the candidate's own windows.

In X26, Finder stayed in front for every fill, and Chrome came forward for about 1 s at each of its 2 launches. A hidden launch with `open -g` is a Hypothesis, not measured. A prototype streamed a live view of the hidden page at 93 frames a second.

**To review.** Should the app launch Chrome when the app starts, which shows it for about 1 s, or should the lab test a hidden launch first?

### 8.2 Keeping hidden work at full speed

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#82-keeping-hidden-work-at-full-speed)

**What it says.** Chrome slows pages nobody can see. 2 fixes keep full speed, under a full-screen cover and under the screen lock: an off-screen window with `--disable-backgrounding-occluded-windows`, and `Emulation.setFocusEmulationEnabled` on each tab, which drew 60 frames a second against 0 without it.

### 8.3 BrowserOS, the setup that showed it can be done

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#83-browseros-the-setup-that-showed-it-can-be-done)

**What it says.** BrowserOS, an AGPL Chromium fork, submitted 2 real forms while you kept using the Mac. It uses 4 mechanisms, and 3 work in stock Chrome: background tabs opened by CDP, input through CDP, and focus emulation per tab. The 4th, a patch that stops a driven tab from raising its window, needs the fork.

**A link that opens a tab (Open).** On stock Chrome the options are to open no tab from a page action and click in the same tab, to remove `target=` before the click, to open the address with `Target.createTarget`, or to ship a fork.

**Lean.** No tab from a page action 50%, remove `target=` 30%, `Target.createTarget` 15%, a fork 5%.

### 8.4 When the candidate touches a run

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#84-when-the-candidate-touches-a-run)

**What it says.** If the candidate clicks or types in the agent's tab, the agent acts on a stale read. X13 measured 4 guards: G1 pauses on input the driver didn't send, G2 on a closed tab, G3 on a navigation the driver didn't open, and G4 reads every field back before the submit. Without them, 3 of 5 touches submitted a wrong value. With them, all 5 were caught.

G1 raised 0 false alarms under machine load. A page that blocked its own thread for 800 ms at a time raised 30 false pauses per 1,000 inputs, and each cost only time.

### 8.5 Many forms at once in 1 profile

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#85-many-forms-at-once-in-1-profile)

**What it says.** X31 filled 10 forms at once as tabs of 1 window. X32 then found 3 things a page could read in that setup that a person's Chrome never shows, such as 10 tabs of 1 site typing in the same second. Typing 1 form at a time meets every volume: 5,000 applications in 90 days is 4.6 hours of typing a day.

**Where the window sits (Open, Q-WINDOW).** You reopened this on 2026-11-14:

| Placement | CDP input | OS input |
|---|---|---|
| Minimized | Works | Never arrives (X49) |
| Behind other windows | Works | Clicks and keys arrive. Moves only with the real cursor over the window |
| Almost off the screen, as X52 runs | Works. 40 px stay on screen, a signal a page can read | As behind |
| Headless | Works | No window |
| Visible | Works | Works, and takes the screen |

**Lean.** Minimized 30%, almost off the screen 30%, behind the candidate's windows 15%, headless 15%, visible 10%.

**Status.** Decision: up to n forms open, at most 1 per site, 1 typed into at a time.

## 9. What it costs to run

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#9-what-it-costs-to-run)

1,000 applications must cost the candidate little, and every cost must show up front.

### 9.1 The model is the main cost

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#91-the-model-is-the-main-cost)

**What it says.** The estimate counts tokens per step at Anthropic's October 2026 list prices. 1 application, without scoring, is 62,000 input tokens and 7,800 output tokens.

| Model | 1 application | 1,000 applications and 10,000 jobs scored |
|---|---|---|
| Opus 5.5 | $0.40 | $764 |
| Sonnet 5.5 | $0.20 | $382 |
| Haiku 5.5 | $0.01 | $19 |
| Opus 5.5, with Jev for scoring | $0.40 | $406 |

The old app's tailor cost a median $0.78 a resume through the CLI, about 9 times the estimate. Step 3 measures a direct call before any number reaches the candidate. 3 of X52's runs read so far cost $0.17 to $1.01 each at API prices.

### 9.2 The browser and the machine

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#92-the-browser-and-the-machine)

**What it says.** Each form being filled takes about 6% to 7% of 1 core and 100 MB. 10 forms at once took about 1.5 GB, so memory runs out first.

### 9.3 Who pays, by product form

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#93-who-pays-by-product-form)

**What it says.** A desktop app costs us $0 a candidate. A hosted service would cost $1.66 to $10 per candidate in browser time for 1,000 applications, plus $2.75 to $20 a month for a static residential IP.

### 9.4 The volume model, from 50 to 5,000 applications

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#94-the-volume-model-from-50-to-5000-applications)

**What it says.** Over 90 days the estimate shows 6 things:

- Referrals run out first: 1 free account sends 645 to 1,290 invites in 90 days.
- The pending cap comes in 2 to 6.5 months.
- Machine time is never the limit: 5,000 applications need 4.6 hours of typing a day.
- Accounts pile up: 5,000 applications mean about 800 Workday accounts.
- Job supply may cap the top: X27's 16 queries found 76 new LinkedIn jobs a day.
- Reading only new job IDs cuts page reads by about 88%.

## 10. The product forms

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#10-the-product-forms)

### 10.1 Each form against the candidate's needs

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#101-each-form-against-the-candidates-needs)

**What it says.** 6 product forms exist: a desktop app, a hosted service, a browser extension, an agent skill, an MCP server and a phone app. The desktop app is the only form measured to submit real forms with the screen free, keep accounts safe, cost us nothing and keep data on the machine, all at once.

**Status.** Decision: a desktop app. v0.1.1 adds a server we host, and forms still fill on the candidate's machine.

### 10.2 What a hosted version would need

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#102-what-a-hosted-version-would-need)

**What it says.** Cloud, a fully managed version, is planned for v0.1.2, and where it runs the browser is open. A browser on our servers would need a real machine and a fixed residential IP per candidate, the LinkedIn session on our servers, which the decisions forbid, and a price.

### 10.3 The candidate's own key, subscription, agent and workflow

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#103-the-candidates-own-key-subscription-agent-and-workflow)

**What it says.** The app uses an API key, a subscription CLI such as `claude` or `codex`, a local model, an agent that calls the app's actions as MCP tools from v0.3, or a workflow written as an Agent Skill. When 1 provider hits its cap, only its work waits (Requirement). Every door calls 1 dispatcher, which enforces the autonomy settings.

### 10.4 When the computer sleeps

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#104-when-the-computer-sleeps)

**Status.** Decision: the app keeps the Mac awake only while work runs or is ready, with a Stop button. On wake, each missed job runs once, and sleep is a pause, never a failure. A scheduled wake ships later.

## 11. The stack, measured

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#11-the-stack-measured)

### 11.1 The UI stacks

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#111-the-ui-stacks)

**What it says.** The same screen on 1 Mac:

| Stack | First frame | Memory | Shipped size |
|---|---|---|---|
| SwiftUI, macOS only | 176 ms | 20 MB | 88 KB |
| Slint | 132 ms | 82 to 121 MB | 7.5 MB |
| Qt Quick | 298 ms | 69 MB | 83 MB |
| Tauri | 478 ms | 82 to 85 MB | 4.4 MB |
| Electron | 288 to 675 ms | 103 to 107 MB | 289 MB |

**Status.** Decision: no fixed launch, size or memory target, and CI fails a build more than 20% worse than the last release.

### 11.2 The browser engines

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#112-the-browser-engines)

**What it says.** Only real Chrome with a window passed every bot-check page and matched a person's values. Electron and Qt are 1 TLS extension short of Chrome, and WKWebView has no CDP.

### 11.3 Chrome, its version and its updates

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#113-chrome-its-version-and-its-updates)

**What it says.** No Chrome version avoids detection by itself. X40 drove Brave, Edge, Opera and Vivaldi as it drives Chrome, and every check passed.

**Status.** Decision: v0.1 requires Google Chrome, and v0.2 adds every Chromium browser.

### 11.4 VPNs

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#114-vpns)

**What it says.** Over a VPN, Cloudflare challenged the lab's Chrome at 6 to 8 job boards that loaded from home. So the app detects a VPN, tells the candidate what it measured, and never refuses.

### 11.5 The LinkedIn module boundary

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#115-the-linkedin-module-boundary)

**What it says.** A separate program adds 8.4 microseconds per round trip. A LinkedIn step takes seconds, so the cost decides nothing.

### 11.6 The plans

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#116-the-plans)

**What it says (Open, Q-STACK).** A plan is 1 whole stack. Every plan but 1 drives the candidate's Chrome over CDP, so a site sees the same browser under each. Each plan costs and buys this:

| Plan | Size, memory, first frame | What it buys | What it costs |
|---|---|---|---|
| "Tauri + React + Rust" | 4.4 MB, 82 to 122 MB, 478 ms | 1 UI for 3 OSes, the React ecosystem, 1 core process | 2 languages and a type bridge |
| "Tauri + sidecar", Rust | As above, plus a process | A browser crash can't take down the UI | A local channel and 2 processes to manage |
| "Tauri + sidecar", Python | The old app's backend: 237 MB | Python's browser and model libraries | The old app's shape: about 23,000 lines of seam, and 0 of 8 real forms sent |
| "Electron" | 289 MB, 103 to 107 MB, 288 to 675 ms | A Chromium the app controls on every OS | The largest download, and a Chromium in every update |
| "Electron fills forms in its own Chromium" | As "Electron" | No dependency on the candidate's Chrome for forms | A browser a site can tell from Chrome, and no aged profile. No form run |
| "Complete Rust, drawn" | Slint: 7.5 MB, 82 to 121 MB, 132 ms | 1 language, the fastest first frame | No toolkit drew all 13 languages and had a screen reader interface |
| "Complete Rust, webview" | Close to Tauri's, unmeasured | 1 language on the same webview | Fewer UI parts to reuse. Not prototyped |
| "Native per OS" | SwiftUI: 88 KB, 20 MB, 176 ms | The smallest, fastest UI | 3 UI codebases |

**Lean.** "Tauri + React + Rust" 55%, "Complete Rust, webview" 20%, "Native per OS" 10%, "Tauri + sidecar" 5%, "Electron" 5%, "Complete Rust, drawn" 5%. The 5% for "Electron" splits as 4% when it drives Chrome and 1% when its own Chromium fills the forms.

### 11.7 A UI drawn in Rust, and the 13 languages

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#117-a-ui-drawn-in-rust-and-the-13-languages)

**What it says.** The lab drew 13 languages in 5 Rust toolkits, and none passed every check. Slint misplaced Hindi's vowel sign, iced drew a right-aligned Arabic line blank, egui drew Arabic backwards, GPUI has no screen reader support, and Xilem drew no Chinese.

**To review for section 11.** Is "Complete Rust, webview" worth a prototype before step 1 picks the stack?

## 12. The 13 browser architectures

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#12-the-14-browser-architectures)

**What it says (Open).** An architecture is 1 way the app reaches a site: which browser, whose profile and which control channel. No architecture is chosen until the tests in section 17.3 run (Decision).

| ID | Architecture | Where it stands |
|---|---|---|
| AR1 | The app drives the installed Chrome over CDP, on a profile of its own | The only one measured end to end, with real submits and the screen free |
| AR2 | AR1, with the candidate's cookies copied in | Copies held in Chrome |
| AR3 | The app attaches to the candidate's running daily Chrome, after consent | The attach ran on your real Chrome. Every window shows an "automated test software" banner. No LinkedIn or form run |
| AR4 | An extension using `chrome.debugger` | A debugging bar on every tab |
| AR5 | An extension with content scripts only | Its clicks are untrusted, and a detector flagged them |
| AR6 | The whole app as an extension | Chrome stops its worker after 30 s idle |
| AR7 | OS input and the accessibility tree | 11 of 11 clicks into a hidden window. No minimized window. No LinkedIn run |
| AR8 | AppleScript reads and OS clicks, macOS only | Needs a Chrome-wide setting |
| AR9 | An engine inside the app | LinkedIn ended both sessions |
| AR10 | The app's own HTTP client with Chrome's handshake | 904 of 916 LinkedIn job pages. 403 on every Indeed job page |
| AR11 | A vendor's cloud browser | The session leaves the device, against a Decision |
| AR12 | Another product's agent | Another model clicks Submit |
| AR13 | LinkedIn's mobile endpoints | Out, untested (Decision) |

**Lean.** AR1 45%, AR2 15%, AR3 15%, AR7 10%, AR4 to AR6 and AR8 together 10%, AR10 5%, AR9 and AR11 to AR13 0%.

The 1 detection gap the lab hasn't closed is the input stream, layer B. X52's stage 2 compares CDP input and OS input on real forms.

### 12.6 Which profile the app drives

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/browser-and-safety.md#126-which-profile-the-app-drives)

**What it says (Open, Q-PROFILE).** Since version 136, Chrome refuses the debugging switches on its default profile folder. So the app reaches the candidate's aged daily profile only through AR3's consent path, an extension or OS input. A profile of the app's own ages from its first sign-in, and a full copy of the profile folder is a fifth route.

| Route | reCAPTCHA v3 scores (X38) | Real submits |
|---|---|---|
| A fresh profile | 0.3 or 0.7, never 0.9 | 63 of 64 on Greenhouse (X36) |
| The app's profile with copied cookies | 0.9 in 8 of 8 checks. Google signed out | None |
| A full copy of the aged folder | 0.9. Both sign-ins kept | 3 of 3 (X39) |
| The aged lab profile | 0.9 | 3 of 3 (X39), and every X52 run |

**Lean.** The app's own profile with copied cookies 35%, a fresh profile of the app's own 25%, the daily profile through the consent path 20%, a full copy of the folder 20%.

**To review.** Does sharing the candidate's windows under AR3, with its banner and its exposure to the candidate's clicks, outweigh the better score? Or does AR1 with copied cookies get the score without the shared windows?

## 13. Casey, the phone and workspaces

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#13-casey-the-phone-and-workspaces)

### 13.1 Casey, the chat agent

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#131-casey-the-chat-agent)

**What it says.** Casey floats at the bottom right of every screen, reads what is on screen, and holds many chats. Its tools are the app's actions, so it can do nothing a button can't, plus browser tools. With outreach autopilot off, Casey's send stops at a confirmation card, and it declines coding tests, take-homes and live interview answers.

**Status.** Decision for the behaviour on screen, 2026-11-04.

### 13.2 The phone companion

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#132-the-phone-companion)

**Status.** Decision: the candidate swipes jobs on the phone, offline. v0.1.1 syncs over the same network with QR pairing, and through our end to end encrypted relay. Each swipe carries an ID applied once.

### 13.3 Workspaces, in v0.1.1

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#133-workspaces-in-v011)

**Status.** Decision: a workspace is 1 job search with its own resume, facts, answers, sources, settings and data, up to 5 per person. All workspaces share the 1 aged browser profile and the limit ledger per outside account, because LinkedIn counts every workspace's invites against 1 account.

### 13.4 Casey on any job board, with a general browser loop

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#134-casey-on-any-job-board-with-a-general-browser-loop)

**What it says.** In v0.2, 1 button such as "Indeed auto-apply" applies on that job board to every job above a bar, and Casey can start the same run. Many job board jobs lead to the employer's own form: 664 of 904 on LinkedIn, and 5 of 5 on Indeed and on Naukri.

**Open (Q-BOARD-AGENT).** 4 ways can build it: code per job board, a general loop with Casey's browser tools inside the core's guards, the candidate's own agent through MCP, or code first and the loop for the rest. X33 compares them with real applications and needs your go.

**Lean.** B4 40%, B2 30%, B1 20%, B3 10%.

## 14. Method

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/evidence.md#14-method)

**What it says.** The lab ran on 1 Mac, Chrome 155 and 156, your home IP in India, and 1 VPN. LinkedIn runs used a test account made for the lab. It sent real applications only to jobs you would take, with your go, and 25 browser setups ran.

## 15. Results

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/evidence.md#15-results)

### 15.1 The 18 findings

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/evidence.md#151-the-18-findings)

**What it says.** These are the lab report's 18 findings, 1 line each:

1. Real Chrome driven by the lab's own CDP client looks like a person's Chrome.
2. Stock Playwright is caught by 1 CDP check, because it sends `Runtime.enable`.
3. A first load blocks on a `HeadlessChrome` user agent or a handshake no browser sends.
4. Discovery on 11 test pages needed no browser, but the large job boards later refused a copied handshake.
5. The old app's headless engine had 3 fixable defects. Fixed, it matches real Chrome.
6. A partial disguise read worse than none.
7. LinkedIn ended sessions copied into Electron and WKWebView.
8. A copied session carries the old device's ID.
9. LinkedIn's signed-out job search limits by IP and rate, whatever the client.
10. Public score pages can't separate the setups.
11. A cloud-style container fails on its machine values alone.
12. The human-shaped input passed 1 detector once it took your hand's numbers.
13. Over the VPN, Cloudflare challenged 6 to 8 job boards that loaded from home.
14. DataDome blocked real Chrome after a busy day. It sits on at most about 6.5% of target hosts.
15. The VPN leaked nothing, and the IP databases disagreed on where it was.
16. Chrome 155 crashes on 4 of 8 fresh-profile launches without `--no-first-run`.
17. The lab's driver creates Workday accounts.
18. A covered window slows down, and 1 flag or 1 CDP command prevents it.

### 15.2 X12: ready-made agents on real forms

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/evidence.md#152-x12-ready-made-agents-on-real-forms)

**What it says.** Ready-made agents submitted 7 forms, and you clicked 1 more. Claude in Chrome couldn't attach a file in that test. The detail of 15.3 to 15.11 is in the long form: the AR3, AR7 and AR8 attaches, the extensions, Lever's captcha, LinkedIn's signed-out tier at volume, the screen lock and headless Chrome on LinkedIn.

## 16. What each experiment can't show

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/evidence.md#16-what-each-experiment-cant-show)

**What it says.** 4 biases cover the whole lab:

1. 1 machine and 1 network. Windows, Linux and other ISPs are unmeasured.
2. 1 LinkedIn test account, young and with few connections.
3. Small counts. Most results rest on 1 to 5 runs, so a pass never shows a rate.
4. The agent built, ran and graded its own tests. Your own input is the only human baseline.

## 17. Errors found, and tests not run

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/evidence.md#17-errors-found-and-tests-not-run)

### 17.1 Experiments whose first result was wrong

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/evidence.md#171-experiments-whose-first-result-was-wrong)

**What it says.** At least 14 first results were wrong, and each was found by a screenshot, a test or a second reading. 2 found on 2026-11-14: X50's "0 honeypots" held only for the 4 families it opened, and X44's screenshots were twice the size the prompt stated, so its P4 results measured that defect.

### 17.2 What the assumptions became

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/evidence.md#172-what-the-assumptions-became)

**What it says.** Of 48 assumptions, 21 were overturned, 10 narrowed, 4 held, and 13 are open or untested. The overturned ones fall into 3 groups: the obstacle was elsewhere, the page doesn't tell the truth about the action, and the usual defences were the risk.

### 17.3 Tests not run, and what each needs

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/evidence.md#173-tests-not-run-and-what-each-needs)

**What it says.** The tests that would narrow the architecture and the Applier:

- X52's 4 stages, now running.
- AR3 on LinkedIn and AR3's submits, which need your allow rule.
- AR4 and AR5 in a profile with years of history.
- An unattended batch on Workday, SmartRecruiters and iCIMS.
- A gate on form answers over the stored plans.
- Interviews per application, from 30 days of the lab's mail.
- X33, the job board apply flows, which needs your go.

### 17.4 Gaps this design hasn't covered

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/evidence.md#174-gaps-this-design-hasnt-covered)

**What it says.** A search of the design found 20 gaps, such as field kinds like typeahead menus, identity steps beyond email codes, forms in other languages, knockout questions, and limits per employer. Each will become 1 test with a recorded input (Requirement).

**To review for sections 14 to 17.** Which of the tests in 17.3 must run before wayfinder starts, and which can wait for their build step?

## 18. Decisions made

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/README.md#18-decisions-made)

**What it says.** The promises to the candidate and the rule for keeping a choice open are at the top of this doc.

### 18.1 Decisions the maintainer made

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/README.md#181-decisions-the-maintainer-made)

**What it says.** Every Decision is in the list "Decisions made" at the top of this doc.

### 18.2 Open areas and the options in each

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/README.md#182-open-areas-and-the-options-in-each)

**What it says.** Each area below has no Decision. The long form gives each option's strongest measured fact for it and against it. The Lean column gives the 2 or 3 options with the most weight, and the long form gives all of them.

| Area | Options | Lean | What would settle it |
|---|---|---|---|
| Browser control | AR1 to AR12, section 12 | AR1 45%, AR2 15%, AR3 15% | The architecture tests |
| Which profile | Daily through consent, fresh, copied cookies, a folder copy | Copied cookies 35%, fresh 25% | Submits through each route |
| How the app sees a form | P1 to P7 | P2 30%, P6 25%, P3 15% | X52 stages 1, 3 and 4 |
| How the app clicks and types | 5 input arms | CDP with moves 45%, OS with CDP moves 25% | X52 stage 2 |
| Where the window sits | Minimized, behind, almost off screen, headless, visible | Minimized 30%, almost off screen 30% | X52 stage 2 |
| When the model answers | W1 to W6 | W2 45%, W4 25%, W1 15% | X52's counts per loop |
| A captcha on a form | Avoid, click, a solver, the candidate | Then a solver 60%, the candidate 40% | The first box a click doesn't clear |
| Employers the app doesn't know | D1 to D9 | D8 35%, D4 20%, D2 15% | The coverage measure |
| An employer's own page | 6 reads | E6 50%, E2 15%, E3 15% | A sample of careers pages |
| Scam boards | A host rule, a model check, the flags | Host rule 45%, flags alone 40% | A count of scam postings |
| 1 job, many postings | Mark, merge, group by requisition, a graph | Mark 60%, a graph 20% | A source with no stable ID |
| When a job closes | Its own page, or 2 days absent and a failed page | Page or 2 days absent 80% | A source whose pages never close |
| Links a person never sees | Drawn links only, or every link | Drawn only 80% | More trials on Indeed |
| Finding people | P1 to P5 of section 6.3 | P1 40%, P4 25% | Asks counted by reply |
| Sending the ask | S1 to S5 | S1 35%, S2 30% | X37's resend and weeks of replies |
| Who is asked first, and the budget order | 4 orders each | Tie then role 55%. Best-scored first 50% | Reply rates per order |
| Stack | 6 plans | "Tauri + React + Rust" 55%, "Complete Rust, webview" 20% | Step 1's measurements |
| Durable work | Queue rows, an event log, checkpoints | Queue rows 70% | Step 2's crash tests |
| A local model for some steps | Which steps | None in v0.1 70% | A local model on real forms |
| The 1-click apply on any job board | 4 ways | B4 40%, B2 30% | X33 |
| A shared list of employers | A registry with a server, a file per release, a paid dataset | A file per release 55%, a paid dataset 25% | A research pass |

### 18.3 Every dimension of filling a form, and which combinations ran

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/README.md#183-every-dimension-of-filling-a-form-and-which-combinations-ran)

**What it says.** Every real submit so far ran on macOS, from the home connection, in installed Chrome with a window, through the lab's own CDP client and CDP input. Every X52 run used the same model, Sonnet. So only the view, the ATS family and the profile have varied. Your 6 dimensions alone give 33,600 combinations, so the lab changes 1 dimension at a time from that base:

| Dimension | Real submits so far | Not yet run | Status |
|---|---|---|---|
| Browser engine | Chrome | Brave, Edge and others on a real form. Firefox, Safari, Electron's Chromium | Decision: Chrome in v0.1, any Chromium from v0.2 |
| Headed or headless | A window almost off the screen | Headless | Open |
| Profile | Fresh, aged, a copy of the daily folder | The daily profile, the cookie copy | Open |
| Who drives | The app | A person by hand, timed | Decision: the app presses Submit |
| Control channel | The app's own CDP client | Playwright, WebDriver, BiDi, extensions, OS input | Open |
| View | P1 to P4 and P6 | P7. P5 sent nothing yet | Open |
| Input | CDP with mouse moves | The other arms, in X52's stages 2 and 3 | Open |
| When the model answers | W1, W2, W4 | W3, W5 | Open |
| Which model | Sonnet | Any other | Open |
| ATS family | Greenhouse, Lever, Ashby, SmartRecruiters, Workday | iCIMS, SuccessFactors, Oracle and others | Coverage |
| Many forms at once | 1 at a time | Several at once | Open |
| Network | The home connection | A VPN | Open |
| Operating system | macOS | Windows, Linux | Open |
| Sleep and power | Lid open, on power | Every other case: a closed lid cost 20 hours | Open |
| Stack | None yet: every submit came from the lab's runner | Each plan's form filling | Open |

The tests that change 1 dimension each are X52's stages 2 to 4, headless submits (X54), Brave and Edge (X55), Electron's Chromium (X56), a person's time per form (X57) and Windows (X58).

**To review.** Which dimension should the lab widen first after X52? Is a person's time per form (X57) worth 5 of your own applications?

## 19. The build

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#19-the-build)

### 19.1 Rules that hold under any architecture

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#191-rules-that-hold-under-any-architecture)

**What it says.** Each rule comes from a measured defect in the old app or a lab result:

1. 1 path per action: every caller goes through 1 dispatcher, which enforces autonomy.
2. 1 source of truth: a derived value is computed, never stored.
3. A boring schema: a filtered or sorted value gets its own column.
4. A durable queue: every piece of work is a row written before it starts.
5. 2 flows on 1 browser profile take turns.
6. Settle every irreversible action by reading.
7. A deadline on every browser command, sized from its work.
8. Crashes are events from the browser, never from a poll.
9. Errors reach the candidate as codes, in 13 languages.
10. No polling. The live view streams only while someone watches.
11. A failure suite of 11 tests against real Chrome.
12. Typed records at each trust boundary, so page text and model text can't start a send.
13. Guards wherever the candidate can touch the page.
14. The record takes any site, not a fixed list of ATS families.
15. Logs at 4 levels, with no password, cookie or key in them.

### 19.2 Budgets and the done bar

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#192-budgets-and-the-done-bar)

**What it says.** CI measures size, launch time, memory and idle CPU from the first commit, and fails a build more than 20% worse than the last release. A step is done when format, lint and tests pass on 3 OSes, tests ran first, mutation testing passes on changed code, every changed screen has a screenshot, and a real run on every site the feature touches submitted.

### 19.3 Options for a desktop build

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#193-options-for-a-desktop-build)

**What it says.** Under "Tauri + React + Rust", each area's options are settled by an ADR in its step: Rust outside the UI in 1 process, SQLite through rusqlite, the app's own CDP client because chromiumoxide sends `Runtime.enable`, the app's own HTTP client for models, and updates only after the candidate says yes.

### 19.4 The LinkedIn module

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#194-the-linkedin-module)

**What it says.** In v0.1 the LinkedIn code is 1 crate inside the private binary. In v0.2 it moves to its own public repo as a separate program, and the app goes public with no LinkedIn code, name or logo. A CI check fails a build if "linkedin" appears outside the crate.

### 19.5 The UI

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#195-the-ui)

**What it says.** The UI is built fresh from the Daylight design, 2a light and 2b dark. The screens are Discover, Applications and People. A score reads as words, such as "88 · Great fit", with 3 reasons and the gaps. Fewer than 5 notifications a day.

### 19.6 Export and import

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#196-export-and-import)

**What it says.** Export writes 1 zip of plain files, with secrets left out. Import into a clean install restores every row and never repeats an outside action.

### 19.7 The browser host

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/product-and-build.md#197-the-browser-host)

**What it says.** Under the architectures that drive Chrome over CDP, the host launches and owns every Chrome. Its CDP client never sends `Runtime.enable` and launches with no automation flags. Whether input goes through CDP or OS input is Open (Q-INPUT). A lane runs 1 action at a time per profile, each with a deadline from its own work, and each irreversible action names its point of no return.

## 20. The build order

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/README.md#20-the-build-order)

**What it says.** The build runs in 14 steps, and each passes the done bar before the next starts:

1. Skeleton: a signed app with the sidebar, theme, languages, update check and CI.
2. Store and runner: settings, secrets, a crash-proof queue, export and import.
3. LLM: connect a model, test it, see every call's cost.
4. Onboarding: resume, titles, places, salary, job types.
5. Discovery: scheduled scans fill Discover, deduplicated.
6. Scoring: every job has a score, reasons and gaps.
7. Tailoring: a tailored resume and cover letter per saved job, as PDF.
8. Tracker: the Applications screen, notes, history and referral drafts.
9. Browser: the CDP client, the host, the in-app view, the failure suite.
10. Mail: ATS mail moves each application's stage, and alerts become a source.
11. Applier: real applications, accounts and codes included, proven live per ATS family.
12. LinkedIn: job search, outreach and contact sync.
13. Casey: every UI action as a tool, plus the browser tools.
14. Phone: pairing, sync, the swipe screen.

## 21. Open questions

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/README.md#21-open-questions)

**What it says.** These wait on you:

| ID | Question | Needed by |
|---|---|---|
| Q-PLAN-NAMES | The name of v0.1.1's managed desktop app. Recommendation: "Bring your own key" and "Managed" | Step 15 |
| Q-MANAGED-PHONE | How the account checks the phone number tied to credits. Recommendation: the number the app writes into every form, with no text message | Step 15 |
| Q-REFERRAL-FRIEND | Whether a friend who sends 10 applications also gets 10 more | Step 15 |
| Q-SPEND-CAP | Whether the $100 hard limit is per account per month or for our whole bill | Step 15 |
| Q-PRICE | The plan tiers and their prices | v0.1.1 launch |
| Q-STUDENT | The student discount's size, and how often a student proves it again | Step 15 |
| Q-REGISTRY | Which public GitHub repo holds the employer list | Step 5 |
| Q-X37-RESEND | Whether to send the 3 lost referral asks once each | Step 12 |
| Q-BOARD-AGENT | Which way builds the per-board apply button, after X33 | v0.1.1 design |

## 22. Terms

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/README.md#22-terms)

**What it says.** Each word has 1 meaning in the project. These are the terms a reader meets most often here:

- **Employer-checked fact:** a fact an employer can check, such as a degree or a date. It stays true on every form.
- **Questions to answer:** the 1 list of form questions the store can't answer, each answered once per workspace.
- **Direct, Deduce:** the 2 settings of a stored answer.
- **Soft bar:** a threshold question such as "5+ years of Kafka?". The app answers it in the candidate's favor.
- **Posting ID:** the source's own ID for 1 posting, the only key that tells 2 postings apart.
- **ATS board** and **job board:** 1 employer's list on 1 ATS, against a site that lists many employers.
- **Open:** a question with no Decision, shown as its options side by side.
- **Lean:** the agent's estimate, in percent per option, of where an Open area converges. It replaced the single "Preferred" answer.
- **View:** 1 of P1 to P7, the way the model sees a form.
- **Input arm:** 1 way the app clicks and types, such as CDP input with mouse moves.
- **Workspace:** 1 job search inside the app. "Profile" means only a Chrome profile.

## 23. References

[Long form](https://github.com/findsyoujobs/findsyoujobs/blob/main/coding-agent/docs/design/evidence.md#23-references)

**What it says.** The outside sources and the evidence folders are listed in the long form. This review cites none of them, so check a number there before you rely on it.
