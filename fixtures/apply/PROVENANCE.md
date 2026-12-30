# Where these forms come from

Each file is a real employer's form as Chrome held it, recorded on the employer's own site in a state where a run went wrong. No agent wrote a form here, and nobody pressed Submit to record one.

## The lost resume

Both files are [InMobi's posting 8410783](https://job-boards.greenhouse.io/inmobi/jobs/8410783) on Greenhouse, "Group Product Manager – Ads Intelligence Platform (ML)", recorded on 2026-12-30. The page's script puts a file in the form only after it got the keys for the upload, which it asks for after the page's load event. Chrome gave the file input a made-up resume 150 ms after that event, before the keys came. The recording is the page 6 s later.

| File | Recorded at, IST | What the page did with the resume | SHA-256 |
|---|---|---|---|
| `greenhouse-resume-refused.html` | 23:19:42 | It drew "Cannot read properties of undefined (reading 'uploadFile')" under the field, and did not take the file | `41e0794907c1b84a09e6a783710112f195d20a8c09b6eab9fde5f3a96aff3b17` |
| `greenhouse-resume-ignored.html` | 23:18:24 | It drew nothing, and did not take the file | `5545e50682f358189deed30dc84b8d4f5064031bd9bf2a47fd958f4015cefccd` |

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
