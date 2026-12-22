# Finds you jobs: the browser, the screen and the candidate's safety

This file holds sections [7][s7], [8][s8], [12][s12] of the design. Read [the hub][hub] first: it holds the labels, the decisions, the open areas and the terms. The section numbers are the same in every file.

## 7. Keeping the candidate safe

**The need ([N6][n6]).** The candidate's LinkedIn account is often their whole professional network, and their email and ATS accounts hold every application. The app must run 1,000 applications and cost the candidate none of these accounts. Many people already let a general agent drive their browser, and those agents expose the candidate in ways an app built for 1 job can avoid (sections [7.6][s7.6] and [7.7][s7.7]).

### 7.1 How a site tells a person from a program

Each kind of site responds to a program in its own way:

- A job board shows a block page. The candidate sees it at once, and it costs 1 retry.
- An ATS can accept an application and then drop it with no message. The candidate thinks they applied, and they didn't. Nobody sees this case.
- LinkedIn can end a session at once, or restrict the account hours or days later.

A site reads 6 layers of evidence:

| Layer | What the site reads | Where | What exposes a program |
|---|---|---|---|
| A1 Network | The TLS handshake (its hash is JA4 [[E6]][ev6]) and the HTTP/2 settings | The web firewall, before any page loads | Over 86% of bots that claim to be Chrome or Firefox are HTTP libraries whose TLS handshake gives them away [[50]][r50]. Electron and Qt also differ from Chrome ([L3][l3]) |
| A2 Headers | The user agent, the client-hint brands, the header order | The web firewall | `HeadlessChrome`, or "Chromium" brands under a "Chrome" user agent |
| A3 Page values | About 100 values a page script reads: `navigator.webdriver`, plugins, the graphics chip, screen and window sizes | Page scripts | A software renderer, an 800x600 screen |
| A4 Control channel | Side effects of the automation protocol | Page scripts | The Chrome DevTools Protocol (CDP) is how programs drive Chrome. Its `Runtime.enable` command changes how the console serializes objects, and a page can catch that [[E6]][ev6] |
| B Behaviour | The input stream, and the order and pace of requests | Page scripts, server logs | No raw pointer-move and wheel streams, which a physical device produces [[47]][r47] |
| C Place | The IP's type and history, and whether it agrees with the clock and the language | Firewall and server | A hosting network, or an IP in Frankfurt with a clock set to India [[51]][r51] [[52]][r52] |

2 results from the research shape the rest. Sites that fingerprint catch crawlers "better and faster" than other techniques, and only 29.5% of them caught a crawler that changed 1 value [[48]][r48] [[49]][r49]. Values that contradict each other expose an altered browser [[45]][r45], and fingerprints across the network, HTTP and browser layers told every tested web agent apart from people [[46]][r46].

The site decides at 4 moments:

| Moment | Who decides | What the candidate sees if it fails |
|---|---|---|
| First load | A web firewall: Cloudflare, Akamai, DataDome, HUMAN or AWS WAF | A block page or a challenge |
| In the page | A score script: reCAPTCHA, Turnstile, HUMAN | Nothing. The site reads the score at the next action |
| At the action: a submit, a sign-in, an invite | The site's server | A silent drop, or "something went wrong" |
| Over days | LinkedIn's models of request paths and timing | A restriction, hours to days later |

The site decides a first load from A1, A2 and C in milliseconds, before any script runs ([L3][l3]). The site uses the A3 and A4 values at the later moments.

The common belief is that headless Chrome, Playwright and stealth patches are where a program gets caught ([AS18][as18], [AS19][as19], [AS21][as21]). The lab found each one true in a narrower way than believed. Sites caught headless for 3 fixable defects ([L5][l5]) and Playwright for 1 command ([L2][l2]), and a partial disguise scored worse than none ([L6][l6]).

**Real Chrome on the candidate's own machine and home IP sends real values for A1 to A3 and C,** because nothing in them is faked. So the open layers are A4, which is what driving adds, and B, which is the input stream. The lab's CDP client never sends `Runtime.enable` and passes the CDP check ([L2][l2]).

Its human-shaped input passed 1 detector's login test after the lab fitted it to measurements of the maintainer's own hand ([L12][l12]). That 1 detector is the limit of the evidence.

### 7.2 What other tools ship at each layer

Each layer has at least 1 shipped approach, and the table gives the evidence on each [[E5]][ev5] [[E6]][ev6]. The maintainer's rule is that the app gives up no defence:

| Layer | Approach | Who ships it | What the evidence says |
|---|---|---|---|
| A1 | A real browser's network stack | Every browser tool | Matches by construction |
| A1 | Chrome's handshake copied in an HTTP client | `curl_cffi`, `wreq` | Passed every first load measured, on discovery pages only ([L4][l4]) |
| A3 | Real Chrome on real hardware | This app, OpenClaw [[61]][r61], Claude in Chrome | Matched a person's Chrome ([L1][l1]) |
| A3 | Values patched in C++ inside a browser fork | browser-use Cloud, Camoufox, CloakBrowser | Fits a hosted machine. On the candidate's machine, real Chrome already has real values |
| A3 | Values overridden in JavaScript | Stealth plugins | A partial disguise got a challenge ([L6][l6]) |
| A4 | Never send `Runtime.enable`, read in an isolated world | Patchright, nodriver, the lab's client | Passes the CDP check ([L2][l2]) |
| A4 | An extension calling `chrome.debugger` | Claude in Chrome, Comet | Chrome shows a debugging bar on every tab. Human-shaped input passed the login test 2 of 2 ([X21][x21] [[E11]][ev11]) |
| A4 | An extension with content scripts only | Simplify, most job extensions | Its reads left no trace that a test page found. Its clicks are marked untrusted, and the login test flagged them ([X21b][x21b] [[E12]][ev12]) |
| A4 | OS input and the accessibility tree, with no window brought forward | Cua Driver [[63]][r63], which still uses CDP for browser tabs, and Codex computer use [[64]][r64] | Clicks arrive in a background Chrome on macOS ([X4p][x4p]) |
| B | Input generated from human data | The old app, ghost-cursor | Passed after taking the hand's numbers ([L12][l12]) |
| B | Navigate as a person: click from lists, go back | The old app's design | The lab browsed LinkedIn with no wall ([X6][x6], [X15][x15] to [X20][x20]) |
| C | The candidate's own home IP | Every local tool | Every local architecture has it |
| C | A residential proxy per account | Hosted tools | Can route the candidate through a stranger's hacked device [[52]][r52] |
| Captcha | A solver service, $0.10 to $10 per 1,000, and $5 to $10 for reCAPTCHA v3 and Turnstile | Scrapers | The candidate's own key ([spec 11 R11.20][R11.20]) |
| Identity | Declare the agent with signatures | Browserbase, ChatGPT agent [[60]][r60] | Cloudflare lets a site act on signed agents as a group |

Sites already block agents by name. Amazon blocked Meta's Muse agent in September 2026, and it also blocked ChatGPT's shopping agent. Cloudflare added an "Agent" block switch on every plan in July 2026 (Fact (press) [[E5]][ev5]).

### 7.3 LinkedIn's extension scan

An extension runs inside Chrome, so it seemed invisible to the sites it works on ([AS22][as22]). LinkedIn's own feed script tests that belief. It asks Chrome for a file inside each extension on a list, and if the file loads, the extension is installed.

The press counted 6,236 IDs [[27]][r27]. In September 2026, a judge dismissed 2 lawsuits over the scan because the users had not shown standing, and let them amend their complaints [[28]][r28].

The lab read the list (Fact (lab), [X21p][x21p] [[E11]][ev11]). 1 script holds 4,934 IDs, and 1 feed load probed 298 to 417 of them in 45 s. 16 of the 22 job-tool extensions in the census are on it, Simplify included, and Claude in Chrome isn't. So [X21p][x21p] overturns [AS22][as22] for extensions installed from the store.

Chrome rewrites every probe address to `chrome-extension://invalid/` before the probe leaves the page. So the lab could read the list, and it could never read the result for its own extension.

Chrome's rules set 2 limits on the scan. A page can load an extension's file only if the extension lists it as web-accessible [[21]][r21]. An extension loaded unpacked, with no key, gets an ID made from its folder path [[23]][r23]. So if each candidate loads the extension from a new folder, it has an ID that no list holds (Hypothesis for LinkedIn, Fact for Chrome).

### 7.4 What LinkedIn did to engines other than Chrome

An engine inside the app would leave the screen alone and need no Chrome, if it could hold the LinkedIn session ([AS20][as20]). The lab gave each engine a copy of its Chrome session. LinkedIn ended the session when Electron ([E1][arm-e1]) or WKWebView ([E2][arm-e2]) presented it ([L7][l7]).

[E2][arm-e2] (Fact (lab), raw output in `~/.findsyoujobs-lab/out/x6/E2/`):

- `10:29:51Z`: the feed loaded signed in, title "Feed | LinkedIn" (figure f14).
- `10:30:01Z`: the next page was LinkedIn's signed-out home (figure f15).
- `10:30:14Z`: plain Chrome on the profile the copy came from was signed out too. `/feed/` redirected to `/uas/login`, and `/in/me/` answered HTTP 999, LinkedIn's refusal code.

