# Finds you jobs: the dream

This doc says what the maintainer wants Finds you jobs to become, and the order in which the versions get there. Version planning reads it. A normal build session does not.

The other docs each hold a different part:

- [`VALUES.md`][values] says why the app exists. It wins every conflict, this doc included.
- The design, in 7 files under [`docs/design/`][design], holds the evidence, the comparisons and every decision made. [Section 18][s18] is the decisions list.
- [`specs/`](../specs/README.md) holds each build step's requirements.
- [`spec.md`][spec] lists every task for now, with the event that makes each later task due. GitHub issues are the long-term home of tasks.

The version borders in this doc are soft. A wish can move to an earlier or a later version as the build learns. If this doc and [design section 18][s18] disagree on a version, [section 18][s18] is right, and this doc gets fixed.

## The dream

A job seeker today sends 50 to 5,000 applications before an offer, and 500 to 1,000 is typical. Industry, place and role move the number. Each one needs a tailored resume, a cover letter, an employer's form and a few strangers asked for a referral. Done by hand, that work is a second full-time job, with no pay and a hiring system built for the employer.

Finds you jobs does all of that work. The candidate sets the app up once and turns on autopilot. From then on, the candidate spends 0 seconds on applications. Every application is still targeted: the app picks the job for its fit, writes documents from the candidate's own facts, fills the employer's own form and asks people at the company for a referral.

The app is meant for the candidate only. It runs on the candidate's computer, with the candidate's own browser, LLM and accounts. No company's terms of service stop a feature. The app never helps in an interview, an assessment or the job itself.

## A week with the finished app

**Setup takes 1 sitting.** The candidate picks a language and a country, then connects an LLM: an API key, a Claude or Codex subscription, or a local model. The app reads the resume from a PDF, DOCX, ODT, RTF or Pages file and suggests job titles from it. The candidate sets places, salary, remote preference and job types. The app then asks once for the facts a resume lacks, such as a postal address, a tax ID or relatives at an employer. All of these are optional, though some employers' forms require them.

**Every relevant job appears within a day.** The app reads employer job boards, LinkedIn, Indeed, Glassdoor, Naukri, Seek, regional boards and job alert mails. It stores each job once, however many places post it. It scores each job from 0 to 100 and shows the reasons and the gaps, for example "88, Great fit".

**The documents write themselves, and stay true.** For each job worth applying to, the app writes a resume that orders the candidate's real facts for that posting, and a cover letter. If the posting leads with Kafka, the Kafka work leads the resume. A code check rejects any document with a fact the candidate never gave, and the app writes it again until it passes.

**Referral asks go out first.** The app finds 5 to 10 people at the company on LinkedIn and asks each for a referral: an invite, then a message. It waits up to 2 days for a reply, and applies at once when one lands.

**The form gets submitted.** The app opens the employer's own form in the candidate's Chrome, out of the candidate's way. It creates the Workday account, reads the email code from the job-search mailbox and fills all 5 pages. It attaches the documents and signs the attestation in the candidate's name. A soft bar such as "5+ years of Kafka?" gets the answer that keeps the candidate in the running. A fact an employer checks, such as a degree or work authorization, stays true. Up to 10 forms stay open while the candidate uses the same computer, and the app types into 1 at a time.

**Nothing is reported from a guess.** After each submit, the app reads the confirmation page and the receipt mail. The tracker says "sent" only when the site says so.

**The tracker keeps itself.** Mail from employers moves each application from Applied to Interviewing, Offer or Rejected. The candidate opens the app to see what went out, what came back and what needs a reply.

**Casey can do anything the UI can.** Casey is the chat agent in the app. The candidate types "find 20 backend roles in Bengaluru posted this week, score them, and apply to the top 5", and Casey does it. Casey states the cost before it spends. On a form open in the app, "fill this in" fills it.

**The phone triages away from the desk.** The candidate swipes jobs to keep or skip on the bus, offline. The desktop does the work when the swipes sync back.

**The candidate always knows the cost and the risk.** A usage screen shows every LLM call's cost. A risk view shows every warning a site gave, per site and account. When a site throttles, the app pauses only that site's work, and lifts the pause on its own when the wait ends.

**It stays calm.** No streaks and no pressure. Fewer than 5 notifications a day, each for something only the candidate can do.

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

**Who gets it.** The maintainer's beta testers only. A normal release pipeline builds and signs each release, and the maintainer sends testers the link. The code stays private through v0.1, and all of it goes public after v0.1 ([Q-TEST-BUILDS][q-test-builds], maintainer, 2026-11-04).

