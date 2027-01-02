# Finds you jobs verification map

This folder is the maintained source for verifying what a user can see and do in Finds you jobs. Read this index before you drive the app, then use the matching feature file as the recipe. [`SKILL.md`](../SKILL.md) explains each command.

## Baseline preconditions

- Run every command from the repo root. `qa.py` means `python3 .claude/skills/verify-findsyoujobs/qa.py`.
- Start from `qa.py launch`, which gives the run a new empty data folder. `<run>` is the folder it prints.
- A new data folder opens [onboarding](./onboarding.md). Every other recipe starts after it, so take [the short way through](./onboarding.md#the-short-way-through) first. It leaves a resume, 1 job title and no AI model.
- Require `qa.py doctor --run <run>` to print no `FAIL` line.
- Drive only a run you launched in this session.

## Driving conventions

- Start every recipe from a fresh launch unless its preconditions say otherwise.
- Name each control by the role and the name that `qa.py snapshot` shows.
- Treat every command as literal. Keep quoted names unchanged.
- A fresh launch shows English. After a language change, the names in a recipe change with it, and the recipe says which language it expects.
- Use `qa.py wait` for a result that arrives later.
- Run `qa.py cleanup --run <run>` at the end, after a failure too.

## Proof and skip reporting

- Capture the action and the state that follows: `qa.py shot` before the step and after it.
- Look at each picture. The `.txt` file beside it holds the page's language, direction, theme and snapshot.
- A change the app saves needs a second view: quit, launch on the same run, and read the value again.
- Record the feature ID with every file you cite, such as `settings-language`.
- Report a path you could not drive with the command you tried and what stopped it.
- Never report a skipped path as verified through another path.

## Feature entry contract

Each feature file starts with an H1 title and 1 paragraph on what the user sees. It then has exactly 4 H2 sections in this order:

1. `Sub-features` lists short IDs with 1 line for each behaviour.
2. `How to get to it (user POV)` lists every way a user reaches it.
3. `Driving it with qa.py` starts with `Preconditions:` and pairs each user action with an exact command and the result to observe.
4. `Gotchas` lists traps that waste or spoil a run.

Keep how the code works out of the map. Name only user paths, stable names, required state, commands and what proves the result.

## Features

Each file covers 1 part of the app, named as in [the test plan's list of parts](../../../../coding-agent/docs/test.md#21-the-parts). Add a file when a part gains its first screen.

- [The window and the sidebar](./window.md) covers the launch, the window's title and size, the first screen, the sidebar and the screen that says the app could not start.
- [Onboarding](./onboarding.md) covers the 7 steps of a first launch in 1 card, a change of a finished step, a computer with no Google Chrome, the job-search mailbox, a quit half way, and Settings' Job search.
- [Discover](./discover.md) covers the companies a user follows, the scan, the list with its filters, a job's detail and what a restart keeps.
- [Scoring](./scoring.md) covers what a score needs, a run over the list, the score in each row, the Fit card, the order and the filter by score, and what a restart keeps.
- [Tailoring](./tailoring.md) covers "Start application", the tailored resume, what changed in it, the edit, a new version with guidance, a version the check holds back, the PDF and what a restart keeps.
- [Applications](./applications.md) covers logging an application, the board, the search, the stage, the notes, the history and what a restart keeps.
- [Referrals](./referrals.md) covers the sign-in to LinkedIn, the people at each company, the asks, the question which company an employer is, the wait, the pauses and what a restart keeps.
- [Activity](./activity.md) covers everything that went out under the user's name, what proves each act, the filters, the pages and what a restart keeps.
- [A row beside its browser, the live view](./live-view.md) covers the steps of an application, the employer's form as the app fills it, the wait for its first picture, leaving it and coming back, and how a run ends. It also covers taking control, handing back and a CAPTCHA.
- [Casey](./casey.md) covers the chat over every screen: a turn with its plan, the undo, the stop, and what a spend limit, a refused key and a missing model show.
- [Mail](./mail.md) covers the consent, a sign-in with Google, a mailbox with an app password and what the app may read in it, the move of an application by a mail, a mail that fits none, and what a restart keeps.
- [Usage and the spend limits](./usage.md) covers the spend, the calls and the tokens, the 2 limits, a run that waits for a limit or a busy provider, and what a restart keeps.
- [My resume](./resume.md) covers the upload, the resume check, the editor, the second file and what a restart keeps.
- [Settings: the language and the theme](./settings.md) covers the nav between the sections, the 13 languages, the 3 themes, the text direction and what a restart keeps.
- [Settings: AI models](./ai-models.md) covers a plan through its command-line tool, a provider's key and address, a refused key, the model of each kind of work and what a restart keeps.
- [Settings: Applicant details](./applicant-details.md) covers a refused email, phone or link, a country with no answer yet, a notice period with no days, and what a restart keeps.
- [Settings: About](./about.md) covers the version, the build, the computer and the licences.
- [The data folder](./data-folder.md) covers the files the app writes while it runs and what a quit leaves.
