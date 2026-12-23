# Finds you jobs: submitting the employer's form

This file holds section [5][s5] of the design. Read [the hub][hub] first: it holds the labels, the decisions, the open areas and the terms. The section numbers are the same in every file.

## 5. Submitting the employer's form

**The need ([N4][n4]).** The app fills the employer's own form and submits it, account and email code included, and then proves the submit went through. The old app submitted 0 of 8 real forms ([section 3.1][s3.1]). Form submission is the hardest problem in the product, and the one the old app failed.

Under auto-apply, every action a form needs is allowed ([section 2][s2]). So the open questions in this section are how to read a form, where each answer comes from, and how the app proves the result.

### 5.1 Who guards each ATS

The project read these from response headers and page source (Fact, [`evidence/2026-10-18-stack-comparison/ats/defences.sh`](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/ats/defences.sh) [[E4]][ev4-readmemd43whoguardseac]):

| ATS | Service in front of the site | Captcha on the form |
|---|---|---|
| Workday | Cloudflare, with the `__cf_bm` bot-management cookie | Cloudflare's checks on the whole site |
| Lever | Cloudflare | Invisible hCaptcha |
| Ashby | Cloudflare | Invisible reCAPTCHA |
| SmartRecruiters | Cloudflare | Not read |
| Greenhouse | AWS CloudFront | reCAPTCHA Enterprise, invisible |
| iCIMS | AWS CloudFront | Not read |
| SAP SuccessFactors | Cloudflare. It returned 403 to `curl` with a Chrome user agent | Not read |

**Direct HTTP to an ATS gets refused (Fact, [X63][ev-x63], 2026-11-20).** Workday answered HTTP 429 to Python's `urllib` on a job's JSON address (`/wday/cxs/<tenant>/<site>/job/...`) and 200 to `curl` with the same address and headers. Ashby's posting API answered 403 to Python's default user agent. So the refusal follows the HTTP client, not the address. The app reads an ATS through the browser only, and the lab stopped its direct calls (Decision, maintainer, 2026-11-20). An endpoint that an ATS publishes for agents to submit applications is outside this decision. The day one exists and its terms allow that use, it gets a run like any method. Where the ATS expects a person in a browser, the app never calls the ATS's addresses with a plain HTTP client such as `curl` (maintainer, 2026-11-26).

**Which ATSs the lab has driven (Fact (lab), to 2026-11-04).** The share column is Jobscan's sample of 13,000 or more companies [[10]][r10], where it names the ATS:

| ATS | Share | Real submits | The app's own unattended loop | Questions readable before the page |
|---|---|---|---|---|
| Greenhouse | 19.0% | 1 in [X26][x26], 63 in [X36][ev-x36], 6 in [X39][ev-x39] | [X36][ev-x36], [X39][ev-x39] | Yes, the Job Board API |
| Workday | 17.5% | 1 in [X26][x26], by an agent-driven run, 2 in [X42][ev-x42] and 3 in [X43][ev-x43] | [X42][ev-x42], Intel and Citi | No, only after a sign-in |
| Lever | 15.6% | 7 in [X12][x12], [X24][x24] and [X26][x26], 2 of them by the maintainer's click, and 5 in [X42][ev-x42] | [X42][ev-x42] | Yes, in the apply page's HTML |
| iCIMS | 14.4% | 0 | Never opened | Not read |
| Ashby | Not named | 4 in [X12][x12] and [X26][x26], 5 in [X42][ev-x42] | [X42][ev-x42] | Yes, an unauthenticated GraphQL call |
| SmartRecruiters | Not named | 5 in [X43][ev-x43], by the agent in the loop | Clean dry runs on 3 jobs, then a challenge on every form from the IP ([X42][ev-x42]) | Only on the screening page, in its `definition` attribute. The configuration endpoint needs a partner token |
| SAP SuccessFactors, Oracle, Taleo, Eightfold, Phenom, Workable, BambooHR, Teamtailor, Recruitee, Personio | Not named | 0 | Never opened | Not read |
| Darwinbox, Keka, Zoho Recruit, used by many Indian employers (Hypothesis) | Not named | 0 | Never opened | Not read |

So 4 ATS families have a measured end-to-end loop, and the 4th largest by share has never been opened ([AS48][as48]).

**Real submits in x44's results file since then (Fact (lab), to 2026-11-21 07:40 UTC).** 83 jobs end in a submitted row, counted by each job's last row. The x44 views ran in [X44][ev-x44real] and [X52][ev-x52], the BrowserOS neo rows in the [benchmark][ev-bench], and the browser-use rows in [X63][ev-x63]:

| ATS | Our x44 views | BrowserOS neo, driven by Claude Code | browser-use 1.0.6 |
|---|---|---|---|
| SmartRecruiters | 35 | 2 | 2 |
| Workday | 18 | 2 | 2 |
| Greenhouse | 4 | 2 | 2 |
| Lever | 4 | 2 | 1 |
| Ashby | 4 | 2 | 1 |

An invisible captcha shows nothing. It scores the browser and the input, and the site reads the score at the submit. So the browser's reputation decides most outcomes.

**3 things the page alone can't tell.** A challenge on screen doesn't mean the work will fail. On Indeed, 3 of 3 Cloudflare boxes cleared with 1 click each, and the pages loaded ([section 4.4][s4.4]). A page that loads doesn't mean the submit will pass, because the score is read at the click. A confirmation page doesn't prove a recruiter sees the application, because a fraud flag or a blocklist acts after intake (below). The app can read the first 2. It can't read the third, except through a later mail.

On Lever, 1 of 6 program submits got an hCaptcha image challenge ([section 15.6][s15.6]). The other 5 got none, and neither did the maintainer's own click on Meesho's form ([X12][x12], [X24][x24] [[E13]][ev13]).

ATS vendors also screen applications. Greenhouse's fraud check reads the device (IP address and browser), the email address and the phone number through a third-party service, IPQS (Fact (vendor) [[44]][r44]). These are the signals its pages name:

- **High risk:** "an IP address linked to a data center rather than a residential location".
- **Weak:** "a mismatch between device time zone and reported location".
- **Verifying identity:** "an email address older than one year".

Greenhouse publishes no count, rate or time window that sets off a flag. Repeated submissions from 1 IP are not among the signals it names. An earlier version of this section said Greenhouse "flags repeated submissions from 1 IP". The vendor's pages don't say that, so the claim is withdrawn.

A flag adds an icon and a report for the recruiter, and a person decides any rejection. Greenhouse keeps each employer's signals inside that employer's account, so 1 employer's flag never reaches another (Fact (vendor) [[44]][r44]).

An employer's blocklist differs from the fraud check. It rejects at intake any application from an email domain, an email address or an IP the employer listed. No page gives a blocklist entry an expiry, or says whether the candidate is told. Ashby launched fraud detection in September 2025 (Fact (vendor)). Both vendors say a person makes the final call.

**What follows for the app (Requirement).** The fraud check rewards a residential IP, a clock that agrees with the candidate's place, and an email address more than 1 year old. A mailbox made fresh for the job search fails the third signal ([section 5.2][s5.2]). Nothing published sets a per-IP limit, so the app learns limits from what each site answers ([section 7.9][s7.9]).

### 5.2 Accounts

Workday needs an account per employer. Each employer's Workday is its own tenant, a separate instance with its own sign-up and its own password rules. The lab's driver created 4 of 4 accounts, at Adobe, Intel, Autodesk and Cisco.

The driver typed through CDP keys and OS keys, read every field back, and all 4 accounts then signed in from fresh profiles ([X10a][x10a], [[E6] section 6.9][ev6-6.9]). The 3 creates that failed in the first run came from the lab's own faults:

- A typer sent `#`, `$`, `%` and `&` as End, Home, Left and Up.
- 1 account already existed.
- A mailbox search missed Workday's `<tenant>@otp.workday.com` sender.

The run teaches the Applier these rules (Requirement proposals for [spec 11][spec11]):

1. The Applier settles a create from Workday's `register` reply and the next page, then from the mailbox. The visible page can show only the sign-in form after a successful create.
2. The mailbox search matches the tenant, never a sender pattern.
3. Workday refuses a second account for a known address with HTTP 200 and `"state":"signIn"`, with no error and no mail (Fact (lab), NVIDIA and BlackRock).
4. The typer's test of all 95 printable characters runs in CI.

**The mailbox (Decision, maintainer).** The candidate makes a fresh mailbox for the job search, which the candidate and the app both read.

Greenhouse's fraud check counts "an email address older than one year" as a sign of a real person ([section 5.1][s5.1]), so a fresh mailbox lacks that 1 signal. The maintainer ruled on 2026-11-04 that the mailbox's age doesn't change the decision ([Q-MAILBOX-AGE][q-mailbox-age], closed). Greenhouse doesn't say how much the signal weighs, and [X36][ev-x36] submitted 63 of 64 forms from the lab's 10-month-old mailbox.

The rest of the decision stands. The app stores every ATS password in the OS keychain and shows it in the app, so the candidate can sign in for an assessment later. The keychain holds only the password, under the tenant's host and the job-search email address. The browser keeps the session cookies itself, in the 1 browser profile. A live cookie spares the app a sign-in, and often an emailed code, on the next form at the same employer. When the cookie expires, the app signs in again with the stored password. One hosted tool made ATS accounts its users couldn't sign in to (Fact (user report), r/cscareerquestions, October 2025 [[E5]][ev5-browseragentsmd5whatre]).

**The account flow (Decision, maintainer, 2026-11-09).** The app meets an account wall only when a form demands an account. Then it acts in this order:

1. **Create first.** The app tries to create an account with the job-search email address and the default password. Most candidates have never applied at most employers, so an account usually doesn't exist yet. If the ATS answers that the account exists, the app signs in instead. Workday answers that with HTTP 200 and `"state":"signIn"` (rule 3 above).
2. **1 default password.** The app generates 1 strong password per install. It uses only characters that most ATSs accept and meets the common minimums, such as Workday's 6 rules: a lower-case letter, an upper-case letter, a letter, a digit, a special character and at least 8 characters ([spec 11][spec11], from the old app's Workday notes). If a site refuses it, the app makes a password that site accepts and stores it as an exception. The keychain holds the default and each exception, and nothing else.
3. **Email verification by the app.** The app reads the code or link from the job-search mailbox and enters it. If a site asks the candidate to set up a phone for 2-factor sign-in, the app hands that step to the candidate with 1 notification. Email verification is far more common than phone setup.
4. **Wrong password.** If the account exists and the stored password fails, the app runs the site's password reset through the mailbox, then stores the new password as an exception.

**Sessions (Decision, maintainer, 2026-11-09).** The app never signs out of an account, which saves time and code. It never signs in ahead of need, only when a page asks, as a person does. A site may end a session on its own. The app then signs in fresh, and it never replays a session that has expired, because reusing a dead session is a sign of a program (Hypothesis).

**Why a sign-in page doesn't prove "no account".** Rule 1 above is the case: Workday created the account and then showed only the sign-in form. So the app learns whether an account exists from the ATS's answer to the create, never from which page shows.

**What the app signs in to.** The candidate's accounts fall into 5 kinds, and each has its own way in:

| Account | How the app signs in | Where the secret lives |
|---|---|---|
| The job-search mailbox | The provider's OAuth, else IMAP with an app password ([section 4.9][s4.9]) | The OAuth token or app password in the keychain |
| ATS accounts, 1 per employer tenant | The flow above | The default password and the exceptions in the keychain |
| Job boards, such as Indeed and Naukri | The candidate signs in once in the app's browser profile | The session cookies in that profile |
| LinkedIn | The candidate signs in once in the same profile | The session cookies, which never leave the device ([section 18][s18]) |
| The LLM provider | An API key, or the provider's own CLI sign-in ([section 10.3][s10.3]) | The key in the keychain, or the CLI's own store |

### 5.3 The app's own path on 9 real forms (X26)

