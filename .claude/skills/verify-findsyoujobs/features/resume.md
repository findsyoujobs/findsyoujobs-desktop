# My resume

A user gives the app a resume file, reads what the app made of it, fixes it by hand, and finds it again at the next start.

## Sub-features

- `resume-empty` asks for a file and names the 5 kinds the app reads: PDF, DOCX, ODT, Markdown and TXT.
- `resume-import` shows a picked file as a page and saves nothing yet.
- `resume-refused` names the file the app could not read, the reason and the error code.
- `resume-check` lists what a recruiter would miss, or says that the check found nothing to fix.
- `resume-use` keeps the picked file as version 1, or as the next version. "Continue" does it in onboarding, and "Use this resume" in My resume.
- `resume-paste` takes the text of a resume in onboarding, for a user with no file or with a scan.
- `resume-edit` opens the text as markdown, and Save keeps it as the next version.
- `resume-replace` names the version a second file replaces, and "Keep the old one" leaves that version.
- `resume-kept` shows the same resume after a quit and a new start.

## How to get to it (user POV)

- Choose the button "My resume" in the sidebar.
- Reach the step "Your resume" of onboarding.

## Driving it with qa.py

Preconditions:

- A fresh launch at the step "Your resume" of [onboarding](./onboarding.md#the-short-way-through), so no resume is kept and the language is English.
- `qa.py doctor --run <run>` prints no `FAIL` line.
- `<files>` is `crates/docs/tests/fixtures/resumes`.

- **Read the empty screen.** Run `qa.py shot --run <run> resume-empty`. The snapshot has `- heading "Upload your latest resume" [level=2]` and `- button "Choose a file"`.
- **Pick a file the app does not read.** Run `qa.py upload --run <run> --role button --name "Choose a file" --file <files>/formats/marguerite-oyelaran.doc`, then `qa.py wait --run <run> --line alert`. The snapshot has `- heading "The app could not read marguerite-oyelaran.doc" [level=2]` and `- text "doc_format_unsupported"`.
- **Paste the text in place of the file.** Run `qa.py click --run <run> --role button --name "Paste the text"`. The snapshot has `- textbox "The text of your resume, in markdown"` and `- button "Continue" [disabled]`. Run `qa.py click --run <run> --role button --name "Cancel"`.
- **Pick a PDF.** Run `qa.py upload` with `--file <files>/libreoffice/marguerite-oyelaran.pdf`, then `qa.py wait --run <run> --line article`. The snapshot has `- button "Replace file"`, `- text "The resume check found nothing to fix."` and `- text "Continue saves it, and so does opening another step."`.
- **Keep it.** Run `qa.py click --run <run> --role button --name "Continue"`, then `qa.py wait --run <run> --line 'heading "What you want"'`.
- **Open the screen.** Finish onboarding, then run `qa.py click --run <run> --role button --name "My resume"`. The snapshot has a text that starts with "Version 1".
- **Edit it.** Run `qa.py click --run <run> --role button --name "Edit"`, then `qa.py fill --run <run> --role textbox --name "The text of your resume, in markdown" --value "<text>"`, where `<text>` is `<files>/libreoffice/marguerite-oyelaran.md` with no phone number. Run `qa.py click --run <run> --role button --name "Save"`, then `qa.py wait --run <run> --line article`. The snapshot has `- text "It has no phone number."` and a text that starts with "Version 2".
- **Confirm it is kept.** Run `qa.py quit --run <run>`, `qa.py launch --run <run>`, `qa.py click --run <run> --role button --name "My resume"`, `qa.py wait --run <run> --line article` and `qa.py shot --run <run> resume-kept`. The snapshot has the same version, finding and words.
- **Pick a second file.** Run `qa.py upload --run <run> --role button --name "Import a resume file" --file <files>/edge/text-then-scan.pdf`, then `qa.py wait --run <run> --line 'button "Keep the old one"'`. The snapshot has `- text "It replaces version 2 when you use it."` and `- text "A page of the PDF is a picture, so its text is missing."`. Run `qa.py click --run <run> --role button --name "Keep the old one"`. Version 2 shows again.

## Gotchas

- `upload` hands the file to the page. The system's own file dialog is not driven here.
- `fill` replaces the whole text, so give it all of the resume.
- The finding about a page that is a picture shows only before the save. The markdown does not hold that fact.
