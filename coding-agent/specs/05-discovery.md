# Step 5: discovery and the Discover screen

## 1. Outcome

The app scans the job sources in its sources registry on a schedule the user picks, keeps only postings that match the user's search, drops duplicates, and fills the Discover screen. The user can add a job by link or by pasting the posting, follow a company so every scan reads its board, trash a job or delete it forever, and see which sources worked on the Usage screen. Closed postings get noticed.

## 2. Scope

**In.** The `sources` crate and the sources it ships with. The scan operation. Filters. Dedupe (URL, text hash, fingerprint) and the duplicate notice. Add a job by link or text, and adding a link later. Following a company. The sources registry. Keys for the keyed sources. Trash, tombstones, expiry. Liveness. The Discover screen without scores. The discovery section of Usage. The scan-interval question in onboarding.

**Out.**

- Scores, "Best match", "Why it fits you": step 6.
- Apply with referral and Apply now, the 2 buttons that create the application a tailored resume needs: step 7 (old app D9).
- LinkedIn's signed-out search: its row and its rules are in [spec 12 section 5.7][s12-5.7].

## 3. What the old app teaches

| Read | What it holds |
|---|---|
| `sidecar/modules/scraper/adapters/` | 20 adapters, 1 file each, with their endpoints ([section 5.2][s5.2]) and which ones fetch a detail page for the description |
| `sidecar/modules/scraper/scraper.py` | The scan: fetch concurrently (8 at once), merge in source order, canonicalize, drop broken rows, filter, cap, annotate trust, dedupe by URL with first-seen winning |
| `sidecar/modules/scraper/http.py` | 20 s timeout, 20 MB cap, an honest user agent for ATS and board APIs, browser headers for search boards, a 429 opens a per-host cool-down (default 60 s, at most 15 min), a 0.3 to 0.9 s jittered pause between pages |
| `sidecar/modules/_shared/url_guard.py` | The SSRF guard: no loopback, `.local`, private, link-local or unspecified address, re-checked on every redirect |
| `sidecar/modules/scraper/canonical.py` | URL canonicalization: tracking parameters stripped, the rest sorted, `www.` and meaningful parameters (Greenhouse's `gh_jid`) kept; SmartRecruiters' posting URL normalized to `/<company>/<id>` |
| `sidecar/modules/scraper/fingerprint.py` | A 64-bit SimHash over 3-token shingles; 2 postings are "nearly the same" at 90% of bits plus the same company and title (55% precise without that gate) |
| `sidecar/modules/scraper/quality.py` | Trust flags that rank and never drop: red-flag terms, `insecure-url`, `shouty-title`, `overlong-title`, `no-location`, `no-posted-date`, `stale-posting` |
| `sidecar/modules/scraper/salary.py`, `filters.py` | Salary parsing; the filters, with "no description" and "other currency" passing |
| `sidecar/app/registry/liveness.py`, `sidecar/modules/scraper/liveness.py` | A complete ATS board's scan closes what it stops listing; a job on no ATS board gets its page read at most daily, at most 60 a scan |
| `sidecar/app/lifecycle.py` | Trashed jobs purge at 7 days with a tombstone; a job on the Discover screen 14 days becomes an "Older listing"; an expired job is deleted 30 days later unless saved |
| [`docs/internal/url-less-jobs.md` sections 5][urllessjobs-5] and [8][urllessjobs-8] | Identity by URL or by text hash; adding a link later and its 4-step match check; duplicates flagged, never merged; a hand-added job never ages out. Old app D8, D15, D106 |
| [`docs/internal/watch-company.md` section 3][watchcompany-3] | Following a company adds its bare ATS board to the sources, warns when the ATS board looks wrong but still follows, and shows the link it follows |
| `sidecar/modules/scraper/registry/` | 3 registries (all: 315 ATS boards, india: 250, remote: 182), all Greenhouse, Lever and Ashby |
| Old app D22, D23, D24, D29, D31, D60, D68, D69 | Description required, the description-less row dropped and logged, the fetch bound, lifecycle dates as columns, unscorable rows never counted, the place filter, pre-fingerprint duplicates, the place picker |

**Not carried.** The visa filter, description allow rules, per-title content rules and free-form search terms exist in the old app's `ScanPrefs` and no screen sets them (old app S-A1, open). They go.

**Fixtures to carry.** `sidecar/tests/modules/scraper/payloads/` holds recorded responses for 16 sources plus a generic careers page (180 KB). Copy them to `fixtures/sources/` with a provenance line each. Workday, Brave and Apify have none: T5.2 records them live once.

**Tests to sort.** `test_adapters_*.py`, `test_scan.py`, `test_fingerprint.py`, `test_salary.py` and `test_http_guards.py` are product rules: rewrite them. `test_parallel_scan.py` tests the Python thread pool; leave it.

## 4. Requirements

| # | Requirement | Label, source |
|---|---|---|
| <a id="r5-1"></a>R5.1 | Every source in the table of [section 5.2][s5.2] ships. Each returns normalized postings with a description, either in its list call or from a detail call | Requirement, [design section 19][brief]; old app D22 |
| <a id="r5-2"></a>R5.2 | A job with a wanted title is in the list or under "Left out", also when its page fails or its description has under 200 characters. Its row then says "Posting did not load" or "Too little text", and it gets no score ([R6.6][s6-r6-6]) | Requirement, maintainer, 2026-12-26: a scan loses no job with a wanted title. The old app dropped such a job (D23) |
| <a id="r5-3"></a>R5.3 | A scan fetches up to 100 detail pages per source: new jobs first, then jobs that came into the list with no text, then jobs listed under another title, then the pages read longest ago. In each of these groups the jobs with a sure place come first ([R5.37][R5.37]). It reads the page of a job it has at most once a day. A new job past the 100 is in the list at once with no text. A click on it reads the text, and so does a later scan | Requirement, old app D24. The order, the daily read and the job with no text are a Decision |
| <a id="r5-4"></a>R5.4 | A scan fetches at most 8 sources at once, with a 20 s timeout and a 20 MB cap per request, and a 0.3 to 0.9 s jittered pause between pages of 1 source | Requirement, old app `http.py` |
| <a id="r5-5"></a>R5.5 | A 429 puts its host on a cool-down: the `Retry-After` value, else 60 s, at most 15 minutes. A scan reads the boards of other hosts meanwhile. It reads the boards of the cooling host when the cool-down ends, and waits at most 5 minutes in all for 1 board. Past that, the report says that the board asked the app to wait | Requirement, old app F-M9. The wait inside the scan: SRI-93. Its 5 minutes: Decision taken by the agent, 2026-12-26 |
| <a id="r5-6"></a>R5.6 | ATS and job board APIs get the user agent `findsyoujobs/<version>`; the search sources get standard browser headers | Requirement, old app `http.py` |
| <a id="r5-7"></a>R5.7 | No request reaches a loopback, `.local`, private, link-local or unspecified address, on the first hop or after a redirect | Requirement, old app F-M1 |
| <a id="r5-8"></a>R5.8 | A posting's identity is its canonical URL; a posting with no URL is keyed by the SHA-256 of its normalized description. Exactly 1 of the 2 is set | Requirement, old app D8, [`url-less-jobs.md`][urllessjobs] 5.2 |
| <a id="r5-9"></a>R5.9 | When a new posting has the same company, the same title and a fingerprint at least 90% similar to an active job, the app writes a duplicate pair. It keeps both postings and never merges them. When the 2 postings are on 2 sites and name the same place, the list shows 1 row for both, and the job's pane names the other site. When the app is not sure, both rows show, each with a notice ([section 5.6][s5.6]) | Requirement, [`url-less-jobs.md`][urllessjobs] 5.5. The 1 row: the manager, 2027-01-02, "2 stored postings and 1 row in Discover is right", "Join only when employer, title and place agree. When unsure, show both rows." |
| <a id="r5-10"></a>R5.10 | A scan applies the search preferences (step 4): titles, places with containment (a city inside a wanted state, metro or country), workplace, salary floor, freshness, excluded companies and keywords. A posting's title passes when it holds every word of a wanted title, in order, with other words allowed between them. The part after a comma, a dash or a bracket may also come first when the wanted words end that part. So "Backend Engineer" keeps "Software Engineer, Backend", and "AI Engineer" does not keep "Product Engineer - AI Finance". `crates/sources/src/title.rs` holds a table of short forms and writes each one out in both titles first. So "PM" keeps "Product Manager", "Project Manager" and "Program Manager", "SRE" keeps "Site Reliability Engineer", and "Back End Engineer" keeps "Backend Engineer". A new short form is a new row of that table. An "s" at the end of a word does not count, so "Electrician" keeps "Electricians". The words that a wanted title has in brackets count too, and a word it repeats counts 1 time. A posting with no location, no workplace, no salary or no description passes the matching filter, and a job that names no place, or "Remote" with no country, says so in the list. The app keeps every posting that passes on its title and that it can read. One that misses another part of the search goes to the tab "Left out" with the part it misses, so a wrong call hides no job. "Bring it back" puts it into the list, and no later search or scan takes it out again. A change of the search checks every stored job again at once and moves it between the list and "Left out", with no scan. A posting's age counts to the day the app found it, so no job leaves the list by growing old. The app keeps a left-out job with no text, unless the part it misses is a word of the text. It reads the text from the job's board when the candidate opens the job or brings it back, and it says so when the posting is gone. When a scan finds no job for a title, Discover says so and offers up to 3 titles like it | Requirement, old app D60, `filters.py` ("rank, don't gate"). The changed search and the empty title: Decision, maintainer's coordinator, 2026-12-26. Every title match is kept: Decision, build manager, 2026-12-26 |
| <a id="r5-11"></a>R5.11 | The salary filter hides a posting only when its stated annual maximum, in the user's currency, is under the floor. Another currency passes. To a reader in India, Glassdoor writes a foreign pay in whole lakhs, and 1 lakh is 100,000. It wrote "$1L" for a job that pays $117,000 to $142,000. So the app takes the widest pay that such words can mean, here $100,000 to $150,000 | Requirement, old app `salary.py`. The lakhs: a scan of Glassdoor on 2027-01-01, where the texts of 20 jobs state the exact pay |
| <a id="r5-12"></a>R5.12 | Each posting records its workplace: remote, hybrid, on-site, or unknown. A source's own field wins; else the location and title text decide; else unknown | Requirement, new ([`ui.md` section 4.3][ui-4.3]) |
| <a id="r5-13"></a>R5.13 | Trust flags annotate and never drop | Requirement, old app `quality.py` |
| <a id="r5-14"></a>R5.14 | Delete forever writes a tombstone for a scanned job's URL; no later scan brings it back. A pasted job's text is never tombstoned. Whether a tombstone also keeps the job's fingerprint, so a cross-listing of a deleted job stays out, is an open point for step 5's plan: the maintainer asked for it on 2026-10-13 (old app S-C74) | Requirement, [`url-less-jobs.md`][urllessjobs] 8.2 |
| <a id="r5-15"></a>R5.15 | The daily maintenance purges trashed jobs after 7 days, marks a job "Older listing" after 14 days on the Discover screen, and deletes an older listing 30 days later. A job with an application, or added by hand, never ages out. The 3 windows are settings | Requirement, old app lifecycle defaults, [`url-less-jobs.md`][urllessjobs] 5.6 |
| <a id="r5-16"></a>R5.16 | When a scan reads an ATS board to its end, an active job from that ATS board that it no longer lists gets `closed_at`. A listed job that the app can't read does not stop this. A kept job stays open when its title, or the end of its link, is that of a job the app can't read. The app deletes a left-out job whose text it never read when the board no longer lists it, because nobody can read it any more. An open board of [section 5.2][s5.2] lists only the newest jobs of many companies. So a scan closes and deletes none of its jobs, and keeps the text of a job that it leaves out. A job on no board gets its page read at most once a day, at most 60 a scan | Requirement, Python liveness |
| <a id="r5-17"></a>R5.17 | The user adds a job by pasting a link or the posting's text. A link from a known source is read through that source; else the page's JSON-LD `JobPosting`; else the user fills the fields | Requirement, [`url-less-jobs.md`][urllessjobs] 5.8 |
| <a id="r5-18"></a>R5.18 | Adding a link to a URL-less job checks the match in 4 steps (same text: accept; same company, title and 90% similar: accept; else show both and let the user confirm; unreadable link: accept on the user's word). A link already on another job writes nothing and names that job | Requirement, [`url-less-jobs.md`][urllessjobs] 5.4, 5.5 |
| <a id="r5-19"></a>R5.19 | The user follows a company by its name or by a link: its job board, 1 of its jobs, or its own site when the registry has the company. A name or a link that names no board the app knows is refused, and the app says what to paste. Following adds the company's bare ATS board URL (no query string) to the sources, marked followed. An ATS board that looks wrong gets a warning, and the follow still happens | Requirement, [`watch-company.md` section 3][watchcompany-3] |
| <a id="r5-20"></a>R5.20 | The scan runs on the interval the candidate picks in onboarding: every hour, every 4 hours, every day (the default), or on each app open. Each choice names its number on screen. "On each app open" leaves the schedule off and queues 1 scan at launch. "Never" leaves every start to the user | Requirement, [design section 18][decisions] (maintainer, 2026-11-18) |
| <a id="r5-21"></a>R5.21 | The keyed sources' keys live in the keychain (`source/brave`, `source/apify`); a scan never writes a key into an operation's input or result | Requirement, old app F-P6 |
| <a id="r5-22"></a>R5.22 | A scan writes jobs in transactions of at most 200 rows, so the database thread never holds a write for more than about 50 ms. A transaction takes 1 job at least and no further job once it has held the thread for 50 ms, and it ends on a whole job. The check of every stored job at the end of a scan runs in transactions of the same length. 1 board of a scan writes at a time, so another write of the app waits for 1 of the scan's at most. A write takes longer while it waits for a processor core. In [a run of the built app][scan-writes] 329 of 1,815 writes worked for over 60 ms, and 309 of those had a core for 60 ms at most. The longest took 489 ms for 1 job and had a core for 12 ms. No write had a core for more than 72 ms | Requirement, [`AGENTS.md`][agents] async-first |
| <a id="r5-23"></a>R5.23 | A row with no description never counts in discovery numbers as a 0 | Requirement, old app D31 |
| <a id="r5-24"></a>R5.24 | A Brave result is a posting URL; the scan reads that posting through its own ATS source to get the full description. The search snippet is never stored as the description | Decision taken by the agent. Fact: the old app stored the snippet (`brave.py` line 120), which is usually under 200 characters, so D23 drops it |
| <a id="r5-26"></a>R5.26 | Job boards are rows of 1 table, `crates/sources/data/boards.toml` ([section 5.7][s5.7]). Each row names the board, the countries it serves, whether reading needs a signed-in account, and where its apply button leads. Every board is read in real Chrome through step 9's browser host, never by plain HTTP, which got 403 on every job page. A job is opened by a click on its result, never by its address, and only links drawn on screen are opened. A board that refuses the computer, such as StepStone's 403 from an address in India, becomes an Activity row with the board and the status code, and the scan goes on with the other boards. A new board is 1 row, plus code only for a quirk the row cannot describe. The quirks today: Indeed is read signed in, because signed out it shows 1 results page a search (the signed-in read is not built, [SRI-183][sri-183]); Indeed's hidden patterned links are never opened; Naukri's "Apply on company site" is followed only for a job the candidate means to apply to, because Naukri records the click as an application; Cloudflare's box is clicked with human-shaped input | Decision, maintainer, [design section 4.4][boards] and section 18 |
| <a id="r5-27"></a>R5.27 | The scanner caches each DNS answer for 5 minutes, caps lookups at 400 a minute, and gives each ATS board its own connection pool, closed when that board finishes | Requirement, [design section 4.1][where]: career-ops lost 60% to 86% of iCIMS boards to idle sockets |
| <a id="r5-28"></a>R5.28 | Each week, for the candidate's own titles and places, the app samples jobs from LinkedIn's signed-out search and Google's job results, and reports the share it already holds, and the source of each miss | Proposal, [design section 4.6][coverage]. Whether it ships is an open point for step 5's plan |
| <a id="r5-25"></a>R5.25 | Brave stops for the month after 2,000 queries (its free tier), counted in a ledger that resets each calendar month; the user can raise the budget in Settings | Requirement, old app `persistence.py` `BRAVE_MONTHLY_BUDGET` |
| <a id="r5-29"></a>R5.29 | The Discover list ends with the fold "Show older jobs", with its count. The fold holds every job posted more than 14 days ago. A closed job leaves "All", "New" and every count but that of "Closed", and it comes back when its board lists it again. A job the candidate applied to keeps its row above the fold. The fold reads the posting's date; the "Older listing" mark of [R5.15][R5.15], which counts days on the Discover screen, still drives the 30-day delete | Decision, maintainer, 2026-12-15, the screen review, round 2. The fold held closed jobs too until SRI-84 took them out of the list on 2026-12-26 |
| <a id="r5-30"></a>R5.30 | Each scan reads employers' own pages first. It runs boolean web searches for the candidate's titles and places, limited to ATS hosts and career pages, such as `site:boards.greenhouse.io ("AI Engineer" OR "ML Engineer") Bengaluru`, through Brave's API and DuckDuckGo. Then it reads the job boards of [R5.26][R5.26]. A job a board lists is joined to the employer's page when a search finds it. Search engines are the index of career pages: v0.1.0 keeps no job database and runs no server of ours. A server with a job database is a v0.1.1 question (maintainer, round 6) | Decision, maintainer, 2026-12-20, the screen review, round 4. Fact: a recruiter reads the employer's own ATS first, and a job has the fewest applicants before boards copy it |
| <a id="r5-31"></a>R5.31 | Each job stores the first time each source listed it. The apply target is the employer's own page, career site or ATS, whenever any source links one. A board's page is the apply target only when no employer page is found, and the job says so | Decision, maintainer, 2026-12-20, the screen review, round 4 |
| <a id="r5-32"></a>R5.32 | Each company has 1 row of company facts: its logo, its rating, its size and salary estimates per title and city. Each value stores its source and the date it was read, and is read again after 30 days. A value the app could not read stays empty, the failure is an Activity row with its error code, and the screen shows only the values it has. Design: [section 5.8][s5.8] | Decision, maintainer, 2026-12-20, the screen review, round 4 |
| <a id="r5-33"></a>R5.33 | The Discover list, its tab counts and the "Show older jobs" fold come from 1 core query, `jobs.list`, with the filters, the sort and the search text as its input. The sidebar shows the count of the whole list, with no filter and no search text. The tabs follow both. Each other count on the screen names the part of the list it counts. A change to any of the 3 runs the query again and redraws all 3 parts. So does a saved change of the job search in Settings. The UI filters nothing on its own | Decision, maintainer, 2026-12-20, the screen review, round 4; [`AGENTS.md`][agents] "1 source of truth" |
| <a id="r5-34"></a>R5.34 | The sort menu offers Best match (the score), Newest (the posting date) and Salary. A button beside it flips the order. Salary uses the midpoint of the stated yearly range, converted to the currency of the pay floor at the day's rate. A job with no stated pay uses the estimate of [R5.32][R5.32], marked "estimate". A job with neither sorts last in both orders. A job with an unclear place ([R5.37][R5.37]) sorts after the sure ones in every order, and a job whose place the app has not read yet sorts between them. While the fold of the older jobs is closed, the older ones come last ([R5.29][R5.29]). When the candidate opens it, the unclear jobs come after the older ones too. The choice is view state | Decision, maintainer, 2026-12-20, the screen review, round 4. The order with an open fold: Decision, build manager, 2026-12-27 |
| <a id="r5-35"></a>R5.35 | Filters opens a panel: posted within (24 hours, 7 days, 30 days or any time), score at least, where you work (remote, hybrid, on-site), found on (employer sites, job boards, LinkedIn posts), only jobs that list pay, jobs with an unclear place ([R5.37][R5.37]), commute at most ([R5.38][R5.38]), and companies to skip. The unclear jobs show until the candidate turns them off. A job whose place the app has not read yet is not unclear, so this filter never hides it. Companies to skip is the same list as Settings, Postings to skip, and onboarding's More filters ([`04-onboarding.md`][04onboarding] [R4.17][R4.17]): each company shows as a removable name, and a typed name adds one. Each filter that is on shows under the search box with an x that turns it off, and the panel names how many jobs pass. The filters narrow the list, the tab counts and the fold together ([R5.33][R5.33]) | Decision, maintainer, 2026-12-20, the screen review, round 5 |
| <a id="r5-36"></a>R5.36 | The employer of the job marked "Currently working here" joins Companies to skip, with the reason "You work here" beside its name. The candidate removes it with its x in Discover's Filters or in Settings ([R5.35][R5.35]) | Requirement, [personas, round 6][personas] |
| <a id="r5-37"></a>R5.37 | The places in What you want decide which jobs a scan puts in the list. The country of step 1 never removes a job ([`04-onboarding.md`][04onboarding] [R4.20][R4.20]). A remote job limited to states, countries or a region such as EMEA passes when 1 of them is a wanted place, holds one, or lies in one. So a candidate in India who picks Germany gets "Remote, Germany", "Remote, EMEA" and jobs in Berlin, and does not get "Remote, India". A remote job that names no place passes. "Remote" as the only place keeps every remote job, wherever it is limited to. "Remote" beside a place adds the remote jobs of that place's country. The app reads each place text with 1 of 3 answers. The place is sure when a name in the text is a wanted place. The job misses when the app has read every word of the text and no meaning of any name is a wanted place. Any other text is unclear: it has a word that the app can't read, or a name that may be a wanted place and may be another one. An unclear job stays in the list with the label "Place unclear", after the sure ones, and it shows its place as the board wrote it. The list says how many of its jobs are unclear, and how many of these the app has not read yet. Filters says both numbers too, because its switch hides those jobs. So with Pune wanted, "Pune, India" is sure, "Berlin" misses, and "Koregaon Heights" is unclear. A job whose board lists no place, and whose page the app has not read, is not unclear. Its row says "Place not read yet", and the app judges it when it reads the page. When a board lists only a number of places, such as "2 Locations", or no place at all, the app reads the first place from the link of the job. A link never proves that the job has no other place, so a place from a link can make a job sure and can never make it miss. So "McLean VA; 2 Locations" and "McLean VA; possibly more locations" are sure for the United States, and unclear for Pune until the app reads the page. The offices of a Greenhouse job are read in the same way when its location names no place, so "Hybrid (Austin, TX; possibly more locations)" is unclear for London. A page that names no place or that fails is unclear, and so is a larger place around a wanted one, such as "India" for Pune. A name with 2 meanings is sure when 3 times more people live in the wanted one than in any other, so "Hyderabad" is sure for India. A name that the app's own list gives to a smaller place too is unclear for that place, so "Victoria" is unclear for Canada. A code with 2 meanings, such as "IN", is never sure alone. A name right beside a word that the app can't read, such as "Denmark Dr", is sure only when another name of the text holds it. So "India Bengaluru Helios Business Park" is Bengaluru. A code before a country that does not hold it is never sure, so "Dublin, CO, Ireland" is unclear for the United States. A code in brackets belongs to the name before it, so "Dorchester (GB)" is in the United Kingdom. Names that lie inside each other are 1 address, so "IN-KA-Bangalore" is Bengaluru and "India, Pune" is Pune. Any other names are a list, and each counts in full, so "Bangalore, US, Canada" passes for all 3. A name that can be a city by itself is a place of its own, so "London, New York" and "Mumbai, Hong Kong" are sure for each of their 2 places. A name that is only a state or a country can end an address, so the place beside it is never sure, and "Mumbai, PA" and "India, Texas" are unclear for India. A word such as "East" or "Central" ends no address, so "Central - United States" is sure. The order of a list changes no answer, so "New York, London" is read as "London, New York". 2 countries stay a list, as in "India, Singapore", and so do 3 names or more when none holds another, as in "London, New York, Singapore". A place in brackets behind a place of another country is unclear, so "Berlin (London)" is unclear for London. A slash, a bracket, "and" and "or" always start a new place. In "London, Ontario or Manchester" the names before "or" may be a list too, so it is unclear for London. A region such as "North America" counts beside the address. A region beside a place that it holds only says where that place is, so "Remote, Germany, EMEA" is sure for Germany and unclear for London. An innermost code with 2 meanings counts as both, so "US, IN" passes for India and for Indiana. "Remote" beside a place stands for the whole country of that place, and "Remote" as an option of its own passes for everyone. So "Berlin (Remote)" is in Germany, and "Berlin / Remote" is unclear for Pune. "Anywhere", "multiple locations", "More", a postcode alone and a flag make a text unclear too. A city holds its boroughs and suburbs, so "Brooklyn, NY" is sure for New York City. 2 areas that share a country overlap, so a remote job in "Asia" is sure for APAC. A place name that a wanted state or a wanted city holds is unclear when it stands alone, so "Alexandria" is unclear for Virginia and "Richmond" for London. A text that may deny a place is never sure. It has 1 of the words "not", "non", "no", "except", "excluding", "excluded", "outside", "without", "but" and "ex". So "Remote (non-US)" is unclear for the United States. A place that only the hours, the time zone or the travel of a job elsewhere names is unclear, as in "Manila - US time zone". A place inside a longer name is unclear, as in "Bank of India, London". A city beside a state or a country that does not hold it is unclear, so "London, KY" is unclear for London. When a board states a country beside the text, as Workday, Lever and Ashby do, the app reads both. When the board marks a job as remote and the text names a country or a region that holds a wanted place, the place is sure. So "India" on a remote job is sure for Bengaluru. Another city of that country is unclear on a remote job, because some employers hire in the whole country and some hire only near that city. 1 kind of text that holds a wanted name is still left out: the name stands beside a state that holds another place of that name, as in "Paris, TX" for Paris in France. The Fit card's Location row names the list, such as "Remote in TX, CA, NY. You want TX" | Decision, maintainer's coordinator, 2026-12-25, from [personas, round 6][personas]. "Remote" as the only place: Decision taken by the agent, 2026-12-25. "Remote" as a wanted place beside another: Decision taken by the agent, 2026-12-26. A job is left out only when the app is sure, and the third answer "unclear": Decision, build manager, 2026-12-26. What makes a name sure: Decision taken by the agent, 2026-12-26. A piece of the text that names another country makes a place unclear: Decision, build manager, 2026-12-27. A text that denies a place, and the mark "remote" of the board: Decision, build manager, 2026-12-26. A link never makes a job miss, and the order of a list changes no answer: Decision, build manager, 2026-12-27. 2 cities of 2 countries are both sure: Decision taken by the agent, 2026-12-27. The offices of a Greenhouse job never make it miss: Decision taken by the agent, 2026-12-27. "Place not read yet": Decision taken by the agent, 2026-12-27. "Berlin / Remote", "Anywhere" and "multiple locations" stay: Decision, build manager, 2026-12-26 |
| <a id="r5-38"></a>R5.38 | The commute is a search preference, beside salary. It works only after the candidate enters a home address, in onboarding's search preferences or in Settings. Under the field the app says: "Your home address stays on this computer, encrypted in the system keychain. Google Maps sees it only when the app asks for a route." The home address lives in the OS keychain ([R2.19][R2.19]), never in the database. For each on-site or hybrid job in the home metro with an office address, the app reads 2 times, by car and by public transport, arriving at the candidate's start time (9:30 unless changed) on the next weekday. It reads them from Google Maps' directions page in the app's own Chrome, in a profile with no sign-in, 1 page at a time. It reads each mode's time from that mode's own view, never from another view's tab label. If Google shows its consent page first, the app clicks "Reject all". Times are kept per office address and cleared when the home address changes. A job's detail shows a car icon and a public transport icon, each with its time. A click on either opens the modal browser view ([R9.11][R9.11]) on Google's route for that mode, the page the time came from. The candidate picks car, public transport, or whichever is faster, and Filters offers "Commute at most" 30, 45 or 60 minutes. A job outside the home metro, a remote job, or a job with no office address passes the limit, and its detail says why. A failed read leaves that job's commute empty, names the error in Activity, and the job passes. If the tab crashes, the app opens a new tab, reads that job again once, and writes the crash to Activity. The app never puts a straight line in place of a route. Settings, Privacy, "What leaves this Mac" names Google Maps and what it gets: the home address and each office address | Decision, maintainer, 2026-12-21: no key from the candidate, the commute is a search preference, and a click shows Google's route. Decision taken by the agent, 2026-12-22: Google's page on every system, so the time and the route shown come from 1 source. 297 of 300 reads in a row answered, and 4 exits answered ([4 exits][gmaps-exit], [commute with no key][commute-nokey]) |
| <a id="r5-39"></a>R5.39 | After a scan, Discover names the job boards of [section 5.7][s5.7] that the app can't read yet, by country of the wanted places. 1 line under the status counts them beside the sources that the scan could not read whole, such as "Not fully read: 5", and its tooltip reads "3 sources and 2 job boards". A press on it opens a dialog, where "Job boards the app can't read yet" stands over 1 row for each country, such as "Germany: StepStone". If the app can locate no wanted place, the country is the candidate's own. A board leaves the row once `boards.toml` has a row for it in that country. A board that has a row and gave the last scan an error is not one of them, because it is one of the sources that the line counts. The window of [R5.40][R5.40] names the same boards at its foot: "Job boards the app can't read yet" stands beside 1 row for each country, for 1 country too | Decision, the manager, 2026-12-31: a candidate in Pune saw no word of a board that the app did not read. The manager is an agent. 1 line and a dialog in place of 2 notes: Decision, the manager, 2027-01-01, because at 1024 by 680 the notes left room for 1 job. The canvas boards of 2026-12-31 draw the 2 notes: [`Discover`][discover-line], [`DiscoverUnread`][discover-unread] and [`DiscoverCountries`][discover-countries]. [`SetSources`][sources-on] and [`SetSourcesCountries`][sources-countries] draw it in the window |
| <a id="r5-40"></a>R5.40 | The candidate can turn each job board off and on again. The job boards are the ones of [section 5.7][s5.7] that serve a country of the job search, and the open boards of [section 5.2][s5.2]. Each one is on until the candidate turns it off. From the next scan on, no scan reads a board that is off. Its jobs stay in the list, and none of them closes because of the switch. A board stays off after a restart, an update and a change of countries. If the candidate follows an open board that is off, it turns on. Settings, Job search shows the boards, each with its countries and its switch. A board that is on says how many jobs the last scan read from it, and how many of its jobs are in the list. A board that is off says how many of its jobs stay in the list, from the press on ([`ui.md` section 4.11][ui-4.11]). Casey can turn a board off and on too, and the candidate can undo that in the chat. The card of that change, and the one of a follow or an unfollow of an open board, names the board as the window does, such as "Remotive", and says whether its switch was on before and is on now, if it turned. Above the name it says "Job board turned off", "Job board turned on", "Job board followed" or "Job board no longer followed". A feed of [section 5.2][s5.2] is no job board of the app, so its card says "Feed followed" or "Feed no longer followed", over the feed's address. The undo of a follow or an unfollow leaves the switch as the candidate last set it, if the candidate turned it after Casey's change | Requirement, [section 5.6](#56-the-ui): "each with its toggle and its last read". The rest is a decision taken by the agent. The canvas boards of 2026-12-31 draw the window: [`SetSources`][sources-on], [`SetSourcesOff`][sources-off] and [`SetSourcesCountries`][sources-countries]. [`CaseyBoards`][casey-boards] draws Casey's card. Its words come from the manager, an agent |

**A gap in [R5.9][R5.9] for step 5's plan.** No rule ties a duplicate's apply to its twin, so the app could apply to 1 job twice, such as through LinkedIn Easy Apply and through the employer's ATS. The lab lists this as assumption [AS42][as42], untested.

## 5. Design

### 5.1 The crate

`crates/sources`:

```rust
pub static SOURCES: &[Source];                  // 1 row per kind of source

pub struct Posting { url: Option<String>, title, company, location_text, workplace: Workplace,
                     description, posted_at: Option<i64>, posted_text: String, salary_text: String,
                     job_types: Vec<JobType>, salary: Option<Salary>, source: &'static str,
                     board_url: Option<String> }

pub struct Listing { postings: Vec<Posting>, rejected: Vec<Rejected>, stopped_by: Option<SourceError> }

impl Board {
    pub fn find(url: &str) -> Result<Board, SourceError>;
    pub async fn list(&self, http: &Http) -> Result<Listing, SourceError>;
    pub async fn go_on(&self, listing: &mut Listing, http: &Http);
    pub async fn detail(&self, posting: Posting, http: &Http) -> Result<Posting, SourceError>;  // the sources with a detail call
    pub async fn read_again(&self, posting: Posting, http: &Http) -> Result<Posting, SourceError>;  // 1 job as the board has it now
}

pub async fn search(prefs: &SearchPrefs, key: &str, http: &Http) -> Result<Listing, SourceError>;  // Brave, Apify
```

Each source is 1 module and 1 row of `SOURCES`. A row holds the functions that differ between sources: they find the board in a link, build the request for a page and read a reply. The brief's "1 `Source` trait" becomes this table because each source has exactly 1 implementation ([`AGENTS.md`][agents] rule 6), and a new source adds a row and changes no `match`. `Listing::is_complete()` is true when the source returned every posting on the board, which liveness needs. `rejected` names each posting the app couldn't read. `stopped_by` says why the app does not have the whole board: a read that ended early, or a board with no posting the app can read. `Board::go_on` reads a list on from the page where it stopped. `Board::read_again` reads 1 job's own page. A board with no such page gets its whole list read again. If the board no longer has the job, it fails with `PostingGone`, which the UI knows as `posting_closed`.

`Http` wraps 1 shared `reqwest::Client` with the timeout, the cap, the user agent policy, the SSRF guard (a custom DNS resolver that refuses the bad ranges, plus a redirect policy that re-checks), the per-host cool-down map and the page pause.

### 5.2 The sources at launch

This table seeds the sources registry. A new source is 1 registry row, plus a reader when its list endpoint has a shape no reader knows.

| Source | Kind | List endpoint | Description |
|---|---|---|---|
| Greenhouse | ATS board | `boards-api.greenhouse.io/v1/boards/{slug}/jobs?content=true`, which lists the boards of the EU region too | in the list |
| Lever | ATS board | `api.lever.co/v0/postings/{slug}` (EU region host supported) | in the list |
| Ashby | ATS board | `api.ashbyhq.com/posting-api/job-board/{org}` | in the list |
| Workday | ATS board | `{host}/wday/cxs/{tenant}/{site}/jobs` | detail call |
| SmartRecruiters | ATS board | `api.smartrecruiters.com/v1/companies/{slug}/postings`. It answers 0 jobs for a company it does not know, and the site sends that company's page to `jobs.smartrecruiters.com/` | detail call |
| Workable | ATS board | `apply.workable.com/api/v1/widget/accounts/{slug}` | in the list |
| BambooHR | ATS board | `{tenant}.bamboohr.com/careers/list` | detail call |
| Breezy | ATS board | `{tenant}.breezy.hr/json` | detail call |
| Personio | ATS board | `{host}/xml` | in the list |
| Recruitee | ATS board | `{host}/api/offers/` | in the list |
| Teamtailor | ATS board | `{slug}.teamtailor.com/jobs.rss` | in the list |
| RemoteOK | open board | `remoteok.com/api`, the 100 newest jobs | in the list |
| Remotive | open board | `remotive.com/api/remote-jobs`, the 10 newest jobs | in the list |
| Arbeitnow | open board | `www.arbeitnow.com/api/job-board-api`, page by page. Each reply says whether a page comes after it | in the list |
| Hacker News | open board | `hn.algolia.com/api/v1/search_by_date`. The first request finds the newest "Ask HN: Who is hiring?" thread, and the second reads its comments | in the list |
| We Work Remotely | open board | `weworkremotely.com/remote-jobs.rss`, the 100 newest jobs | in the list |
| RSS or Atom | feed | any feed whose link the user follows, in RSS, Atom or RDF | in the list |
| Brave Search | keyed search | `api.search.brave.com/res/v1/web/search`, 20 results a query, past week, `site:` each of 6 ATS hosts (`boards.greenhouse.io`, `job-boards.greenhouse.io`, `jobs.lever.co`, `jobs.ashbyhq.com`, `apply.workable.com`, `jobs.smartrecruiters.com`) for up to 2 title-and-place pairs a scan | each result URL is read through its ATS source's posting read ([R5.24][R5.24]) |
| Apify | keyed search | `api.apify.com/v2/acts/...` run-sync, per the actor the user picks | in the list |

Each source's mapping (which field holds the location, the workplace, the salary, the posted date) is read from its Python adapter when that source is built, and pinned by a fixture test.

The Muse is not in the table. `themuse.com/api/public/jobs` answered the app with status 404 on 2026-12-31, and Cloudflare answered `curl` and the app's Chrome with 403. The site's page for developers now shows "About The Muse" ([proof][boards-proof]).

### 5.3 Migration 0005

It creates the tables `sources` and `jobs`, without the columns `sources.company` and `sources.followed_at` and without the index `ix_sources_origin`. [Migration 0018][m18] adds the 2 columns and the registry's rows. The other tables and the `settings` columns each get a later migration, with the code that uses them.

```sql
CREATE TABLE sources (
  id        TEXT PRIMARY KEY,
  url       TEXT NOT NULL UNIQUE,          -- the bare ATS board URL, or a feed URL
  source    TEXT NOT NULL,                 -- greenhouse | lever | … | rss
  company   TEXT,                          -- the registry's name, or the name on the board's own page
  origin    TEXT NOT NULL CHECK (origin IN ('registry','followed','added')),
  enabled   INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0,1)),
  added_at  INTEGER NOT NULL,
  followed_at INTEGER                      -- when the user followed it, or NULL
);
CREATE INDEX ix_sources_origin ON sources (origin);

CREATE TABLE source_families (                -- the on and off switch per source kind
  source  TEXT PRIMARY KEY,
  enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0,1))
);

CREATE TABLE jobs (
  id                  TEXT PRIMARY KEY,
  canonical_url       TEXT UNIQUE,
  content_hash        TEXT UNIQUE,
  fingerprint         INTEGER,
  title               TEXT NOT NULL,
  company             TEXT NOT NULL DEFAULT '',
  location_text       TEXT NOT NULL DEFAULT '',
  workplace           TEXT NOT NULL DEFAULT 'unknown' CHECK (workplace IN ('remote','hybrid','onsite','unknown')),
  description         TEXT NOT NULL DEFAULT '',
  posted_at           INTEGER,
  posted_text         TEXT NOT NULL DEFAULT '',
  salary_text         TEXT NOT NULL DEFAULT '',
  salary_min          INTEGER,               -- annual, in salary_currency
  salary_max          INTEGER,
  salary_currency     TEXT,
  source              TEXT NOT NULL,          -- a source name, or 'manual'
  board_url           TEXT,                   -- the sources.url that listed it
  origin              TEXT NOT NULL CHECK (origin IN ('scan','manual')),
  trust_flags         TEXT NOT NULL DEFAULT '[]',   -- JSON, read whole
  feed_state          TEXT NOT NULL DEFAULT 'active' CHECK (feed_state IN ('active','expired','removed')),
  ingested_at         INTEGER NOT NULL,
  feed_since          INTEGER NOT NULL,
  expired_at          INTEGER,
  trashed_at          INTEGER,
  last_seen_at        INTEGER,
  closed_at           INTEGER,
  liveness_checked_at INTEGER,
  CHECK (canonical_url IS NOT NULL OR content_hash IS NOT NULL)
);
CREATE INDEX ix_jobs_feed ON jobs (feed_state, feed_since);
CREATE INDEX ix_jobs_feed_expired ON jobs (feed_state, expired_at);
CREATE INDEX ix_jobs_feed_trashed ON jobs (feed_state, trashed_at);
CREATE INDEX ix_jobs_board ON jobs (board_url);
CREATE INDEX ix_jobs_liveness ON jobs (liveness_checked_at);
CREATE INDEX ix_jobs_fingerprint ON jobs (fingerprint);
CREATE INDEX ix_jobs_company_title ON jobs (company, title);

CREATE TABLE job_duplicates (
  id           TEXT PRIMARY KEY,
  job_id       TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,   -- the newer row
  other_job_id TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
  detected_at  INTEGER NOT NULL,
  dismissed_at INTEGER,
  hidden_job_id TEXT REFERENCES jobs(id) ON DELETE CASCADE,           -- the 1 with no row, or null for 2 rows
  UNIQUE (job_id, other_job_id)
);
CREATE INDEX ix_job_duplicates_other ON job_duplicates (other_job_id);

CREATE TABLE tombstones (
  canonical_url TEXT PRIMARY KEY,
  reason        TEXT NOT NULL CHECK (reason IN ('deleted','trash_expired')),
  created_at    INTEGER NOT NULL
);

ALTER TABLE settings ADD COLUMN trash_purge_days INTEGER NOT NULL DEFAULT 7;
ALTER TABLE settings ADD COLUMN listing_expire_days INTEGER NOT NULL DEFAULT 14;
ALTER TABLE settings ADD COLUMN expired_delete_days INTEGER NOT NULL DEFAULT 30;
ALTER TABLE settings ADD COLUMN brave_monthly_budget INTEGER NOT NULL DEFAULT 2000;

CREATE TABLE search_query_ledger (               -- 1 row per keyed search query sent
  id         TEXT PRIMARY KEY,
  source     TEXT NOT NULL,                      -- brave | apify
  sent_at    INTEGER NOT NULL
);
CREATE INDEX ix_search_query_ledger ON search_query_ledger (source, sent_at);
```

The scan interval is a column of `search_prefs`, `scan_every`, with `day` as its default ([R5.20][R5.20]). No row stores the next due time.

The CHECK keeps the url-less rule: a scanned row has a URL, a pasted row has a hash, and a promoted row keeps its hash beside its new URL. The registry's rows are in `sources` with `origin = 'registry'` ([where they come from][notice-registry]), and every family starts enabled.

### 5.4 The scan

Kind `scan`, lane `scan` (cap 1), priority 9.

1. Read the enabled sources and families, the search prefs, and the keys for enabled keyed sources.
2. List each source, 8 at once ([R5.4][R5.4]). A source that fails goes to the end of the line for 1 more try, and a source whose host cools waits for the end of the cool-down ([R5.5][R5.5]).
3. For each source, in source order: canonicalize URLs, drop structurally broken rows and rows with no wanted title, annotate trust flags, then store each row that misses another filter ([R5.10][R5.10], [R5.11][R5.11]) as left out, with no text. Fetch descriptions for up to 100 of the other rows that lack one ([R5.3][R5.3]). Store also those whose page fails or says little, with the reason ([R5.2][R5.2]). If the page of a job gives no answer in time or can't be reached, the job goes to the end of its source's line. On a job board in Chrome that is the end of the page of results, and if the job fails again there, the scan keeps it with no text and opens the next page of results. So 2 different jobs must fail before the scan leaves a source that has more jobs. "Slow down" from the site is about the site, so that job keeps its place.
4. Drop tombstoned URLs. Dedupe against the database: an existing URL or hash updates `last_seen_at` and, if trashed, stays trashed; a new posting is inserted. For each insert, run the duplicate check ([R5.9][R5.9]).
5. Close what complete ATS boards stopped listing ([R5.16][R5.16]). Then read up to 60 job pages that no ATS board lists and whose `liveness_checked_at` is over a day old.
6. Write the per-source report to the operation's result: fetched, kept, inserted, duplicates, tombstoned, dropped because the app can't read their row, errors (codes), latency, HTTP calls.

Progress: 1 `operation.changed` per finished source. It names the finished count, the total of enabled sources and the count of new jobs so far, with those of the sources still being read.

### 5.5 Actions

| Action | Cost, reversibility | What it does |
|---|---|---|
| `scan.run` | Free, ReversibleWrite | Queues a scan now |
| `jobs.list` | Free, Read | The Discover screen's jobs: filter by state (active, older, trashed), sort by newest (and by score from step 6), paged |
| `jobs.get` | Free, Read | 1 job with its duplicates and trust flags |
| `jobs.preview` | Free, Read | Reads a pasted link ([R5.17][R5.17]), writes nothing |
| `jobs.add` | Free, ReversibleWrite | Adds a job from a preview or pasted text; returns `duplicate` with the other job when it collides |
| `jobs.add_link` | Free, ReversibleWrite | [R5.18][R5.18] |
| `jobs.read` | Free, ReversibleWrite | 1 job with its text. If the app left the text on the job's board, it reads and keeps it now ([R5.10][R5.10]) |
| `jobs.trash` | Free, ReversibleWrite | Puts a job in the trash |
| `jobs.restore` | Free, ReversibleWrite | Takes a job out of the trash, or brings a left-out job into the list with its text |
| `jobs.delete_forever` | Free, ReversibleWrite | Deletes and tombstones ([R5.14][R5.14]). Reversible in the dispatcher's sense: nothing left the machine |
| `jobs.dismiss_duplicate` | Free, ReversibleWrite | "They're different" |
| `jobs.set_referrer` | Free, ReversibleWrite | Keeps or takes away who refers the candidate for 1 job: a name, an email address or a phone number, and whether a form may name them ([R12.26][R12.26]) |
| `sources.list`, `sources.set_enabled`, `sources.add`, `sources.remove` | Free, Read / ReversibleWrite | The registry and the feeds |
| `sources.follow`, `sources.unfollow` | Free, ReversibleWrite | [R5.19][R5.19], from a job or from a URL |
| `discovery.report` | Free, Read | The last 10 scans' per-source reports |

### 5.6 The UI

- **Discover** (a nav item from this step on, with the active job count): the list column and the detail pane per [`ui.md` section 4.3][ui-4.3], with these step-5 rules:
  - The segmented control shows only "Newest" until step 6 adds "Best match"; with 1 option it doesn't render.
  - The detail pane shows the title block, "Open posting", "Follow <company>", Trash and "…" (Add link, Delete forever), and "About the role". The score ring, the Fit card and the 2 apply buttons arrive in steps 6 and 7.
  - The list ends with the "Show older jobs" fold ([R5.29][R5.29]).
  - A job with a duplicate shows a chip on its row and a notice in its pane naming the other job, with "They're different". A row that stands for 2 sites has no chip, and its pane says "Also on LinkedIn." with the same button ([R5.9][R5.9]).
  - A closed job is in the "Closed" tab alone, and shows "Closed" in its row and its pane.
  - An open job that misses the job search is in the "Left out" tab alone. Its row and its pane say which part it misses, and the pane has "Bring it back". The tab shows only when it holds a job. When the app moves a job there while it is open, because its page names another place, the pane keeps the job and says "Moved to “Left out”." with the part it misses. The next change of the tab, the search or a filter opens the first job of the list.
  - A job whose text is still on its board says "The app is reading the posting on <board>" until the text is there. If the read fails, the pane shows the reason and "Try again".
  - "Last scan: 9:00 AM." is the time of the last finished scan; while a scan runs it reads "Scanning, <finished> of <total> sources. Jobs found: <count>".
- **Filters** opens the panel of [R5.35][R5.35] under its button. Each filter that is on shows under the search box with an x that turns it off, and the list redraws at once ([R5.33][R5.33]).
- **The "+" button** opens Add a job (`md`): a link field with Preview, or "Paste the posting instead" with title, company, location and the text.
- **Settings, Job discovery**: the scan interval; each source family in the registry as a toggle with its kind; the boards of [section 5.7][s5.7], each with its toggle and its last read; the registry's ATS boards (searchable, each with a toggle); followed companies with the link each follows and Unfollow; "Add a board or feed"; Brave and Apify keys; the 3 lifecycle windows; Trash with "Empty trash".
- **Usage, Discovery**: per source for the last scan and the last 10: fetched, kept, inserted, duplicates, pages that failed, errors, time.
- **Onboarding** gains the scan interval on the Autopilot step, the 8th ([`04-onboarding.md`][04onboarding] [R4.24][R4.24]).

**Built today: the job boards that ship with the app, and those of the companies the candidate follows.** A scan reads all of them, so a candidate who follows no company gets jobs. These parts differ from the sections above or are not built yet (Decisions taken by the agent):

- The schema is `crates/store/migrations/0005_jobs.sql`, `0007_discover.sql`, [`0018_registry.sql`][m18], `0022_every_title_match.sql`, `0025_place_unclear.sql`, `0026_plain_digits.sql`, `0027_text_error.sql`, `0028_place_states.sql`, `0029_linked_places.sql`, `0030_scan_schedule.sql` `0034_open_boards.sql`, `0035_we_work_remotely.sql`, `0042_boards_off.sql` and `0051_one_row.sql`. It holds the jobs, the boards and the duplicate pairs. Tombstones, the search ledger and the 3 lifecycle windows are not in it.
- The registry has 356 boards of all 11 kinds: 200 Greenhouse, 46 Ashby, 36 Lever, 22 SmartRecruiters, 15 Teamtailor, 11 Workable, 10 Workday, 7 Personio, 6 Recruitee, 2 BambooHR and 1 Breezy. Each had at least 1 job on 2026-12-25 and answered the first full scan that day.
- The registry also has the 5 open boards of [section 5.2][s5.2]: RemoteOK, Remotive, Arbeitnow, Hacker News and We Work Remotely. Their rows have no company, because each job names its own. A job that names none is one the app can't read. On 2026-12-31 they listed 100, 10, 2,556, 159 and 99 jobs, Arbeitnow up to its first status 429 ([proof][boards-proof]).
- `sources.follow` also takes the link of a feed. The app knows a feed by its link: the link ends in `.rss`, `.xml`, `.atom` or `.rdf`, or a part of it is `rss`, `feed` or `atom`. A job's company comes from its own element, or from its title when most titles of the feed have the form "Acme: Pilot", "Pilot at Acme" or "Pilot // Acme". On 2026-12-31 the app read 9 of 11 feeds it tried. The feeds of VueJobs and Hasjob name no company, so the app says that it can read none of their jobs ([proof][boards-proof]).
- 8 boards of [section 5.7][s5.7] are rows of `boards.toml`: Arbeitsagentur, foundit, Glassdoor, Indeed, Instahyre, Naukri, Reed and Xing. The built code read each one on 2026-12-31, signed out, from a home line in India ([proof][boards-proof]). The row of Glassdoor reads `glassdoor.co.in` for India and `glassdoor.com` for the United States. From India the American address leads to `glassdoor.co.in`, which then shows the American jobs and rounds their pay to lakhs, such as "$87K - $2L" ([proof][boards-proof]). No agent has read it from an address in the United States.
- Indeed has 1 site for each of 62 countries, such as `de.indeed.com`, and a list of them at `www.indeed.com/worldwide`. 1 row reads them all: `{site}` in its addresses is the country's code in small letters, or the name that the row's table `sites` gives it, such as `uk`, `malaysia` and `www`. A scan reads the sites of the wanted countries alone. The app shows them as 1 board, "Indeed", with 1 switch. Its countries are the wanted ones that have a site, and its count of jobs read is the sum of the last scan's.
- On 2026-12-31 and 2027-01-01 the built code read Indeed for "Software Engineer" in 13 cities of 13 countries, signed out, from a home line in India ([proof][boards-proof]). Chrome showed 58 of the 62 sites with jobs for that title, and those of Hungary, Kuwait, New Zealand and Venezuela with none. A page with no job shows words for it in a box of its own, in the site's language, and the row knows the page by that box. The site of Japan shows a clicked job in an older box, so the row names both.
- Indeed finds most places by the English name that the app writes, such as "Munich" and "Bavaria". For a name that it does not find, such as "State of Berlin" or "Mazovia", it searches the whole country. The row holds its names for 8 such states. An agent tried 225 names on the 61 sites in Chrome on 2026-12-31, and not every state of each country ([proof][boards-proof]). A name that Indeed does not find gives fewer jobs and no wrong ones, because the app leaves out the jobs that are elsewhere.
- Indeed takes "Washington" alone for the state, and "Arlington" alone for the city in Texas. So a search on its American site names a wanted city with the state behind it, such as "Arlington, Virginia". The row's list `with_state` holds the countries where a search does that. The rows of Indeed and Glassdoor have the list, and both name the United States alone. On 2026-12-31 Indeed found 65 such names in Chrome: the largest city of each of the 50 states, Washington, D.C., and 14 second cities of a name that 2 or more cities share ([proof][boards-proof]).
- LinkedIn has a row too, in its own crate ([spec 12 section 5.7][s12-5.7]). The other 6 have none. StepStone, CV-Library, Totaljobs and CWJobs refused the identity `chrome` too, and Seek and Adzuna showed it a check for humans ([matrix][board-identities]).
- Discover names the boards that the app can't read yet ([R5.39][R5.39]). A candidate who wants Berlin alone reads "Not fully read: 1", and the dialog names it: "Germany: StepStone". The table `planned` of `boards.toml` holds each board of [section 5.7][s5.7] with a country that has no row, and those countries. A test keeps a country that a row serves out of the table. `sources.list` returns the boards of the wanted countries in `missing`, each time from the places the candidate wants now. The words have no warning colour, because the next scan does not change them.
- A scan searches a job board for each wanted title in each wanted place, if the board serves the country of that place. If the app can locate no wanted place, such as "Remote", it searches the boards of the candidate's country with no place.
- The app finds a wanted place in its index by its GeoNames number, and not by its label ([R5.37][R5.37]). A label can mean another place too. By their labels, a search on a job board would use another name for 216 of the 38,266 places of the index. Visakhapatnam would be "Rasapūdipalem", Secunderabad would be "Rāniganj", and the country Georgia would be the American state ([proof][boards-proof]). 731 more would get the same name as another kind of place, such as the state of New York as its city.
- GeoNames gives the name of 27 cities to a larger city of the same state too. It calls Rasapūdipalem "Visakhapatnam" and Rāniganj "Secunderabad", and each of these 2 is only a part of that city. So the place picker offers the city of that own name first ([R4.12][R4.12]), and `posted.tsv` and `suburbs.tsv` say what a posting means by these 2 names. A job in Visakhapatnam is sure for a candidate who wants Visakhapatnam, and a job in Secunderabad for one who wants Hyderabad.
- `sources.list` returns the boards of [R5.40][R5.40] as `job_boards`, each with its countries, whether it is on, what the last finished scan got from it, and `in_list`, how many of its jobs are in the list. Those are the jobs of Discover's tab "All" with no filter, which the app counts at each call and does not store. An open board has no countries, because it lists jobs of every country. `sources.set_enabled` turns 1 board on or off by its name, and takes no other name: a followed company has `sources.unfollow`. The table `boards_off` holds the names of the boards that are off, so a board that a later version adds is on. `company_systems` counts the kinds of company board that a scan reads.
- A scan that already runs goes on with the boards it started with. A click on a job of a board that is off still reads its text.
- A site can answer Chrome with no window, which says so in its user agent, with status 403. The scan then switches the app's Chrome to the identity `chrome` of [R9.3][R9.3] and asks the board 1 more time. Every later read uses that identity, on every board. A board that refuses this identity too counts as not read, with the reason `board_refused`.
- A scan reads at most 4 pages of results for 1 title in 1 place. On a board of 25 jobs a page they hold 100 jobs, as many as 1 scan reads the texts of on 1 board. The first page of each search comes before any second page.
- A row says where a clicked job opens: in a tab of its own, over the results, or beside them. foundit, Glassdoor and Indeed show it beside the results and leave it there. Their rows find its text by the job's id, so a job never gets the text of the job before it. Glassdoor writes a second number behind the id of some jobs, as in `jlid=1010366068122:structure_id=511`. 1 of the 29 jobs that opened in a search of the United States on 2027-01-01 had one ([proof][boards-proof]). So the row takes the mark that ends with the id, and the one with `:` behind the id. The mark of a longer id that starts with the same digits belongs to another job.
- Glassdoor gives about 10 jobs a minute. The next request gets status 429, and so does every one in the 5 minutes after it. So its row lets 7 s pass from job to job. A scan for "Software Engineer" in Bengaluru read 20 of 20 texts that way in 2 min 27 s on 2026-12-31. With no pause it read 10 ([proof][boards-proof]). A scan reads its 2 sites at the same time, and from India both are `glassdoor.co.in`. So the 2 sites and a click on a job share that pace.
- foundit, Indeed and Instahyre have 1 page of results a search for the app: 100, 15 and 20 jobs. Indeed asks for a sign-in on page 2, foundit gives 100 at once, and Instahyre has no address for a second page. R5.26 reads Indeed signed in. That is not built ([SRI-183][sri-183]). The row reads it signed out, because no part of the app signs in to a board yet.
- A page of results can draw its jobs and never end its load, because 1 of its other requests gets no answer. So the app waits for the end of the load for 10 s after the page arrived, and then reads what the page shows. 6 pages of Indeed ended their load after 1.3 to 4.0 s in Chrome on 2026-12-31 ([proof][boards-proof]). A page that never arrives counts as not read after 45 s.
- Indeed puts 1 job into its results that it hides from people, with an id such as `123456789abcdef0`. The app lists only results that the page draws, so it never opens that one.
- Cards on Indeed and Instahyre name no date. Their rows ask for the last week on Indeed, and for the site's own order on Instahyre.
- A row says what its board calls a place that it does not find by the app's name. Arbeitsagentur finds nothing for "Munich" and finds "München". If a board can't find a state at all, such as Xing with Hesse, the row makes the search cover the whole country, and the app leaves out the jobs that are elsewhere. Glassdoor finds a place only by a number, so its row holds the numbers of 27 Indian cities and of Delhi, of the 50 American states and the District of Columbia, and of 350 American cities. The app knows 356 American cities with 100,000 people or more, and Glassdoor has no number for 6 of them, such as South Fulton. A search in any other American city covers its state, and one in any other Indian place covers all of India. A search of a whole country has a number too. Without one the American address showed India's jobs to a reader in India. For all of Germany, Arbeitsagentur gets the name "Deutschland". It lists the same jobs with an empty place, but then its own server answers status 400 when a click asks for the text of one ([proof][boards-proof]). No board gets the long vowels of the app's Indian names, as in "Thāne", because Naukri, foundit and Instahyre find only "Thane".
- Reed ignores an order by date in its address, so its row asks for the jobs of the last week: 160 of 1,113 for "Software Engineer" in London on 2026-12-31 ([proof][boards-proof]).
- Some results have no text on the board. Arbeitsagentur shows only a link to another site for them, and the app keeps such a job with the failure `posting_empty`. An advert of another site between Xing's results has no page on Xing, so the scan names it as a job it can't read.
- Arbeitnow answers about 15 pages a minute and then sends status 429. The scan waits the 60 s it asks for and goes on at the next page.
- A Hacker News comment is a job when its first line has the site's usual form, such as "Acme | Engineer | Berlin | ONSITE". The part with a word such as "engineer" or "designer" is the title. On 2026-12-31 the app read 159 of the 224 comments on the thread, and it names the other 65 as not read.
- RemoteOK sends each byte of a letter outside ASCII as a letter of its own, so "ü" arrives as "Ã¼". The app puts the letters back.
- A scan reads the followed boards first, then the registry in the order of its rows. The 321 boards that answer in 1 request come first. The 35 on SmartRecruiters, Workday, BambooHR and Breezy come last, because they need a request for each page of the list or for each posting.
- A full scan for "Software Engineer" and "Product Manager" in a release build on 2026-12-25 found its first 169 jobs in 0.9 s and 4,119 jobs in 32 s. It read all 356 boards in 255 s and kept 4,987 of the 52,290 jobs they listed. The process used at most 157 MB of memory. With 4,987 jobs, `jobs.list` answered in 27 to 86 ms. The [proof folder][registry-scan] has the scans and the screenshots of the app.
- Hypothesis: the largest paged board sets the length of a scan. Capital One lists 1,976 jobs at 20 a page and keeps each text on its own page, so 1 scan makes about 200 requests to it, 0.3 to 0.9 s apart.
- Each board is read in a task of its own. In 1 shared task, the work on a large board held up the downloads of the other 7. A debug build then lost 4 of the first 89 boards to the 20 s limit and took 73 s. With 1 task a board it lost none and took 29 s.
- On 2026-12-25 Workable answered a scan that started right after another with status 429 and `Retry-After: 0`. The app then read none of its 11 boards in that scan. Now each of them gets its second try after the first try of every other board.
- A board gets at most 2 tries in a scan. The second one comes after the first try of every other board, and goes on where the first one stopped: at the same page of the list, or at the same posting. A turn that sends no request, because the host still cools, is no try. A board that is closed, that the app does not know, or that sent only what it would send again, gets 1 try. A board whose Chrome does not start gets 1 try too, because the browser host itself starts a second Chrome when the first one stands still ([spec 09, section 5.2][host]).
- A board's jobs land when its list is read to the end, or after its last try. So a board that fails half way shows its first jobs at the end of the scan.
- The last step of onboarding starts the first scan ([`04-onboarding.md`][04onboarding]). If the end of the app cuts a scan short, the next start queues it again 1 time. If that one is cut short too, Discover says so and waits for the candidate, so a scan that ends the app can't run at every start. The jobs a scan kept before the end stay.
- The app scans by itself ([R5.20][R5.20]). `crates/core/src/schedule.rs` queues the same `scan` operation as the button, with `requested_by = schedule`. It makes no model call, because a score still needs a press.
- The next scan is due 1 interval after the last one ended, whatever its end. So a scan that failed, or that the user stopped, waits 1 interval too. The app computes that time each time it needs it.
- The first look comes after the window drew, which the UI says with `app.ready`. A scan that is overdue then starts, 1 time. None starts before the user finished onboarding.
- The write that queues a scheduled scan refuses it when another scan is queued or runs, or when one ended since the due time was computed.
- After a clock set back by less than 1 interval, the next scan starts 1 interval of time awake later at the latest while the app runs. When the last end sits 1 interval or more ahead of the clock, the next scan starts at once ([R2.45][R2.45]).
- The app looks at the clock again when a window gets the focus, so a scan that fell due in a sleep starts when the user comes back. The wake signal of each OS is not built, so with no focus that scan is late by the time the computer slept.
- The question about the interval in onboarding is not built. The app starts with every day, and Settings, Job search changes it.
- A board that fails does not stop the scan. When the scan ends, Discover counts the boards it did not read in full, and the next scan reads them again. A click on that line opens the list of those boards, each with its company and its reason.
- A board that lists jobs and has none the app can read counts as not read, with the reason `board_unreadable`.
- If the first 16 tries of a scan, or all of them when there are fewer, reach no board, the scan ends with the error `network`. So a scan with no network sends at most 24 requests.
- If every board fails before it lists a job, the scan ends `succeeded` with its report, which names each board's error. `last_scan.read_none` is then true, and Discover shows the scan as failed, with "Try again".
- `sources.origin` says where a row came from, and `sources.followed_at` says that the candidate follows it. So a candidate can follow a board of the registry, and a board they stop following stays in the scan.
- The jobs of Lever and Ashby do not name their company. The registry holds the names of its boards. For a followed board, the scan reads the title of the board's own page 1 time and keeps the name in `sources.company`. If that page fails 2 times, the jobs are kept under the name in the board's link, the board counts as not read in full, and the next scan asks for the page again and corrects the name.
- "New" is a job that is open and that the app found in the last 24 hours, after its first scan ended. The first scan finds every job there is, so a tag on each of them says nothing (the manager, 2027-01-01). A scan that the candidate stopped, and a scan that read no board, is not the first one.
- A duplicate pair ([R5.9][R5.9]) needs 2 boards, or 1 board that lists the role twice in the same place. An employer lists 1 role in many cities, and those are different jobs.
- A pair is 1 row when its 2 postings are on 2 sites and say the same place ([R5.9][R5.9]). 2 texts say the same place when their words are the same. They do too when the app reads every word of both, each names 1 place, and it is the same one. So "Bangalore" and "Bengaluru, Karnataka, India" are 1 place, and "India" or "Bengaluru or Mumbai" is another. 2 postings on 1 site stay 2 rows, because an employer can have 2 openings with 1 text.
- The row is the posting where the app applies best: the employer's own site, then a job board, then a board where only the candidate can apply ([R12.4][R12.4]). Of 2 equal sites it is the one that the app had first. `job_duplicates.hidden_job_id` names the other posting. The list, its counts, its search and the scores leave that one out.
- "They're different" gives both postings a row of their own for good. The trash takes the row, and the other posting does not take its place. If the job search leaves out the posting of the row and not the other one, the other one has the row.
- A job board gives the text of a job after its list. So the 2 rows can show until the app has read the text of both.
- A posting that does not say where the work happens passes the filter "Where you work", and a posting with no date passes "Posted within".
- `sources.list` returns each followed board with its company and what the last finished scan got from it, or the error code. Its `last_scan` says whether the scan read no board at all, and names, over all boards, those not read in full, each with its link, its kind, its company and its error code. It also counts the jobs that miss what the candidate looks for, names the wanted titles that no job in the list has, and says whether the candidate changed the titles or the places since.
- `sources.follow` takes a link or a name. It finds a name in the registry by the company's name, by the name in its board's link, or by a site such as `about.gitlab.com`. The first words of a name count when only 1 company starts with them. The app checks only that it can read a board at a link. The scan finds out whether the board exists.
- `jobs.misses` holds the part of the search that a stored job misses. The app computes it, and keeps it because the list filters and counts by it. A save of the search, the end of each scan and a read of a posting's text write it. `jobs.brought_back_at` holds the time of "Bring it back", and the app does not check such a job again.
- `jobs.is_place_unclear` says that a job misses nothing and its place is unclear ([R5.37][R5.37]). The app computes it from the place text and the wanted places at the same moments as `jobs.misses`, and also when a scan adds the job. The index `ix_jobs_list` holds it. A left-out job has none, so a job that the candidate brought back has none either. `jobs.is_place_unread` says that a job has no place text and no posting text, and that no read of its page failed. The database computes it, and an unread job is not unclear on any screen. `jobs.list` counts the unclear jobs of the tab in `unclear`, also when the filter hides them, and in `unclear_unread` those of them whose page the app has not read.
- The first start after an update checks every stored job again, before the window answers, because a new build can read a place or a title in another way. So the list is right with no scan and no save of the search. `search_prefs.checked_by` holds the size and the time of the app's own file at the last such check. A start with the same file checks nothing. On the data file of 2026-12-26 from before the first mark, the check changed 3,222 of 24,101 jobs in 519 ms ([proof][title-match-scan]).
- 2 scans of all 356 boards for "Engineer", "Manager" and "Analyst" ran on 2026-12-26. In India the list has 4,904 jobs: 2,712 sure, 922 unclear and 1,270 not read yet. In the United States it has 11,386 jobs: 9,533 sure, 839 unclear and 1,014 not read yet. An agent read 100 sampled sure jobs and 100 sampled other jobs for each country. No sure job was in a wrong place. Of the others, 100 were in a wrong place for India and 30 for the United States. Before the label, 46 of 100 jobs in the India list were in a wrong place, and none of them had a mark ([proof][title-match-scan]).
- 3 files in `crates/core/data/` hold the names that only postings use, and the place picker offers none of them. `posted.tsv` has names, misspelt names, short codes and time zones, such as "Banglore" and "ET". `codes.tsv` has the state codes of 12 countries, so "Barcelona, CT, Spain" is in Catalonia. `suburbs.tsv` has the parts of 39 cities. Without these names and the rules that read them, the same postings gave 3,300 unclear jobs in India and 2,944 in the United States.
- For a job with several places, a Workday list gives only a count, such as "3 Locations". The link names the first place, so the app keeps "McLean VA; 3 Locations". For some jobs the list gives no place at all, and the job can have 1 place or several. The app then keeps "Switzerland Zug Zug; possibly more locations". The page names all places, so the job gets a new answer when the app reads it ([R5.3][R5.3]). A Greenhouse job whose location names no place, such as "Hybrid", gets the names of its offices and the words "possibly more locations". Its offices are not always all its places: Cloudflare gave 1 job the office "Austin, TX" and wrote "London, New York City, Denver, Lisbon, Seattle, or Austin" in its text. Migration `0031_linked_places.sql` reads the same place for the jobs of an older data file, and writes "possibly more locations", because the file does not hold the count. On 2 data files of 2026-12-27 it took the jobs with "Place not read yet" from 1,195 to 0 in India and from 1,289 to 0 in the United States ([proof][places-proof]).
- A left-out job costs little, because its text stays on its board. A scan of all 356 boards for "Engineer", "Manager" and "Analyst" in India on 2026-12-26 put 6,026 jobs in the list and 18,765 under "Left out". Its data file had 68.7 MB. The same scan before this rule kept 3,912 jobs in 42.8 MB, and one that kept 19,120 jobs with their texts took 225.4 MB. `jobs.read` answered in 0.3 to 1.3 s for 6 left-out jobs on 4 kinds of board. Over the 24,791 jobs, `jobs.list` answered in 32 to 44 ms and a save of the job search in 0.4 to 4.1 s, on a computer that other work kept busy ([proof][title-match-scan]).
- A save of the job search compares each wanted title with every stored job, and writes only the jobs that move. The app reads the words of a wanted title 1 time a save (`WantedTitle` in `crates/sources/src/filters.rs`). It read them again for each job before, and over 24,101 jobs a save with 14 titles took 1,116 to 1,178 ms. Now it takes 334 to 339 ms, and with 3 titles 306 to 310 ms.
- The search box finds a left-out job by its title, its company and its place. It finds it by its text only after the app read the text.
- The search box finds a word in the title, the company, the place or the posting's text. In the text only a whole word counts, and any sign but a to z and 0 to 9 ends a word. So "python" finds "Pythonの実践", and "東京" finds "東京勤務". A city counts by each of its names, so "Bangalore" and "Bengaluru" find the same jobs. On 10,000 stored jobs each letter answers in under 100 ms, because 2 full-text indexes hold the postings (`crates/store/migrations/0021_job_text.sql`). `job_text` holds their words without accents. `job_split_text` serves the postings with letters outside ASCII. It holds each such letter as a word of its own, and each run of 2 to 4 signs as 1 word, so "für" is 1 lookup, as "und" is. A word with a raised or lowered digit is there with the plain digit too, so "m²" and "m2" both find "m²", and "co2" finds "CO₂".
- A job with an application is not in the list, its tabs or its counts. If the scan finds another posting of that role, the posting's duplicate line says that the user tracks an application for it.
- `jobs.get` with an id the store does not hold answers `unknown_job`.
- A scan that finds a known posting again writes its title, pay, place and text over the old ones when they changed, and the job's score becomes old ([step 6 section 5.5][s6-built]). What the user did with the job stays.
- BambooHR, Breezy, SmartRecruiters and Workday keep each posting's text on a page of its own. The scan reads that page again when the listed title changed, and when it last read the page 24 hours ago or more ([R5.3][R5.3]). `jobs.page_read_at` holds that time. A job in the trash is not read again.
- Those 4 lists name no change of the text. The recorded lists in `fixtures/sources/` hold no updated date, no version and no hash. Breezy gives `published_date` and SmartRecruiters gives `releasedDate`, which say when the posting went up. Workday gives only words such as "Posted Today", and BambooHR gives no date. Hypothesis: neither date moves when an employer edits the text, so the scan does not use them.
- The daily read costs 1 request a day for each kept job on those 4 boards, and at most 100 a board in 1 scan. A read of every page in every scan would cost 1 request for each kept job each time. A board with over 100 kept jobs needs more than 1 scan to read them all again, so an edit there can take longer than a day to show.
- If a page fails or says less than the text the app has, the job keeps that text. The next try comes a day later. If the app has no text of the job, `jobs.text_error` holds why the last page gave none, such as `posting_closed` or `posting_empty`. A job with no text shows "Posting did not load" in its row, with the reason as the tooltip. A click on the job reads the page again. When that read fails too, the app keeps the new reason, and the next scan still reads the page. A board that does not answer changes no reason.
- A job whose text has under 200 characters has the chip "Too little text" and no score. The index `ix_jobs_list` holds this mark, so the list reads no text of a job. A scan of all 356 boards for "Engineer", "Manager" and "Analyst" in India on 2026-12-26 found 3 such jobs, and no page failed. [`ui.md` section 4.3][ui-4.3] has the colours of both chips.
- When a page names an unwanted place, its job goes under "Left out" with no text. If the candidate then wants that place, the next scan reads the page, also on the same day.
- A job left out for its age comes into the list when its board posts it again with a new date. A new date alone leaves the score as it is. A job in the list that grew too old while its page failed still gets its text.
- A job that misses an excluded word of its text keeps that text, also when an earlier search left it out with no text. The app judges a job by the text it has, so without it the job would stay in the list.
- The rows load 100 at a time as the candidate scrolls, and the browser skips drawing the rows off screen. So the list needs no `@tanstack/react-virtual`.
- "Follow a company" and "Stop following" sit in a dialog that opens from Discover, until Settings, Job search holds them. Following a new company starts a scan of all boards at once, and its board is read first.
- Add a job, Add link, Delete forever, the search preferences, the order by salary, and the Brave and Apify sources are not built.

### 5.7 The boards table

`crates/sources/data/boards.toml` holds 1 row per job board ([R5.26][R5.26]). Step 1's country turns on every board whose row lists that country or lists every country ([`04-onboarding.md` section 5.6][04-5.6]). The boards that get a row, and what the lab saw on 2026-12-21 ([board reads][boardreads]). [Section 5.6][s5.6] says which rows ship today, and how Discover names the boards that have none ([R5.39][R5.39]).

| Board | Countries | Read signed out | Apply leads to | Proof |
|---|---|---|---|---|
| LinkedIn | Every country | Yes: the list and the full posting, at 7 pages of results an hour ([spec 12 R12.4][R12.4]) | Hidden signed out, so the candidate applies by hand | [design section 4.3][linkedin] |
| Indeed | The 62 countries that have a site of Indeed | Yes: 1 results page a search, with the full posting | The employer, or Indeed's form signed in | [design section 4.4][boards] |
| Glassdoor | IN, US | Yes | The employer | [design section 4.4][boards] |
| Naukri | IN | Yes | The employer, or Naukri's form signed in | [design section 4.4][boards] |
| foundit | IN | Yes: the list and the full posting | Its sign-in page | [board reads][boardreads] |
| Instahyre | IN | Yes: the list and the full posting | Not tried | [board reads][boardreads] |
| Seek | AU | Yes | The employer, or Seek's form signed in | [design section 4.4][boards] |
| StepStone | DE | From an address placed in Germany: the list and the full posting. Refuses addresses placed in India with 403 | A StepStone sign-in. Most postings also link to the employer's site | [board matrix][boardmatrix] |
| Arbeitsagentur (Jobsuche) | DE | Yes: the list and the full posting | Contact details in the page, not followed | [board matrix][boardmatrix] |
| Xing | AT, CH, DE | Yes: the list, a salary range on each job, the full posting | The employer's site | [board reads][boardreads] |
| Reed | GB | Yes: the list and the full posting | Reed's sign-in page | [board matrix][boardmatrix] |
| CV-Library | GB | The list and the full posting, from 3 of 4 addresses. Blocked the home line in India | CV-Library's sign-in page | [board matrix][boardmatrix] |
| Adzuna | GB | The list, from 3 of 4 addresses. A human check on the others. Postings not read | Not tried | [board matrix][boardmatrix] |
| Totaljobs | GB | The list from an address placed in Germany. Refuses addresses placed in India. Postings not read | Not tried | [board matrix][boardmatrix] |
| CWJobs | GB | Refused all 4 addresses tried, a UK one included | Not reached | [board matrix][boardmatrix] |

A country with no board of its own gets the boards that list every country. Discover names a board that has no row for a wanted country ([R5.39][R5.39]). A board that refuses the candidate's address writes 1 Activity row with the status code and the board's name, and the scan goes on. The app never changes the candidate's network to reach a board. The table is data: a row changes without a code change, and a test reads every row ([section 6][s6]).

### 5.8 Company facts

The Discover row and the job detail show a company's logo, its rating, its size and a salary estimate ([R5.32][R5.32]). 1 table holds them, keyed by the company's web domain, which the ATS board or the posting names.

```sql
CREATE TABLE company_facts (
  domain      TEXT NOT NULL,
  kind        TEXT NOT NULL CHECK (kind IN ('logo','rating','size','salary')),
  key         TEXT NOT NULL DEFAULT '',   -- salary: normalized title and city; else ''
  value       TEXT NOT NULL,              -- logo: file name; rating: "4.3"; size: "51-200"; salary: "low,high,currency"
  source      TEXT NOT NULL,              -- 'site', 'glassdoor', 'ambitionbox', 'linkedin', 'levels'
  read_at     INTEGER NOT NULL,
  PRIMARY KEY (domain, kind, key, source)
);
```

| Fact | Where it is read | How |
|---|---|---|
| Logo | The company's own site: its `apple-touch-icon`, then its `icon` link | Plain HTTP under [R5.7][R5.7]'s address rules, saved as a PNG in the data folder |
| Rating | Glassdoor everywhere, AmbitionBox for a company with an Indian office | Real Chrome through step 9's browser host, as [R5.26][R5.26] reads boards |
| Size | The LinkedIn company page when LinkedIn is connected, else Glassdoor | The LinkedIn module's own pacing ([spec 12][spec12]) |
| Salary estimate | Glassdoor, AmbitionBox and Levels.fyi, for the company, the normalized title and the city | Real Chrome, as above |

- Reads run as low-priority operations ([spec 2][spec02]), after a scan and never inside it, so a slow site never delays a list.
- A value is read again when it is older than 30 days and the company has a job on the Discover screen.
- A failed read is an operation with its error code. The row keeps its old value, or shows nothing for that fact. The app never invents a value.
- A salary estimate always shows the word "estimate" and its source.

## 6. Tests

| Test | Kind | Proves |
|---|---|---|
| Each source maps its recorded fixture to the expected postings (title, company, location, workplace, salary, posted date, description); the detail sources fetch and fill descriptions | Rust integration against a local server replaying `fixtures/sources/` | [R5.1][R5.1], [R5.12][R5.12] |
| A page that answers 404, 410, 403 or 500, broken JSON, no text or 11 letters: the job is in the list, or under "Left out" when the page names an unwanted place. Its row says why, 1 try a day, and the text and the score come when the page works. A job keeps the text it has when its page fails or says little | Rust integration | [R5.2][R5.2], [R5.23][R5.23] |
| 130 rows needing details: 100 fetched, 30 in the list with no text, and the next scan reads those | Rust integration | [R5.3][R5.3] |
| Another board adds the 101st job of a board while the app reads the first 100 pages: the scan counts that job 1 time | Rust integration | [R5.3][R5.3] |
| Brave: 2 pairs over 6 sites send 12 queries; each result URL goes through its ATS posting read; with 1,995 queries this month only 5 go; next month the count starts at 0 | Rust integration, fake clock | [R5.24][R5.24], [R5.25][R5.25] |
| A server that answers 429 with `Retry-After: 120` cools that host for 120 s, and `Retry-After: 99999` cools it for 15 min. A scan reads the other hosts meanwhile and then all boards of that host. It waits for no host that asks for more than 5 minutes | Rust integration, fake clock | [R5.5][R5.5] |
| The SSRF guard refuses `http://127.0.0.1`, `http://10.0.0.5`, `http://169.254.169.254`, `http://printer.local`, and a public URL that redirects to `http://192.168.1.1` | Rust integration | [R5.7][R5.7] |
| Canonicalization: the old app `canonical.py` cases, including `gh_jid` kept, `utm_*` stripped, the SmartRecruiters forms | Rust unit | [R5.8][R5.8] |
| Text hash: the same posting pasted twice keys the same row; the hash ignores case and punctuation and keeps stop words | Rust unit | [R5.8][R5.8] |
| Fingerprint: the Python bench pairs give the same similarity within 0.5%; same company and title at 0.91 writes a pair; different title at 0.95 doesn't | Rust unit, with the old repo's corpus as a fixture | [R5.9][R5.9] |
| 1 job on 2 sites is 1 row, in every tab and count, and the scan counts it as seen again. A posting on the employer's own site takes the row from a board's. "They're different" makes 2 rows, and the next scan leaves them. The trash leaves no row, and "Restore" brings 1. A search that leaves out the posting of the row gives the row to the other one. 4 places that may differ keep 2 rows. 27 pairs of places get the same answer in both orders | Rust integration, Rust unit | [R5.9][R5.9] |
| Filters: a city inside a wanted state passes; a job in another country fails; no location passes; "Remote - USA only" fails for a user who wants India and passes for one who wants the United States or only "Remote"; workplace unknown passes; salary in another currency passes; a stated maximum under the floor fails; an excluded keyword in the description fails | Rust unit | [R5.10][R5.10], [R5.11][R5.11] |
| A scan: the list and "Left out" hold every posting with a wanted title. A new title, place or job type: a job that misses it leaves the list with no scan, says which part it misses, and comes back with the old search. A job the candidate brought back stays. A left-out job gets its text on a click, on a board with pages and on one without, and a posting that is gone fails by name. A tracked or a trashed job stays where it is. A title that no job has is named with the titles nearest to it. A job that its board posts again with a new date is no longer left out for its age. A left-out job whose page names the newly wanted place, and 1 whose text has a newly excluded word, are right after the next scan. A save writes only the jobs that move | Rust integration | [R5.10][R5.10] |
| Places: 131 texts read as sure, unclear or a miss, 69 of them with a name that only postings use. 88 texts that deny or only mention a wanted place are never sure, and 48 lists and plain texts are. 34 pairs of places get the same answer in both orders, and 3 lists of 3 places in 3 orders. 17 remote texts with a region are read beside the place that the region holds. An unclear job has its mark while the scan still runs, also when its page waits, comes after the sure ones in every order, and has no mark after "Bring it back", under "Left out" or with no wanted place. With the older jobs open it comes last too. The filter hides the unclear jobs and none with "Place not read yet". It still counts the jobs it hides, and those of them that the app has not read, and each tab counts its own. The first start of another build marks the jobs of an older data folder with no scan, and the next start checks nothing. A Workday job with several places shows the one in its link, also a stored one after an update, and the page of a sure one is read first. A place that only the link names leaves no job out for another place, and the page then decides. The offices of a Greenhouse job whose location names no place leave no job out either. A page that fails or names no place makes the place unclear | Rust integration | [R5.35][R5.35], [R5.37][R5.37] |
| Delete forever, then a scan that lists the same URL: not inserted. A pasted job deleted forever, then pasted again: inserted | Rust integration | [R5.14][R5.14] |
| Lifecycle with a fake clock: trash purge at 7 days, older listing at 14, delete at 44; a job with an application and a manual job untouched | Rust integration | [R5.15][R5.15] |
| The list query: a job posted 15 days ago comes back in the fold's group, a closed job in the "Closed" tab alone, a job posted 13 days ago above the fold, and a job the candidate applied to above it | Rust integration | [R5.29][R5.29] |
| A complete ATS board that drops 1 posting closes it; an incomplete listing closes nothing; 100 jobs with no ATS board: 60 read this scan | Rust integration | [R5.16][R5.16] |
| Add by link for each of 5 sources, a JSON-LD page, a page with neither (manual fields); add link to a URL-less job through each of the 4 match steps and the collision | Rust integration | [R5.17][R5.17], [R5.18][R5.18] |
| Follow "gitlab", "GitLab Inc.", `about.gitlab.com` and a link to 1 of its jobs: 1 board. A name that nobody has: refused, with nothing stored | Rust integration | [R5.19][R5.19] |
| Follow from a Greenhouse job adds `https://boards.greenhouse.io/<slug>`; a careers URL with `?location=Pune` is stored without its query | Rust unit | [R5.19][R5.19] |
| No scan operation's input or result contains the Brave or Apify key (search the serialized JSON) | Rust integration | [R5.21][R5.21] |
| A 250-posting scan where each job takes 5 ms of the test's clock: no store transaction holds the writer thread for over 50 ms. 1 transaction takes 200 rows at most, so 250 postings reach both limits. The postings are the 3 recorded in `greenhouse.json`, repeated under new links and titles. [A run of the built app][scan-writes] is the proof at the real size. It kept 8,792 jobs, and half of its writes over 1 ms worked for at most 51.1 ms | Rust integration, and live in the built app | [R5.22][R5.22] |
| The candidate changes the search while a scan reads a board. The check at the end of the scan then moves 23 jobs to "Left out", and each move takes 5 ms of the test's clock: the writes hold 10, 10 and 3 jobs | Rust integration | [R5.22][R5.22] |
| 8 boards have jobs to write at once: a write of the app's own waits for 1 write of the scan and not for 8 | Rust integration | [R5.22][R5.22] |
| The app dies between 2 writes of 1 board: each job it kept is whole, and the next scan adds the rest | Rust integration | [R5.22][R5.22] |
| Discover in each state ([`ui.md` section 5][ui-5]), the "Show older jobs" fold open and closed, a duplicate notice, a closed job, Add a job both ways, Filters, Settings, Job discovery, Usage, Discovery. Light, dark, Arabic, axe | Playwright | [`ui.md`][ui] |
| Each row of `boards.toml` loads; a board whose fixture page answers 403 writes 1 Activity row with the board and `403`, and the scan finishes the other boards; a page of results that draws its jobs and never ends its load gives them; Step 1's country turns on exactly the rows that list it or every country; a search for Arlington in Texas, for the one in Virginia and for Washington, D.C. names the state on Indeed's American site and the city's number on Glassdoor's, and no search in another country names a state; the 2 sites of Glassdoor give 1 job in 7 s between them; a search asks a board for the wanted place, and not for another one that its label means | Rust integration | [R5.26][R5.26], [R5.37][R5.37] |
| Each of the 38,266 places of the index, as the picker stores it, is searched by its own name, its own region and its own country | Rust unit | [R5.37][R5.37] |
| With the rows that ship, `sources.list` names the boards that the app can't read yet for India, the United Kingdom, Germany, the United States and Australia, in the order of the wanted places, each country 1 time. Discover counts them in 1 line, each 1 time, and its dialog shows a row for each country. While a scan runs it shows no such line. The Sources window shows 1 row for each country at its foot, and names none of them among the boards with a switch | Rust integration, UI test | [R5.39][R5.39] |
| Turn a job board of Chrome and an open board off, then on: only the scans in between leave it out, and its jobs stay open. It stays off after a restart, a crash right after the switch, an update and a change of countries. An update keeps the jobs that the store had before it. A scan that runs keeps the board. With each job board off, a scan reads the companies alone, and with no company it reads nothing and ends well. A company system, a feed, a board that the app can't read yet and an unknown name are refused. `sources.list` counts the jobs of each board that are in the list, without the closed ones, the left-out ones, those in the trash and those with an application. The window says so for a board that is on and for one that is off. The window changes at once, and a change that the core refused goes back with its reason. Casey's change has its undo, and the undo of a follow or an unfollow leaves a switch that the candidate turned since | Rust integration, UI test | [R5.40][R5.40] |
| Commute: with no home address the limit is off; the home address is written to the keychain and never to the database; a hybrid job in the home metro gets 2 times from a fake directions page, kept per office address, and a second scan asks nothing; a new home address clears the kept times; a consent page is answered with "Reject all"; each time comes from its own mode's view; a failed read leaves the commute empty, writes an Activity row and the job passes; a crashed tab gets 1 new tab and 1 more read; a remote job, a job in another city and a job with no office address pass a 30-minute limit; "whichever is faster" uses the smaller time; reads go 1 at a time | Rust integration, fake pages and fake clock | [R5.38][R5.38] |
| Commute, live: the Google page read on macOS and on Windows returns a car and a public-transport time for 1 Bengaluru and 1 London trip, and the click opens the modal browser view on that route | live, recorded in evidence | [R5.38][R5.38] |
| Live: 1 scan of the full registry on the maintainer's machine with their real preferences; its report compared with the old app's last scan on the same day | live, recorded in the step's pull request | [R5.1][R5.1] to [R5.4][R5.4] |

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T5.1 | `crates/sources`: `Http` with the timeout, cap, user agents, SSRF guard, cool-down, page pause | Step 4 | The HTTP and SSRF tests pass |
| T5.2 | Record live fixtures for Workday, Brave and Apify (the maintainer's keys for the 2 keyed ones), redacted, with provenance | T5.1; the maintainer for keys | Fixtures committed; no key in any file |
| T5.3 | The ATS board sources of [section 5.2][s5.2], each with its fixture test | T5.1 | Each ATS source's fixture test passes |
| T5.4 | The open boards of [section 5.2][s5.2] and RSS | T5.1 | Each source's fixture test passes |
| T5.5 | Canonicalization, text hash, fingerprint, trust flags, salary parsing, workplace detection, filters | T5.1 | The unit tests pass |
| T5.6 | Migration 0005, and migration 0018 with the registry seed; the scan operation; the scan schedule | T5.3 to T5.5 | The scan, dedupe and batch-size tests pass |
| T5.7 | Lifecycle in maintenance; liveness in the scan | T5.6 | The lifecycle and liveness tests pass |
| T5.8 | Add a job, add a link, duplicates, follow, delete forever | T5.6 | Their tests pass |
| T5.9 | Discover, Filters, Add a job, Settings, Job discovery, Usage, Discovery, the onboarding scan interval; 13 languages | T5.6 to T5.8 | Screenshots of every state, looked at, axe clean |
| T5.11 | `boards.toml` and the board reader in real Chrome ([R5.26][R5.26], [section 5.7][s5.7]), with fixture pages for the hidden link, Naukri's click and a 403 | Step 9 | Fixture tests pass; a live read of each row recorded, StepStone from a German address included |
| T5.12 | The commute: home address in the keychain, the Google directions page read, the cache per office address, the car and public transport icons with the modal browser view, the Filters choice ([R5.38][R5.38]) | T5.6, T9.6 | The commute tests pass; the live commute test recorded on macOS and Windows |
| T5.10 | The live scan and its comparison row | T5.9; the maintainer | The comparison row in the step's pull request |

## 8. Exit check

1. [Section 6][s6] passes on CI.
2. The live scan's comparison row is in the step's pull request.
3. Budgets hold during a scan of 315 ATS boards (idle memory after the scan returns within 10 MB of before).
4. A fresh agent passed the step's pull requests in the Shipping step of the [build flow][build-flow].
5. [`talk.md`][talk] names step 6, task T6.1, as next.

<!-- link targets -->
[s6-built]: 06-scoring.md#55-the-ui
[s6-r6-6]: 06-scoring.md#r6-6
[R5.1]: 05-discovery.md#r5-1
[R5.10]: 05-discovery.md#r5-10
[R5.33]: 05-discovery.md#r5-33
[R5.11]: 05-discovery.md#r5-11
[R5.12]: 05-discovery.md#r5-12
[R5.14]: 05-discovery.md#r5-14
[R5.15]: 05-discovery.md#r5-15
[R5.16]: 05-discovery.md#r5-16
[R5.17]: 05-discovery.md#r5-17
[R5.18]: 05-discovery.md#r5-18
[R5.19]: 05-discovery.md#r5-19
[R5.2]: 05-discovery.md#r5-2
[R5.20]: 05-discovery.md#r5-20
[R5.21]: 05-discovery.md#r5-21
[R5.22]: 05-discovery.md#r5-22
[R5.23]: 05-discovery.md#r5-23
[R5.24]: 05-discovery.md#r5-24
[R5.25]: 05-discovery.md#r5-25
[R5.3]: 05-discovery.md#r5-3
[R5.4]: 05-discovery.md#r5-4
[R5.5]: 05-discovery.md#r5-5
[R5.7]: 05-discovery.md#r5-7
[R5.8]: 05-discovery.md#r5-8
[R5.9]: 05-discovery.md#r5-9
[agents]: ../AGENTS.md
[04onboarding]: 04-onboarding.md
[R4.12]: 04-onboarding.md#r4-12
[R4.20]: 04-onboarding.md#4-requirements
[R4.17]: 04-onboarding.md#r4-17
[R4.24]: 04-onboarding.md#r4-24
[decisions]: ../docs/design/README.md#18-decisions-made
[R5.26]: 05-discovery.md#r5-26
[R5.29]: 05-discovery.md#r5-29
[boards]: ../docs/design/finding-jobs.md#44-the-large-job-boards
[where]: ../docs/design/finding-jobs.md#41-where-a-posting-appears
[coverage]: ../docs/design/finding-jobs.md#46-measuring-coverage
[brief]: ../docs/design/product-and-build.md#19-the-build
[s5.2]: #52-the-sources-at-launch
[s6]: #6-tests
[talk]: ../talk.md
[ui]: ui.md
[ui-4.3]: ui.md#43-discover
[ui-4.11]: ui.md#411-settings
[ui-5]: ui.md#5-states-every-screen-shows
[urllessjobs]: ../../../finds-you-jobs/docs/internal/url-less-jobs.md
[urllessjobs-5]: ../../../finds-you-jobs/docs/internal/url-less-jobs.md#5-the-design
[watchcompany-3]: ../../../finds-you-jobs/docs/internal/watch-company.md#3-the-design
[urllessjobs-8]: ../../../finds-you-jobs/docs/internal/url-less-jobs.md#8-consequences-and-the-answer-to-each
[R5.32]: 05-discovery.md#r5-32
[s5.8]: #58-company-facts
[spec12]: 12-linkedin-plugin.md
[spec02]: 02-store-and-runner.md
[personas]: ../docs/design/product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011
[R5.38]: 05-discovery.md#r5-38
[R5.39]: 05-discovery.md#r5-39
[R5.40]: 05-discovery.md#r5-40
[s5.6]: #56-the-ui
[s5.7]: #57-the-boards-table
[casey-boards]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/CaseyBoards.dc.html
[discover-countries]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/DiscoverCountries.dc.html
[discover-line]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/Discover.dc.html
[discover-unread]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/DiscoverUnread.dc.html
[sources-countries]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/SetSourcesCountries.dc.html
[sources-off]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/SetSourcesOff.dc.html
[sources-on]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/canvas/2026-12-31/SetSources.dc.html
[commute-nokey]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-21-commute-no-key/README.md
[boardreads]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-21-board-reads/README.md
[boardmatrix]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-21-board-matrix/README.md
[04-5.6]: 04-onboarding.md#56-country-defaults
[R5.35]: 05-discovery.md#r5-35
[R5.37]: 05-discovery.md#r5-37
[linkedin]: ../docs/design/finding-jobs.md#43-linkedin-as-a-source
[gmaps-exit]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-21-gmaps-by-exit/README.md
[R2.45]: 02-store-and-runner.md#r2-45
[R2.19]: 02-store-and-runner.md#r2-19
[R9.3]: 09-browser.md#r9-3
[R9.11]: 09-browser.md#r9-11
[host]: 09-browser.md#52-the-host
[build-flow]: ../agents/build-flow.md#the-flow-for-a-build-step
[as42]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#as42
[m18]: ../../crates/store/migrations/0018_registry.sql
[notice-registry]: ../../THIRD_PARTY_NOTICES.md#the-old-app-the-registry-of-job-boards
[title-match-scan]: https://github.com/findsyoujobs/findsyoujobs-lab/tree/main/coding-agent/evidence/2026-12-26-sri-96
[places-proof]: https://github.com/findsyoujobs/findsyoujobs-lab/tree/main/coding-agent/evidence/2026-12-27-sri-102
[board-identities]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-boards/headless-matrix.md
[sri-183]: https://linear.app/srini404/issue/SRI-183
[boards-proof]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-boards/README.md
[registry-scan]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-25-registry-scan/README.md
[scan-writes]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-casey/README.md#caseys-answers-during-the-first-scan-branch-casey-turn-starts-sri-152
[R12.26]: 12-linkedin-plugin.md#r12-26
[R12.4]: 12-linkedin-plugin.md#r12-4
[s12-5.7]: 12-linkedin-plugin.md#57-the-jobs-of-the-signed-out-search