The old app's 0 submits in 8 live runs, 2 of them on captchas, made detection look like the main blocker ([AS6][as6]). [X26][x26] tested that on 9 real job forms, with the maintainer's real details and the path the app would ship (Fact (lab) [[E15]][ev15]):

1. The candidate's installed Chrome, on a profile of its own, its window placed off every display.
2. Each form in a background tab, kept at full speed by 1 CDP command ([section 8.2][s8.2]).
3. The lab's own CDP client, which never sends `Runtime.enable` ([section 7.1][s7.1]), and human-shaped mouse and key input.
4. The resume attached with `DOM.setFileInputFiles`.
5. Claude Code read each form and chose each answer from the maintainer's facts and the resume, as the app's LLM would.

| Result | Forms |
|---|---|
| Submitted, confirmed by the page and a confirmation mail | Rubrik (Greenhouse), Saviynt (Lever), Sarvam (Ashby), NVIDIA (Workday) |
| Stopped on a required fact the profile lacks | Toast (Greenhouse, postal code), Zscaler (Greenhouse, home address), ServiceNow (SmartRecruiters, family members in government jobs), Bosch (SmartRecruiters, PAN number), Freshworks (SmartRecruiters, last RSU grant) |
| Stopped on a captcha or a block | None |

So on these 9 forms detection stopped nothing, and missing facts stopped 5. [AS6][as6] doesn't hold for this sample. The sample has its own bias. The lab chose forms that fit the profile, so the rate at volume is unknown ([section 16][s16]).

- Chrome came in front for about 1 s at each of its 2 launches, and never during a fill.
- Greenhouse mailed Rubrik's applicant an 8-character code. The lab's mailbox reader typed it in.
- Workday took 5 steps, and the lab signed in with the account from [X10a][x10a]. Its "How did you hear" list hides "LinkedIn Jobs" under a category. Only the list's own search finds it.
- The NVIDIA application went in with Work Experience and Education blank, although the resume holds both. [Spec 11 R11.29][R11.29] now requires both sections.

**9 faults in the fill tool, each a guard the Applier needs** [[E15]][ev15]:

1. A click measured mid-scroll typed into the wrong field.
2. Field indexes shifted when a menu added options.
3. Enter on a dropdown's first match picked the wrong country, degree and range.
4. A hidden country list filled every options list.
5. Web components hid every field from a plain query.
6. Autocomplete fields dropped typed values.
7. Lever's resume parse overwrote the email.
8. Workday nests its options in a tree.
9. A password in a command would appear in a log.

**The unattended batch (X36, Fact (lab), 2026-11-03).** [X26][x26]'s driver was Claude Code, which chose answers and fixed the fill tool during the run. X36 tests the app's own loop instead: the model plans every answer before the page opens, and code fills, reads back and submits 1 Greenhouse form at a time, from the home IP ([evidence][ev-x36]). The batch held 64 jobs at 24 employers, and ran from 11:36 to 17:47 UTC in 2 passes:

| Result | Jobs |
|---|---|
| Submitted, each confirmed by the employer's page | 63 |
| Of those, submitted on the first try | 49 of the 63 forms that opened |
| Of those, submitted on a second try, after a runner fix | 14 of 14 |
| Confirmed again by a receipt mail | 58 of 63. YugabyteDB (2) and Twilio (3) sent none |
| Stopped on a question with no true answer | 1: Starburst asks which US state the candidate will work from, for a job in India |
| Stopped on a captcha or a block | 0 |

Greenhouse mailed a security code on 45 of the submits, and the runner read each one from the mailbox and typed it. HackerRank invited the candidate to a voice take-home interview 10 minutes after the submit. 0 captchas in 63 submits from 1 IP in 1 day puts the challenge rate below about 5% at 95% confidence, for Greenhouse at this pace (the rule of 3). That bound says nothing about other ATSs, other IPs or more days.

Every failed try came from a part of the form that Greenhouse's question API doesn't describe. Each stopped before the click, on the form's own validation, the runner's read-back, or the runner's read of the page for empty required fields. So each fault ended as a named stop, never as a wrong submit. These are the faults, each fixed in [`runner/x36.mjs`][ev-x36] and [`runner/fill.mjs`](https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/runner/fill.mjs):

1. Coinbase's work history section, absent from the API, is required on 8 jobs.
2. The US EEO block draws a required ethnicity menu that the API leaves out (Commvault).
3. Consent boxes the API doesn't list are required: a terms box (HighRadius), and a demographic-data box once any demographic answer is filled (Workato, Twilio, Zscaler).
4. A field's maximum length cut a long answer, so the read-back failed (ChargePoint).
5. An API label held 2 spaces where the page draws 1, so the field match failed (BitGo).
6. A multi-select menu keeps "[]" in its id, and the runner stripped it (Coursera). An earlier version of this list said "A checkbox option the plan named was not found on the page, and the next run filled it". The next run filled it because the runner was fixed, not by chance.

So [AS10][as10]'s lesson holds here too: the API's question list is a plan, and only a read of the live page before the click proves the form is complete ([spec 11 R11.29][R11.29]).

**The loop on 4 more ATSs (X42, Fact (lab), 2026-11-04).** The maintainer asked for X36's test on the other ATSs, with 5 real submits each through the aged lab profile ([section 12.6][s12.6]). Only Greenhouse among them has a public question API, so [X42][ev-x42] reads each form from the page: 1 reader for all 4 ATSs, open shadow roots included. The model answers every field in 1 call per page with X36's facts and rules, and code types, reads back and checks for empty required fields. A dry run on a fresh profile stored each plan, the agent read every answer, and the real run typed the stored plan on the aged profile.

| ATS | Real submits | Dry runs clean | What stopped the rest |
|---|---|---|---|
| Lever | 5 of 5, each on its confirmation page. 4 receipt mails, and Acceldata sent none | 7 of 8 jobs | Keyloop requires "Please confirm type of right to work document", a fact the profile lacks |
| Ashby | 5 of 5, each on its confirmation page. 3 receipt mails by 15:08 UTC | 8 of 8 jobs | 5 tries came back from Ashby's own check at the click, 4 for a resume the runner had skipped and 1 for a field the reader missed. None was sent |
| SmartRecruiters | 0 | 3 of 6 jobs, in a second session | The reader had dropped the real Resume box, so Next never left page 1. Once that was fixed, SmartRecruiters challenged the IP: "Verification Required", a slider, and "Automated (bot) activity on your network" |
| Workday | 2, Intel and Citi, each on Workday's completed-application page | 2 of 8 jobs | 23 reader faults across both sessions. The last 6 dry runs ran out of model quota, so they say nothing about Workday |

0 visible captchas appeared in 16 Submit clicks on Lever, Ashby and Workday, Lever's hCaptcha included. The aged profile and these 10 submits can't say whether a fresh profile would draw one, because [X24][x24]'s 1 Lever challenge came in 6 fresh-profile submits.

The dry runs found 54 faults in the page reader and the filler, 45 of them on SmartRecruiters and Workday, each listed with its fix in [the evidence][ev-x42]. 4 of them are new kinds, and each is a guard the Applier needs:

1. **Ids that change on reload.** Workday and SmartRecruiters number field ids per page load, so a plan keyed by id typed Accenture's dates into the Freelance block after a reload. A field is keyed by its section and label instead ([AS46][as46]).
2. **Fields that appear late.** SmartRecruiters drew a required "Title" only after the resume upload, and its resume parse cleared the typed city. The page is read again after each fill, and every planned field is read once more after a pause ([AS47][as47]).
3. **A label that is the current choice.** Each Workday yes-or-no menu labels itself with its value, such as "No Required". The model then planned answers to questions it couldn't see, one of them whether the candidate is a government official working with Intel. That plan was deleted before any page 3 was submitted.
4. **A check only the click runs.** A dry run never clicks Submit, so it can't see the ATS's own check at the click. All 5 of Ashby's refusals came from that check. Each refusal was a named stop, never a wrong submit, and each settled as `not_sent` ([section 5.7][s5.7]).

**SmartRecruiters' challenge (Fact (lab), 2026-11-04, 20:23 UTC).** Every SmartRecruiters form from the home IP drew "Verification Required" and "Slide right to secure your access", with "We detected unusual activity from your device or network". The page listed "Automated (bot) activity on your network" with the IP. It hit the aged profile's real runs and fresh dry profiles at the same minute, so the trigger was the IP's volume and pattern, not a profile. Before it, the lab had loaded about 63 forms from that IP in 6.5 hours, up to 13 an hour, often 2 or 3 at once. So the app's pace limit per ATS ([section 7.9][s7.9]) has a measured case: SmartRecruiters reacts at a volume Greenhouse took without a challenge ([X42 section 4][ev-x42]).

**The agent in the loop (X43, Fact (lab), 2026-11-04 to 05).** [X43][ev-x43] drove the aged profile 1 action at a time: a screenshot and a numbered list of drawn controls, then 1 human-shaped click, typed string, key, upload or paste, with every value read back before Submit. It sent 3 Workday forms (PayPal, Target, Adobe) and 5 SmartRecruiters forms (Experian, ServiceNow, Bosch, Continental, Freshworks), each settled on the ATS's own confirmation page. 6 receipt mails had arrived within an hour. The screenshot read what the DOM didn't hold: SmartRecruiters' menu options have no readable text. SmartRecruiters drew no challenge 3 hours after its last one, at about 1 form every 10 minutes, 1 at a time. The agent made every choice, so this proves the forms can be done, not that the unattended loop can do them alone. It does show that a model reading screenshots can fill the forms the page reader failed on ([section 5.5][s5.5]).

**3 more false answers, caught in dry runs.** At Citi, 3 Workday menus took the first question's label, so the plan answered Yes to "relatives working at Citi", "relative of a Senior Government Official" and "referral of a Senior Commercial Person". Each true answer is No. A saved Intel draft held "Citizen (Afghanistan)" beside "Citizen (India)", and its disability box held both Yes and No. None was sent. The runner now refuses a model answer to a field that shows no question, reads each multi-select choice on its own, and stops a real run on any answer no dry run planned. These are reader faults, and they strengthen [AS45][as45]: the form's own label is a fact the app must check before the model answers.

**A false answer reached a stored plan.** ClickHouse asks "Will you now or in the future require visa sponsorship from ClickHouse for your right to work in Canada?" The model answered No, and the true answer is Yes. The agent's review printed each label cut at 70 characters, which hid "in Canada". Ashby refused that try for the missing resume, and a full-label review then fixed the plan before the submit that went through. So neither the model nor a hand review is a fact gate for form answers ([AS45][as45]).

**Where the questions can be read before the page (Fact (lab), 2026-11-04).** Lever's apply page is server-rendered, so 1 HTTP request returns every question in its HTML. Ashby's own page fetches the whole form from an unauthenticated GraphQL call, `ApiJobPosting`, with each field's type and `isRequired`. SmartRecruiters' configuration endpoint answers "401 Authentication data missing". Workday shows its questions only after a sign-in. So option W1 of [section 5.5][s5.5], a plan made before the page opens, can read the questions on Greenhouse, Lever and Ashby.

### 5.4 Missing facts decide more than detection

[X26][x26]'s 5 stops raised a question the old app never asked: how often does a form require a fact a resume doesn't hold ([AS7][as7])? [X29][x29] read the required questions of 300 engineering jobs in India on 18 Greenhouse ATS boards through Greenhouse's public API (Fact (lab) [[E15]][ev15-x26ownpathsubmitsmdx29]):

| Required fact | Jobs that require it, of 300 |
|---|---|
| Family members' jobs, at the company or in government | 83 |
| A home address or postal code | 58 |
| Existing employment agreements | 17 |
| An NDA signed by typed name | 12 |
| At least 1 question of these kinds | 170, on 9 of 18 ATS boards |

170 of 300 is more than half, so [X29][x29] overturns [AS7][as7]. An ATS board asks such a question on nearly all of its jobs or on none. So the cost falls on whole employers, not on random jobs.