![E2 signed in](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/figures/f14-linkedin-e2-feed-signed-in.png)

*Figure f14. [E2][arm-e2]'s feed, signed in on the test account, 10:29:51 UTC. Names and faces are blacked out.*

![E2 signed out](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/figures/f15-linkedin-e2-signed-out.png)

*Figure f15. [E2][arm-e2]'s next page, 10 s later: LinkedIn's signed-out home. The "Sign in as" box with the test account's name is blacked out.*

[E1][arm-e1] showed the same pattern: the feed loaded signed in at 18:35:02, and the signed-out home appeared at 18:35:15. Copies in Chrome and Chromium ([R4][arm-r4], [R6][arm-r6]) kept working.

So [L7][l7] overturns [AS20][as20]. The result has 2 readings. In the first, LinkedIn ends a session in an engine that doesn't present as Chrome.

In the second, LinkedIn ends a session that moves to a client with a different TLS handshake within seconds. Both readings make the same prediction for every test so far, and both rule out an engine inside the app ([AR9][ar9]).

### 7.5 The terms and the law

- **The contract (Fact).** LinkedIn's User Agreement section 8.2 bans software "to scrape or copy the Services, including profiles" [[36]][r36]. Its "develop, support or use" wording covers the maintainer as well as the candidate.
- **The law (Hypothesis, not legal advice).** *hiQ v. LinkedIn* (9th Cir. 2022) affirmed a preliminary injunction that kept LinkedIn from blocking hiQ's reads of public profiles, because hiQ "raised a serious question" whether the US Computer Fraud and Abuse Act's "without authorization" applies where no sign-in is required [[37]][r37]. An earlier version said the court "held that reading public pages isn't unauthorized access", which overstates a ruling on a preliminary injunction. *Facebook v. Power Ventures* (9th Cir. 2016) found a tool liable after a cease-and-desist letter revoked its access [[38]][r38]. In August 2026 the 9th Circuit vacated Amazon's injunction against Perplexity's Comet browser, a tool acting on the user's instructions on the user's machine [[39]][r39]. India's DPDP Act section 3(c) excludes personal or domestic processing [[67]][r67]. GDPR's household exemption likely covers a private list kept for the candidate's own job search [[E27]][ev27].
- **Who LinkedIn sues.** Every lawsuit the project found targets a scraper: Mantheos (2022) [[40]][r40], Proxycurl (2025), sued over "data scraping and fake accounts" [[41]][r41], and ProAPIs (2026), barred "from scraping LinkedIn data and selling it" [[42]][r42]. Against tools that act through a customer's real account, LinkedIn removes company pages and restricts customers 1 at a time. LinkedIn removed the outreach vendor HeyReach's page, and HeyReach reports 50,406,739 connection requests across its users from that day, 2026-03-25, to 2026-08-07 (Fact (vendor) [[43]][r43]).
- **What follows (Hypothesis).** The app runs no fake accounts and sells no data. The remaining risks are a restriction on the candidate's own account, and a cease-and-desist letter to the maintainer. So no repo holds captured LinkedIn pages, recorded LinkedIn responses or LinkedIn's logo.

**How outreach vendors keep running.** They hold each customer's session on 1 fixed IP per account, under about 100 invites a week. 2 vendors report that LinkedIn restricted 23% and 40% of accounts on such tools, and neither published data [[E9]][ev9-6.1].

These things still expose them: neighbouring datacenter IPs, 1 fingerprint across many accounts, and the same timing across many agents. A builder with 150 users wrote: "Pattern recognition algorithms fire when more agents browse the same way" (Fact (user report) [[E9]][ev9-4.4]).

### 7.6 What a general browser agent exposes

A ready-made agent seemed able to do the whole job in the candidate's own browser ([AS30][as30]). The census of 100 job tools found 46 that submit for the candidate, 31 of them from the vendor's servers [[E8]][ev8]. The rest, and the general agents such as Claude in Chrome, Comet and ChatGPT agent, act in a browser the candidate gives them.

[X12][x12] ran 3 of them on real forms [[E10]][ev10]. Each exposes the candidate in a different way:

| Exposure | Where the lab saw it |
|---|---|
| The agent works in the candidate's daily Chrome profile, so one bad step hits the account the candidate uses every day | Claude in Chrome in Profile 1 ([X12][x12]) |
| The agent takes the screen while it works | Claude in Chrome's tabs came to the front ([X12][x12]) |
| The agent can't attach a local file, so the candidate must attach it | The lab attached every resume by a real click ([X12][x12]) |
| An extension can be on LinkedIn's scan list | 16 of 22 job-tool extensions are on it ([X21p][x21p]) |
| A `chrome.debugger` extension shows a bar on every tab | [X21][x21] |
| A hosted agent submits from a datacenter IP, which Greenhouse scores as high risk | [[44]][r44] |
| The agent reads page text as possible instructions. Pop-ups cut task success by 47% in 1 study, and simple injected text partly succeeded in up to 86% of cases in another [[54]][r54] [[55]][r55] | Not measured here |
| The agent keeps no record of what it sent where, so a retry can send twice | LangHire's issue 89 [[E5]][ev5-browseragentsmd8the8au] |
| The agent's model decides each submit, on the candidate's subscription, with no job memory | [X12][x12] |

### 7.7 What an app built for this job adds

Each item below answers 1 row of [section 7.6][s7.6], and each is a Requirement candidate for its build step. Items 1 and 3 differ by architecture, which is Open ([section 12][s12]):

