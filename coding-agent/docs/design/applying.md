# Finds you jobs: submitting the employer's form

This file holds section [5][s5] of the design. Read [the hub][hub] first: it holds the labels, the decisions, the open areas and the terms. The section numbers are the same in every file.

## 5. Submitting the employer's form

**The need ([N4][n4]).** The app fills the employer's own form and submits it, account and email code included, and then proves the submit went through. The old app submitted 0 of 8 real forms ([section 3.1][s3.1]). Form submission is the hardest problem in the product, and the one the old app failed.

Under auto-apply, every action a form needs is allowed ([section 2][s2]). [ADR 0001][adr1] decided how the app reads a form: through its accessibility tree ([section 5.8][s5.8]). This section covers where each answer comes from and how the app proves the result.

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

**Which ATSs matter.** Jobscan's sample of 13,000 or more companies puts Greenhouse at 19.0%, Workday at 17.5%, Lever at 15.6% and iCIMS at 14.4% [[10]][r10]. The lab has submitted real forms on Greenhouse, Workday, Lever, Ashby and SmartRecruiters ([section 5.3][s5.3]), and no iCIMS form ([AS48][as48]). Every lab submit is a row in [the submit ledger][ledger].

An invisible captcha shows nothing. It scores the browser and the input, and the site reads the score at the submit. So the browser's reputation decides most outcomes.

**3 things the page alone can't tell.** A challenge on screen doesn't mean the work will fail. On Indeed, 3 of 3 Cloudflare boxes cleared with 1 click each, and the pages loaded ([section 4.4][s4.4]). A page that loads doesn't mean the submit will pass, because the score is read at the click. A confirmation page doesn't prove a recruiter sees the application, because a fraud flag or a blocklist acts after intake (below). The app can read the first 2. It can't read the third, except through a later mail.

On Lever, 1 of 6 program submits got an hCaptcha image challenge ([section 15.6][s15.6]). The other 5 got none, and neither did the maintainer's own click on Meesho's form ([X12][x12], [X24][x24] [[E13]][ev13]).

ATS vendors also screen applications. Greenhouse's fraud check reads the device (IP address and browser), the email address and the phone number through a third-party service, IPQS (Fact (vendor) [[44]][r44]). These are the signals its pages name:

- **High risk:** "an IP address linked to a data center rather than a residential location".
- **Weak:** "a mismatch between device time zone and reported location".
- **Verifying identity:** "an email address older than one year".

Greenhouse publishes no count, rate or time window that sets off a flag. Repeated submissions from 1 IP are not among the signals it names.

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