**The rerun with the maintainer's new facts (X29b, Fact (lab), 2026-11-03).** On 2026-11-03 the maintainer gave a home address, the PAN, a typed signature, existing employment agreements, a notice period, and current and expected pay. They are stored outside git, in the lab's own facts file. X29b read the same 18 ATS boards live, found 321 India engineering jobs on 17 ATS boards, and sorted every required question again with a wider set of kinds. The runner is `runner/py/x29b.py`, and the raw output is `~/.findsyoujobs-lab/out/x29/greenhouse-2026-11-03.json`.

| Jobs, of 321 | What they still need |
|---|---|
| 112 | Nothing the profile lacks. The remaining questions come from the resume, the facts file, or an answer the model writes, such as "Current company" or "Why us?" |
| 200 | Whether a relative works at the employer or for a government, or whether the candidate took part in government procurement. Okta, Zscaler, Databricks, Coinbase and Airbnb ask it on almost every job |
| 9 | Only a PIN code. The given address has no PIN |

So the 7 new facts move 112 of 321 jobs to fully answerable. 2 more facts unblock the rest, and only the candidate holds them: relatives and government ties, and the PIN code. The maintainer gave both on 2026-11-03: no relative at any employer or in any government, no government work, and the PIN. Each answer is asked once and kept. X29b sorts by keywords, so its counts are approximate, and it covers Greenhouse only.

In [X26][x26], 5 of the 9 real forms stopped before the submit, each on 1 such fact:

