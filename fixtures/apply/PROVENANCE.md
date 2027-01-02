# Where these forms come from

Each HTML file is a real form as Chrome held it, recorded on the site that serves it in a state where a run went wrong. All but 1 are an employer's own form. No agent wrote a form here, and nobody pressed Submit to record one.

## Qube Cinema on JazzHR

`jazzhr-attach-resume.html` is [Qube Cinema's posting N7n5aXXsLc](https://qubecinema.applytojob.com/apply/N7n5aXXsLc/AI-Engineer-Digital-Transformation), for an AI engineer in Chennai, recorded on 2026-12-31 at 02:44:27 IST. JazzHR runs applytojob.com. Its form hides the file input until a press on "Attach resume", so a file that goes in before that press shows nowhere on the page. SHA-256: `1bad31e55f9d0480a89a67a851aee88ab6e494da5200791863d4528a003dc219`.

Chrome first pressed "Reject All" on the cookie banner, as the app does, and the recording is the page after that. Then Chrome pressed "Attach resume" and noted each change to the page. There were 2: `#resumator-resume-upload-wrapper` lost its class `none`, and `#resumator-resume-options` got `display: none`. The 1 script in the file plays back these 2 changes at the same press, in place of the page's own script.

The recording leaves out these parts of the page:

- the page's scripts, the comments, the frames with the CAPTCHA, the images, and the `meta` and `link` tags
- the job's own text and the employer's welcome text
- the employer's host in the form's address, so that a test can send nothing to the employer
- every style rule that matches nothing in what is left, and the fonts

## The lost resume

The 2 resume files are [InMobi's posting 8410783](https://job-boards.greenhouse.io/inmobi/jobs/8410783) on Greenhouse, "Group Product Manager – Ads Intelligence Platform (ML)", recorded on 2026-12-30. The page's script puts a file in the form only after it got the keys for the upload, which it asks for after the page's load event. Chrome gave the file input a made-up resume 150 ms after that event, before the keys came. The recording is the page 6 s later.

| File | Recorded at, IST | What the page did with the resume | SHA-256 |
|---|---|---|---|
| `greenhouse-resume-refused.html` | 23:19:42 | It drew "Cannot read properties of undefined (reading 'uploadFile')" under the field, and did not take the file | `41e0794907c1b84a09e6a783710112f195d20a8c09b6eab9fde5f3a96aff3b17` |
| `greenhouse-resume-ignored.html` | 23:18:24 | It drew nothing, and did not take the file | `5545e50682f358189deed30dc84b8d4f5064031bd9bf2a47fd958f4015cefccd` |

## Other runs that went wrong

`greenhouse-last-menu.html` is [6sense's posting 8258411](https://job-boards.greenhouse.io/6sense/jobs/8258411) on Greenhouse, "Sr. Software Engineer", recorded on 2026-12-31. Its last menu, "Veteran Status", is answered and still has the focus, as when the app takes the picture of a filled form. Beside a scroll bar its text takes 2 lines more than without one.

| File | Recorded at, IST | What the page did | SHA-256 |
|---|---|---|---|
| `greenhouse-last-menu.html` | 01:25:05 | The picture of the whole page took the scroll bar away. The bar came back at the next mouse press, and Submit moved 24 px | `670f435a7f31202920c84fb50c125d9dc1d59e1d473a62e04c7f322e4169a134` |

`greenhouse-zero-answer.html` is [NICE's posting 5089523101](https://job-boards.eu.greenhouse.io/nice/jobs/5089523101) on Greenhouse, "Specialist Software Engineer, CX", recorded on 2026-12-31. The app filled it with a made-up person's answers and stopped where Submit comes. The person's answer to "Notice Period (days)" was 0. Each text that an input held is in its `value`.

| File | Recorded at, IST | What the page did | SHA-256 |
|---|---|---|---|
| `greenhouse-zero-answer.html` | 05:44:55 | It showed "Notice Period (days)" empty, and every other required field with its answer | `5cccc90556ddf1b9a7e2d4d9565c2e70824038a9bf28c8b6d245dea939b25fcf` |

`greenhouse-school-dates.html` is [Together AI's posting 5309323007](https://job-boards.greenhouse.io/togetherai/jobs/5309323007) on Greenhouse, "Senior Software Engineer - AI Compute, Together Cloud", recorded on 2026-12-31. The app filled it with a made-up person's answers and stopped where Submit comes. The person's notice was 30 days.

| File | Recorded at, IST | What the page did | SHA-256 |
|---|---|---|---|
| `greenhouse-school-dates.html` | 06:33:53 | It took 30 as the "Start date year" of a school. It draws the title "Education" in a plain paragraph, and not in a heading | `d12d0b68440bfce5b335e3e47ff04f1b4b6eb619e890443de1af4984853a0379` |

`greenhouse-empty-menu.html` is [DoorDash's posting 6282920](https://job-boards.greenhouse.io/doordashusa/jobs/6282920) on Greenhouse, "Shift Lead - Gravesend", recorded on 2026-12-31. The app filled it with a made-up person's answers and stopped where Submit comes. A ticked box has `checked`.

| File | Recorded at, IST | What the page did | SHA-256 |
|---|---|---|---|
| `greenhouse-empty-menu.html` | 06:52:57 | It showed its last menu, "Would you say you have a disability?", empty, and the 3 menus before it with "I don't wish to answer". A click opened the empty menu, so the recording holds its choices | `87261774216de02eaf98bf8d141c23fb18dbf7e3cf56f380e2381781bc790ffc` |
| `greenhouse-1-box-ticked.html` | 06:56:06 | Chrome called the 3 empty boxes of "Select all days you are available to work" invalid, though the fourth was ticked. Every other field held its answer | `e2c050bb78f62626536c11084a3fec646eb73f2eeee296eaf19b4a0e9f090bc7` |

`wpforms-1-consent-ticked.html` is [the live form on WPForms' page for its direct deposit template](https://wpforms.com/templates/direct-deposit-authorization-form-template/), recorded on 2026-12-31. WPForms makes a form plugin that employers put on their own sites. None of the employers' forms that the lab recorded has 2 required consents under 1 name, so this form of a vendor stands in for them. The app filled it with a made-up person's answers and stopped where Submit comes.

| File | Recorded at, IST | What the page did | SHA-256 |
|---|---|---|---|
| `wpforms-1-consent-ticked.html` | 09:25:10 | It has 2 required boxes with the name `wpforms[fields][40][]`: "I authorize direct deposit of my payments" and "I agree to the terms and conditions". The app read them as 1 question, ticked the first, left the second empty and went on to Submit. The required "Date" was empty too. Its input is read-only, because the page draws a calendar for it | `2d4de1700c93e24996395d2fc931012af629f80fab8a8fb5675a254555e611f4` |

`lever-open-list.html` is [Extreme Networks' posting fda310fa](https://jobs.lever.co/extremenetworks/fda310fa-472e-4e60-8257-28a51a68b9e9) on Lever, "Senior Forward Deployed Engineer (10569)", recorded on 2026-12-31. The app had typed a made-up person's phone number and "Pune", and was about to click the first place of the list.

| File | Recorded at, IST | What the page did | SHA-256 |
|---|---|---|---|
| `lever-open-list.html` | 10:31:25 | It took the place at the `mousedown` on it. Within 1 ms it hid the list and took the 4 options out of the page. The `mouseup` came 1 ms after that and landed on another element, so the option got no click | `e2bf55aced43e9a2f80e188b5c9997d523d5155809781bfa0d014f89f5e5e4ab` |

The test adds 1 script to this recording, and that script is ours. It does what the page did at the `mousedown`. Lever's own script for the list, `retrieveLocations.js`, states no license, so we do not carry it.

`lever-pronouns.html` is [Coupa's posting 0d055227](https://jobs.lever.co/coupa/0d055227-841e-4268-86ac-894beaee23de) on Lever, "AI Engineer - 11968", recorded on 2026-12-31. The app had opened the form and typed nothing.

| File | Recorded at, IST | What the page did | SHA-256 |
|---|---|---|---|
| `lever-pronouns.html` | 11:02:13 | It drew 11 boxes for pronouns. The first 10 have the name `pronouns`, and "Custom" has no name. The app's reader crashed on "Custom" | `d4f26fc254cfa172b51cfb6c8bc5fb7b8287c9f50781092a895a7db475dceedb` |

`workable-drawn-radios.html` is [SupportYourApp's posting 6E21B9ACD9](https://apply.workable.com/supportyourapp/j/6E21B9ACD9/) on Workable, "(English C1) L1 Phone Technical Support Specialist, Home & Audio (remote)", recorded on 2026-12-31. The app had opened the form and typed nothing.

| File | Recorded at, IST | What the page did | SHA-256 |
|---|---|---|---|
| `workable-drawn-radios.html` | 11:24:50 | It drew each choice as an element with the role `radio`, around a radio of the browser that it hides from screen readers. The app read each of the 12 questions twice. In 6 of them, 1 of the 2 readings had options with no words | `8654bfde2863281d5efcb167d2a6ae293b7acb2d030aa653ab29d09b72502f39` |

`workable-hidden-required.html` is [ALL.SPACE's posting 212445E14D](https://apply.workable.com/allspace/j/212445E14D/) on Workable, "Embedded Software Engineer", recorded on 2026-12-31. The app had opened the form and typed nothing.

| File | Recorded at, IST | What the page did | SHA-256 |
|---|---|---|---|
| `workable-hidden-required.html` | 11:31:52 | It drew 2 menus. The form requires "Do you hold a dual citizenship?" and does not require "Have you ever held other citizenships in the past?". Only the hidden input beside the first menu has the `required` attribute. The app read both menus as optional | `a649749763c1fbb17b685630742bd0cf1e4845b5367b2adc1a454616b2a8ef27` |

The style sheet of both Workable forms is on another host, so the recordings leave it out. The app reads the same fields without it.

## The lost city

The file is [Together AI's posting 5309323007](https://job-boards.greenhouse.io/togetherai/jobs/5309323007) on Greenhouse, "Senior Software Engineer - AI Compute, Together Cloud", recorded on 2026-12-31. The posting's location is "India". The app gave "India" to "Location (City)", a list that offers cities only, and the run ended there. The recording is the page right before that field is filled. Chrome gave the file input a made-up resume, and a receiver on the same computer answered its upload, so Greenhouse did not get it. The page shows the resume's name.

| File | Recorded at, IST | What the page asks | SHA-256 |
|---|---|---|---|
| `greenhouse-asks-a-city.html` | 01:24:51 | A required "Location (City)", empty | `9b517a28fe1a394120d350012a570ee67ca07d0b8ab50220d53dc6b99b4f97da` |

The page's scripts draw the list of cities, so a list never opens in this recording. The test reads which city the app gives. A live form proves the pick.

## The wrong cities

The app took options that name another city, and it answered for the candidate's home country. These recordings are from 2026-12-31, made as in the section above. For the first one, the recorder typed "Autsin" in the list "Location (City)" with real key presses, and waited until the list answered.

| File | Posting | Recorded at, IST | What the page shows | SHA-256 |
|---|---|---|---|---|
| `greenhouse-lists-nothing.html` | [Backblaze 5378831008](https://job-boards.greenhouse.io/backblaze/jobs/5378831008) | 03:28:45 | The list "Location (City)" is open and has no option | `dc0898c541da529c016ba8ad985954e19a3d6ae2c6f2a5b7c5682a7d83244dfa` |
| `greenhouse-asks-a-permit.html` | [Alpaca 6237975004](https://job-boards.greenhouse.io/alpaca/jobs/6237975004) | 03:28:58 | A required question on the right to work "in the country where you would perform this role". The posting's location is "Remote - Europe, Americas" | `fec7651d4e1f50d8cce07458f36a09e99a6288d91c79ce0208d33628980fefff` |
| `greenhouse-cities.tsv` | [Together AI 5309323007](https://job-boards.greenhouse.io/togetherai/jobs/5309323007) | 03:30:39 to 03:34:26 | What the list "Location (City)" offered for each of 40 cities. A line has the typed text, a tab, and the options with "\|" between them | `0580fad4ecfbf1e23ddb1898273223f037bd24e69887de31590351313f5a314b` |

## What each recording leaves out

HTML can't hold the file that an input holds, so the app under test puts its own resume in.

Each recording leaves out these parts of the page:

- the scripts, the frames, the images, the `meta` and `link` tags, and the reCAPTCHA badge
- the job's own text
- the 244 countries in the phone field's list
- every style rule that matches nothing in what is left, and the fonts

`code-step.json` is what the app's own reader, `crates/core/src/apply/form.js`, gave for the fields of [Senior AI Engineer at Emergence AI](https://job-boards.greenhouse.io/emergenceai/jobs/4514510009) on 2026-12-30, once the page wanted a mailed code. Nobody clicked Submit for it. The app was on the real page in its own Chrome, and a script gave Greenhouse's own form component the state that the server's answer gives it. The page then drew its code step by itself. `code` holds all its fields, and `refused` the 8 boxes after an error. The address and the words "This code is not right." are ours, because the server sends those. `signs` came into the reader on 2026-12-31, after this reading, so its `false` on every field is ours too.

## The cookie banner of Qube Cinema's form

A further file, `jazzhr-cookie-banner.html`, is [Qube Cinema's posting N7n5aXXsLc](https://qubecinema.applytojob.com/apply/N7n5aXXsLc/AI-Engineer-Digital-Transformation) on JazzHR, the system behind applytojob.com, recorded on 2026-12-31 at 03:13:56 IST with its cookie banner up. After a press on "Reject All" the banner fades out for 202 ms. The app pressed it a second time in those 202 ms, and the run ended there. SHA-256: `bb6c98c9c66797c603bcdee2ae57492b7f9e349126343218279f1fa366e8c123`.

Chrome pressed "Reject All" and noted each change of the banner's style with its time. The 1 script in the file plays back those changes at the same times after the same press, in place of the page's own script.

This recording leaves out these parts of the page:

- the page's scripts and handlers, the comments, the frames with the CAPTCHA, the images, and the `meta` and `link` tags
- the job's own text and the employer's welcome text
- the employer's host in the form's address, so that a test can send nothing to the employer
- every style rule that matches nothing in what is left, and the fonts

## The Yes and No boxes of Digital Green's form

A further file, `jazzhr-yes-no-boxes.html`, is [Digital Green's posting Wtd9i7fv2k](https://digitalgreen.applytojob.com/apply/Wtd9i7fv2k/Associate-AI-Engineer) on JazzHR, for an AI engineer in Bangalore, recorded on 2026-12-31 at 05:13:55 IST. 2 of its required questions have a "Yes" box and a "No" box. The app read each box as an optional field of its own and left all 4 empty. SHA-256: `7672089cfa73c5eb47efd3046da8900c17999a79d4eaa403466b15c1cd35ecca`.

Chrome first pressed "Reject All" on the cookie banner and then "Attach resume", so the form's file input shows. The recording is the page after both.

This recording leaves out the same parts of the page as the one with the cookie banner.

## The sets of boxes of Executive Aviation's form

A further file, `jazzhr-box-sets.html`, is [Executive Aviation's posting EfPCi50qNC](https://executiveaviation.applytojob.com/apply/EfPCi50qNC/Ground-Handler) on JazzHR, for a ground handler in Masset, Canada, recorded on 2026-12-31 at 06:26:46 IST. 1 of its required questions has a "PT" box and an "FT" box. The app read each box as an optional field of its own and left both empty. Another required question ends in "would you pass this background check?", and the app let the model answer it. SHA-256: `dbd9b82894db66abfde1b30c0f014873c61d5623b59ec1a74b160b4330013090`.

Chrome pressed the same 2 buttons first as on Digital Green's form, and this recording leaves out the same parts of the page.

## The date field of IPinfo's form

A further file, `jazzhr-date-field.html`, is [IPinfo's posting rfX3FIWx5Y](https://ipinfo.applytojob.com/apply/rfX3FIWx5Y/Data-Engineer) on JazzHR, for a data engineer, recorded on 2026-12-31 at 07:20:00 IST. The page's own script drops each letter that a person types in the field "Earliest start date?". The app typed "30 January 2027", so the field held "302027". The field's own calendar writes a date as `2026-12-01`. SHA-256: `ed4d232e622e3c77f8017f45b28c08a186619bbccb490bad8b4ac680acd49300`.

Chrome pressed the same 2 buttons first as on Digital Green's form, and this recording leaves out the same parts of the page. So a test on it sees what the app types, and it does not see a letter dropped.

## The several options of Cassia's form

A further file, `jazzhr-several-options.html`, is [Cassia's posting LyXke9NF71](https://cassia.applytojob.com/apply/LyXke9NF71/Registered-Nurse-RN-5000-Bonus) on JazzHR, for a registered nurse, recorded on 2026-12-31 at 08:39:59 IST. Its required question "What shifts are you applying for?" has 3 boxes, and a nurse may take several shifts. The app let the candidate pick 1. The first option of its list of citizenships is "No answer", with the value `0`, and the page chooses it on load. The app offered it to the candidate as an answer. SHA-256: `92c14ddd5f3fe0bb90f5da3d6d2cb3439a928b1f44cffd741dc6a021813f1410`.

Chrome pressed the same 2 buttons first as on Digital Green's form, and this recording leaves out the same parts of the page.

## The short boxes of 43 Farms' form

A further file, `forminator-yes-no-boxes.html`, is [43 Farms' landscaping application](https://43farmsnursery.com/landscaping-application/), recorded on 2026-12-31 at 10:40:28 IST. The WordPress plugin Forminator draws it. The plugin hides each real box and draws its own box and the word inside the label. The label itself takes no press, and only the drawn box and the word do. The middle of the short label "Yes" is the gap between them, so the app's press failed with `click_blocked` on 12 required questions. SHA-256: `c061c23f81d5387a6f2db23c5a448851212184ac19cab7bd3c2b0235cfdc63ec`.

The recording leaves out these parts of the page:

- everything outside the form
- the scripts, the comments, the frames, the images, the hidden fields, and the `meta` and `link` tags
- the employer's host in the form's address, so that a test can send nothing to the employer
- every style rule that matches nothing in what is left

## The consent boxes of Clarisights' form

A further file, `teamtailor-consent-boxes.html`, is [Clarisights' posting 8354887](https://clarisights.teamtailor.com/jobs/8354887-technical-account-manager/applications/new) on Teamtailor, for a technical account manager in Bengaluru, recorded on 2026-12-31 at 05:27:02 IST. 1 element of the page holds its 2 consent boxes and no other field. They are 2 questions, so a rule that joins any 2 boxes would be wrong. The form also writes "Required" beside the name of each required field, for screen readers alone. The app took that word into the label, and asked the candidate for "First name Required". SHA-256: `1445f9c81b7d7a3f6b138c8f129a84dbac16494b37583a982382bdcc33b02568`.

Chrome first pressed "Decline all non-necessary cookies". The recording is the form after that.

This recording leaves out these parts of the page:

- everything outside the form, such as the job's title and the site's menu
- the scripts, the comments, the frames, the images, the dialogs, and the `meta` and `link` tags
- the 2 tokens that the site makes for 1 visit
- the employer's host in the form's address, so that a test can send nothing to the employer
- every style rule that matches nothing in what is left

## The disability form of Embark Veterinary

A further file, `jazzhr-disability-form.html`, is from [Embark Veterinary's posting WPOaiWtFRo](https://embarkvet.applytojob.com/apply/WPOaiWtFRo/Genetic-Results-Specialist) on JazzHR, "Genetic Results Specialist", recorded on 2026-08-11 at 17:11:37 IST by the old app's survey of forms. JazzHR draws the US disability form CC-305 at the end of the application. The form is signed in a field labelled only "Name", and no heading stands over it. SHA-256: `bac13ecabe1c7a23ec7896c2eb4061ef6ded2c44637063d2a1f7c9834406ac7f`.

The recording holds the element of the disability form and nothing else of the page. It leaves out the scripts, the comments, and the 2 attributes that the survey and JazzHR's own tests put on a field.

## The sent resume on Rillet's form

A further file, `ashby-resume-uploaded.html`, is from [Rillet's posting 6b2d67ca-7798-4321-96c3-4198ddbc95a4](https://jobs.ashbyhq.com/rillet/6b2d67ca-7798-4321-96c3-4198ddbc95a4/application) on Ashby, for an account executive, recorded on 2026-08-11 at 18:08:21 IST by the old app's test of uploads. The old app had put a made-up resume in the field "Resume", and the page had sent it. So the page shows the name of the file, a button to delete it, and "Replace". SHA-256: `35de2c4cf3a62d97aab6df060bd7e0c9ee6c0681681ba6eca239dafd7ac77cc8`.

The same test logged what the page sent during the upload, on 10 forms of 10 employers on Ashby. Each time it sent 3 requests with a POST: `ApiCreateFileUploadHandle` at once, the file itself after about 1 s, and `ApiSetFormValueToFile` after 2 to 3 s.

The recording holds the form's element, with the box "Autofill from resume", the first 5 questions and the button "Submit Application". It leaves out these parts:

- the other 9 questions. 4 of them are pairs of buttons, "Yes" and "No", that need the scripts of the page
- the scripts and everything outside the form
- the style sheet, which the old app did not record
- the mark that the old app put on each field

## The questions of real forms

`captured.json` holds questions of real application forms, word for word, with the address of each posting. The tests in `crates/core/src/apply/rules/captured_test.rs` read it. Nothing was sent to any of these employers for this file.

- **Read by the app.** A form with `"by": "form.js"` was open in the app's own headless Chrome on the day in `read`. The app's own reader, `crates/core/src/apply/form.js`, gave each field, and the app opened each list for its answers. The app keeps the first 600 characters around a field in `about`.
- **Read by the lab.** A form with `"by": "lab"` comes from the lab's run on that posting. The lab kept the label, the kind of field, the list and whether the form requires it. The other parts of the field are empty here. It kept no answers of the lists of HPE, Motorola Solutions and OneTrust, so `options` is empty there. The form may be closed now.
- **Read from a recording.** A form with `"by": "recording"` was recorded by the old app's survey on 2026-08-11. The app's own reader read that recording on the day in `read`.

The reader gives `signs` since 2026-12-31, after these readings. It is `false` on every question here by hand. No question here asks for a name, so the rule that uses `signs` reads none of them.

A form here has only the questions that a test names. The others were cut. `crates/core/tests/form_state/answers.rs` writes 3 of the questions to the store as the app does, in their own words.

## The questions on a right to work, a notice, a start and a pay

`questions.txt` holds 1 question on a line, with a tab between its 6 cells. The test in `crates/core/src/apply/rules/whole_test.rs` reads it.

| Cell | What it holds |
|---|---|
| 1 | The posting that asked the question, or `check` for a wording that a check of the rules made |
| 2 | The employer's name, if the question names it |
| 3 | The options with ` \| ` between them, `1 box` for a box alone, or nothing for a text field |
| 4 | What a rule says to a candidate who gave no fact |
| 5 | What a rule says to a candidate who gave each fact. If the right to work changes it, the cell holds 3 answers: for no visa, for a visa later, and for a visa now |
| 6 | The question, word for word |

- **578 questions are from live forms.** The lab read most of them in its runs on those postings, and cell 1 names the site, the employer and the posting of each. A name that starts with `wk-` is an employer on Workable, and some of these name no posting. The app's own reader gave the others on 2026-12-31, from the forms at those addresses. Nobody sent an application for this file. If several forms ask a question in the same words, the file holds it once.
- **169 wordings are from checks of these rules** on 2026-12-31 and 2027-01-01. No live form asked them. Each one has a word that changes its answer, such as "in the EU".
- **Cells 4 and 5 are ours.** An agent wrote each answer on the right to work from the meaning of the question. The other answers are those of the rules before 2027-01-01, and an agent read each one and corrected the wrong ones.

## The readings of 7 forms on Jotform

`jotform-readings.json` holds all 354 fields of 7 employers' application forms on Jotform, in the order of the page, with the address of each form. The app's own reader, `crates/core/src/apply/form.js`, gave them in the app's own headless Chrome on 2026-12-31 at 09:48 to 09:51 IST. These are the readings from before the app touched a form, and the app sent nothing to these employers. The test in `crates/core/src/apply/rules/captured_test.rs` reads the file.

The values in `value`, such as "12-31-2026", are the ones that the page itself held when it opened. The options of the lists were cut, so `choices` is empty. The reader gives `signs` since commit `c90d783f` of that day, after these readings, so it is `false` here by hand. The readings do not say whether the page calls a field a signature.

## The readings of Cook's and TLC Nurseries' forms

`contact-readings.json` holds all 145 fields of 2 employers' application forms, [Cook's Buffet](https://cooksbuffetdeland.com/apply.html) with 48 and [TLC Nurseries](https://www.tlcnurseries.com/employment) with 97, in the order of the page. The app's own reader gave them on the same morning and in the same way as the 7 on Jotform, and the app sent nothing to these employers. The options of the lists were cut, and `signs` is `false` by hand, as there. The test in `crates/core/src/apply/rules/contact_test.rs` reads both files.

## The 2 addresses of MedSpeed

A further file, `jobvite-2-addresses.html`, is from [MedSpeed's posting onJyAfwY](https://jobs.jobvite.com/medspeed/job/onJyAfwY/apply) on Jobvite, "Box Truck Driver", recorded on 2026-08-11 at 17:31:36 IST by the old app's survey of forms. The form asks for the candidate's address, and later under the same heading for an "Address" once more. SHA-256: `09bf7d6e95edfdf38ea9dda845ff299af3acb75689afe11555f84e0cfa0a1ef1`.

The recording holds the first 21 questions of the form, up to "Expiration Date", and its button to send. It leaves out the questions after them, the part for the resume, the scripts, the comments, the frames, the images, and the attributes that Angular, Jobvite's own scripts and the survey put on an element.

## The title of the job over Liberty's form

A further file, `bamboohr-under-the-title.html`, is from [Liberty's posting 5](https://liberty.bamboohr.com/careers/5) on BambooHR, "Videographer", recorded on 2026-08-11 at 18:13:21 IST by the old app's survey of forms. BambooHR draws the title of the job over the fields, and the app's reader took it as their heading. SHA-256: `6fc11e88cd4c03c91613885a9ddd474e8f623ba57ddc832b89f9052de87feed3`.

The recording holds the title, the field that catches robots, and the 7 fields for the name, the email, the phone and the address. It leaves out the menus for the state and the country, the rest of the form, everything outside it, the scripts, and the attributes that the survey put on a field. The test writes other titles in place of "Videographer", because no recorded form is for a recruiter.

## 1 form for the candidate and 2 references

A further file, `lever-references.html`, is from [D.A. Davidson's posting 53513337](https://jobs.lever.co/dadavidson/53513337-c323-4322-8684-0f4d9a3832f1) on Lever, recorded on 2026-08-11 at 17:11:37 IST by the old app's survey of forms. The form asks for the candidate's name, email and phone, then under "Personal Information" for the same once more with the address, and under "References" for 2 people. SHA-256: `22b21e9390e33129e3fbb783cdadab884d21fcdce048d686ffc52797c5ef8e71`.

The recording holds these 3 sections and the button to send. It leaves out the other questions, the part for the resume, the scripts, the images, the hidden inputs, and the attributes that the survey put on a field.