1. **A bad step never touches the candidate's daily tabs.** Under [AR1][ar1] and [AR2][ar2], the app works in its own Chrome profile on the same Chrome, machine and IP. Under [AR3][ar3] to [AR8][ar8], it works in the daily profile, and the guards of [section 8.4][s8.4] stand between a run and the candidate's own clicks.
2. **A driver with no automation tells it can avoid.** No `Runtime.enable`, isolated-world reads, human-shaped input, no automation flags ([L1][l1], [L2][l2], [L12][l12]).
3. **No extension LinkedIn can list.** [AR1][ar1] to [AR3][ar3], [AR7][ar7] and [AR8][ar8] need no extension. Under [AR4][ar4] to [AR6][ar6], an extension loaded from a new folder per candidate gets an ID no list holds ([section 7.3][s7.3], Hypothesis for LinkedIn).
4. **The candidate's own home IP,** never a proxy, and a warning when the app finds a VPN or hosting exit ([section 11.4][s11.4]).
5. **An account budget.** The app turns LinkedIn's limits ([section 6.1][s6.1]) into caps in code, and pauses on any throttle signal ([spec 12][spec12]). How it spends the budget across jobs is Open ([section 6.1][s6.1]).
6. **Settle by reading.** Every irreversible action has 3 outcomes and never runs twice ([section 5.7][s5.7]).
7. **Page text is data.** A posting never becomes an instruction to the agent (career-ops' rule, [section 4.7][s4.7]).
8. **A record of everything.** The app keeps every submitted form with its answers, and every send with its state (sections [5.7][s5.7] and [6.5][s6.5]).
9. **The screen left alone** ([section 8][s8]).

### 7.8 Risk signals and pauses

**The rule (Decision, maintainer, [Q-RISK-SIGNALS][q-risk-signals]).** The app recognizes each risk signal itself. A signal pauses only the site and the kind of work it touches. Every pause has an end, and the app lifts it on its own when that end comes. Before sends resume, the app makes 1 read on the site. If the read is clean, work resumes. If it shows the signal again, the wait starts again at double the length.

| Signal | Example | What pauses | When the pause ends (default) |
|---|---|---|---|
| A throttle answer | HTTP 429, or LinkedIn's HTTP 999 | All work on that site | The time in the site's `Retry-After` header, else 1 hour, doubled on each repeat up to 24 hours |
| A limit message | LinkedIn's weekly invite limit | That kind of send only | The time the site names, else 7 days |
| An activity or restriction screen | LinkedIn's "unusual activity" screen, or an invitation restriction | Every operation on the account ([section 19.4][s19.4]) | The time the site names, else 7 days, LinkedIn's "typically lasts one week" ([section 6.1][s6.1]). A repeat within 30 days doubles it, up to 30 days |
| A challenge the app can't clear | A captcha that stays after the click | Sends on that site | 1 hour, doubled on each repeat up to 24 hours |
| A sign-out or an identity check | The site asks for a sign-in or a code the mailbox doesn't hold | All work on that site | When the app reads the session as working again. The app notifies the candidate once, because only the candidate can sign in |

**What counts as a signal (Requirement, maintainer, 2026-11-18).** Each row above is an answer the app can name for sure: a status code such as HTTP 429 or 999, or a screen the site draws in words. A slow answer is never a signal. Latency varies with the network and the page, so a pause on latency would stop work for no cause.

The lengths are defaults for the specs of steps 11 and 12 to settle (Requirement). Work on every other site keeps running ([N6][n6]).

**A pause never ends before the site's own time (Requirement).** An earlier version of this table ended a restriction screen's pause after 24 hours. LinkedIn says an invitation restriction "typically lasts one week", so sends resumed about 6 days before LinkedIn's own end. LinkedIn also says "Repeated suspensions may result in permanent restriction" ([section 6.1][s6.1]). So each pause now lasts at least as long as the site states.

**Sends resume at lower caps (Requirement).** When a pause ends, sends on that site resume below their cap and climb back, by the candidate's risk setting ([section 7.9][s7.9]). In the default position, Safest, they resume at 80% of the count that drew the signal, never more than 20% below it (maintainer, 2026-11-26). The rate that drew the signal is the rate most likely to draw it again. [R12.7][R12.7] holds the same pause rules for LinkedIn. Reads, such as the session check and the Sent list, resume at once. A restriction the site states as permanent has no end to wait for, so the app stops that kind of work on that account and says so.

**A LinkedIn checkpoint asks the candidate once (Decision, maintainer, 2026-11-26).** A checkpoint is LinkedIn's security page (an address under `/checkpoint/`) that asks the account holder to prove who they are, by a code sent to their email or phone or by a puzzle, before the session works again. Once it is passed and the session check reads the session as working, the app shows 1 prompt: "LinkedIn asked you to verify your account. Continue sending on LinkedIn?" with Continue and Not now. Sends resume on Continue, as [R12.7][R12.7] requires. This replaces the typed acknowledgement of 2026-11-03: a plain confirm, nothing more elaborate.

**The candidate sees every signal (Decision, maintainer).** A risk view, inside the Analytics tab (maintainer, 2026-11-18), lists each site and account with its signals, newest first. Each row names the signal, the time, the work it touched, the proof (the answer code, or a screenshot of the screen the site showed), the pause it caused and the time the pause ends. Signals the app cleared itself, such as Cloudflare's box, are listed too, with a count per site per week, so the candidate sees a site's trend before it pauses anything. A new pause shows a line in the status bar. Only a sign-out notifies the candidate, because only the candidate can act on it ([N11][n11]). A signal the app clears itself, such as Cloudflare's box, never pauses ([section 18][s18]).

### 7.9 Limits learned, respected and shared

**The goal (Requirement, maintainer, 2026-11-03).** The app stays inside each site's limits instead of finding them by breaking them. Most sites publish no limit. Greenhouse names no count, rate or window ([section 5.1][s5.1]), and LinkedIn publishes only a few ([section 6.1][s6.1]). So the app learns each limit from what the site answers, and keeps under it.

**What counts as an observation.** Each risk signal of [section 7.8][s7.8] is 1 observation of a limit, recorded with what led up to it. The record holds these fields:

- The site, and the kind of work: a page read, a search, a submit, an invite or a message.
- The count of that work in the last hour, day and week before the signal, from the app's own operation rows.
- The signal itself, and how long it lasted.
- The country and region of the candidate's IP, from the app's own lookup, never the IP itself.
- The app's version and the account's tier, such as LinkedIn's free or Premium.

**How the app uses its own observations (v0.1).** Every site and kind of work has a cap per hour, day and week. The cap starts at a default from this project's lab and from the sites' own pages. When a signal arrives, the cap for that site and kind drops to 80% of the count that drew it, for that install. A clean month raises it back by 10% a month, never above the default. The risk view shows each cap and where it came from ([section 7.8][s7.8]).

**How installs share them (v0.2, opt-in).** An install whose candidate opts in sends its observations to a server of ours, with no name, email, IP, employer or job in them. The project computes each site's new default cap from all observations: the 10th percentile of the counts that drew a signal, so 90% of observed limits sit above it. The default is computed per country where at least 30 observations exist, and globally otherwise. The next release ships the new defaults. [`VALUES.md` item 7][values-items] makes this opt-in: nothing leaves the machine unless the candidate turns it on.

**What this design assumes (Hypothesis).**

- A site's limit is about the same for every candidate in a country. A site may instead set limits per account age or per IP history, and then the shared default is only a starting point. The per-install cap still adapts.
- A signal marks a limit. A signal can also come from a site's bad day, so the app needs 2 signals at about the same count before a shared default moves.
- Shared caps help a candidate more than they cost. A cap set too low slows every candidate, so the default never falls below the count at which 90% of installs saw no signal.

**Why caps and not only pauses.** A pause reacts after the site has seen the excess. A cap keeps the app under the count that drew a signal for others. Both exist: the cap prevents, and the pause of [section 7.8][s7.8] recovers.

**How the pause and the cap combine (Decision, maintainer, 2026-11-04).** 3 numbers act on 1 site and 1 kind of work, such as LinkedIn invites:

- The **default cap**, D, ships with the app.
- The **learned cap**, C, is this install's ceiling. It starts at D.
- The **sending rate**, the number the app may send in the current window. It equals C, except in the days after a pause.

**The risk setting.** A setting with 3 positions decides how far the app backs off after a signal at count N in a window. Safest is the default. The candidate can change it in Settings at any time, and the risk view names the position each cap came from.

| Position | C after the signal | The pause | The sending rate after the pause |
|---|---|---|---|
| Safest (default) | 80% of N | The site's own time, else the default of [section 7.8][s7.8], doubled on a repeat | Starts at C at once |
| Moderate | 90% of N | As Safest | Starts at C at once |
| Most aggressive | N | The site's own time, else the default of [section 7.8][s7.8], with no doubling | Starts at C at once |

In every position, C drops only if the new value is lower than C, and each clean month raises C by 10% of itself, never above D. No position ends a pause before the site's own time. No default position backs off more than 20% below N (maintainer, 2026-11-26). The candidate can set a lower cap in Settings.

An example with LinkedIn invites and a default of 100 a week: a restriction screen arrives after the 90th invite of a week, and LinkedIn names no end, so the pause is 7 days, LinkedIn's "typically lasts one week".

- **Safest.** C drops to 72, and invites resume at 72 a week. After 1 clean month C is 79, after 2 it is 87, and it reaches 100 after 4.
- **Moderate.** C drops to 81, and invites resume at 81 a week.
- **Most aggressive.** C stays at 90, and invites resume at 90 a week.

The maintainer set the 3 positions on 2026-11-04 and capped every default's back-off at 20% below N on 2026-11-26. An earlier draft resumed Safest at half of C, which is 40% of N, and Moderate at 70% of N, so both sent far below the count that drew the signal. 1 detail is the agent's reading, for step 2's grilling: the monthly 10% rise applies in all 3 positions.

## 8. Leaving the candidate's screen alone

**The need ([N7][n7]).** The app works while the candidate uses the same computer. An interruption costs more than its seconds: interrupted people work faster and with more stress [[53]][r53]. A window that comes to the front 500 times is a defect, even if every application goes through.

### 8.1 What the candidate sees

Only 3 kinds of setup leave the screen alone: the app's own Chrome off screen or headless ([AR1][ar1]), an engine hidden inside the app ([AR9][ar9]), and a cloud browser ([AR11][ar11]). Every setup that works in the candidate's own Chrome ([AR3][ar3] to [AR8][ar8]) works in the candidate's own windows. There, the candidate's own click can reach the run.

[X26][x26] measured [AR1][ar1] off screen on 4 real submits. Finder stayed in front for every fill, and Chrome came in front only for about 1 s at each of its 2 launches [[E15]][ev15]. So the app starts Chrome once, before the candidate's work begins, or starts it hidden (Hypothesis: `open -g`, not measured). On macOS 14 and later the system decides each activation request, so an app can't force focus [[26]][r26].

Some steps need the candidate, such as a visible captcha or a review before submit. For those, the app sends 1 notification and comes forward only on the candidate's click.

A live view shows the agent at work inside the app's own window. A prototype streamed it at 93 frames a second with the page still off screen, and the page kept its `visible` state ([[E6] section 7.4][ev6-7.4]).

### 8.2 Keeping hidden work at full speed

Chrome slows pages the candidate can't see. A covered page runs at about 1 frame a second, and after 5 minutes hidden, Chrome checks a page's chained timers only once a minute [[20]][r20]. Without a fix, every application in progress would stall.

| Setup | Under a full-screen cover | Under the screen lock, 11 min |
|---|---|---|
| [R2f][arm-r2f]: off screen, with `--disable-backgrounding-occluded-windows` | 60 frames a second | Full speed, display on and asleep |
| [R1fe][arm-r1fe]: a normal window, each tab with `Emulation.setFocusEmulationEnabled` | Not run | Full speed, display on and asleep |
| [R3x][arm-r3x]: headless | Not run | Full speed, then timers about once a minute once the display slept |
| [R1][arm-r1], [R2][arm-r2]: a normal window, off screen without the flag | 3.6 and 3.1 frames a second | Different results in 2 runs ([section 15.10][s15.10]) |

The table above comes from [X5][x5] (Fact (lab) [[E17]][ev17]). 1 CDP command, `Emulation.setFocusEmulationEnabled`, keeps 1 background tab at 60 frames a second in stock Chrome 156, where the same tab without it draws 0 ([X25][x25]):

| 1 background tab, stock Chrome 156 | Visibility | `hasFocus()` | Frames a second | Timer runs a second |
|---|---|---|---|---|
| Plain | hidden | false | 0 | 1.3 |
| With focus emulation | visible | true | 60.3 | 90.7 |
| Focus emulation turned off again | hidden | false | 0 | 1.3 |

A tab in a minimized window measured 60.7 frames a second under focus emulation, and 0 without it ([X25b][x25b]). A minimized window still shows in the Dock.

### 8.3 BrowserOS, the setup that showed it can be done

BrowserOS neo was the first setup that submitted real forms while the person at the Mac kept using it. It submitted Composio on Ashby and Fam on Lever, in tabs that never came to the screen ([X12][x12] round 2, [X24][x24]). That result suggested that a free screen needs a browser fork ([AS28][as28]).

Taking BrowserOS apart tests the suggestion. BrowserOS is an AGPL-3.0 Chromium fork [[62]][r62], version 0.51.1.2 on Chromium 155:

| Part | What it does |
|---|---|
| The browser | A Chromium fork with 425 patch files, most of them UI. It opens CDP on `127.0.0.1:9110`. 396 MB on disk |
| The server | A 24 MB Rust program that holds 1 CDP connection and serves agent tools: `snapshot`, `act`, `upload`, `run`, `screenshot`, `request_human_help`. Every call goes to an audit log with a replay view |
| The MCP door | Port 9010. An outside LLM such as Claude Code calls the tools. BrowserOS has no agent of its own |

4 mechanisms leave the screen and the cursor alone:

1. The agent's tabs are background tabs in the user's own window, opened by a CDP command the fork adds.
2. Input goes into the page through CDP's `Input` commands, never through the OS, so the cursor and the keyboard focus don't move. Chrome marks these events trusted.
3. The fork turns on focus emulation for each tab the agent opened, and for no tab the user opened.
4. A patch stops a driven tab from raising its window, and opens its pop-ups in the background. Stock Chrome has no such switch.

Mechanisms 1 to 3 work in stock Chrome. Mechanism 4 needs the fork. In stock Chrome 156, any new tab opened from a CDP click brought Chrome in front of Finder, a Cmd-click included ([X25b][x25b], [X25c][x25c]). [X25d][x25d] then measured 10 ways to follow a link from a background tab [[E14]][ev14]:

- **4 took the screen:** a CDP click on a `target=_blank` link, a `window.open` button, and the same link click in a minimized and in an off-screen window.
- **6 left it alone:** `Page.navigate` in the same tab, `Target.createTarget` in the background or in a new off-screen window, a click after removing `target=` from a link or a form, and `window.open` replaced by a load in the same tab.
- **The target site reads each differently.** A CDP load sends no `Referer` and `Sec-Fetch-Site: none`, as a typed address does. A click after removing `target=` sends the same 4 headers as a real click, at the cost of 1 attribute change a page can observe.

So stock Chrome gets 3 of the 4 mechanisms, and [AS28][as28] narrows to 1 case: a tab opened by a page action. On stock Chrome, 3 options cover that case. The app can open no tab from a page action, and the referral flow then keeps its search attribution with a plain click in the same tab and Back ([X15][x15]). It can remove `target=` before the click, which sends a real click's headers at the cost of 1 attribute change a page can observe. It can open the address itself with `Target.createTarget`, which sends no `Referer`. The 4th option is a fork with mechanism 4, B1 or B2 below.

**Lean.** No tab from a page action 50%, remove `target=` 30%, `Target.createTarget` 15%, a fork 5%.

**What a site can still read on BrowserOS** (Fact (lab)). Its client hints say "Chromium 155" with no "Google Chrome", 1 release behind stable Chrome. Its server sends `Runtime.enable` on every page it attaches to. Its clicks are plain CDP clicks with 1 mouse move.

**3 ways to get the same result:**

| Way | What it is | For | Against |
|---|---|---|---|
| B1. Ship BrowserOS | The app installs BrowserOS and drives its CDP port or its tools | AGPL-3.0 matches the app's licence. 2 real submits | 396 MB. A brand and version that differ from the 67% of desktop users on Chrome [[25]][r25]. The candidate signs in again in a second browser |
| B2. Drive the candidate's BrowserOS | The candidate installs it, and the app calls its MCP door | Nothing to ship | Another company's product on the path of every submit. The app can't change its input or its attach sequence |
| B3. The same mechanisms in stock Chrome | The app's own client opens background tabs and sends focus emulation to each | 1 CDP command gives full speed ([X25][x25]). The app's own input and no-`Runtime.enable` rule stay | No fork means no mechanism 4, so the app opens no tab from a page action ([X25d][x25d]) |

**Lean.** B3 80%, B1 10%, B2 10%.

Under AGPL, and with notices, the app may take these parts of BrowserOS's code: the tab group per agent session, the audit log and replay, the accessibility snapshot with a reference per control, and the request for human help.

### 8.4 When the candidate touches a run

A web agent acts on its last read of the page. If the page changes between the read and the action, the agent acts on old information. A candidate's own click in the agent's tab is a change of that kind. It can happen only where the run works in a window the candidate also uses: [AR3][ar3] to [AR8][ar8], and [AR1][ar1] when the candidate opens the live view's window.

**[X13][x13] measured 4 guards on a local form (Fact (lab) [[E33]][ev33-x13candidatetouchesaru]).** The driver filled 7 fields with human-shaped CDP input in a visible window. A second program moved the real cursor and pressed real keys, as the candidate would. Each touch began 0.9 s into the email field:

| Guard | How it works | What it caught |
|---|---|---|
| G1, foreign input | The driver logs every key and click before it sends it. A listener in an isolated world records every key and click the page receives. A record with no log entry within 400 ms pauses the run | The candidate's typing, a click on another field, and Cmd-L, each on the first input. 0 false alarms in the driver's own 174 inputs |
| G2, a closed tab | CDP reports the tab gone | Cmd-W |
| G3, a stray navigation | A main-frame navigation to an address the driver didn't open | A navigation typed after a mouse click on the address bar, which the page can't see. It fired 4.9 s after the touch began, when the navigation committed |
| G4, read back | Every field is read before the submit, and a mismatch blocks it | An edit after the fill, with G1 to G3 off |

Without the guards, 3 of the 5 touch cases submitted a wrong value, such as the email "ada.lovqezlace@example.com". In the 2 navigation cases the driver typed 175 keys into a page that was gone.

What [X13][x13] shows:

- **Only the driver's own log tells the 2 inputs apart.** The candidate's keys and the driver's keys both arrive with `isTrusted` true.
- **G1 can't see input outside the page.** The address bar, Chrome's menus and other tabs are outside it, so G3 and G4 stay necessary.
- **A pause doesn't stop the candidate.** After a pause, the run reads the page again and resumes only if the form is still the one it filled, or starts the form again.
- **Page text never becomes an instruction.** This 4th rule needs an LLM on the path, and [X13][x13] has none. It stays a rule for the prompts ([section 7.7][s7.7]), not measured.

[X13][x13]'s limits: 1 run per case, 1 touch time, and the 400 ms window measured on an idle Mac. A loaded machine may deliver the driver's own input later, which G1 would read as foreign (Hypothesis).

**G1 under load, and the fix that needs no time window.** G1 matches events, and the 400 ms window only bounds how late a match may come. The page's listener runs on the page's main thread. A busy page, such as Workday while it builds a step, or a machine near full CPU, delays the listener. Then the driver's own event arrives after 400 ms and reads as foreign, and the run pauses for nothing. A false pause is safe, because the run reads the page and resumes, but each one costs time.

An earlier version stated this as a Hypothesis and never tested it. On 2026-11-04 the lab ran X13's guarded fill 8 times under each of 6 conditions, with no touch, so every press G1 flagged was a false alarm (Fact (lab) [[E37]][ev37]):

| Condition | Driver inputs | False alarms | Lag, 99th percentile | Lag, largest |
|---|---|---|---|---|
| Idle | 1,392 | 0 | 2 ms | 10 ms |
| 28 busy processes, 2 per core | 1,392 | 0 | 1 ms | 3 ms |
| 112 busy processes, 8 per core | 1,392 | 0 | 1 ms | 2 ms |
| The page blocks its thread 300 ms each second | 1,392 | 0 | 295 ms | 301 ms |
| The page blocks its thread 800 ms every 2 s | 1,392 | 42, or 30 per 1,000 | 786 ms | 801 ms |
| 28 busy processes and the 300 ms page | 1,392 | 0 | 286 ms | 300 ms |

So the hypothesis holds for a busy page and fails for a busy machine, on this Mac. The lag equals the longest block on the page's main thread, and machine load added none: Chrome kept its renderer on time with 112 busy processes on 14 cores. A page that blocks for more than 400 ms at a time draws false pauses, and each block ends in 1 or more. The fill still finished with 0 wrong fields in every condition. The run used an off-screen window with focus emulation, on the M4 Pro with 14 cores and 48 GB, and no 4-core laptop.

The root fix removes time from the check, per architecture (Hypothesis, not built):

- **[AR1][ar1].** The candidate reaches the app's Chrome only through the live view, which is the app's own window. The app receives the candidate's input there first, so it knows each touch at its source and pauses the run before forwarding it.
- **[AR3][ar3] to [AR8][ar8].** The candidate types into their own Chrome. The OS sees every real key and click, and CDP's events never pass through the OS. An OS-level event tap, which needs macOS's Input Monitoring permission, marks real input with no timing at all. Windows marks injected input with `LLKHF_INJECTED`, so real input is the rest.

**The test (Requirement for step 9).** [X13][x13] runs again under a CPU and memory stress load on a 4-core laptop with 8 GB, with touches at random times, and counts false pauses per 1,000 driver inputs.

### 8.5 Many forms at once in 1 profile

[X31][x31] is Fact (lab) [[E30]][ev30]. With focus emulation on each tab, 10 tabs in 1 window and 1 profile filled 10 of 10 local forms at the same time. Every field was correct, and 0 keys went to the wrong tab.

The 10 took 39.5 s, against 37.8 to 39.4 s for 1, because human-speed typing waits on the clock. Without focus emulation, only the front tab filled.

[X32][x32] is Fact (lab) [[E30]][ev30]. In [X31][x31]'s setup, a page's own scripts can read 3 things that a person's Chrome never shows:

1. Up to 10 tabs of 1 origin report focus at the same moment. CDP clicks alone give a tab behind others focus.
2. Up to 10 tabs of 1 origin type in the same second.
3. A window placed off the screen. Chrome left 40 points of it on the screen, and mouse events carried screen positions where no display exists. The tabs of 1 window disagreed about its position.

Tabs compare these signals through a BroadcastChannel, which works only within 1 origin. 1 ATS hosts many employers on 1 origin, such as Greenhouse at `job-boards.greenhouse.io`. Nobody knows whether any ATS or detector reads these signals.

So the Applier runs at most 1 form per origin at a time, which removes signals 1 and 2 (Decision, [Q-APPLY-PARALLEL][q-apply-parallel]). Signal 3 depends on where the window sits, and that is Open. The maintainer reopened it on 2026-11-14, with the goal that the site doesn't flag the Applier and the real form still goes in. These are the placements:

| Placement | Signal 3 | CDP input | OS input | Measured |
|---|---|---|---|---|
| Minimized at an on-screen position | Removed | Works, with focus emulation ([X25b][x25b]) | Never arrives: 0 of 27 events ([X49][ev-x49]) | X31's 10 local forms |
| Behind the candidate's windows, on screen | Removed | Works | Clicks and keys arrive. Mouse moves arrive only while the real cursor is over the window ([X53][ev-x53]) | [X49][ev-x49], local page |
| Moved almost off the screen | Present: macOS keeps the window's 40 px on screen, and mouse events carry positions where no display exists | Works | As behind | [X52][ev-x52]'s 15 real runs, at x = -1360. A move to x = -3000 left 40 px on screen (Fact, this Mac, 1 display) |
| Headless ([R3x][arm-r3x]) | No window | Works | No window to reach | LinkedIn walked with 0 walls ([section 15.11][s15.11]) |
| Visible | Removed | Works | Works, and takes the screen | P7 of [section 5.8][s5.8] |

[X53][ev-x53] measured the mouse moves. Moves sent to Chrome's process reached the page 0 of 40 times with the cursor elsewhere, and 41 of 40 with the cursor over the window. CDP moves reached it 40 of 40 times in every placement (Fact, this Mac). X52's stage 2 runs real forms in the placements that OS input reaches.

**Lean.** Minimized 30%, almost off the screen 30%, behind the candidate's windows 15%, headless 15%, visible 10%.

**A detector that spans many origins (Hypothesis).** BroadcastChannel is not the only way to compare tabs. reCAPTCHA runs on Greenhouse and Ashby, and Cloudflare on Lever, Ashby and Workday ([section 5.1][s5.1]). Each reports to 1 server, which could see 2 tabs on 2 sites, from 1 browser, focused and typing in the same second. A person types into 1 tab at a time. Nobody has measured whether any vendor compares tabs this way.

**How much parallel work the volume needs (Estimate).** 5,000 applications in 90 days is 56 a day. At 5 minutes of typing each, that is 4.6 hours a day for 1 form at a time. 1,000 applications in 90 days is 11 a day, under 1 hour. So typing 1 form at a time meets every volume in [section 9.4][s9.4] with time to spare.

**The refined rule (Decision, maintainer, 2026-11-03 and 2026-11-04).** In v0.1 the Applier types into 1 form at a time. Up to 10 forms may be open, at most 1 per origin, each with its answers built and stored ([section 5.5][s5.5]), but only 1 receives input at any moment. This removes the 3 signals of [X32][x32] and the cross-origin case above, and it puts 1 page's load on the machine instead of 10. After v0.1's live testing, v0.2 measures typing into more than 1 form at once, the setup of [X31][x31], and ships it only if no site reads it ([`spec.md`][spec] row B19).

## 12. The 14 browser architectures

Inside any form that drives a browser, an architecture is 1 way the app reaches a site: which browser, whose browser profile, and which control channel. A browser profile is Chrome's folder of 1 person's cookies, sign-ins, history and settings. The 14 below are every way the lab or the maintainer found. AR14 came from the maintainer on 2026-11-24. The lab's arms, the browser setups it ran, are listed in [section 14.2][s14.2].

| ID | Architecture | Lab arms |
|---|---|---|
| <a id="ar1"></a>AR1 | The app drives the candidate's installed Chrome over CDP, on a profile of the app's own. The candidate signs in there once | [R1][arm-r1], [R2][arm-r2], [R2f][arm-r2f]. [R3x][arm-r3x] is its headless form |
| <a id="ar2"></a>AR2 | [AR1][ar1], with the candidate's cookies copied in from their daily Chrome | [R4][arm-r4] and [R6][arm-r6] ran on copies |
| <a id="ar3"></a>AR3 | The app attaches over CDP to the candidate's running daily Chrome, after consent in `chrome://inspect` | [R1d][arm-r1d] |
| <a id="ar4"></a>AR4 | An extension in the daily Chrome passes the app's CDP commands through `chrome.debugger` | [X21][x21] |
| <a id="ar5"></a>AR5 | An extension works through content scripts, with no `chrome.debugger` | [X21b][x21b] |
| <a id="ar6"></a>AR6 | The whole app as an extension | None |
| <a id="ar7"></a>AR7 | OS input and the accessibility tree, into the daily Chrome | [X4][x4], [X4p][x4p] |
| <a id="ar8"></a>AR8 | AppleScript's `execute javascript` for reads, OS input for clicks. macOS only | [AR8][ar8] read |
| <a id="ar9"></a>AR9 | An engine inside the app: Electron, WKWebView or CEF | [E1][arm-e1], [E1u][arm-e1u], [E2][arm-e2] |
| <a id="ar10"></a>AR10 | The app's own HTTP client, with Chrome's handshake copied. No browser | [H1][arm-h1], [X27][x27] |
| <a id="ar11"></a>AR11 | A vendor's cloud browser holds the session | [D1][arm-d1] stands in for its machine |
| <a id="ar12"></a>AR12 | Another product's agent, driven by a prompt | [R12][arm-r12], [X12][x12] |
| <a id="ar13"></a>AR13 | LinkedIn's mobile app endpoints, called from the desktop | None |
| <a id="ar14"></a>AR14 | fyj-browser: a Chromium fork of the app's own, with the app built into it, so the browser and the app are 1 program from 1 codebase. 3 ways to build it in, and the costs, are in [the submit methods doc][sm-m5b] | None. BrowserOS, a Chromium fork, is its stand-in for what a site sees |

**Why the daily profile needs [AR3][ar3] to [AR8][ar8].** Chrome 136 and later ignore the remote-debugging switches on the default profile folder [[18]][r18]. So [AR1][ar1] and [AR2][ar2] run a second profile, with the same Chrome, machine and IP. [AR3][ar3] reaches the daily profile through the consent path Chrome added in version 144 [[19]][r19]. [AR4][ar4] to [AR8][ar8] reach it with no debugging port.

**2 arms recur.** [R2f][arm-r2f] is [AR1][ar1] with its windows placed off every display, plus `--disable-backgrounding-occluded-windows`, which keeps them at full speed when another app covers them. [R3x][arm-r3x] is [AR1][ar1] headless, with the old app's 3 headless defects fixed ([L5][l5]).

### 12.1 Control channel, profile and install

| ID | Control channel | Whose profile | What the candidate installs or allows |
|---|---|---|---|
| [AR1][ar1] | The app's CDP client | The app's own | Chrome, and 1 LinkedIn sign-in in the app's profile |
| [AR2][ar2] | The app's CDP client | The app's own, holding copied cookies | As [AR1][ar1], plus consent to copy cookies |
| [AR3][ar3] | The app's CDP client, through Chrome's consent path | The daily profile | Chrome 144+, remote debugging turned on, and Allow on a dialog per connection. The app can press Allow itself through the Accessibility permission ([section 15.3][s15.3]) |
| [AR4][ar4] | CDP through a `chrome.debugger` extension | The daily profile | The extension, loaded once |
| [AR5][ar5] | Page scripts in an isolated world | The daily profile | As [AR4][ar4], or a store install |
| [AR6][ar6] | As [AR4][ar4] or [AR5][ar5] | The daily profile | The extension alone |
| [AR7][ar7] | OS input, accessibility tree | The daily profile | Accessibility permission for the app |
| [AR8][ar8] | Apple Events, then OS input | The daily profile | A Chrome Developer menu setting, and macOS permission |
| [AR9][ar9] | The engine's own | The app's own engine | Nothing beyond the app |
| [AR10][ar10] | HTTP | No browser | Nothing beyond the app |
| [AR11][ar11] | The vendor's | On the vendor's server | A vendor account |
| [AR12][ar12] | The product's LLM | The product's | The product |
| [AR13][ar13] | HTTP | No browser | Nothing beyond the app |

### 12.2 The screen and reliability

The last column checks 2 rules from [section 19.1][s19.1]: every caller goes through 1 path per action, and every irreversible action settles by reading.

| ID | A window the candidate sees | Can the candidate's own Chrome use reach the run? | Crash and restart | 1 path, settle by reading |
|---|---|---|---|---|
| [AR1][ar1] | None: off screen ([R2f][arm-r2f]) or headless ([R3x][arm-r3x]), shown in the app's live view | Only through the live view's window, or a click on the app's Chrome in the Dock or the app switcher. The profile is separate, so the candidate's own Chrome can't reach it ([section 8.4][s8.4]) | The app's queue resumes. `--no-first-run` stops the fresh-profile crash ([L16][l16]) | Yes |
| [AR2][ar2] | As [AR1][ar1] | Never | As [AR1][ar1] | Yes |
| [AR3][ar3] | The candidate's own windows, with Chrome's "controlled by automated test software" banner | Always: a click, a closed tab, a sign-out, quitting Chrome | Stops when the candidate quits Chrome | Yes |
| [AR4][ar4] | A debugging bar on each driven tab | Always | As [AR3][ar3] | Yes |
| [AR5][ar5] | Nothing beyond the agent's tabs | Always | As [AR3][ar3] | Yes, with untrusted input |
| [AR6][ar6] | As [AR4][ar4] or [AR5][ar5] | Always | Chrome stops the extension's worker after 30 s idle [[22]][r22] | As [AR4][ar4] or [AR5][ar5] |
| [AR7][ar7] | The candidate's windows. The cursor moves unless input goes to Chrome alone. [X49][ev-x49] sent input to Chrome alone: the cursor didn't move and VS Code stayed in front | Always | As [AR3][ar3] | Yes |
| [AR8][ar8] | As [AR7][ar7] | Always | As [AR3][ar3] | Yes |
| [AR9][ar9] | None, with a hidden window | Never | The app's queue | Yes |
| [AR10][ar10] | None | Never | The app's queue | Yes |
| [AR11][ar11] | None on the candidate's machine | Never | The vendor's | Varies |
| [AR12][ar12] | The product's window, unless it runs in a cloud | Varies | The product's | No: another LLM clicks Submit |
| [AR13][ar13] | None | Never | The app's queue | Yes |

### 12.3 Upkeep, operating systems and what's measured

| ID | Upkeep | OS reach | What the lab measured |
|---|---|---|---|
| [AR1][ar1] | Chrome's CDP. [R2][arm-r2] uses 2 experimental parameters | macOS measured. Windows and Linux not | LinkedIn and forms end to end ([X1][x1] to [X8][x8], [X10][x10], [X15][x15] to [X20][x20], [X22][x22]). 4 real submits on 4 ATS families with the screen free ([X26][x26]). [R3x][arm-r3x], its headless form, walked LinkedIn with 0 walls ([section 15.11][s15.11]) |
| [AR2][ar2] | As [AR1][ar1], plus the cookie copy, which a change in Chrome's storage format can break | As [AR1][ar1] | Copies kept working in Chrome ([R4][arm-r4], [R6][arm-r6]). [X14][x14] checks the rest daily |
| [AR3][ar3] | Chrome's consent path, Beta at Chrome 144 | Every desktop with Chrome (Hypothesis) | Attach and detector pages on a lab copy and on the maintainer's real daily Chrome ([section 15.3][s15.3]). No LinkedIn run |
| [AR4][ar4] | The extension, and Chrome's extension rules | Every desktop with Chrome | A lab copy of the test account's profile: LinkedIn's feed, the login test, the debugging bar ([X21][x21], [X21p][x21p]) |
| [AR5][ar5], [AR6][ar6] | The extension, and every page change | As [AR4][ar4] | [AR5][ar5] on a lab copy: page traces, the login test, a People search read ([X21b][x21b]). [AR6][ar6] not run |
| [AR7][ar7] | Each OS's input and accessibility APIs | macOS, Windows, Linux on X11 | macOS input ([section 15.3][s15.3]). No LinkedIn run |
| [AR8][ar8] | Apple Events, which Chrome can change | macOS only | A lab page and a People search ([section 15.3][s15.3]) |
| [AR9][ar9] | The engine's releases | Electron: all. WKWebView: macOS | Both engines ended the LinkedIn session ([section 7.4][s7.4]) |
| [AR10][ar10] | Chrome's handshake, copied on each Chrome release | All | Discovery pages ([L4][l4]), and 1,000 LinkedIn guest pages a day ([X27][x27]) |
| [AR11][ar11] | The vendor's | All | A Linux container's machine values ([L11][l11]) |
| [AR12][ar12] | The vendor's | Varies | Claude in Chrome, Comet, Opera Neon, BrowserOS ([X12][x12]) |
| [AR13][ar13] | LinkedIn's mobile API | All | Not run |

### 12.4 Legal and packaging

- [AR1][ar1] to [AR8][ar8], [AR10][ar10] and [AR13][ar13] run on the candidate's machine and IP. The risk is a restriction on the candidate's own account ([section 7.5][s7.5]).
- [AR9][ar9] needs no Chrome. Its TLS handshake differs from Chrome's, and LinkedIn ended its session.
- [AR11][ar11] puts the candidate's session on a vendor's server, against the rule that the session never leaves the device.
- [AR12][ar12] sends the candidate's data to another vendor, and another LLM decides the submit.

### 12.5 What the comparison says so far

- **Only [AR1][ar1] is measured end to end,** on LinkedIn and on forms, with 4 real submits settled by reading and the screen left free ([X26][x26]). [AR2][ar2]'s copies kept their session in Chrome. [AR9][ar9]'s 2 engines both lost the session.
- **[AR3][ar3] to [AR8][ar8] reach the candidate's daily profile,** each at a different cost: Chrome's banner and a dialog per connection ([AR3][ar3]), a debugging bar ([AR4][ar4]), untrusted input that a detector flags ([AR5][ar5]), a worker that stops ([AR6][ar6]), the cursor ([AR7][ar7]), or a Chrome-wide setting ([AR8][ar8]). None has sent anything on LinkedIn. Only [AR3][ar3]'s attach has run on a real daily profile, and it read detector pages only ([section 15.3][s15.3]).
- **The 1 detection gap the lab hasn't closed is the input stream** ([L12][l12]). OS input under [AR7][ar7] is the path that could close it.
- **[AR13][ar13] is out, untested (Decision, maintainer, [Q-LINKEDIN-MOBILE][q-linkedin-mobile]).** The test would call the LinkedIn mobile app's endpoints from the desktop after the web's weekly invite limit, to check a vendor's claim of a separate counter. The desktop would then present itself as a phone from a desktop's network and session, a mismatch a detector can read (Hypothesis). It also needs a token taken from LinkedIn's own app, the kind of borrowed credential the old app ruled out for Indeed ([section 4.4][s4.4]). An earlier version said the web's limit of about 100 invites a week "already covers the referral asks". It doesn't: [section 6.1][s6.1] puts the demand at 7 to 14 times what 1 free account sends. A second counter would not close that gap either, because the gap is 7 to 14 times, not 2.
- **No architecture is chosen** (Decision, maintainer). The tests that would narrow the field are in [section 17.3][s17.3].

- **[AR14][ar14] has no run** (maintainer's proposal, 2026-11-24). It keeps the candidate's Chrome and screen untouched in 1 install, at the cost of a browser download in the hundreds of MB and a rebuild for each Chromium release every 4 weeks. Experiment 2 of [the submit methods doc][sm-11] runs our loop in BrowserOS first: if a fork sends as many forms as Chrome, the site side is settled and only the cost is left to weigh.

**Lean.** AR1 45%, AR2 15%, AR3 15%, AR7 10%, AR4 to AR6 and AR8 together 5%, AR10 5%, AR14 5%, AR9 and AR11 to AR13 0%.

### 12.6 Which profile the app drives

**The question.** [Section 13.3][s13.3] decides that every workspace uses the candidate's 1 aged browser profile, one with months of history and live sign-ins. The maintainer's reading on 2026-11-04 was that the app drives the candidate's own Chrome, or their default browser if it is Chromium, on the profile they already use. A fresh profile would then exist only for a candidate who uses Safari or Firefox and installs Chrome for the app. The fact that reading misses is Chrome's own rule.

**Chrome's rule (Fact [[18]][r18]).** Since version 136, Chrome ignores `--remote-debugging-port` and `--remote-debugging-pipe` when they point at its default profile folder. Google made the change because malware used the switch to read people's cookies. So no program can start the candidate's Chrome on its daily profile and drive it over CDP the plain way. 4 routes remain:

| Route | How it reaches the aged profile | What it costs | Measured |
|---|---|---|---|
| [AR3][ar3], Chrome's consent path | The candidate turns on remote debugging once in `chrome://inspect`, and Chrome asks "Allow remote debugging?" on each connection [[19]][r19] | Every window of the candidate's Chrome shows "Chrome is being controlled by automated test software" while the app is attached. The app works in the candidate's own windows, so the candidate's clicks can reach a run ([section 8.4][s8.4]). Quitting Chrome stops the work | The attach, the dialog and the banner on the maintainer's real daily Chrome. No LinkedIn or form run ([section 15.3][s15.3]) |
| [AR4][ar4] to [AR8][ar8], an extension or OS input | Work inside the daily profile with no debugging port | A debugging bar, untrusted clicks, the cursor, or a Chrome-wide setting ([section 12.5][s12.5]) | No send on LinkedIn ([section 12.5][s12.5]) |
| [AR2][ar2], a copy of the sign-ins | The app copies the candidate's cookies into a profile of its own, which then holds the same live sign-ins. History and the profile's age on disk stay behind | The copy is a second client with the same session cookies. LinkedIn ended copies in Electron and WKWebView, and copies in Chrome kept working ([section 7.4][s7.4]) | Cookie copies in Chrome held. [X14][x14] checks 1 copy daily through machine changes |
| [AR1][ar1], a profile of the app's own | The candidate signs in to each site once, in the app's profile. That profile ages from the first sign-in | A new profile starts with no history. Whether that lowers an invisible captcha's score is [AS38][as38], untested | 4 real submits ([X26][x26]) and 63 of 64 Greenhouse submits ([X36][ev-x36]) on fresh lab profiles. 3 of 3 Greenhouse submits on the 2-week-old lab profile ([X39][ev-x39]), and 5 of 5 each on Lever and Ashby ([X42][ev-x42]) |

A fifth route copies the whole daily profile folder once, history and site storage included, to a folder of the app's own, and drives the copy. It differs from [AR2][ar2] in what moves. AR2 moves only cookies into a profile that starts empty. The folder copy also moves history, local storage, IndexedDB, saved site settings, extensions and the profile's age on disk, so the copy looks to a site like the daily profile on the day of the copy. Chrome's rule applies only to the default folder, so the copy accepts a debugging port.

What outside sources say about the copy ([[E40]][ev40] section 2):

- **Chrome.** Its post says "A non-standard data directory uses a different encryption key", and names no platform [[18]][r18].
- **macOS users.** 2 users of browser-use, an open-source agent, copied their `Default` folder on macOS, drove it over a debugging port and kept their sign-ins (Fact (user report), April 2025).
- **Windows users.** Users on Windows 11 got "Google Chrome cannot read and write its data directory" (Fact (user report)).
- **Google's sessions on Windows.** Since 2026-05-25, Chrome on Windows binds the Google session cookie "to the device a user authenticated from", for personal and Workspace accounts, with no setting to turn it off (Fact (vendor) [[77]][r77]). A Google session in a copied folder may then stop working, and the lab hasn't tested it (Hypothesis).

The copy and the daily profile diverge after the copy, as [AR2][ar2]'s copies do. [X38][ev-x38] tests the copy on macOS, and [X39][ev-x39] submits through it.

**What X38 measured (Fact (lab) [[E41]][ev41], 2026-11-04).** On a production reCAPTCHA v3 key, from the home IP, in 4 rounds over 70 minutes:

| Route | Scores | Google | LinkedIn |
|---|---|---|---|
| Fresh profile | 0.3, 0.3, 0.7, 0.7 | Signed out | Signed out |
| X36's profile, used for 1 day and never signed in to Google | 0.7, 0.9 | Signed out | Signed out |
| AR2: the aged profile's cookies in an empty folder | 0.9, 0.9 | Signed out | Signed in |
| The aged lab profile, 2 weeks old and signed in to Google | 0.9, 0.9 | Signed in | Signed in |
| A full copy of that folder | 0.9, 0.9 | Signed in | Signed in |

X39 ran the same check again after its submits, from 12:05 to 12:25 UTC. The fresh profile scored 0.3 and 0.7, X36's profile 0.9 and 0.9, and AR2 0.9 and 0.9. Across X38's 3 runs, the fresh profile scored 0.3 in 3 of 6 checks and 0.7 in the other 3, and it never scored 0.9. Every profile that carried the aged profile's cookies scored 0.9 in 8 of 8 checks. X36's profile, with 1 day of use and no Google sign-in, scored 0.9 in 3 of 4.

The cookies alone were enough for the score, but not for Google's sign-in: AR2's copied Google cookies opened Google's signed-out page, while its LinkedIn cookies kept LinkedIn signed in. A full folder copy kept both sign-ins. Greenhouse's reCAPTCHA Enterprise score is not visible to the lab. The copy was of a lab folder, not of Chrome's default folder, which Chrome encrypts with a different key.

**What X39 sent (Fact (lab) [[E41]][ev41], 2026-11-04).** X36's loop sent 6 real Greenhouse applications, 3 through the aged lab profile and 3 through a full copy made at the start of the run. All 6 reached the confirmation page, and all 6 receipts reached the application mailbox within 2 minutes of the submit.

| Route | Employer and job | Fit score | Fill time | Security code |
|---|---|---|---|---|
| Aged | Turing, Forward-Deployed AI Engineer | 82 | 55 s | Yes |
| Aged | Glean, Software Engineer, Backend | 78 | 124 s | No |
| Aged | Smartsheet, Sr. Software Engineer II | 78 | 157 s | No |
| Copy | Turing, Senior Full-Stack Engineer, Enterprise AI | 74 | 61 s | Yes |
| Copy | Together AI, Senior Software Engineer, Infra Agent Systems | 72 | 74 s | No |
| Copy | Senior Software Engineer, Coverage, on the `harnessinc` board | 70 | 46 s | No |

- **The jobs.** The maintainer asked for jobs that fit the resume well. A refresh of 158 Greenhouse board names found 63 India engineering jobs not seen before, and X36's scorer ranked them. X39 sent the 6 best at employers not applied to before.
- **The security code.** Greenhouse mailed an 8-character code for both Turing forms and for no other X39 employer. The runner read each code from the mailbox and typed it. In X36, 45 of 104 mails were codes, from 23 employers. Hypothesis: the employer's settings decide the code, not the profile.
- **A form with no true answer.** Starburst's AI Platform Engineer scored 85, the best fit in the pool. Its required location menu lists only US states, so the planner left it blank and the runner did not send it. It is a stop of the kind [section 5.4][s5.4] counts, with a new cause: the fact exists, and no option states it.
- **What X39 does not show.** 3 submits per route can't separate the aged profile from a fresh one on Greenhouse, because X36's fresh profiles also submitted 63 of 64. The difference X38 measured is in the score, which Greenhouse does not show.

**What this means for the decision.** "1 aged profile" holds under every route, but "aged" means 2 different things. Under [AR3][ar3] it is the candidate's daily profile, with its age and its extensions, and the app shares the candidate's windows. Under [AR1][ar1] and [AR2][ar2] it is the app's own profile, which ages from its first use or starts with copied sign-ins. The choice waits for the architecture tests ([section 17.3][s17.3]) and is [Q-PROFILE][q-profile] in [section 21][s21].

**Lean.** The app's own profile with copied cookies 35%, a fresh profile of the app's own 25%, the daily profile through the consent path 20%, a full copy of the folder 20%.

<!-- link targets -->
[s7]: #7-keeping-the-candidate-safe
[s8]: #8-leaving-the-candidates-screen-alone
[s12]: #12-the-14-browser-architectures
[hub]: README.md
[n6]: README.md#n6
[s7.6]: #76-what-a-general-browser-agent-exposes
[s7.7]: #77-what-an-app-built-for-this-job-adds
[ev6]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md
[r50]: https://www.securitee.org/files/goodbotbadbot_oakland2021.pdf
[l3]: evidence.md#l3
[r47]: https://arxiv.org/abs/2607.26935
[r51]: https://doi.org/10.1145/3278532.3278570
[r52]: https://cse.buffalo.edu/faculty/xmi/publication/resi_sp/
[r48]: https://www.ndss-symposium.org/wp-content/uploads/2020/02/23010.pdf
[r49]: https://link.springer.com/chapter/10.1007/978-3-030-52683-2_7
[r45]: https://www.usenix.org/conference/usenixsecurity18/presentation/vastel
[r46]: https://arxiv.org/abs/2606.30119
[as18]: evidence.md#as18
[as19]: evidence.md#as19
[as21]: evidence.md#as21
[l5]: evidence.md#l5
[l2]: evidence.md#l2
[l6]: evidence.md#l6
[l12]: evidence.md#l12
[ev5]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/browser-agents.md
[l4]: evidence.md#l4
[r61]: https://docs.openclaw.ai/tools/browser
[l1]: evidence.md#l1
[x21]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21-extension.md
[ev11]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21-extension.md
[x21b]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21b-content-script.md
[ev12]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21b-content-script.md
[r63]: https://cua.ai/docs/explanation/the-no-foreground-contract
[r64]: https://x.com/OpenAI/status/2044827932145897652
[x4p]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/data/ar7-primer.json
[x6]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#65-linkedin-signed-in-x6
[x15]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#101-x15-what-linkedin-learns-about-how-a-member-reached-a-page
[x20]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#106-x20-does-google-list-linkedin-job-pages-today
[R11.20]: ../../specs/11-applier.md#r11-20
[r60]: https://blog.cloudflare.com/signed-agents/
[as22]: evidence.md#as22
[r27]: https://www.bleepingcomputer.com/news/security/linkedin-secretly-scans-for-6-000-plus-chrome-extensions-collects-data/
[r28]: https://www.benton.org/headlines/linkedin-beats-%E2%80%9Cbrowsergate%E2%80%9D-lawsuits-over-scanning-users%E2%80%99-chrome-extensions
[x21p]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21-extension.md#x21p-the-list-linkedin-looks-for-2026-10-28
[r21]: https://developer.chrome.com/docs/extensions/reference/manifest/web-accessible-resources
[r23]: https://chromium.googlesource.com/chromium/src/+/HEAD/components/crx_file/id_util.h
[as20]: evidence.md#as20
[arm-e1]: evidence.md#142-the-arms
[arm-e2]: evidence.md#142-the-arms
[l7]: evidence.md#l7
[arm-r4]: evidence.md#142-the-arms
[arm-r6]: evidence.md#142-the-arms
[ar9]: #ar9
[r36]: https://www.linkedin.com/help/linkedin/answer/a1341387
[r37]: https://cdn.ca9.uscourts.gov/datastore/opinions/2022/04/18/17-16783.pdf
[r38]: https://cdn.ca9.uscourts.gov/datastore/opinions/2016/12/09/13-17102.pdf
[r39]: https://www.mediapost.com/publications/article/417793/appeals-court-again-rejects-amazon-bid-to-block-pe.html
[r67]: https://iapp.org/resources/article/operational-impacts-of-indias-dpdpa-part1
[ev27]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-gdpr-and-tos
[r40]: https://infobytes.orrick.com/wp-content/uploads/pdf/Buckley%20InfoBytes%20-%20LinkedIn%20Corp.%20v.%20Mantheos%20Pte.%20Ltd.%20et%20al%20-%20Complaint%202022.02.01.pdf
[r41]: https://news.linkedin.com/2025/linkedin-takes-legal-action-to-defend-member-privacy
[r42]: https://digitalpolicyalert.org/event/43954-us-district-court-issued-final-judgment-in-linkedin-v-proapis-data-scraping-lawsuit
[r43]: https://www.heyreach.io/blog/heyreach-ban
[ev9-6.1]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#61-what-linkedin-has-done-in-public
[ev9-4.4]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#44-behaviour-caps-warm-up-hours
[as30]: evidence.md#as30
[ev8]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/browser-agents.md#10-every-job-search-tool-we-found-ranked-by-mentions
[x12]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x12-off-the-shelf-agents.md
[ev10]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x12-off-the-shelf-agents.md
[r44]: https://support.greenhouse.io/hc/en-us/articles/45397259312027-Fraud-Detection-and-Spam-Blocklist-Security-Privacy-FAQ
[r54]: https://arxiv.org/abs/2411.02391
[r55]: https://arxiv.org/abs/2504.18575
[ev5-browseragentsmd8the8au]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/browser-agents.md#8-the-8-auto-apply-tools-technically
[ar1]: #ar1
[ar3]: #ar3
[s11.4]: product-and-build.md#114-vpns
[s6.1]: linkedin.md#61-what-1-account-allows
[spec12]: ../../specs/12-linkedin-plugin.md
[s5.7]: applying.md#57-settle-every-submit-by-reading
[s4.7]: finding-jobs.md#47-putting-the-right-jobs-first
[s6.5]: linkedin.md#65-what-the-app-stores
[q-risk-signals]: README.md#18-decisions-made
[s19.4]: product-and-build.md#194-the-linkedin-module
[s7.9]: #79-limits-learned-respected-and-shared
[R12.7]: ../../specs/12-linkedin-plugin.md#r12-7
[n11]: README.md#n11
[s18]: README.md#18-decisions-made
[s5.1]: applying.md#51-who-guards-each-ats
[s7.8]: #78-risk-signals-and-pauses
[values-items]: ../../VALUES.md#what-we-stand-for
[n7]: README.md#n7
[r53]: https://www.ics.uci.edu/~gmark/chi08-mark.pdf
[ar11]: #ar11
[ar8]: #ar8
[x26]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md
[ev15]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md
[r26]: https://developer.apple.com/documentation/appkit/passing-control-from-one-app-to-another-with-cooperative-activation
[ev6-7.4]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#74-the-agents-browser-inside-our-window-the-live-view
[r20]: https://developer.chrome.com/blog/timer-throttling-in-chrome-88
[arm-r2f]: evidence.md#142-the-arms
[arm-r1fe]: evidence.md#142-the-arms
[arm-r3x]: evidence.md#142-the-arms
[arm-r1]: evidence.md#142-the-arms
[arm-r2]: evidence.md#142-the-arms
[s15.10]: evidence.md#1510-x5-under-the-screen-lock-rerun
[x5]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x5-full-screen.md
[ev17]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x5-full-screen.md
[x25]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/data/x25-focus-emulation.json
[x25b]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/data/x25b.json
[x24]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x24-lever-captcha.md
[as28]: evidence.md#as28
[r62]: https://github.com/browseros-ai/BrowserOS
[x25c]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/data/x25c.json
[x25d]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x25d-same-tab.md
[ev14]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x25d-same-tab.md
[r25]: https://gs.statcounter.com/browser-market-share/desktop/worldwide/
[x13]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-30-architecture-tests/x13-candidate-touches-a-run.md
[ev33-x13candidatetouchesaru]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-30-architecture-tests/x13-candidate-touches-a-run.md
[ev37]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-audit-checks/README.md
[x31]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-parallel-apply/README.md
[ev30]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-parallel-apply/README.md
[x32]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-parallel-apply/README.md#x32-what-a-page-can-see-of-10-tabs-at-once
[q-apply-parallel]: README.md#18-decisions-made
[s9.4]: product-and-build.md#94-the-volume-model-from-50-to-5000-applications
[s5.5]: applying.md#55-ways-to-fill-the-form
[spec]: ../spec.md
[s14.2]: evidence.md#142-the-arms
[arm-r1d]: evidence.md#142-the-arms
[x4]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#64-the-input-stream-x4
[arm-e1u]: evidence.md#142-the-arms
[arm-h1]: evidence.md#142-the-arms
[x27]: evidence.md#159-x27-signed-out-job-search-at-the-products-volume
[arm-d1]: evidence.md#142-the-arms
[arm-r12]: evidence.md#142-the-arms
[r18]: https://developer.chrome.com/blog/remote-debugging-port
[ar2]: #ar2
[r19]: https://developer.chrome.com/blog/chrome-devtools-mcp-debug-your-browser-session
[ar4]: #ar4
[s15.3]: evidence.md#153-ar3-ar7-and-ar8
[ar5]: #ar5
[ar6]: #ar6
[ar7]: #ar7
[ar10]: #ar10
[ar12]: #ar12
[ar13]: #ar13
[s19.1]: product-and-build.md#191-rules-that-hold-under-any-architecture
[s8.4]: #84-when-the-candidate-touches-a-run
[l16]: evidence.md#l16
[r22]: https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle
[x1]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#61-the-page-environment-x1-x5
[x8]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#67-the-place-ip-vpn-and-what-leaks-x8
[x10]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#69-workday-accounts-x10
[x22]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x22-program-made-attribution.md
[s15.11]: evidence.md#1511-r3x-on-linkedin
[x14]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#9-does-the-users-own-machine-hold-while-the-machine-changes
[s7.4]: #74-what-linkedin-did-to-engines-other-than-chrome
[l11]: evidence.md#l11
[s7.5]: #75-the-terms-and-the-law
[q-linkedin-mobile]: README.md#18-decisions-made
[s4.4]: finding-jobs.md#44-the-large-job-boards
[s17.3]: evidence.md#173-tests-not-run-and-what-each-needs
[s13.3]: product-and-build.md#133-workspaces-in-v011
[s12.5]: #125-what-the-comparison-says-so-far
[as38]: evidence.md#as38
[ev-x36]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-03-limits-and-facts/README.md#x36-the-unattended-batch-on-greenhouse
[ev-x39]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-profile-routes/README.md#2-x39-real-submits-through-the-aged-profile-and-its-copy
[ev-x42]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-ats-loop/README.md
[ev40]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-outside-checks/README.md
[r77]: https://workspaceupdates.googleblog.com/2026/05/prevent-account-takeovers-with-DBSC-now-generally-available-in-the-Chrome-browser-for-Windows.html
[ev-x38]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-profile-routes/README.md
[ev41]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-profile-routes/README.md
[s5.4]: applying.md#54-missing-facts-decide-more-than-detection
[q-profile]: README.md#21-open-questions
[s21]: README.md#21-open-questions
[ev-x49]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-form-views-and-input/README.md#3-x49-os-input-into-a-chrome-window-the-candidate-cant-see
[ev-x53]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-real-runs/README.md#x53-which-mouse-moves-reach-a-page-in-a-window-the-candidate-isnt-looking-at
[s7.3]: #73-linkedins-extension-scan
[ev-x52]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-real-runs/README.md
[s5.8]: applying.md#58-how-other-agents-see-a-form-and-act-on-it
[ar14]: #ar14
[sm-m5b]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#m5b-in-depth-the-app-inside-a-chromium-fork
[sm-11]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#11-next-experiments
