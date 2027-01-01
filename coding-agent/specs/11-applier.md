# Step 11: the Applier

## 1. Outcome

The goal ends here ([`VALUES.md`][values]). Autopilot takes a job the user wants, fills the employer's own application form with the user's real facts, attaches the tailored resume and the cover letter, crosses the account wall and the email verification, submits, and proves the submit by reading the page or the receipt mail. No step waits for the user's approval, and no screen carries a Submit button: with "Apply on its own" off, the candidate presses Apply now, which fills and submits in 1 go ([design section 18][decisions], the 2026-12-14 screen review). When something truly needs them (a CAPTCHA the policy can't clear), 1 notification says so, and the live view opens on that page.

The old app wired everything up to this step and submitted 0 of its 8 real tries ([design section 19][brief], "What the old app measured"). This spec carries what it measured, so the Rust app ships the engines that won.

## 2. Scope

**In.** Applicant details and the `extract` operation. The page observation. The 2 passes: the code pass, then the model pass for the fields it declines. Field handlers per control type, with read-back. Page classification and blockers. Multi-page forms. Attaching both documents. Submit with settle-by-reading. Accounts, Workday first, then the other enterprise families. Email verification through step 10. The CAPTCHA policy. Email-only applications as a draft. The liveness check before applying. The autopilot tick's apply half. Notifications. The run history. The benchmark. Live proof per ATS family.

**Out.**

- Easy Apply and LinkedIn-hosted postings: they need the LinkedIn session, so they're step 12's tasks T12.9 and T12.10, built on this step's engine.
- The outreach half of the autopilot tick: step 12.
- The chat agent's browser tools: step 13.

## 3. What the old app teaches

| Read | What it holds |
|---|---|
| [`docs/internal/applier/applier.md` sections 1][applier-1] to 6 | 23 Wants (the product's asks, Want 1 to 23), every Finding and Claim, the options, the open decisions with their gates. Want 21 (only the user's click submits) is overturned by old app D87 and D102 |
| [`docs/internal/applier/roadmap.md`][roadmap] | The phases, the blockers, and what landed 2026-08-16: the code pass at 135 of 140 forms, the vision model pass at 137 of 140 for $0.48 a form, the 2 together better than either |
| [`docs/internal/applier/STATE.md`][state], [`MAINTAINER-DIRECTIVES.md`][maintainerdirectives], [`window.md`][window] | Where the Applier stood, the maintainer's rulings, the 1-window-many-tabs model (old app D72) |
| [`docs/internal/applier/agents/workday-accounts.md`][workdayaccounts] | Workday: the account is step 1 of the wizard; stable `data-automation-id`s (`email`, `password`, `verifyPassword`, `createAccountCheckbox`, the `beecatcher` honeypot `input[name="website"]`); the 6-rule password policy (lowercase, uppercase, alphabetic, numeric, special, at least 8), rendered only after the field sees input; identity per tenant; Cloudflare on every tenant, no CAPTCHA seen; and the trap that wrecked the first run: setting a value in the DOM didn't reach the React form model, so a valid email read as empty |
| [`docs/internal/applier/agents/workday-forms.md`][workdayforms], [`external-corpus.md`][externalcorpus], [`field-survey.md`][fieldsurvey] | Workday's form steps, the open-source field's lessons, the field-type survey |
| `sidecar/packages/jobapplier/decide.py` | The code pass: a 118-rule table in document order, grounding from applicant facts, preferences and approved links through named derivers, honest declines, never a trap |
| `sidecar/packages/jobapplier/classifier.py`, `loop.py`, `executor.py`, `observe.py`, `submit.py` | Page classification (a CAPTCHA needs a second signal), the livelock guards, the field handlers (Ashby yes-or-no buttons, BambooHR button dropdowns, typeahead comboboxes, drag-and-drop uploads), the observation, the submit |
| `sidecar/packages/jobapplier/provenance.md`, `upstream/` | The observation core is Skyvern-derived (AGPL-3.0, pinned at `28db09cb59d2f3c15b1a8e1a8405f1a9eaa36ca3`), with per-file provenance |
| `docs/internal/applier/evidence/2026-08-16-fill-100/`, `2026-08-16-vision-fill-140/` | The 140 captured forms and both passes' batch scripts, the contact sheets, [`COMPARISON.md`][comparison] |
| `docs/internal/evidence/2026-10-16-fill-benchmark/` | The benchmark on real postings (BENCH-1), and its defect (it never set `FYJ_APPLY_DEV=1`) |
| `sidecar/app/registry/apply_op.py`, `applicant.py`, `autonomy.py`, `autopilot_op.py` | The apply operation, the location the form gets (old app D59), who may apply, the 30-minute tick |
| [`docs/internal/audit-2026-10-14.md` section 8.12][audit20261014-8.12] | G1 to G14, with their proofs and fixes |
| Old app D57, D58, D59, D66, D72, D75, D87, D99, D102, D103 | Applicant details required once; work authorization per country; the posting's location; which fields are required; 10 at once; what "in review" means; autopilot submits a clean fill; who runs live tests; what the app automates; how a feature is proven |

**Facts to carry** ([design section 19][brief], the 3 lessons): the engine that wins the benchmark is the engine that ships, and a test asserts the product path calls it; every document the app writes reaches the employer; the Applier isn't done until it submits on real forms, account walls and CAPTCHAs included.

**Defects never to copy** (Fact, audit section 8.12.1):

