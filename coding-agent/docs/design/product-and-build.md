# Finds you jobs: cost, product forms, the stack, Casey and the build

This file holds sections [9][s9], [10][s10], [11][s11], [13][s13], [19][s19] of the design. Read [the hub][hub] first: it holds the labels, the decisions, the open areas and the terms. The section numbers are the same in every file.

## 9. What it costs to run

**The need ([N8][n8]).** 1,000 applications must cost the candidate little, and every cost must show up front.

### 9.1 The model is the main cost

The estimate below counts tokens per step from the size of a resume, a posting and a prompt. It prices them at Anthropic's list prices of October 2026: Opus 5.5 at $4 per million input tokens and $20 per million output tokens, Sonnet 5.5 at $2 and $10, and Haiku 5.5 at $0.10 and $0.50 [[17]][r17]. 1,000 tokens is about 750 English words.

| Step | Input tokens | Output tokens | Basis |
|---|---|---|---|
| Score 1 job | 5,000 | 800 | Resume 1,500, posting 1,500, prompt 2,000. 7 factors and reasons out |
| Tailor 1 resume | 6,000 | 3,000 | The same, plus the full resume out |
| Write 1 cover letter | 6,000 | 800 | A 1-page letter |
| Fill 1 form, model pass only | 40,000 | 3,000 | 5 pages at 8,000 tokens of extracted fields each. The code pass fills the rest for $0 ([section 5.5][s5.5]) |
| 10 referral asks | 10,000 | 1,000 | 1 short call each |
| **1 application, without scoring** | **62,000** | **7,800** | |

| Model | 1 application | 1 job scored | 1,000 applications, 10,000 jobs scored |
|---|---|---|---|
| Opus 5.5 | $0.40 | $0.036 | $764 |
| Sonnet 5.5 | $0.20 | $0.018 | $382 |
| Haiku 5.5 | $0.010 | $0.0009 | $19 |
| Opus 5.5 for applications, Jev for scoring | $0.40 | $0.000223, measured | $406 |

Estimate. Anthropic's batch API halves the price of work that can wait an hour, such as scoring overnight [[17]][r17].

**1 form's plan, measured (Fact (lab), 2026-11-04).** The lab sent 3 of [X42][ev-x42]'s real plans to Sonnet 5.5 through the `claude` CLI, with `--output-format json` to read the usage. Each plan was 1 call for 1 form page, with no code pass, so the model answered every field:

| Form | Fields | New input tokens | Cached input tokens | Output tokens | Cost through the CLI |
|---|---|---|---|---|---|
| JumpCloud (Lever) | 20 | 15,716 | 39,615 | 651 | $0.074 |
| UiPath (Ashby) | 13 | 14,356 | 29,087 | 391 | $0.065 |
| Handshake (Ashby) | 16 | 15,244 | 39,615 | 1,417 | $0.080 |

The cached tokens are the CLI's own prompt, which a direct call doesn't send. At list price, a direct call with the same new tokens costs about $0.033 to $0.045 on Sonnet 5.5. The "Fill 1 form" row above estimates 40,000 input and 3,000 output tokens, or $0.11 on Sonnet 5.5, for a 5-page form. These were 1-page forms, so Workday's 5 pages would take about 5 calls.

**The measured costs are higher, and the gap is unexplained in part ([AS29][as29], Open).** The old app's tailor cost a median $0.78 a resume on Opus 4.8 through the `claude` CLI [[E23]][ev23]. That is about 9 times the estimate for the same step on Opus 5.5. 3 causes are known. The CLI adds 2 to 3 times the app's own prompt to every call [[E1]][ev1]. The model's thinking tokens bill as output. Opus 4.8 lists at $5 and $25 a million tokens, against Opus 5.5's $4 and $20. Step 3 measures a direct call before any of these numbers reaches the candidate.

**The candidate's subscription.** A candidate who pays for Claude or ChatGPT already can run the app's model calls through that subscription's command-line tool, at no extra charge. The limit is the subscription's usage cap. The old app's tailor bench stopped mid-run with "You've hit your session limit · resets 3:40am" (Fact [[E23]][ev23]). So the app spreads subscription work over the day and shows the cap it hit.

### 9.2 The browser and the machine

On the candidate's machine, the browser costs CPU and memory, and no money. Per form being filled: about 6% to 7% of 1 core, about 100 MB, and a burst of about 1.2 CPU seconds at load. 10 forms at once took 63% to 70% of 1 core and about 1.5 GB (Fact (lab) [[E4]][ev4-readmemd71measuredunit]). On a 14-core Mac that is about 7% of the machine, and on a 4-core laptop about a quarter. Memory runs out first.

### 9.3 Who pays, by product form

| Cost | Desktop app | Hosted service |
|---|---|---|
| The model | The candidate's key or subscription | Ours, unless the candidate brings a key |
| The browser | The candidate's machine | $0.02 to $0.12 per browser-hour [[56]][r56]. [X12][x12]'s agents took 2 to 10 minutes a form, so 1,000 applications at 5 minutes take about 83 browser-hours: $1.66 to $10 a candidate (Estimate). An earlier version said 30 browser-hours and $0.60 to $3.60, which is 1.8 minutes a form, below every measured fill |
| A clean IP | The candidate's home IP | $2.75 to $20 a month for a static residential IP [[57]][r57]. An earlier version said $1.40 to $4, which the page doesn't show |
| A real machine | The candidate's | A Mac host bills per second, with a 24-hour minimum [[58]][r58] |
| Us | $0 a candidate | The sum above, every month, for every candidate |

A desktop app costs us nothing per candidate. A hosted service costs us money per candidate every month, and then has to charge for it, which v0.1 doesn't do ([section 10][s10]).

### 9.4 The volume model, from 50 to 5,000 applications

A candidate sends 50 to 5,000 applications, and 500 to 1,000 is typical ([`VALUES.md`][values] gives the 500 to 1,000). The table runs each volume over 90 days, with the inputs of sections [4.1][s4.1], [6.1][s6.1] and [9.1][s9.1] (Estimate).

| Over 90 days | 50 | 500 | 1,000 | 5,000 |
|---|---|---|---|---|
| Applications a day | 0.6 | 5.6 | 11 | 56 |
| Jobs scored, at 10 per application | 500 | 5,000 | 10,000 | 50,000 |
| Model cost on Opus 5.5 | $38 | $382 | $764 | $3,820 |
| Model cost on Haiku 5.5 | $1 | $10 | $19 | $95 |
| Typing time, 1 form at a time, 5 minutes each | 4 h | 42 h | 83 h | 417 h, 4.6 h a day |
| Greenhouse submits, at 19% | 10 | 95 | 190 | 950 |
| Workday accounts, at 16% | 8 | 80 | 160 | 800 |
| Referral asks wanted, at 10 per job | 500 | 5,000 | 10,000 | 50,000 |
| Jobs that get 10 asks from 1 free account | 50 | 65 to 129 | 65 to 129 | 65 to 129 |

What the table shows:

- **Referrals run out first.** 1 free account sends 645 to 1,290 invites in 90 days. Above about 100 applications, most jobs get fewer than 10 asks. So asks go to the best-scored jobs, then to channels with no invite budget: 1st-degree messages and Open Profile members ([section 6.1][s6.1]).
- **The pending cap comes in 2 to 6.5 months.** At 215 to 430 invites a month and 21% to 50% accepted, 110 to 340 invites stay pending each month. LinkedIn users report a cap near 700 pending, and 700 divided by 340 to 110 is 2.1 to 6.4 months. An earlier version said "2 to 4.5 months", which the same inputs don't give. Spec 12 doesn't withdraw invites, so autopilot stops there unless a rule withdraws the oldest pending invites, with a 3-week block on re-inviting each person.
- **Machine time is never the limit.** Even 5,000 applications need 4.6 hours of typing a day, 1 form at a time ([section 8.5][s8.5]).
- **Accounts pile up.** 5,000 applications mean about 800 Workday accounts. Each account adds 1 password to the OS keychain, and its sign-in cookies sit in the 1 browser profile ([section 13.3][s13.3]). An earlier version said each account also gets "a Chrome profile under [spec 9 R9.1]". That was wrong, because each Workday tenant has its own host name, such as `nvidia.wd5.myworkdayjobs.com`, and a browser keeps each host's cookies apart in 1 profile.
- **Job supply may cap the top of the range.** [X27][x27]'s 16 queries found 76 new LinkedIn jobs a day. At 10 jobs scored per application, that is about 8 applications a day from those queries. 56 a day needs many more titles, places and sources.
- **Discovery reads only new jobs.** 568 of day 2's 644 jobs were also on day 1's list ([section 15.9][s15.9]). Reading only job IDs the app hasn't stored cuts those page reads by about 88%.

## 10. The product forms

A product form is the shape the candidate installs or opens. It decides where the work runs, who pays for it, and what the candidate must already have. 6 forms exist in the job-tool market today [[E8]][ev8] [[16]][r16]:

| Form | What the candidate installs or opens | Where the work runs | Shipped examples |
|---|---|---|---|
| Desktop app | 1 app | The candidate's machine, with the candidate's installed Chrome | The old app, LangHire [[E8]][ev8] |
| Hosted service | A web page and an account | Our servers, with cloud browsers | 31 of the 46 tools that submit for the candidate [[E8]][ev8] |
| Browser extension | 1 extension in Chrome | The candidate's Chrome | Simplify, 600,000 Chrome users [[E8]][ev8] |
| Agent skill | A folder of instructions and scripts that the candidate's own coding agent loads, such as Claude Code or Codex [[14]][r14] [[15]][r15] | The candidate's agent, on the candidate's machine | career-ops [[16]][r16] |
| MCP server | A program that offers tools to any agent through the Model Context Protocol [[13]][r13] | Local next to the candidate's agent, or hosted | BrowserOS's tool server ([section 8.3][s8.3]), Opera Neon's tools [[E10]][ev10] |
| Phone app | An app on the phone | The phone, and whatever it syncs with | Several hosted tools have one [[E8]][ev8] |

### 10.1 Each form against the candidate's needs

| Need | Desktop app | Hosted service | Extension | Agent skill | MCP server |
|---|---|---|---|---|---|
| [N1][n1] Every job, read daily | Runs while the machine is awake | Runs all day | Chrome stops an extension's worker after 30 s idle [[22]][r22], so scans need Chrome open and a helper | Runs only while an agent session runs, or on a schedule the candidate sets up | Runs when its host runs |
| [N4][n4] Forms submitted | 4 real submits on 4 ATS families, screen free ([X26][x26]) | A default container fails on its machine values ([L11][l11]), and Greenhouse scores a datacenter IP as high risk [[44]][r44] | Content-script clicks are untrusted and a detector flagged them ([X21b][x21b]). A `chrome.debugger` extension shows a bar on every tab ([X21][x21]) | Claude Code submitted Atlan and Composio through Opera's and BrowserOS's browser tools ([X12][x12] [[E10]][ev10]) | The same as the agent that calls it |
| [N6][n6] Safe accounts | Home IP, a profile of its own under [AR1][ar1] | The session moves to our servers, which breaks the rule that it never leaves the device (Decision) | The candidate's daily profile. 16 of 22 job extensions are on LinkedIn's list ([X21p][x21p]) | The candidate's daily browser, driven by a general agent ([section 7.6][s7.6]) | As the agent |
| [N7][n7] A free screen | Measured free ([X26][x26]) | Free | Works in the candidate's own windows | Claude in Chrome took the screen ([X12][x12]) | As the agent |
| [N8][n8] A low bill | $0 to us. The candidate's key or subscription | $1.66 to $10 per 1,000 applications for the browser, plus $2.75 to $20 a month for a static residential IP ([section 9.3][s9.3]) | $0 to us | $0 to us. Every step is an agent loop, which spends more tokens than fixed code does for the same step (Hypothesis) | $0 to us when local |
| [N9][n9] Their own tools | The candidate's key, subscription CLI, and an MCP door for their agent ([section 10.3][s10.3]) | A key uploaded to us | A key in the extension | Their agent by design | Their agent by design |
| [N10][n10] Privacy | Data on the machine | Data on our servers | Data in the browser profile | Data on the machine, sent to the agent's model | As its host |
| [N11][n11] Honesty and recovery | A durable queue on disk survives a crash ([section 19.1][s19.1]) | A durable queue on our servers | A worker that Chrome stops at will | The agent's session ends, and the work is files the skill wrote | As its host |
| Who can use it | Anyone who installs an app | Anyone | Chrome users | People who run a coding agent, or a personal agent such as OpenClaw or Hermes | People who run an agent |
| Scope through v0.3 | In | Not planned. From v0.1.1, our server scans jobs for managed users, and forms still fill on the desktop ([section 10.2][s10.2]) | In, as a helper at most | In: the MCP door from v0.1.1, skills from v0.3 ([section 10.3][s10.3]) | Local and remote MCP doors from v0.1.1, skills from v0.3 |

**What the table says.** The desktop app is the only form measured to meet [N4][n4], [N6][n6], [N7][n7], [N8][n8] and [N10][n10] at once, so [AS31][as31] held where it was tested. [N1][n1] is the need it serves worst: it reads jobs only while the machine is awake. A hosted service is the only form that runs while the candidate's machine sleeps ([section 10.4][s10.4]). It costs money per candidate every month and puts the candidate's sessions on our servers. It also submits from IPs that ATS vendors score as risky. An agent skill reaches only people who already run an agent, which is how career-ops reaches its users [[16]][r16]. Some of them already apply to jobs through it ([X34][x34], [section 13.4][s13.4]).

**The form (Decision, maintainer).** The app is a desktop app, and forms always fill on the candidate's machine. v0.1.0 has no server of ours, no telemetry, no accounts and no payments. v0.1.1 adds a server we host, for managed AI, managed job search and the phone relay ([section 18][s18], [section 19.8][s19.8]). v0.1.1 may add opt-in telemetry (maintainer, 2026-11-18). Until 2026-12-21 this paragraph said "The app is a desktop app that needs no server of ours". The 5 needs the desktop form alone meets are the reason. The phone app is a companion ([section 13.2][s13.2]).

### 10.2 What a hosted version would need

No fully managed web version is planned (maintainer, 2026-12-22). Earlier that day it was planned for v0.1.2 as Cloud. If one comes, it may leave LinkedIn out. The managed desktop app of v0.1.1 runs only the job search on our server: employers' career pages publish their jobs as public JSON feeds, which a server reads with no browser. A browser on our servers would need 4 things:

1. A real machine per candidate, with a GPU and real fonts. A default Linux container shows software WebGL, Linux fonts and no media devices ([X9][x9], [L11][l11]).
2. A residential IP per candidate, fixed, in the candidate's region. A commercial VPN exit drew Cloudflare challenges at 6 to 8 job boards that loaded from home ([L13][l13]). A rented residential IP can route the candidate's applications through a stranger's hacked device: 1 study found about 6 million residential proxy IPs, many on compromised hosts [[52]][r52].
3. A way to hold the candidate's LinkedIn session on our servers, which today's Decision forbids.
4. A price.

A middle path keeps the browser home: a hosted service that drives a helper on the candidate's own machine. It keeps the home IP, and it needs the candidate's machine on, which removes most of the reason to host [[E6]][ev6].

### 10.3 The candidate's own key, subscription, agent and workflow

**The need ([N9][n9]).** Many candidates already pay for an LLM, and some already run an agent. The app uses what they have.

