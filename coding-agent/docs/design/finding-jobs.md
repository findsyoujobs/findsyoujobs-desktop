# Finds you jobs: finding every job

This file holds section [4][s4] of the design. Read [the hub][hub] first: it holds the labels, the decisions, the open areas and the terms. The section numbers are the same in every file.

## 4. Finding every job

**The need ([N1][n1]).** If a posting exists on the internet, the app finds it within the scan interval the candidate sets, stores it once, and shows it with its age. Each job the app misses hurts the candidate, because no later step can recover it. Fit is judged when the app scores a job, never when it scans. A poor fit is ranked lower, never hidden: the app doesn't gate jobs for the candidate (maintainer, Doc comment, 2026-11-18).

**The scan interval (Decision, maintainer, 2026-11-18).** The candidate sets how often the app scans: every hour, every few hours, every day, or each time the app opens. Onboarding asks, with every day as the default, and Settings keeps the choice. A candidate who wants hourly scans gets them.

### 4.1 Where a posting appears

A job posting can appear in 9 kinds of place. Most jobs appear in several at once: the employer's ATS board, then LinkedIn and an aggregator that copied it.

| Place | Examples | How a program reads it | What's measured | Limit |
|---|---|---|---|---|
| 1. An employer's ATS board on a hosted ATS | Greenhouse, Lever, Ashby, Workable, SmartRecruiters, Recruitee, Teamtailor, Personio, BambooHR, Breezy | A public JSON or XML endpoint per ATS board, with no key for reads [[3]][r3] [[4]][r4] [[5]][r5] | The old app reads 11 ATS families. 1 request per ATS board returns every open job with its full text on Greenhouse, Lever and Ashby [[E22]][ev22]. [X29][x29] read 300 Greenhouse jobs, and every required question on those 300 jobs' application forms, through the same API [[E15]][ev15-x26ownpathsubmitsmdx29] | Covers only ATS boards the app already knows ([section 4.2][s4.2]) |
| 2. An employer's ATS board on an enterprise ATS | Workday, iCIMS, SAP SuccessFactors, Oracle, Eightfold, Phenom | Workday: an undocumented JSON endpoint behind every careers site, `POST /wday/cxs/<tenant>/<site>/jobs` [[6]][r6]. The others: a web search finds the employer's careers page, and the app reads that page ([section 4.2][s4.2]) | The old app's Workday adapter pages through it [[E22]][ev22]. 1 author saw 2,000 open roles at NVIDIA, and whether Workday caps a listing is unknown [[6]][r6] | Workday's host number (`wd1` to `wd5`) can't be guessed. The endpoint is undocumented, so Workday can change it without notice. The others are unmeasured |
| 3. An employer's own careers page | Any site with a "Careers" link and no hosted ATS | The page's `JobPosting` JSON-LD, which Google's job search reads, and which Google tells employers to add [[1]][r1]. Otherwise the HTML | Not measured | 1 parser per site where no JSON-LD exists |
| 4. LinkedIn | linkedin.com/jobs | Signed out: 2 guest endpoints, 1 for search results and 1 per job. Signed in: the member search | 616 jobs for 1 query signed out ([X19][x19]). 904 of 916 job pages answered in [X27][x27]'s 9 hours, 0 sign-in walls ([section 15.9][s15.9]) | Hides where an off-site job applies ([section 4.3][s4.3]) |
| 5. Large job boards | Indeed, Glassdoor, Naukri, Seek, Foundit, Monster, Wellfound, Instahyre, Cutshort | Indeed marked its publisher API deprecated in 2023, and the endpoint stopped answering in 2024. Other access "is negotiated with Indeed" (a vendor's blog [[7]][r7]). Otherwise the pages in a browser, or a hosted scraper on the candidate's own token [[65]][r65] | A program outside the browser got 403 on every job page: plain `curl`, and `curl_cffi` copying Chrome's handshake ([X30][x30], [L4][l4]), and the old app's own client [[E22]][ev22]. Real Chrome read 150 pages on each job board with no pause and 0 blocks ([X30][x30], [section 4.4][s4.4]) | Indeed shows 1 results page signed out. Limits across days |
| 6. Aggregators of ATS boards | HiringCafe, The Muse, RemoteOK, Remotive, Arbeitnow | Public APIs on some, pages on others. Each can also be read as pages in a real browser ([below](#how-the-app-reads-each-place)) | The old app reads 4 of them: The Muse, RemoteOK, Remotive and Arbeitnow. It has no HiringCafe adapter (Fact, `sidecar/modules/scraper/adapters/` at `v0.5.9-beta` [[E1]][ev1]) | Each covers 1 part of the market: remote, tech, Europe or the US |
| 7. Search engine indexes | Google's job search, Google web search, Bing, Brave Search | Google's job results have no public API. Web search with `site:` filters, or the Brave Search API at 2,000 free queries a month [[E22]][ev22] | Google listed 13 LinkedIn job pages for 1 query in a week ([X20][x20]). Its `site:` results varied from 0 to 10 for the same query ([X28][x28]). For the large job boards, 3 of 10 engine-found jobs were still open ([X30][x30]) | Finds what the engine indexed, often after the job closed |
| 8. Social posts | LinkedIn posts that say "hiring", Hacker News "Who is hiring?", X, Reddit, Telegram and WhatsApp groups | LinkedIn posts through its posts search ([X18][x18]), first in priority (maintainer, 2026-11-18). HN has a public API [[9]][r9]. The rest through pages | The old app reads HN's monthly thread [[E22]][ev22]. People add comments to that thread all month, so the app reads it at the candidate's scan interval, not once a month. [X18][x18] read post authors from LinkedIn's posts search | Free text: an LLM pulls out the company, title and place |
| 9. Never posted | Roles filled by referral or internally | No program can read them | | A referral ask reaches them ([section 6][s6]). The candidate can also add such a job by hand, on the board or through Casey, like any other card ([spec 5 R5.17][R5.17]) |

Place 8 holds jobs that exist only as text. A founder's post that reads "hiring a backend engineer, DM me" has no ATS posting and no form. If a post links a posting, the app follows the link. If the post is text only, the model pulls out the company, title and place, and the next step is a message to the author, not a form ([section 6.2][s6.2]).

**Job alert mails, place 10.** A job board mails the candidate the jobs that are new since its last alert for a saved search. The app reads those mails as 1 more source ([section 4.9][s4.9]). Each link in an alert goes through the job board's tracking redirect, and a job may close before the app reads the mail (Hypothesis, not measured).

| Place | Examples | How a program reads it | What's measured | Limit |
|---|---|---|---|---|
| 10. Job alert mails | LinkedIn, Indeed, Naukri and Glassdoor alerts | The job-search mailbox, from build step 10 in v0.1.0 ([spec 10 R10.12a][R10.12a]) | Not measured | Needs the candidate's mailbox. A candidate with no mailbox in the app gets no alerts |

**The source behind each alert (maintainer, 2026-11-18).** A job alert mail reports what one job board's saved search found. The app can run that search itself, at the candidate's scan interval, and skip the mail. The maintainer wants the app to find these sources and scan them directly, so the candidate doesn't have to sign up for alerts. The mail stays useful as a check: a job in an alert that the app's own scan missed is a gap in the scan ([section 4.6][s4.6]).

<a id="how-the-app-reads-each-place"></a>**How the app reads each place (Open, maintainer, 2026-11-18).** The maintainer asked why pages in a real browser aren't an option for every place, above all for unofficial endpoints. Each place can be read in 2 ways:

| Way | For it | Against it |
|---|---|---|
| R1. An API or endpoint, from the app's own HTTP client | 1 request returns many jobs. No browser needed | An undocumented endpoint can change without notice. The large job boards refused it ([X30][x30]) |
| R2. The pages in real Chrome, on the app's own profile ([ADR 0001][adr1]) | Reads what a person sees. It is the same request the site's own page makes, such as Workday's careers page calling `/wday/cxs/` | Slower per job. Uses the browser while it runs |

A place with an official public API, such as Greenhouse's Job Board API, has nothing to gain from R2. An undocumented endpoint, such as Workday's, can break without notice, and R2 keeps working when it does.

**Lean.** For the large job boards: R2 90%, R1 10% (the maintainer's Lean, 2026-11-18). For Workday: R2 50%, R1 50%. For official APIs: R1 90%, R2 10%.

**A shared list of Workday sites (maintainer's question, 2026-11-18).** The maintainer asked whether a repository keeps each Workday careers site's endpoint up to date, so the app could use it as is. A search on 2026-11-20 found none: the 10 newest "workday jobs scraper" repositories have 0 to 4 stars, and most front a paid Apify actor ([evidence][ev-wd-lists]). A package like that can be taken over and send the candidate's agent to a phishing page, as the maintainer warned. So the app keeps Workday sites in its own employer list ([section 4.2][s4.2]), and opens a site only on a Workday host.

**How the app reads an employer's own page (Open).** Place 3 is not measured, so no read has a result yet. These are the options:

| Option | What it reads | For it | Against it |
|---|---|---|---|
| E1. JSON-LD | The page's `JobPosting` data, from the raw HTML with no browser [[1]][r1] | 1 request, no model. Google tells employers to add it | Absent on a page that doesn't publish it |
| E2. The rendered DOM | The page after the browser runs its scripts, as Chrome's Elements tab shows it | Reads a page that builds its jobs with JavaScript, where plain HTTP returns empty HTML | Needs the browser |
| E3. The page's text to a model | The rendered text | Works on any layout | 1 model call per page |
| E4. A screenshot to a vision model | The page as drawn | Works when the text is unreadable | Costs more than text (Hypothesis) |
| E5. A parser per site | Code written for 1 site | Exact and free once written | 1 parser per site, and it breaks when the site changes |
| E6. E1 to E4 in order, stopping at the first that gives a job | The cheapest read that works | Cost falls with each page that E1 answers | Untested on any page |

**Lean.** E6 50%, E2 15%, E3 15%, E1 10%, E4 5%, E5 5%.

**What breaks first at scale.** career-ops reads 121 job sources with plain HTTP and no browser. Its first scale limits were DNS and idle sockets, never a site's rate limit. A full sweep made about 37,000 lookups of 1 hostname, so career-ops now caps lookups at 400 a minute and caches each answer for 5 minutes. Idle sockets piled up at about 1 per ATS board, and iCIMS then lost 60% to 86% of its ATS boards. So career-ops gives each ATS board its own connection pool and closes it when the ATS board finishes (Fact [[E32]][ev32-careeropsmd]). The app's scanner caches lookups and closes each ATS board's connections from the start.

Market share decides which ATS adapters matter most. Across the 13,000 or more companies in Jobscan's data, Greenhouse had 19.0%, Workday 17.5%, Lever 15.6% and iCIMS 14.4% (Fact (press) [[10]][r10]). Workday ran talent acquisition at over 40% of the Fortune 500 in 2026 [[10]][r10], and at 31.1% of the 318 employers ResumeGeni tracked on 2026-11-03, behind Greenhouse at 33.3% [[11]][r11]. The samples differ in method, so each share is approximate.

### 4.2 Employers the app doesn't know yet

Places 1 and 2 answer every question about an ATS board the app knows, and nothing about an ATS board it doesn't. The old app's registry held 315 ATS boards, picked by hand for 1 candidate in India [[E22]][ev22]. A new candidate in another city or field starts with the wrong list.

**How the list grows (Decision, maintainer).** The list of employers and the ATS each one uses lives in a public GitHub repo that agents read and write, with checks that keep it fresh and free of malware. Which repo holds it is open ([Q-REGISTRY][q-registry], [section 18.1][s18.1]). Each scan also runs web searches limited to ATS hosts and career pages, and joins a job board's job to the employer's page when a search finds it ([spec 5 R5.30][R5.30]). The candidate adds an employer by following a company or pasting a careers link ([spec 5 R5.19][R5.19]). From v0.1.1, a server we host runs managed job search, build step 16 ([build order][s20]).

The 10 ways compared before these decisions, D1 to D10 with their measurements, are in the lab's copy of this section ([the ways, D1 to D10][old-ways]). Whether to buy a paid dataset of postings is part of [Q-REGISTRY][q-registry].

**Terms used in this section.** A registry is a list of company and ATS board pairs. Provenance is where 1 entry came from: which install or source reported it, when, and from which page. Poisoning is a false entry, such as a scam board, that reaches every user of a shared registry. Moderation is the check an entry passes before other users get it.

**1 employer, many boards.** The rule "1 employer has 1 careers site and 1 ATS board" fails in at least 4 cases. An acquired company's jobs move to the parent's Workday. 1 company runs 2 brands on 2 boards. A staffing agency posts the employer's job on its own board. An employer moves from 1 ATS to another, and the old board's address dies. So a registry entry keeps its source, the date it was last checked, and every board found for the employer.

**Scam jobs (Open).** HTTPS does not stop a scam board, because a certificate is free from Let's Encrypt and scam sites use one. Nobody has counted scam postings in a real scan. These are the options, and they combine:

- **A host rule.** Keep an entry only if its host is a known ATS, such as `greenhouse.io`, `lever.co` or `myworkdayjobs.com`, or a domain that matches the employer's own. It costs no call, and it drops a real employer on an unknown host.
- **A model check per posting.** It reads each posting for the signs of a scam. It costs 1 call per job.
- **The 3 candidate-protection flags.** Yellow, orange and red flags on the job, from the score prompt ([section 4.7][s4.7]). They are a Decision, and they warn without dropping the job.

**Lean.** The host rule 45%, the flags alone 40%, a model check per posting 15%.

**Every way is cheap compared with the model.** An ATS board read costs 1 HTTP request and no model call. The old app's full scan of 315 ATS boards made 0 LLM calls [[E22]][ev22].

### 4.3 LinkedIn as a source

LinkedIn shows jobs to signed-out visitors, so the app can read them with no account at risk ([X7][x7], [X19][x19]). Each job page gives the title, company, date, applicant count, description and criteria. The search endpoint gives 10 cards a page.

The old app's plan was to find a job on LinkedIn and follow it to the employer's form ([AS3][as3]). Signed out, LinkedIn hides exactly the field that plan needs: where an off-site job's Apply button leads.

In [X27][x27], 664 of 904 jobs applied off LinkedIn. Every one of the 664 opened a sign-in box with no employer address in the page (Fact (lab), [[E21]][ev21]). So LinkedIn finds the job, and the app finds the employer's form another way: the employer's ATS board in the employer list ([section 4.2][s4.2]), a web search limited to ATS hosts ([spec 5 R5.30][R5.30]), or 1 signed-in click on Apply.

**What LinkedIn's applicant count means.** A job page shows a label such as "Over 200 applicants". It may count clicks on Apply rather than finished applications, so the app never shows it as "200 people competing" (Hypothesis, not tested). Signed out, the label stops at "Over 200 applicants", and 439 of 980 jobs in [X27][x27] showed that cap ([section 1][s1]). The maintainer sees "Over 100 applicants" when signed in (maintainer, 2026-11-18), so the signed-in label caps lower.

LinkedIn limits the signed-out tier by IP and request rate ([L9][l9]). [X27][x27] is the test at the product's volume ([section 15.9][s15.9]). Over 2 days, 8 of 1,048 answered requests drew HTTP 429 on day 1 (0.8%) and 18 of 756 on day 2 (2.4%), with 0 sign-in walls ([section 15.9][s15.9]). How many jobs a day the tier gives before 429s climb is still unmeasured. Signed-out discovery is v0.1's Decision ([section 18.1][s18.1]).

**Job discovery on LinkedIn (Decision, maintainer).** v0.1 reads LinkedIn's signed-out search, as 1 more job board of each scan at 7 pages of results an hour ([spec 12 R12.4][R12.4]). v0.2 adds a cookieless Apify actor, a hosted scraper the candidate runs on their own Apify token. The session cookie and the password never leave the device (maintainer's rule).

### 4.4 The large job boards

Indeed, Glassdoor, Naukri and Seek hold jobs that appear nowhere else, mostly from employers with no hosted ATS. [Spec 5 R5.26][R5.26] decides how the app reads them. It reads every job board in real Chrome, and its board table lists each board's quirks. These facts from [X30][x30] back it (Fact (lab) [[E29]][ev29]):

- **Plain HTTP fails on job pages.** A client that copies Chrome's TLS handshake got 403 on 10 of 10 job pages on Indeed and on Glassdoor. The same client read 904 of 916 LinkedIn job pages in [X27][x27] ([[E29]][ev29-x30walledboardsmdplain]).
- **Real Chrome reads at volume.** With no pause between pages, Naukri, Seek and Glassdoor each served 150 pages signed out, and Indeed 150 pages signed in, with 0 blocks ([[E29]][ev29-x30walledboardsmdthebu]). Indeed signed out shows 1 results page a search, then asks for a sign-in.
- **The route matters.** Every Indeed job opened by a click on its result loaded. Only jobs opened by their address showed Cloudflare's "Verify you are human" box.
- **A click clears the box.** The box sits inside a closed shadow root that page queries can't reach. CDP's DOM tree with `pierce` finds it, and 3 of 3 boxes on Indeed cleared with 1 human-shaped click each.
- **Indeed hides a trap link.** Each results page holds 1 job link with `display: none` and a patterned key, such as `a1b2c3d4e5f67890`, that no person can reach ([[E29]][ev29-x30walledboardsmdindee]).
- **A click can file an application.** On Naukri, "Apply on company site" records an application on the candidate's account, which Naukri may show to recruiters ([[E29]][ev29-x30walledboardsmdnaukr]).
- **A job board profile is a form too.** Seek's resume reader made 7 errors on a 1-page resume, so the app reads every profile field back against the master resume ([spec 11 R11.29][R11.29], [[E29]][ev29-x30walledboardsmdseeks]). Seek also requires a home location from its own Australian and New Zealand list.
- **Search engines index old postings.** Only Brave and DuckDuckGo answered a `site:` query for single job pages, and 3 of the 10 Brave-found jobs that [X30][x30] opened were still open.

Every run lasted 1 day on 1 IP, so a daily read for weeks is unmeasured. The full experiment, with its tables, is [X30][x30].

### 4.5 Fresh, alive and stored once

**Freshness.** A posting's age decides the candidate's odds, so the app reads every source at least once a day and shows each job's age. The old app re-read a job's page when no complete ATS board had listed it for 2 days [[E1]][ev1].

**Dead and ghost postings.** A posting can stay up after the role is filled. Before it spends money on tailoring, the app reads the posting once more, and a closed posting ends the run ([spec 11 R11.12][R11.12]).

**Stored once.** The same job arrives from several places. The old app removes duplicates in 4 layers: the source's own job ID, the canonical URL, a content hash, and a near-duplicate text check (SimHash) that marks cross-listings without merging them [[E22]][ev22]. The app marks a near-duplicate pair and keeps both postings. If 2 sites list the job for the same place, the candidate sees 1 row. If the app is not sure, they see both rows ([spec 5 R5.9][R5.9]).

**The posting ID is the only safe key (Fact, 2026-11-09).** Stripe's public Greenhouse board listed 768 jobs on 2026-11-09 ([[E43]][ev43]). Neither the text nor the title marks 1 job:

- "Software Engineer, New Grad" has 8 postings with 8 IDs: Dublin, London, Toronto, Taiwan, Singapore, Bucharest, Bangalore, and 1 posting for San Francisco, Seattle and New York together. The Dublin and London texts are identical.
- 2 postings titled "Software Engineer" in Seattle share 41% of their text, so they are 2 teams.
- Databricks lists "Solutions Architect" 14 times across cities, and 1 "Associate Product Manager, New Grad (2027 Start)" posting covers Bellevue, Mountain View and San Francisco.

So 1 posting can cover several cities, and 2 identical texts can be 2 jobs. A merge by text would have joined the Dublin and London postings, which are 2 jobs.

**Timestamps.** Each job keeps 4 times apart: the date the source says it was posted, the first time the app saw it, the last time a scan listed it, and the last time the app checked its page. The job's age on screen is the source's date, else the first time seen.

**A partial scan never closes a job (Requirement).** If a board that listed 300 jobs returns 20, the scan is partial, and the 280 missing jobs stay open.

**When a job closes (Open).** 2 options remain. A job closes only when its own page says so. Or it also closes when no complete scan has listed it for 2 days and its own page then fails to load, as in the old app.

**Lean.** Its own page or 2 days absent and a failed load 80%, its own page alone 20%.

### 4.6 Measuring coverage

"Every job" needs a number. The proposal below is a Hypothesis, for [spec 5][spec5].

Each week, for the candidate's own titles and places, the app takes a random sample of jobs from 2 outside lists: LinkedIn's signed-out search and Google's job results. The share of the sample that the app already holds is its recall. Each sampled job that the app missed names the place it came from, and that place names the next adapter to build.

### 4.7 Putting the right jobs first

**The need ([N2][n2]).** If 10,000 postings match and the candidate sends 1,000 applications, the app has to rank them. A score is a 0 to 100 number on each job, for how well it fits the candidate's resume and preferences. The LLM method also gives reasons and gaps. Jev and keyword scoring give a number with no reasons, so reasons are a strong want, not a requirement of every method (maintainer, 2026-11-18). The Discover screen sorts by it, and autopilot applies above a threshold.

v0.1 ships 3 methods, each with its price shown (Requirement). The figures come from the old app's bench: 114 frozen postings, the maintainer's resume, and the old LLM scorer on Claude Opus as the reference ranking (Fact [[E24]][ev24]).

| Method | What it is | Rank agreement with the reference (Spearman) | Cost a job |
|---|---|---|---|
| LLM scoring | The candidate's LLM reads the resume, posting and preferences, writes reasons, and returns 7 typed factors | The reference | About $0.24 on Opus through the CLI. Far less on a direct call to a cheap model ([section 9][s9]) |
| Jev scoring | A hosted decision model, through OpenRouter, answers 5 graded and 2 yes-or-no questions in 1 request. The app's arithmetic makes the total | +0.911 for the 1-question shape | $0.000223, measured |
| Keyword scoring | No model: term overlap, resolved place and seniority | +0.484 | $0, about 1 ms |

- **Jev is steadier than the LLM.** On byte-identical postings the LLM's score varied by 6 points, and Jev's varied by 1.
- **The shipped Jev shape was never benchmarked.** The +0.911 is the 1-question shape. Step 6 re-runs the shipped shape, for about $0.05, before Jev becomes anyone's default.
- **A score keeps its method.** LLM wins over Jev, and Jev over keyword. Automatic scoring fills only unscored and keyword-scored jobs. Anything else changes only on the candidate's Rescore click (Requirement, maintainer).
- **A 4th method failed.** Laya, a family of small local models, gave every job nearly the same score: Spearman -0.089, scores from 56 to 62. A fine-tune reached +0.480 and stopped for lack of memory (maintainer).

**Prompts.** career-ops is an open-source job-search tool, MIT-licensed [[16]][r16]. The old app's score, tailor and cover prompts came from career-ops at commit `8369b40`. Since then career-ops moved its strongest guards from the prompt into code [[E7]][ev7]:

| Prompt | Upstream change | Decision ([Q-PROMPTS][q-prompts], maintainer) |
|---|---|---|
| Score | A two-pass match table: importance from the posting alone, then the match against the resume. 5 importance bands, 3 evidence tiers, at most 12 rows | Take it |
| Score | Work authorization tiers. Only "no sponsorship" counts against the job | Take it, with no effect on the score |
| Score | The posting is untrusted data: text aimed at an AI is quoted, never followed | Take it |
| Score | Flags for recruiter identity, unpaid roles and fees asked of the candidate | Take these 3 as flags, each with its color and reason on the job: yellow when the recruiter's identity can't be checked, orange when the role looks unpaid, red when the candidate is asked for a fee (maintainer). A flag warns and never hides the job ([section 4.2][s4.2]) |
| Tailor | A fact gate in code that blocks a number, employer, degree or date the resume doesn't hold. A changed title in the title field only warns. A structure check blocks a newer job listed below an older one [[E32]][ev32-careeropsmd] | Take them, in code, with the title check blocking too |
| Tailor | JSON out, and the app renders it | Take it |
| Tailor | A hiring-manager audit by a second LLM call | Leave it out of v0.1. It doubles the model spend per job |
| Cover | The same fact gate, and no posting means no letter | Take it |

**A green flag (Open, maintainer's question, 2026-11-18).** The maintainer asked whether a green flag would help on a job that needs none of the 3. The design so far shows no flag on such a job. These are the options:

| Option | What the candidate sees | For it | Against it |
|---|---|---|---|
| F1. No green flag | Nothing on a clean job | 1 less color on every card | A job the score prompt never checked looks the same as a clean one |
| F2. A green flag once the checks ran and none fired | Green on a checked, clean job, nothing on an unchecked one | Tells "checked and clean" apart from "not checked yet", such as a keyword-scored job | 1 more color on most cards |

**Lean.** F2 60%, F1 40%.

### 4.8 Titles and job types

**Suggested titles (Decision, maintainer, [Q-ROLE-SUGGEST][q-role-suggest]).** Many candidates don't know which job titles fit their experience. 5 messages in career-ops's Discord asked for suggested titles, and its maintainer called that "the sharpest bit of feedback I've had this month" [[E32]][ev32-careeropsdiscordmd]. So after the candidate imports a resume, onboarding makes 1 LLM call that returns the titles the resume fits. The app adds them to the candidate's titles at once, and the candidate removes, edits or adds any. In the job search preferences, a Suggest button beside the titles opens the same list, and a tap adds a title. The list stays behind that button, so the preferences screen shows only the candidate's own titles.

**Job types (Decision, maintainer).** Onboarding and the job search preferences show 1 toggle per job type: full time, part time, contract, temporary, internship, volunteer, per diem and other. Every toggle is on by default. The 8 types are the `employmentType` values of Google's job posting data, which many job pages publish [[1]][r1]. A job whose source states no type passes every type filter, because a missing value never hides a job from the candidate.

**Remote with limits.** A job marked remote can still require a country, a time zone or travel. So the app keeps the posting's own text beside the remote filter, and the score reads that text ([section 4.7][s4.7]).

### 4.9 The job-search mailbox

**What the mailbox does (Decision, maintainer).** The candidate adds the job-search mailbox in the app and manages its sign-in there ([section 5.2][s5.2]). The mailbox is a setting of each workspace, not of the app. 2 workspaces may share 1 mailbox (maintainer, 2026-11-18). The app reads 3 kinds of mail from it. Codes and receipts settle accounts and submits (sections [5.2][s5.2] and [5.7][s5.7]). Replies from employers move each application's stage. Job alert mails are a job source ([Q-ALERT-MAIL][q-alert-mail]).

**No mailbox at all (Requirement, maintainer, 2026-11-18).** A candidate may add no mailbox. Every user journey then still works, with the candidate doing by hand what the mail did:

| Journey | With a mailbox | With no mailbox |
|---|---|---|
| An ATS account's email code or link | The app reads it and enters it ([section 5.2][s5.2]) | The app shows the page and asks the candidate to enter the code |
| Settling a submit | The page, then the receipt mail ([section 5.7][s5.7]) | The page alone. A page that doesn't confirm leaves the card as "unconfirmed" for the candidate to check |
| An employer's reply | Moves the card's stage | The candidate moves the card |
| Job alert mails | A source (place 10) | No alerts. The app's own scans still run |
| A password reset | Through the mailbox | The candidate resets it, and the app stores the new password |

**Settings belong to the workspace (maintainer, 2026-11-18).** Almost every setting is per workspace, the mailbox and the email address included. Only what workspaces share by design, the browser profile and the limit ledgers ([section 13.3][s13.3]), is per app.

**1 email address everywhere (Requirement, maintainer).** The "job-search email address" is the email address of the job-search mailbox, never a postal address. The candidate uses 1 job-search email address on every job board account, every ATS account and every application. Onboarding says so, and says why: the app reads only that mailbox, so a reply sent to another address never moves a stage, and an alert sent elsewhere never becomes a job. The app fills that address on every form itself. If a job board account or an imported application shows another address, the app names the account and asks the candidate to change it there. The same check covers the resume (Decision, maintainer, 2026-11-09). If the master resume's email differs from the job-search email address, the app tells the candidate that auto-apply and tracking work best with 1 address everywhere. The check runs at the second of the 2 steps, resume import or mailbox sign-in, whichever comes later.

**How the app reaches the mailbox (Decision, maintainer, [Q-MAIL-ACCESS][q-mail-access]).** The app signs in through each provider's own OAuth: Google for Gmail, Microsoft for Outlook, and every other provider that offers OAuth. OAuth is the provider's standard sign-in for apps, and the candidate clicks 1 button. An IMAP login with an app password stays as the second way in, so a candidate on any provider gets the service. The cost is Google's verification of the project's OAuth client, because Gmail's read scopes are restricted [[70]][r70]. The phone sync needs no Google sign-in. From v0.1.1 our server relays it, end to end encrypted, and pairing on the same Wi-Fi works without the server ([section 13.2][s13.2]). 3 ways were compared:

| Way | The candidate's setup | Limits |
|---|---|---|
| IMAP with an app password | Turn on 2-step verification, create an app password, paste it into the app | Since 2025-03-14, a Google account accepts no plain password from an outside app over IMAP. Google's page says "You will no longer use a password for access (with the exception of app passwords)" (Fact (vendor) [[99]][r99]). An app password needs 2-step verification. Whether a Workspace admin can block it, the page doesn't say (Hypothesis). A password change revokes every app password (Fact (vendor) [[71]][r71]). The lab reads its mailbox this way ([`runner/py/mail_code.py`](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/runner/py/mail_code.py)) |
| OAuth through the project's own Google client | 1 sign-in click | Google treats Gmail's read scopes as restricted. A public app needs Google's verification, and an app that reaches the data "from or through a third-party server" also needs a security assessment every 12 months [[70]][r70]. The app keeps mail on the device, so it may need no assessment (Hypothesis, to confirm with Google in writing) |
| OAuth through the candidate's own Google client | Create a Google Cloud project and an OAuth client. career-ops's Gmail plugin works this way [[E32]][ev32-careeropsmd] | Too many steps for a candidate who doesn't code |

An app password is a 16-character code that Google issues to an account with 2-step verification. It lets a program that can't run Google's own sign-in, such as an IMAP mail reader, read the mailbox. Gmail and Outlook use OAuth, so an app password matters only for the IMAP way in.

OAuth comes first because IMAP with an app password takes 4 manual steps, 2-step verification among them. IMAP with an app password stays for a provider that offers no OAuth, and for a candidate who prefers it, because the app turns no candidate away over a sign-in method. Onboarding suggests a Gmail or Outlook address for the job search, and the candidate can use any mailbox.

**Which mail the app reads (Decision, maintainer).** A setting picks 1 of 3 scopes: all mail, 1 folder, or 1 label. A folder is a mail folder, such as Outlook's. A label is a Gmail tag that the candidate's own filter puts on mail. All mail is the default, because the job-search mailbox is fresh and holds only job-search mail. A candidate who uses a personal mailbox picks a folder or a label, and the app reads nothing outside it.

**Telling 1 mail from another.** The app sorts each mail inside the scope in 3 passes:

1. **Sender rules, at $0.** Each job board and each ATS family mails from a small set of addresses, such as Workday's `<tenant>@otp.workday.com` ([section 5.2][s5.2]). A rule per sender gives the mail its kind, and a parser per job board takes the job links out of an alert.
2. **Finding the application a mail is about.** The mailbox is 1, and the applications are up to 1,000. Ashby sends its employers' mail from 1 address, `no-reply@ashbyhq.com` ([X12][x12]'s Atlan receipt, [section 15.2][s15.2]), so the sender alone can't tell a rejection from 1 Ashby employer apart from a rejection from another. The app reads the employer's name, the ATS tenant in the links and the role title from the mail, and matches them to 1 application. If 2 applications match, such as 2 roles at 1 employer, the app shows the mail beside both and moves neither. It also logs the conflict at the WARN level, so the maintainer can study how often it happens before the design handles it in code ([section 19.1][s19.1]).
3. **The model, only for what no rule matched.** It reads the sender, the subject and the start of the body, and returns 1 label: alert, code, receipt, rejection, interview, assessment, offer or other.

Sender rules come first because they cost nothing, give the same answer every time, and can be tested on recorded mails.

**Stage updates.** A rejection, an interview invite, an assessment or an offer moves the application's stage. The app shows the mail beside the change, and the candidate can undo it. A stage change can be undone, so it may come from a model's label. An interview invite, an assessment or an offer sends 1 notification, because only the candidate can act on it. A receipt or a rejection updates the Applications screen with no notification ([N12][n12]).

**The History tab (Requirement, maintainer, 2026-11-09).** Each application card has a History tab that lists every stage change, newest first. Each row names the old and new stage, the time, and who made the change: the app or the candidate. If a mail caused the change, the row links that mail. The candidate then sees why a card moved, and the maintainer can find where the mail labels go wrong, such as 2 applications at 1 employer.

To build that tab, the app stores 1 row per mail it acts on: the provider's message ID, the thread ID, the sender, the date, the label, the matched application and who acted. The body stays in the mailbox, linked by its message ID. A newer mail never replaces an older one's row. If an interview invite arrives and a late rejection for another role at the same employer follows, both rows stay, each tied to its own application.

The Interviewing stage stays 1 stage (maintainer, 2026-12-22). The History tab names each interview mail, which carries the step.

**Alert mails as a source.** Each job link in an alert goes through the same deduplication as every other source ([section 4.5][s4.5]). A link to a job board's own job page is read like any job board job ([section 4.4][s4.4]). The candidate points each job board's alerts at the job-search mailbox.

<!-- link targets -->
[s4]: #4-finding-every-job
[hub]: README.md
[n1]: README.md#n1
[r3]: https://developers.greenhouse.io/job-board.html
[r4]: https://github.com/lever/postings-api
[r5]: https://developers.ashbyhq.com/docs/public-job-posting-api
[ev22]: ../../../../finds-you-jobs/docs/internal/archived/discovery.md
[x29]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md#x29-required-questions-on-300-greenhouse-forms
[ev15-x26ownpathsubmitsmdx29]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md#x29-required-questions-on-300-greenhouse-forms
[s4.2]: #42-employers-the-app-doesnt-know-yet
[r6]: https://dev.to/udaninn/workday-job-boards-have-a-json-api-too-its-just-better-hidden-23fl
[r1]: https://developers.google.com/search/docs/appearance/structured-data/job-posting
[x19]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#105-x19-linkedins-logged-out-job-search
[x27]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#159-x27-signed-out-job-search-at-the-products-volume
[s15.9]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#159-x27-signed-out-job-search-at-the-products-volume
[s4.3]: #43-linkedin-as-a-source
[r7]: https://jobspipe.dev/blog/indeed-publisher-api
[r65]: https://apify.com/
[x30]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x30-walled-boards.md
[s4.4]: #44-the-large-job-boards
[ev1]: https://github.com/SrinivasRavi/finds-you-jobs/tree/v0.5.9-beta
[x20]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#106-x20-does-google-list-linkedin-job-pages-today
[x28]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x28-people-search-engines.md
[r9]: https://hn.algolia.com/api
[x18]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-22-linkedin-automation-tools/linkedin-automation-tools.md#104-x18-posts-search-and-a-click-on-a-posts-author
[s6]: linkedin.md#6-referral-asks-on-linkedin
[s6.2]: linkedin.md#62-the-referral-and-posts-flows
[s4.9]: #49-the-job-search-mailbox
[ev32-careeropsmd]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-competitor-analysis/career-ops.md
[r10]: https://geekflare.com/guides/ats-stats/
[r11]: https://resumegeni.com/research/ats-market-share-2026
[q-registry]: README.md#21-open-questions
[x7]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#66-linkedin-signed-out-x7
[as3]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#as3
[ev21]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/runner/py/x27.py
[s1]: README.md#1-the-candidate-and-the-work
[l9]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#l9
[ev29]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x30-walled-boards.md
[ev29-x30walledboardsmdindee]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x30-walled-boards.md#indeeds-hidden-job-links
[ev29-x30walledboardsmdnaukr]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x30-walled-boards.md#naukri-records-an-apply-click-as-an-application
[ev29-x30walledboardsmdplain]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x30-walled-boards.md#plain-http-arm-h
[ev29-x30walledboardsmdseeks]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x30-walled-boards.md#seeks-account
[R11.29]: ../../specs/11-applier.md#r11-29
[ev29-x30walledboardsmdthebu]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x30-walled-boards.md#the-burst-no-pause-until-the-first-block
[R11.12]: ../../specs/11-applier.md#r11-12
[ev43]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-09-duplicate-postings/README.md
[spec5]: ../../specs/05-discovery.md
[n2]: README.md#n2
[ev24]: ../../../../finds-you-jobs/docs/internal/evidence/2026-09-25-scoring-bench
[s9]: product-and-build.md#9-what-it-costs-to-run
[r16]: https://github.com/career-ops-hq/career-ops
[ev7]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-20-prompts-vs-career-ops/prompts-vs-career-ops.md
[q-prompts]: README.md#18-decisions-made
[q-role-suggest]: README.md#18-decisions-made
[ev32-careeropsdiscordmd]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-competitor-analysis/career-ops-discord.md
[s4.7]: #47-putting-the-right-jobs-first
[s5.2]: applying.md#52-accounts
[s5.7]: applying.md#57-settle-every-submit-by-reading
[q-alert-mail]: README.md#18-decisions-made
[q-mail-access]: README.md#18-decisions-made
[r70]: https://developers.google.com/identity/protocols/oauth2/production-readiness/restricted-scope-verification
[s13.2]: product-and-build.md#132-the-phone-companion
[r99]: https://knowledge.workspace.google.com/admin/sync/transition-from-less-secure-apps-to-oauth
[r71]: https://bluemail.me/app-password/gmail/
[x12]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x12-off-the-shelf-agents.md
[s15.2]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#152-x12-ready-made-agents-on-real-forms
[s19.1]: product-and-build.md#191-rules-that-hold-under-any-architecture
[n12]: README.md#n12
[s4.5]: #45-fresh-alive-and-stored-once
[s13.3]: product-and-build.md#133-workspaces-in-v011
[s4.6]: #46-measuring-coverage
[l4]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#l4
[ev-wd-lists]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-20-workday-tenant-lists/README.md
[R5.9]: ../../specs/05-discovery.md#r5-9
[R5.17]: ../../specs/05-discovery.md#r5-17
[R5.19]: ../../specs/05-discovery.md#r5-19
[R5.26]: ../../specs/05-discovery.md#r5-26
[R5.30]: ../../specs/05-discovery.md#r5-30
[R12.4]: ../../specs/12-linkedin-plugin.md#r12-4
[R10.12a]: ../../specs/10-mail.md#r10-12a
[adr1]: ../../adr/0001-desktop-stack.md
[s18.1]: README.md#181-decisions-the-maintainer-made
[s20]: README.md#20-the-build-order
[old-ways]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/28ab337/coding-agent/docs/design/finding-jobs.md#42-employers-the-app-doesnt-know-yet
