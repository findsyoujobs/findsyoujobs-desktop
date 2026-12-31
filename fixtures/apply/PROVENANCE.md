# Where these forms come from

Each HTML file is a real form as Chrome held it, recorded on the site that serves it in a state where a run went wrong. All but 1 are an employer's own form. No agent wrote a form here, and nobody pressed Submit to record one.

The 2 resume files are [InMobi's posting 8410783](https://job-boards.greenhouse.io/inmobi/jobs/8410783) on Greenhouse, "Group Product Manager – Ads Intelligence Platform (ML)", recorded on 2026-12-30. The page's script puts a file in the form only after it got the keys for the upload, which it asks for after the page's load event. Chrome gave the file input a made-up resume 150 ms after that event, before the keys came. The recording is the page 6 s later.

| File | Recorded at, IST | What the page did with the resume | SHA-256 |
|---|---|---|---|
| `greenhouse-resume-refused.html` | 23:19:42 | It drew "Cannot read properties of undefined (reading 'uploadFile')" under the field, and did not take the file | `41e0794907c1b84a09e6a783710112f195d20a8c09b6eab9fde5f3a96aff3b17` |
| `greenhouse-resume-ignored.html` | 23:18:24 | It drew nothing, and did not take the file | `5545e50682f358189deed30dc84b8d4f5064031bd9bf2a47fd958f4015cefccd` |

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

Its style sheet is on another host, so the recording leaves it out. The app reads the same fields without it.

HTML can't hold the file that an input holds, so the app under test puts its own resume in.

The recording leaves out these parts of the page:

- the scripts, the frames, the images, the `meta` and `link` tags, and the reCAPTCHA badge
- the job's own text
- the 244 countries in the phone field's list
- every style rule that matches nothing in what is left, and the fonts

`code-step.json` is what the app's own reader, `crates/core/src/apply/form.js`, gave for the fields of [Senior AI Engineer at Emergence AI](https://job-boards.greenhouse.io/emergenceai/jobs/4514510009) on 2026-12-30, once the page wanted a mailed code. Nobody clicked Submit for it. The app was on the real page in its own Chrome, and a script gave Greenhouse's own form component the state that the server's answer gives it. The page then drew its code step by itself. `code` holds all its fields, and `refused` the 8 boxes after an error. The address and the words "This code is not right." are ours, because the server sends those.