| What the candidate brings | How the app uses it | What's known |
|---|---|---|
| An API key | The app's own HTTP client for 2 wire formats: Anthropic's Messages, and the OpenAI-style `/chat/completions`, which covers OpenAI, OpenRouter and local model servers. The key lives in the OS keychain | The old app ships both [[E1]][ev1] |
| A subscription | The candidate's logged-in `claude` or `codex` CLI, run as a subprocess in an empty folder with the API-key variables removed, so it bills to the subscription | The old app ships it. The CLI adds 2 to 3 times the prompt to every call, and the subscription's cap stops work mid-run ([section 9.1][s9.1]) |
| A local model | Any local server with the OpenAI-style format | Small local models failed at scoring: Laya gave every job nearly the same score ([section 4.7][s4.7]) |
| An agent | The app offers its actions as MCP tools, so Claude Desktop, Claude Code, Codex or Cursor can drive it: "find 20 backend roles in Bengaluru, score them, and apply to the top 5" | An MCP server can be a local process or a remote service [[13]][r13]. Not built |
| A workflow | The candidate's own steps, written as an Agent Skill that calls the app's MCP tools. Agent Skills is an open format: a folder with a `SKILL.md`, supported by many agent clients that the project lists on its site, Claude Code among them [[14]][r14] [[15]][r15] | career-ops is a workflow of this kind. Its support table lists 12 agent CLIs, Claude Code first [[16]][r16] [[E32]][ev32-careeropsmd] |

**A provider is more than a wire format.** Providers differ in sign-in, billing, caps, structured output, file input and cancellation. So each provider reports what it can do and its state: ready, rate-limited, sign-in needed, cap reached or down. The app shows each cost as the provider reported it, or labels it as the app's estimate, because the CLI subscriptions report no cost. The candidate can pick a provider per task, such as a local model for scoring and a subscription for documents. When a provider reaches its cap, only the work that needs that provider waits. Its drafts and queued requests move to another provider without starting over (Requirement, from [N9][n9] and [N11][n11]). Source: the Codex critique of this design [[E31]][ev31], point 1.

**One core, several doors.** Every form above calls the same small set of actions: scan, score, tailor, apply, ask, track. The UI's buttons, Casey, an MCP tool, a skill and the phone sync are doors onto those actions. The old app put every action behind its own HTTP route ([section 3.2][s3.2]). Its local API trusted a `user_initiated` flag that every route set to true. So any program that called the API counted as the candidate's click (audit finding AUD-5 [[E1]][ev1]). The rule that follows (Requirement): every door calls 1 dispatcher, and the dispatcher enforces the candidate's autonomy settings. Any local program can call an MCP door on the candidate's machine, so that door gets no more rights than Casey.

**The MCP door, in v0.1.1 (maintainer, 2026-12-20).** MCP, the Model Context Protocol, is how Claude Desktop, ChatGPT Desktop and coding agents call tools that a program on the same computer offers. The app ships a second small program, `findsyoujobs-mcp`, which an agent starts over stdio. The build starts with a 1-hour prototype: an `rmcp` server with 1 tool, `list_jobs`, called from Claude Desktop and ChatGPT Desktop, with a screenshot of each. Until this section, the decision table said "The MCP door and agent skills come in v0.3". The maintainer moved the door to v0.1.1 on 2026-12-20. Agent skills stay in v0.3.

1. The candidate asks Claude Desktop: "I applied to Acme today, record it."
2. Claude Desktop calls `record_application` on `findsyoujobs-mcp`.
3. `findsyoujobs-mcp` passes the call to the running app over a local socket, a named pipe on Windows, with a token written at install.
4. The app runs the action the Add application button runs. The autopilot switches refuse what they refuse for Casey.
5. Activity shows the row as "Started by Claude Desktop".

If the app is not running, the tool fails with "Open Finds you jobs first". It does not start the app and does not queue the call.

The door is small because the actions exist: Casey calls every UI action through 1 dispatcher, and each MCP tool is 1 of those actions with its input schema. These are the tools of the first cut:

| Tool | Same action as | Sends or submits |
|---|---|---|
| `list_jobs` | Discover's list | No |
| `get_application` | An application's detail | No |
| `record_application` | Add application | No |
| `update_application_state` | Moving a card on Applications | No |
| `apply` | Apply now | Yes, under "Apply on its own" |
| `ask_referral` | Apply with referral | Yes, under the referral switches |

These 4 facts make it harder:

