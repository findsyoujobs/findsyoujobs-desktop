# Where these forms come from

Each file is a real employer's form as Chrome held it, recorded on the employer's own site in a state where a run went wrong. No agent wrote a form here, and nobody pressed Submit to record one.

## Qube Cinema on JazzHR

`jazzhr-attach-resume.html` is [Qube Cinema's posting N7n5aXXsLc](https://qubecinema.applytojob.com/apply/N7n5aXXsLc/AI-Engineer-Digital-Transformation), for an AI engineer in Chennai, recorded on 2026-12-31 at 02:44:27 IST. JazzHR runs applytojob.com. Its form hides the file input until a press on "Attach resume", so a file that goes in before that press shows nowhere on the page. SHA-256: `1bad31e55f9d0480a89a67a851aee88ab6e494da5200791863d4528a003dc219`.

Chrome first pressed "Reject All" on the cookie banner, as the app does, and the recording is the page after that. Then Chrome pressed "Attach resume" and noted each change to the page. There were 2: `#resumator-resume-upload-wrapper` lost its class `none`, and `#resumator-resume-options` got `display: none`. The 1 script in the file plays back these 2 changes at the same press, in place of the page's own script.

The recording leaves out these parts of the page:

- the page's scripts, the comments, the frames with the CAPTCHA, the images, and the `meta` and `link` tags
- the job's own text and the employer's welcome text
- the employer's host in the form's address, so that a test can send nothing to the employer
- every style rule that matches nothing in what is left, and the fonts

## InMobi on Greenhouse

Both `greenhouse-*` files are [InMobi's posting 8410783](https://job-boards.greenhouse.io/inmobi/jobs/8410783) on Greenhouse, "Group Product Manager – Ads Intelligence Platform (ML)", recorded on 2026-12-30. The page's script puts a file in the form only after it got the keys for the upload, which it asks for after the page's load event. Chrome gave the file input a made-up resume 150 ms after that event, before the keys came. The recording is the page 6 s later.

| File | Recorded at, IST | What the page did with the resume | SHA-256 |
|---|---|---|---|
| `greenhouse-resume-refused.html` | 23:19:42 | It drew "Cannot read properties of undefined (reading 'uploadFile')" under the field, and did not take the file | `41e0794907c1b84a09e6a783710112f195d20a8c09b6eab9fde5f3a96aff3b17` |
| `greenhouse-resume-ignored.html` | 23:18:24 | It drew nothing, and did not take the file | `5545e50682f358189deed30dc84b8d4f5064031bd9bf2a47fd958f4015cefccd` |

HTML can't hold the file that an input holds, so the app under test puts its own resume in.

The recording leaves out these parts of the page:

- the scripts, the frames, the images, the `meta` and `link` tags, and the reCAPTCHA badge
- the job's own text
- the 244 countries in the phone field's list
- every style rule that matches nothing in what is left, and the fonts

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
