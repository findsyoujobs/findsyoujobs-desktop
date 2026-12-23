# Finds you jobs: the dream

This doc says what the maintainer wants Finds you jobs to become, and the order in which the versions get there. Version planning reads it. A normal build session does not.

The other docs each hold a different part:

- [`VALUES.md`][values] says why the app exists. It wins every conflict, this doc included.
- The design, under [`docs/design/`][design], holds the comparisons and every decision made, and links the lab's evidence. [Section 18][s18] is the decisions list.
- [`specs/`](../specs/README.md) holds each build step's requirements.
- [`spec.md`][spec] lists later work that has no Linear issue yet, with the event that makes each row due. Linear holds every other task ([build flow][build-flow]).

The version borders in this doc are soft. A wish can move to an earlier or a later version as the build learns. If this doc and [design section 18][s18] disagree on a version, [section 18][s18] is right, and this doc gets fixed.

## The dream

A job seeker today sends 50 to 5,000 applications before an offer, and 500 to 1,000 is typical. Industry, place and role move the number. Each one needs a tailored resume, a cover letter, an employer's form and a few strangers asked for a referral. Done by hand, that work is a second full-time job, with no pay and a hiring system built for the employer.

Finds you jobs does all of that work. The candidate sets the app up once and turns on autopilot. From then on, the candidate spends 0 seconds on applications. Every application is still targeted: the app picks the job for its fit, writes documents from the candidate's own facts, fills the employer's own form and asks people at the company for a referral.

The app is meant for the candidate only. It runs on the candidate's computer, in a Chrome profile of the app's own, with the candidate's own accounts. No company's terms of service stop a feature. The app never helps in an interview, an assessment or the job itself.

## A week with the finished app

[Design section 2][s2] lists what the finished app does for the candidate, feature by feature, and [design section 18.1][s18.1] holds the decisions behind each feature.

## What we promise the candidate

Each promise protects the candidate, and each holds in every version.

- We never stop a candidate from breaking a company's terms of service.
- We never refuse a candidate service, and we never cite a company's rules or a corporate moral as our own reason.
- We never limit how many relevant jobs a candidate applies to.
- We never send the candidate's data anywhere the candidate didn't choose. The LinkedIn session stays on the device.
- We never put a tool's name on a file or a form. Every application looks as if the candidate applied by hand.
- We never hide text in a document, because ATS vendors detect it and flag the candidate ([`out-of-scope/hidden-resume-text.md`][hiddenresumetext]).

[`VALUES.md`][values] sets the only work the app declines. It gives no help after the submit: no interview help, no assessment help, no thank-you notes ([`out-of-scope/after-the-submit.md`][afterthesubmit]). It puts no false fact in a document.

## The road

Each version below lists what it adds. Every new version keeps every feature of the version before it. The 16 build steps of [design section 20][s20] run inside v0.1: 13 for v0.1.0 and 3 for v0.1.1.

### v0.1: the complete app, with private code

**What it is.** v0.1 is the complete app, kept lean. Every feature below works thoroughly on real sites, with real submits. Lean means few dependencies and no spare machinery, such as the plugin host that only a public v0.2 needs. The code stays private.

**Who gets it.** v0.1.0 goes to the maintainer's beta testers only. A normal release pipeline builds and signs each release, and the maintainer sends testers the link. v0.1.1 is the first public release ([design section 18.1][s18.1]). The code stays private through v0.1 ([Q-TEST-BUILDS][q-test-builds], maintainer, 2026-11-04).

**What it does.** v0.1.0 holds the whole loop, in build steps 1 to 13, for candidates who bring their own LLM key. v0.1.1 adds step 14, the phone companion, and the items below. [Design section 20][s20] lists what each step ends with.

v0.1.1 ships once v0.1.0 has 20 to 200 users. It adds a server we host, for candidates who prefer a managed version or want to try before they bring a key ([design section 19.8][s19.8]):

- Managed AI: we run the model. The user signs in with an email and a one-time code, gets 10 free applications, then pays a monthly plan whose tiers count applications. Students with a university email get a discount.
- Earned credits: 10 more applications for each friend who joins through the user's invite link and sends 10, from at most 5 friends, and 10 more, once, for feedback sent to us.
- Managed job search: our server scans career pages and the boards that need no sign-in. Shared jobs, opt-in, if 1 machine's scans prove too thin.
- Maybe the 1-click apply per job board, if [X33][x33] settles how to build it.
- LinkedIn only if v0.1.0's beta shows it is safe to ship to the public.
- Workspaces, up to 5 job searches.
- The MCP door, local only, for Claude Desktop, ChatGPT Desktop and Claude Code.

**Its limits.**

These limits are the scope of v0.1.0, and each one goes in a later version.

- It needs Google Chrome.
- It has 1 workspace, so 1 master resume. The sidebar keeps an empty place for v0.1.1's workspace switcher.
- The app keeps the computer awake only while work runs, and runs a missed scan once on wake. The scheduled wake of a sleeping computer comes in v0.3.
- It speaks 13 languages: ar, de, en, es, fr, hi, it, ja, nl, pl, pt, ru and zh.

