# Finds you jobs: the design

The design is 6 files in this folder and 1 in the lab repo. This file is the hub. Open it, or a file of the table, only at the section that a spec row, a doc or your brief points to ([`AGENTS.md`](../../AGENTS.md#read-only-what-the-task-needs)). Each file keeps the section numbers of the 1 design doc it came from, so "section 5.7" means the same thing everywhere.

| File | Sections | Read it when the task touches |
|---|---|---|
| [`README.md`](README.md), this file | [1][s1], [2][s2], [18][s18], [20][s20], [21][s21], [22][s22] | Anything. The candidate, the needs, every decision and open area, the build order, the open questions and the terms |
| [`finding-jobs.md`](finding-jobs.md) | [4][s4] | Job sources, employer discovery, deduplication, ranking, titles and job types, the mailbox |
| [`applying.md`](applying.md) | [5][s5] | ATS forms, accounts, the candidate's facts and answers, the documents, settling a submit, how agents see a form |
| [`linkedin.md`](linkedin.md) | [6][s6] | Referral asks, finding people, LinkedIn's limits |
| [`browser-and-safety.md`](browser-and-safety.md) | [7][s7], [8][s8], [12][s12] | Detection, risk signals and limits, the hidden browser and the candidate's screen, the browser architectures, the profile |
| [`product-and-build.md`](product-and-build.md) | [9][s9], [10][s10], [11][s11], [13][s13], [19][s19] | Cost, product forms, the stack, Casey, the phone, workspaces, the build rules, budgets, the UI, export and the browser host |
| [`evidence.md`][evidence-file], in the lab repo | [3][s3], [14][s14] to [17][s17], [23][s23] | The old app's lessons and the 48 assumptions, the experiments, their errors and gaps, and every source |

## Abstract

A job seeker in 2026 sends 50 to 5,000 applications before an offer. The range is wide because industry, place and role change it, and 500 to 1,000 is typical (maintainer, [`VALUES.md`][values]). Each one asks for a tailored resume, a cover letter, an employer's form, and a stranger's referral. Finds you jobs is meant to do all of that work, so that a candidate who turns on auto-apply spends 0 seconds on it.

The design follows the candidate's needs in order. It asks how a program finds every job posting, then how it fills and submits an employer's form, and how it asks for referrals inside LinkedIn's limits. Last, it asks how the app keeps the candidate's accounts safe, and what the app costs to run. The lab's findings, and what became of the 48 assumptions the project tested, are in [section 17.2][s17.2] of the lab's evidence file.

[ADR 0001][adr1] sets the architecture: a Rust core in a Tauri 2 app, driving headless Chrome over CDP. [Section 18.1][s18.1] lists the decisions made, [section 18.2][s18.2] lists each open area with its options side by side and its Lean, and [section 21][s21] lists the questions still open.

Each claim carries 1 of these strengths:

- **Fact (lab).** This project measured it in its own lab and kept the output.
- **Fact.** It has a source that the project opened.
- **Fact (vendor)**, **Fact (press)** and **Fact (user report).** These come from a maker, a news report, or a Reddit or X post.
- **Estimate.** The project computed it from measurements and names the basis.
- **Hypothesis.** It still needs a test.

A number in square brackets, such as [[12]][r12], is an outside source in [section 23.1][s23.1]. A code such as [[E6]][ev6] is a file in the lab repo or the old repo, in [section 23.2][s23.2].

<a id="labels"></a>Each position carries 1 label:

- A **Constraint** is fixed by [`VALUES.md`][values], the law or physics.
- A **Requirement** is a firm want, which new facts can revise.
- A **Decision** is the maintainer's call. It names the date, and it holds until the maintainer reopens it. [Section 18.1][s18.1] lists each one, and [section 18.2][s18.2] names the alternatives in its area. A Decision the build coordinator took, under the maintainer's word of 2026-12-23 to use judgement, says so in its label, and [section 18.4][s18.4] lists each one.
- **Open** marks a question with no Decision. The design lists every option side by side, each with what was measured for it and against it. Only the maintainer converges an Open area, by a Decision (maintainer, 2026-11-14).
- A **Lean** follows the options of each Open area, in 1 line. It gives each option the chance, in percent, that the design converges on it, as the agent estimates from the measurements listed. An area's percentages sum to 100. A Lean is an Estimate, never a Decision, and the next measurement moves it (maintainer, 2026-11-15).

## 1. The candidate and the work

The candidate is 1 person looking for a job, either employed or unemployed, and often under stress. Their next role usually comes after 20 to 30 interview loops, and each loop starts with an application ([`VALUES.md`][values]). The work before an interview falls into 6 jobs:

1. **Find the openings.** Postings appear on thousands of employer sites, a dozen large job boards, regional job boards and social posts. No single site lists them all ([section 4][s4]).
2. **Judge each one.** Read the posting, check the fit, and drop the senior role posted 3 weeks ago in the wrong city.
3. **Write the documents.** The candidate needs a resume whose order matches the posting, and a cover letter. Both hold only the candidate's own facts.
4. **Fill the employer's form.** An applicant tracking system (ATS) is the software behind an employer's form, such as Workday, Greenhouse or Lever. Workday asks for a new account per employer, with a code by email, and 5 pages of fields.
5. **Ask for a referral.** Find 5 to 10 people at the company on LinkedIn and send each a short note.
6. **Track it.** Know what went out, what came back, and what needs a reply.

At 1,000 applications, this work is a second full-time job. The candidate does it with no pay, no team, and against a biased hiring system that serves the employer ([`VALUES.md`][values]). Most LinkedIn postings draw 1,000 or more other applicants (maintainer). LinkedIn's signed-out page shows at most "Over 200 applicants", and 439 of the 980 jobs [X27][x27] read showed that cap (Fact (lab) [[E21]][ev21]).

**The bar (Requirement, [`VALUES.md`][values]).** Once the app is set up and auto-apply is on, the candidate spends 0 seconds on submitting applications. Every application is still targeted: a tailored resume, a cover letter, and referral asks. Real submits on real forms are the test.

## 2. What the candidate needs

Each need below is a Requirement from [`VALUES.md`][values] or from the maintainer. Sections 4 to 9 take them 1 at a time.

| # | The candidate needs | What it means for the app | Section |
|---|---|---|---|
| <a id="n1"></a>N1 | Every relevant job | If a posting exists on the internet, the app finds it, deduplicates it and shows it within a day or hours (however it's configured) | [4][s4] |
| <a id="n2"></a>N2 | The right jobs first | A score per job, so the best 1,000 appear first. The LLM method also gives reasons. Jev and keywords give none, so reasons are a strong want, not a must ([section 4.7][s4.7]) | [4.7][s4.7] |
| <a id="n3"></a>N3 | True documents | A tailored resume per job, and a cover letter when the form requires one, holding only the candidate's own facts | [5.6][s5.6] |
| <a id="n4"></a>N4 | Forms submitted | The form filled correctly and submitted, start to end, the account and the emailed 2-factor code included | [5][s5] |
| <a id="n5"></a>N5 | Referral asks | People at each company asked, inside LinkedIn's limits | [6][s6] |
| <a id="n6"></a>N6 | Safe accounts | The goal is that the candidate's LinkedIn account and email survive 1,000 applications. No software can promise that, because the site decides. So the app owes 4 duties it can test. It records each risk signal, such as a challenge it can't clear, an unexpected sign-in or a throttle answer. It stops new sends on that site only. It keeps other sites' work running. It never loses the candidate's data or history because a site restricted an account. Each pause ends on its own ([section 7.8][s7.8]) | [7][s7] |
| <a id="n7"></a>N7 | A free screen | The work runs while the candidate uses the same computer, without taking the screen or the cursor | [8][s8] |
| <a id="n8"></a>N8 | A low bill | The candidate pays only for model tokens. Compute and storage run on the candidate's own machine, for free. The app also cuts token use, with smaller models or any other means that keeps the output above its minimum quality bar | [9][s9] |
| <a id="n9"></a>N9 | Their own tools | The candidate's own LLM key, LLM subscription, agent and workflow work with the app | [10.3][s10.3] |
| <a id="n10"></a>N10 | Privacy | The candidate's data stays on their machine unless they send it somewhere | [10.1][s10.1] |
| <a id="n11"></a>N11 | Honesty | The candidate always sees what ran, what it cost, and what it risks on their accounts. Nothing irreversible is reported from a guess | [5.7][s5.7], [7.8][s7.8], [12.2][s12.2] |
| <a id="n12"></a>N12 | Calm | No streaks and no pressure. Fewer than 5 notifications a day | [19.5][s19.5] |

**What the candidate gets, feature by feature.** The old app's v0.5.9 has every row below except the parts marked new (Requirement, maintainer).

| Feature | What the candidate gets | New |
|---|---|---|
| Onboarding | Pick a language. Connect an LLM, which the title suggestion needs. Import a resume (PDF, DOCX, ODT, RTF, Pages) to editable markdown. Keep or edit the titles the app suggests from the resume. Set places, salary, remote preference and job types | Suggested titles, job types ([section 4.8][s4.8]) |
| Discovery | Scheduled scans of public job sources, deduplicated | |
| Scoring | Each job scored 0 to 100 by an LLM, by Jev (a hosted decision model) or by keywords, with the price of each method shown | |
| Tailoring | A tailored resume per job, and a cover letter when the form requires one, edited in 1 preview, exported to PDF | |
| Tracker | 1 Applications screen with the stages Saved, Seeking referral, Applied, Interviewing, Offer, Rejected | |
| Referrals | People at the company found, an ask drafted for each, sent only by autopilot. v0.1.0 has no Send button on a draft ([R12.17][r12-17-readme]) | |
| Applier | The employer's form filled and submitted end to end, documents attached, account and email code handled, every submit confirmed by reading the site afterwards | Autopilot submit |
| Mail, read-only | After consent, the app reads verification codes, receipts, rejections, interviews and offers, moves each application's stage from its mail, and reads job alert mails as a job source | Stage updates, alert mails ([section 4.9][s4.9]) |
| Browser view | The live browser shown inside the app's window | |
| Casey | 1 chat agent that can do any UI action and drive the browser | Yes |
| Cost dashboard | Spend and tokens per operation and per model | |
| Phone companion | Swipe jobs to keep or skip offline, synced back to the desktop | Yes |
| Languages | 13: ar, de, en, es, fr, hi, it, ja, nl, pl, pt, ru, zh | |
| Export and import | All the candidate's data as plain files, which a clean install on another computer imports | Yes ([section 19.6][s19.6]) |
| Workspaces | 1 workspace per job search, with 1 master resume, its own sources and its own settings. All workspaces belong to 1 person, and the app holds up to 5. A new workspace runs the whole onboarding again or clones another, and a workspace and its data can be deleted. v0.1.1 (Decision, [section 13.3][s13.3]) | Yes ([section 13.3][s13.3]) |

**Out of scope (Decision, maintainer).** Everything after the submit is out of scope: interview preparation, assessments, thank-you notes and recruiter replies ([`out-of-scope/after-the-submit.md`][afterthesubmit]). Tracking stays in scope. The app reads receipts, rejections, interviews and offers from the mailbox and moves each application's stage ([section 4.9][s4.9]). The app never helps a candidate cheat in an interview or on the job ([`VALUES.md` item 3][values-items]). Hidden text in a document is out of scope too ([`out-of-scope/hidden-resume-text.md`][hiddenresumetext]).

**Where the values settle a design question.** [`VALUES.md`][values] wins every conflict.

| Value | What it settles |
|---|---|
| Loyal to the candidate. No terms of service stops a feature | Auto-apply, scraping and LinkedIn referral asks are first-class features. A risk notice says what each autopilot risks on the candidate's own account |
| Zero manual actions | The Applier handles account walls, email codes and captchas with no human step where it can |
| Nothing false in a document | Documents hold only the candidate's facts. A soft bar on a form, such as "5+ years of Kafka?", gets the answer that keeps the candidate eligible. A fact an employer verifies, such as a degree or work authorization, stays true |
| Private by default | No data leaves the machine except to the candidate's own LLM and accounts, unless they opt in |
| The help ends at the submit | No interview help, no assessment help |

**Every action is allowed under auto-apply (Decision, maintainer, 2026-11-09).** With auto-apply on, the app may take every action a form needs: create an account, enter an emailed code, sign, attest and submit. An exception needs the maintainer's approval first, and none is approved.

**How the app answers a form question (Decision, maintainer, 2026-11-09).** The app reads the question and answers it from the candidate's stored facts and resume. 3 kinds of question make up a form, by the maintainer's estimate:

1. **About 80% read straight from a stored fact,** such as a name, a degree or a work authorization.
2. **About 10% need a step of reasoning on a stored fact.** A form asks for monthly pay, and the candidate stored a yearly figure, so the app divides by 12. That is a fact, not a guess.
3. **About 10% have no answer in the store.** If the field is required, only that application waits, and Casey asks the candidate once ([section 5.4][s5.4], [spec 11 R11.5][R11.5], maintainer, 2026-12-21). If the candidate told Casey to take the nearest guess, the form gets the nearest true answer the facts support, such as "Not known" for an ID the candidate never had on file. The candidate's answer is kept for the whole workspace, and every later form gets it.

A soft bar, such as "5+ years of Kafka?", gets the answer that keeps the candidate eligible. Free text, such as "Why this company?", is written from the posting and the resume. Every other answer comes from the store. A form that the app still can't read correctly is logged at the ERROR level for study ([section 19.1][s19.1]).

**Skipping or deferring a form is a failure, never a policy (Decision, maintainer).** The app has no setting that skips a job because a question is hard. If a form stops, the app counts it as a failure, logs the reason and shows it ([`VALUES.md`][values], [section 5.4][s5.4]).

## 18. Decisions made

**The promises to the candidate (Decision, maintainer).** These are the app's firmest rules, and every other decision answers to them:

- We never stop a candidate from breaking a company's terms of service.
- We never refuse a candidate service, and we never cite a company's rules or a corporate moral as our own reason.
- We never limit how many relevant jobs a candidate applies to.

The only work the app declines is set in [`VALUES.md`][values]: help after the submit (item 3) and a false fact in a document (item 4). An absolute word such as "never" in this doc protects the candidate. A technical choice is a Decision with its reason, or it stays Open with its options listed, and the app keeps a second way in when the first way would turn a candidate away. The mailbox sign-in is the example: OAuth first, IMAP with an app password for the rest.

**How a choice stays open.** Before a "must", "only", "never" or "from the start" goes into this doc, the writer answers 5 questions. Which candidate need does it serve? Is it a value or a mechanism? Which alternatives meet the same need? Which fact rules each alternative out? Which fact would reopen it? A mechanism stays Open, with its alternatives beside it, and only the maintainer turns it into a Decision, or the coordinator under the maintainer's word to use judgement ([section 18.4][s18.4]). The ADR that settles it names the options it beat ([`AGENTS.md`](../../AGENTS.md)).

### 18.1 Decisions the maintainer made

| Decision | Who, when |
|---|---|
| A new repo `findsyoujobs`, with fresh history, an AGPL-3.0 core, and agent docs in `coding-agent/`. Its code stays private until after v0.1.1, and v0.2.0 makes it open source. v0.1.0's signed builds go only to beta testers ([section 19.4][s19.4]) | Maintainer |
| The app is a desktop app. v0.1.0 has no server of ours, no telemetry, no accounts and no payments, and it is for technical candidates who bring their own LLM key. v0.1.1, the first public release, ships once v0.1.0 has 20 to 200 users. It is the managed desktop app: we run the AI and the job search, so the candidate brings no key. Its name is open ([Q-PLAN-NAMES][q-plan-names]). A managed user signs in with an email and a one-time code, and the account holds the email and the phone number. An email or a phone number seen before gets no free applications and earns no invite credit, so a second account earns its owner nothing. A new user gets 10 free applications, then pays a monthly plan whose tiers count applications. There is no billing by tokens and no prepaid pack, and a user who uses up a tier upgrades at once. Every managed account has a hard limit of about $100 of our model cost a month, and no plan is unlimited. Students with a university email get a discount. Feedback sent to us earns 10 more applications, once. Each user has 1 invite link. For each friend who joins through it and sends 10 applications, the user gets 10 more, from at most 5 friends. Every count here is a placeholder until a study sets it, and the price, maybe low at launch, is set when the v0.1.1 launch is planned (maintainer, 2026-12-22). The managed version stays a desktop app, so forms are filled on the candidate's machine. v0.2's shared limit observations ([section 7.9][s7.9]) and v0.3's shared appliers stay optional, and the app works in full without them. Tours act on a practice job ([section 19.8][biz]) | Maintainer, 2026-12-21 and 2026-12-22 |
| Every new version keeps every feature of the version before it. The LinkedIn split in v0.2 keeps the LinkedIn features as an opt-in download | Maintainer |
| The MCP door comes in v0.1.1, local only, after a 1-hour prototype with 1 tool. Agent skills come in v0.3 ([section 10.3][s10.3]). The app is agents first: it serves the desktop, the managed desktop, the MCP door and agents. A web version is not planned (2026-12-22). A remote MCP door comes too, so Claude and ChatGPT reach the app from any device. It starts in v0.1.1 with a secret connector link per machine, and a managed user connects through their sign-in instead (2026-12-22). An agent's user can always open a human view and inspect what the agent did | Maintainer, 2026-12-20 and 2026-12-22 |
| Casey on any job board, and its 1-click button per job board ([section 13.4][s13.4]), may come in v0.1.1. [X33][x33] picks the way to build it first ([Q-BOARD-AGENT][q-board-agent]) | Maintainer, 2026-12-22 |
| 1 autopilot switch, "Apply on its own", ships in v0.1.0. Onboarding asks whether to turn it on, and Yes is the default. With it off, the app applies to a job only when the candidate presses Apply now, which fills and submits with no further step | Maintainer, 2026-12-14 |
| No second model checks a tailored document for invented facts. v0.1.0 has no review mode | Maintainer, 2026-12-14 |
| A document holds no hidden text | Maintainer |
| Everything after the submit is out of scope | Maintainer |
| v0.1 and v0.2 fill every form with the app's own code first and the LLM for the fields the code declines ([spec 11 R11.7][R11.7]). Shared appliers come in v0.3 | Maintainer |
| Every file and form looks as if the candidate applied by hand. No tool name anywhere | Maintainer |
| A fresh mailbox for the job search, read by the candidate and the app. Every ATS password in the OS keychain. The mailbox's age doesn't matter (Q-MAILBOX-AGE, [section 5.2][s5.2]) | Maintainer, age ruled 2026-11-04 |
| The LinkedIn session never leaves the device | Maintainer |
| The monthly notes go to the best-scored asks: 3 a month, or LinkedIn's current limit for the account if LinkedIn changes it. Every other ask is a bare invite, then a message | Maintainer |
| Every LinkedIn result, pick and send is a database row, and each ask moves through 1 set of states | Maintainer |
| Each ask's opener comes from a pool. The LLM gets no other member's data | Maintainer |
| Job discovery reads LinkedIn's signed-out tier in v0.1, and adds a cookieless Apify actor in v0.2 | Maintainer |
| When Cloudflare's box shows during a run, autopilot clicks it itself and never stops to ask the candidate. Indeed is read signed in, because signed out it shows 1 results page a search | Maintainer |
| [ADR 0001][adr1] sets the architecture: a Rust core in a Tauri 2 app, headless Chrome over CDP with its screencast drawn in the app, the accessibility tree as the view, CDP input with human-shaped mouse paths, and a profile of the app's own, fresh at install. Electron is a later option and no part of v0.1.0 | Maintainer, 2026-12-14 |
| The Applier picks its provider and model like every other kind of work ([spec 03 R3.7][R3.7]). The app ships no label that marks a provider as proven or unproven | Maintainer, 2026-12-14 |
| v0.1.0 ships unsigned Windows installers to beta testers, who click past SmartScreen's warning. The Mac builds are signed | Maintainer, 2026-12-14 |
| v0.1.0 has no manual approve step and no manual send. Autopilot sends every application and every referral ask | Maintainer, 2026-12-14 |
| The app signs NDAs, attestations and e-signatures on forms in the candidate's name, and keeps each signed form | Maintainer |
| The store of facts fills as forms ask. v0.1's onboarding reads the resume and stays lean, and each new question goes once to the "Questions to answer" list for the whole workspace. A questionnaire per country, for facts such as the postal address, the PAN, relatives at the employer or in government, employment agreements, other offers and the last stock grant, comes in v0.2. If the candidate enters a fact by hand at a take-over, the app asks whether to save it. The preferences show only facts of the candidate's country and facts a form has really asked ([section 5.4][s5.4]). The candidate may give a partial address on purpose. Identification documents, such as the PAN card, go only to an employer the app judges trustworthy. The app counts, per fact, how many employers ask for it, and shows the count (Q-FACTS) | Maintainer |
| The 3 prompt calls of Q-PROMPTS: the fact, title and structure checks are gates in code; the job carries 3 candidate-protection flags; v0.1 has no hiring-manager audit | Maintainer |
| Under full automation, applying waits up to 2 days for a referral reply, and applies at once when a reply lands. The wait is a setting (Q-REFERRAL-WAIT). The candidate can start applying at any time, by moving the card to Apply or pressing Apply on it (2026-11-18) | Maintainer |
| Identification documents, such as the PAN card, go only to an employer whose form is on its own domain or a known ATS (Greenhouse, Lever, Ashby, Workday, SmartRecruiters, SuccessFactors). It never goes to a staffing agency or a free form builder, and the app asks the candidate when unsure (Q-PAN-TRUST) | Maintainer |
| Onboarding asks only the language. Home is the profile's city, and the target countries are the countries of the places the candidate wants. Each target country other than home asks 1 question, the right to work there. Onboarding asks no country, because 2 answers to 1 fact can disagree | Maintainer, 2026-12-20 |
| A document that fails a gate in code (facts, titles, date order) is never used. The app regenerates it with each failure named in the instructions, and shows the candidate only a document that passes (Q-STRUCTURE-GATE). The regenerated document still holds only facts from the master resume and the candidate's stored facts, each used as its Direct or Deduce setting allows, so a retry can't invent a fact ([section 5.6][s5.6]) | Maintainer |
| The job's 3 candidate-protection flags are yellow (recruiter identity can't be checked), orange (the role looks unpaid) and red (a fee asked of the candidate) (Q-FLAG-COLORS) | Maintainer |
| The Applier keeps up to n forms open as tabs of 1 window in 1 profile, with focus emulation, at most 1 form per origin. n is a setting, 10 by default, and may grow later (2026-11-18). Only 1 form receives typed input at a time in v0.1, because a page can see other tabs of its origin focused and typing at the same moment ([X32][x32]). On Greenhouse, Lever and Ashby, which publish their questions, each form's answers are built before its page opens ([section 5.3][s5.3]). On Workday and SmartRecruiters the answers are built once the page shows the questions. v0.2 tests typing into more than 1 at once (Q-APPLY-PARALLEL, sections [5.5][s5.5] and [8.5][s8.5]). Chrome runs headless, and the app draws its screencast ([ADR 0001][adr1]) | Maintainer, refined by [X32][x32], 2026-11-03 and 2026-11-04 |
| Voice input for Casey comes in v0.2, not v0.1 (Q-VOICE) | Maintainer |
| v0.1 is the complete app, lean and thorough. It holds all 16 build steps, 13 in v0.1.0 and 3 in v0.1.1, real submits included, and passes the done bar. v0.1.0's signed builds go only to the maintainer's beta testers, and the code stays private through v0.1. The new app replaces the old one at v0.2, at parity with the old app or better (Q-REPLACE, [section 19.4][s19.4]) | Maintainer, 2026-11-04 |
| The app recognizes each risk signal itself, pauses only the site and kind of work it touches, and lifts every pause on its own when its wait ends (Q-RISK-SIGNALS, [section 7.8][s7.8]). A risk signal is an answer the app can name for sure, such as HTTP 429 or LinkedIn's checkpoint page. A slow answer is never a signal (2026-11-18) | Maintainer |
| v0.1 exports all the candidate's data as plain files, and a clean install on another computer imports them (Q-EXPORT, [section 19.6][s19.6]) | Maintainer |
| The app remembers every question and answer per workspace: facts, then learned answers, then the model. No answer crosses workspaces. v0.1 has no country packs (Q-ANSWER-MEMORY, [section 5.4][s5.4]) | Maintainer, 2026-11-04 |
| Onboarding suggests titles from the resume and adds them at once. The candidate edits them. The job search preferences keep a Suggest button for the same list (Q-ROLE-SUGGEST, [section 4.8][s4.8]) | Maintainer |
| Onboarding and the job search preferences have 1 toggle per job type, all on by default ([section 4.8][s4.8]) | Maintainer |
| The candidate adds and manages the job-search mailbox in the app, per workspace. 2 workspaces may share 1 mailbox, and a candidate may add none: every journey then still works by hand ([section 4.9][s4.9], 2026-11-18). Mail moves each application's stage and notifies the candidate, and job alert mails are a job source (Q-ALERT-MAIL, [section 4.9][s4.9]) | Maintainer |
| Workspaces come in v0.1.1, and v0.1.0 has 1. A workspace is 1 job search with 1 master resume, its own sources and its own settings, up to 5 at a time. A switch works like a change of signed-in user. A new workspace runs the whole onboarding again, and a clone copies every setting. Workspaces share only the 1 browser profile and the limit ledgers per outside account, and a workspace can be deleted with its data (Q-MULTI-RESUME, [section 13.3][s13.3]) | Maintainer, 2026-11-03, 2026-11-04 and 2026-11-18 |
| The UI is design 2a light and 2b dark ([the design artifact](https://claude.ai/artifact/RWm5MRGuAYfeWUMbYAc1iK#artboard-9c0c4fe6d695)). Options 3a to 3d are rejected. The sidebar's bottom row holds Usage and Settings, and from v0.1.1 the workspace's name, which opens Workspaces. Each workspace has 1 of Casey's 5 colors, on the logo, Casey and the Dock icon. Casey floats, collapses on an outside click, reads the screen and holds many chats (Q-DESIGN-3, sections [13.1][s13.1] and [13.3][s13.3]) | Maintainer, 2026-11-04 |
| The app serves 1 person and keeps its data in the OS user's app data folder. 2 people on 1 computer use 2 OS user accounts, so a workspace switch asks for no password (Q-WORKSPACE-LOCK, [section 13.3][s13.3]) | Maintainer, 2026-11-04 |
| The app holds macOS's idle-sleep block only while work runs or is ready now, with a status line and a Stop button. It catches up a missed scheduled job once on wake, and sleep is a pause, never a failure. A scheduled wake comes later (Q-SLEEP, [section 10.4][s10.4]) | Maintainer |
| The app reaches the mailbox through each provider's OAuth first, and through IMAP with an app password for any other provider or candidate. 1 job-search email address goes on every job board, ATS account and form. A setting reads all mail, 1 folder or 1 label (Q-MAIL-ACCESS, [section 4.9][s4.9]) | Maintainer |
| The candidate sees every risk signal, cleared ones included, in a risk view per site and account, inside the Analytics tab ([section 7.8][s7.8]) | Maintainer |
| Every workspace runs its scans and autopilot, whichever workspace is on screen (Q-PROFILE-RUN, [section 13.3][s13.3]) | Maintainer |
| The app has no fixed launch, size or memory target. CI fails a build more than 20% worse than the last release (Q-LAUNCH, sections [11.1][s11.1] and [19.2][s19.2]) | Maintainer |
| v0.1 requires Google Chrome. v0.2 adds every Chromium browser and uses the candidate's default browser, and asks for Chrome when the default isn't Chromium (Q-CHROME-ONLY, [section 11.3][s11.3]) | Maintainer |
| v0.1 ships the LinkedIn code inside the private binary, as 1 module: a crate under the Rust plans. v0.2 moves it to its own public repo as a separate program, and the public app holds no LinkedIn code or name (Q-PLUGIN-FORMAT, [section 19.4][s19.4]) | Maintainer |
| CI may cost money during v0.1 only. The repos live in the organization `findsyoujobs` under the enterprise trial `srini404`, which gives private repos branch protection and required checks, and the app repo goes public after v0.1.1. From v0.2 CI costs $0: public repos on GitHub's free hosted runners, and the long runs on the maintainer's own machines. The tests live in the app repo, the agents use the maintainer's own login on 1 Mac, and a verifier that didn't write a change decides its merge ([`test.md` section 4](../test.md#4-where-the-tests-live-and-run)) | Maintainer, 2026-11-05 and 2026-12-23 |
| In v0.2 the public core holds no LinkedIn code and no auto-apply code. Each moves to its own public repo as an opt-in download ([section 19.4][s19.4]) | Maintainer, 2026-11-05 |
| LinkedIn's mobile endpoints are out, untested (Q-LINKEDIN-MOBILE, [AR13][ar13], [section 12.5][s12.5]) | Maintainer, on the agent's reasons |
| v0.1 ships through a normal release pipeline. CI in the private repo builds and signs each release and publishes the installers and the update manifest as releases of a public repo, `findsyoujobs-releases`, that holds no code. The maintainer sends v0.1.0's link only to beta testers. The code stays private through v0.1. At v0.2 the code goes public, in the old repo or a new one (Q-TEST-BUILDS, [section 19.4][s19.4]) | Maintainer, 2026-11-04 |
| v0.1.0 has no phone app and no sync. v0.1.1 adds the phone app, its sync and an optional sync server, like T3 Connect. Pairing on the same Wi-Fi works without the server. The server relays only data that is end to end encrypted, so it can't read the candidate's data (Q-MOBILE-SYNC, [section 13.2][s13.2]). In v0.1.1 the relay stores nothing: it passes a record only while both devices are connected, and a swipe made while the desktop is off waits on the phone. A plan for holding records comes by v0.1.2, once the app can settle conflicting data (maintainer, 2026-12-22) | Maintainer, 2026-12-14 and 2026-12-22 |
| Test first at all times: a hook blocks code edits before a test, CI blocks a pull request with code and no test, and mutation testing runs on changed code ([section 19.2][s19.2]) | Maintainer |
| Under auto-apply every action a form needs is allowed. An exception needs the maintainer's approval ([section 2][s2]) | Maintainer, 2026-11-09 |
| A form question is answered from the store, or by a step of reasoning on it. A required question that the store can't answer pauses only that application, and Casey asks the candidate once ([spec 11 R11.5][R11.5]). Skipping or deferring a form is a failure the app counts and logs, never a setting ([section 2][s2]) | Maintainer, 2026-11-09, 2026-11-24 and 2026-12-21 |
| Each stored answer has a setting, Direct by default or Deduce, for how far the model may reason from the store ([section 5.4][s5.4]) | Maintainer, 2026-11-09 |
| ATS accounts: create first, then sign in if the account exists. 1 default password per install, and a stored exception per site that refuses it. The app verifies email itself and hands phone setup to the candidate. It never signs out, signs in only when a page asks, and resets a failed password through the mailbox ([section 5.2][s5.2]) | Maintainer, 2026-11-09 |
| The resume's email matches the job-search email address, and the app tells the candidate when it doesn't ([section 4.9][s4.9]) | Maintainer, 2026-11-09 |
| v0.1 resubmits a form only on proof the first try failed, and asks the candidate when the result is unclear. A failed step gets its planned fix first, then at most 2 retries, and no click repeats on a page that hasn't answered ([section 5.7][s5.7]) | Maintainer, 2026-11-09 |
| The candidate's settings decide whether the app tailors the resume, at least until v0.2 ships. The app writes a cover letter only when the form requires one (maintainer, 2026-11-26). With tailoring off, the app sends the master resume. v0.1 checks documents with the fact gate in code only, and v0.2 adds checks from the pilot's data ([section 5.6][s5.6]) | Maintainer, 2026-11-09, and 2026-11-14 for the resume |
| Each application card has a History tab: every stage change, who made it, and the mail behind it ([section 4.9][s4.9]) | Maintainer, 2026-11-09 |
| The app logs at DEBUG, INFO, WARN and ERROR, and logs a rare case before designing for it ([section 19.1][s19.1]) | Maintainer, 2026-11-09 |
| The design stays divergent. Every area without a Decision lists its options side by side, each with its measurements, until the maintainer asks to converge. 1 line then gives each option's Lean in percent, summing to 100 ([labels][s-labels]) | Maintainer, 2026-11-14, and 2026-11-15 for the Lean |
| The code is the simplest that works for every planned user journey. It has no fallback by default and fails loud, because a silent fallback hides the cause of a failure. The rule is in [`AGENTS.md` rule 1](../../AGENTS.md#1-write-plainly) | Maintainer, 2026-11-18 |
| No whole-database encryption. Secrets and sensitive personal facts the candidate adds, such as the home address and ID numbers, live in the OS keychain through the secrets path of [R2.19][r2-19-readme]. The resume itself, which every application sends, stays a plain file | Maintainer, 2026-12-22 |
| No fully managed web version is planned. v0.1.0 is the desktop app on the candidate's own key, and v0.1.1 is the managed desktop app. If a web version comes, it may leave LinkedIn out, our server holds its data as the source of truth, and we move a user's local data for them | Maintainer, 2026-12-22 |
| Whether v0.1.1 includes LinkedIn waits on what v0.1.0's beta shows about LinkedIn's reaction. v0.1.0 keeps its LinkedIn features | Maintainer, 2026-12-22 |
| The end-to-end tests drive the real app window through the operating system's accessibility API, as a screen reader does, and they are written before the code they test. Development is verification-driven, as in Lauren Tan's pstack, and the tests must hold against a coding agent that cheats. A second model, on the maintainer's Grok subscription, reviews each change ([`test.md` section 6][test-6]) | Maintainer, 2026-12-22 |
| The app never copies sign-ins from the candidate's everyday Chrome. The candidate signs in once in the app's own Chrome | Maintainer, 2026-12-22 |
| v0.1.0 writes a short brief on each company before tailoring, behind a setting that is on by default. Settings picks the brief's model, and a second switch stops briefs during scans, so a brief is made only when the app applies ([R7.25][r7-25-readme]) | Maintainer, 2026-12-22 |
| The Interviewing stage stays 1 stage | Maintainer, 2026-12-22 |
| A public rating or review earns nothing. Only feedback sent to us earns the 10 applications | Maintainer, 2026-12-22 |
| The list of employers and the application system each uses lives in a public GitHub repo that agents read and write, with checks that keep it fresh and free of malware. Which repo is open ([Q-REGISTRY][q-registry]) | Maintainer, 2026-12-22 |
| Every setting belongs to a workspace, apart from what workspaces share by design: the browser profile and the limit ledgers ([section 4.9][s4.9]) | Maintainer, 2026-11-18 |
| The candidate sets the scan interval: every hour, every few hours, every day or on each app open. Onboarding asks, every day is the default, and Settings keeps it ([section 4][s4]) | Maintainer, 2026-11-18 |
| A form test fills a real form, clicks Submit and settles by reading. A run that stops before Submit is never a result ([section 5.7][s5.7]) | Maintainer, 2026-11-14 |

**v0.3: shared appliers (maintainer).** If candidate A applies to a form at 1 employer, candidate B's app a month later should already hold code that fills that form. The candidate's LLM never writes that code. Each app sends its fill logs, anonymized and opt-in, to a server of ours. We write the applier from them, and every app downloads it. It needs a server, an opt-in per log, and an anonymizer with a test that proves it strips the candidate's answers, files and identity.

### 18.2 Open areas and the options in each

Each row is 1 area of the design. Status is Decision or Open, as defined [at the start][s-labels]. A Decision row names the maintainer's answer. An Open row gives each option's strongest measured fact for it and against it, then the Lean in percent.

**The browser operations.** Job search, form filling and referral asks all drive a browser:

| Area | Options, and what was measured for each | Status | What would settle it |
|---|---|---|---|
| Browser control, profile, view, input and window (sections [12][s12], [12.6][s12.6], [5.8][s5.8] and [8.5][s8.5]) | The 14 architectures, 5 profile routes, 7 views, 5 input arms and 5 window placements the lab compared. The comparison is in [the submit methods doc][sm2] | Decision ([ADR 0001][adr1], maintainer, 2026-12-14): the app's own CDP client drives headless Google Chrome on a profile of the app's own, fresh at install. It reads a form through the accessibility tree, acts with CDP input with human-shaped mouse paths, and draws Chrome's screencast in the app's window. 212 of 363 attempts in the Tauri shell submitted | The maintainer reopens it |
| When the model answers ([section 5.5][s5.5]) | The whole form before any page opens: works where the ATS publishes its questions, as Greenhouse, Lever and Ashby do ([X36][ev-x36]). Each page before typing: X42's way, 12 real submits. Each step after seeing the last: X43's and X44's way. Each field. A plan reused from the employer's last form: [X45][ev-x45] matched 1 of 30 steps. The maintainer leaned toward each page on 2026-11-09 | Open. Lean: W2 45%, W4 25%, W1 15%, W6 10%, W3 5%, W5 0% | Real submits per loop in step 11 |
| A captcha on a form ([section 5.5][s5.5]) | Avoid it with a clean browser and trusted input: 0 captchas in 63 Greenhouse submits. A click on Cloudflare's box: 6 of 6 cleared ([X30][x30]). A drag on a slider, such as SmartRecruiters' "Verification Required": no run tried it. A solver service on the candidate's key. The candidate solves it after 1 notification | Decision (maintainer, 2026-11-24): getting past a challenge counts more than how the run met it. The app answers a visible challenge itself first, by a click or a drag as a person makes them, and asks the candidate only after its own try fails. Open: what follows a failed try. Lean: a solver service 60%, the candidate 40% | The first challenge the app's own click or drag doesn't clear ([submit methods, section 9][sm9]) |
| Who applies, in each future ([section 5.10][s5.10]) | V1a the app, on its UI or a score bar. V1b the app on a small local model. V2 the candidate's own agent calls the app. V3 an agent browser with the app's skills. V4 a cloud agent. V5 futures the agent can guess, such as ATS endpoints for agents or signed agent identities. V6 futures nobody can guess | Open. Every direction reuses the ATS code and skills, and every one is measured by tokens and minutes per settled submit (maintainer, 2026-11-24). Lean, for which direction the applier is built for first: V1a 35%, V1b 20%, V2 20%, V3 15%, V4 5%, V5 and V6 5% | Experiments 11 to 13 of [the submit methods doc][sm11]: a local model, an outside agent through MCP, an agent browser with and without skills |
| Employers the app doesn't know ([section 4.2][s4.2]) | D1 to D9: follow a job board's link, a search engine, Common Crawl, a guessed board address, certificate logs, the candidate names it, a shared registry, a file in each release, a paid dataset | Open. None is measured for recall. Lean: as the main way in v0.1, D8 35%, D4 20%, D2 15%, D1 10%, D6 10%, D3 5%, D9 5%, D5 0%, D7 0% | The coverage measure of [section 4.6][s4.6] |
| How the app reads an employer's own page ([section 4.1][s4.1]) | JSON-LD, the rendered DOM, the page text to a model, a screenshot to a model, a parser per site, a model on every page | Open. Nothing measured. Lean: E6 50%, E2 15%, E3 15%, E1 10%, E4 5%, E5 5% | A sample of careers pages with no hosted ATS |
| Scam boards ([section 4.2][s4.2]) | Keep only known ATS hosts and the employer's own domain. A model check per posting. The 3 candidate-protection flags, which are a Decision | Open. Lean: the host rule 45%, the flags alone 40%, a model check per posting 15% | A count of scam postings in a real scan |
| 1 job, many postings ([section 4.5][s4.5]) | Keep every posting and mark near-duplicates. Merge to 1 job. Group by requisition. A graph of likely pairs. The posting ID is the only safe key: identical texts under 2 IDs, and 2 teams under 1 title ([[E43]][ev43]) | Open. Lean: mark near-duplicates 60%, a graph of likely pairs 20%, group by requisition 15%, merge 5% | A source with no stable posting ID |
| When a job closes ([section 4.5][s4.5]) | The job's own page. 2 days absent from complete scans, then a failed page. A partial scan never closes a job (Requirement) | Open. Lean: its own page or 2 days absent and a failed load 80%, its own page alone 20% | A source whose job pages never close |
| Links a person never sees ([section 4.4][s4.4]) | Open only links the page draws. Open every link in the page's code. Indeed hides 1 fake job link per results page, and opening it drew no check in 1 trial | Open. Lean: drawn links only 80%, every link 20% | More trials on Indeed |
| Finding people for a referral ([section 6.3][s6.3]) | P1 to P5: People search, a name search, the posts search, a search engine then a name search, an extension's content script. P1 and P4 found mostly different people | Open. Lean: as the main way, P1 40%, P4 25%, P2 15%, P3 10%, P5 10% | Asks sent through each, counted by reply |
| Sending the ask ([section 6.4][s6.4]) | S1 to S5: a CDP click, the profile's menu, OS input, a content script's untrusted click, a message to a 1st-degree connection. 4 invites settled and withdrawn. [X37][ev-x37]: 10 kept invites, 4 accepts in 21 hours, 1 ask sent, 3 asks lost in a second chat box | Open. Lean: S1 35%, S2 30%, S3 15%, S5 15%, S4 5% | X37's resend ([Q-X37-RESEND][q-x37-resend]) and replies over weeks |
| Who is asked first ([section 6.6][s6.6]) | By tie, then by role. At random among the eligible. Best-scored jobs first. Newest jobs first. No degree limits who is asked (Requirement) | Open. Lean: by tie then role 55%, the candidate picks 20%, by role only 15%, at random 10% | Reply rates per order |

**The rest of the design.**

| Area | Options | Status, and the answer | The fact behind it | What would change it |
|---|---|---|---|---|
| Product form | Desktop app, hosted service, browser extension, agent skill, MCP server, phone app ([section 10][s10]) | Decision: a desktop app. v0.1.0 has no server of ours. v0.1.1 adds a server we host for managed AI, managed job search and the phone relay, and forms still fill on the candidate's machine. | Of the forms compared, the desktop app alone has real submits with the screen free, and it keeps the data on the machine ([section 10.1][s10.1]) | The maintainer reopens it |
| Stack | 6 plans ([section 11.6][s11.6]) | Decision ([ADR 0001][adr1], maintainer, 2026-12-14): a Rust core in a Tauri 2 app. Electron is a later option, measured against it, and no part of v0.1.0. React 19 with TypeScript, Vite and Tailwind 4 draws the UI ([spec 01 section 5.1][spec01-tree], Decision, maintainer, 2026-12-23) | Tauri won on size and idle cost, values 3 and 4 of [`VALUES.md`][values] ([ADR 0001][adr1]) | The maintainer reopens it |
| Where an answer comes from | Onboarding up front, a chat, an imported profile, incremental collection ([section 5.4][s5.4]) | Decision: the store, then reasoning on it, then the 1 list, asked once | 112 of 321 Greenhouse jobs needed nothing more after 7 facts (X29b) | The maintainer reopens it |
| Who presses Submit | H1 to H5 ([section 5.8][s5.8]) | Decision: the app, with auto-apply on by default | 63 of 64 unattended Greenhouse submits ([X36][ev-x36]) | The maintainer reopens it |
| An unclear submit | Never retry, retry on proof of failure, ask, read the ATS account, read the receipt mail | Decision for v0.1: retry on proof, else ask. Open after v0.1 | [Section 5.7][s5.7] | The pilot's count of `unconfirmed` |
| Document checks | A fact gate in code, a second model, a claim graph, typed slots, the candidate's approval ([section 5.6][s5.6]) | Decision for v0.1: the fact gate in code only | The maintainer's call to ship the core first | The pilot's logged cases |
| Ranking | LLM, Jev, keywords, embeddings, a learned order ([section 4.7][s4.7]) | Decision: 3 methods in v0.1, each with its price | Jev agreed with the LLM at +0.911 for $0.000223 a job ([[E24]][ev24]) | Step 6's rerun of the shipped Jev shape |
| Mailbox sign-in | OAuth, IMAP with an app password, the candidate's own OAuth client ([section 4.9][s4.9]) | Decision: OAuth first, IMAP for the rest | [Section 4.9][s4.9] | Google's verification of the project's client |
| Durable work | Rows in a queue: 1 operation row per piece of work, 1 intent row per outside action, 1 attempt row per try. An event log. Checkpoints ([section 19.1][s19.1]) | Open. The intent and attempt rows are a Requirement of [section 5.7][s5.7] under any option. Lean: queue rows 70%, an event log 20%, checkpoints 10% | The old app recorded some sends from a guess and sent some messages twice ([section 5.7][s5.7]) | Step 2's crash tests |
| Where the model runs | A cloud API on the candidate's key, a subscription CLI, a local model, no model ([section 5.8][s5.8]) | Decision: the candidate's own key, subscription or agent ([N9][n9]). Open: a local model for some steps. Lean: a local model for some steps in v0.1 30%, none in v0.1 70% | The local scorer failed ([section 4.7][s4.7]). [X46][ev-x46]: gemma4 and qwen3.6 on this Mac named 64 of 64 targets from the tree, and qwen3.6 placed 71.9% from a screenshot alone | A local model in the fill loop, on real forms |
| Phone sync | Same network with QR pairing, a Google Drive folder, an account server ([section 13.2][s13.2]) | Decision: none in v0.1.0. In v0.1.1, QR pairing on the same network and our relay, end to end encrypted. | The relay replaced Drive when v0.1.1 got a server ([section 13.2][s13.2]) | The maintainer reopens it |
| Telemetry | None, opt-in, on by default | Decision: none in v0.1 | The privacy value ([`VALUES.md`][values]) | The maintainer reopens it |
| The 1-click apply on any job board | Code per board, a general loop, the candidate's own agent, code first ([section 13.4][s13.4]) | Open ([Q-BOARD-AGENT][q-board-agent]), for v0.1.1 at the earliest. Lean: B4 40%, B2 30%, B1 20%, B3 10% | [X33][x33] | The maintainer's answer after [X33][x33] |
| A shared list of employers | A shared registry with a server, a file in each release, a paid dataset, a paid service for other tools ([section 4.2][s4.2]) | Decision: a public GitHub repo that agents read and write (maintainer, 2026-12-22). Open: which repo ([Q-REGISTRY][q-registry]) | The maintainer prefers a list that agents already read and keep fresh | The research pass on existing repos |

### 18.3 Every dimension of filling a form, and which combinations ran

[ADR 0001][adr1] closed the comparison of ways to fill a form. The lab's matrix of every dimension, with the real submits per combination, is in [the submit methods doc][sm2].

### 18.4 Decisions the coordinator took

On 2026-12-23 the maintainer told the build coordinator to use judgement and not to stop to ask. Each row here is a ruling the coordinator took under that word, and the maintainer can overturn any of them. The order of work in [section 20][s20] is 1 more.

| Decision | Label |
|---|---|
| The Applier gate runs on every change inside the `applier` crate's dependency closure, which the J workflow reads from `cargo metadata` at the head commit, and on the Applier's prompts and learned side code. The closure holds the browser host, the CDP client and the `llm` crate, so a change to any of them meets real forms before it merges. The other option, the `applier` crate alone, lost on 2 facts: fixtures missed all 8 of the old app's failures on real forms, and real submit rates differ by ATS, from 3 of 31 on Workday to 97 of 140 on Greenhouse ([`test.md` section 5.1][test-51]) | Decision taken by the coordinator, 2026-12-23, on the maintainer's word to use judgement (Q-GATE-SCOPE) |

## 20. The build order

The build runs in 16 steps, 13 for v0.1.0 and 3 for v0.1.1. Each ends with something the candidate can run, and passes the done bar before the next starts. Specs exist for steps 1 to 14 in [`specs/`](../../specs/README.md), each with its requirements, design, tests and tasks. When a step starts, the coordinator writes its plan from the spec, and the maintainer says go ([build flow][build-flow]).

**The order of work (Decision taken by the coordinator, 2026-12-23, on the maintainer's word to use judgement).** The step numbers stay, because every requirement id carries one. The steps run in this order: 1, 2, 3, 9, 4, 5, 6, 7, 8, 10, 11, 12, 13. The browser moves up because 3 earlier steps need it: onboarding checks Chrome ([spec 04][spec04]), discovery reads boards in Chrome ([spec 05][spec05]), and tailoring prints the PDF through the CDP client ([spec 07][spec07]). After step 3 the work splits into 2 tracks that share no files: the browser (step 9), and the candidate's data (steps 4 to 8). They join at step 10. Each step's plan settles its rows of Linear SRI-30 and SRI-31 before its code starts.

| Step | Ends with |
|---|---|
| 1. Skeleton | A signed app opens a window with the sidebar, the theme, the language picker and the update check. Also the dispatcher, the test rig, CI on 3 OSes, the budget checks and the release pipeline |
| 2. Store and runner | Settings and secrets persist. Queued work survives a crash and shows its progress. Export and import work |
| 3. LLM | The candidate connects an LLM, tests it, and sees every call's cost |
| 4. Onboarding | Import a resume, keep or edit the suggested titles, and set places, salary, remote preference and job types |
| 5. Discovery | Scheduled scans fill the Discover screen, deduplicated |
| 6. Scoring | Every job carries a score, its reasons and its gaps |
| 7. Tailoring | Applying to a job writes a tailored resume, and a cover letter when the form requires one, exported to PDF |
| 8. Tracker | The Applications screen, notes, history and referral drafts, with no sending |
| 9. Browser | The CDP client, the browser host, the in-app view, the failure suite |
| 10. Mail | After consent, the app reads ATS mail, ties each message to its application, moves its stage, and reads job alert mails as a source |
| 11. Applier | Autopilot fills and submits real applications, accounts and codes included. Live proof per ATS family |
| 12. LinkedIn | Job search, outreach and contact sync, in 1 crate inside the app |
| 13. Casey | Every UI action as a tool, plus the browser tools, inside the autonomy settings |
| 14. Phone, in v0.1.1 | Pairing, sync, the sync server, the swipe screen |
| 15. Managed AI, in v0.1.1 | Sign-in by email and a one-time code, credits tied to the email and the phone number, monthly plan tiers, invite and feedback credits, a hard cost limit per account, and LLM calls paid by us through our server ([plan][biz]) |
| 16. Managed job search, in v0.1.1 | Our server scans employers' career pages and the boards that need no sign-in, and sends new jobs to the desktop. Opt-in shared jobs, checked and encrypted, if the scan yield study shows that 1 machine's scans are too thin ([plan][biz]) |

## 21. Open questions

This is the 1 list of open questions. Each waits on the maintainer or on a lab run, with its context, a recommendation and the build step it blocks. An answered question becomes a row in [section 18.1][s18.1], or in [section 18.4][s18.4] when the coordinator answered it. [ADR 0001][adr1] closed Q-STACK, Q-WINDOW, Q-PROFILE, Q-VIEW, Q-INPUT and Q-EXTENSION. Q-DATASETS is part of Q-REGISTRY.

| ID | Question | Blocks |
|---|---|---|
| Q-COMPANY-FACTS | How the app reads a company's rating on Glassdoor, its size on LinkedIn, and a salary estimate from Glassdoor or AmbitionBox. A lab run settles it, and until then [R6.23 and R6.24][spec06-q] stay unbuilt | Step 6 |
| Q-PLAN-NAMES | The name of v0.1.1's managed desktop app, where we run the AI and the job search. It can't be "Cloud", because the user still downloads the desktop app. Recommendation: "Bring your own key" for v0.1.0's way and "Managed" for v0.1.1's. With no web version planned, "Managed" no longer reads like a second managed product | Step 15 |
| Q-MANAGED-PHONE | How the account learns the phone number it ties credits to. (a) A code by text message, which costs per message and needs an SMS provider. (b) The phone number the app writes into every form. A fake number then reaches no employer, so it gains the user nothing. Recommendation: (b), with no text message | Step 15 |
| Q-REFERRAL-FRIEND | When a friend's 10th application counts toward the inviter, does the friend also get 10 more? A reward on both sides gives the friend a reason to use the link, and it costs about $5 more per friend at $0.51 an application. Recommendation: yes | Step 15 |
| Q-SPEND-CAP | The hard limit of about $100: is it per managed account per month, or for our whole model bill? Recommendation: per account per month, enforced by our server, which stops that account's calls at the limit and tells the user in Casey. A separate limit on our provider account guards the whole bill | Step 15 |
| Q-PRICE | The tiers of the monthly plan and their prices, set when the v0.1.1 launch is planned. Study S7 measured $0.51 of model cost per submitted application with Sonnet, failed attempts included ([section 19.8][biz]). That cost is the Claude CLI's `total_cost_usd`, which prices the tokens at API list rates even though the lab ran on a subscription. It counts form filling only, not scoring or tailoring | Step 15, set at the v0.1.1 launch |
| Q-STUDENT | The size of the student discount, and how often a student proves it again. Many universities let graduates keep their email, so a check at signup alone never expires. Recommendation: a fixed percent off every tier, checked again by a new code once a year | Step 15 |
| Q-REGISTRY | Which public GitHub repo holds the employer list. The first search found [ats-career-boards][reg-atsboards], 488 boards on 8 application systems under CC BY 4.0, which says each board had open roles in late November 2026. No repo found yet takes writes from agents. Recommendation: our own public repo, seeded from such lists. Installs propose rows through our server, and CI accepts a row only when its host is a known application system and its feed returns jobs, so a row can't carry a link to anything else. The research pass checks each candidate repo in a browser first | Step 5 |
| Q-X37-RESEND | This is about LinkedIn referral messages, not app invite links. On 2026-11-04 the lab's LinkedIn test account sent 1 referral ask to each of 4 people who had accepted its connection request. 3 of the 4 messages never sent, because an open chat window hid the message box ([X37][ev-x37]). Should the lab send those 3 now? Recommendation: no. The lab queues stopped on 2026-12-14, and the app's own message step gets its own test in step 12 | Step 12 |
| Q-APPLIER-GATE | How many real submits each Applier change needs before it merges, and where the fresh jobs come from. Each gate submit is a real application in the authorized roles and countries, never reused. Recommendation: 5 fresh jobs on each of Greenhouse, Lever, Ashby, Workable, SmartRecruiters and Workday, with a per-family floor from `main`'s rate. That is about 30 jobs, 128 minutes and $7 of model calls per gate, from the lab's mean of 4.26 minutes and $0.24 per attempt ([`test.md` section 5.2][test-52]) | Step 11 |
| Q-BOARD-AGENT | A button per job board, such as "Indeed auto-apply", applies to every job above the score bar on that board, possibly in v0.1.1. Which way builds it: code per board, a general AI browser loop, the user's own agent, or code first and the loop for the rest ([section 13.4][s13.4])? Experiment [X33][x33] compares them first, so no answer is needed now | No build step. Only the 1-click button, which may come in v0.1.1 |

## 22. Terms

Each word has 1 meaning in this project.

**People.** **Candidate:** the job seeker the app serves, whose name goes on every application. "The user" is the same person. **Maintainer:** the person who owns this repo and rules on product direction. **Employer:** the company that posts a job and reads the application. **Contact:** a person at an employer the candidate may ask for a referral.

**Stage:** the column an application sits in on the Applications screen: Saved, Seeking referral, Applied, Interviewing, Offer or Rejected. A mail that moves a stage moves the card to that column. **Discover screen** and **Applications screen:** the 2 main screens of the app ([section 19.5][s19.5]).

**Jobs.** **Source:** a place the app reads jobs from ([section 4.1][s4.1]). **ATS board:** 1 employer's list of jobs on 1 ATS, such as Stripe's on Greenhouse. **Job board:** a site that lists many employers' jobs, such as Indeed, Glassdoor, Naukri, Seek or LinkedIn's job search. The word "board" alone is not used. **Scan:** 1 pass over the sources. **Job:** 1 open role at 1 employer, stored once. **Posting:** the employer's own page and text. **Recall:** the share of outside jobs the app already holds ([section 4.6][s4.6]). **Posting ID:** the source's own ID for 1 posting, the only key that tells 2 postings apart ([section 4.5][s4.5]). **Score:** a 0 to 100 number for how well a job fits the candidate, with reasons and gaps.

**The candidate's facts.** **Master resume:** the candidate's own resume, the 1 source of their experience. **Applicant details:** facts a form asks that a resume doesn't hold, such as work authorization, salary and notice period. **Employer-checked fact:** a fact an employer can check, such as work authorization, a degree, an employer, a title or a date. It stays true on every form. The app checks nothing about the candidate. Earlier versions called it a "verified fact", which read as if the app verified the candidate. **Questions to answer:** the 1 list of form questions the store can't answer. The candidate answers each once, for the whole workspace ([section 2][s2]). **Direct, Deduce:** the 2 settings of a stored answer, for how far the model may reason from it ([section 5.4][s5.4]). **Soft bar:** a question about a threshold or proficiency, such as "5+ years of Kafka?". The app answers it in the candidate's favor.

**Documents.** **Tailored resume:** the master resume's facts, picked and ordered for 1 posting. **Cover letter:** a letter for 1 application, from the candidate's own facts. **Tell:** a mark that shows a tool made something.

**Applying.** **Application:** the candidate's pursuit of 1 job. **ATS:** applicant tracking system, the software behind an employer's form. **Tenant:** 1 employer's own instance of an ATS. **Applier:** the part of the app that fills and submits a form. **Code pass, model pass:** the 2 passes of a fill, fixed handlers first, then the LLM for what they decline. **Clean fill:** every required field filled and read back, every document attached, nothing blocking the submit. **Submit:** the click that sends an application, its point of no return. **Autopilot:** a switch that lets 1 kind of work run with no click. **Outcome:** what an irreversible action settled to by reading the site: sent, not sent, or unconfirmed. **Account wall:** an employer's sign-up or sign-in before its form.

**Referrals.** **Referral ask:** 1 message to 1 contact for a referral to 1 job. **Referral:** a contact's own recommendation. **Tie:** a real link between the candidate and a contact, such as a shared school, employer or connection. **Search attribution:** LinkedIn's record that a profile view came from a click on 1 of its search pages ([section 6.2][s6.2]).

**Labels.** **Constraint, Requirement, Decision, Open, Hypothesis:** the 5 labels a position or claim carries ([at the start][s-labels]). **Open:** a question with no Decision, shown as its options side by side. **Lean:** the agent's estimate, in percent per option, of where an Open area converges, summing to 100.

**Product and browser.** **Product form:** the shape the candidate installs or opens ([section 10][s10]). **Door:** 1 way into the app's actions: the UI, Casey, the MCP server, a skill, the phone sync. **MCP:** the Model Context Protocol, a standard way for an AI agent to call another program's tools [[13]][r13]. **Agent skill:** a folder of instructions and scripts an agent loads when a task calls for it [[14]][r14]. **CDP:** the Chrome DevTools Protocol, the message protocol Chrome exposes for remote control. **Profile:** Chrome's folder of 1 person's cookies, sign-ins, history and settings. **Workspace:** 1 job search inside the app, with its own master resume, sources, settings, accounts and data ([section 13.3][s13.3]). **Daily profile:** the Chrome profile the candidate uses every day. **Headless:** Chrome running with no window. **First load:** a site's answer to the first request for a page, decided before any script runs. **Web firewall:** a service in front of a site that filters requests, such as Cloudflare or DataDome. **Architecture (AR):** 1 way the app reaches a site: browser, profile and control channel ([section 12][s12]). **Arm:** 1 way the lab runs a browser ([section 14.2][s14.2]). **Isolated world:** a separate script context where the app's reads run, so the page's scripts can't see them. **Focus emulation:** a CDP command that makes a background tab render as if it had focus. **Operation:** 1 unit of queued work, stored as a database row.

**Apps.** **Casey:** the chat agent inside the app ([section 13.1][s13.1]). **Phone companion:** the phone app for swiping jobs ([section 13.2][s13.2]). **The old app:** the Python app at `~/dev/finds-you-jobs`, evidence of what each feature must do, never a contract.

<!-- link targets -->
[s1]: #1-the-candidate-and-the-work
[s2]: #2-what-the-candidate-needs
[s18]: #18-decisions-made
[s20]: #20-the-build-order
[s21]: #21-open-questions
[s22]: #22-terms
[s4]: finding-jobs.md#4-finding-every-job
[s5]: applying.md#5-submitting-the-employers-form
[s6]: linkedin.md#6-referral-asks-on-linkedin
[s7]: browser-and-safety.md#7-keeping-the-candidate-safe
[s8]: browser-and-safety.md#8-leaving-the-candidates-screen-alone
[s12]: browser-and-safety.md#12-the-14-browser-architectures
[s9]: product-and-build.md#9-what-it-costs-to-run
[s10]: product-and-build.md#10-the-product-forms
[s11]: product-and-build.md#11-the-stack-measured
[s13]: product-and-build.md#13-casey-the-phone-and-workspaces
[s19]: product-and-build.md#19-the-build
[evidence-file]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md
[s3]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#3-what-the-old-app-taught
[s14]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#14-method
[s17]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#17-errors-found-and-tests-not-run
[s23]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#23-references
[s18.2]: #182-open-areas-and-the-options-in-each
[ev-x37]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-03-limits-and-facts/README.md#x37-invites-kept-and-the-referral-ask
[ev-x45]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-06-ways-to-fill/README.md
[x30]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x30-walled-boards.md
[s4.4]: finding-jobs.md#44-the-large-job-boards
[s6.3]: linkedin.md#63-ways-to-find-people
[s6.6]: linkedin.md#66-the-message-and-the-people-who-receive-it
[q-x37-resend]: #21-open-questions
[values]: ../../VALUES.md
[s13.4]: product-and-build.md#134-casey-on-any-job-board-with-a-general-browser-loop
[s17.2]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#172-what-the-assumptions-became
[ev-x36]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-03-limits-and-facts/README.md#x36-the-unattended-batch-on-greenhouse
[s5.3]: applying.md#53-the-apps-own-path-on-9-real-forms-x26
[s5.8]: applying.md#58-how-other-agents-see-a-form-and-act-on-it
[s5.4]: applying.md#54-missing-facts-decide-more-than-detection
[s6.4]: linkedin.md#64-ways-to-send-the-ask
[s5.2]: applying.md#52-accounts
[x27]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#159-x27-signed-out-job-search-at-the-products-volume
[r12]: https://commoncrawl.org/
[s23.1]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#231-outside-sources
[ev6]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md
[s23.2]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#232-evidence-in-this-repo-and-the-old-repo
[s18.1]: #181-decisions-the-maintainer-made
[s18.4]: #184-decisions-the-coordinator-took
[ev21]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/runner/py/x27.py
[s4.7]: finding-jobs.md#47-putting-the-right-jobs-first
[s5.6]: applying.md#56-the-documents
[s7.8]: browser-and-safety.md#78-risk-signals-and-pauses
[s10.3]: product-and-build.md#103-the-candidates-own-key-subscription-agent-and-workflow
[s10.1]: product-and-build.md#101-each-form-against-the-candidates-needs
[s5.7]: applying.md#57-settle-every-submit-by-reading
[s12.2]: browser-and-safety.md#122-the-screen-and-reliability
[s19.5]: product-and-build.md#195-the-ui
[s4.8]: finding-jobs.md#48-titles-and-job-types
[s4.9]: finding-jobs.md#49-the-job-search-mailbox
[s19.6]: product-and-build.md#196-export-and-import
[s13.3]: product-and-build.md#133-workspaces-in-v011
[afterthesubmit]: ../../out-of-scope/after-the-submit.md
[values-items]: ../../VALUES.md#what-we-stand-for
[hiddenresumetext]: ../../out-of-scope/hidden-resume-text.md
[s19.1]: product-and-build.md#191-rules-that-hold-under-any-architecture
[s19.4]: product-and-build.md#194-the-linkedin-module
[s7.9]: browser-and-safety.md#79-limits-learned-respected-and-shared
[x33]: product-and-build.md#134-casey-on-any-job-board-with-a-general-browser-loop
[R11.5]: ../../specs/11-applier.md#r11-5
[R11.7]: ../../specs/11-applier.md#r11-7
[R3.7]: ../../specs/03-llm.md#r3-7
[s5.5]: applying.md#55-ways-to-fill-the-form
[s8.5]: browser-and-safety.md#85-many-forms-at-once-in-1-profile
[x32]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-parallel-apply/README.md#x32-what-a-page-can-see-of-10-tabs-at-once
[s13.1]: product-and-build.md#131-casey-the-chat-agent
[s10.4]: product-and-build.md#104-when-the-computer-sleeps
[s11.1]: product-and-build.md#111-the-ui-stacks
[s19.2]: product-and-build.md#192-budgets-and-the-done-bar
[s11.3]: product-and-build.md#113-chrome-its-version-and-its-updates
[ar13]: browser-and-safety.md#ar13
[s12.5]: browser-and-safety.md#125-what-the-comparison-says-so-far
[s13.2]: product-and-build.md#132-the-phone-companion
[s-labels]: #labels
[s12.6]: browser-and-safety.md#126-which-profile-the-app-drives
[s11.6]: product-and-build.md#116-the-plans
[ev-x46]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-form-views-and-input/README.md#5-x46-which-model-finds-the-right-field-and-a-defect-in-x44s-screenshots
[s4.5]: finding-jobs.md#45-fresh-alive-and-stored-once
[ev43]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-09-duplicate-postings/README.md
[s4.2]: finding-jobs.md#42-employers-the-app-doesnt-know-yet
[s4.6]: finding-jobs.md#46-measuring-coverage
[ev24]: ../../../../finds-you-jobs/docs/internal/evidence/2026-09-25-scoring-bench
[n9]: #n9
[q-board-agent]: #21-open-questions
[q-registry]: #21-open-questions
[s4.1]: finding-jobs.md#41-where-a-posting-appears
[s6.2]: linkedin.md#62-the-referral-and-posts-flows
[r13]: https://modelcontextprotocol.io/specification
[r14]: https://agentskills.io/
[s14.2]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#142-the-arms
[sm9]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#9-every-visible-challenge-we-met
[sm2]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#2-the-methods
[s5.10]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/28ab337/coding-agent/docs/design/applying.md#510-who-applies-in-each-future
[sm11]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#11-next-experiments
[adr1]: ../../adr/0001-desktop-stack.md
[build-flow]: ../../agents/build-flow.md#the-flow-for-a-build-step
[spec06-q]: ../../specs/06-scoring.md#9-open-questions
[spec01-tree]: ../../specs/01-skeleton.md#51-the-tree
[biz]: product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011
[r2-19-readme]: ../../specs/02-store-and-runner.md#r2-19
[q-plan-names]: #21-open-questions
[test-6]: ../test.md#61-the-test-contract
[r7-25-readme]: ../../specs/07-tailoring.md#r7-25
[reg-atsboards]: https://github.com/7bshiup/ats-career-boards
[r12-17-readme]: ../../specs/12-linkedin-plugin.md#r12-17
[test-51]: ../test.md#51-when-the-gate-runs
[test-52]: ../test.md#52-what-the-gate-runs
[spec04]: ../../specs/04-onboarding.md
[spec05]: ../../specs/05-discovery.md
[spec07]: ../../specs/07-tailoring.md
