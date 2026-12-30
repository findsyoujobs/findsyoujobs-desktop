# Where these forms come from

Each file is a real employer's form as Chrome held it, recorded on the employer's own site in a state where a run went wrong. No agent wrote a form here, and nobody pressed Submit to record one.

Both files are [InMobi's posting 8410783](https://job-boards.greenhouse.io/inmobi/jobs/8410783) on Greenhouse, "Group Product Manager – Ads Intelligence Platform (ML)", recorded on 2026-12-30. The page's script puts a file in the form only after it got the keys for the upload, which it asks for after the page's load event. Chrome gave the file input a made-up resume 150 ms after that event, before the keys came. The recording is the page 6 s later.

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