**Done when.** Each step passes the done bar of [design section 19.2][s19.2], and every feature that touches a site has run on the real site, real submits included.

### v0.2: the public app

**Who gets it.** Everyone, and the code goes public. v0.2 replaces the old app, once a side-by-side table shows the new app at parity or better. The table compares reach per ATS family, dollars and minutes per application, score quality, size, speed and defects found per week.

**What it adds.**

- **The LinkedIn code moves out.** It becomes its own program in its own public repo, an opt-in download. The app's code goes public, in the old app's repo or a new one, with no LinkedIn code or name. A takedown notice can then reach only the LinkedIn program, and the app keeps working without it ([`spec.md`][spec] row B10).
- **Every Chromium browser.** Edge, Brave, Arc, Opera and Vivaldi join Chrome. The app uses the candidate's default browser, and asks for Chrome when the default isn't Chromium (B4, B5).
- **Voice input for Casey** (B7).
- **Shared limits, opt-in.** An install whose candidate opts in sends its limit observations, with no name, email, IP, employer or job, and each release ships default caps computed from all of them ([design section 7.9][s7.9], B18).
- **More LinkedIn jobs** through a cookieless Apify actor (B8).
- **Casey on any board**, unless it ships in v0.1.1. People already point general agents, such as OpenClaw and Hermes, at their signed-in boards and let them apply. Casey does the same on any board, with the app's tailored documents. 1 button per board, such as "Indeed auto-apply", starts the same run for every job above a set bar, with no scraping first. Every application lands in the tracker, settled by reading the site. The way to build it is open: code per board, a general browser loop, the candidate's own agent, or code first with the loop for the rest ([design section 13.4][s13.4], [Q-BOARD-AGENT][q-board-agent]). The test [X33][x33] decides it, and [X33][x33] needs the maintainer's go because it sends real applications (B17).

### v0.3: the candidate's own agents

**Agent skills, on the MCP door of v0.1.1.** The app offers its actions as MCP tools, so the candidate's agent can drive it: Claude Desktop, Claude Code, Codex or Cursor. MCP, the Model Context Protocol, is the open standard that lets an agent call a program's tools. A candidate's own workflow, written as an agent skill, calls the same tools. Every door goes through 1 dispatcher, which enforces the candidate's autopilot settings (B15, B16).

**Shared appliers.** An applier is code that fills 1 employer's form with no model call. If 1 candidate's app applies to a form at an employer, the next candidate's app should already hold the applier for that form. Each app sends its fill logs to a server of ours, anonymized and opt-in. The project writes appliers from those logs, and every app downloads them. The candidate's LLM never writes that code. A form with an applier costs about $0 of model use. This work needs a server, an opt-in per log, and an anonymizer with a test that proves it strips the candidate's answers, files and identity (B13). A candidate who stays out loses nothing: the app fills the form with the LLM, as in v0.2.

**The scheduled wake.** A setting asks once for the admin password, and the app then wakes the computer for scheduled scans. It ships after a test with a closed laptop lid (B1, B2).

## Wishes with no version yet

- **Casey's accessories per chat.** Each chat's Casey wears the workspace's color and its own accessory, drawn from the chat's first ask, such as a magnifier for a search. The maintainer suggests v0.3.
- **A hosted version,** for candidates whose computer sleeps or who have none. It needs a real machine and a home-like IP per candidate, a way to hold the LinkedIn session on a server, and a price ([design section 10.2][s10.2]). Today's decision keeps the LinkedIn session on the device. No fully managed web version is planned ([design section 18.1][s18.1]).
- **A privacy setting.** "Private" is the default: it sends nothing and uses no server of ours. "Standard" is opt-in: it sends anonymized logs and diagnostics, so the project can find issues and ship fixes ([`VALUES.md` item 7][values-items]).
- **LinkedIn over a VPN,** tested when the maintainer asks (B12).

<!-- link targets -->
[afterthesubmit]: ../out-of-scope/after-the-submit.md
[design]: design/README.md
[hiddenresumetext]: ../out-of-scope/hidden-resume-text.md
[q-board-agent]: design/README.md#21-open-questions
[q-test-builds]: design/product-and-build.md#194-the-linkedin-module
[s10.2]: design/product-and-build.md#102-what-a-hosted-version-would-need
[s13.4]: design/product-and-build.md#134-casey-on-any-job-board-with-a-general-browser-loop
[s18]: design/README.md#18-decisions-made
[s18.1]: design/README.md#181-decisions-the-maintainer-made
[s2]: design/README.md#2-what-the-candidate-needs
[build-flow]: ../agents/build-flow.md
[s19.2]: design/product-and-build.md#192-budgets-and-the-done-bar
[s7.9]: design/browser-and-safety.md#79-limits-learned-respected-and-shared
[s20]: design/README.md#20-the-build-order
[spec]: spec.md
[values]: ../VALUES.md
[values-items]: ../VALUES.md#what-we-stand-for
[x33]: design/product-and-build.md#134-casey-on-any-job-board-with-a-general-browser-loop
[s19.8]: design/product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011