1. The 2 best engines had no caller outside tests; the product ran a 1-action-per-call text loop (F3, F4).
2. The cover letter was written and never attached (F5).
3. A CAPTCHA waited 180 s for a human, then blocked (F6).
4. No mail reader, no account creation (F7).
5. Values set on the DOM didn't reach a React form's state ([`workday-accounts.md`][workdayaccounts], the correction).
6. The benchmark ignored its own settings (BENCH-1's environment defect).

**Tests to sort.** The 140-form batch is a useful example: carry the captured forms as fixtures, with their provenance, and gate on them ([R11.10][R11.10]). `decide.py`'s 3 tests are product rules; its 118 rules are product content, carried as data with provenance. Where a rule declines a threshold, proficiency, AI-use or self-certification question, [R11.4][R11.4] overrides it. The loop's fake-browser tests test how the Python code was built; leave them.

## 4. Requirements

| # | Requirement | Label, source |
|---|---|---|
| <a id="r11-1"></a>R11.1 | Applicant details hold the facts a form asks that a resume doesn't. The name and location arrive from the master resume ([R11.2][R11.2]), and no application waits for the candidate to read or confirm them. Onboarding asks no applicant details. Casey asks each fact the first time a form asks it ([R11.36][R11.36]), and the answer fills every later form that asks it. Applicant details lists each fact that 2 or more forms asked, and the candidate can edit each one. A question about 1 application, such as "Who referred you?" or "Why this company?", stays in that application's history and never becomes a fact. The candidate may give a partial address on purpose. A question about the right to work gets only what the candidate said of that country. If they said nothing, a required question waits for them and an optional one stays empty. No rule and no model answers it, and an answer to a question that names no country counts only for the country of that job. If the posting names no country, as "Remote" does, the app does not know that country and never takes the candidate's home country for it. The answer then counts only for that employer's postings that name no country | Requirement, old app D57, D58, D66; maintainer 2026-12-14 (the screen review) and 2026-12-21, round 7 |
| <a id="r11-2"></a>R11.2 | The `extract` operation fills the applicant details from the master resume on each major resume save; it fills only empty fields, and never invents a value the resume doesn't state. It runs in its own lane, `extract` (cap 1), added here, or in `ai_requests` when the user asked | Requirement, old app `extract`, `profiler/types.py`, [`queueing.md` section 5.1][queueing-5.1] |
| <a id="r11-3"></a>R11.3 | A form's location field gets the posting's first resolved place, as exact as the posting names it: "India - Bangalore" is Bengaluru, and "US - Remote; New York City" is New York. An area such as "San Francisco Bay Area" is a place with no city, and its region is the one around it, or else its country is. An area that stands before another place is the first place, whatever mark is between them, so "Bay Area, New York" is the Bay Area. An area of several countries, such as EMEA, is no place. The field gets the user's own location only when the posting names no place, or names no city and the user lives in the country, the region or the area that it names. A field that asks for a city never gets the name of a country or a region, because a list of cities offers other places for it. The app takes an option of a list only when it names the place that the app means: the same city, by any name that the app knows for it, and around it only the region and the country that the city lies in. So "Brooklyn, New York" never becomes "Brooklyn Park, Minnesota". A list may write a smaller area between the city and its region, such as the district in "Puna, Una, Himachal Pradesh, IND". The app takes such an option when it starts with the city, names the region and ends with the country, and the list has no other option like it. If the app knows no city, or the list has no such option, Casey asks the candidate once for that place ([R11.36][R11.36]). The answer fills only later forms for the same place. A posting may name a place that the app does not know, or one that may be another one, such as "Cambridge". Then the field does not get the candidate's own location, and Casey asks for the place in the posting's own words. If the app knows no city, no model answers a question about where the candidate lives or works | Requirement, old app D59; [the lost city][location-city]; [the wrong cities][wrong-cities]; [the Lever form][lever-fill] |
| <a id="r11-4"></a>R11.4 | Every value records its source and its pass (code or model). A fact an employer verifies (work authorization, degrees, employers, titles, dates) comes only from the applicant details, the master resume or the tailored documents. A field for the name of an employer gets that name alone, with no job title and no dates. A saved fact goes only in a field whose whole question asks for that fact, in the unit and the currency of that field. A notice that is not whole in that unit goes in a text field as its parts, such as "4 weeks and 2 days". A number field gets no rounded notice: that question goes to the candidate. Where a field takes pay by the month or by the year, the answer says which. A choice of yes or no gets no amount, and the app asks for none because of it. The app never converts between currencies, and never writes 1 currency in a field that asks for another. It asks the candidate once for the amount in that currency, and keeps the answer for later forms. A question that asks for more than 1 fact gets all of them, or goes to the candidate. A question about the candidate's own pay or notice gets that fact under a heading about employment too. An answer about 1 job, 1 degree, 1 date or 1 other person goes in no other field. The answer to a field named only `Date` goes in no form of another employer. The candidate's own phone, email, street and postal code reach a form only by rule, and the app refuses each answer of a model that holds one of them, in a letter too. A rule writes them only where the section, the group and the label name nobody else. A section or a group names somebody else in 2 cases. In the first, its words name a past job, a degree or a person, such as a reference, an emergency contact, a supervisor or a relative. In the second, the form asked for the same kind of contact before it, and its words name neither the candidate, the application nor a contact. If 2 fields under 1 heading have the same words, the second one asks for somebody else's contact. A heading that names the application or the law, such as "Employment Application" or "Employment Eligibility", names nobody. An answer for a contact, a name or a date of somebody else keeps the heading in its saved question. If only the order of the form says that a contact is somebody else's, its answer goes to no other employer. A question about a high school gets a high school that the resume names, or it goes to the candidate. A model's answer that is a year needs a passage with that year. A menu of years for the start date goes to the candidate when the app has only their notice on file. A threshold or proficiency question gets the answer that keeps the candidate in the running ("yes" to 5+ years of Kafka with 3). "Did you use AI?" gets "no", and a self-certification box is ticked. A "Why us?" answer may draw on the company's public pages | Constraint, [`VALUES.md`][values] items 4 and 6; old app Wants 3, 4. For the employer's name, [the lost zero][zero-lost]. For a fact in the wrong field, [the wrong facts][wrong-facts]. For the currency, for the menu of years, and for the contact of someone else, the build manager's decisions, 2026-12-31 |
| <a id="r11-5"></a>R11.5 | A required field that needs a fact the candidate hasn't given pauses only that application, and Casey asks it in that application's thread ([R11.36][R11.36], [`13-chat-agent.md`][chatagentspec] [R13.16][R13.16]). The other applications go on. If the candidate told Casey to take the nearest guess ([R11.43][R11.43]), the field gets the nearest true answer the facts support, such as "Not known", and the form goes on to Submit. If the candidate takes over the form and enters the fact by hand, the app asks whether to save it, and saves it only on a yes. An optional field is left empty. A voluntary self-identification question with no answer on file gets "I don't wish to answer" when the form offers it. A question about the candidate's record gets only what the candidate said, and no rule and no model answers it. Such a question asks about a conviction, a security clearance, whether they may drive, whether they would pass a background check or a drug test ([design section 5.4][facts]), or whether an employer ended a job of theirs, as "Have you ever been discharged, or forced to resign from a position?" does. "Are you licensed to drive?" and "Do you have a clean driving record?" are such questions too. A question that only asks their consent to such a check gets "Yes". A question on what the job needs, such as "Does this job require a security clearance?", is not about the candidate, so a model may answer it. A question about the kind of work they look for, such as part time or full time, gets the job types of their search. While that search takes all 8 types ([R4.22][R4.22]), the candidate answers it. The search answers only a question that asks what the candidate wants. "Employment status?" and a bare "Work Type" do not ask that, so they go to the candidate | Requirement, old app D66, Want 5, [design section 2][brief-s2]; maintainer, 2026-12-21, round 7 |
| <a id="r11-6"></a>R11.6 | The Applier never fills a honeypot, never types a password except its own generated account password into an account form, and the model has no submit tool. A honeypot is a field hidden from a person, or a field whose name or label matches `hp_`, `honeypot`, `honey-pot`, `beecatcher`, `hpcsaf`, `leave-blank`, `resumator-resumetext-value` or `resumator-xml-value`. The check reads the name and the label as well as visibility, because a drawn `div` covers Oracle's and Workday's honeypots, so a check of the drawn box passes them ([X50b][x50b]). JazzHR names its real fields `resumator-*` too, so the check matches those 2 names only | Requirement, old app `decide.py` rails; [X50b][x50b]: live on BambooHR (`nickname_hpcsaf`), Breezy (`hp_7f2b`), JazzHR, Oracle's email gate (`honey-pot`) and Workday's create-account page (`website`, tagged `beecatcher`) |
| <a id="r11-7"></a>R11.7 | Each page runs the code pass first. The fields it declines or reports, and only those, go to the model pass in 1 call per page over the extracted field table, with a screenshot when the routed model takes images | Requirement, G2, old app roadmap section 6.4 |
| <a id="r11-8"></a>R11.8 | A test asserts the product's apply path calls the code pass, then the model pass, in that order | Requirement, [design section 19][brief] lesson 1 |
| <a id="r11-9"></a>R11.9 | Every value is typed or chosen with trusted input (`Input.*`) and read back from the page's own state after its change event; a value that doesn't read back is retried once, then reported. A field holds an option of a list only when it shows that whole option. A part of it is a guess: "Pune" stands in 3 of the 4 places that Lever's list offered, and 1 of them is in Manipur ([the recorded list][lever-fill]). The 1 exception is a phone code, because a menu of countries shows "+91" for "India +91". JazzHR's date field drops each letter, so the app types a date there as JazzHR's own calendar writes it, such as "2027-01-30" ([the date field][jazzhr-date]) | Requirement, old app defect 5 |
| <a id="r11-10"></a>R11.10 | CI fills the 140 captured forms with the code pass and gates at 135 or better with 0 honeypots filled; a model-pass run on the same forms (fake engine in CI replaying recorded plans, the real model in the benchmark) gates at 137 or better | Requirement, G2 |
| <a id="r11-11"></a>R11.11 | The tailored resume renders to PDF and attaches to its upload field. With resume tailoring off in Settings, the master resume attaches instead ([design section 5.6](../docs/design/applying.md#56-the-documents)). A form that asks for a cover letter, by an upload field or a text area, gets one written for that posting then ([`07-tailoring.md`][07tailoring] [R7.2][R7.2]): the PDF goes to the upload field and the text to the text area. A form that asks for none gets none | Requirement, G3, [design section 19][brief] lesson 2; maintainer 2026-12-14 (the screen review) |
| <a id="r11-12"></a>R11.12 | Before an apply runs, the posting's liveness is read when the last read is over 1 day old; a closed posting ends the run as `posting_closed`, with no spend | Requirement, G4 |
| <a id="r11-13"></a>R11.13 | Page classification finds: a form step, a login wall, an account-create form, an active CAPTCHA (a rendered challenge, a challenge iframe that isn't a `size=invisible` badge, an "I'm not a robot" control, or an interstitial title), a confirmation page, an error page, and a closed posting | Requirement, old app `classifier.py`, roadmap 6.1 |
| <a id="r11-14"></a>R11.14 | A multi-page form advances by its Next control; progress means the page state advanced. 3 redundant actions in a row on settled fields end the fill as `no_progress` | Requirement, Python livelock fix |
| <a id="r11-15"></a>R11.15 | A clean fill is: every required field filled and read back, both documents attached where asked, no blocker on the page. Applying has 1 switch, "Apply on its own", and no second switch for filling or submitting. Onboarding asks whether to turn it on, and Yes is the default ([`04-onboarding.md`][04onboarding] [R4.24][R4.24], maintainer 2026-11-04). With it on, autopilot applies to every job at or above the minimum score, and a clean fill submits with no click. With it off, the tick queues no apply, and a job is applied to only when the candidate presses one of the 2 apply buttons, each of which fills and submits in 1 go: Apply with referral after its wait of up to 2 days for a referral reply, Apply now at once (maintainer, 2026-12-15, the screen review, round 2). The app never fills a form and then waits: v0.1.0 has no Submit button anywhere | Requirement, old app D87, D102; maintainer 2026-12-14 (the screen review) |
| <a id="r11-16"></a>R11.16 | Submit's point of no return is the submit click. Its verify read is the confirmation page, else the employer's status page, else a receipt mail (step 10). The outcome is `sent`, `not_sent` or `unconfirmed`, settled per [design section 19.7, settle by reading][browser-5]. The card moves to Applied only on `sent` or the user's word. An `unconfirmed` run's detail also names the error its click ended with, such as `click_not_received` ([fault 23][faults]) | Requirement, [design section 19.7, settle by reading][browser-5], G6 |
| <a id="r11-17"></a>R11.17 | An account wall is crossed with no human step, and only when a form demands an account: 1 account per employer tenant, on the job-search email address. The app tries to create the account first and signs in when the ATS answers that it exists. It uses the 1 default password, and makes a site-specific password only when a site refuses the default. It verifies email from the mailbox, hands a phone 2-factor setup to the candidate, never signs out, and resets a failed password through the mailbox ([design section 5.2][brief-s5.2], maintainer 2026-11-09). Each password is kept in the keychain (`ats/<tenant host>`), the terms box ticked as a real checkbox, verification through `wait_for_verification`. A tenant's drafts are resumed, never recreated | Requirement, G7, old app Want 11 |
| <a id="r11-17a"></a>R11.17a | The app is the user's local password manager for ATS accounts. Every ATS password is encrypted at rest (the keychain), never in the database or a log. The keychain holds 1 default password, generated per install from characters most ATSs accept, and 1 exception per tenant that refused it. An ATS that shares 1 identity across employers gets 1 entry for that ATS. The user can see and copy each account's email and password, to sign in for assessments | Requirement, maintainer 2026-10-19 |
| <a id="r11-18"></a>R11.18 | A verification link opens only when its host is on the ATS list, it's under 1 hour old, and it matches a run the app started; it opens in that run's own tab. A code is typed by the code pass, never by the model | Requirement, old app roadmap Phase 4 |
| <a id="r11-19"></a>R11.19 | The account ledger agrees with the mailbox: each account records when it was created and verified, and a sign-in that fails marks it `unknown` until a check settles it | Requirement, [`workday-accounts.md`][workdayaccounts] correction |
| <a id="r11-20"></a>R11.20 | At a CAPTCHA, the run first keeps the challenge rate low (trusted input, no automation flags, [design section 19.7, the CDP client][browser-1]). Cloudflare's "Verify you are human" box is clicked by the run itself, with human-shaped input, found through CDP's DOM tree with `pierce`, and never stops to ask (Decision, maintainer, [design section 4.4][boards]). When a challenge shows, a paid solver service on the user's own key solves it (every standard service: 2Captcha, CapSolver, Anti-Captcha and their peers; the key is entered in Settings, AI providers, like an LLM key), with no human step, and each solve's price lands in the cost ledger. Only when no solver key is set, or the solver fails, does the run park as `waiting_for_user`, open the live view on the page, and send 1 notification. Built so far: a CAPTCHA that shows once the form is filled, or after the click on Submit, parks the run with its page open. The candidate opens the live view, takes control, solves it and hands back. The hand back is their word that it is solved, and the app presses Submit next. The run's row reads `submitting` while the candidate has the page, because they may press Submit. A crash then ends as `unconfirmed`, and the app sends nothing twice. Not built: the solver, the click on Cloudflare's box, the notification, and opening the view for the candidate | Requirement, maintainer 2026-10-18 ([Q-CAPTCHA][q-captcha]) |
| <a id="r11-21"></a>R11.21 | A posting whose only path is email gets 1 LinkedIn message with the tailored resume, to the poster or to a recruiter at the employer, counted in the same limits as a referral ask. The app never sends mail from the candidate's address. If LinkedIn is off, or no one at the employer can be messaged, autopilot skips the job and the card reads "Email only. The app sends no mail", with the address | Decision, maintainer, 2026-12-20, the screen review, round 6 |
| <a id="r11-22"></a>R11.22 | The autopilot tick runs every 30 minutes. With "Apply on its own" on, it takes open jobs at or above the minimum score (a slider from targeted to broad, 75 by default, maintainer 2026-12-14) with no card, runs `jobs.apply` for each, and queues its apply, with no daily cap: the app never throttles its own applications. It waits up to 2 days for a referral reply, a setting ([design section 18.1][q-referral-wait], Q-REFERRAL-WAIT) | Requirement, old app `autopilot_op.py`, D87 |
| <a id="r11-23"></a>R11.23 | With "Apply on its own" off, the dispatcher refuses an `apply.start` from the schedule or from Casey, and allows the candidate's own Apply with referral and Apply now. `apply.submit` runs only inside an `apply` operation the dispatcher let through, so no caller submits a form the app didn't fill in the same run | Requirement, [design section 13.1][chatagent-3]; maintainer 2026-12-14 (the screen review) |
| <a id="r11-24"></a>R11.24 | Notifications: 1 place for what needs the user (a parked run, an account wall the code can't cross, an unconfirmed submit, a dead mail login, the degraded boot), coalesced to 1 row per kind per day, aiming at fewer than 5 a day | Requirement, G11, old app D67 |
| <a id="r11-25"></a>R11.25 | The run history answers "what went out, what needs me, what failed and why" for every apply run | Requirement, G12, Want 17 |
| <a id="r11-26"></a>R11.26 | A run that survives a restart: an interrupted run resumes from its page if its profile's tab is gone, by reopening the posting and refilling; a submitted one never runs again | Requirement, old app Want 16 |
| <a id="r11-27"></a>R11.27 | Up to 10 runs are open at once, as tabs of the 1 browser profile, at most 1 per origin. In v0.1 only 1 run types at a time. v0.2 tests typing into more than 1 ([`spec.md`][tasks] row B19) | Decision, maintainer, 2026-11-03 and 2026-11-04 ([Q-APPLY-PARALLEL][q-apply-parallel]), step 9 [R9.2][R9.2] |
| <a id="r11-28"></a>R11.28 | An irreversible submit never runs twice: a run whose submit ended `unconfirmed` runs its verify read before anything else | Requirement, [design section 19.7, settle by reading][browser-5] |
| <a id="r11-29"></a>R11.29 | A form section that lists past jobs or degrees, such as Workday's My Experience step, gets 1 entry per employer and per degree from the master resume: title, employer, place and dates, each read back. If the resume holds the facts and the section stays empty, the fill isn't clean, even where the form marks the section optional | Requirement, [X26][x26]: the NVIDIA Workday application of 2026-10-27 went in with Work Experience and Education blank |
| <a id="r11-30"></a>R11.30 | A form that asks the candidate to sign, such as an NDA by typed name, an attestation that every answer is true, or a disability form's name and date, is signed in the candidate's name, a line that the form marks as optional too. Each field gets what it asks for. A line that asks for the name gets the full legal name, and a line that asks for the name and the date gets both. A date field beside a signature gets the date of the submit. A field named only `Date` is beside a signature only when the field right before it, on the same page and in the same section, is a line to sign. So the candidate gives the date when another field is between the 2, and when the line to sign ends a page and `Date` starts the next one. The words of a group around it are the question, so in the group `License Expiration` it is not beside a signature. A field or a group whose name asks for the day of the form, such as `Today's Date`, needs no line to sign. A date of birth, an expiry date, a start date or a date of service is a fact of the candidate, and never gets the date of the submit by this rule. No field gets a date that it did not ask for. This rule answers a line to sign, and never a learned answer of [R11.33][R11.33], so no old date goes out. When the app does not know both the first and the last name, the run stops and asks the candidate to add their full legal name in Applicant details. It keeps no text for the line, and the next run signs from that fact. A field to sign that takes no text, such as a list, gets the candidate's own answer when no rule answers it. A line to sign never goes to a model. The app keeps a screenshot of each signed section with the application, and the candidate sees each one in the application's record | Decision, maintainer, [Q-SIGN][q-sign]. What each field gets, the optional lines, no learned answer, no model, a name of which the app does not know both parts, and which date is beside a signature: decision, manager, 2026-12-31 |
| <a id="r11-31"></a>R11.31 | The app writes every answer, document and choice for a form into the database before it opens the form's page. On Greenhouse it reads the questions from the public Job Board API. Elsewhere it reads them on a first visit and keeps them per employer tenant. A question the stored set doesn't cover goes to the model in 1 call, and its answer joins the set | Requirement, [design section 5.5][fill] |
| <a id="r11-32"></a>R11.32 | Before the submit click, the run reads the live page for every required field that the page shows empty, whatever the app put in it, every consent box the plan doesn't list, and every field whose read-back differs from the plan. Any of them stops the click and names the field. So does a file that the run put in and the page does not show, also when the form marks its field optional or has taken the field away. The page shows a file when it draws the file's name, or when a file input that a person can see holds the file. A hidden file input that holds it proves nothing. A menu holds only the answer that its own box shows, and never the answer of a menu beside it. The run reads each menu that the page draws, an answered one too, and a menu that shows more than the plan differs from it. Boxes are 1 question when they are choices, and that question is filled once 1 of them is ticked. Required boxes that each state a consent are 1 question each, whatever name the form gives them, and each gets its own tick. A choice that the page draws over a radio or a box of the browser is 1 question with it, and its options are the words that the page shows. A field is required when the page says so on the field, in its words, or on an input that it hides in the same question. The question list from an API is a plan, never a proof that the form is complete | Requirement, [X36][x36]: all 14 failed first tries sat in parts of the page that Greenhouse's API doesn't describe, and each stopped before the click. For the file, [the lost resume][resume-lost]. For the empty field, [the lost zero][zero-lost]. For the menu and the boxes, [the wrong facts][wrong-facts] |
| <a id="r11-33"></a>R11.33 | The app keeps every question and every answer per workspace, in 2 layers: facts, then learned answers. The lookup order is: a learned answer from the same employer, a learned answer to the same normalized label, a fact the label maps to, then the model. A model's answer joins the learned layer. The candidate edits every row in 1 table, and an edit applies to the next form. A line to sign skips the learned layer ([R11.30][R11.30]). No answer crosses workspaces, and v0.1 has no country packs | Decision, maintainer, 2026-11-04, [design section 5.4][facts] (Q-ANSWER-MEMORY). The line to sign: decision, manager, 2026-12-31 |
| <a id="r11-34"></a>R11.34 | Identification documents, such as the PAN card, go only to an employer whose form is on its own domain or on a known ATS: Greenhouse, Lever, Ashby, Workday, SmartRecruiters or SuccessFactors. It never goes to a staffing agency or a free form builder. When unsure, the run stops and asks the candidate. The app counts, per fact, how many employers ask for it, and shows the count | Decision, maintainer ([design section 18][decisions], Q-PAN-TRUST and Q-FACTS) |
| <a id="r11-35"></a>R11.35 | A page that says the candidate already applied to this job is a settled outcome, "Already applied", never a failure to retry. The card moves to Applied with that page's screenshot as evidence | Requirement, [design section 13.3][ws] |
| <a id="r11-36"></a>R11.36 | A question the candidate answered is never asked again in v0.1.0. The answer joins the learned layer of [R11.33][R11.33] and fills every later form that asks the same normalized question. A question whose field takes several options keeps each option the candidate ticks, and a later form with the same question and the same list gets them all ([the options][box-options]). A question asked for the first time pauses only that application, and Casey asks it once. If a form's list has no option for the candidate's answer, as after a typing error, that form does not count it as an answer: the app says that the list does not offer it, and Casey asks again, on an optional field too. The new answer replaces the old one, and the app never takes a similar option. In v0.1.1, an answer that can go stale, such as "Nobody I know works at Bosch", is asked again for a new role at that employer after a set time | Decision, maintainer, 2026-12-20, the screen review, round 4. The optional field: decision, manager, 2026-12-31 |
| <a id="r11-37"></a>R11.37 | The notice period is stored as 4 facts, asked together: serving notice now (yes or no), the last working day if yes, the notice length in days if no, and whether it can be bought out and to how many days. A form's own wording, such as "60 days, buyout to 30" or a date, is written from those facts. While serving, the app stores the last working day and never a count of days: each form gets the days left, counted on the day it is filled (Decision, maintainer, 2026-12-20, the screen review, round 5) | Decision, maintainer, 2026-12-20, the screen review, round 4 |
| <a id="r11-38"></a>R11.38 | "Were you referred by an employee?" is answered per application, never from Applicant details. The answer is No, unless this job's referral record holds a LinkedIn connection who said yes to a referral for this job, or a person outside LinkedIn whom the candidate entered for this job with their permission. Then it is Yes, with that person's name. A text field that asks only for the name of that person takes no "No". Without a record it gets "N/A" when the form requires it, and stays empty when the form does not. The application's history shows the answer and the record it came from | Decision, maintainer, 2026-12-20, the screen review, round 5 |
| <a id="r11-39"></a>R11.39 | The notice facts of [R11.37][R11.37] have 3 states: not working (available now), working with a notice length (a number with days, weeks or months, and a rule: none, end of month, or end of quarter), and serving (the last working day). The earliest start date is computed from them on the day each form is filled. After the last working day passes, forms get "available immediately", and Casey asks nothing. If the profile's graduation month is still ahead, the earliest start is the first day after it | Requirement, [personas, round 6][personas] |
| <a id="r11-40"></a>R11.40 | Expected pay is stored per target country, in that country's currency, gross per year. It is the same value as Discover's pay floor ([`04-onboarding.md`][04onboarding] [R4.11][R4.11]), so a change in either place changes both. Current pay, which Indian forms ask as current CTC, is a separate fact ([R4.33][R4.33]). In Australia it is the base, and forms that ask for a package get the base plus the super rate of that year. Casey asks it once, at the first form from that country, and each form's wording, such as "18 LPA" or "EUR 85,000", is written from it | Requirement, [personas, round 6][personas] |
| <a id="r11-41"></a>R11.41 | My resume has an Other files list: certificates, transcripts, reference letters and portfolio PDFs, each with a kind. An upload field for one of those kinds gets the file of that kind. A required upload with no file of its kind is a first-time question ([R11.36][R11.36]). A photo field gets a photo only if the candidate added one, and no resume the app writes carries a photo | Requirement, [personas, round 6][personas] |
| <a id="r11-42"></a>R11.42 | A free-text question, such as "Why this company?", "Why are you leaving?" or "Describe a project", is written by the model from the master resume, the applicant details and the posting, within the form's length limit. It passes the fact gate of [R7.18][R7.18], and the application's history keeps the answer. A reason for leaving is a fact: Casey asks it once, and the model only words it | Requirement, [personas, round 6][personas] |
| <a id="r11-43"></a>R11.43 | The candidate can tell Casey to take the nearest guess for the rest of 1 application or for the rest of the round. A round is the jobs in Up next when the candidate says it. While the instruction holds, a first-time question gets the nearest true answer the facts support, and Casey lists each guess in that application's thread after the submit. A guess never becomes a fact. The instruction ends with that application or that round | Decision, maintainer, 2026-12-21, the screen review, round 7 |
| <a id="r11-44"></a>R11.44 | An optional box on a form, such as a talent pool, job alerts or marketing mail, is the candidate's choice. Casey asks the first time a form shows each kind, and the answer fills every later box of that kind. The kinds are the employer's future jobs, job alerts, marketing mail, and text messages. A menu that takes a yes or a no to one of them is the same choice, also when the form requires an answer. No rule and no model answers it. A required consent box is ticked as [R11.32][R11.32] says | Decision, maintainer, 2026-12-21, the screen review, round 7 |
| <a id="r11-45"></a>R11.45 | Autopilot applies through a job board's own apply form when the posting has one, such as Naukri's Apply, Indeed's apply or Seek's Quick apply. It runs in the app's browser with the candidate's board account, 1 application at a time with Easy Apply's pacing ([`12-linkedin-plugin.md`][12linkedin] [R12.19][R12.19]). It settles by reading the board's own applied state, and the application joins Applications like any other | Decision, maintainer, 2026-12-21, the screen review, round 7 |
| <a id="r11-46"></a>R11.46 | While the setting `stops_before_submit` is on, each run is a test run. The app fills the form, takes its picture, and ends the run as `failed` with the code `stopped_before_submit` where it would press Submit. The setting changes only while no form is on its way. At another time `settings.update` fails with `form_on_its_way`. So the saved setting says of a whole run whether it is a test, also after a restart. 2 layers keep the form unsent, because no list of buttons is ever complete. **The press.** 1 function reads the setting before each act that can send a form, and refuses the act with `stopped_before_submit`: the press on Submit, a press of Enter, a click of Casey's, which stays off for now ([R13.19][R13.19]), and the candidate's "Take control". The press on Submit asks it in the write that records the press. So a test run also ends at a list that looks up a word on Enter, as Workday's do. That is the expected end of a test run, so no screen calls it a failure. The application says "The test run ended before Submit.", "This is a test run, so the app did not send the application." and "The app was started for a test, so it never presses Submit." Its state is `tested` ([`ui.md` section 4.5][ui-4.5]). **The request.** From the app's first write in the form, Chrome holds back each request that can carry the form out, whatever it says ([R9.16][R9.16]). So a button that the app takes for "Next", or a page that saves or sends by itself, sends only what [section 5.7](#57-what-a-test-run-leaves-open) lists. **What a test run can't fill.** A form can need such a request for a field: it uploads the resume at once, or it asks its server with a POST what a list offers. The app fills all other fields. The run then ends as `failed` with the code `request_held_back` and a picture. Its detail counts the fields and names each one that is not filled, such as "filled 17 of 19. A test run held back a request of each other field: Resume; Country". The app asks the candidate nothing about such a field. It can't tell whether the request was the cause, so it also names a field that would have failed in a real run too. A field that failed with no request held back ends the run by its own code ([R11.32][R11.32]). When "Next" opens no page and Chrome held back a request for it, the run ends with `request_held_back` too. An "Add" button that needs a held-back request opens no new entry. The run does not count that, and only the record shows the request. A field counts as filled when the page shows its answer, also when Chrome held back the request that saves it. `held back.json` in the folder of the run's pictures lists each held-back request, and no body. **What stays open.** The setting is for test runs. It lowers the chance of a send, and it does not rule one out: [section 5.7](#57-what-a-test-run-leaves-open) lists each way that is still open. At a CAPTCHA the run ends as `blocked` with `captcha_shown`, because nobody can take the page to solve it. The setting holds for every run of the data folder, those of autopilot included, where No sending ([R13.18][R13.18]) holds for the runs of 1 chat. It is off by default. The data folder keeps it. Casey can't change it, and no screen shows it. The run script turns it on at each launch and reads it back from the running app, so no click of the script can send a form. `launch --submits` leaves it off, for a submit that the maintainer allowed. Its verb `apply` reads the setting again right before it starts the form, so a build that lacks the setting opens no live address | Decision, manager, 2026-12-31, after [2 presses that nobody allowed][smarsh-pressed] |

## 5. Design

### 5.1 Migration 0009

```sql
CREATE TABLE applicant (
  id           INTEGER PRIMARY KEY CHECK (id = 1),
  facts        TEXT NOT NULL DEFAULT '{}',     -- JSON, read whole by the Applier: name, location, email, phone, links, education, the optional fields
  work_auth    TEXT NOT NULL DEFAULT '[]',     -- JSON list of {country, status}, read whole
  filled_by    TEXT NOT NULL DEFAULT '{}'      -- JSON: field -> 'extract' | 'user', read whole
);
INSERT INTO applicant (id) VALUES (1);

CREATE TABLE apply_runs (
  id                  TEXT PRIMARY KEY,
  application_id      TEXT NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
  operation_id        TEXT,
  retry_of            TEXT,
  origin              TEXT NOT NULL,           -- the form's origin; R11.27 allows 1 run per origin
  status              TEXT NOT NULL CHECK (status IN ('queued','filling','waiting_for_user','submitting','submitted','not_submitted','unconfirmed','blocked','failed','cancelled','interrupted')),
  blocker_code        TEXT,
  source_url          TEXT NOT NULL,
  final_url           TEXT NOT NULL DEFAULT '',
  resume_document_id  TEXT REFERENCES documents(id),
  cover_document_id   TEXT REFERENCES documents(id),
  fields              TEXT NOT NULL DEFAULT '[]',   -- JSON: {label, kind, pass, source, ok, note}, values never stored
  screenshots         TEXT NOT NULL DEFAULT '[]',   -- JSON: paths under <data>/apply_runs/<id>/
  evidence_channel    TEXT CHECK (evidence_channel IN ('page','status_page','mail','user')),
  evidence_ref        TEXT,                    -- the confirmation URL, or the mail signal id
  started_at          INTEGER NOT NULL,
  ended_at            INTEGER
);
CREATE INDEX ix_apply_runs_application ON apply_runs (application_id, started_at);
CREATE INDEX ix_apply_runs_status ON apply_runs (status, started_at);

CREATE TABLE ats_accounts (
  id           TEXT PRIMARY KEY,
  tenant_host  TEXT NOT NULL UNIQUE,         -- 'acme.wd5.myworkdayjobs.com'
  family       TEXT NOT NULL,                -- workday | icims | oracle | successfactors | taleo | …
  email        TEXT NOT NULL,
  status       TEXT NOT NULL CHECK (status IN ('creating','needs_verification','active','unknown','failed')),
  created_at   INTEGER NOT NULL,
  verified_at  INTEGER,
  last_signin_at INTEGER
);

CREATE TABLE notifications (
  id          TEXT PRIMARY KEY,
  kind        TEXT NOT NULL,                 -- run_parked | account_wall | submit_unconfirmed | mail_auth_failed | degraded_boot | (step 12) linkedin_wall
  day         TEXT NOT NULL,                 -- 'YYYY-MM-DD' local, for coalescing
  count       INTEGER NOT NULL DEFAULT 1,
  last_subject_id TEXT,                      -- the run, account or operation to open
  created_at  INTEGER NOT NULL,
  read_at     INTEGER,
  UNIQUE (kind, day)
);

ALTER TABLE settings ADD COLUMN autopilot_min_score INTEGER NOT NULL DEFAULT 75;   -- R11.22
ALTER TABLE settings ADD COLUMN stops_before_submit INTEGER NOT NULL DEFAULT 0 CHECK (stops_before_submit IN (0, 1));   -- R11.46

INSERT INTO schedules (id, kind, interval_minutes, next_due_at, enabled)
VALUES ('<a fixed UUIDv7 written in the file>', 'autopilot', 30, 0, 1);   -- with every switch off, a tick queues nothing
```

`mail_signals.apply_run_id` (step 10) gains its meaning here; a run's cost is the sum of its operation's `llm_calls`, never a stored copy.

### 5.2 The engine

`crates/applier` (a new crate: it's the largest single job in the app and has its own fixtures and tests):

| Module | Job | From |
|---|---|---|
| `observe` | The page's interactive elements as a table: id, control type, label (from `<label>`, `aria-*`, nearby text), required-ness per family, options, current value, visibility, honeypot signals. Runs in an isolated world ([design section 19.7, the CDP client][browser-1]). Boxes and radio buttons are 1 question when they share a name or stand in the same `fieldset` or ARIA group. Boxes that share neither are also 1 question in 2 cases. In both, the smallest element that holds 2 or more boxes and words above them holds no other kind of control. In the first case the boxes are 1 "Yes" and 1 "No" ([the Yes and No boxes][yes-no-boxes]). In the second case the words above carry the form's required mark ([the sets of boxes][box-sets]). Such a question takes its text and its required mark from the words above the boxes. A set of boxes takes each option that is true. It takes 1 answer when 1 option says yes and 1 says no, such as "Yes, I can" and "No, I cannot". 1 set can hold 2 questions. Words between 2 boxes begin the next question when they are no box's label, the 2 boxes share no name, and each question then has 2 or more boxes. The next question is required when the set is or when its own words carry the mark. A help text under each option begins none. "Required" that the form writes for screen readers alone is a required mark and no word of the label. The first option of a drop-down is no answer when it has no value or says "No answer", as JazzHR's "-- No answer --" does ([the empty option][empty-option]). Neither the candidate nor a model sees it as a choice | Translated from the old app `observe.py` and its Skyvern-derived `upstream/` core, with a provenance note per file (AGPL-3.0, Skyvern pin `28db09c`) |
| `classify` | [R11.13][R11.13] | Old app `classifier.py` |
| `rules` | The code pass's 118 rules as data (`rules.toml`: match on label patterns and control type; ground from a named source; decline when it can't), plus the derivers | Carried from old app `decide.py` with provenance |
| `passes` | Per page: code pass over every field, then 1 model call for the declined and reported fields ([R11.7][R11.7]), each answer checked against its cited source ([R11.4][R11.4]) | New; the model prompt carried per [Q-PROMPTS][q-prompts] |
| `act` | 1 handler per control type: text, text area, native select, typeahead combobox, radio group, checkbox, yes-or-no buttons (Ashby), button dropdowns (BambooHR), date, file upload (input and drag-and-drop zone). Each types with trusted input and reads back ([R11.9][R11.9]). A file waits until the page that holds its field has asked the network for nothing for 500 ms, at most 20 s ([the lost resume][resume-lost]). JazzHR, the system behind applytojob.com, hides its file input until a press on "Attach resume", so the app presses that button first ([the attach button][attach-button]) | Old app `executor.py`'s handlers |
| `accounts` | The Workday driver; then 1 driver per enterprise family as each is measured | Old app [`workday-accounts.md`][workdayaccounts] |
| `submit` | Finds the submit control, runs it inside `browser::settle` with the 3-step verify read ([R11.16][R11.16]) | Old app `submit.py`, [design section 19.7, settle by reading][browser-5] |
| `bench` | The benchmark binary ([section 5.6][s5.6]) | Old app BENCH-1, fixed |

### 5.3 The `apply` operation

Kind `apply`, lane `apply`, priority 0, profile per [R11.27][R11.27]. Input: application id. The run:

1. If the last attempt ended `unconfirmed`, run the verify read first ([R11.28][R11.28]).
2. Check liveness ([R11.12][R11.12]). A required fact that the store lacks pauses only this application, and Casey asks for it ([R11.5][R11.5]).
3. Wait for the tailored resume (its operation), up to 10 minutes; render it to PDF through step 7's PDF profile. A page that asks for a cover letter queues `cover` and waits the same 10 minutes ([R11.11][R11.11]).
4. Build and store the plan of answers ([R11.31][R11.31]).
5. Open the posting in the run's own tab; follow Apply to the form. On a cookie banner, press the button that gives away least, then wait at most 2 s until the banner is gone. A banner that stays ends the run with `banner_stays`, because it can cover the form. A second press on a banner that fades out misses it ([the attach button and the banner][banner]).
6. Loop per page: classify; on an account wall, cross it ([R11.17][R11.17], [R11.18][R11.18]); on a CAPTCHA, follow [R11.20][R11.20]; on a form step, run the 2 passes, act, read back, advance ([R11.14][R11.14]).
7. At the form's last page, the live-page read runs ([R11.32][R11.32]). A clean fill submits at once ([R11.15][R11.15], [R11.16][R11.16]); the switch was checked when the operation was queued ([R11.23][R11.23]).
8. Record fields, screenshots (1 per page, full page, under `<data>/apply_runs/<id>/`), the outcome and the evidence.

Step deadlines: 90 s per page action (old app AS-13), the run's whole budget 20 minutes, both through the browser host's deadlines. A form that wants a mailed code keeps its page open. The app looks for the mail in the connected mailbox for 3 minutes ([R10.10][R10.10]). If no code comes, or no mailbox is connected, the candidate has 20 minutes to type it. After a code that the page refuses, the candidate has 20 minutes for the next one. The candidate can take the page meanwhile and type the code there. If they hand it back with no code in it, the app starts to look for the code again.

### 5.4 Actions

| Action | Cost, reversibility | What it does |
|---|---|---|
| `applicant.get`, `applicant.save` | Free, Read / ReversibleWrite | [R11.1][R11.1] |
| `apply.start` | Application, ReversibleWrite (the fill leaves nothing on the employer's side until submit) | Queues `apply`. This is Apply now, and the autonomy rule of [R11.23][R11.23] runs here |
| `apply.take_over` | Free, ReversibleWrite | Marks a form as the candidate's, after "Finish it yourself". No answer and no restart sends it. `apply.start` takes the mark away. While a run is queued or goes on, the action fails with `form_on_its_way` and changes nothing |
| `apply.submit` | Application, Irreversible | The run's own submit click, inside the `apply` operation ([R11.23][R11.23]) |
| `apply.code` | Application, Irreversible | Gives the open form the code that its site mailed to the candidate. The run types it and submits again ([R11.18][R11.18]) |
| `apply.mark_submitted` | Free, ReversibleWrite | "I submitted it" on a run the user finished by hand: evidence channel `user` |
| `apply.cancel` | Free, ReversibleWrite | Cancels before submit; after the point of no return, the settle rule runs |
| `apply.runs`, `apply.run` | Free, Read | The history ([R11.25][R11.25]), 1 run with its fields and screenshots |
| `apply.steps` | Free, Read | What the newest run did, does now and does next, as 1 list ([section 5.5][s5.5-steps]) |
| `accounts.list` | Free, Read | The account ledger, without passwords |
| `notifications.list`, `notifications.read` | Free, Read / ReversibleWrite | [R11.24][R11.24] |
| `autopilot.settings.get`, `autopilot.settings.set` | Free, Read / ReversibleWrite | Switch, minimum score |

The autonomy rules for `apply.start` and `apply.submit` ([R11.23][R11.23]) are the first entries in the dispatcher's rule table (step 1 [R1.4][R1.4] then holds a real rule).

### 5.5 The UI

- **Settings, Applying**: 1 switch, "Apply on its own", with its consequence in 1 line ("Applications go out under your name, with no click, for every job at or above your minimum score"); minimum score; "Location on your documents" (shared with Documents, old app D70); the account ledger (tenant, email, status, created); and a link to Applicant details.
- **Settings, Applicant details**: its own section, listed after Applying, because 26 answers in 2 tables don't fit a pane of switches (Decision, maintainer, 2026-12-14, the screen review). It holds the [R11.1][R11.1] facts, and the table of what each form asked, what the app answered and where that answer came from ([R11.5][R11.5], [R11.33][R11.33]).
- **The card's apply segment and detail**: "Review and send", which names what goes out and to whom before the run starts ([`ui.md` section 8.3][ui-8.3]), the run's live state, "Watch" (opens the live view), the fields with their source and pass, the screenshots, the evidence, "I submitted it", Retry.
- <a id="s5-5-steps"></a>**Built today, steps.** `apply.steps` answers with the steps of the newest run, for the step log of the live view ([`ui.md` section 4.6][ui-4.6]).
  - Table `run_steps` keeps what the run did and when: it opened the form, turned to a page, gave the page to the candidate and got it back, met a CAPTCHA, pressed Submit, saw the form stay open, was asked for a mailed code, and typed it. The code that did the thing writes the row. A press that the app took back leaves no row, and a page has 1 row, however often the app reads it. If the candidate takes the form before the app read it, the first page that the app reads is page 1.
  - `form_answers` keeps each answer, its source and, in `filled_at`, when the page held it. The run writes each answer as soon as the page holds it, so a stop in the middle of a page keeps the marks. It writes all that it decided before it asks a model or the candidate. A field that it saw and has not decided on is in the record too, as `planned` with the source `left_empty`. `apply.steps` lists that field with no source, and the card does not list it. What the candidate types while they have the page gets no time.
  - The fields of the page on the screen come from the run's own plan in memory. They are in the order that the app fills them: the files, the checkboxes, then the rest from the top down.
  - Only the code that did a step says that it is done. The step that an ended run was at says how the run left it: `stopped` after a stop, a quit or a crash, `waiting` if the run asked the candidate or nobody knows whether the form went out, and `failed` after any other end. A run that sends nothing and came up to Submit did all of its steps, and so did a test run that the switch "Stop before Submit" ended there.
  - Between the opened form and the first page that the app read, the run is at page 1, with no fields yet. A stop there says that page 1 was stopped.
  - After the press, the press is the step that goes on until the app read what became of the form, also when the candidate took the page and gave it back.
  - A planned step is there only because the code will do it. The list never says how many pages a form has, because no form tells the app. If the page shows no button yet, 1 row says "Next page or Submit". A run that sends nothing ends at "Stop before Submit". Once the form may be out, nothing is planned.
- **Built today.** `applications.list` and `applications.get` answer with `form`, the state of the newest try, and `open_questions`. The core computes both on each read. Table `run_questions` (migration 0039) keeps which questions each run asked, in the form's order, so 1 question that 2 forms asked counts for both. [`ui.md` section 4.5][ui-4.5] has the words.
- **Built today, answers.** `applicant.answer` keeps the answer and queues, in 1 write, each application whose newest run waited for that answer alone. It queues none that the candidate took over, stopped or archived, and none with a resume older than My resume. Its own `sends` names the employers whose form that save sends, read in the same write. If a run ends after the candidate answered all that it asked, the write that ends its operation queues the form again. The form goes on as its last run was, so a form that was only filled ([R13.18][R13.18]) is only filled again. An answer that Casey brings sends a form only when Casey may apply by itself ([R13.6][R13.6], [R13.18][R13.18]), and else the form is only filled. `apply.get` and `applicant.get` name in `sends` the employers that an answer sends to. `apply.get` answers with `questions`, what the newest run asked, in the form's order. Migration 0040 adds the refused answer and the form's words to `run_questions`. In migration 0041 a question is its words, its kind of answer, its list of answers and its place among the same words in 1 form, and only the candidate changes its answer. `run_questions` says what each form still waits for: a question with no answer, or with the answer that this form refused. A required box is ticked, whether it asks for consent or certifies something ([R11.4][R11.4], [R11.44][R11.44]). A box about the right to work, a visa or citizenship gets the candidate's own answer, or it is a question. [`ui.md` section 8.5][ui-8.5] has the words.
- **The runs panel** from the Applications header: today's counts (sent, need you, failed) and the run list grouped by those 3, each with its reason in plain words.
- **Notifications**: a bell in the sidebar footer with the unread count; a panel listing rows by kind with their action.
- **Casey's chat footer** states the "Apply on its own" setting ([`ui.md` section 2][ui-2]).

### 5.6 The benchmark

`cargo run -p applier --bin bench -- <postings.json>` runs the shipping `apply` operation, in fill-only mode with a sample applicant (the run stops before submit, by a bench flag the dispatcher honours only in the bench binary), over up to 60 live postings: 10 each for Greenhouse, Lever, Ashby, Workday, SmartRecruiters, and 1 mixed set (Workable, BambooHR, Breezy, iCIMS). It runs the liveness check first, and writes `results.json`: family, end state, blocker, fields filled of required, wall time, dollars, final screenshot. A [`README.md`][readme] holds the reach table by family; its numbers are re-derived from `results.json` before anyone quotes them. Submitting with sample data is never done: that would be a false application (old app BENCH-1's recommendation).

### 5.7 What a test run leaves open

[R11.46][R11.46] keeps a form from the employer with 2 layers. A person who starts a test run on a live form accepts that these ways are open. "Tested" says that a script of ours used the way on the recording of NICE's form, against a server on the same computer ([scripts and results][held-back]).

- **Before the app's first write, everything goes out.** This is the load of the page, the click on "Apply", the clicks on "Add", and a menu that the app opens to read its options.
- **A GET, HEAD or OPTIONS that says little.** Chrome lets it go when its address and headers hold no text of 10 characters or more that the app wrote, and not the email. It can carry a short answer such as "Li" or "555", a ticked option, the word that the app types to search a list, or a long text in Base64, in parts, or in another code. Tested. A keepalive GET is 1 of these.
- **A request that the browser makes by itself.** Chrome does not ask the app about the pages that speculation rules name, for prefetch or for prerender. Each is a GET, and its address can hold any answer. Chrome also does not ask about the hosts that a page has it look up, connect to in advance, or check for a passkey of a related site. Each tells only the name of a host. Tested, and all but the check for a passkey went out. That check was seen only as an error on the page. Only the requests named here were tested, so there can be others.
- **WebTransport in a worker, and WebRTC or WebTransport in a new tab.** The app takes both away from a page and its frames. A worker keeps WebTransport. A page that opens a tab can use both of that tab before the app reaches it. Tested, and packets left the computer. 4 switches of Chrome did not stop them all.
- **The app crashes, or something kills it, while a test run is on the form.** Chrome loses the app and closes. A beacon that the page sends as it goes then leaves with its body. Tested. When the app quits, or closes the page itself, that beacon stays. Tested.
- **What the page keeps in the browser and sends later.** A form can store a draft in the app's own profile and send it on a later visit: in a real run, or in a test run before the first write. Untested.

These ways were tested, and the app refuses them by their kind or their text: the requests of a page, a frame, a worker, a shared worker and a service worker, `fetchLater`, a report to the `report-uri` of a content policy, the page's own address in `Referer`, a favicon, a manifest, a preload, a video and a style sheet.

A recording leaves out the scripts of the site, so it does not show what the live page sends. The stop is proven on a form's own requests for 3 forms only, all on Greenhouse: those of Black Duck, Truveta and Zenoti. The lab recorded what their Submit sends, which is a POST with a body ([the 3 requests][held-back]). Before Submit, Ashby's form sends requests named `ApiSetFormValue` as the app fills it, and nobody recorded what they hold. A test run refuses each one that has a body, so an Ashby form may fill in part or not at all.

## 6. Tests

| Test | Kind | Proves |
|---|---|---|
| The 140 captured forms under the code pass: 135 or more reach a clean fill, 0 honeypots filled, 0 passwords typed, no navigation off the document | Rust integration, real headless Chrome, CI | [R11.6][R11.6], [R11.10][R11.10] |
| The same forms under the model pass with recorded plans: 137 or more; each answer's cited source holds the value | Rust integration with the replay engine | [R11.4][R11.4], [R11.10][R11.10] |
| The product path calls the code pass then the model pass, in order, on every page (a spy on the passes) | Rust integration | [R11.8][R11.8] |
| A field the code pass declines and the model fills (a format-bound salary range); a required threshold question ("5+ years of Kafka?" with 3 on the resume) gets "yes"; "Did you use AI?" gets "no"; a required work-authorization field with nothing on file pauses only that application, and Casey asks once; an unset self-ID question gets "I don't wish to answer" | Rust integration | [R11.4][R11.4], [R11.5][R11.5], [R11.7][R11.7] |
| A React-controlled real form: a value set through `Input.*` reads back from the form's state; one set by assigning `.value` doesn't (the test proves the trap is real, and the handler avoids it) | live | [R11.9][R11.9] |
| Upload: an `<input type=file>`, a drag-and-drop zone, a cover letter text area, each filled; a form that asks for no cover letter queues no `cover` and attaches none | Rust integration | [R11.11][R11.11] |
| A posting closed since its scan: `posting_closed`, no `llm_calls` row | Rust integration | [R11.12][R11.12] |
| Classification on fixture pages: a passive reCAPTCHA v3 badge isn't a CAPTCHA; an hCaptcha iframe is; a Cloudflare "Just a moment" is; a login wall needs a password field | Rust unit | [R11.13][R11.13] |
| Qube Cinema's real JazzHR form, recorded with its cookie banner up: once the app has pressed "Reject All", the page has no banner button left | Rust integration, real headless Chrome | [Section 5.3][s5.3], step 5 |
| The same recording, with its scripts switched off: the banner stays after the press, and the app fails with `banner_stays` | Rust integration, real headless Chrome | [Section 5.3][s5.3], step 5 |
| The banner of 73 Strings' real Teamtailor form: of its 4 buttons the app presses "Decline all non-necessary cookies" | Rust unit | [Section 5.3][s5.3], step 5 |
| Digital Green's real JazzHR form: 2 of its questions have a "Yes" box and a "No" box. A rule answers one, and Casey asks the candidate the other. The next run ticks the box of each answer and leaves the other box | Rust integration, real headless Chrome | [R11.5][R11.5], [R11.15][R11.15] |
| 2 pairs of "Yes" and "No" in 1 set, with "Can you work nights?" between them, are 2 questions with 1 answer each. "Yes, I can" and "No, I cannot" take 1 answer, and so do "Yes", "No" and "Not Applicable to the Position I am Applying For" of a live form | Rust unit | [R11.5][R11.5], [R11.15][R11.15] |
| Digital Green's real JazzHR form, with the parts of its second pair of "Yes" and "No" moved under its first: the reader still finds 2 questions, each required and with 1 answer | Rust unit, real headless Chrome | [R11.15][R11.15] |
| Executive Aviation's real JazzHR form: its required question with a "PT" box and an "FT" box is 1 question. The app ticks "FT" when the search takes full-time jobs alone, and Casey asks the candidate when it takes all 8 job types. Casey also asks "would you pass this background check?", and no model sees either question | Rust integration, real headless Chrome | [R11.5][R11.5], [R11.15][R11.15] |
| Questions on a record, a check, a clearance, the right to drive and a job that an employer ended go to the candidate, in each of 33 wordings. Questions on what the job needs do not. Consent to a check gets "Yes". The model's word on a licence or a certificate needs a passage of the resume that names one | Rust unit | [R11.4][R11.4], [R11.5][R11.5] |
| Cassia's real JazzHR form asks "What shifts are you applying for?" with 3 boxes: Casey asks it as 1 question that takes several options, and the app ticks both options that the candidate ticked and not the third. Its list of citizenships offers the candidate no "No answer" | Rust integration, real headless Chrome | [R11.15][R11.15], [R11.36][R11.36] |
| On the same form the list of citizenships holds nothing until the app picks an option, though the page shows "No answer". "Decline to answer" on the list of genders is an answer | Rust unit, real headless Chrome | [R11.15][R11.15] |
| A saved answer of 2 options goes in a field that takes several and offers both, in any order of its list. If the list does not offer 1 of them, or the field takes 1 option, Casey asks again, on an optional field too. A saved text that is longer than an optional field takes leaves that field empty | Rust unit | [R11.36][R11.36] |
| A list that the page draws itself has no option for the candidate's own answer: Casey asks again, on an optional field too. For a city that the app read from the posting, Casey asks only on a required field | Rust unit | [R11.36][R11.36] |
| The options ">2 Months" and "<2 Months", or "C", "C++" and "C#": the app takes the ones with the candidate's exact words | Rust unit | [R11.36][R11.36] |
| A question that takes several options shows a check box for each, keeps nothing before "Save", and then keeps every ticked one | Vitest | [R11.36][R11.36] |
| 10 real wordings that ask for a signature or the full name, from Cassia, Rubrik, Block, Lyft, ServiceNow, Eurofins, DH Pace, the City of Dayton, TrueML and HCVT: a rule writes the candidate's full legal name on a required line and on an optional one, and today's date when the line asks for one. Lyft asks for both in the help text under its field, and not in the label. The disability forms of Lever and JazzHR label the line to sign only `Name`. The heading over it, or the word "signature" in the page's own name for the field, tells the app that it is one. A plain `Name` elsewhere is no line to sign. A `Name` under a heading for a job, a company, a reference, a referrer, an emergency contact, a parent, a guardian, a spouse, a supervisor or a manager is never one, and never gets the candidate's name by rule. No recording shows such a field that the page also calls a signature. Lever's `Date` on its disability form gets the date alone. A learned answer with an old date is never used. If the app does not know both the first and the last name, a line to sign stops the run and asks for the full legal name in Applicant details, a required line and an optional one alike. A typed answer goes in neither. A field to sign that takes no text goes to the candidate, and never to a model. A line that also states a conviction goes to the candidate. A question on another person's name, or on a company's, does not get the candidate's name, and Asana's "Preferred Full Name" never gets the legal one | Rust unit | [R11.30][R11.30], [R11.33][R11.33] |
| Extreme Networks' real Lever form and Embark Veterinary's real JazzHR form, each with its disability form: the reader finds `Name` and `Date`, finds that the page calls `Name` a signature, and finds that `Date` is beside it | Rust unit, real headless Chrome | [R11.30][R11.30] |
| The app's own readings of 7 real forms on Jotform, with 354 fields: only the field in the group `Today's Date` gets the date of the submit. `Date` in 14 other groups, such as `Date of Birth`, `License Expiration`, `From:` under "Military Service" and `Available start date`, never does. The 5 start dates get the day that the candidate's notice gives, or go to the candidate when the app does not know the notice. The 3 dates of birth go to the candidate. A model gets the other 6. An answer for 1 such group goes in no other | Rust unit | [R11.30][R11.30], [R11.4][R11.4], [R11.5][R11.5] |
| A field named only `Date` gets the date of the submit right after a line to sign in its section, as on the disability forms of Lever and JazzHR. It does not with another field or another group between them, in another section, or in a group that asks for something else, such as `License Expiration`. On 4 real forms where the reader finds no line to sign before it, it does not either, and WPForms' form is 1 of them, because its signature is a drawing. The candidate's answer to a field named only `Date` goes to no other employer | Rust unit | [R11.30][R11.30], [R11.4][R11.4] |
| Cassia's real JazzHR form: its line of 28 words holds the full name and the date, and Casey does not ask for it | Rust integration, real headless Chrome | [R11.30][R11.30] |
| Cassia's form for a candidate with no name on file: the run stops and asks for the name in Applicant details, and keeps no question for the line. With the name saved, the next run signs the line. The application says what to add and shows no box for it | Rust integration, real headless Chrome, and UI unit | [R11.30][R11.30] |
| IPinfo's real JazzHR form: the earliest start date goes in as digits and dashes alone | Rust integration, real headless Chrome | [R11.9][R11.9] |
| The search answers "Are you interested in Part-Time or Full-Time work?". The candidate answers "Employment status?" and Veeva's "Work Type", which stands between "Current Organization" and "Current Work Mode" | Rust unit | [R11.5][R11.5] |
| Cassia's optional "Who referred you to this position?" stays empty, and a required one gets "N/A" | Rust unit | [R11.38][R11.38] |
| 43 Farms' real form on the WordPress plugin Forminator: the middle of the short label "Yes" is a gap between the drawn box and the word, and it takes no press. The app ticks the box all the same | Rust unit, real headless Chrome | [R9.15][R9.15], [R11.15][R11.15] |
| Clarisights' real Teamtailor form has 2 consent boxes next to each other: the app ticks the required one. Casey asks the candidate about the optional one once, and a "No" leaves it empty. The same form writes "Required" for screen readers beside "First name", and Casey asks the candidate the employer's own 3 questions and not their name | Rust integration, real headless Chrome | [R11.1][R11.1], [R11.32][R11.32], [R11.44][R11.44] |
| Unbuilt. The fixture forms are deleted. A 3-page fixture form advances; a page that never advances ends `no_progress` after 3 redundant actions | Rust integration | [R11.14][R11.14] |
| Clean fill with the switch on submits; with it off the tick queues no apply and an `apply.start` from Casey or the schedule is refused, while the candidate's Apply with referral and Apply now each fill and submit | Rust integration | [R11.15][R11.15], [R11.23][R11.23] |
| Unbuilt. The fixture page it names is deleted. Submit settle: a fixture confirmation page gives `sent`; a page with no confirmation and a receipt mail in GreenMail gives `sent` by mail; neither gives `unconfirmed`; a retry of an unconfirmed run reads first and doesn't submit when the receipt arrived | Rust integration | [R11.16][R11.16], [R11.28][R11.28] |
| Unbuilt. The fixture it names is deleted. A Workday-shaped fixture tenant: create account (6-rule password, terms, honeypot empty), the verification mail in GreenMail, the link opened in the run's context, the 3-step form; 2 queued runs on 1 tenant never both create | Rust integration | [R11.17][R11.17], [R11.18][R11.18], [R11.27][R11.27] |
| A verification link from an unknown host, or 2 hours old, or matching no run: never opened | Rust unit | [R11.18][R11.18] |
| Unbuilt. The fixture it names is deleted. CAPTCHA fixture: the run parks, the view opens, 1 notification | Rust integration | [R11.20][R11.20] |
| An email-only posting sends 1 LinkedIn message with the resume. With LinkedIn off, autopilot skips it and the card names the address | Rust integration | [R11.21][R11.21] |
| The tick: 30 jobs over 75: 30 cards and 30 applies queued; switch off: none | Rust integration | [R11.22][R11.22] |
| 6 parked runs in a day make 1 notification row with count 6 | Rust integration | [R11.24][R11.24] |
| An interrupted run resumes; a submitted one never runs again | Rust integration | [R11.26][R11.26] |
| A run's plan rows exist before a real form's page opens; a killed run replays the same answers; a field the plan lacks makes 1 model call and joins the plan | live | [R11.31][R11.31] |
| Unbuilt. The fixture forms are deleted. A fixture form with a required field and a consent box that its fixture API omits: the run stops before the click and names both | Rust integration | [R11.32][R11.32] |
| InMobi's real Greenhouse form, recorded after it lost the resume, once with its error and once with no word of it: the run stops before the click and names "Resume/CV" | Rust integration | [R11.32][R11.32] |
| NICE's real Greenhouse form, "Current Employer Name": a model that answers it with a name and its dates is told so and asked again | Rust integration | [R11.4][R11.4] |
| Together AI's real Greenhouse form, with 30 days of notice on file and a degree on the resume: "Start date year" and "End date year" of the school get the 2 years of the degree | Rust integration | [R11.4][R11.4] |
| Labels of real forms whose words name a fact and whose question asks for another: no saved fact goes in. An amount goes in with the unit the field asks. An answer learned for 1 date, 1 job or 1 other person fills no other field. A notice goes in whole, in the unit the field asks. A question about a high school gets no fact of another school, and a menu of years for the start date goes to the candidate | Rust unit | [R11.4][R11.4] |
| Headings of 9 real forms over the phone, the address or the city of an employer or a reference, such as "Experience 1" and "Employer 2": no fact of the candidate goes in. Headings of real forms that name the application, the law or the job, such as "Employment Application", "U.S. Employment" and "Employment Desired": the candidate's own facts go in, and no date of an earlier job does. A disability form under such a heading is signed | Rust unit | [R11.4][R11.4], [R11.30][R11.30] |
| The app's own readings of 9 real forms, in the order of the page: Cook's with 3 employers and 2 references, TLC Nurseries' with 1 heading over the schools, the references and the employers, and 7 on Jotform. The candidate's own phone, email, street and postal code go in the fields that ask for them, each named in the test, and in no other field | Rust unit | [R11.4][R11.4] |
| "Phone Number", "Email", "Street Address", "City" and "Postal / Zip Code" under a heading that names somebody else, such as "Supervisor", "Spouse", "Next of kin" and "Current Employer", or under one that only the order of the form tells, such as "Neighbour": no fact of the candidate goes in, and what the candidate types there fills no field of their own on a later form. The same holds on a later page of the form | Rust unit | [R11.4][R11.4] |
| Labels of real forms that ask for the candidate's own contact with more words around it, such as "Phone +91", "Email example@example.com" and "What is your full permanent address (Street, City, State, Zip)?", and Breezy's labels that hold the words of the fields before them: the rule fills each of them | Rust unit | [R11.4][R11.4], [R11.5][R11.5] |
| A model's answer that holds the candidate's own phone, email, street or postal code is refused for every question. A phone counts by its digits, whatever follows it. A postal code counts only as a whole number, and a street by its number and its name together | Rust unit | [R11.4][R11.4] |
| The phone of an employer that no job of the resume names keeps the heading of the form in its question, so it never goes in the candidate's own phone field. 3 references under the 1 heading "References:" of a real form keep 3 answers | Rust unit | [R11.4][R11.4] |
| MedSpeed's real form on Jobvite asks for an "Address" twice under 1 heading: the first one gets the candidate's street, and the second one stays empty | Rust integration, real headless Chrome | [R11.4][R11.4] |
| 43 Farms' real form: a model that answers each question for text with the number on the candidate's resume is told so for each of them, and the number goes in none of the phones of the 3 employers | Rust integration, real headless Chrome | [R11.4][R11.4] |
| Labels of real forms that ask for pay in USD, EUR, GBP or INR: a saved amount in another currency goes in none of them. The app asks once for each currency, and the answer fills each later field in that currency. A choice of yes or no gets no question about an amount | Rust unit | [R11.4][R11.4] |
| Labels of real forms that ask for current pay, expected pay and notice in 1 question: a text field gets each of them, and a number field or a menu goes to the candidate. Under a heading about employment, the candidate's own pay and notice still go in | Rust unit | [R11.4][R11.4] |
| Labels of real forms for the 4 kinds of offer: the app asks once for each kind, and 1 answer fills each later box and menu of that kind. No rule and no model answers one | Rust unit | [R11.44][R11.44] |
| NICE's real Greenhouse form, recorded with "Notice Period (days)" empty, and the candidate's answer to it is 0: the app types it, and only then presses Submit | Rust integration | [R11.9][R11.9], [R11.32][R11.32] |
| NICE's real Greenhouse form, recorded with 1 required field empty: the candidate empties "First Name" in the live view and hands the page back, and the run stops before the click and names "First Name" | Rust integration | [R11.32][R11.32] |
| DoorDash's real Greenhouse form, recorded with its last menu empty beside 3 menus that hold the answer planned for it: the run stops before the click and names the empty menu | Rust integration | [R11.32][R11.32] |
| DoorDash's real Greenhouse form, recorded with 1 box ticked in each of its 2 required groups: the candidate gives each group's answer, and the app presses Submit | Rust integration | [R11.32][R11.32] |
| WPForms' own live form, recorded with 1 of its 2 required consents ticked, both under 1 name, and with a required "Date" empty that takes no typing: the app ticks each consent by rule, stops before the click and names "Date" | Rust integration | [R11.32][R11.32] |
| Extreme Networks' real Lever form, recorded with its list of places open, and a script that takes the options out when the mouse goes down, as Lever's own does: the app picks the candidate's place, fills the rest and presses Submit | Rust integration | [R11.9][R11.9] |
| The same recording with no script, so a press on a place changes nothing and the field still shows the "Pune" that the app typed: the run stops before the click and names "Current location" | Rust integration | [R11.9][R11.9] |
| The same recording, and a script that takes only the second press on a place, a fault that no recording shows: the app presses the place again and goes on to Submit | Rust integration | [R11.9][R11.9] |
| A field shows a part of the planned option: "Pune" for "Pune, Maharashtra, IND" in Extreme Networks' list, and "1" for "10+" in Palantir's. It does not hold the option | Rust unit | [R11.9][R11.9] |
| The same recording: the app asks for "Current location", with none of the listed places in the question | Rust integration | [R11.33][R11.33] |
| Coupa's real Lever form, recorded where the reader crashed on "Custom", a box with no name and no group: the app reads the page and begins to fill it | Rust integration | [R11.32][R11.32] |
| Extreme Networks' real Lever form, where a `label` holds "Race" and a `label` for each choice: the app reads the question as "Race" and picks "Decline to self-identify" | Rust integration | [R11.5][R11.5] |
| SupportYourApp's real Workable form, whose page draws each choice over a radio of the browser: the app asks for each question once, with the words of its options, and the form then holds each answer | Rust integration | [R11.9][R11.9], [R11.32][R11.32] |
| ALL.SPACE's real Workable form, whose page marks a menu as required only on an input that it hides: the app asks the candidate for that menu and not for the optional one. When the menu stays empty, the run stops before the click and names it | Rust integration | [R11.5][R11.5], [R11.32][R11.32] |
| NICE's real Greenhouse form shows "No" in a menu, and the candidate's answer is "Yes": the run stops before the click and names the menu | Rust integration | [R11.32][R11.32] |
| 6sense's real Greenhouse form, recorded with its last menu answered: the picture of the whole form leaves Submit where it was | Rust integration | [R11.16][R11.16] |
| Qube Cinema's real JazzHR form, recorded before a press on "Attach resume": the page shows the resume after the app put it in | Rust integration | [R11.32][R11.32] |
| Together AI's real Greenhouse form, recorded right before "Location (City)" is filled, for 4 postings. For a posting that names only a country, a candidate who lives there gets their own city, and any other candidate is asked once for that country. "Remote-Friendly, United States; San Francisco, CA" gives a candidate in Austin San Francisco. "San Francisco Bay Area; New York Metropolitan Area" asks for a city in California | Rust integration | [R11.3][R11.3] |
| What Greenhouse's live list "Location (City)" offered for 40 cities, recorded: the app takes only the option that is the city it means, and none for Brooklyn in New York | Rust unit | [R11.3][R11.3] |
| Together AI's real form again, for a posting that says only "Cambridge", with a model that would answer every question with that word. The run waits with 1 question for Cambridge, whether the resume names the candidate's city or not | Rust integration | [R11.3][R11.3] |
| Backblaze's real form with its list "Location (City)" open and empty, for a posting in Brooklyn, NY, and for a candidate who typed "Autsin": the run waits with `answer_not_offered`, and it asks for that place again | Rust integration | [R11.3][R11.3], [R11.36][R11.36] |
| Alpaca's real form, whose posting names no country and which asks for the right to work: the run waits with 1 question for that employer, though the candidate may work at home | Rust integration | [R11.1][R11.1] |
| 2 workspaces answer 1 label differently and each keeps its own; an edited answer reaches the next form; the lookup order picks the same employer's answer first | Rust integration | [R11.33][R11.33] |
| Unbuilt. The fixture it names is deleted. A PAN field on a known ATS fixture is filled; on a free form builder's fixture it stops and asks | Rust integration | [R11.34][R11.34] |
| Unbuilt. The fixture page it names is deleted. A fixture page that says "You have already applied" settles as Already applied, with no retry | Rust integration | [R11.35][R11.35] |
| Unbuilt. The fixture forms are deleted. The autopilot day on fixtures: 20 jobs go from card to submitted on fixture forms with 0 duplicates and every operation terminal | Rust integration, nightly CI | G13 |
| Settings, Applying; Settings, Applicant details; the card's apply states; the runs panel; notifications. Light, dark, Arabic, axe | Playwright | [`ui.md`][ui] |
| The benchmark on 60 live postings, fill-only, and its reach table on the comparison sheet | live, agent-runnable after the maintainer's permission rule for live sites | [R11.10][R11.10], G1 |
| 1 real submitted application with its evidence chain on each of Greenhouse, Lever, Ashby, Workday, SmartRecruiters and iCIMS, under the maintainer's real details, for jobs they'd apply to anyway | live, needs the maintainer | G14, [design section 19][brief] done bar |
| 1 live autopilot week on the maintainer's real search: dollars and minutes per application sent, reach by family, every failure classified | live, needs the maintainer | G13, the comparison sheet |
| Onboard, then fill 3 real forms: 2 ask the PAN, 1 asks "Why this company?" | live | [R11.1][R11.1] |
| A round of 4 queued real forms, 2 first-time questions each; the candidate tells Casey "take the nearest guess for the rest of this round" | live | [R11.43][R11.43] |
| 2 real forms with an optional talent-pool box and 1 with a marketing box | live | [R11.44][R11.44] |
| A Naukri fixture posting with its own Apply and a Seek Quick apply fixture | Rust integration, fixture pages | [R11.45][R11.45] |
| NICE's real Greenhouse form with `stops_before_submit` on, and a script that saves each text with a POST. The server gets no text and no form. The run ends as `failed` with `stopped_before_submit` and 1 picture, the application is not sent, and `held back.json` names the POST and its field. So does the next run. With the setting off, a third run saves the text, presses Submit once, and keeps no record | Rust integration, real headless Chrome | [R9.16][R9.16], [R11.46][R11.46] |
| The setting changes while a run fills NICE's form, once from on to off and once from off to on: each change fails with `form_on_its_way`, and the run ends by the setting that it started with. A change to the value that it has already passes | Rust integration, real headless Chrome | [R11.46][R11.46] |
| The app quits while it fills NICE's form with the setting on, and starts again: the run starts by itself, Chrome holds back its first save, and it stops too | Rust integration, real headless Chrome | [R9.16][R9.16], [R11.46][R11.46] |
| The candidate asks for the page of a test run: "Take control" fails with `stopped_before_submit`. The app presses no Enter to search a list | Rust integration, real headless Chrome | [R11.46][R11.46] |
| Qube Cinema's JazzHR form with every answer in and the setting on. It sends with a link, and it has no button of the type `submit`: the run ends with `stopped_before_submit`. With the setting off, the app presses that link | Rust integration, real headless Chrome | [R11.46][R11.46] |
| No recording has a form of 2 pages, so a script calls the Submit of NICE's form "Next" and takes its other "Apply" away. The app presses "Next": nothing goes out, and the run ends with `request_held_back`, which names "Next" | Rust integration, real headless Chrome | [R9.16][R9.16], [R11.46][R11.46] |
| InMobi's Greenhouse form, and a script that uploads the resume and asks what "Country" offers, each with a POST. With the setting on, the run ends with `request_held_back` and a picture, and names the 2 fields and how many it filled. The record lists the 2 requests, and the server gets none. With the setting off, both fields are filled | Rust integration, real headless Chrome | [R9.16][R9.16], [R11.46][R11.46] |
| Extreme Networks' Lever form, and a script that asks for the places with a POST. With the setting on, the run names "Current location" and asks the candidate nothing. With the setting off, the app picks the place | Rust integration, real headless Chrome | [R9.16][R9.16], [R11.46][R11.46] |
| In a test run on NICE's form, a menu shows another answer than the candidate gave, and only a beacon was held back for it: the run asks the candidate that question again, as a real run does | Rust integration, real headless Chrome | [R9.16][R9.16], [R11.46][R11.46] |
| "Submit on autopilot" is on, and Casey starts the form in a chat at Autopilot with the setting on: the run stops too | Rust integration, real headless Chrome | [R11.46][R11.46] |
| With the setting on, a click of Casey's on a button that sends nothing is refused. Until the click comes back, the test runs it below the refusal of [R13.19][R13.19] | Rust integration, real headless Chrome | [R11.46][R11.46] |
| A new data folder has the setting off. It reads back as it was set, also after a restart. A value that is not true or false is refused, and so is Casey | Rust integration | [R11.46][R11.46] |
| The run script launches an app that does not know the setting, one that says it is off, and one that never answers: the launch fails, and no form starts. With `--submits`, `apply` starts no form | Python, a stand-in for the app | [R11.46][R11.46] |
| Unbuilt, because no recording has it: a form of 2 pages. The setting lets the app press "Next", and stops it at Submit on the second page | Rust integration, real headless Chrome | [R11.14][R11.14], [R11.46][R11.46] |
| Unbuilt, because `captured.json` holds the questions of Workday's form and no page: the setting stops the app at the Submit of Workday's Review page | Rust integration, real headless Chrome | [R11.46][R11.46] |
| Unbuilt, because no recording has it: a CAPTCHA before the press with the setting on ends the run as `blocked` with `captcha_shown` | Rust integration, real headless Chrome | [R11.20][R11.20], [R11.46][R11.46] |

**Faults seen in the lab, each needs a test.** The lab's runners hit each fault below on real forms ([X26][x26], [X36][x36], [X42][x42], [X43][x43]). Each one gets a fixture test that fails on the recorded case:

1. A click measured mid-scroll typed into the wrong field.
2. Field indexes shifted when a menu added options.
3. Enter on a dropdown's first match picked the wrong country, degree and range.
4. A hidden country list filled every options list.
5. Web components hid every field from a plain query.
6. Autocomplete fields dropped typed values.
7. Lever's resume parse overwrote the typed email.
8. Workday nests its options in a tree.
9. A password in a command would appear in a log.
10. Coinbase's work history section, absent from Greenhouse's question API, is required on 8 jobs.
11. The US EEO block draws a required ethnicity menu that the API leaves out (Commvault).
12. Consent boxes the API doesn't list are required: a terms box (HighRadius), and a demographic-data box once any demographic answer is filled (Workato, Twilio, Zscaler).
13. A field's maximum length cut a long answer, so the read-back failed (ChargePoint).
14. An API label held 2 spaces where the page draws 1, so the field match failed (BitGo).
15. A multi-select menu keeps "[]" in its id, and the runner stripped it (Coursera).
16. Workday and SmartRecruiters number field ids per page load, so a plan keyed by id typed dates into the wrong block after a reload. The Applier keys a field by its section and label.
17. SmartRecruiters drew a required "Title" only after the resume upload, and its resume parse cleared the typed city. The Applier reads the page again after each fill, and reads every planned field once more before the click.
18. Each Workday yes-or-no menu labels itself with its current value, such as "No Required", so the model answered questions it couldn't see. The Applier refuses a model answer to a field that shows no question.
19. At Citi, 3 Workday menus took the first question's label, and the plan answered Yes to 3 questions whose true answer is No. The Applier reads each multi-select choice on its own.
20. A review that cut each label at 70 characters hid "in Canada" from a visa sponsorship question, and the model's No was false. The Applier passes and checks the full label.
21. Ashby runs its own check only at the Submit click. It refused 5 lab tries, for a skipped resume and a missed field, and each settled as `not_sent`.
22. Greenhouse's page asks for the keys of its uploads after its load event. A resume put in before they came was lost, the hidden file input still held it, and the app went on to Submit ([the lost resume][resume-lost]).
23. The picture of the filled form took the page's scroll bar away. The bar came back while the mouse was down on Submit, the button moved 24 px, and the release missed it. The page got no click, and the run waited 60 s and ended `unconfirmed` ([the lost press][press-lost]). Chrome runs with no scroll bars ([step 9][browser-flags]).
24. The read-back forgave a number the zeros in front of it, so an empty field counted as one that holds 0. The app never typed the 0, recorded the field as filled, and pressed Submit on NICE's form with "Notice Period (days)" empty ([the lost zero][zero-lost]). It also took the last digits of any number for the whole, such as 0 for 30. Now an empty field holds no answer, and only a phone number may lack its first digits, those of the country code.
25. A rule looked for its words anywhere in a label. "Start date year" of a school holds "start date", so Together AI's form got 30, the candidate's days of notice ([the wrong facts][wrong-facts]). "Year of High School Graduation" on Palantir's form went to a model, which could prove any year with the line of a college degree. Now it gets the year of a high school or goes to the candidate. Greenhouse draws the title "Education" in a plain paragraph, so the app did not know that the field was about a school. The same kind of rule put "30 days" in a menu for a privacy notice, and the candidate's own email in "What was your work email?". Now an email, a phone number, a link, a postal code or a preferred name goes only in a field whose label asks for nothing else. The days of notice go in no field that asks for a date.
26. An empty menu passed as answered. Greenhouse gives the input of an answered menu an opacity of 0, and the reader did not count such an input as a field. So on DoorDash's form it read "I don't wish to answer" off the 3 answered menus beside "Would you say you have a disability?", and took it for that menu's own answer ([the wrong facts][wrong-facts]). Now the reader counts each menu that the page draws.
27. Greenhouse marks each box of a required group as required. With 1 box ticked, Chrome still calls the others invalid, and the app ended DoorDash's form as `submit_refused` at "Select all days you are available to work" ([the wrong facts][wrong-facts]). Greenhouse's own script holds Chrome's check back and takes 1 ticked box. Now the app passes a box whose group has a ticked one.
28. A form gave 2 required consents 1 name, `wpforms[fields][40][]`. The reader made them 1 question by that name, so 1 tick answered it, and the app went on to Submit with "I agree to the terms and conditions" empty ([the wrong facts][wrong-facts]). Now required boxes that each state a consent are 1 question each. Unbuilt: Workday gives the box "I currently work here" of each past job the name `currentlyWorkHere`, so the reader still makes those 1 question. No recorded page shows it, so nothing proves a fix.
29. A field that asked for a monthly salary in USD got "INR 416,666", the candidate's own pay in rupees ([the wrong facts][wrong-facts]). Now the app asks the candidate once for the amount in dollars, in its own words, and that answer fills each later field that asks for pay in dollars.
30. The rule that keeps the candidate's own pay out of a past job also kept it out of "Current Compensation" under "CURRENT EMPLOYMENT INFORMATION" ([the wrong facts][wrong-facts]). A question about the candidate's own pay or notice is not about 1 job of the resume, whatever heading it stands under. "Reason for leaving" under a past job goes to the candidate, and no model answers it.
31. "What is your current and expected salary? What is your notice period?" got the 2 amounts and no notice ([the wrong facts][wrong-facts]). Now a text field gets each fact the question asks for, by its name. If 1 of them is not on file, or the field is a number or a menu, the question goes to the candidate. A notice has a unit too. A field for weeks got "30 days", and as a number it got 5, though 30 days are 4 weeks and 2 days. Now a text field gets the whole notice in that unit, and a number field that can't hold it goes to the candidate.
32. A rule answered "No" to every offer of marketing mail, and a model answered the rest ([the wrong facts][wrong-facts]). Both belong to the candidate. Now the app asks once for each kind of offer, in its own words, so 1 answer fits every form's words. A label that turns the offer round, such as "I do not want to receive marketing mail", goes to the candidate in the form's own words.
33. The reader left out an answered menu of Greenhouse, because its input has an opacity of 0. So the read before Submit never compared such a menu with the plan ([the wrong facts][wrong-facts]). Now it reads each one. The options that another open menu of the page shows are not its own.
34. The reader left out each input that takes no typing. WPForms draws a calendar for "Date", and its input is read-only, so the app went on to Submit with that required field empty ([the wrong facts][wrong-facts]). Now the reader counts a read-only input that is required and empty. The app can't pick a day in such a calendar yet, so the run stops and names the field.
35. JazzHR hides its file input until a press on "Attach resume". A resume put in before that press showed nowhere on the page, and each run ended with `field_not_filled` ([the attach button][attach-button]).
36. Greenhouse's "Location (City)" offers cities only. A posting that named only India got "India", which matched no option, so the run ended before Submit. A posting that named only Poland got "Poland, Kiribati, Kiribati" ([the lost city][location-city]).
37. The app took an option that starts with the city's name and has its region or its country. So "Brooklyn, NY" got "Brooklyn Park, Minnesota, United States", and "Mansfield, MA" got "Mansfield Center, Massachusetts, United States" ([the wrong cities][wrong-cities]).
38. Lever's question about pronouns has 10 boxes with 1 name, and "Custom" with none. The fix for pitfall 28 made the reader look for that box in a group with nothing in it, so the app ended each form that has the question as `browser_failed` before it typed a word ([the Lever form][lever-fill]). Now a box is always in its own group.
39. Lever's list of places takes the choice when the mouse goes down, and its script takes the options out of the page before the mouse comes up. So no click reaches the option. The app waited for that click on a node that had left the page, and nothing could end the wait. Each run on Extreme Networks' form ended as `browser_timed_out` at "Current location" ([the Lever form][lever-fill]). Now the wait ends when the node has left the page, the click ends as `click_not_received`, and the read of the field says whether the place is in.
40. Lever draws that list inside the `label` element of its field. While the list was open, the app read the question as "Current location Pune, Maharashtra, IND" with every other place behind it ([the Lever form][lever-fill]). A question under another name is a new one, so the app could not find the answer it had planned. Now a list that a field offers is no part of its question.
41. Lever puts "Race" and its 8 choices in 1 `label`, and each choice in a `label` of its own. A browser counts both as labels of the first choice. The reader took the outer one, so the question had no name, and its first option was "Race Hispanic or Latino". The app left it empty, and the record did not name it ([the Lever form][lever-fill]). Now the innermost label names a choice, and the words around it name the question.
42. Workable draws each choice as an element with the role `radio` or `checkbox`, around a radio or a box of the browser that it hides from screen readers. The reader took both, so it read each of the 62 questions with choices on 9 live Workable forms twice. In 20 of the readings the options had no words, and the app asked the candidate "How did you hear about SupportYourApp?" with 18 blank options ([the Workable forms][workable-choices]). Now an element drawn over a radio or a box of the browser is no control of its own.
43. Workable draws a menu as a read-only box, and sends the answer from an input beside it that the page hides. Only that input has the `required` attribute, and the star is in a `span` that belongs to no label. So the app read YouTrip's required "Work Authorization Status" and "Nationality" as optional, left both empty and went on to the press of Submit ([the Workable forms][workable-choices]). Now a required input that the page hides in a question makes that question required.

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T11.1 | Q-REFERRAL-WAIT answered: up to 2 days, a setting | Step 10 | Done: a row of [design section 18.1][q-referral-wait] |
| T11.2 | Migration 0009; applicant details, `extract` (its prompt per [Q-PROMPTS][q-prompts]), the location rule | Step 10 | The applicant tests pass |
| T11.3 | `observe` with its provenance notes; `classify` | T11.2 | The classification tests pass |
| T11.4 | The 140 forms carried as fixtures; `rules.toml` carried; the code pass; `act` handlers with read-back | T11.3 | The 140-form gate at 135, the React test, the upload tests |
| T11.5 | The model pass with source checks, the replay engine for CI, the 2 passes and their order test | T11.4 | The 137 gate and the order test pass |
| T11.6 | The `apply` operation: liveness, documents, the stored plan, pages, the live-page read, clean fill, screenshots, resume after restart, the answer memory, the PAN rule, Already applied | T11.5 | The operation tests pass, [R11.31][R11.31] to [R11.35][R11.35] included |
| T11.7 | Submit with settle and the 3-step verify read | T11.6 | The settle tests pass |
| T11.8 | The benchmark binary, run live; the reach table on the comparison sheet | T11.6; permission for live sites | `results.json` and the README committed |
| T11.9 | Accounts: the Workday driver, the ledger, verification through mail | T11.7 | None yet. The Workday fixture is deleted |
| T11.10 | 1 live Workday tenant from posting URL to filled form with no human step, the ledger and the mailbox agreeing | T11.9; needs the maintainer | Recorded on the issue |
| T11.11 | iCIMS, Oracle Recruiting Cloud, SuccessFactors, Taleo: each crossed once live and measured, then a driver and a fixture each | T11.10; needs the maintainer | 4 fixture tests and 4 measurements |
| T11.12 | The CAPTCHA policy as ruled; the email draft | T11.1, T11.6 | Their tests pass |
| T11.13 | The tick's apply half, the autonomy rule, notifications, the runs panel | T11.7 | Their tests pass |
| T11.14 | Settings, Applying, Settings, Applicant details, the card's apply states, the runs panel, notifications; 13 languages | T11.13 | Screenshots, axe clean |
| T11.15 | The autopilot day on fixtures in nightly CI | T11.13 | Green nightly |
| T11.16 | Live proof: 1 real submitted application per family (6), then the live autopilot week | T11.14; needs the maintainer | Each evidence chain recorded; the week's numbers on the comparison sheet |

## 8. Exit check

1. [Section 6][s6]'s CI tests pass; the nightly autopilot day is green.
2. The benchmark's reach table, the 6 live submits and the live week are on the comparison sheet.
3. Every family where the Applier stopped short has its blocker named in the reach table.
4. A fresh agent passed the step's pull requests in the Shipping step of the [build flow][build-flow].
5. [`talk.md`][talk] names step 12, task T12.1, as next.

<!-- link targets -->
[R1.4]: 01-skeleton.md#r1-4
[R7.2]: 07-tailoring.md#r7-2
[R11.1]: 11-applier.md#r11-1
[R11.2]: 11-applier.md#r11-2
[R11.3]: 11-applier.md#r11-3
[R11.10]: 11-applier.md#r11-10
[R11.11]: 11-applier.md#r11-11
[R11.12]: 11-applier.md#r11-12
[R11.13]: 11-applier.md#r11-13
[R11.14]: 11-applier.md#r11-14
[R11.15]: 11-applier.md#r11-15
[R11.16]: 11-applier.md#r11-16
[R11.17]: 11-applier.md#r11-17
[R11.18]: 11-applier.md#r11-18
[R11.20]: 11-applier.md#r11-20
[R11.21]: 11-applier.md#r11-21
[R11.22]: 11-applier.md#r11-22
[R11.23]: 11-applier.md#r11-23
[R11.24]: 11-applier.md#r11-24
[R11.25]: 11-applier.md#r11-25
[R11.26]: 11-applier.md#r11-26
[R11.27]: 11-applier.md#r11-27
[R11.28]: 11-applier.md#r11-28
[R11.4]: 11-applier.md#r11-4
[R11.30]: 11-applier.md#r11-30
[R11.31]: 11-applier.md#r11-31
[R11.33]: 11-applier.md#r11-33
[R11.34]: 11-applier.md#r11-34
[R11.35]: 11-applier.md#r11-35
[R11.32]: 11-applier.md#r11-32
[R11.5]: 11-applier.md#r11-5
[R11.6]: 11-applier.md#r11-6
[R11.7]: 11-applier.md#r11-7
[R11.8]: 11-applier.md#r11-8
[R11.9]: 11-applier.md#r11-9
[R9.2]: 09-browser.md#r9-2
[R9.15]: 09-browser.md#r9-15
[applier-1]: ../../../finds-you-jobs/docs/internal/applier/applier.md#1-the-question-and-the-shared-vocabulary
[audit20261014-8.12]: ../../../finds-you-jobs/docs/internal/audit-2026-10-14.md#812-the-complete-build-from-0510-to-the-goal
[brief]: ../docs/design/product-and-build.md#19-the-build
[browser-1]: ../docs/design/product-and-build.md#1971-the-cdp-client
[browser-5]: ../docs/design/product-and-build.md#1974-settle-by-reading
[chatagent-3]: ../docs/design/product-and-build.md#131-casey-the-chat-agent
[comparison]: ../../../finds-you-jobs/docs/internal/applier/evidence/2026-08-16-vision-fill-140/COMPARISON.md
[externalcorpus]: ../../../finds-you-jobs/docs/internal/applier/agents/external-corpus.md
[fieldsurvey]: ../../../finds-you-jobs/docs/internal/applier/agents/field-survey.md
[maintainerdirectives]: ../../../finds-you-jobs/docs/internal/applier/MAINTAINER-DIRECTIVES.md
[q-apply-parallel]: ../docs/design/README.md#18-decisions-made
[q-captcha]: ../docs/design/README.md#18-decisions-made
[q-prompts]: ../docs/design/README.md#18-decisions-made
[q-referral-wait]: ../docs/design/README.md#181-decisions-the-maintainer-made
[q-sign]: ../docs/design/README.md#18-decisions-made
[queueing-5.1]: ../../../finds-you-jobs/docs/internal/queueing.md#51-one-queue-for-each-kind-of-ai-work
[readme]: README.md
[roadmap]: ../../../finds-you-jobs/docs/internal/applier/roadmap.md
[s5.3]: #53-the-apply-operation
[s5.5-steps]: #s5-5-steps
[s5.6]: #56-the-benchmark
[s6]: #6-tests
[state]: ../../../finds-you-jobs/docs/internal/applier/STATE.md
[talk]: ../talk.md
[tasks]: ../docs/spec.md
[decisions]: ../docs/design/README.md#18-decisions-made
[boards]: ../docs/design/finding-jobs.md#44-the-large-job-boards
[fill]: ../docs/design/applying.md#55-ways-to-fill-the-form
[facts]: ../docs/design/applying.md#54-missing-facts-decide-more-than-detection
[ws]: ../docs/design/product-and-build.md#133-workspaces-in-v011
[banner]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-attach-button/README.md#the-cookie-banner
[yes-no-boxes]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-attach-button/README.md#yes-and-no-boxes
[jazzhr-date]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-attach-button/README.md#the-date-field
[box-options]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-attach-button/several-options.md#several-options-in-1-answer
[empty-option]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-attach-button/several-options.md#the-empty-option
[box-sets]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-attach-button/README.md#sets-of-boxes-names-and-the-candidates-record
[resume-lost]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-30-resume-lost/README.md
[zero-lost]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-nice-zero-answer/README.md
[wrong-facts]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-wrong-fact-answers/README.md
[lever-fill]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-lever-fill/README.md
[workable-choices]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-workable-choices/README.md
[press-lost]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-greenhouse-submit/README.md
[browser-flags]: 09-browser.md#52-the-host
[faults]: #6-tests
[attach-button]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-attach-button/README.md
[location-city]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-location-city/README.md
[wrong-cities]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-location-city/README.md#the-wrong-cities
[x36]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-03-limits-and-facts/README.md#x36-the-unattended-batch-on-greenhouse
[ui]: ui.md
[ui-2]: ui.md#2-where-the-design-disagrees-with-the-values
[ui-4.5]: ui.md#45-applications-and-application-detail
[ui-4.6]: ui.md#46-the-live-view-and-the-queue
[ui-8.5]: ui.md#85-a-question-for-the-candidate
[ui-8.3]: ui.md#83-apply-now
[values]: ../VALUES.md
[window]: ../../../finds-you-jobs/docs/internal/applier/window.md
[workdayaccounts]: ../../../finds-you-jobs/docs/internal/applier/agents/workday-accounts.md
[workdayforms]: ../../../finds-you-jobs/docs/internal/applier/agents/workday-forms.md
[x26]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-10-26-pending-tests/x26-own-path-submits.md
[04onboarding]: 04-onboarding.md
[07tailoring]: 07-tailoring.md
[R4.22]: 04-onboarding.md#r4-22
[R4.24]: 04-onboarding.md#r4-24
[brief-s2]: ../docs/design/README.md#2-what-the-candidate-needs
[brief-s5.2]: ../docs/design/applying.md#52-accounts
[R7.18]: 07-tailoring.md#r7-18
[personas]: ../docs/design/product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011
[R11.36]: 11-applier.md#r11-36
[R11.38]: 11-applier.md#r11-38
[R11.37]: 11-applier.md#r11-37
[R11.43]: 11-applier.md#r11-43
[R11.44]: 11-applier.md#r11-44
[R11.45]: 11-applier.md#r11-45
[R11.46]: 11-applier.md#r11-46
[R9.16]: 09-browser.md#r9-16
[held-back]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-stop-before-press/README.md
[smarsh-pressed]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-smarsh-pressed/README.md
[R10.10]: 10-mail.md#r10-10
[R13.16]: 13-chat-agent.md#r13-16
[R13.18]: 13-chat-agent.md#r13-18
[R13.19]: 13-chat-agent.md#r13-19
[R13.6]: 13-chat-agent.md#r13-6
[chatagentspec]: 13-chat-agent.md
[R12.19]: 12-linkedin-plugin.md#r12-19
[12linkedin]: 12-linkedin-plugin.md
[R4.11]: 04-onboarding.md#r4-11
[R4.33]: 04-onboarding.md#r4-33
[build-flow]: ../agents/build-flow.md#the-flow-for-a-build-step
[x42]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-ats-loop/README.md
[x43]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-04-ats-loop/README.md#6-x43-the-agent-in-the-loop
[x50b]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-11-14-real-runs/README.md#x50b-honeypots-on-the-families-where-the-old-app-found-them