Before [ADR 0001][adr1], the lab's own loop submitted real forms on 5 ATS families: 4 of 9 in [X26][x26], 63 of 64 Greenhouse forms in [X36][ev-x36], 12 on Lever, Ashby and Workday in [X42][ev-x42], and 8 on Workday and SmartRecruiters in [X43][ev-x43]. Detection stopped none of X26's 9 forms, and missing facts stopped 5 ([section 5.4][s5.4]). The full runs are in [the lab's copy of this section][lab-s5.3], and every fault they found is a test in [spec 11 section 6][spec11-tests].

**Where the questions can be read before the page (Fact (lab), 2026-11-04).** Greenhouse's Job Board API lists every question with its options. Lever's apply page is server-rendered, so its HTML holds every question. Ashby's page fetches the whole form from an unauthenticated GraphQL call, `ApiJobPosting`, with each field's type and `isRequired`. SmartRecruiters' configuration endpoint answers "401 Authentication data missing", and Workday shows its questions only after a sign-in.

The question list from an API is a plan. Every failed first try in X36 sat in a part of the page that Greenhouse's API doesn't describe, so only a read of the live page before the click proves the form is complete ([spec 11 R11.32][R11.32]).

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

So a short list of facts decides whether autopilot finishes most forms (Hypothesis for [spec 11][spec11]). The app never guesses an employer-checked fact, one an employer can check, such as a degree or a work authorization ([`VALUES.md` item 6][values-items]). If a required fact is unknown, only that application waits, and Casey asks the candidate for it once (rule 1 below, [section 2][s2], [spec 11 R11.5][R11.5]). The answer fills every later form that asks for it. If the candidate told Casey to take the nearest guess, the field gets the nearest true answer the facts support, such as "Not known", and the form goes on ([spec 11 R11.43][R11.43]). [Section 18][s18] decides the list ([Q-FACTS][q-facts]).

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

In [X36][ev-x36]'s 64 plans, 19 labels shared by 2 or more employers covered 218 of 688 questions, about 32% (Fact (lab), 2026-11-04). 1 employer asks the same set on each job, so the employer's own earlier forms answer more. In v0.1, the rest need a label mapped to a fact, or the model.

The candidate asked how many employers want their most personal facts. [X29][x29] counted these by employer. 0 of 18 Greenhouse ATS boards ask for a government ID such as the PAN, 3 ask for a home address or postal code, and 4 ask about family members' jobs (Fact (lab) [[E15]][ev15-x26ownpathsubmitsmdx29]).

In [X26][x26], 1 of 9 real forms asked for the PAN: Bosch, on SmartRecruiters. The [X29][x29] sample is global tech employers on Greenhouse. Indian employers on other ATSs may ask more often, and nobody has measured that rate, so the app counts each ask live ([section 18][s18]).

**Signatures (Decision, maintainer).** Some forms make the candidate sign. In [X26][x26], Rubrik's Greenhouse form signs an NDA by typed name. ServiceNow's SmartRecruiters form attests by e-signature that every answer is true, and Lever's disability form takes a name and a date.

In [X29][x29], 12 of 300 Greenhouse jobs require an NDA signed by typed name. The app signs each of these in the candidate's name, and keeps a copy of each signed form with the application.

**Rules for the fill, set by the maintainer on 2026-11-24 (Decision, maintainer).** Each rule comes from a cause of unsent forms in [the submit methods doc, section 10][sm-10]:

1. **No form stops on a fact that the candidate has given.** A pay question gets the stored pay: last or current CTC is 20 LPA, expected CTC is 40 LPA, and RSUs are none. A required question with no stored fact waits for the candidate, as the maintainer decided on 2026-12-21 ([spec 11 R11.5][R11.5]). Freshworks stopped on "last CTC" and "last RSU" although the lab's facts file has held both pay figures since 2026-11-03. The file now names RSUs and says which label means which fact.
2. **A question with no right answer gets the easiest option.** "How did you hear about us" is the example: the fill picks the first option that needs no detail and moves on. It cost Workday runs 5 or more rounds each.
3. **A closed job is not a failure.** The queue replaces it with the same role at the same employer, or a similar role at a similar employer on the same ATS, and applies there.
4. **Nothing of the app's own stands between a filled form and its Submit.** The lab runner's check that blocked every click on a button labelled like Submit or Apply blocked Greenhouse's "Apply" button, which only opens the form, on Rubrik and Deliveroo. The check goes. The test of a fill is the employer's receipt mail.
5. **The app answers a visible challenge itself first.** It clicks the checkbox or drags the slider as a person does. It asks the candidate only after its own try fails. The README's captcha row records it ([section 18.2][s18.2]).

### 5.5 Ways to fill the form

The Applier reads each form through its accessibility tree and acts with CDP input ([ADR 0001][adr1], [section 5.8][s5.8]). The lab's comparison of the ways to fill, F1 to F5, of the 6 moments at which the model can answer, W1 to W6, and of which controls to act on is in [the lab's copy of this section][lab-s5.5].

**Code first, then the model (Requirement, [spec 11 R11.7][R11.7]).** Each page runs the code pass first: fixed handlers per field type and per known label, at $0. The code passes the fields it declines to the model, in 1 call per page. On the old app's 140 captured forms, code alone filled 135, a vision model filled 137 at $0.48 a form, and the 2 together beat either [[E25]][ev25-roadmapmd64phase3model].

Typing stays at the human-shaped pace ([section 7.1][s7.1]).

**A captcha on a form (Open, [spec 11 R11.20][R11.20]).** A run avoids most captchas with trusted input, no automation flags and a clean browser: 0 captchas came in 63 Greenhouse submits ([X36][ev-x36]). The app clicks a visible box or drags a slider itself first (rule 5 of [section 5.4][s5.4]). What follows a failed try is open: a solver service on the candidate's own key, at about $0.10 to $10 per 1,000 solves [[59]][r59], or the candidate after 1 notification.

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

A program sees a form in 1 of 7 ways, P1 to P7, from a survey of 23 outside agents and tools on 2026-11-05 ([[E42]][ev42]). [ADR 0001][adr1] chose P2 for the Applier.