- **ChatGPT Desktop.** An open bug says its local stdio tools are found and then not offered in chat ([openai/codex #38162][u-codex-bug]). ChatGPT support is unproven until it closes.
- **Remote doors.** ChatGPT on the web and the Claude and ChatGPT phone apps reach only remote MCP servers. The maintainer decided on 2026-12-22 that the app is agents first, so a remote door comes too. It starts in v0.1.1 with a secret connector link per machine, and a managed user connects through their sign-in instead ([decision][u-decisions]). A managed user's data already passes through our server. Until 2026-12-22 this bullet said "the door stays local".
- **Prompt injection.** An outside agent reads pages and mail the app never sees, and any of them can tell it to call a tool. So every tool that sends or submits obeys the same switches as Casey, and Activity names the caller on every row.
- **A new dependency.** `rmcp` is a new crate, so it needs a plan in a spec and a "go".

Study S8 found that Claude Code and Hermes Agent start a local MCP server today ([evidence][u-s8]).

**What a skill alone can't do.** A skill runs inside an agent session. When the session ends, nothing watches the queue, settles an unconfirmed submit or reads the mailbox. So a skill is a door onto the app, and the app keeps the durable work (Hypothesis).

### 10.4 When the computer sleeps

**The need.** A desktop app works only while the computer is awake, which makes [N1][n1] its weakest need ([section 10.1][s10.1]). In career-ops's Discord, 5 messages asked for work that runs while the computer is off or asleep, or from a phone, such as "make the job scan work over cloud so my system doesn't need to be awake" [[E32]][ev32-careeropsdiscordmd]. The question has 4 parts: idle sleep while work runs, the screen lock, work scheduled while the computer sleeps, and work that sleep cuts off.

**What the operating system allows.**

- **Idle sleep can wait.** On macOS, an app holds a power assertion of type `PreventUserIdleSystemSleep`, as `caffeinate -i` does, and idle sleep waits while it holds it. The display still sleeps. The assertion doesn't stop a sleep the candidate chooses, such as closing a laptop's lid with no external display (Hypothesis, not measured). Windows has `SetThreadExecutionState` and Linux has `systemd-inhibit` for the same job (Hypothesis, not measured).
- **The screen lock and a sleeping display don't stop the work.** The lab locked the screen for 11 minutes, with the display on for 7 and asleep for 4. The off-screen window ([R2f][arm-r2f]) and the tabs with focus emulation ([R1fe][arm-r1fe]) ran at full speed the whole time (Fact (lab) [[E17]][ev17], [section 15.10][s15.10]).
- **A sleeping computer runs none of the app's code.** A macOS job scheduled with launchd's `StartCalendarInterval` runs once when the Mac wakes, if its time passed during sleep. If the Mac was off, the job waits for its next time (Fact [[68]][r68]).
- **Waking the computer on a schedule needs root.** `pmset schedule wake` and the API behind it, `IOPMSchedulePowerEvent`, must run as root. So a scheduled wake needs the candidate's admin password once, for a helper that holds root (Fact (forum) [[69]][r69]). Whether a scheduled wake runs work on a laptop with its lid closed is unknown (Hypothesis).

**The decision (maintainer, [Q-SLEEP][q-sleep]).** Items 1 to 3 ship in v0.1. Item 4 waits in [`spec.md`][spec], row B1, for its test.

1. **Awake while work runs.** While an operation runs, or is ready to run now, the app holds the idle-sleep assertion, and the display may sleep. Work scheduled for later holds nothing, so the computer sleeps between scans. A status line names what keeps the computer awake, such as "Keeping your Mac awake: 3 applications running", with a button that stops it. A setting chooses always, only on power, or never, and always is the default.
2. **Catch up on wake.** When the computer wakes or the app starts, each scheduled job whose time passed runs once, not once per missed time. The app starts at login, so a restart loses no schedule.
3. **Sleep is a pause, never a failure.** On wake, the app waits for the network before it resumes. Every failure on [X27][x27]'s day 2 came from the local network ([section 15.9][s15.9]). A deadline counts only time awake. A form open across a sleep reads its page again before it types, because the site's session may have ended. A submit that was in flight at sleep is settled by reading ([section 5.7][s5.7]).
4. **A scheduled wake, later and opt-in.** A setting "Wake the computer for scheduled work" asks once for the admin password. It ships after a test of a closed lid on a laptop.

What the app can't do is run while the computer is off, or asleep with no scheduled wake. The phone companion keeps triage going in that time ([section 13.2][s13.2]). A hosted runner would remove the gap. It would also fill forms off the candidate's machine, which even v0.1.1's managed version doesn't do ([section 10.2][s10.2]).

## 11. The stack, measured

### 11.1 The UI stacks

The same screen, the same script, 1 Mac (Apple M4 Pro, macOS 26.6). "First frame" is the warm median time to the first drawn frame. Idle CPU was 0.0% for all (Fact (lab) [[E3]][ev3] [[E4]][ev4-readmemd101samescreens]).

| Stack | First frame | Memory after 8 s | Processes | Shipped size |
|---|---|---|---|---|
| SwiftUI, macOS only | 176 ms | 20 MB | 1 | 88 KB binary |
| Slint 1.18 | 132 ms | 82 to 121 MB | 1 | 7.5 MB binary |
| Qt 6.11 Quick | 298 ms | 69 MB | 1 | 83 MB `.app` |
| Tauri 2.12 | 478 ms | 82 to 85 MB | 4 | 4.4 MB binary |
| Electron 44.9 | 288 to 675 ms | 103 to 107 MB | 4 | 289 MB `.app` |
| Qt 6.11 WebEngine | 598 ms | 240 to 246 MB | 2 | 296 MB `.app` |

SwiftUI, Slint and Qt Quick drew a first frame in 300 ms or less, and Tauri took 478 ms on a trivial page. Tauri and Slint shipped under 10 MB, and Electron and Qt WebEngine shipped over 280 MB. A prototype ran the real launch path: it opened the store, read every job's list columns and drew the Discover list. Tauri showed the list with data in a median of 418 to 482 ms, at 1,000 and at 10,000 jobs. That needs a covering index on the list columns. Without the index, 10,000 jobs took 1,529 ms. About 340 ms passes before the page can ask for data, so Tauri can't reach 300 ms by tuning the store. Idle, the app used 104 to 122 MB and 0.0% CPU ([launch and usage](https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-launch-and-usage/README.md)).

**No fixed targets (Decision, maintainer, [Q-LAUNCH][q-launch]).** The app has no launch, size or memory target. A number chosen before any measurement only rules stacks in or out. It could also cut a feature the candidate needs, to meet a guess. The architecture step compares the measured speed, memory and size of each candidate stack that does every job the app needs, and picks the best trade. From then on, CI records each number on every build and fails a build that is more than 20% worse than the last release ([section 19.2][s19.2]).

### 11.2 The browser engines

Each setup opened the same 6 pages on a fresh profile (Fact (lab) [[E4]][ev4-readmemd4thebrowsermea]):

- **Real Chrome, with a window, passed every bot-check page** and matched a person's values. Its TLS handshake is the only one that matches Chrome.
- **Electron and Qt are 1 TLS extension short of Chrome** (`trust_anchors`, which Chrome sends from about version 141). They also carry "Chromium" brands and no Widevine, Chrome's video-rights module.
- **WKWebView looks like Safari at every layer.** It has no CDP, so its clicks are untrusted page events.
- **Stock headless Chrome was blocked** at Indeed, Glassdoor and SmartRecruiters.
- **A plain HTTP client looks like no browser.** A lean client that fetches pages for discovery needs a TLS stack that copies Chrome's, or it goes through the browser ([L4][l4]).

### 11.3 Chrome, its version and its updates

No Chrome version avoids detection by itself. **The decision (maintainer, [Q-CHROME-ONLY][q-chrome-only]).** v0.1 requires Google Chrome, reads its version at start, and asks the candidate to update below a minimum. v0.2 adds every Chromium browser, such as Edge, Brave, Arc, Opera and Vivaldi, because they speak the same CDP. From v0.2, the app uses the candidate's default browser. If the default browser isn't Chromium, the app asks the candidate to install Chrome, and waits. This rests on 1 Hypothesis: the browser driver works only on Chromium. **X40 tested the other half on 2026-11-04 (Fact (lab) [[E41]][ev41]).** The lab's own CDP client drove Brave 151, Edge 156, Opera 155 and Vivaldi 8.2 as it drives Chrome 156, on a fresh profile and a local page. On all 5, it read the page in an isolated world, typed "Ab3#" with trusted events and read it back, set a file on a file input, turned on focus emulation and took a screenshot. `navigator.webdriver` read false on all 5. Arc 156 failed: on a fresh profile it opens no window until the candidate signs in to an Arc account, and its `Target.createTarget` timed out. Edge's first launch after install did not open its debugging port in time, and its second launch opened it in 4 s. Chrome ships a new stable version every 2 weeks since Chrome 153 [[24]][r24], so the driver's tests run on each release. Chrome had 66.98% of desktop browsing worldwide in October 2026 [[25]][r25]. Chrome 136 and later ignore the remote-debugging switches on Chrome's default profile folder [[18]][r18], and Chrome 155 crashed in 4 of 8 fresh-profile launches without `--no-first-run` ([L16][l16]).

### 11.4 VPNs

A commercial VPN replaces the candidate's strongest place signal, a home IP with history, with one of the weakest. Over a VPN, Cloudflare challenged the lab's Chrome at 6 to 8 job boards that loaded from home, and every ATS page still loaded ([L13][l13]). The IP databases disagreed on where 1 exit was: Frankfurt in 1 database, Delhi in 5 ([L15][l15]). A study of 62 VPN providers found 5% to 30% of servers outside their advertised country [[51]][r51].

So a VPN helps no part of the flow. The app detects a VPN or hosting exit and tells the candidate what it measured before it runs discovery, applies or LinkedIn work. It never refuses, because the candidate's choice wins.

### 11.5 The LinkedIn module boundary

v0.1 ships the LinkedIn code inside the binary ([section 19.4][s19.4]). If it moves out later, a separate signed program adds 8.4 microseconds per round trip over stdin and stdout, and a WebAssembly component adds 10 ns per host call (Fact (lab) [[E4]][ev4-readmemd123doesasepara]). A LinkedIn step takes seconds, so the boundary is under 1 part in 100,000 of the work.

### 11.6 The plans

A plan is 1 whole stack: what draws the UI, where the core runs, and how the 2 talk. Every plan drives the candidate's Chrome over CDP for LinkedIn, because LinkedIn ended the session in Electron and WKWebView within 10 s ([section 7.4][s7.4]). Every plan but "Electron fills forms in its own Chromium" and "fyj-browser" drives Chrome for the employers' forms too. No plan is chosen (Decision, maintainer). The docs name a library only under the plan it belongs to.

| Plan | UI | Core | UI to core | Measured so far |
|---|---|---|---|---|
| "Tauri + React + Rust" | React and TypeScript in the system webview | Rust, in the same process as the Tauri shell | Tauri commands and events | First frame 410 to 478 ms on a trivial page, 104 to 122 MB idle, 4.4 MB binary ([section 11.1][s11.1]). The specs were drafted for this plan. The old app, also a Tauri shell, raised macOS dialogs for Photos and Apple Music on its first scan. Its Python backend raised none when run alone, so WKWebView is the leading suspect (Hypothesis, old app S-C51 [[E1]][ev1]) |
| "Tauri + sidecar" | As above | A separate process, in Rust or another language | A local channel, such as stdin and stdout or a socket | The old app's shape, with a Python sidecar: 237 MB of backend and about 23,000 lines of seam ([section 3.2][s3.2]) |
| "Electron" | React and TypeScript in Electron's own Chromium | Node.js in Electron's main process, or a Rust library loaded into it | Electron's IPC | 289 MB `.app`, 103 to 107 MB after 8 s ([section 11.1][s11.1]) |
| "Electron fills forms in its own Chromium" | As "Electron" | As "Electron", and the employer's forms open in Electron's own browser windows, not the candidate's Chrome. LinkedIn still goes through Chrome | Electron's IPC | No form run. Electron is 1 TLS extension short of Chrome and carries "Chromium" brands ([section 11.2][s11.2]), so a site sees a browser that isn't Chrome |
| "Complete Rust, drawn" | A Rust toolkit that draws its own pixels: Slint, iced, egui, GPUI or Xilem | Rust, 1 process | Plain function calls | No toolkit drew all 13 languages and also had a screen reader interface ([section 11.7][s11.7]) |
| "Complete Rust, webview" | Rust that renders HTML in the system webview, through Dioxus or Leptos | Rust, 1 process | Plain function calls, or Tauri's | Not prototyped. Dioxus desktop opens its window with wry and tao, the same 2 crates Tauri uses (Fact, `packages/desktop/Cargo.toml` at Dioxus v0.7.10), so its text, languages and screen reader support are the webview's, as in "Tauri + React + Rust". Leptos compiles to WebAssembly and runs on the desktop inside Tauri |
| "Native per OS" | SwiftUI on macOS, and a native toolkit per other OS | Rust, as a library | A foreign function interface | SwiftUI: 176 ms first frame, 20 MB ([section 11.1][s11.1]). 3 UI codebases |
| "fyj-browser" | The browser's own pages, or an extension the browser ships and trusts | Rust, built into the browser, run as WebAssembly in the extension, or a helper process the browser starts | Plain calls, extension messages or a local port | Not built. The maintainer proposed it on 2026-11-24. BrowserOS, an AGPL Chromium fork, is 396 MB on disk with 425 patch files ([section 8.3][s8.3]). Forms run in the fork's own windows, so the site sees the fork, not the candidate's Chrome ([AR14][ar14]) |

**What each plan costs and buys.** The numbers come from [section 11.1][s11.1] and [section 3.2][s3.2]. Who drives the forms is the same for every plan but 1: the core drives the candidate's Chrome over CDP, so the site sees the same browser under each plan.

| Plan | Size and memory | Languages to build in | What it buys | What it costs |
|---|---|---|---|---|
| "Tauri + React + Rust" | 4.4 MB binary, 82 to 122 MB idle, first frame 410 to 478 ms | Rust and TypeScript | 1 UI for 3 OSes, the React ecosystem, a core in 1 process with the shell | 2 languages and a type bridge between them. WKWebView may raise macOS permission dialogs (Hypothesis, the old app's S-C51) |
| "Tauri + sidecar", Rust | As above, plus a second process | Rust and TypeScript | A crash in the browser code can't take down the UI | A local channel to guard, and 2 processes to start, stop and update |
| "Tauri + sidecar", Python | The old app's backend was 237 MB | Rust, TypeScript and Python | Python's browser and model libraries | The old app's shape: about 23,000 lines of seam, and its Applier sent 0 of 8 real forms |
| "Electron" | 289 MB `.app`, 103 to 107 MB idle, first frame 288 to 675 ms | TypeScript, or Rust loaded into Node | A Chromium the app controls, the same on every OS | The largest download measured, and every update ships a Chromium |
| "Electron fills forms in its own Chromium" | As "Electron" | As "Electron" | No dependency on the candidate's Chrome for forms | A browser a site can tell from Chrome, and no aged profile. Unmeasured on any form |
| "Complete Rust, drawn" | Slint: 7.5 MB, 82 to 121 MB, 132 ms | Rust | 1 language, the fastest first frame measured | No toolkit drew all 13 languages and had a screen reader interface ([section 11.7][s11.7]) |
| "Complete Rust, webview" | Close to Tauri's, unmeasured | Rust | 1 language on the same webview | Fewer UI parts to reuse. Not prototyped |
| "Native per OS" | SwiftUI: 88 KB, 20 MB, 176 ms | Rust and 1 UI language per OS | The smallest and fastest UI measured | 3 UI codebases |
| "fyj-browser" | BrowserOS's size, about 400 MB, unmeasured for ours | Rust, TypeScript, and C++ patches to Chromium | 1 install and 1 codebase for app and browser. The candidate's Chrome and screen stay untouched. The fork's TLS is Chrome's when it follows each release | A Chromium rebuild and release every 4 weeks on 3 OSes. A new browser profile with no aged cookies. It reopens the v0.1 Decision that forms run in Google Chrome ([section 11.3][s11.3]) |

**What "Complete Rust, webview" changes against "Tauri + React + Rust" (Estimate).** Both draw in the same system webview, so the window, the text, the languages and the macOS permission dialogs are the same. 3 things differ:

1. **1 language.** The UI is Rust, so the core's types reach the UI with no generated TypeScript, and the toolchain has no Node or npm. That removes [spec 1][spec01]'s codegen step.
2. **Fewer UI parts to reuse.** The resume editor ([spec 4 T4.5][spec04]) and the old app's round-trip tests are TypeScript. Under Dioxus or Leptos the app either calls a JavaScript editor from Rust or writes one.
3. **Where the UI code runs.** Dioxus desktop runs the UI's Rust natively and sends each change of the page to the webview as a message. Leptos runs it as WebAssembly inside the page, which adds the size and load time of the WebAssembly file. Neither has been measured on the Discover list.

So the Rust webview plans trade the React ecosystem for 1 language, with the same webview underneath. They don't fix any defect the webview has.

**Lean.** "Tauri + React + Rust" 50%, "Complete Rust, webview" 20%, "Native per OS" 10%, "fyj-browser" 5%, "Tauri + sidecar" 5%, "Electron" 5%, "Complete Rust, drawn" 5%. "fyj-browser" takes 5% from "Tauri + React + Rust" until the lab runs our loop in BrowserOS ([the submit methods doc, experiment 2][sm-11]). The 5% for "Electron" splits as 4% when it drives Chrome and 1% when its own Chromium fills the forms. That 1% rested on "no form has run in it", which no longer holds: the Electron applier app sent 20 of 25 forms by 2026-12-02. [Section 11.8][s11.8] weighs where the form fills, and these Leans get re-weighed after stage 1 of the submit plan.

### 11.7 A UI drawn in Rust, and the 13 languages

The maintainer asked on 2026-11-04 whether plan "Complete Rust, drawn" can carry the 13 languages. A webview gets Arabic's right-to-left order, Hindi's vowel signs and CJK fonts from the operating system. A toolkit that draws its own text has only its own text code. The lab drew the same 13 lines and 1 mixed Arabic and English field in 5 toolkits, and read the Arabic back with macOS Vision against Chrome 156 (Fact (lab) [[E38]][ev38]):

| Toolkit | Wrong or missing | Screen reader (AccessKit) | Text field |
|---|---|---|---|
| Slint 1.18.1, both renderers | Hindi's vowel sign "ि" drawn after the consonant. "Ś" and "Ó" lost their accents | Yes | Yes |
| iced 0.14.0 | A right-aligned Arabic line drew nothing, and drew correctly inside a right-aligned container | No | Yes |
| egui 0.37.0 | Arabic words in source order from left to right, so every Arabic line reads backwards | Yes | Yes |
| GPUI 0.2.2 | Nothing wrong in the 13 lines | No | No, built by hand |
| Xilem 0.4.0 | Japanese lost its kanji, Chinese drew nothing, and "88" drew as boxes inside Arabic | Yes | Yes |

**Outside reports.** Each toolkit's own issue tracker holds the same defect for egui, iced and Xilem. egui's bidirectional text request has been open since 2021, iced's accessibility request since 2020, and Xilem's blank Chinese and Japanese on macOS was closed in 2025 as an upstream font defect, before 0.4.0 shipped. Zed's own GPUI has accessibility work that the crates.io release 0.2.2 may lack. No report matches Slint's Hindi and accent defects ([[E40]][ev40] section 1).

**What it means (Estimate).** No toolkit passed every check. iced draws every language with 1 workaround and lacks a screen reader interface. Slint has the interface and draws Hindi and Polish wrongly. So plan "Complete Rust, drawn" costs either a fix in a toolkit's text code or a gap in accessibility. Beyond text, it rebuilds the Daylight design's HTML and CSS screens in toolkit code, and writes a rich text editor for the resume ([spec 4 T4.5][spec04]), because no toolkit above ships one. Plan "Complete Rust, webview" keeps the webview's text, and was not prototyped. The test covered 1 machine and macOS only, and typed nothing into the fields.

### 11.8 Where the form fills, against the applying findings

The plans of [section 11.6][s11.6] differ most in where the employer's form fills. 4 findings of 2026-12-02 bear on it, and none settles it yet:

1. **The form should fill in the app's own window** (maintainer, 2026-12-02). A window that comes to the front takes the screen, even while code fills it and the cursor stays free. A separate browser window does not show that findsyoujobs opened it, or whether the loop controls it now or waits on purpose ([the app's own window][sm-window]).
2. **findsyoujobs may be a harness, not only a skill.** If Haiku with the full loop matches Opus, the loop itself is the product, and the candidate's own agent calls it over MCP ([X73][sm-x73]). The loop then lives in a core that every shell and every agent can call, apart from any window. <!-- voice-ok -->
3. **LinkedIn ended sessions in Electron and WKWebView within 10 s, and copies in Chrome kept working** ([section 7.4][s7.4]). Headless Chrome is Chrome, so F5 is the shape expected to hold the LinkedIn session (Hypothesis until the runs). Every shape in the runs is tested on LinkedIn too, and a session that ends is a result row ([X74][sm-x74]).
4. **Polar is a native shell around a bundled Chromium.** Its SwiftUI app starts a helper app that holds Chromium 150.0.7871.24, and talks to it through Mojo, Chromium's message system ([submit methods, X72][sm-x72]). No plan in section 11.6 had that shape.

The shapes for the form, side by side. The sends come from [`attempts.csv`][attempts-csv] on 2026-12-02. The hosts ran different job mixes: 13 of the Electron app's 25 attempts were Workable forms, for example. So the sends compare job mixes, not hosts, until stage 1 of the submit plan runs them on matched jobs ([X72][sm-x72]).

| Shape | Plans it fits | The form's window | Sent of tried | Against it |
|---|---|---|---|---|
| F1. The candidate's Chrome over CDP, on the app's own profile | "Tauri + React + Rust", both "Complete Rust" plans, "Native per OS" | A second window, Chrome's, with no panel. Moved off screen to x = -2400, it still came to the front for about 1 s at each launch ([X26][x26]) | Chrome 156 under x44: 362 of 571. The Rust app, step 1: 10 of 12 | Fails finding 1 |
| F2. Electron's own Chromium, a view in the app's window | "Electron fills forms in its own Chromium" | Inside the app, beside its panel | The Electron applier app: 20 of 25 | A 289 MB app. 1 TLS extension short of Chrome, with "Chromium" brands ([section 11.2][s11.2]). Every update ships a Chromium |
| F3. The system webview, a view in the app's window | "Tauri + React + Rust", "Complete Rust, webview" | Inside the app | WKWebView in the Rust app: 8 of 15 | Safari at every layer, with no CDP. A file input's events reach the page as untrusted. Each OS has a different webview |
| F4. A bundled Chromium in a helper process, drawn in a native or Tauri window | None yet. Polar's shape. CEF, the Chromium Embedded Framework, is the known library for it (Hypothesis: not measured here) | Inside the app | Not run | Polar's whole app is 412 MB. A Chromium to update every 4 weeks. Embedding it is new work under any plan |
| F5. Headless Chrome, its frames shown in the app on request (M3b) | Any plan. [Spec 09][spec09] is this shape in a Tauri app | No window. The app shows frames when the candidate opens the view | Headless Chrome with headed Chrome's user agent: 2 of 3. No run has used frames in a Tauri window | 3 runs only. Stock headless was blocked at Indeed, Glassdoor and SmartRecruiters ([section 11.2][s11.2]). The candidate cannot edit the page mid-fill. Spec 09's take-over and the maintainer's nudge are both unbuilt |
| F6. fyj-browser, the app inside a Chromium fork | "fyj-browser" | The fork's window is the app's window | Not run. BrowserOS neo under Claude Code stands in: 36 of 46 | A Chromium rebuild every 4 weeks on 3 OSes ([AR14][ar14]) |

**The core under every shape.** Finding 2 holds whichever shape wins. The loop, the ATS code and skills, the facts and the ledger live in 1 Rust core with 1 path per action ([section 19.1][s19.1]). The window calls the core in process. An MCP server exposes the same actions to the candidate's agent. The same core runs with no window on a cloud agent's machine (V4). Between shapes, only the form's host changes, and the loop already reaches every host through the same 23 CDP calls: the Electron app passes them through `webContents.debugger`, and the WKWebView host answers them itself ([X70][sm-11]).

**What would settle it.**

1. [X74][sm-x74]: F2, the Electron applier app, against F5 in a Tauri window, on matched jobs, by the 3 ranks. It covers every ATS family and job board the lab has named, LinkedIn included, in India, Australia, Germany and the United States, at 10 sends per host per stratum. The F5 host is unbuilt.
2. Stage 1 of the submit plan: Chrome, the Electron app and the Rust app's headed Chrome on matched jobs, by the 3 ranks. That is a different question from X74.
3. A record in each run's row of whether the form's window ever came to the front. No run records it yet.
4. A prototype of F4: a Tauri or native window that holds a bundled Chromium view, driven by x44's CDP calls. It gets deleted after the measurement.

**The maintainer's lean, 2026-12-03: F5 in a Tauri app.** The reason is LinkedIn: a blocked LinkedIn account costs the candidate the most, and signed out, LinkedIn hides the employer's apply URL ([section 4.3][s4.3]). F2 and F5 both stay in X74 at the same coverage, and no shape is deleted.

The 2 shapes differ in how the candidate corrects a fill. In F2 the form is a live page, so a person can click into it mid-fill, though the Electron app does not pause its loop for that. In F5 the candidate sees frames, and the maintainer's proposed correction is a nudge: a short note from the candidate that the running loop takes and acts on. The nudge is unbuilt ([submit methods, section 4][sm-lean]).

**The agent's lean of 2026-12-02, for where the form fills.** F2 30%, F4 25%, F1 20%, F3 10%, F5 10%, F6 5%. F2 led as the only shape inside the app with sends on real forms, and F4 gives F2's window without Electron's UI runtime. This line predates the maintainer's lean and its LinkedIn reason, and X74's numbers replace it.

## 13. Casey, the phone and workspaces

### 13.1 Casey, the chat agent

Casey is a chat window that floats at the bottom right of every screen, as design 2a draws it ([`specs/ui.md` section 4.6][ui-4.6]). It can do anything the UI can, and it can drive the browser the candidate is watching. When the candidate opens the browser view, Casey docks beside it, so the chat doesn't cover the page Casey is driving (Decision, maintainer, 2026-11-04). An earlier version said "a chat panel docked beside the browser view", which the design never drew. The candidate types "find 20 backend roles in Bengaluru posted this week, score them, and apply to the top 5". On a form open in the view, the candidate types "fill this in" (Requirement, maintainer).

**How Casey behaves on screen (Decision, maintainer, 2026-11-04).** Design 2a and 2b draw it, and these rules come from them:

- **It floats, and a click outside collapses it.** The bubble sits at the bottom right of every screen. A click on it opens the window, and a click anywhere outside the window collapses it back to the bubble. The only exception is the browser view, where Casey docks beside it.
- **It reads the screen.** Each turn carries what the candidate is looking at: the screen, the selected job or card, the filters on and the state of the work on screen. So "why is this one a weak fit?" needs no explanation of which job. Casey can also move the candidate to a screen and do any action there.
- **It holds many chats.** Each chat is 1 piece of agent work with its own history and state, and several run at once. The chat list shows, per chat, Casey's avatar, the chat's name, a 1-line preview of the last message, the time, and a thumbnail of what the chat made, such as a tailored resume. The maintainer's reference is the chat list of HeyClicky, a desktop agent app.
- **It wears the workspace's color.** Casey's body takes the color of the workspace on screen ([section 13.3][s13.3]).

- **Its tools are the actions.** Every action declares its input and output types, its cost class (free, model spend, LinkedIn limit, application), whether it can be undone, and a 1-line description. So Casey can do nothing a button can't, and every new button is a tool at once. The same list serves the MCP door ([section 10.3][s10.3]).
- **Browser tools.** On the profile the view shows: observe the page, click, type, choose an option, upload a file, navigate and read text. They run on that profile's lane with the same deadlines and settle rules as everything else ([section 19.7][s19.7]). Observe returns the page as a tree of elements with short IDs that expire on the next observe, plus a screenshot when the model accepts images. An action on an expired ID fails with a coded error, and Casey observes again.
- **The core enforces autonomy.** With an autopilot switch off, the dispatcher refuses the call and Casey says so in the chat, naming the switch that would allow it. No card asks for a click: v0.1.0 has no manual approve step ([section 18.1][s18.1], maintainer 2026-12-14, [spec 13 R13.6][R13.6]).
- **It shows the cost first.** Before a plan that spends money or leaves the machine, Casey states what it costs.
- **It runs on the candidate's own LLM.** The model replies with 1 JSON object per step, a message or a message with 1 tool call, so every engine runs it, the logged-in CLIs included. The `claude` CLI has no native tool use, which is why the format is plain JSON. Every tool call is an operation in the runner, recorded with "requested by Casey", so it shows in the activity panel and the cost ledger, and a crash mid-plan leaves rows the candidate can retry.
- **Its chats stay on the machine.** Each chat is stored locally, and nothing leaves the machine except the calls to the candidate's own LLM.
- **It reads typed outcomes.** A send that reads `unconfirmed` is settled by the action itself before any retry ([section 5.7][s5.7]), so Casey never reads a raw error string.
- **What it declines.** Coding tests, take-home assessments, live interview answers, and any work after the submit ([`VALUES.md` item 3][values-items]).

### 13.2 The phone companion

The candidate triages jobs by swipe away from the desk: keep or skip, offline, synced back to the desktop. The phone records decisions, and the desktop does the work and stays the only source of truth ([spec 14][spec14]). The phone needs the desktop only to sync. It keeps a copy of the job list and records swipes offline.

**The decision (maintainer, [Q-MOBILE-SYNC][q-mobile-sync], changed 2026-12-14).** v0.1.0 has no phone app and no sync. v0.1.1 adds the phone app with 2 sync routes:

1. **The same network, with QR pairing.** The desktop shows a QR code that holds its local address, its port and its certificate fingerprint ([R14.3][u-r14-3]). Only a scan pairs, so no typed code exists. While both devices are on 1 network and the app runs, a swipe reaches the desktop in seconds.
2. **Our sync server, optional ([R14.14][u-r14-14]).** It relays only data that is end to end encrypted, so it can't read the candidate's data. It syncs away from home. In v0.1.1 it stores nothing: it passes a record only while both devices are connected, and a swipe made while the desktop is off waits on the phone (maintainer, 2026-12-22).

Until 2026-12-14 this section said "v0.1 has 2 sync routes", the second "a folder in the candidate's Google Drive". The maintainer replaced Drive with our relay when v0.1.1 got a server.

The design handles these cases (Requirement):

- **2 writers on 1 record.** The phone appends swipe records, and the desktop writes the job list. No 2 devices write 1 record.
- **1 swipe that arrives twice,** over both routes or after a retry. Each record carries a unique ID, and the desktop applies an ID once.
- **A swipe on a job that changed.** The desktop stays the only source of truth. It applies the swipe if the job is still open, and otherwise marks the swipe stale on the phone.
- **The data on our server.** It is encrypted with the pairing key, so the server holds nothing readable without a paired device.

The phone sorts jobs only: keep runs Apply with referral, and skip trashes the job ([R14.8][u-r14-8]). Applications and Casey stay on the computer. The screens are in [section 19.8][s19.8].

### 13.3 Workspaces, in v0.1.1

**The need ([Q-MULTI-RESUME][q-multi-resume]).** A candidate who targets 2 kinds of role needs each job scored against the right resume. 4 messages in career-ops's Discord asked for this [[E32]][ev32-careeropsdiscordmd]. A workspace also lets the candidate try another LLM, other scan filters, another master resume or other places beside the search that runs (maintainer, 2026-11-04).

**The model (Decision, maintainer, 2026-11-03).** A workspace is 1 job search: its master resume, titles, places, salary, score bar, facts, answer memory ([section 5.4][s5.4]), sources and scan schedules, settings, LLM providers and models, accounts, mailbox, jobs and applications. All workspaces belong to 1 person, who may run a Backend search and a Data search side by side. The app holds at most 5 workspaces at a time. The word is "workspace" because "profile" already means a Chrome profile in this doc ([section 22][s22]).

**1 person per install (Decision, maintainer, 2026-11-04).** The app serves 1 person. If 2 people share 1 computer, each signs in to their own OS user account, and each account has its own app data. The app keeps its data in the OS's per-user app data folder: `~/Library/Application Support` on macOS, `%APPDATA%` on Windows, and `$XDG_DATA_HOME` (by default `~/.local/share`) on Linux. Step 1's framework names the folder inside it. On macOS and Windows, another OS user can't read that folder by default. On Linux, that depends on the home folder's permissions, so the app creates its folder with mode `0700`, readable only by its owner. That is 1 call when the folder is made, and Windows needs nothing (Decision, maintainer, 2026-11-04). This replaces the earlier model, in which 2 people shared 1 install with 1 workspace each.

**What independent means.** A workspace's data is its own, and no workspace reads another's. Each workspace runs its own sources and scans, and has its own settings screen. A job saved or applied to in 1 workspace still shows in another workspace that finds it. All workspaces use 1 browser profile, as "1 browser profile for every workspace" below says.

This replaces 2 earlier models. The first had workspaces share facts, with 7 conflict rules and a "save in the other profile" button. The second scored each job against several resumes inside 1 workspace. The maintainer rejected both as more than the need.

**Where the candidate switches (Decision, maintainer, 2026-11-04, changed by the canvas of round 2).** The sidebar's bottom row holds Usage and Settings. From v0.1.1 the workspace's Casey and name join that row, and a click opens Workspaces. Workspaces lists every workspace with a "New workspace" button. Each row has a "..." menu with Clone and Delete. The logo at the top of the sidebar opens nothing. Until 2026-12-22 this paragraph described an account button whose menu held Settings, Usage and Workspaces.

**Names and colors (Decision, maintainer, 2026-11-04).** A new workspace's name defaults to its first title and place, such as "Backend engineer, Bengaluru", and the candidate edits it at the end of the onboarding. A clone is named "Clone of " and the first workspace's name. Each of the up to 5 workspaces gets 1 of Casey's 5 body colors: tan, slate, sky, rose and olive (`Mascot.dc.html`). The logo, the account button, Casey's bubble and the app's Dock icon all take the color of the workspace on screen. On macOS an app sets its Dock icon while it runs through `NSApplication.applicationIconImage` (Fact [[76]][r76]). How Windows and Linux show it is open.

**Switching workspaces.** A switch works like a change of signed-in user (maintainer). The app closes every screen of the current workspace and opens the other workspace's own screens. A switch asks for no password, because each person uses their own OS user account ([Q-WORKSPACE-LOCK][q-workspace-lock], maintainer, 2026-11-04). Every workspace's scans and autopilot keep running, whichever workspace is on screen ([Q-PROFILE-RUN][q-profile-run]). An export holds 1 workspace ([section 19.6][s19.6]).

**Create or clone (Decision, maintainer, changed 2026-11-04).** A new workspace starts as a fresh install does. The app runs the whole onboarding again ([section 4.8][s4.8]): LLM providers and models, master resume, titles, places, filters, mailbox and every setting, each at its first-run value. So each experiment, such as another model or another master resume, gets a clean workspace. A clone copies the master resume, facts, answer memory, settings, LLM providers, models and keys, sources, schedules, accounts, mailbox and the scanned jobs not yet saved. The candidate then changes what differs. A cloned job that fails the new workspace's filters, such as its places or titles, stays stored and hidden. The app deletes it only through the usual job lifecycle, as the old app does with old unsaved jobs. A clone doesn't copy saved jobs, applications, tailored documents or history, because those belong to the first search. After the clone, the 2 workspaces change apart.

**1 browser profile for every workspace (Decision, maintainer, 2026-11-04).** Every workspace, new or cloned, uses the candidate's 1 aged browser profile. An aged profile is one with months of history and live sign-ins. The sites then see 1 person with 1 history, which is the truth. Which profile that is, the candidate's daily one or one of the app's own, is open in [section 12.6][s12.6]. The app shares the profile and never copies it. A copy is a second client with the same session cookies, and LinkedIn ended sessions copied into other engines ([L7][l7]). Workspaces that run at once take turns on the profile, as 2 flows on 1 profile do ([section 19.1][s19.1], rule 5). An aged profile also scores better at an invisible captcha. On a production reCAPTCHA v3 key, profiles with the aged lab profile's cookies scored 0.9 in 8 of 8 checks, and a fresh profile never did ([AS38][as38]). This replaces the agent's proposal that a clone start with a fresh profile and sign in again.

**The 1 thing workspaces share: outside limits (Decision, maintainer).** All workspaces reach LinkedIn through 1 browser profile and 1 account, so LinkedIn counts every workspace's invites against 1 account limit ([section 6.1][s6.1]). So the app keeps the limit counts of [section 7.9][s7.9] outside every workspace, 1 ledger per outside account. It keys each ledger by the account's own ID, read from the signed-in session. Every workspace's sends count against that 1 ledger, and the workspace screen says that all workspaces split the account's invites. All workspaces also run from 1 home IP, so a cap a site applies per IP counts the work of every workspace. The ledgers hold counts and times only, never another workspace's jobs or people.

**What workspaces add to storage and to applying.**

1. **A folder per workspace (Decision, maintainer, 2026-11-04).** Each workspace keeps its data in a folder of its own: its database, documents and logs. The browser profile and the limit ledgers sit in the app data folder, outside every workspace. No row carries a workspace key, and no query can join 2 workspaces. A clone copies files from 1 folder to a new one. v0.1's data becomes workspace 1's folder, with no migration. The storage engine itself stays open ([section 11][s11]).
2. **"Already applied" is a settled outcome (Requirement).** Both workspaces may apply to the same job. If both use 1 email, the ATS sees a second application from that email, and some ATSs then show "already applied" (maintainer). So the app records that page as "Already applied, outside this workspace", never as a failure to retry (Requirement, [section 5.7][s5.7]). Hypothesis, not measured: some ATSs accept the second application and keep it next to the first, or replace the first. The lab reads what Greenhouse, Lever and Ashby do on a second application from 1 email before v0.2 ships.

**Delete a workspace (Decision, maintainer).** The candidate can delete a workspace and all its data, permanently. The app first stops that workspace's scans and autopilot. Then it deletes the workspace's folder, its keychain items and mailbox tokens, and its phone files in the Drive folder ([section 13.2][s13.2]). The candidate confirms by typing "delete" (Decision, maintainer, 2026-11-04). An earlier version asked for the workspace's name. The app offers an export first ([section 19.6][s19.6]). Accounts on outside sites, such as a Greenhouse or LinkedIn account, stay, because the app can't delete them. The confirm screen lists them. The limit ledgers stay, because the outside account still counts the sends it made. The browser profile and its sign-ins stay, because the other workspaces use them.

**When workspaces come (Decision, maintainer, 2026-11-18).** Workspaces come in v0.1.1, not v0.2. The v0.1 series reaches every feature the maintainer wants on its own. v0.2 only splits the modules and makes them open source for good.

**What v0.1 keeps for this.** v0.1 has 1 workspace, with no create, clone, switch or delete. It keeps all of that workspace's data under 1 folder, so v0.1.1 adds workspaces by adding folders. The sidebar keeps an empty place where v0.1.1's workspace switcher goes, so v0.1.1 changes no layout.

### 13.4 Casey on any job board, with a general browser loop

**The feature (Decision, maintainer, v0.2, confirmed 2026-11-04).** The candidate clicks 1 button, such as "Indeed auto-apply", and the app applies on that job board to every job that meets a set bar, with the right documents and details. No job is scraped into the app first. Casey can start the same run. People already point general agents, such as OpenClaw and Hermes Agent, at their signed-in LinkedIn, Indeed, Naukri and Seek, and let them apply. Some setups tailor a resume per job and some don't, and few keep a record that settles each submit ([X34][x34], below). The idea is that Casey does the same on any job board, with the app's tailored documents, and every application lands in the app's tracker with its state. [AS34][as34] is the assumption this tests.

**The premise behind the per-board plan.** The discovery plan of [section 4][s4] reads each job board with code written for it, because a program reading the job boards was expected to get blocked ([AS1][as1]). [X27][x27] and [X30][x30] narrowed that: real Chrome read LinkedIn's signed-out tier and 4 job boards with 0 blocks (sections [4.3][s4.3] and [4.4][s4.4]). So detection no longer forces per-board code. Cost per page, reliability, settling each submit and the record still decide it.

**Who does this today.** The tools below are the ones the project found on 2026-10-30. None of their numbers counts applications:

| Tool | What it does | Numbers | Source |
|---|---|---|---|
| OpenClaw's "job-auto-apply" skill | Searches LinkedIn, Indeed, Glassdoor, ZipRecruiter and Wellfound, writes a cover letter per job, and fills forms. Its page says it "activates on its own" and names no dry run | About 6,000 downloads and 28 stars on its catalog page, no date. A listing's claim, not a finding | Fact (vendor) [[73]][r73] |
| A LinkedIn Easy Apply skill for OpenClaw | Playwright in a profile the candidate signs in to once. 1 fixed resume, with the model answering screening questions. Submission logging, and a confirmation asked of the candidate before each submit. Its repo holds only `SKILL.md`, so how it settles a submit is unknown | 0 stars | Fact [[74]][r74] |
| Hermes Agent | A general agent (MIT) that attaches to a live Chrome over CDP, or uses a cloud browser. No job-apply skill found | career-ops lists Hermes as 1 of its 12 supported CLIs | [[E5]][ev5] [[E32]][ev32-careeropsmd] |
| The census of 100 job tools | 46 submit for the candidate, 31 of them from the vendor's servers | Mentions counted on Reddit and X | [[E8]][ev8] |

**[X34][x34] counted the people who say so in public (Fact (user report) [[E34]][ev34]).** Reddit holds 14 threads across 7 agents that name the agent and applying, and X's top results hold 24 posts. They break down as follows:

- **10 writers report their own use, 6 with a number.** Comet sent "50 applications in under an hour" through LinkedIn Easy Apply. A Hermes setup sourced from Indeed and LinkedIn and applied "through direct ATS", 10 jobs a run. An OpenClaw user applied to "over 2,000 jobs" with "Nothing so far".
- **0 report a restriction.** 1 asks how to stop LinkedIn and Indeed "flagging your openclaw instance as a bot", and names no block seen.
- **0 say how a submit was confirmed.** 2 keep a record: a Google Sheet, and a work item per job.
- **The rest ask whether it works (8 threads), sell a tool (12 posts), joke (3) or are off topic (8).**

So people do apply on the job boards through general agents, with few blocks reported and no confirmation reported. "Many people" is not shown: 10 public reports is a floor, and private users don't post.

**Where a job board's Apply leads.** A job board's own apply flow is a short form inside the job board, with the job board's saved profile, 1 resume upload and a few screening questions. Many job board jobs lead off the job board instead:

- **LinkedIn.** 664 of 904 jobs apply on the employer's site ([X27][x27]). The other 240 showed no apply button signed out, so the Easy Apply share is at most 240 of 904 (Estimate).
- **Indeed, Glassdoor and Naukri.** Signed in, Apply led to the employer's page on 5 of 5 jobs on Indeed and on Naukri. Glassdoor showed a preferences dialog first, then the employer's page ([X30][x30]). Naukri files an application on its own record for each click ([AS32][as32]).
- **Seek.** Seek's own "Quick apply" form held 17 of 20 jobs ([X30][x30]). The lab sent 1 real Quick apply on 2026-10-30, after reading the review page.

So a job board's own flow covers part of each job board. The rest reaches the employer's form, where the Applier of [section 5][s5] already works.

**4 ways to build it.** Every way runs in the candidate's own job board account, so the account risk of [section 7][s7] applies to all 4.

| Way | What it is | For | Against | Measured |
|---|---|---|---|---|
| B1. Code per job board | 1 handler per job board's flow, and the model only for questions the code declines, as on employer forms ([section 5.5][s5.5]) | About $0 of model use a form where the code fills it [[E25]][ev25-roadmapmd64phase3model]. Each submit settles by reading a page the code knows | 1 handler to write and keep up per job board. A page change breaks it until someone fixes it | The old app's per-source code ([section 3.2][s3.2]). No job board flow |
| B2. A general loop | Casey's browser tools ([section 13.1][s13.1]), with the model choosing each step on any site. The core wraps it with the [X13][x13] guards, the settle rule and the account budget | Any job board on day 1, with no code to write. It adapts to a page change | Model spend on every step. A model can call a submit settled from a guess, so the core must read the result itself | [X12][x12]: general agents finished ATS forms in 2 to 10 minutes each, with token use not recorded. No job board flow |
| B3. The candidate's own agent | OpenClaw or Hermes drives the job board, and calls the app's MCP tools for the tailored documents, the facts and the record ([section 10.3][s10.3]) | Reaches the people who already run these agents. The app writes no job board code | The app sees only what the agent reports, so a submit settles only if the agent asks the app to read it. The agent's own browser setup sets the account risk | Not run |
| B4. Code first, the loop for the rest | B1 for job boards with a handler, B2 for steps the handler declines and for job boards with none | B1's cost where code exists, B2's reach elsewhere | 2 paths to test | Not run |

**Lean.** B4 40%, B2 30%, B1 20%, B3 10%.

**What the 4 goals say.** The goals are the ranked list in [`AGENTS.md`](../../AGENTS.md#what-the-maintainer-cares-about). Goal 1, loyalty to the candidate, asks for reach: more job boards mean more applications for the candidate. Goal 2 asks that no submit is reported from a guess, so B2 and B3 need the core, not the model, to settle each submit. Goal 3 asks for speed, and goal 4 for size. B2 adds no code per job board and adds model time per step. B1 adds code per job board.

**What it asks of v0.1.** It asks no architecture choice. Every architecture that runs the Applier's browser can run B2's loop, and B3 needs only the MCP door. It asks 2 things of rules v0.1 already has:

1. **1 path per action.** Casey's browser tools and the Applier use the same driver, guards and settle rules ([section 19.1][s19.1]). Then B2 is a new caller, not a second driver.
2. **The record takes any site** ([section 19.1][s19.1], rule 14). An application from a job board v0.1 never knew still lands in the tracker.

**The tests that would decide it.**

- **[X33][x33].** On LinkedIn Easy Apply, Seek Quick apply, Naukri and Indeed's own flow, apply to the same kind of job with B1 and with B2. Measure settled submits, minutes and model tokens per apply, and every risk signal per site. It sends real applications, so it needs the maintainer's go.
- **[X34][x34], ran.** The count above [[E34]][ev34]. A rerun with X's "Latest" tab and the Discord servers would raise the floor.

The maintainer confirmed on 2026-11-04 that a button per job board starts the run, and that Casey can start it. On 2026-12-22 the maintainer moved it from v0.2 to a possible v0.1.1. Which of the 4 ways builds it stays open until [X33][x33] runs ([Q-BOARD-AGENT][q-board-agent], [section 21][s21]).

## 19. The build

### 19.1 Rules that hold under any architecture

Each rule comes from a measured defect in the old app, or from a lab measurement where the rule names it (Requirement):

1. **1 path per action.** Every candidate action is 1 function in the core, taking and returning plain data. The UI, Casey, the MCP door, the phone sync and the tests call it through 1 dispatcher, which enforces the autonomy settings ([section 10.3][s10.3]).
2. **1 source of truth.** A derived value is computed, never stored beside its source.
3. **A boring schema.** A value that's filtered, sorted, joined or counted gets its own indexed column. A JSON column holds only payload read back whole. The old app traced 4 of 8 bugs to an ID kept inside JSON.
4. **A durable queue.** A scan, a scoring batch, a tailoring run, an apply and a send are each an operation: a database row written before any work starts. On startup, the runner marks a row that a crash left running as interrupted, so the candidate can retry it. Each operation records who asked: the candidate, Casey or a schedule.
5. **Declared resources.** Each operation declares what it holds: a model slot, a browser profile, a form slot, a CLI slot, an estimated cost. The runner starts it only when every one is free. 2 flows on 1 browser profile take turns, because mixed page loads on 1 account corrupt each other, as 4 LinkedIn flows did in the old app. The runner caps CLI calls by memory, because memory runs out first.
6. **Settle by reading** ([section 5.7][s5.7]).
7. **A deadline on every browser command.** Sized from its own work: a 262-character message takes about 45 s to type. Past the deadline the app kills that profile's Chrome, the action fails with the code `deadline`, and the next use relaunches Chrome.
8. **Crashes are events,** read from CDP's `Inspector.targetCrashed`, `Target.detachedFromTarget` and the end of the pipe, never from a poll.
9. **Errors reach the candidate as codes,** shown in 13 languages. A raw protocol string never reaches a screen.
10. **No polling.** The live view streams only while someone watches. The app's own processes use 0.5% of 1 core or less for a live profile nobody watches.
11. **The failure suite.** 11 tests each inject 1 failure into a real headless Chrome and check 3 things: the operation lands in a final state, the candidate sees a coded reason, and the next operation on the same profile works.
12. **Typed records at each trust boundary.** A page reader emits typed facts with their place on the page. A model returns a proposal with only the fields its task allows, and never a browser command. A validator checks the proposal against the candidate's facts and settings. Only the dispatcher turns it into an action, and only the executor sends it. A test proves that page text and model text can't change a setting or start a send [[E31]][ev31].
13. **Guards wherever the candidate can touch the page.** A run in a window the candidate can also use logs every input it sends, pauses on input it didn't send, pauses on a closed tab or a navigation it didn't ask for, and reads every field back before the submit. [X13][x13] measured all 4 ([section 8.4][s8.4]).
14. **The record takes any site.** An application row names its site and the form's address as data, never as 1 of a fixed list of known ATS families or job boards. So an application from a site the code never knew still lands in the tracker ([section 13.4][s13.4]).
15. **Logs at 4 levels (Decision, maintainer, 2026-11-09).** The app logs at DEBUG, INFO, WARN and ERROR, and the candidate reads the log in the app. A rare case, such as 1 mail that matches 2 applications, is logged before it is designed for. v0.1 keeps the code simple and studies the logs from the pilot. A log never holds a password, a cookie or an API key.

### 19.2 Budgets and the done bar

CI measures size, launch time, memory and idle CPU from the first commit. No measure has a fixed target ([section 11.1][s11.1], [Q-LAUNCH][q-launch]). A build fails when a measure is more than 20% worse than the last release's. The old app's numbers are the baseline, and the best measured stack so far shows what is reachable.

| Measure | Old app | Best measured so far |
|---|---|---|
| macOS size, per CPU architecture | 252 MB `.app` | Tauri, 4.4 MB binary ([section 11.1][s11.1]) |
| Launch to a list with data | 1.0 to 1.24 s for the backend alone | Tauri, 418 to 482 ms at 1,000 and 10,000 jobs ([section 11.1][s11.1]) |
| App idle memory, without Chrome | 190 to 208 MB | Tauri, 104 to 122 MB ([section 11.1][s11.1]) |
| Idle CPU of 1 live browser profile nobody watches | 12.6% of 1 core | Not measured. [Section 11.1][s11.1]'s 0.0% is each UI shell idle with no browser |

A step is done when all of these pass (Requirement):

- Format, lint and tests on macOS, Windows and Linux in CI.
- Test first, always (maintainer). The hook [`.claude/hooks/tdd_gate.py`](../../../.claude/hooks/tdd_gate.py) blocks an agent's code edit until a test file changed and the tests ran. CI's [`tdd_check.py`](../../../.github/scripts/tdd_check.py) fails a pull request that changes code with no test change.
- Every test suite holds bad data and broken workflows: malformed input, a missing field, a step out of order, a crash between 2 steps, a site that answers with an error. A test names the bad case it rejects.
- Mutation testing runs on the changed code: cargo-mutants for Rust, StrykerJS for TypeScript. A mutation tool changes 1 line at a time, and a change that no test catches fails the build, unless the pull request says why it can't matter.
- End-to-end tests drive the real app window through the OS accessibility API, with the release code plus test seams (maintainer, 2026-12-22, [`test.md` section 6.1][test-61]). Every changed screen gets a screenshot.
- A change to the Applier's code merges only after real submits on real ATS forms pass on its commit ([`test.md` section 5][test-5]).
- The browser failure suite passes against real Chrome on test pages.
- CI inputs are local: recorded responses, a fake LLM engine, test pages.
- Every feature that touches a site runs on the real site before it counts as done, auto-submit included (maintainer).
- The built app launches clean on macOS, and the budgets hold.

**When the new app replaces the old one ([Q-REPLACE][q-replace]).** The project measures both apps on the same inputs, in 1 table per release. The table holds reach per ATS family, dollars and minutes per application, score quality, size, speed and defects found per week. v0.1's builds go only to beta testers (maintainer, 2026-11-04). An earlier version said they were "public downloads from findsyoujobs.com", the decision of 2026-11-03. The new app replaces the old one at v0.2, when the table shows parity or better (maintainer, 2026-10-30).

### 19.3 Options for a desktop build

Each row is an Option under plan "Tauri + React + Rust" ([section 11.6][s11.6]), the plan the specs were drafted for. It is 1 technical choice for its area, compared against the alternatives in its build step and settled by an ADR. No plan is chosen. The positions are from the maintainer, unless a row says otherwise.

| Area | Option | Why it leads, and what it costs |
|---|---|---|
| Language | Rust for everything outside the UI | Small binaries, no runtime to ship. Step 1 measures the real workloads |
| Process model | 1 app process: the shell and the core in 1 binary | Removes the old backend process and its 1,300 lines of supervision |
| UI to core | Tauri commands and events. No HTTP server, no port | No port to guard, no token, no startup race |
| UI stack | Tauri 2 with a React and TypeScript UI in the system webview (maintainer) | 1 UI codebase for 3 OSes and the phone. Costs about 60 to 130 MB more idle memory than SwiftUI, and takes 478 ms to a first frame against SwiftUI's 176 ms on a trivial page ([section 11.1][s11.1]) |
| Async | tokio, with blocking work on its own threads | |
| Database | SQLite through rusqlite, on 1 thread, with numbered `.sql` migrations | |
| Browser | The app's own CDP client driving the candidate's installed Chrome. No Playwright, no chromiumoxide | chromiumoxide, the main Rust CDP library, sends `Runtime.enable` on every page with no option to skip it ([[E5] section 4][ev5-4]), and that command is what [L2][l2]'s check catches. Estimate: 1,500 to 2,500 lines, against a fork's 15,000 |
| LLM access | The app's own HTTP client for 2 wire formats, plus the candidate's CLIs as subprocesses. No vendor SDK | [Section 10.3][s10.3] |
| LinkedIn code | 1 crate, `linkedin`, inside the app's binary, run only after opt-in (maintainer) | [Section 19.4][s19.4] |
| Updates | Signed, installed only after the candidate says yes. macOS builds signed and notarized | |

**The crates.** A crate is 1 Rust library or program. `app` is the thin Tauri binary. `core` holds the domain types, the dispatcher, settings and secrets. `store` holds the SQLite thread and every query. `runner` is the durable queue. `sources` has 1 module per job source behind 1 `Source` interface. `llm` holds the HTTP and CLI engines, Jev and the cost ledger. `cdp` is the protocol client, and `browser` the host on it: profiles, deadlines, settle by reading, coded errors. `docs` turns a resume into markdown and markdown into PDF. `linkedin` holds every LinkedIn flow.

### 19.4 The LinkedIn module

**v0.1's code is private, and its binary holds the LinkedIn code (Decision, maintainer, [Q-PLUGIN-FORMAT][q-plugin-format], 2026-10-30).** v0.1 is the complete app, kept lean. Its repo stays private, and its signed builds go only to beta testers (Decision, maintainer, 2026-11-04). The LinkedIn code is the job search, finding people, the referral asks and contact sync. In v0.1 it lives in 1 crate, `linkedin`, inside the app's binary.

**v0.2 splits it out, and the app goes public (Decision, maintainer).** At v0.2 the LinkedIn crate moves to its own public repo as a separate program. The app's code goes public at the same release, in the old app's repo or a new one (maintainer, 2026-11-03), and the public app holds no LinkedIn code, name, captured page or logo. The candidate installs the LinkedIn program as an opt-in download. The auto-apply code, the Applier that fills and submits an employer's form, leaves the public core the same way, to its own public repo (Decision, maintainer, 2026-11-05). **Changed (maintainer, 2026-12-23):** the app's repo goes public after v0.1.1, when the enterprise trial that keeps it private ends. The LinkedIn crate is inside the app until v0.2, so its code is public from that date too.

**Why the split.** A takedown notice reaches the repo that holds the code it names. `tomquirk/linkedin-api`, a LinkedIn client library, answers 404 on GitHub, and a takedown is 1 possible cause (Hypothesis). In v0.1 the source is private, so a notice has no public source to name. The v0.1 binary still carries the LinkedIn code, so a notice can name the download files or their host (Hypothesis). The maintainer accepts that risk for v0.1 (2026-11-03). After the split, a notice reaches only the LinkedIn program's repo, and the app keeps working without it.

**The copyleft code in v0.1 (Decision, maintainer, 2026-11-04, Q-LICENSE closed).** The v0.1 binary carries code translated from 2 copyleft projects: the LinkedIn module from OpenOutreach, under GPL-3.0-only ([spec 12][spec12]), and the Applier's page observation from Skyvern, under AGPL-3.0 ([spec 11][spec11]). GPL-3.0 section 6 gives everyone who receives a binary the right to its corresponding source, beta testers included. The maintainer ruled that this needs no extra step: v0.1 goes only to beta testers, and all of the app's code goes public after v0.1. If a beta tester asks for the source of those parts before then, the project sends it (not legal advice).

**How v0.1 ships (Decision, maintainer, [Q-TEST-BUILDS][q-test-builds], 2026-11-03, audience changed 2026-11-04).** v0.1 has a normal release pipeline with private code, and its builds go only to beta testers. [Spec 01][spec01]'s updater reads a manifest with no sign-in, and a private repo's GitHub Releases refuse that read. So CI in the private repo builds and signs each release, then publishes the installers and the manifest as GitHub Releases of a second, public repo, `findsyoujobs-releases`. That repo holds only release files and a README, never code (Decision, maintainer, who left the choice to the usual practice, 2026-11-04). It is the usual setup for a closed app with a stock updater: Tauri's updater docs give `https://github.com/user/repo/releases/latest/download/latest.json` as a static endpoint [[75]][r75]. The updater reads that address with no sign-in, and the hosting costs nothing. The maintainer sends beta testers the link to the latest release, and findsyoujobs.com lists no download in v0.1. Anyone who has the link can still download the build, because the updater needs an address it reads with no sign-in. The app works without the site.

5 forms were compared for the module:

| Form | Install | What a takedown notice reaches | Cost per call | Proof |
|---|---|---|---|---|
| A crate in the binary | Nothing to install | The whole app's repo | 0 | None needed |
| A separate signed program | A download after opt-in, a signature check | Only the program's repo | 8.4 microseconds a round trip | Measured [[E4]][ev4-readmemd123doesasepara] |
| A WebAssembly component | The same download, 1 file for every OS | Only the component's repo | 10 ns a host call | Measured [[E4]][ev4-readmemd123doesasepara] |
| A dynamic library | 1 signed file per OS | Only the library's repo | A function call. A crash in it ends the app | Not measured | <!-- voice-ok -->
| A Chrome extension ([AR4][ar4] to [AR6][ar6]) | A step in Chrome | The extension's repo or store | The debugging bar, or untrusted input | [X21][x21] and [X21b][x21b] ([section 15.4][s15.4]) |

Every measured cost is under 1 part in 100,000 of a LinkedIn step, which takes seconds, so cost decides nothing. The crate wins on install while the app is private. Step 12 picks the v0.2 form among the other 4, with an ADR. The separate program and the WebAssembly component are the measured ones.

**Rules that make the split a packaging change.** The rules hold from v0.1, so the v0.2 move changes the packaging and leaves the code alone:

- **Opt-in.** The LinkedIn code runs only after the candidate turns LinkedIn on and reads the account-risk notice.
- **The core owns the browser and the data.** The crate sends CDP commands as messages, and the core runs them with every deadline and settle rule. The core is the only writer to the database. A move to a separate program then changes only the channel the messages travel on.
- **The core speaks in general terms.** The core's tables, actions and screens name a job source, a people source and a message channel, never LinkedIn. The LinkedIn module fills them and supplies its own labels. So the public app's screens show LinkedIn only when the module is installed (Requirement, from the maintainer's v0.2 goal).
- **A test proves the boundary.** A CI check fails a build when the string "linkedin", in any case, appears outside the crate, its tests or `coding-agent/`. The crate sits behind a build feature, which v0.1's builds turn on. A second check builds the app with the feature off, reads the binary and fails on the same string. From v0.1, both run on every pull request, so the v0.2 split finds nothing to remove (Requirement).
- **A throttle pauses the whole account.** An HTTP 429, an HTTP 999 or LinkedIn's "unusual activity" screen pauses every LinkedIn operation, and the app shows when the pause ends.
- **1 account, 1 flow at a time.** Sends, searches, contact sync and job search take turns.
- **Unknown failures get a name.** A failure no handler knows stops the operation and captures the page's URL, DOM and a screenshot. Fixed rules name it first: an account wall, a throttle, a changed page or a network failure. Only when no rule matches does a model pick 1 of the same labels.

**The v0.2 program, as the old design drew it (Requirement proposal for step 12's grilling).** The core downloads the build for the candidate's OS from the LinkedIn repo's release, and checks its signature against a public key compiled into the core, with ed25519 through minisign, the format Tauri's updater uses. A bad signature means no install, and uninstall deletes the file. The core starts the program when a LinkedIn operation runs and talks to it in JSON lines over stdin and stdout, with no port. Each message has an ID and 1 of 7 types: `hello` (the protocol version and what the program can do), `request`, `progress`, `result`, `error`, `cancel` and `browser`. If the program's protocol range doesn't include the core's version, the core refuses to run it and offers an update. The program keeps only its own pacing ledger and daily caps in its own file [[E39]][ev39].

**What the general terms cost.** Some LinkedIn facts have no general name, such as the 3 free invite notes a month ([section 6.1][s6.1]) or a connection's degree. The module keeps those in its own store, and the core holds only what every people source has: a person, a company, a link and a state per ask (Hypothesis: the referral flow fits these terms. Step 12's grilling checks it). The old app keys its `contacts` table on a required, unique `linkedin_url`, and keeps a `linkedin_sessions` table (its migration `20260716_b3f8d21a6c47_networking_tables.py` at v0.5.9-beta [[E1]][ev1]). So this is new design, with no code to copy.

### 19.5 The UI

The UI is built fresh from the maintainer's Daylight design: 2a light by default, 2b dark. The tokens, screens and states are in [`specs/ui.md`][ui]. 5 things change from the old app:

1. 1 header button per screen.
2. The old app's 22 always-visible filter chips collapse into 1 Filters button.
3. A score reads as words, such as "88 · Great fit", then 3 reasons and the gaps.
4. A card shows its next step, with a 4-part progress bar: resume, cover letter, referrals, apply.
5. Casey, drawn as a briefcase mascot, is the chat agent.

The navigation is Discover, Applications, Referrals, My resume and Activity. The sidebar's bottom holds the autopilot card, the run inbox, and 1 row with Usage and Settings (Decision, maintainer, 2026-12-15, the screen review, round 2). From v0.1.1 the workspace's name joins that row and opens Workspaces ([`ui.md` section 4.1][ui-41-pb]). Until 2026-12-22 this paragraph said People and an account button, the decision of 2026-11-04 that round 2 replaced. Every screen has 6 states: loading, empty, partial, failed, working and offline. The end-to-end suite screenshots each one in light, dark and Arabic, and runs the axe-core accessibility check. There are 13 languages and no hard-coded string. Notifications collect in 1 place, for what only the candidate can do, fewer than 5 a day ([N12][n12]). Where the design mock disagrees with [`VALUES.md`][values], the values win.

### 19.6 Export and import

**The need (Decision, maintainer, [Q-EXPORT][q-export]).** The data is the candidate's ([`VALUES.md` item 7][values-items]), and a candidate who moves to another computer keeps all of it. The idea came from the Codex critique [[E31]][ev31].

Settings has Export and Import. Export writes 1 zip file with these parts:

- The facts, applicant details and settings, as JSON.
- Each master resume as its original file, and as JSON Resume, a public format for resumes [[72]][r72].
- Each tailored resume and cover letter, as PDF and markdown.
- The jobs, applications, stage history, contacts and referral asks, as CSV, 1 file per table.
- The operation history and the cost ledger, as CSV.

Secrets stay out: no ATS password, LLM key or browser session. LinkedIn's session never leaves the device ([section 18][s18]). Import into a clean install restores every row, then lists each account the candidate signs in to again. Import never repeats an outside action: an imported application, invite or message is a record, and nothing is sent again. A test exports a filled store, imports it into an empty one, and compares every row.

### 19.7 The browser host

The browser host is the part of the core that launches and drives Chrome. Its rules come from the old app's design of 2026-10-14 for its Rust rebuild, which measured each defect it names in the old app [[E39]][ev39]. Section 19.1's rules 5 to 11 state them in short. This section keeps the detail the specs build on. The crate names follow plan "Tauri + React + Rust" ([section 11.6][s11.6]). The host below drives Chrome over CDP, so it applies under [AR1][ar1] to [AR3][ar3]. Which architecture ships is Open ([section 18.2][s18.2]).

<a id="1971-the-cdp-client"></a>**The CDP client (Requirement).** The app speaks CDP with a client of its own, about 30 methods with hand-written types (Estimate: 1,500 to 2,500 lines). chromiumoxide 0.9.1, the main Rust CDP library, sends `Runtime.enable`, `Network.enable`, `Performance.enable` and `Log.enable` on every page in a fixed start-up chain, with no option to skip any of them. A fork would carry about 15,000 lines of handler code and a 5.6 MB generated protocol crate. The client:

- never sends `Runtime.enable`. `Runtime.evaluate` works without it, in an isolated world made with `Page.createIsolatedWorld`.
- launches Chrome with no automation flags, because those flags set `navigator.webdriver`.
- never fires input events from page script. Whether clicks and keys go through CDP's `Input.dispatchMouseEvent`, `Input.dispatchKeyEvent` and `Input.insertText`, which Chrome marks trusted, or through OS input, is Open (Q-INPUT, [section 5.8][s5.8]).
- keeps a list of methods it refuses to send, with a test that proves each refusal. The LinkedIn module's traffic goes through the same check.
- connects over a pipe (`--remote-debugging-pipe`), so no port is open to other local programs, and falls back to `--remote-debugging-port=0` if the pipe fails on Windows.

<a id="1972-1-host-owns-every-chrome"></a>**1 host owns every Chrome (Requirement).** The host launches and owns every Chrome process: the Applier's, the LinkedIn module's and PDF export's. The LinkedIn module never launches Chrome. It sends CDP commands as messages, and the host runs them ([section 19.4][s19.4]). So there is 1 launch path, 1 concurrency model and 1 place to fix a bug, and the live view can show anything any caller does. The host holds each Chrome's process handle from the start, so it kills a stuck browser with no process search.

<a id="1973-the-lane-and-a-deadline"></a>**The lane, and a deadline on every command (Requirement).** A lane is the queue of actions on 1 profile, run 1 at a time, because 2 actions on 1 page at once corrupt each other.

1. Every lane action has a deadline sized from its own work. A 262-character message takes about 45 s of human-shaped typing (90th percentile 44 s over 200 samples), so its deadline is a fixed budget plus a ceiling computed from the typing plan.
2. Past the deadline, the host kills that profile's Chrome. The action fails with the code `deadline`, the actions queued behind it fail at once, and the next use relaunches Chrome with its profile intact.
3. A caller always gets an answer by the deadline plus a short grace for the kill.
4. A paced flow of many steps is never 1 lane action. It is 1 action per step, and the pauses run off the lane. In the old app, finding people at a company was 1 action with 6 to 10 s pauses between up to 10 profiles. It passed its 45 s deadline after about 4 profiles, so it failed on every real company (the maintainer's install, 2026-10-10, 46.0 s).

<a id="1974-settle-by-reading"></a>**Points of no return and verify reads (Requirement).** Each irreversible action names its point of no return and its verify read in code ([section 5.7][s5.7]):

| Action | Point of no return | Verify read |
|---|---|---|
| A message on LinkedIn | The compose box opens, because typing can send | The thread's last message is the app's, sent after the attempt began |
| An invite | The Connect click | LinkedIn's Sent list, or Pending on the profile ([section 6.5][s6.5]) |
| An application | The Submit click | The confirmation page, else the employer's status page, else the receipt mail |

After the point of no return, a failure is settled by the verify read, up to 3 times, on a relaunched browser if need be. The old design spaced the reads 5, 15 and 30 s apart. [Section 6.5][s6.5] spaces LinkedIn's Sent-list reads 10 minutes apart, because the list may lag. Each send's charge against its limit is kept or refunded to match the site's answer: charged before the browser acts, refunded only on proof that nothing was sent.

<a id="1975-coded-errors"></a>**Coded errors (Requirement).** Every browser failure leaves the host as 1 of these codes: `deadline`, `browser_crashed`, `browser_missing`, `window_closed`, `dns`, `tls`, `http_status(n)`, `selector_missing`, `account_wall`, `throttled`. The UI shows each in all 13 languages. The old app showed `TargetClosedError: Target page, context or browser has been closed` when the candidate closed the Applier's window.

<a id="1976-idle-cost"></a>**Idle cost (Fact, the old app's measurement of 2026-10-14).** The old app streamed the live view at every frame whether anyone watched or not, and polled every 8 ms: 12.6% of 1 core per idle profile. With the stream off, `requestAnimationFrame` still ran at 60 a second. Plain headless Chrome on a still page costs 4.7% to 5.2% of 1 core, which no host can go under. The old app's own fix, streaming only while watched and waking on an event instead of the 8 ms poll, took a still page from 17.8% to 7.6% of 1 core and an animated page from 47.5% to 12.5%. Its own processes, Python plus Playwright's Node driver, fell from about 10% to 0.6%. The rule: no polling, the live view streams only while someone watches, and the host's own processes use 0.5% of 1 core or less for a live profile nobody watches.

<a id="1977-the-failure-suite"></a>**The failure suite (Requirement, part of the done bar).** Each test injects 1 failure into a real headless Chrome and checks 3 things: the operation lands in a final state, the candidate sees a coded reason, and the next operation on the same profile works.

| # | Failure | Expected |
|---|---|---|
| F1 | A lane action that never returns | Its deadline kills Chrome, the caller gets `deadline`, and the next action relaunches and runs |
| F2 | Chrome killed mid-action | Queued actions fail at once with `browser_crashed`, and the next operation relaunches |
| F3 | Chrome killed after a message's compose box opened, on a fixture inbox | The verify read settles it: sent if the fixture thread has it, not sent otherwise |
| F4 | A 600-character message on the fixture inbox | Sends once and reports sent |
| F5 | The candidate closes the Applier's window mid-fill | The run lands with `window_closed` |
| F6 | A DNS failure, a TLS failure, and HTTP 999 on a load | Each maps to its code |
| F7 | No Chrome installed, for the Applier, LinkedIn and PDF export | Each shows the missing-browser state |
| F8 | A send and a search queued together on 1 profile | They never interleave |
| F9 | 4 profiles idle past the close time | All closed, and CPU back to the baseline |
| F10 | A page no error rule recognizes | The URL and the page's DOM are captured, and the diagnosis reaches the screen |
| F11 | A 10-profile search with 6 to 10 s pauses | It completes, and no lane action passes its deadline |

### 19.8 Users, journeys and screens in v0.1.0 and v0.1.1

The canvas [Finds you jobs v0.1.0 screens][u-canvas] draws every screen, flow and persona of both versions. Each board link below opens 1 board on it. Both versions serve the same wants. v0.1.1 adds ways in for people v0.1.0 can't serve: a candidate with no LLM key, a phone, an outside agent and more than 1 job search.

**Who the users are.** Users differ on 7 axes, and each user makes 1 choice on each axis.

| Axis | v0.1.0 | What v0.1.1 adds |
|---|---|---|
| AI access | An API key, a subscription CLI (`claude` or `codex`) or a local model ([section 10.3][s10.3]) | Managed: we run the model and count applications, and the candidate brings no key ([Flow 12][u-flowmanaged]) |
| Job boards | Career pages first, then the boards of each target country ([R5.26][u-r5-26]). A board with its own Apply, such as Naukri, Indeed or Seek, uses the candidate's account there ([R11.45][u-r11-45], [Sources][u-setsources]) | Managed job search: our server scans career pages and the boards that need no sign-in. Shared jobs, only if study S5 shows thin scans ([board][u-v11shared]) |
| LinkedIn | Optional. It adds referral asks and Easy Apply | Not settled. The maintainer waits on what v0.1.0's beta shows |
| Mailbox | Optional. Without one, Casey asks for each verification code ([board][u-caseycode]) | Nothing |
| Phone | None | Swipe triage, paired by QR ([Flow 13][u-flowphone]) |
| Outside agent | None | A local MCP door for Claude Desktop, ChatGPT Desktop and Claude Code ([Flow 11][u-flowmcp], [section 10.3][s10.3]). A remote door for the Claude and ChatGPT web and phone apps, through a secret link per machine or the managed user's sign-in. The user can always open the app and inspect what the agent did |
| Job searches | 1 | Up to 5 workspaces ([section 13.3][s13.3], [board][u-v11ws]) |

**User stories, the same in both versions.** Every user wants these 10 things, whatever they chose on each axis:

1. I say once what job I want, and the app finds matching jobs every day.
2. I see why each job fits me or not, before anything goes out.
3. The app applies through the employer's own form, with a tailored resume and nothing false on it.
4. It asks someone at the company for a referral when it can.
5. It tracks every application, and mail moves each one's stage.
6. When it needs me, for a puzzle, a code or a fact, it asks once in Casey and goes on.
7. I see what ran, what it cost and what it risks on my accounts.
8. I can ask Casey for anything a screen does, and Casey can show me how.
9. I set what it may spend, and it stops there.
10. My data stays on my computer, and I can export all of it.

**Journeys, per kind of user.** A journey is the path 1 kind of user takes through the 10 stories. Each flow on the canvas draws a journey step by step: the screen, what the user does, what the app does and the rule behind it.

| User | Versions | Journey | Personas |
|---|---|---|---|
| Brings an API key and a resume | Both | [Flow 1][u-flow1], then [Flow 3][u-flow3] for a day of autopilot | [Arjun][u-arjun], [Dana][u-dana] |
| Pays for Claude or ChatGPT | Both | Flow 1, with the subscription picked at the AI model step | [Kiran][u-kiran] |
| Has no resume | Both | [Flow 2][u-flow2] | [Priya][u-priya] |
| Has no key and pays us | v0.1.1 | [Flow 12][u-flowmanaged]: sign in by email and a code, 10 free applications, then a monthly plan, an invite or a pasted key | [Leah][u-leah] |
| Applies through Naukri, Indeed or Seek | Both | [Flow 14][u-flowboards]: sign in to the board once, in the app's Chrome | [Priya][u-priya], [Mei][u-mei] |
| Has no mailbox | Both | [Flow 5][u-flow5], with each code typed in Casey ([board][u-caseycode]) | [Dana][u-dana] |
| Looks abroad or needs a visa | Both | Flow 1, with a work right row and a pay figure per country | [Asha][u-asha], [Vikram][u-vikram], [Rafael][u-rafael] |
| Sorts jobs on a phone | v0.1.1 | [Flow 13][u-flowphone] | [Leah][u-leah] |
| Works through an agent | v0.1.1 | [Flow 11][u-flowmcp] | [Kiran][u-kiran] |
| Was invited by a friend | v0.1.1 | [Flow 15][u-flowinvite] | None |

Flows 4 to 10 are the same for every user: [Apply now][u-flow4], [Casey asks][u-flow5], [a referral][u-flow6], [mail][u-flow7], [a LinkedIn post][u-flow8], [Casey does what a screen does][u-flow9] and [a crash][u-flow10].

**Every screen, v0.1.0 against v0.1.1.** For a managed user, Usage counts applications, never dollars, because that user's plan counts applications.

| Screen | v0.1.0 | v0.1.1 | Boards |
|---|---|---|---|
| Onboarding, language and country | Sets the defaults and the boards | Same | [Onboarding][u-onb] |
| Onboarding, AI model | API key, subscription or local model | Adds Managed, with sign-in by email, phone and a one-time code, the free applications and an invite code field | [AI model][u-onbai], [Managed][u-onbcredits], [Sign-in][u-v11signin] |
| Onboarding, the path | A map of the steps, shown only between steps, so each step keeps its own header (maintainer, 2026-12-22) | Same | [Path][u-onbpath] |
| Onboarding, resume to autopilot | Same in both | Same | [Resume][u-onbresume], [Autopilot][u-onbauto] |
| Tours and Help | 6 tours on a practice job ([R13.17][u-r13-17]) | Same | [Tour 1, step 1][u-tour1], [Help][u-caseyhelp] |
| Discover and the job | Jobs, the Fit card, the commute times ([R5.38][u-r5-38]) | Same | [Shell][u-shell], [Commute][u-shellroute] |
| Applications, Referrals, Activity, My resume | Same in both | Same | [Applications][u-apps], [Referrals][u-ref], [Activity][u-activity], [My resume][u-resume] |
| Casey, when work stops for money | The weekly or monthly spend limit, as a Casey thread | Out of applications, as a Casey thread | [Spend limit][u-caseylimit], [Out of applications][u-v11out] |
| Casey, when a code is needed | Read from the mailbox, or typed in Casey | Same | [Live view][u-livecode], [No mailbox][u-caseycode] |
| Usage | Dollars and tokens per provider, and the 2 spend limits | Managed shows applications left this month, the plan, the student discount, feedback, the invite link and the hard cost limit | [Usage][u-usage], [Managed][u-v11credits] |
| Settings, Sources | Each board, its country and its sign-in state | Same | [Sources][u-setsources] |
| Settings, AI models | Keys, subscriptions and local models, a model per kind of work, and the company brief's 2 switches ([R7.25][u-r7-25]) | Adds Managed as a provider. Not drawn | [AI models][u-setmodels] |
| Settings, Phone companion | None | Pair a phone by QR | [Pair][u-v11pair] |
| Workspaces | None | Up to 5 | [Workspaces][u-v11ws] |
| Shared jobs | None | An opt-in switch | [Shared jobs][u-v11shared] |
| Phone app | None | Pair, the deck, a job and the weekly report | [Pair][u-ph-pair], [Deck][u-ph-deck], [Job][u-ph-detail], [Report][u-ph-report] |
| Sign-in to our server | None | Email and a one-time code, with the phone number, for managed users only | [Sign-in][u-v11signin] |

**What differs by country.** The app does 1 job for every user: it turns "I want this kind of job" into sent applications with nothing false on them. These parts differ by country and career stage:

- **Where the jobs are.** Employers' own career pages, found through search engines, come first everywhere ([R5.30][u-r5-30]). Boards differ: Naukri, foundit and Instahyre in India, StepStone, Xing and Arbeitsagentur in Germany, Reed, CV-Library and Totaljobs in the UK, Seek in Australia, and LinkedIn and Indeed everywhere ([R5.26][u-r5-26]). A country without its own defaults gets Indeed and LinkedIn ([R4.30][u-r4-30]).
- **What forms ask.** India asks school marks and CTC. Germany asks the earliest start date and the German level. The US asks work authorization and the voluntary self-identification set. Australia asks the right to work. The UK asks the right to work and whether sponsorship is needed.
- **Pay units.** India speaks in lakh per annum, Germany in euros gross per year, the US in dollars per year, Australia in base pay plus super, and the UK in pounds a year.
- **Notice customs.** India runs 30 to 90 days, often with a buyout. German contracts often end on the last day of a month or a quarter. A laid-off person and a student have no notice.
- **Scam risk.** It is highest for new graduates, who get "pay a training fee" offers.

<a id="198-rules-stay-simple"></a>**Rules stay simple (maintainer, 2026-12-21).** A rule earns its place only if it changes an outcome the candidate cares about. The answers' language is the posting's language, or the master resume's when the posting's is unclear ([R7.22][u-r7-22]). An earlier recommendation, "write in German only when the profile lists German at C1 or native", added a rule and changed no outcome, so the maintainer dropped it. A choice that belongs to the candidate, such as an optional talent-pool box, goes to Casey once per kind of box ([R11.44][u-r11-44]).

**The personas.** Each persona tests the 10 stories in 1 country. The rule column names the spec row that answers each form question.

| Persona | Who | Where the jobs come from | What forms ask, and the rule that answers | Version |
|---|---|---|---|---|
| [Priya][u-priya] | B.Tech graduate in June 2027, Pune | Career pages, Naukri, foundit, Instahyre | Class 10 and 12 marks, CGPA and backlogs, asked once ([R11.36][u-r11-36]). CTC in lakh ([R11.40][u-r11-40]). A joining date from the graduation month ([R11.39][u-r11-39]). Coding tests show as the next step ([R10.18][u-r10-18]). Fee-asking posts are dropped ([R12.24][u-r12-24]) | Both |
| [Arjun][u-arjun] | Senior backend engineer, Berlin, EU Blue Card, 3 months' notice to a quarter end | Personio and other ATS boards, StepStone, Xing | 31 March as the earliest start on 10 November ([R11.39][u-r11-39]). Euros gross a year ([R11.40][u-r11-40]). An optional photo stays empty ([R11.41][u-r11-41]). German postings get German answers ([R7.22][u-r7-22]). His employer is skipped ([R5.36][u-r5-36]) | Both |
| [Dana][u-dana] | Senior PM, Austin, US citizen | Remote jobs limited to named states keep only Texas ones ([R5.37][u-r5-37]) | Work authorization ([R11.1][u-r11-1]). Self-identification gets "I don't wish to answer" ([R11.5][u-r11-5]). Free text passes the fact gate ([R11.42][u-r11-42]). Workday codes come by mail ([R10.10][u-r10-10]) | Both |
| [Asha][u-asha] | Backend engineer, Bengaluru, aiming at Berlin and Sydney, 60 days' notice | StepStone, Totaljobs and CWJobs refuse India. Berlin jobs come from career pages, Xing, Arbeitsagentur and LinkedIn ([board matrix][u-boardmatrix]) | A work right row per country ([R6.20][u-r6-20]). Pay per country ([R11.40][u-r11-40]). The days of notice left on the day ([R11.37][u-r11-37]) | Both |
| [Mei][u-mei] | Data analyst, Sydney, laid off in November 2026 | Seek, through its own Quick apply ([R11.45][u-r11-45]) | "Available now" ([R11.39][u-r11-39]). Why she left, asked once ([R11.42][u-r11-42]). Base pay plus super ([R11.40][u-r11-40]) | Both |
| [Rafael][u-rafael] | Frontend engineer, São Paulo, aiming at Lisbon, Portuguese resume | Career pages, Indeed and LinkedIn, the defaults for an untuned country ([R4.30][u-r4-30]) | The visa need ([R4.20][u-r4-20]). Answers in the posting's language ([R7.22][u-r7-22]) | Both |
| [Vikram][u-vikram] | Backend engineer, Manchester, Skilled Worker visa, 1 month's notice | Reed, CV-Library, Adzuna, Totaljobs, CWJobs ([spec 5, section 5.7][u-05-57]) | Right to work and sponsorship, yes and yes ([R6.20][u-r6-20]). A share code, renewed after 90 days (Hypothesis, from 2 law-firm pages) | Both |
| [Kiran][u-kiran] | Platform engineer, Hyderabad, pays for Claude | As Priya | As Priya. His agent's calls obey the same switches as Casey | Both, the MCP door in v0.1.1 |
| [Leah][u-leah] | Marketing manager, London, no key | The UK boards | As Vikram, without the visa | v0.1.1 |

**The proof base is thin outside India and the US.** On 2026-12-20 the lab ledger held 1,277 attempts: India 440, the US 352, Germany 43, Australia 14, and 428 with no location ([`applications.csv`][u-ledger]). The German, Australian, Brazilian and UK form facts above are Hypotheses until the lab fills forms there.

**Tours.** Casey's Help lists 6 tours, and "show me how" in any chat starts the tour that fits ([R13.17][u-r13-17]). Each step rings the real button, and the tour moves on only after the user clicks it. The tours act on a practice job that the tour adds and deletes. Its send stops at a practice form on the computer, so nothing leaves the machine. The canvas draws tour 1 in 5 steps and steps 4 and 5 of tour 2. Tours 3 to 6 are listed in [Help][u-caseyhelp] and not drawn.

**Managed accounts and credits, in v0.1.1 (maintainer, 2026-12-22).** Every count below is a placeholder until a study sets it. These rules hold:

- A managed user signs in with an email and a one-time code. The account holds the email and the phone number. Our server keeps a salted hash of each, never the plain values. How the phone number is checked is open ([Q-MANAGED-PHONE][u-q-managed-phone]).
- An email or a phone number that any account used before gets no free applications and earns no invite credit. So a second account, made to invite oneself, earns nothing. The machine id is a second check.
- Credits count applications, such as "12 applications left this month". There are no coins, streaks or daily goals. A failed send gives its credit back.
- A new user gets 10 free applications, once.
- After the free 10, the user pays a monthly plan. Each tier gives a number of applications a month. A user who uses up a tier upgrades at once and gets the bigger tier's applications that day. There is no billing by tokens and no pack bought up front, because an unknown bill or a prepaid token balance makes people hesitate to buy.
- Every managed account has a hard limit of about $100 of our model cost a month, and no plan is unlimited. At the limit our server stops that account's calls, and Casey says so. Whether the limit is per account or for our whole bill is open ([Q-SPEND-CAP][u-q-spend-cap]).
- A student who signs up with a university email gets a discount. `.edu` covers only US universities, so the app checks the email's domain against a list of university domains, such as Hipo's MIT-licensed [university domains list][u-unidomains], then sends a one-time code to that email. Hipo's list holds domains only, not each department's subdomain. The discount's size is open ([Q-STUDENT][u-q-student]).
- A user who sends us feedback, in the app or by a short call, gets 10 more applications, once. A public rating or review earns nothing, because Google Play forbids rewards for ratings and Apple removes apps that collect incentivized reviews.
- Each user has 1 invite link. For each friend who joins through it and whose 10th application is submitted, the user gets 10 more, from at most 5 friends. Only applications to different jobs count, and only from a friend whose email and phone differ from every earlier account's. Whether the friend also gets 10 more is open ([Q-REFERRAL-FRIEND][u-q-referral-friend]).
- The app shows the invite link once, after the user's first interview mail, and keeps it in Settings. It sends no reminders.
- No fully managed web version is planned. Until the second answers of 2026-12-22, this list said credits belong to the machine with no sign-in, and that v0.1.2 adds a fully managed Cloud version.

What a machine is stays a Hypothesis, now only for the second check. The app would read the operating system's machine id (`IOPlatformUUID` on macOS, `MachineGuid` on Windows, `/etc/machine-id` on Linux) and send our server only a salted hash of it. These ids survive an app reinstall. An operating system reinstall, a new virtual machine or a changed Linux machine id gives a new id. No run has tested it.

The price floor comes from study S7. Sonnet filled 649 submitted forms at a median of $0.20 each, and $0.51 per submitted application once failed attempts count ([cost per application][u-s7]). At that rate, the 10 free applications cost us about $5 per user, and a tier of 100 applications a month costs about $51 a month. S7's dollars are the Claude CLI's `total_cost_usd`, which prices tokens at API list rates though the lab ran on a subscription. The tier sizes and prices are set when the v0.1.1 launch is planned, maybe low at first ([Q-PRICE][u-q-price]).

**Shared jobs, in v0.1.1, if the scans are thin.** A candidate who opts in shares the jobs their scans found and gets the jobs others found. Only the job's link, title, company, place and date are shared. Each shared job is encrypted in transit and at rest, carries proof that no one changed it, and opens over HTTPS on the employer's site or a known board before it reaches a list. It is built only if study S5 shows that 1 machine's scans find too few jobs.

**How v0.1.1 finds its users.** The source stays free, and the free app markets the managed one. Paid Instagram creators post tips with a "comment and get the link in your DM" offer. Meta's API sends 1 private reply per comment, within 7 days of the comment ([Instagram rules][u-s9]).

**The studies behind v0.1.1.** Each study has an evidence folder with screenshots and logs.

| # | Question | Result |
|---|---|---|
| S1, S2 | Does Google Maps' directions page answer from each target country, and how many reads in a row? | Car and transit times from 4 exits, no human check, 297 of 300 reads ([evidence][u-s1]) |
| S3 | Can the live view show 4 purpose tabs over CDP screencast? | Not run |
| S4 | Does an in-app browser keep Google and LinkedIn sign-ins? | Google refused T3 Code's Chromium pane. The Chrome control is not run ([evidence][u-s4]) |
| S5 | How many fresh jobs does 1 machine find? | Not run |
| S6 | Which checks stop a fake job at a real company's URL in a shared pool? | Not run |
| S7 | What does 1 application cost in LLM calls? | $0.20 median per submitted form, $0.51 with failures ([evidence][u-s7]) |
| S8 | Which agents can call an MCP server? | Claude Code and Hermes Agent start a local one ([evidence][u-s8]) |
| S9 | What rules bind comment-to-DM posts? | Meta's limits and the paid-post disclosure rules ([evidence][u-s9]) |

**What no test covers.** These items are unproven:

- The machine id, across a reinstall on each operating system.
- A `findsyoujobs://` link that opens the installed app with an invite code.
- The form facts of Germany, Australia, Brazil and the UK.
- Whether the scam check holds on real posts beyond its labeled examples ([J12.20][u-j12]).
- Tours 3 to 6, the Settings row for Managed AI, and the screens of v0.1.1 in dark mode.

<!-- link targets -->
[s9]: #9-what-it-costs-to-run
[s10]: #10-the-product-forms
[s11]: #11-the-stack-measured
[s13]: #13-casey-the-phone-and-workspaces
[s19]: #19-the-build
[hub]: README.md
[n8]: README.md#n8
[r17]: https://www.anthropic.com/pricing
[s5.5]: applying.md#55-ways-to-fill-the-form
[ev-x42]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-ats-loop/README.md
[as29]: evidence.md#as29
[ev23]: ../../../../finds-you-jobs/docs/internal/evidence/2026-10-15-tailor-format
[ev1]: https://github.com/SrinivasRavi/finds-you-jobs/tree/v0.5.9-beta
[ev4-readmemd71measuredunit]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/README.md#71-measured-unit-costs
[r56]: https://www.simular.ai/alternatives/browserbase-alternatives
[x12]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x12-off-the-shelf-agents.md
[r57]: https://research.aimultiple.com/isp-proxies
[r58]: https://aws.amazon.com/ec2/instance-types/mac/faqs/
[values]: ../../VALUES.md
[s4.1]: finding-jobs.md#41-where-a-posting-appears
[s6.1]: linkedin.md#61-what-1-account-allows
[s9.1]: #91-the-model-is-the-main-cost
[s8.5]: browser-and-safety.md#85-many-forms-at-once-in-1-profile
[s13.3]: #133-workspaces-in-v011
[x27]: evidence.md#159-x27-signed-out-job-search-at-the-products-volume
[s15.9]: evidence.md#159-x27-signed-out-job-search-at-the-products-volume
[ev8]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/browser-agents.md#10-every-job-search-tool-we-found-ranked-by-mentions
[r16]: https://github.com/career-ops-hq/career-ops
[r14]: https://agentskills.io/
[r15]: https://code.claude.com/docs/en/plugins
[r13]: https://modelcontextprotocol.io/specification
[s8.3]: browser-and-safety.md#83-browseros-the-setup-that-showed-it-can-be-done
[ev10]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x12-off-the-shelf-agents.md
[n1]: README.md#n1
[r22]: https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle
[n4]: README.md#n4
[x26]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md
[l11]: evidence.md#l11
[r44]: https://support.greenhouse.io/hc/en-us/articles/45397259312027-Fraud-Detection-and-Spam-Blocklist-Security-Privacy-FAQ
[x21b]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21b-content-script.md
[x21]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21-extension.md
[n6]: README.md#n6
[ar1]: browser-and-safety.md#ar1
[x21p]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x21-extension.md#x21p-the-list-linkedin-looks-for-2026-10-28
[s7.6]: browser-and-safety.md#76-what-a-general-browser-agent-exposes
[n7]: README.md#n7
[s9.3]: #93-who-pays-by-product-form
[n9]: README.md#n9
[s10.3]: #103-the-candidates-own-key-subscription-agent-and-workflow
[n10]: README.md#n10
[n11]: README.md#n11
[s19.1]: #191-rules-that-hold-under-any-architecture
[as31]: evidence.md#as31
[s10.4]: #104-when-the-computer-sleeps
[x34]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-30-board-agents/README.md
[s13.4]: #134-casey-on-any-job-board-with-a-general-browser-loop
[s18.1]: README.md#181-decisions-the-maintainer-made
[R13.6]: ../../specs/13-chat-agent.md#r13-6
[s18]: README.md#18-decisions-made
[s13.2]: #132-the-phone-companion
[x9]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#68-a-cloud-browsers-machine-run-locally-x9
[l13]: evidence.md#l13
[r52]: https://cse.buffalo.edu/faculty/xmi/publication/resi_sp/
[ev6]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md
[s4.7]: finding-jobs.md#47-putting-the-right-jobs-first
[ev32-careeropsmd]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-competitor-analysis/career-ops.md
[ev31]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/archive/evidence/codex/design.md
[s3.2]: evidence.md#32-its-modules
[s10.1]: #101-each-form-against-the-candidates-needs
[ev32-careeropsdiscordmd]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-competitor-analysis/career-ops-discord.md
[arm-r2f]: evidence.md#142-the-arms
[arm-r1fe]: evidence.md#142-the-arms
[ev17]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x5-full-screen.md
[s15.10]: evidence.md#1510-x5-under-the-screen-lock-rerun
[r68]: https://developer.apple.com/library/mac/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/ScheduledJobs.html
[r69]: https://developer.apple.com/forums/thread/851231
[q-sleep]: README.md#18-decisions-made
[spec]: ../spec.md
[s5.7]: applying.md#57-settle-every-submit-by-reading
[s10.2]: #102-what-a-hosted-version-would-need
[ev3]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-17-ui-stack-spike/README.md
[ev4-readmemd101samescreens]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/README.md#101-same-screen-same-script-same-machine
[q-launch]: README.md#18-decisions-made
[s19.2]: #192-budgets-and-the-done-bar
[ev4-readmemd4thebrowsermea]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/README.md#4-the-browser-measured
[l4]: evidence.md#l4
[q-chrome-only]: README.md#18-decisions-made
[ev41]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-profile-routes/README.md
[r24]: https://developer.chrome.com/blog/chrome-two-week-release
[r25]: https://gs.statcounter.com/browser-market-share/desktop/worldwide/
[r18]: https://developer.chrome.com/blog/remote-debugging-port
[l16]: evidence.md#l16
[l15]: evidence.md#l15
[r51]: https://doi.org/10.1145/3278532.3278570
[s19.4]: #194-the-linkedin-module
[ev4-readmemd123doesasepara]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/README.md#123-does-a-separate-plugin-make-the-app-feel-slow
[s7.4]: browser-and-safety.md#74-what-linkedin-did-to-engines-other-than-chrome
[s11.1]: #111-the-ui-stacks
[s11.2]: #112-the-browser-engines
[s11.7]: #117-a-ui-drawn-in-rust-and-the-13-languages
[spec01]: ../../specs/01-skeleton.md
[spec04]: ../../specs/04-onboarding.md
[ev38]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-rust-ui/README.md
[ev40]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-outside-checks/README.md
[ui-4.6]: ../../specs/ui.md#46-casey
[s19.7]: #197-the-browser-host
[values-items]: ../../VALUES.md#what-we-stand-for
[spec14]: ../../specs/14-mobile.md
[q-mobile-sync]: README.md#18-decisions-made
[q-multi-resume]: README.md#18-decisions-made
[s5.4]: applying.md#54-missing-facts-decide-more-than-detection
[s22]: README.md#22-terms
[r76]: https://developer.apple.com/documentation/appkit/nsapplication/applicationiconimage
[q-workspace-lock]: README.md#18-decisions-made
[q-profile-run]: README.md#18-decisions-made
[s19.6]: #196-export-and-import
[s4.8]: finding-jobs.md#48-titles-and-job-types
[s12.6]: browser-and-safety.md#126-which-profile-the-app-drives
[l7]: evidence.md#l7
[as38]: evidence.md#as38
[s7.9]: browser-and-safety.md#79-limits-learned-respected-and-shared
[as34]: evidence.md#as34
[s4]: finding-jobs.md#4-finding-every-job
[as1]: evidence.md#as1
[x30]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x30-walled-boards.md
[s4.3]: finding-jobs.md#43-linkedin-as-a-source
[s4.4]: finding-jobs.md#44-the-large-job-boards
[r73]: https://openclaw-easy.com/skills/job-auto-apply.html
[r74]: https://github.com/umerkha2007/Linkedin-easy-apply-skill
[ev5]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/browser-agents.md
[ev34]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-30-board-agents/README.md
[as32]: evidence.md#as32
[s5]: applying.md#5-submitting-the-employers-form
[s7]: browser-and-safety.md#7-keeping-the-candidate-safe
[ev25-roadmapmd64phase3model]: ../../../../finds-you-jobs/docs/internal/applier/roadmap.md#64-phase-3-model-rung-measured-the-vision-loop
[s13.1]: #131-casey-the-chat-agent
[x13]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-30-architecture-tests/x13-candidate-touches-a-run.md
[x33]: #134-casey-on-any-job-board-with-a-general-browser-loop
[q-board-agent]: README.md#21-open-questions
[s21]: README.md#21-open-questions
[s8.4]: browser-and-safety.md#84-when-the-candidate-touches-a-run
[q-replace]: README.md#18-decisions-made
[s11.6]: #116-the-plans
[s11.8]: #118-where-the-form-fills-against-the-applying-findings
[ev5-4]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/browser-agents.md#4-tools-we-can-use-inside-the-app
[l2]: evidence.md#l2
[q-plugin-format]: README.md#18-decisions-made
[spec12]: ../../specs/12-linkedin-plugin.md
[spec11]: ../../specs/11-applier.md
[q-test-builds]: README.md#18-decisions-made
[r75]: https://v2.tauri.app/plugin/updater/
[ar4]: browser-and-safety.md#ar4
[ar6]: browser-and-safety.md#ar6
[s15.4]: evidence.md#154-x21-x21p-and-x21b-extensions
[ev39]: ../../../../finds-you-jobs/docs/internal/rust-rebuild/docs/browser.md
[ui]: ../../specs/ui.md
[n12]: README.md#n12
[q-export]: README.md#18-decisions-made
[r72]: https://jsonresume.org/schema
[s6.5]: linkedin.md#65-what-the-app-stores
[s18.2]: README.md#182-open-areas-and-the-options-in-each
[ar3]: browser-and-safety.md#ar3
[s5.8]: applying.md#58-how-other-agents-see-a-form-and-act-on-it
[ar14]: browser-and-safety.md#ar14
[sm-11]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#11-next-experiments
[sm-window]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#why-the-form-belongs-in-the-apps-own-window
[sm-x73]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#x73-how-much-guidance-a-model-needs
[sm-x72]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#x72-which-tools-work-alike-and-the-plan
[sm-x74]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#x74-electron-against-headless-chrome-in-tauri
[sm-lean]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#the-maintainers-lean-2026-12-03-headless-chrome-in-a-tauri-app
[spec09]: ../../specs/09-browser.md
[attempts-csv]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/attempts.csv
[s11.3]: #113-chrome-its-version-and-its-updates
[u-canvas]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r
[u-flowmanaged]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowManaged
[u-setsources]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-SetSources
[u-v11shared]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-V11SharedJobs
[u-caseycode]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-CaseyCode
[u-flowphone]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowPhone
[u-flowmcp]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowMcp
[u-v11ws]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-V11Workspaces
[u-flow1]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowFirstRun
[u-flow2]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowBuildProfile
[u-flow3]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowAutopilot
[u-flow4]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowApplyNow
[u-flow5]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowNeedsYou
[u-flow6]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowReferral
[u-flow7]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowMail
[u-flow8]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowPostJob
[u-flow9]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowCasey
[u-flow10]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowCrash
[u-flowboards]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowBoards
[u-flowinvite]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-FlowInvite
[u-arjun]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-PersonaArjun
[u-dana]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-PersonaDana
[u-kiran]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-PersonaKiran
[u-priya]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-PersonaPriya
[u-leah]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-PersonaLeah
[u-mei]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-PersonaMei
[u-asha]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-PersonaAsha
[u-vikram]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-PersonaVikram
[u-rafael]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-PersonaRafael
[u-onb]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-Onboarding
[u-onbai]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-OnbAI
[u-onbcredits]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-OnbCredits
[u-onbpath]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-OnbPath
[u-onbresume]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-OnbResume
[u-onbauto]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-OnbAutopilot
[u-tour1]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-TourFirst1
[u-caseyhelp]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-CaseyHelp
[u-shell]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-Shell
[u-shellroute]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-ShellRoute
[u-apps]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-Apps
[u-ref]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-Ref
[u-activity]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-Activity
[u-resume]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-Resume
[u-caseylimit]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-CaseyLimit
[u-v11out]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-V11OutOfCredits
[u-livecode]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-LiveCode
[u-usage]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-Usage
[u-v11credits]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-V11Credits
[u-v11signin]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-V11SignIn
[u-setmodels]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-SetModels
[u-v11pair]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-V11Pair
[u-ph-pair]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-V11PhonePair
[u-ph-deck]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-V11PhoneDeck
[u-ph-detail]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-V11PhoneDetail
[u-ph-report]: https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r#artboard-V11PhoneReport
[u-r5-26]: ../../specs/05-discovery.md#r5-26
[u-r11-45]: ../../specs/11-applier.md#r11-45
[u-r13-17]: ../../specs/13-chat-agent.md#r13-17
[u-r5-38]: ../../specs/05-discovery.md#r5-38
[u-r11-36]: ../../specs/11-applier.md#r11-36
[u-r11-40]: ../../specs/11-applier.md#r11-40
[u-r11-39]: ../../specs/11-applier.md#r11-39
[u-r10-18]: ../../specs/10-mail.md#r10-18
[u-r12-24]: ../../specs/12-linkedin-plugin.md#r12-24
[u-r11-41]: ../../specs/11-applier.md#r11-41
[u-r7-22]: ../../specs/07-tailoring.md#r7-22
[u-r5-36]: ../../specs/05-discovery.md#r5-36
[u-r5-37]: ../../specs/05-discovery.md#r5-37
[u-r11-1]: ../../specs/11-applier.md#r11-1
[u-r11-5]: ../../specs/11-applier.md#r11-5
[u-r11-42]: ../../specs/11-applier.md#r11-42
[u-r10-10]: ../../specs/10-mail.md#r10-10
[u-r6-20]: ../../specs/06-scoring.md#r6-20
[u-r11-37]: ../../specs/11-applier.md#r11-37
[u-r4-30]: ../../specs/04-onboarding.md#r4-30
[u-r4-20]: ../../specs/04-onboarding.md#r4-20
[u-05-57]: ../../specs/05-discovery.md#57-the-boards-table
[u-boardmatrix]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-21-board-matrix/README.md
[u-ledger]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/applications.csv
[u-s7]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-22-cost-per-application/README.md
[u-s9]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-22-instagram-rules/README.md
[u-s1]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-21-gmaps-by-exit/README.md
[u-s4]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-22-embedded-signin/README.md
[u-s8]: https://github.com/SrinivasRavi/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-22-agent-clients/README.md
[u-q-price]: README.md#21-open-questions
[u-r7-25]: ../../specs/07-tailoring.md#r7-25
[u-q-referral-friend]: README.md#21-open-questions
[u-q-spend-cap]: README.md#21-open-questions
[u-q-managed-phone]: README.md#21-open-questions
[u-q-student]: README.md#21-open-questions
[u-unidomains]: https://github.com/Hipo/university-domains-list
[u-decisions]: README.md#181-decisions-the-maintainer-made
[u-r5-30]: ../../specs/05-discovery.md#r5-30
[u-r11-44]: ../../specs/11-applier.md#r11-44
[u-r14-3]: ../../specs/14-mobile.md#r14-3
[u-r14-8]: ../../specs/14-mobile.md#r14-8
[u-r14-14]: ../../specs/14-mobile.md#r14-14
[u-codex-bug]: https://github.com/openai/codex/issues/38162
[u-j12]: ../test.md
[s19.8]: #198-users-journeys-and-screens-in-v010-and-v011
[ui-41-pb]: ../../specs/ui.md#41-the-sidebar
[test-61]: ../test.md#61-the-test-contract
[test-5]: ../test.md#5-the-applier-gate-and-the-other-live-gates