| Employer | ATS | The fact the form required |
|---|---|---|
| Toast | Greenhouse | A postal code |
| Zscaler | Greenhouse | A home address |
| ServiceNow | SmartRecruiters | Whether an immediate family member worked for any government in the last 5 years |
| Bosch | SmartRecruiters | The PAN number (India's tax ID), any other offer in hand, and contacts at Bosch |
| Freshworks | SmartRecruiters | The last RSU grant |

So a short list of facts decides whether autopilot finishes most forms (Hypothesis for [spec 11][spec11]). The app never guesses an employer-checked fact, one an employer can check, such as a degree or a work authorization ([`VALUES.md` item 6][values-items]). If a required fact is unknown, the form does not wait: it gets the nearest true answer the facts support, such as "Not known", and the question joins the "Questions to answer" list for later forms (rule 1 below, [section 2][s2], [spec 11 R11.5][R11.5]). [Section 18][s18] decides the list ([Q-FACTS][q-facts]).

**Incremental collection (Decision, maintainer, 2026-11-09).** The store fills as forms ask, not up front. v0.1's onboarding stays lean: it reads the resume, and every new question then goes to the 1 list, once, for the whole workspace. A questionnaire per country at onboarding comes in v0.2. The other ways to collect facts were a full profile up front, a chat, and an imported profile. Each asks the candidate for facts that no form may ever need.

**How far the model may reason, per answer (Decision, maintainer, 2026-11-09).** Each stored fact and answer has 1 setting, and Direct is the default:

| Setting | What the model may do | Example |
|---|---|---|
| Direct | Use the stored value, or convert its unit or format | Yearly pay of 24,00,000 becomes 2,00,000 a month |
| Deduce | Reason from the store and the resume when no stored value fits | "Years with Kafka" counted from the resume's dates |

Free text, such as "Why this company?", is always written from the posting and the resume. A soft bar keeps the candidate eligible ([section 2][s2]).

**"Unknown", "not applicable" and "decline to answer" stay apart (Requirement).** 3 different empty answers mean 3 different things. "Unknown" sends the question to the list. "Not applicable" answers it, such as a notice period for a candidate between jobs. "Decline to answer" picks the form's own decline option. 1 empty value would lose the difference.

**Sensitive questions.** These are the questions a candidate may not want answered: race or ethnicity, gender, sexual orientation, disability, veteran status, date of birth, health, a criminal record, and a government ID such as the PAN. The app fills every one ([section 18][s18]). It uses the candidate's stored answer if one exists, else the form's decline option. Identification documents, such as the PAN card, go only to an employer that passes [Q-PAN-TRUST][q-pan-trust].

**Facts learned at a take-over (Decision, maintainer).** If the candidate takes over a stopped form and enters the fact by hand, the app asks whether to save that value to the preferences for later forms, and saves it only on a yes. The preferences show only the facts that apply to this candidate: those of the candidate's country, and those a form has really asked. An Australian applying on Seek never sees a PAN field.

**Answer memory (Decision, maintainer, 2026-11-04, [Q-ANSWER-MEMORY][q-answer-memory]).** The app keeps every question it has seen and every answer it gave, per workspace ([section 13.3][s13.3]). 2 workspaces may meet the same question and give different answers, so no answer crosses from 1 workspace to another. v0.1 has 2 layers:

| Layer | What it holds | Where it comes from |
|---|---|---|
| Facts | Values an employer can check: name, contact details, address, work authorization, degrees, employers, dates, pay, relatives and government ties. The same on every form of the workspace | The candidate at onboarding, and each new fact a form asks once |
| Learned answers | Every other answer: how the candidate heard of the job, preferred location, years with a skill, "Why us?" text. Each row keeps the ATS, the employer, the normalized label, the option list, the answer, its source (code, model or candidate) and the time | The plan for each form ([section 5.5][s5.5]), and every answer the candidate edits at review or take-over |

The lookup order for 1 question is: a learned answer from the same employer, then a learned answer to the same normalized label, then a fact the label maps to, then the model. Each answer the model writes joins the learned layer, so the same question costs 1 model call per workspace. The candidate sees and edits every row in 1 table per workspace, and an edit applies to the next form.

A third layer, a country pack, is not in v0.1. A pack would ship with the app and hold the facts and question kinds of 1 country, such as India's PAN and pay in LPA. A later version decides whether packs come from this project or from v0.3's shared appliers.

[X36][ev-x36]'s first 50 plans show how far each layer reaches (Fact (lab), 2026-11-03, recounted on 2026-11-04 from `~/.findsyoujobs-lab/out/x36/plans-v1/`). All 64 final plans give 688 questions, 284 labels, and 19 labels shared by 2 or more employers that cover 218 questions, about 32%. The first 50 hold 538 questions beyond name, email, phone and resume, with 243 distinct labels once the employer's name is removed. 132 labels appear once. 19 labels appear at 2 or more employers and cover 168 of the 538 questions, such as "LinkedIn profile" (41 questions at 20 employers) and "How did you hear about this job" (11 at 5). So exact labels at other employers answer about 31% of the questions, and the employer's own earlier forms answer more, because 1 employer asks the same set on each job. In v0.1, the rest need a label mapped to a fact, or the model.

The candidate asked how many employers want their most personal facts. [X29][x29] counted these by employer. 0 of 18 Greenhouse ATS boards ask for a government ID such as the PAN, 3 ask for a home address or postal code, and 4 ask about family members' jobs (Fact (lab) [[E15]][ev15-x26ownpathsubmitsmdx29]).

On Lever, [X42][ev-x42] stopped 1 of 8 forms on such a fact: Keyloop requires "Please confirm type of right to work document", and the profile names citizenship but no document. The fact the profile lacks moves with the ATS and the employer, so the question list grows with every new ATS.

In [X26][x26], 1 of 9 real forms asked for the PAN: Bosch, on SmartRecruiters. The [X29][x29] sample is global tech employers on Greenhouse. Indian employers on other ATSs may ask more often, and nobody has measured that rate, so the app counts each ask live ([section 18][s18]).

**Signatures (Decision, maintainer).** Some forms make the candidate sign. In [X26][x26], Rubrik's Greenhouse form signs an NDA by typed name. ServiceNow's SmartRecruiters form attests by e-signature that every answer is true, and Lever's disability form takes a name and a date.

In [X29][x29], 12 of 300 Greenhouse jobs require an NDA signed by typed name. The app signs each of these in the candidate's name, and keeps a copy of each signed form with the application.

**Rules for the fill, set by the maintainer on 2026-11-24 (Decision, maintainer).** Each rule comes from a cause of unsent forms in [the submit methods doc, section 10][sm-10]:

1. **No form stops on a missing fact.** A pay question gets the stored pay: last or current CTC is 20 LPA, expected CTC is 40 LPA, and RSUs are none. A question with no stored fact gets the nearest true answer the facts support. Freshworks stopped on "last CTC" and "last RSU" although the lab's facts file has held both pay figures since 2026-11-03. The file now names RSUs and says which label means which fact.
2. **A question with no right answer gets the easiest option.** "How did you hear about us" is the example: the fill picks the first option that needs no detail and moves on. It cost Workday runs 5 or more rounds each.
3. **A closed job is not a failure.** The queue replaces it with the same role at the same employer, or a similar role at a similar employer on the same ATS, and applies there.
4. **Nothing of the app's own stands between a filled form and its Submit.** The lab runner's check that blocked every click on a button labelled like Submit or Apply blocked Greenhouse's "Apply" button, which only opens the form, on Rubrik and Deliveroo. The check goes. The test of a fill is the employer's receipt mail.
5. **The app answers a visible challenge itself first.** It clicks the checkbox or drags the slider as a person does. It asks the candidate only after its own try fails. The README's captcha row records it ([section 18.2][s18.2]).

### 5.5 Ways to fill the form

| Way | What it is | Measured | Open |
|---|---|---|---|
| F1. The app's own client in a Chrome off screen | [AR1][ar1] with background tabs ([section 12][s12]) | 4 real submits on 4 ATS families, the screen left free ([X26][x26]) | The rate at volume |
| F2. A ready-made agent in the candidate's Chrome | Claude in Chrome ([AR12][ar12]) | 5 real submits on 3 families. The lab attached the resume, because the extension can't read a local file. The agent took the screen ([X12][x12] [[E10]][ev10]) | Another company's agent decides each submit |
| F3. An outside LLM through BrowserOS's tools | BrowserOS's MCP server ([section 8.3][s8.3]) | 2 real submits ([X12][x12], [X24][x24]) | Another company's product on the path of every submit |
| F4. The ATS's public questions, then F1 | Greenhouse's Job Board API lists every question with its options before the form opens. Lever's apply page is server-rendered, so 1 HTTP request returns every question in its HTML. Ashby's own page fetches the whole form from an unauthenticated GraphQL call, `ApiJobPosting`, with each field's type and `isRequired` ([X42][ev-x42]) | 300 Greenhouse forms read ([X29][x29]). Lever's and Ashby's lists read for X42's forms | SmartRecruiters' configuration endpoint answers "401 Authentication data missing", and Workday shows its questions only after a sign-in. An earlier version of this row said "Lever, Ashby and Workday have no such public list", which was wrong for Lever and Ashby |
| F5. A recipe saved per form and replayed | Shared appliers ([section 18][s18]) | Not run | v0.3 |

Every way in this table sees the form through the DOM. [Section 5.8][s5.8] lists the other ways to see a form, name a target and decide each step, from 23 outside agents and tools. It also lists 8 more choices a fill makes, such as the ATS's own resume parse and who presses Submit.

**Code first, then the model (Requirement, [spec 11 R11.7][R11.7]).** Each page runs the code pass first: fixed handlers per field type and per known label. The code passes the fields it declines to the model, in 1 call per page. On the old app's 140 captured forms, code alone filled 135 at $0.

A vision model filled 137 at $0.48 a form, and the 2 together beat either [[E25]][ev25-roadmapmd64phase3model].

"Code first, then the model" is the deterministic part: fixed handlers per field type and per known label, at $0, with the model taking every field the code declines.

**When the model answers (Open).** The model can answer a form's questions at 6 moments. On 2026-11-09 the maintainer leaned toward W2, each page before typing, and made no Decision. These are the options, each with what was measured for it and against it:

| Option | What happens | For it | Against it |
|---|---|---|---|
| W1. The whole form before any page opens | 1 call answers every question from the ATS's published list, then code types | [X36][ev-x36] sent 63 of 64 Greenhouse forms this way. Greenhouse's API, Lever's HTML and Ashby's GraphQL call publish the whole list (F4 above), so on those 3 ATSs W1 and W2 are the same thing | Workday shows its questions only after a sign-in, and later pages depend on earlier answers. SmartRecruiters' list needs a partner token |
| W2. Each page before typing on it | The app reads the page as drawn, answers all its fields in 1 call with the form's earlier answers in context, stores them, then types and reads back | [X42][ev-x42] sent 12 real forms on Lever, Ashby and Workday this way. A slow model or a quota cap can't stall a half-filled page. A crash replays the stored answers. The read-back compares each field with a value fixed in advance. The page stays open only for the typing | A field that appears after an earlier answer needs a second read. SmartRecruiters drew a required "Title" only after the resume upload, and Lever's resume parse overwrote the typed email ([X26][x26], [AS47][as47]) |
| W3. 1 call per section of a page | As W2, per section | Smaller calls | No gain measured over W2, which already holds every section |
| W4. 1 call per step, after seeing the last step's result | The model sees the page, does 1 action, and sees the result | [X43][ev-x43] sent 8 forms the DOM reader failed on. [X44][ev-x44] and [X52][ev-x52] use it for every view, and every real submit since 2026-11-05 came this way | Often 50 or more calls on Workday. X44's P4 hit its 45-round cap on all 3 Workday and SmartRecruiters forms |
| W5. 1 call per field | The model sees 1 field at a time | The smallest prompt | Loses the rest of the form, so related answers can disagree. 1 call per field |
| W6. The employer's last plan, reused | A recording of 1 application replays on the next at that employer | 0 model calls on a match | [X45][ev-x45] matched 1 of 30 steps. Questions change between applications at 1 employer |

**Lean.** W2 45%, W4 25%, W1 15%, W6 10%, W3 5%, W5 0%.

Typing stays at the human-shaped pace under every option ([section 7.1][s7.1]).

**Which controls the app acts on (Open).** On 2026-11-09 the maintainer leaned toward letting the screenshot decide which controls exist, so the app acts only on a control drawn on screen. That is P3 of [section 5.8][s5.8], X43's way. [X50b][ev-x50b] found 2 facts that bear on it. A check of each field's drawn box missed Oracle's and Workday's honeypots, because a drawn `div` covers each one's point. A check of the field's name and label caught both. So the options are:

- Act only on controls drawn on screen, by the drawn box: misses 2 of the 5 live honeypot kinds.
- Act only on controls drawn on screen, by the drawn box and by the honeypot names and labels the old app listed: caught all 5 kinds in X50b.
- Act only on what the screen shows, with no DOM at all, as P4 and P7 do: a screen view never sees a honeypot, and can't read a value back.
- Act on every field the DOM lists, as P1 does: lists every honeypot, so it needs a name and label check.

**Lean.** The drawn box with names and labels 50%, every DOM field with a name and label check 25%, the screen alone 15%, the drawn box alone 10%.

**A captcha on a form (Open, [spec 11 R11.20][R11.20]).** 4 options exist, and they combine:

| Option | What was measured | Cost |
|---|---|---|
| Avoid it: trusted input, no automation flags, a clean browser and an aged profile | 0 captchas in 63 Greenhouse submits ([X36][ev-x36]) and 16 Submit clicks on Lever, Ashby and Workday ([X42][ev-x42]). 1 hCaptcha in 6 fresh-profile Lever submits ([X24][x24]). SmartRecruiters put a slider on every form after about 63 loads from 1 IP in 6.5 hours | $0 |
| Click it, as a person does | 6 of 6 Cloudflare boxes cleared with 1 click ([section 4.4][s4.4]). The click on Cloudflare's box is a Decision ([section 18][s18]) | $0 |
| A solver service on the candidate's own key | Not run. The lab solves no captcha by program | About $0.10 to $10 per 1,000, and $5 to $10 for reCAPTCHA v3 and Turnstile [[59]][r59] |
| The candidate solves it after 1 notification | Not run | The candidate's minutes |

**Lean.** For a challenge that avoiding and clicking don't clear, a solver service 60% and the candidate 40%.

### 5.6 The documents

**The need ([N3][n3]).** The candidate needs a tailored resume and a cover letter per job, holding only the candidate's own facts. The app picks and orders those facts for the posting: if the posting leads with Kafka, Kafka leads ([`VALUES.md` item 4][values-items]).

- **The fact gate (Requirement).** The fact gate is a check written as ordinary code, with no model call. It lists every number, employer, title and tool in a tailored document, and blocks the document if any of them is missing from the master resume or the candidate's stored facts. No second model checks a document for invented facts (Decision, maintainer). The check runs in code, as career-ops's does ([Q-PROMPTS][q-prompts], [section 18][s18]). The check works in every language the app writes. career-ops recognizes count claims, such as "45 staff", only in English, German and French, and only warns in Spanish, Dutch, Turkish and Portuguese (Fact [[E32]][ev32-careeropsmd]).
- **Cost.** The old app's tailor cost $0.55 to $0.91 a resume across 2 output formats on Claude Opus 4.8 through the `claude` CLI. The flat format's median was $0.78 over 5 jobs (Fact [[E23]][ev23]). The CLI wrapper adds 2 to 3 times the app's own prompt to every call [[E1]][ev1], so a direct call costs less ([section 9][s9]).
- **Every document reaches the employer.** The app attaches or pastes every cover letter it writes ([spec 11 R11.11][R11.11]).
- **The candidate decides on tailored resumes and cover letters (Decision, maintainer, 2026-11-09 and 2026-11-14).** 1 setting turns tailored resumes on or off, and another turns cover letters on or off. With tailoring off, the app sends the master resume. The app doesn't judge, job by job, whether either document helps, at least until v0.2 ships.
- **Simple checks in v0.1 (Decision, maintainer, 2026-11-09).** v0.1 runs the fact gate in code and nothing heavier, so the core of the app ships first. The gate checks that each number, employer and tool appears in the source. It can't check how they combine. From "Python at Company A" and "managed 5 people at Company B", a tailor could write "managed a 5-person Python team at Company A", and every word would pass. The pilot logs such cases, and v0.2 adds the checks its data calls for. How the tailor picks and words the facts is the tailoring prompt's job ([spec 7][spec07]).
- **A regenerated document keeps to the facts (Requirement, maintainer, 2026-11-18).** When a document fails a gate, the app regenerates it with each failure named. The retry is held to the same sources: the master resume and the stored facts, each used only as its Direct or Deduce setting allows ([section 5.4][s5.4]). The fact gate checks the retry again, so a retry can't add an invented fact.
- **A master resume from nothing (Requirement, maintainer, 2026-11-24, version not set).** Not every candidate starts with a resume, so the app also starts from zero. It helps the candidate write CAR cards, 1 per piece of work: the Context, the Action the candidate took, and the Result with its impact and numbers. Writing 1 card at a time jogs the candidate's memory. The cards become the master resume, and the stored facts that the fact gate checks against. The maintainer named Piedentity as a product that works this way for resumes today. Its site, read from screenshots on 2026-11-25, confirms it: a journal entry with its numbers becomes a resume bullet tagged with the entry's date. Piedentity runs a 2B to 12B model on the user's Mac, and its browser extension autofills forms while the user presses Submit ([Piedentity notes][piedentity]).
- **The exact files sent stay with the application (Requirement).** Each application keeps the resume and cover letter files it sent. Once the card reaches Applied, its buttons open those files to view, and a later edit to the master resume never changes them.

**The app's own tells.** A tell is a mark that shows a tool made something. Recruiters spot them, so the app removes each one (Decision, maintainer: no tool name in any file name, metadata, title or answer):

| Tell | Measured | Fix |
|---|---|---|
| A PDF's `/Creator` says `HeadlessChrome/155.0.0.0` | Fact (lab) | Print with a window, or rewrite the metadata |
| `/Producer` says `Skia/PDF m155` | Fact (lab) | A neutral producer |
| `/Title` is the page title or URL | Fact (lab) | "<Name> resume" |
| Attachments named after the tool | Recruiters on Reddit spot "AiApply" in a browser tab name [[E5]][ev5-browseragentsmd5whatre] | "<First> <Last> Resume.pdf" |
| A cover letter that runs off the page | Same thread | A layout test that fails on overflow |
| Answers copied from the posting | r/recruiting [[E5]][ev5-browseragentsmd5whatre] | A check against the posting's text |

### 5.7 Settle every submit by reading

A submit is irreversible. The old app recorded some sends from a guess, and sent some LinkedIn messages twice [[E1]][ev1]. LangHire, another tool, marked jobs "applied" when the submit failed (its issue 89 [[E5]][ev5-browseragentsmd8the8au]).

**The rule (Requirement).** Each irreversible action names its point of no return and the read that proves it. For a submit, the point of no return is the click. The proof is the confirmation page, else the employer's status page, else the receipt mail ([spec 11 R11.16][R11.16]).

If a failure comes after the click, the app settles it by reading, up to 3 times. The outcome is `sent`, `not_sent` or `unconfirmed`, and Retry never sends twice. The rule covers every irreversible action beyond the submit: a referral invite, a message, an account sign-up, an email code entered and an e-signature.

Each action has 1 intent row with a fixed key, and each try is an attempt row under it. If a crash left an attempt open, the app settles it by reading before any new attempt starts, so a restart can't send twice.

**Why an unclear submit matters.** If the confirmation page shows, the app records `sent` and does nothing more. The risk is the other case. The click went through, the reply was lost, and no page or mail has proved it yet. If the app retries then, the employer gets 2 applications. 2 lab cases show the page can hide what a click did: an invite landed after the driver died 300 ms past the click ([section 6.4][s6.4]), and Workday created an account behind a page that showed only the sign-in form ([section 5.2][s5.2]).

**Resubmit only on proof of failure (Decision, maintainer, 2026-11-09).** In v0.1, the app submits a form again only if it read proof that the first try failed, such as the form's own error or a `not_sent` settle. On `unconfirmed`, it asks the candidate. A later version adds 2 reads before any retry, so auto-apply never has to ask: the application list in the ATS account, and the receipt mail.

**Retries (Decision, maintainer, 2026-11-09).** A failed step first gets its planned fix, such as a fresh read of the page. Only if that fails does the app retry the step, at most twice. The app never repeats a click on a page that hasn't answered. A program clicks where it means to, so a second click only risks a second submit or a page reload.

**What each proof looked like in the lab (Fact (lab), [X52][ev-x52] and [X63][ev-x63], 2026-11-20).** Each case below misled a lab runner once. Each is now a check with a test on the recorded case, in the [learnings crate][ev-learn]:

- **The confirmation URL has no fixed spelling.** Lever ends in `/thanks`, Rubrik's Greenhouse page in `/thank-you`, and Okta's in `/thankyou/` on okta.com. The check matches whole path segments, so a `/thanksgiving-2026/` page doesn't count.
- **Ashby's wording changes per employer.** 3 text patterns missed Ashby confirmations. Ashby's own "Success" box, with the Submit button gone, holds for every employer.
- **Lever's already-received page means an earlier application.** It is a duplicate, never a new submit.
- **Only a receipt subject proves a submit.** A Meetup invitation from Acceldata once counted as the mail proof. The subject must name the application.
- **Read the job's own tab.** A runner once read an unsent Cisco form while settling Mastercard, and once read an expired tab an earlier row had left. Each run now starts with no leftover tabs.
- **The agent's own report is not proof.** browser-use called Lever's /thanks page "Could not confirm", and at ServiceNow it reported a Submit that never went out.

The app keeps every submitted form as a screenshot with its exact answers. It does so because "AI applies as me without me seeing what happened" scares users (Fact (user report), r/jobs, April 2026 [[E5]][ev5-browseragentsmd5whatre]).

### 5.8 How other agents see a form and act on it

[X42][ev-x42] read every form only through a page reader built for HTML, and the lab tried screenshots only when the maintainer asked for every way that works ([X43][ev-x43]). The cause was in this document. [Section 5.5][s5.5] listed ways to fill as products and channels, and never listed the ways a program can see a form or act on it. This section lists those ways, from a survey of 23 outside agents and tools and 1 benchmark on 2026-11-05 ([[E42]][ev42]).

**3 questions split every agent.** The first is how the model sees the page. The second is how an action names its target. The third is who decides each step.

**Seeing.** These are the ways an agent sees a page:

| Way | What the model gets | Who uses it | What it reaches | What it misses |
|---|---|---|---|---|
| P1. DOM text | The page's elements as text, pruned | [X42][ev-x42]'s reader, the old app's code pass. Comet says it uses the raw DOM beside the accessibility tree (Fact (vendor) [[78]][r78]) | Exact values, so a read-back can compare strings | SmartRecruiters' menu options, which have no text in the DOM ([X43][ev-x43]). Comet says it can't reach a cross-origin iframe [[78]][r78] |
| P2. The accessibility tree, with refs | Each control's role, name and state, with a short ref such as `e5` | Playwright MCP [[84]][r84], agent-browser, Claude in Chrome's `read_page` [[83]][r83], Stagehand, which merges every frame's tree [[85]][r85], Comet [[78]][r78] | Labels and states in few tokens. Playwright's docs rate a snapshot "Low" in tokens and a screenshot "High" [[84]][r84] | A control with no accessible name. A ref goes stale when the page changes, and Playwright MCP then fails with "Ref ... not found" [[84]][r84] |
| P3. A screenshot with numbered marks | The page as drawn, with a number on each control the code found | browser-use, which draws a coloured box with an index on each control (Hypothesis, from a search summary [[E42]][ev42]), OmniParser, which detects the boxes from pixels alone [[94]][r94], [X43][ev-x43], and the old app's vision loop | What a person sees, such as SmartRecruiters' options. The model picks a number, not a pixel | Only controls the code found get a number. Image tokens cost more |
| P4. Pixels only | A screenshot in, x and y out | OpenAI's Computer-Using Agent [[91]][r91], Gemini Computer Use [[92]][r92], Magnitude, Midscene [[90]][r90] | Canvas, icon-only buttons and cross-origin iframes [[90]][r90] | FormFactory's 6 models clicked a dropdown, checkbox, radio or date field correctly 0.0% of the time, 5 of 6 models on every such field (Fact [[93]][r93]) |
| P5. Code the model writes | The output of a script the model wrote against the page | Hermes Agent's `browser_exec`, with `js()`, `fill_input()`, `click_at_xy()` and raw CDP [[82]][r82]. browser-harness, where the agent writes each missing helper [[88]][r88] | 40 fields in 1 call, and helpers kept for the next site | Any CDP call the model chooses, including those that show automation ([section 7.1][s7.1]) |
| P6. Several, chosen per step | Any of the above | Claude in Chrome: tree, page text, screenshots and `find`, a nested model call [[83]][r83]. ChatGPT agent: a text browser and a visual browser. Hermes: a screenshot only when the model can see images [[82]][r82] | Each field gets the cheapest view that works | The model must know when its view is wrong |
| P7. Only what a person sees | A capture of the Chrome window as macOS draws it, address bar, open menus and the file dialog included. No DOM, no tree, no value read from the page. It acts with the real cursor and keyboard, and pastes long text with Cmd+V | The maintainer's proposal of 2026-11-14, built in [X52][ev-x52] | A native menu's open list, which a page screenshot misses ([X51][ev-x51]) | It can't read a value back, it never sees a honeypot, and it takes the candidate's screen and mouse while it runs |

**Lean.** P2 30%, P6 25%, P3 15%, P1 10%, P7 10%, P4 5%, P5 5%.

[X42][ev-x42] used only P1, and [X43][ev-x43] used P3 with a numbered list. An earlier version of this paragraph said "No lab run has used P2, P4, P5 or P6 on a form". [X44][ev-x44] has since run all 6 views on the same forms. It ran them as dry runs, and then each view submitted at least 1 real form ([X44's real submits][ev-x44real]). Its results are at the end of this section.

**Honeypots.** A honeypot is a field a person can't see, which only a program fills, so a filled honeypot marks the sender as a bot. [X50][ev-x50] opened 33 forms on Greenhouse, Lever, Ashby and SmartRecruiters and found 0 honeypots among 726 fields. Those are the 4 families where the old app also found none. [X50b][ev-x50b] opened live forms on 12 more families and found the old app's honeypots live on 5 of them:

- BambooHR: `nickname_hpcsaf` on 3 of 3 forms.
- Breezy: `hp_7f2b` on 5 of 5.
- JazzHR: `resumator-resumetext-value` and `resumator-xml-value` on 3 of 3.
- Oracle's email gate: `honey-pot` on 5 of 5, plus 2 more Oracle-hosted links in the Taleo list.
- Workday's create-account page: `website`, tagged `beecatcher`, on 3 of 5 pages.

Workable, Recruitee, Teamtailor, Jobvite and iCIMS showed none on 25 forms. X50b also found that a check of each field's drawn box misses 2 of them. Its rule called Oracle's and Workday's fields stand-ins, because a drawn `div` covers each field's point (Fact, on these forms). A view that lists every DOM field lists each honeypot. A view of the screen alone never sees one.

**Why pixels alone fail on forms.** FormFactory, a benchmark of web forms, tested GPT-4o, Gemini 2.5 Pro, Claude 3.7 Sonnet, Qwen-VL-Max, Grok 3 and Doubao-Vision-Pro on 25 forms, from screenshots only. Click accuracy stayed at or below 4.6% on text fields, and the paper calls the models' click scores "generally below 10%" (Fact [[93]][r93]). The same models wrote the right values 52.6% to 99.7% of the time, so the gap is in placing a value, not in knowing it. The lab measured the same gap on its own pages. In [X46][ev-x46], with the accessibility tree, Sonnet, gemma4 and qwen3.6 each found 64 of 64 fields. With a screenshot alone Sonnet found 80.2%, qwen3.6 71.9% and gemma4 31.3%. In [X51][ev-x51], a screenshot-only run couldn't fill a native `<select>`, because macOS draws its open menu outside the page, where a page screenshot never reaches.

**Naming the target.** An action names its target in 1 of 6 ways:

| Way | Who uses it | What breaks it |
|---|---|---|
| N1. A CSS or XPath selector | Stagehand returns an XPath per action [[85]][r85]. Hermes's `fill_input(selector, text)` [[82]][r82]. Skyvern tries a selector first and falls back to a model [[86]][r86] | A changed page. Workday's and SmartRecruiters' ids change on every load ([X42][ev-x42]) |
| N2. A ref from the last snapshot | Playwright MCP, agent-browser, Claude in Chrome's `ref_1` [[83]][r83] [[84]][r84] | Any change to the page after the snapshot |
| N3. An index in a numbered list | browser-use, [X43][ev-x43] | An open menu adds its options to the list. In X43 a typed answer landed in the wrong field twice this way |
| N4. x and y coordinates | The pixel agents [[91]][r91] [[92]][r92], and X43's human-shaped clicks at a box's centre | A scroll or a late layout shift |
| N5. A sentence the code resolves | Stagehand's `act("click submit")` [[85]][r85], Claude in Chrome's `find` [[83]][r83] | A second model call per action. Stagehand's docs say "Multi-step instructions are unreliable" [[85]][r85] |
| N6. No target: the browser or the page fills the form | Chrome's enhanced autofill reads a form with a model and fills saved data [[96]][r96]. CDP's experimental `Autofill.trigger` fills a form from 1 anchor field, with an address or a card only [[97]][r97]. WebMCP lets a page declare a form as a tool for agents, and the survey found no ATS that does [[98]][r98] | Only the fields Chrome knows, or only pages that opt in |

**Lean.** N2 35%, N1 20%, N3 15%, N4 15%, N5 10%, N6 5%.

An earlier version of this section said "The value then reaches the field in 1 of 3 ways". The table "How a value enters a field" below lists 13. An earlier row of [section 7.6][s7.6] says Claude in Chrome "can't attach a local file". That held in [X12][x12], and version 1.0.56's code lists `file_upload` (Hypothesis: a later version added it).

**Deciding each step.** 6 loops decide what happens next:

| Loop | Who uses it | Model calls per form | Measured |
|---|---|---|---|
| L1. Plan the whole page in 1 call, code types | [X36][ev-x36], [X42][ev-x42], and the old app's vision loop: tiled screenshots plus an element list, 1 call per form | 1 per page | 63 of 64 on Greenhouse ([X36][ev-x36]). The vision loop filled 137 of 140 offline forms at $0.48 each [[E25]][ev25-roadmapmd64phase3model] |
| L2. 1 call per step | [X43][ev-x43], the Computer-Using Agent, Gemini Computer Use, browser-use | 1 per action, often 50 or more on Workday | X43's 8 submits. Its tokens weren't counted |
| L3. A large model plans, a small one acts | Polar's earlier product, Composer, delegates "navigating menus or filling out forms, to smaller, faster models" (Fact (vendor) [[80]][r80]) | Few large calls, many small ones | Not measured anywhere found |
| L4. Record once, replay with new values, call the model on a mismatch | browser-use's `load_and_rerun` stops with an error at "the first step it cannot match" [[87]][r87]. workflow-use calls its own fallback "currently really bad" [[89]][r89]. Stagehand replays a stored action, and with `selfHeal` it re-infers once [[85]][r85]. Skyvern records a run as code (Hypothesis, its docs host failed) | 0 on a match | Not measured anywhere found |
| L5. The agent writes its own helpers and keeps them per site | browser-harness: "the agent writes any missing helper as it works" [[88]][r88] | Falls as helpers pile up | Its own benchmark: 2.1M median input tokens against Playwright MCP's 4.4M, with equal scores [[88]][r88] |
| L6. A person's own fill, recorded | No agent found | 0 | Not measured |

**Lean.** L1 40%, L2 30%, L4 15%, L3 10%, L5 5%, L6 0%.

**8 more choices.** The 3 tables above describe a model that sees a page and types into it. A fill makes at least 8 more choices, and the lab has tried few ways in each. The lists below hold every way found so far. None is chosen, and each list ends with its Lean. [Section 12][s12] holds 1 more choice: which program drives the browser.

**Filling many fields from 1 action, or skipping the form.** These paths skip the field-by-field fill:

| Way | What it is | Measured | Open |
|---|---|---|---|
| K1. The ATS parses the resume | The ATS reads an uploaded resume and fills fields. Ashby offers "Autofill from resume", Workday "Autofill with Resume", and Lever parses its resume field | [X48][ev-x48]: Lever filled 7 fields on each of 2 forms, Ashby 2 and 3, Workday 6 on My Information at 2 tenants, Greenhouse 0 on 2. The first run typed the resume's old email into Lever's and Ashby's Email | Workday's later pages, which may hold the parsed work history. X48 saved them and nobody has read them |
| K2. The ATS's candidate account | A profile the ATS keeps per candidate. Workday keeps 1 account per tenant ([section 5.2][s5.2]), and a second application at that tenant may start from it (Hypothesis). Greenhouse offers a candidate profile, MyGreenhouse (Hypothesis, not read in this pass) | Not tested | A signed-in run at a tenant the candidate already applied to |
| K3. "Apply with" a job board's profile | LinkedIn, Indeed or SEEK sends its profile to the form | [X48][ev-x48]: 0 of 8 forms showed such a button | Other ATSs and tenants. A grant acts from the candidate's LinkedIn account, so the lab stops at its first screen |
| K4. The browser's own autofill | N6 above: Chrome fills the fields it knows from 1 call | [X47][ev-x47]: 3 to 8 fields a form, at 0 model calls. 4 of 8 forms got a wrong value, such as "India" in a city search | Seeding Chrome's saved address through CDP, so the candidate's own Chrome fills by its own rules (Hypothesis: CDP's `Autofill.setAddresses` does this) |
| K5. A tool the page declares | WebMCP, N6 above | [X48][ev-x48]: 0 of 8 pages | Whether any ATS ships it |
| K6. The form's own HTTP request | The app sends the request the form would send, with no page drawn | Not tried | Greenhouse's form carries a reCAPTCHA Enterprise token ([section 5.1][s5.1]), which needs a drawn page (Hypothesis) |
| K7. The ATS's application API | Greenhouse's Job Board API and Lever's postings API take applications with the employer's key (Hypothesis, docs not read in this pass) | Not tried | The candidate holds no employer key |
| K8. A job board's own apply flow | LinkedIn Easy Apply, Indeed Apply, Naukri | [AS34][as34]. The test is in [section 17.3][s17.3] | Sends from the candidate's job board account |
| K9. Mail to the employer | A posting that asks for a mail with the resume | Not counted ([section 17.4][s17.4], G7) | How many postings ask for it |
| K10. The candidate fills, the app supplies the answers | The app shows each answer to copy, or puts it on the clipboard field by field | Not tried | The candidate's minutes per form |

**Lean.** The field-by-field fill as the main path, with no K way, 60%, K1 15%, K4 10%, K2 5%, K8 5%, K10 5%, the rest 0%.

**How a value enters a field.** These are the ways a value or a file reaches its field:

| Way | Who uses it | Trusted by the page ([section 7.1][s7.1]) | Measured |
|---|---|---|---|
| V1. A script sets the value and fires events | Claude in Chrome's `form_input` [[83]][r83] | No | [X12][x12]'s 5 submits through Claude in Chrome (Hypothesis: through `form_input`) |
| V2. CDP `Input.insertText` | Hypothesis: 1 call per field, an `input` event with no key events | Not measured | Not tried |
| V3. CDP key events, 1 per character | [X26][x26], [X36][ev-x36], [X42][ev-x42], [X44][ev-x44] | Yes | Every lab submit so far |
| V4. OS input | [AR7][ar7]. [X49][ev-x49] posts clicks and keys to Chrome's process alone, through macOS, so the candidate's front app keeps the keyboard | Yes. [X49][ev-x49]: every event trusted | [X49][ev-x49], on a local page: 11 of 11 clicks and 16 of 16 keys reached a window behind VS Code and a window moved almost off the screen. A minimized window got 0. The page saw 0 mouse moves. [X51][ev-x51] sent 32 clicks and 576 keys this way on 2 real forms, as dry runs |
| V5. A paste from the clipboard | A Cmd+V key event, 1 event for the whole value | Not measured | Not tried |
| V6. The macOS accessibility API sets the value | Hypothesis: works on Chrome's text fields when Chrome's accessibility mode is on | Not measured | Not tried |
| V7. The browser's autofill | K4 above | Not measured | [X47][ev-x47] |
| V8. The ATS's own parse | K1 above | Not applicable | [X48][ev-x48] |
| V9. A file through `DOM.setFileInputFiles` | [X26][x26], [X44][ev-x44] | No click happens | Every lab upload so far |
| V10. A file through Claude in Chrome's `file_upload` | Its description says "Do not click on file upload buttons" [[83]][r83] | Not measured | Not run |
| V11. A file through an intercepted file chooser | CDP's `Page.setInterceptFileChooserDialog`: the page gets a real click on its upload button, and CDP hands it the file | The click is trusted | Not tried |
| V12. A file dragged onto the drop zone | CDP's `Input.dispatchDragEvent` with file data (Hypothesis) | Not measured | Not tried |
| V13. The OS file dialog, driven by OS input | A real dialog, like a person's | Yes | Not tried |

**Lean.** For typed text V3 50%, V4 25%, V2 10%, V5 10%, V1 5%, V6 0%. For files V9 50%, V11 25%, V13 15%, V12 10%, V10 0%.

**Who writes each answer, and when.** These are the sources of an answer:

| Way | Measured |
|---|---|
| A1. Fixed code per field kind and known label | The old app filled 135 of 140 captured forms this way [[E25]][ev25-roadmapmd64phase3model] |
| A2. Answers stored from earlier forms, by question text or by tenant | [Section 5.4][s5.4] keeps facts per tenant. [X45][ev-x45] replays a tenant's fill and matched 1 of 30 steps |
| A3. A model before the page opens, from the ATS's public questions | F4 in [section 5.5][s5.5]. [X36][ev-x36]: 63 of 64 submitted |
| A4. A model once per page, on the page | [X42][ev-x42] |
| A5. A model each round, after seeing the last round's result | [X43][ev-x43], [X44][ev-x44] |
| A6. A model on the candidate's machine | [X46][ev-x46]: gemma4 and qwen3.6 named 64 of 64 targets from the accessibility tree, at $0 and 2 to 6 s a page. Neither has filled a form yet |
| A7. The candidate, in the app before the run | [Section 5.4][s5.4], the missing facts |
| A8. The candidate, on the page | A take-over ([section 8.4][s8.4]) |
| A9. The ATS or the browser | K1 and K4 above |

**What a fill keeps for the next form.** These are the things a fill can reuse:

| Way | Measured |
|---|---|
| R1. Nothing: each form starts from scratch | [X44][ev-x44] |
| R2. Code written by hand per ATS | [X42][ev-x42]'s runner holds entry code per ATS and 22 fixes per ATS |
| R3. A recording per tenant | [X45][ev-x45]: 1 of 30 steps matched |
| R4. Helpers the model writes per ATS | P5 and L5 above. [X44][ev-x44]'s P5 finished 1 of 4 forms |
| R5. A bank of answers per question | A2 above |
| R6. Recipes shared across candidates | Shared appliers, v0.3 ([section 18][s18]) |

**Lean.** R5 35%, R2 25%, R6 20%, R3 10%, R4 10%, R1 0%.

**Who checks the fill.** These are the checks before and after a submit:

| Way | Measured |
|---|---|
| C1. Code compares the read-back with the stored answers | [Section 5.5][s5.5]. [X42][ev-x42]'s dry runs found 22 faults this way |
| C2. A model compares a screenshot with the answers | Not measured |
| C3. A model grades the read-back against the candidate's facts | [X44's grades][ev-x44grades]: Sonnet graded every field of 41 runs in 12 calls for $0.55. The 10 real submits had 164 right, 3 wrong and 2 empty. The agent checked each "wrong" grade by hand, and 1 of 4 was the grader's own error |
| C4. The ATS's own review page | Workday's last step, "Review", lists the answers ([X47][ev-x47]'s figure shows the step). No run has read it |
| C5. The confirmation page and the receipt mail | [Section 5.7][s5.7] |
| C6. The candidate, before the submit | Not measured |

**Lean.** Beside C1 and C5, which every option keeps, C3 40%, C4 25%, C2 20%, C6 15%.

**Who presses Submit.** These are the ways the last click happens:

| Way | Measured |
|---|---|
| H1. The app, unattended | [X36][ev-x36], [X42][ev-x42] |
| H2. The app, after the candidate approves each form on the desktop | Not measured |
| H3. The app, after the candidate approves on the phone ([spec 14][spec14]) | Not measured |
| H4. The candidate clicks Submit on the filled page | Not measured |
| H5. The app when C1 matched every field, and H2 otherwise | Not measured |

**Where the model runs.** M1 is a cloud API on the candidate's key. M2 is a subscription CLI: [X44][ev-x44] used `claude -p`, which adds about 20,000 input tokens to each call. M3 is a model on the candidate's machine. [X46][ev-x46] ran gemma4 and qwen3.6 through Ollama on X44's saved pages, and section A6 above gives the result. M4 is no model: K1, K4, and R3 on a match.

**The choices combine.** A fill is 1 pick from each list. X42, for example, was P1, N1, L1, V3, A4, R2, C1 and H1. Every fill by the lab's own code used a cloud model of Anthropic's, and all but [X51][ev-x51] used V3 key input. X51 used V4, OS input, for clicks and keys. No run has tried K2, K6, K7, K10, V2, V5, V6, V10 to V13, C2, C4, C6 or H2 to H5. A6 has named targets on saved pages and hasn't filled a form.

**What the products do.** These are the products a candidate can already point at a form:

| Product | Sees | Acts | Before a submit | Source |
|---|---|---|---|---|
| Perplexity Comet | P2 and P1, no screenshots, by its own account | Not described | Not described in the pages read | Fact (vendor) [[78]][r78] |
| Polar | Not described. "It clicks, types, and navigates the web the way you would, logged in as you" | Not described | Not described | Fact (vendor) [[79]][r79], Fact (press) [[81]][r81] |
| Hermes Agent | P5, with a screenshot when the model sees images | N1 and N4. Secrets through `browser_vault`, only on the matching origin | Not described | [[82]][r82] |
| Claude in Chrome | P6 | N2, N4 and N5, values set by script | Not described in the code read | [[83]][r83] |
| ChatGPT agent and Atlas | P4 in the visual browser, text in the text browser | N4 | Pauses before sensitive actions (Fact (press)) | [[91]][r91] |
| Gemini in Chrome, auto browse | Not described | Not described | Asks before "submitting forms" (Fact (press)) | [[92]][r92] |

**What the survey suggested, and what the lab found.** The survey of 2026-11-05 gave 5 leads, each a Hypothesis. The lab has since tested 4:

1. **Use the cheapest view that works for each field.** The lead: read the DOM first, then the accessibility tree, then a numbered screenshot, and a plain screenshot last. [X46][ev-x46] supports the order. All 3 models found every field from the tree, and none did from a plain screenshot.
2. **Record the first form at an employer, and replay it on that employer's later jobs (L4).** A candidate applies to many jobs at 1 employer, and 1 employer asks the same questions on each ([section 5.4][s5.4]). [X45][ev-x45]'s replay matched 1 of 30 steps, for a cause not yet found.
3. **A grounding model on the candidate's machine.** A grounding model takes a screenshot and a field's description and returns the field's x and y. UI-TARS-7B scored 91.6 on ScreenSpot v2, a public test of such models (Fact [[95]][r95]). The lab didn't run UI-TARS-7B, because its 16 GB download didn't fit on the disk. [X46][ev-x46] ran the 2 vision models already on the Mac. From a screenshot alone qwen3.6 found 71.9% of fields and gemma4 31.3%.
4. **The read-back catches a value in the wrong field.** A screenshot agent clicks by x and y and has only a picture, so it can't tell that a phone number went into the Email box. The read-back of [section 5.5][s5.5] reads the Email box, finds a phone number, and stops before Submit.
5. **Let Chrome's own autofill fill name, address and phone, with no model.** [X47][ev-x47] filled 3 to 8 fields a form this way, and put a wrong value on 4 of 8 forms, such as "India" in a city search. So its output needs the read-back too.

**What the runs measured.** [X44][ev-x44] ran on 2026-11-05 and 2026-11-06. It gave Sonnet 1 view per run, first as 31 dry runs that stop before Submit, then as 10 real submits:

1. Each of the 6 views submitted at least 1 real form, and each submit settled by the employer's receipt mail ([real submits][ev-x44real]). A model graded every field, and the agent checked each "wrong" grade by hand. The 10 forms had 164 fields right and 3 wrong ([grades][ev-x44grades]).
2. In the dry runs, P2 finished 7 of 8 forms, both Workday tenants included, at $0.56 and $0.78 a Workday form at API prices.
3. P4 hit its cap of 45 rounds on all 3 Workday and SmartRecruiters forms. [X46][ev-x46] later found that every P3 and P4 run sent screenshots at twice the size the prompt stated, and drew P3's numbers at half their positions. So X44's P4 numbers measured that defect, not pixels. The runner is fixed.
4. X44 planned 20 forms per view, 10 on Workday and 10 on SmartRecruiters, 120 runs in all. The usage limit cut runs off, and on 2026-11-06 the maintainer stopped parallel runs. At the dry runs' average of $0.44 and 6.4 minutes a run, the full plan costs about $53 and 13 hours of fill time, plus about 10 hours of gaps between SmartRecruiters loads.

[X51][ev-x51] ran the maintainer's proposal of 2026-11-14 on 2 forms: screenshots only, with clicks and keys through OS input. SpotDraft reached Submit in 4 calls with 0 wrong fields. GoHighLevel stopped after 30 calls on its native gender menu, whose options never appear in a page screenshot.

The other 3 experiments tested K1, K4, K5 and R3. X48's resume parse filled 2 to 7 fields on Lever, Ashby and Workday, and 0 on Greenhouse. X47's browser autofill filled 3 to 8 fields, with a wrong value on 4 of 8 forms. X45's replay matched 1 of 30 steps at the same tenant. 0 of 8 pages declared WebMCP, and 0 of 8 showed an "Apply with" button.

**The real runs per view, per input and per ATS (X52).** On 2026-11-14 the maintainer kept 3 questions open until real submits measure each option: how the app sees a form, how it clicks and types, and where its window sits. [X52][ev-x52] answers them in 4 stages, each row a real form for a job the resume fits, with Submit clicked and the result settled by the confirmation page or the receipt mail:

1. **Stage 1.** P1 to P6, each on 10 Workday and 10 SmartRecruiters jobs, CDP input with curved mouse paths: X44 at its planned size.
2. **Stage 2.** 4 input arms of at least 10 forms each over 5 ATS families, with the view fixed at P2: CDP input with and without mouse moves, and OS input with and without moves.
3. **Stage 3.** P7, at least 10 forms per ATS family.
4. **Stage 4.** P1 to P6 on Greenhouse, Lever and Ashby, 5 forms each.

The plan holds 306 rows. The window sits almost off the left edge of the screen, at x = -1360, and macOS keeps 40 px of it on screen. A run takes 5 to 20 minutes, and 1 runs at a time.

**The real runs so far (Fact (lab)).** Each cell gives the runs that submitted, of the runs that ended. `x52_report.py` in [X52's evidence][ev-x52] rebuilds these tables from the queue log after each run, and the evidence's run table gives each run's reason:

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
| Rounds ran out | P5's code read the page's buttons and fields again in nearly every round. [X59][s17.3] gives P5 the field list each round, as P1 has, with each field's CSS selector, as the view P5F. Its first 3 rows are queued: Bosch on SmartRecruiters, and Guidewire and LSEG on Workday. P1, P3, P4 and P6 ran out on long question lists, 1 or 2 actions per round. P3, which sees only the screen, spent 38% and 55% of its actions scrolling on 2 Workday runs. Waits took up to 32% of a run's actions. Proposed [X60][s17.3] lets 1 round answer several fields. |
| Candidate data | 1 rule per gap: Cisco's school list (defect 9), and a past-employer ID such as Accenture's enterprise ID, which takes "Not applicable" (rule added 2026-11-17). |
| Account step | Workday's sign-in, create and verify steps (defects 5, 10, 11). The app owns this step, apart from the view. |
| Runner or Mac | Defects 7 and 12 to 15. |
| Actions failed, view stopped early | 1 run each, too few to act on yet. |

**The stop rule.** A view that submits 0 of 5 runs, all for 1 cause, gets no more rows until the view changes. More runs of the same view would repeat the cause and spend real job postings. P5 met the rule on 2026-11-17, so its 22 rows wait in `plan-p5-hold.json`.

A runner defect sent nothing, and its row runs again after the fix. These are the defects so far:

1. A shared count of failed clicks and unreadable replies ended a run early.
2. Bosch's "I'm interested" link wasn't drawn at 4 s.
3. Accenture's "Sign in with email" page read as signed in.
4. P1's button finder skipped SmartRecruiters' `spl-button` Next.
5. Workday's "verification email sent" notice drew after the runner looked.
6. The verify check matched the form's own label, "Verify New Password".

7. The lid closed 2 minutes after Cisco's submit, and macOS slept for 14 hours. The runner's `caffeinate -i` does not stop a closed lid's sleep. The queue halted on the open click, as designed, and the agent settled it from the page.
8. 2 agent sessions each ran a queue on 2026-11-15, and both sent ServiceNow job 744000161222109 an application, 1 minute apart. The queue now refuses to start while another queue runs, and x44 reads the results again right before it clicks Submit.
9. Cisco's school list lacks University at Buffalo, and the rules gave the model no fallback, so P3 and P4 ran out of rounds on the search. The rules now say: after 3 terms, pick "Other", else delete the entry.
10. Guidewire drew its "verify your account" notice after it swapped the create form for the sign-in form, and the runner had stopped waiting at the swap. It now waits on the sign-in form too.
11. Barclays had a candidate account for this email from the old app, with no stored password. The runner's Create Account led back to the sign-in form, and a check during the reload passed it as signed in. The runner now checks a settled page, and Barclays' 19 rows wait for a password reset.
12. The lid closed again on battery, and the Mac slept 6 hours. A page read after the wake threw and ended a run before Submit. Page reads now retry 3 times and return an error.
13. The reply parser took the text from the first to the last brace, and failed 4 of 8 replies on a Cisco run. It now tries each balanced block, and saves a reply it can't read.
14. P5's model sometimes answered as a tool call, `<parameter name="code">`, not JSON. 1 to 4 of about 45 replies per P5 run went unread, and 4 ended 1 run. The parser now reads that form.
15. The lid closed a third time, at 05:44 UTC on 2026-11-16, and the Mac slept on battery. The runner killed CrowdStrike's P3 run after 496 minutes, and the queue halted for 14 hours, although the run never clicked Submit. A killed run with no Submit click now runs again once, and the queue goes on.

The 3 tables, view by ATS family, input arm by ATS family and window placement by input, fill in as the stages end. Until then, no view, input or placement has enough runs to compare.

**Mouse moves into a hidden window (X53, Fact (lab), 2026-11-14).** macOS passes Chrome an OS mouse move only while the real cursor is over its window: 0 of 40 moves arrived with the cursor elsewhere, and 41 of 40 with the cursor over the window. CDP moves arrived 40 of 40 times in every placement, and every click arrived in every arm. So stage 2's "OS input with moves" arm sends OS clicks and keys with CDP moves, and only P7 moves the real cursor ([section 8.5][s8.5]).

**Lean, for how the app clicks and types.** CDP input with mouse moves 45%, OS clicks and keys with CDP moves 25%, the real cursor 15%, OS input with no moves 10%, CDP input with no moves 5%.

The tests are in [section 17.3][s17.3], and the gaps this survey found in this document are in [section 17.4][s17.4].

**An off-the-shelf agent on the same kind of jobs (2026-11-17).** Claude Code drove BrowserOS neo through its MCP tools on 10 benchmark jobs from X52's plan, 2 per ATS ([benchmark][ev-bench]). It read each page as the accessibility tree with refs (P2), read values back from the DOM, and acted on refs, with a click at a box's centre where a ref click failed. It submitted 10 of 10, each settled by the page and a receipt mail: Greenhouse 2, SmartRecruiters 2, Lever 2, Ashby 2 and Workday 2. On Workday that is 2 of 2, against X52's 13 of 31. Each lesson became a skill file with its proof ([skill library][skills]). Hermes Agent's runs are in the same benchmark file. The agent is 1 model with a person's judgment on each step, not an unattended loop, so these runs measure what a strong agent with good tools reaches, not what X52's runner reaches.

**browser-use on the same kinds of jobs (X63, Fact (lab), 2026-11-20).** browser-use 1.0.6 ran its own agent loop on the aged lab Chrome, on Claude through a local bridge, with the same task text and facts as the x44 views ([X63][ev-x63]). It submitted 7 of 11 jobs, on all 5 ATS families, Workday included, where 3 x44 views are walled. 2 jobs had closed and 1 was a duplicate. A Workday row cost $6.10 by the bridge's sum, about 4 times an Ashby row. It deleted 1 true fact, the resume's gap year, at Bosch. It reported wrongly in both directions. At ServiceNow, 1 more task line, "after you click Submit, read the page again", turned a failed form into a submit on the repeat. 1 row is too few to call that a fix.

**browser-use, Fact (lab), 2026-11-21 (X63 bu15 to bu17).** Mastercard Pune submitted on its 5th try, after the bridge began passing on only the 1st tool call of each reply. The model writes all its calls in 1 turn, so a later call, such as a `finish`, never saw a result. That submit carried 1 wrong fact: Workday's resume parse marked the current role as ended, and browser-use kept it. Intel's Workday went down mid-form, and the row polled the outage page for at least 15 minutes. By each job's last row, browser-use has submitted 8 of 12 jobs.

### 5.9 How the form skills learn

A skill is a short, tested procedure for 1 ATS, 1 widget or 1 trap, such as "a Workday 'Select One' listbox" ([skill library][skills]). A skill counts after 2 real submits used it. Each skill file names how to recognize the case, the steps, the runs that prove it, and its source. This section lists the ways skills can learn. The maintainer decides.

**On 1 machine, from 1 candidate's runs:**

| Way | What changes a skill | Measured |
|---|---|---|
| SL1. Proof appended per settled submit | A run settled by a receipt mail adds itself to each skill it used. A skill becomes "counts" at 2 | The 2026-11-17 benchmark, by hand: 10 submits promoted 15 skills |
| SL2. A failure rewrites the steps | A failed run's cause becomes a new step or a new skill, tested on the next run | X52's school rule (runner defect 9): Cisco P3 failed, then submitted with the rule. The [learnings crate][ev-learn] holds each lab failure as Rust code with a test on the recorded case: 56 tests, and 22 old defects put back, all caught. 1 rule kept in a 2nd language drifted within 1 day, so the runners call the crate |
| SL3. Code helpers per host | The agent saves a function per site, such as BrowserOS neo's `saveHelper` or P5's `save` | BrowserOS neo kept `clickByLabel` for SmartRecruiters. P5's saved helpers gave 0 of 10 submits ([X52][ev-x52]) |
| SL4. A recorded flow, replayed | A whole run becomes a script with inputs, run again with new values | X45 matched 1 of 30 steps on a replay. BrowserOS neo's "ultrafast" skills are not tried |

**Lean.** SL1 45%, SL2 35%, SL3 15%, SL4 5%.

**Across candidates.** [Section 18][s18] gives v0.1.1 a server of ours for managed AI and scraping, and the review doc's v0.3 note proposes opt-in, anonymized fill logs. These are the ways to share skills:

| Way | How it works | Server of ours | Cost to us |
|---|---|---|---|
| SG1. Skills in each release | We build the skills from our own lab runs only, and ship them as data in the app | None | Lab runs per release |
| SG2. A signed public skills repo | Users' apps send opt-in, anonymized proposals: a skill change plus its run evidence. We review, merge and sign. Apps fetch the signed file | None: a git host and a signature | Review time |
| SG3. A server that gathers fill logs | Apps upload opt-in logs. The server builds the skills and serves them | Yes, against the Decision in section 18 | A service to run |
| SG4. No sharing | Each machine learns alone | None | None |

**Lean.** SG2 45%, SG1 35%, SG4 15%, SG3 5%.

**Against poisoning.** A bad actor could send false proposals, or a run that "submitted" a wrong answer. These rules apply to each way:

| Rule | SG1 | SG2 | SG3 |
|---|---|---|---|
| Only a submit settled by a receipt mail counts | Our lab only | The proposal carries the mail's headers, and the reviewer checks them | The server checks the headers |
| A skill changes only after independent users confirm it | Not needed, 1 source | 3 or more installs, on different employers, before a merge | The server counts installs |
| Skill text is data and never runs as code | Yes | Yes: a skill is Markdown that a model reads, and the app runs no code from it | Yes |
| Canary forms catch a skill that turns bad | Our fixture forms in CI | The same fixtures run on each proposed change | The same |

SL3's helpers are code, so they break the third rule: they stay on the machine that wrote them and are never shared.

### 5.10 Who applies, in each future

On 2026-11-24 the maintainer named the directions in which applying may go, in order of how much an agent does: V1a to V4, and 2 more the maintainer cannot name, V5 and V6. Each direction changes who presses Apply, who runs the loop, where the form is filled, and what findsyoujobs ships. [The submit methods doc][sm-vision] holds the maintainer's words, V5 and V6 in full, and every measurement. The table gives each direction's shape.

| Direction | Who starts an application | Who runs the loop | Where the form is filled | What findsyoujobs ships | What the lab has measured |
|---|---|---|---|---|---|
| V1a. The app, today's plan | The candidate's click, or a score above the candidate's bar | The app | The candidate's machine, in a browser the app drives | The whole app | 293 submitted rows from the lab's own loops and agents |
| V1b. The app on a small local model | As V1a | The app, on a model the candidate runs or the app downloads | As V1a | The app, with code and skills built so a small model fills as well as a large one | Hermes on local qwen3.6 sent 0 of 3. From the accessibility tree, 3 local models found 64 of 64 fields on saved pages ([X46][ev-x46]) |
| V2. The candidate's own agent | The candidate's agent | The candidate's agent | The candidate's machine, through the app | An MCP server and skills over the app's 1 path per action | Claude Code as that agent: 4 of 9 in X26, 8 of 8 in X43 |
| V3. An agent browser | The candidate, in that browser | The browser's agent, or a findsyoujobs skill inside it | The candidate's agent browser | Skills, and a tracker the browser's agent writes to | BrowserOS 12 of 15, Opera Neon 5 of 5, Comet 0 of 1 |
| V4. A cloud agent | The candidate's agent | A cloud agent | A browser on a remote server | A skill file at most | Nothing. [AR11][ar11] has a stand-in only |
| V5. A future the agent can guess | See [the submit methods doc][sm-vision] | | | | |
| V6. A future no one can guess | See [the submit methods doc][sm-vision] | | | | |

**What every direction reuses.** The knowledge of each ATS is the part that survives every direction: how its menus, uploads, accounts and confirmations work. The loop around it is the part that changes. So the applier keeps that knowledge in 2 forms that any loop can call: code for each ATS step that code can do alone, and skills, the Markdown that a model reads ([section 5.9][s5.9]). The UI, Casey, an MCP server and an agent browser call the same action path ([AGENTS.md, engineering defaults][agents-defaults]).

**What every direction measures.** Tokens and minutes per submit settled by a receipt mail. In V1a the app pays them. In V1b they decide whether a small model fits a low-end machine. In V2 to V4 the candidate's agent pays them, and a skill that saves tokens is what findsyoujobs offers. So the cost per settled submit is the measure in every direction (maintainer, 2026-11-24).

**Lean, for which direction the applier is built for first.** V1a 35%, V1b 20%, V2 20%, V3 15%, V4 5%, V5 and V6 together 5%. V1a has the runs. V1b and V2 cost little beyond V1a, because they reuse its code and skills.

<!-- link targets -->
[s5]: #5-submitting-the-employers-form
[sm-10]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#10-why-forms-were-not-sent
[sm-vision]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#vision-who-applies-and-how
[agents-defaults]: ../../AGENTS.md#engineering-defaults
[hub]: README.md
[n4]: README.md#n4
[s3.1]: evidence.md#31-its-numbers
[s2]: README.md#2-what-the-candidate-needs
[ev4-readmemd43whoguardseac]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/README.md#43-who-guards-each-ats
[r10]: https://geekflare.com/guides/ats-stats/
[x26]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md
[ev-x36]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-03-limits-and-facts/README.md#x36-the-unattended-batch-on-greenhouse
[ev-x39]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-profile-routes/README.md#2-x39-real-submits-through-the-aged-profile-and-its-copy
[ev-x42]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-ats-loop/README.md
[ev-x43]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-ats-loop/README.md#6-x43-the-agent-in-the-loop
[x12]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x12-off-the-shelf-agents.md
[x24]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x24-lever-captcha.md
[as48]: evidence.md#as48
[s4.4]: finding-jobs.md#44-the-large-job-boards
[s15.6]: evidence.md#156-x24-levers-captcha-and-who-clicks
[ev13]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x24-lever-captcha.md
[r44]: https://support.greenhouse.io/hc/en-us/articles/45397259312027-Fraud-Detection-and-Spam-Blocklist-Security-Privacy-FAQ
[s5.2]: #52-accounts
[s7.9]: browser-and-safety.md#79-limits-learned-respected-and-shared
[x10a]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#2026-10-24-the-rerun-x10a
[ev6-6.9]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-19-browser-detection-lab/lab-report.md#69-workday-accounts-x10
[spec11]: ../../specs/11-applier.md
[s5.1]: #51-who-guards-each-ats
[q-mailbox-age]: README.md#18-decisions-made
[ev5-browseragentsmd5whatre]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/browser-agents.md#5-what-real-users-report
[s4.9]: finding-jobs.md#49-the-job-search-mailbox
[s18]: README.md#18-decisions-made
[s10.3]: product-and-build.md#103-the-candidates-own-key-subscription-agent-and-workflow
[as6]: evidence.md#as6
[ev15]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md
[s8.2]: browser-and-safety.md#82-keeping-hidden-work-at-full-speed
[s7.1]: browser-and-safety.md#71-how-a-site-tells-a-person-from-a-program
[s16]: evidence.md#16-what-each-experiment-cant-show
[R11.29]: ../../specs/11-applier.md#r11-29
[as10]: evidence.md#as10
[s12.6]: browser-and-safety.md#126-which-profile-the-app-drives
[as46]: evidence.md#as46
[as47]: evidence.md#as47
[s5.7]: #57-settle-every-submit-by-reading
[s5.5]: #55-ways-to-fill-the-form
[as45]: evidence.md#as45
[as7]: evidence.md#as7
[x29]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md#x29-required-questions-on-300-greenhouse-forms
[ev15-x26ownpathsubmitsmdx29]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md#x29-required-questions-on-300-greenhouse-forms
[values-items]: ../../VALUES.md#what-we-stand-for
[R11.5]: ../../specs/11-applier.md#r11-5
[q-facts]: README.md#18-decisions-made
[q-pan-trust]: README.md#181-decisions-the-maintainer-made
[q-answer-memory]: README.md#18-decisions-made
[s13.3]: product-and-build.md#133-workspaces-in-v011
[ar1]: browser-and-safety.md#ar1
[s12]: browser-and-safety.md#12-the-14-browser-architectures
[ar12]: browser-and-safety.md#ar12
[ev10]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x12-off-the-shelf-agents.md
[s8.3]: browser-and-safety.md#83-browseros-the-setup-that-showed-it-can-be-done
[s5.8]: #58-how-other-agents-see-a-form-and-act-on-it
[R11.7]: ../../specs/11-applier.md#r11-7
[ev25-roadmapmd64phase3model]: ../../../../finds-you-jobs/docs/internal/applier/roadmap.md#64-phase-3-model-rung-measured-the-vision-loop
[s5.4]: #54-missing-facts-decide-more-than-detection
[r93]: https://arxiv.org/abs/2506.01520
[R11.20]: ../../specs/11-applier.md#r11-20
[r59]: https://aimultiple.com/captcha-solving-services
[n3]: README.md#n3
[q-prompts]: README.md#18-decisions-made
[ev32-careeropsmd]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-29-competitor-analysis/career-ops.md
[ev23]: ../../../../finds-you-jobs/docs/internal/evidence/2026-10-15-tailor-format
[ev1]: https://github.com/SrinivasRavi/finds-you-jobs/tree/v0.5.9-beta
[s9]: product-and-build.md#9-what-it-costs-to-run
[R11.11]: ../../specs/11-applier.md#r11-11
[spec07]: ../../specs/07-tailoring.md
[ev5-browseragentsmd8the8au]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/browser-agents.md#8-the-8-auto-apply-tools-technically
[R11.16]: ../../specs/11-applier.md#r11-16
[s6.4]: linkedin.md#64-ways-to-send-the-ask
[ev42]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-05-agent-form-filling/README.md
[r78]: https://www.harness.io/blog/reverse-engineering-comet
[r84]: https://playwright.dev/mcp/snapshots
[r83]: https://gist.github.com/sshh12/e352c053627ccbe1636781f73d6d715b
[r85]: https://docs.stagehand.dev/v4/basics/act
[r94]: https://arxiv.org/abs/2408.00203
[r91]: https://openai.com/index/computer-using-agent/
[r92]: https://docs.cloud.google.com/vertex-ai/generative-ai/docs/computer-use
[r90]: https://github.com/web-infra-dev/midscene
[r82]: https://hermes-agent.nousresearch.com/docs/user-guide/features/browser
[r88]: https://github.com/browser-use/browser-harness
[ev-x44]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-06-ways-to-fill/README.md#1-x44-6-views-of-the-same-forms
[ev-x44real]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-form-views-and-input/README.md#1-x44-submitted-10-real-applications-on-2026-11-06
[ev-x44grades]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-form-views-and-input/README.md#2-the-fields-of-every-x44-run-graded
[ev-x49]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-form-views-and-input/README.md#3-x49-os-input-into-a-chrome-window-the-candidate-cant-see
[ev-x50]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-form-views-and-input/README.md#4-x50-0-honeypots-on-33-forms
[ev-x50b]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-real-runs/README.md#x50b-honeypots-on-the-families-where-the-old-app-found-them
[ev-x46]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-form-views-and-input/README.md#5-x46-which-model-finds-the-right-field-and-a-defect-in-x44s-screenshots
[ev-x51]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-form-views-and-input/README.md#6-x51-the-maintainers-proposal-screenshots-and-os-input-on-2-real-forms
[r86]: https://github.com/Skyvern-AI/skyvern
[r96]: https://support.google.com/chrome/a/answer/16278400
[r97]: https://chromium.googlesource.com/devtools/devtools-frontend/+/main/node_modules/devtools-protocol/pdl/domains/Autofill.pdl
[r98]: https://dev.to/thousand_miles_ai/webmcp-in-chrome-149-web-pages-get-a-tool-api-for-ai-agents-bfi
[s7.6]: browser-and-safety.md#76-what-a-general-browser-agent-exposes
[r80]: https://polarbrowser.com/blog/introducing-composer
[r87]: https://github.com/browser-use/browser-use
[r89]: https://github.com/browser-use/workflow-use
[ev-x48]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-06-ways-to-fill/README.md#4-x48-the-atss-own-fill-paths-and-webmcp
[ev-x47]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-06-ways-to-fill/README.md#3-x47-chromes-own-autofill
[as34]: evidence.md#as34
[s17.3]: evidence.md#173-tests-not-run-and-what-each-needs
[s17.4]: evidence.md#174-gaps-this-design-hasnt-covered
[ar7]: browser-and-safety.md#ar7
[ev-x45]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-06-ways-to-fill/README.md#2-x45-a-recorded-fill-replayed-at-the-same-workday-tenant
[s8.4]: browser-and-safety.md#84-when-the-candidate-touches-a-run
[spec14]: ../../specs/14-mobile.md
[r79]: https://polarbrowser.com/blog/introducing-polar
[r81]: https://www.digitaltrends.com/cool-tech/former-perplexity-engineer-launches-new-polar-ai-browser-which-aims-to-automate-repetitive-tasks/
[r95]: https://arxiv.org/abs/2501.12326
[ev-x52]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-real-runs/README.md
[s8.5]: browser-and-safety.md#85-many-forms-at-once-in-1-profile
[ev-bench]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-17-form-fill-benchmark/README.md
[skills]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-17-form-skills/README.md
[ev-x63]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-20-browser-use-tools/README.md
[ev-learn]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-20-learnings-crate/README.md
[s18.2]: README.md#182-open-areas-and-the-options-in-each
[s5.9]: #59-how-the-form-skills-learn
[ar11]: browser-and-safety.md#ar11
[piedentity]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-25-piedentity/piedentity.md