**P2, the accessibility tree with refs.** The model gets each control's role, name and state, with a short ref such as `e5`. Playwright MCP [[84]][r84], agent-browser, Claude in Chrome's `read_page` [[83]][r83] and Stagehand [[85]][r85] read pages this way, and Playwright's docs rate a snapshot "Low" in tokens against "High" for a screenshot [[84]][r84]. P2 misses a control with no accessible name, and a ref goes stale when the page changes.

In the lab, P2 submitted 12 of the 12 [X52][ev-x52] runs where it had the form. With the accessibility tree, Sonnet, gemma4 and qwen3.6 each found 64 of 64 fields in [X46][ev-x46]. From a screenshot alone they found 80.2%, 71.9% and 31.3%.

The other 6 views, the ways to name a target and to decide each step, and every run behind them are in [the lab's copy of this section][lab-s5.8]. The honeypot names the lab found live are in [spec 11 R11.6][R11.6].

<!-- link targets -->
[s5]: #5-submitting-the-employers-form
[sm-10]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/submit-methods.md#10-why-forms-were-not-sent
[hub]: README.md
[n4]: README.md#n4
[s3.1]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#31-its-numbers
[s2]: README.md#2-what-the-candidate-needs
[ev4-readmemd43whoguardseac]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-18-stack-comparison/README.md#43-who-guards-each-ats
[r10]: https://geekflare.com/guides/ats-stats/
[x26]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md
[ev-x36]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-03-limits-and-facts/README.md#x36-the-unattended-batch-on-greenhouse
[ev-x42]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-ats-loop/README.md
[ev-x43]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-ats-loop/README.md#6-x43-the-agent-in-the-loop
[x12]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x12-off-the-shelf-agents.md
[x24]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x24-lever-captcha.md
[as48]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#as48
[s4.4]: finding-jobs.md#44-the-large-job-boards
[s15.6]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#156-x24-levers-captcha-and-who-clicks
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
[s7.1]: browser-and-safety.md#71-how-a-site-tells-a-person-from-a-program
[s5.5]: #55-ways-to-fill-the-form
[as7]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/docs/design/evidence.md#as7
[x29]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md#x29-required-questions-on-300-greenhouse-forms
[ev15-x26ownpathsubmitsmdx29]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md#x29-required-questions-on-300-greenhouse-forms
[values-items]: ../../VALUES.md#what-we-stand-for
[R11.5]: ../../specs/11-applier.md#r11-5
[R11.43]: ../../specs/11-applier.md#r11-43
[q-facts]: README.md#18-decisions-made
[q-pan-trust]: README.md#181-decisions-the-maintainer-made
[q-answer-memory]: README.md#18-decisions-made
[s13.3]: product-and-build.md#133-workspaces-in-v011
[s5.8]: #58-how-other-agents-see-a-form-and-act-on-it
[R11.7]: ../../specs/11-applier.md#r11-7
[ev25-roadmapmd64phase3model]: ../../../../finds-you-jobs/docs/internal/applier/roadmap.md#64-phase-3-model-rung-measured-the-vision-loop
[s5.4]: #54-missing-facts-decide-more-than-detection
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
[r84]: https://playwright.dev/mcp/snapshots
[r83]: https://gist.github.com/sshh12/e352c053627ccbe1636781f73d6d715b
[r85]: https://docs.stagehand.dev/v4/basics/act
[ev-x46]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-form-views-and-input/README.md#5-x46-which-model-finds-the-right-field-and-a-defect-in-x44s-screenshots
[ev-x52]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-real-runs/README.md
[ev-x63]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-20-browser-use-tools/README.md
[ev-learn]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-20-learnings-crate/README.md
[s18.2]: README.md#182-open-areas-and-the-options-in-each
[piedentity]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-25-piedentity/piedentity.md
[adr1]: ../../adr/0001-desktop-stack.md
[ledger]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-22-form-submit-methods/attempts.csv
[lab-s5.3]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/28ab337/coding-agent/docs/design/applying.md#53-the-apps-own-path-on-9-real-forms-x26
[lab-s5.5]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/28ab337/coding-agent/docs/design/applying.md#55-ways-to-fill-the-form
[lab-s5.8]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/28ab337/coding-agent/docs/design/applying.md#58-how-other-agents-see-a-form-and-act-on-it
[spec11-tests]: ../../specs/11-applier.md#6-tests
[R11.32]: ../../specs/11-applier.md#r11-32
[R11.6]: ../../specs/11-applier.md#r11-6
[s5.3]: #53-the-apps-own-path-on-9-real-forms-x26