**What it does.** v0.1.0 holds the whole loop above, in 13 build steps, for candidates who bring their own LLM key. v0.1.1 adds step 14 and the items after the list:

1. A signed app opens, with the theme, the language picker and the update check.
2. Settings and queued work survive a crash. Export and import move all the data to another computer.
3. The candidate connects an LLM and sees every call's cost.
4. Onboarding imports the resume and suggests titles.
5. Scheduled scans fill the Discover screen, with each job stored once. LinkedIn is read signed out.
6. Every job has a score, its reasons and its gaps.
7. Saving a job writes a tailored resume and cover letter, exported to PDF.
8. The Applications screen tracks every application, with notes and history.
9. The app drives the candidate's installed Chrome and shows it inside the app.
10. The app reads the job-search mailbox after consent, through the provider's own sign-in or an app password, and moves each application's card to the right stage on the Applications screen from its mail. Stages are Saved, Seeking referral, Applied, Interviewing, Offer and Rejected.
11. Autopilot fills and submits real applications on every ATS family, accounts and email codes included.
12. LinkedIn job search, referral asks and contact sync, in 1 module inside the app.
13. Casey, with every UI action as a tool.
14. In v0.1.1, the phone companion, paired by QR on the same Wi-Fi or synced through our end to end encrypted relay.

v0.1.1 ships once v0.1.0 has 20 to 200 users. It adds a server we host, for candidates who prefer a managed version or want to try before they bring a key ([design section 19.8][s19.8]):

- Managed AI: we run the model. The user signs in with an email and a one-time code, gets 10 free applications, then pays a monthly plan whose tiers count applications. Students with a university email get a discount.
- Earned credits: 10 more applications for each friend who joins through the user's invite link and sends 10, from at most 5 friends, and 10 more, once, for feedback sent to us.
- Managed job search: our server scans career pages and the boards that need no sign-in. Shared jobs, opt-in, if 1 machine's scans prove too thin.
- Maybe the 1-click apply per job board, if [X33][x33] settles how to build it.
- LinkedIn only if v0.1.0's beta shows it is safe to ship to the public.
- Workspaces, up to 5 job searches.
- The MCP door, local only, for Claude Desktop, ChatGPT Desktop and Claude Code.

No fully managed web version is planned.

**Its limits.**

These limits are the scope of v0.1, and each one goes in a later version.

- It needs Google Chrome.
- It has 1 workspace, so 1 master resume. The sidebar keeps an empty place for v0.1.1's workspace switcher.
- The Submit autopilot switch ships off by default.
- The app keeps the computer awake only while work runs, and runs a missed scan once on wake. The scheduled wake of a sleeping computer comes in v0.3.
- It speaks 13 languages: ar, de, en, es, fr, hi, it, ja, nl, pl, pt, ru and zh.

**Done when.** Each step passes the done bar of [design section 19.2][s19.2], and every feature that touches a site has run on the real site, real submits included.

### v0.2: the public app

**Who gets it.** Everyone, and the code is public too. v0.2 replaces the old app, once a side-by-side table shows the new app at parity or better. The table compares reach per ATS family, dollars and minutes per application, score quality, size, speed and defects found per week.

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
- **A hosted version,** for candidates whose computer sleeps or who have none. It needs a real machine and a home-like IP per candidate, a way to hold the LinkedIn session on a server, and a price ([design section 10.2][s10.2]). Today's decision keeps the LinkedIn session on the device. A cloud or web app is undecided.
- **A server tier for finding jobs.** A second tier has a server of ours scrape the hard job boards. Scraping at full volume can make an ATS block the candidate's IP, and the server keeps that IP and the candidate's accounts out of the find phase. Applying stays on the candidate's machine, where fewer requests make a block less likely. The working names are "Local" and "Local+".
- **A privacy setting in every tier.** "Private" is the default: it sends nothing and uses no server of ours. "Standard" is opt-in: it sends anonymized logs and diagnostics, so the project can find issues and ship fixes ([`VALUES.md` item 7][values-items]). In the server tier, the app tells the candidate that everything except the scraped jobs stays private.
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
[s19.2]: design/product-and-build.md#192-budgets-and-the-done-bar
[s7.9]: design/browser-and-safety.md#79-limits-learned-respected-and-shared
[s20]: design/README.md#20-the-build-order
[spec]: spec.md
[values]: ../VALUES.md
[values-items]: ../VALUES.md#what-we-stand-for
[x33]: design/product-and-build.md#134-casey-on-any-job-board-with-a-general-browser-loop
[s19.8]: design/product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011
