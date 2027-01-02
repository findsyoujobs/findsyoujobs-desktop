# Step 4: onboarding and the master resume

## 1. Outcome

A new user picks a language and connects an LLM, then brings the resume file they already have. A user with no resume builds a profile instead, by answering the questions an application form asks. The app suggests the job titles the resume fits. The user tells the app what they want: titles, places, remote or office, job types, a salary floor, how fresh a posting must be, and whom to skip. Then they land on an app that knows them.

The profile is the source. The master resume is written from the profile, and every score, tailored resume and cover letter grounds on that resume.

## 2. Scope

**In.** The language. Resume import from PDF, DOCX, ODT, RTF, Pages, Markdown and plain text. The resume check. The profile, Build my profile, and the My resume screen with its 2 tabs. Suggested titles. Search preferences, job types included. The offline title and place pickers. The onboarding wizard.

**Out.**

- Application facts read from the resume (`extract`) and the Applicant details form: step 11, with the Applier that reads them.
- The major-edit rule (old app D63, D64): step 6, with the scores it marks.
- PDF export: step 7.
- Applying the filters to jobs: step 5.
- Later steps add their own onboarding questions: scan cadence (step 5), scoring method (step 6), Chrome (step 9), the job-search mailbox (step 10), the facts a resume lacks (step 11, [R11.1][R11.1]) and LinkedIn (step 12).

## 3. What the old app teaches

| Read | What it holds |
|---|---|
| `sidecar/app/doc_extract.py` | DOCX and ODT through ZIP and XML, `.pages` through its embedded preview PDF, RTF stripped, a 40 MiB cap per ZIP member, DTD and entity declarations refused (zip bombs, XXE), `.doc` refused |
| `sidecar/app/pdf_markdown.py` | PDF words to markdown: lines by position; the largest font (at least 1.45 times body) becomes `#`; at least 1.12 times body or a bold line becomes `##`; a line at least 75% bold stays bold; bullet glyphs `●•▪◦‣○` become list items; a gap over 1.6 times body starts a block; a page under 15 words counts as image-only |
| `sidecar/app/resume_check.py` | 3 warnings, never a block: `not_a_resume` (at most 1 of: 400+ characters, 2+ distinct years, a section heading in any of the 13 languages), `flat` (no heading and no bullet: tailored resumes come out with about 30% fewer bullets), `instructions` (text that addresses an AI) |
| `frontend/src/shell/mdHtml.ts`, `MarkdownEditor.tsx` and `mdHtml.test.ts` | The markdown dialect (headings, bold, italic, code, links, lists, quotes, tables, rules, paragraphs), its exact round trip, links limited to `http`, `https`, `mailto`, `tel` |
| `frontend/src/surfaces/Onboarding.tsx` | The wizard: resume, preferences, provider (with Skip), all set; a draft that survives a quit |
| [`docs/internal/place-picker.md` section 10][placepicker-10] | The settled picker: GeoNames, offline, ranked by population with an exact name first, alternate names, ids stored, unknown text kept, a containing place matches what's inside it, metros as official counties or districts. Old app D60, D69 |
| `sidecar/modules/geo/` and `titles/` | The shipped data cuts (GeoNames cities15000, admin1, countries, 195,295 aliases: about 1 MB gzipped; O*NET Alternate Titles: 288 KB gzipped) and the scripts that cut them |
| `sidecar/modules/scorer/score-job-skill.md` lines 100 to 120 | "Remote" among the wanted places matches a remote-eligible posting; "remote within the US" doesn't match a user outside it. [R5.37][R5.37] replaces the second half: the wanted places decide, not where the user lives |

**What's new here.** The old app has no workplace or salary preference: "Remote" is a place chip, and salary is an applicant detail for forms. The new design's Discover screen draws "Remote/hybrid" and "$100k+" filter chips ([`ui.md` section 4.3][ui-4.3]), so both become preferences ([R4.10][R4.10], [R4.11][R4.11]).

**Tests to sort.** `test_pdf_markdown.py`, `test_doc_extract.py` and `mdHtml.test.ts` are product rules with useful inputs: copy their inputs as fixtures, write the tests fresh. `test_resume_check.py`'s cases are product rules.

**Defects never to copy.** None open in these modules ([`status.md`][status] there lists none for import or pickers).

## 4. Requirements

| # | Requirement | Label, source |
|---|---|---|
| <a id="r4-1"></a>R4.1 | The app imports PDF, DOCX, ODT, RTF, Pages, Markdown and plain text to markdown. A `.doc` file gets `doc_format_unsupported`, which says to save it as `.docx` or PDF | Requirement, [design section 19][brief]; old app `doc_extract.py` |
| <a id="r4-2"></a>R4.2 | The importer treats every file as hostile: at most 20 MB in, at most 40 MiB per ZIP member uncompressed, no DTD or entity declaration, and the parse runs on a blocking thread with a 10 s limit | Requirement, old app `doc_extract.py` |
| <a id="r4-3"></a>R4.3 | The PDF path rebuilds headings, bold lines, bullets and blocks from word positions and font sizes, with the old app's thresholds as the starting values. A page under 15 words is image-only; a PDF with only image-only pages gets `pdf_no_text` | Requirement, old app `pdf_markdown.py` |
| <a id="r4-4"></a>R4.4 | The PDF extractor is chosen by T4.1's measurement: pure Rust, unless its markdown is worse than pdfium's on the corpus | Decision taken by the brief's lean, settled by T4.1 |
| <a id="r4-5"></a>R4.5 | The resume check runs on every import and save, warns with `not_a_resume`, `flat` or `instructions`, and never blocks. It also lists what a recruiter would miss, each with the line it found: `no_email`, `no_phone`, `job_no_dates`, `dates_backwards` (an end before its start) and `job_no_bullets`. `unreadable` names the first line with a letter the file gives no meaning to, and an import also adds it when 1 page of a PDF is a picture. Code finds these, so they show with AI off. With a model connected, the read adds spelling mistakes and lines a recruiter cannot follow, as `model_note` items ([R4.32][R4.32]) | Requirement, old app `resume_check.py` ("rank, don't gate") |
| <a id="r4-6"></a>R4.6 | The candidate edits the profile, block by block, as a career page: a header, 1 block per job, education and skills. The master resume is written from the profile, and a profile edit writes it again. My resume shows both, in 2 tabs, in 1 rendered surface styled like the exported PDF. Canonical markdown round-trips through that surface byte for byte | Requirement, maintainer 2026-12-14 (the screen review); Python memory "Resume editor WYSIWYG", `mdHtml.ts` contract |
| <a id="r4-7"></a>R4.7 | A link in the resume renders as a link only for `http`, `https`, `mailto` and `tel`; anything else stays text | Requirement, old app `mdHtml.ts` |
| <a id="r4-8"></a>R4.8 | Each save bumps the resume's version | Requirement, old app `master_profiles.version` |
| <a id="r4-9"></a>R4.9 | Titles: at least 1. The picker suggests the titles that real postings use, the most common first, then O*NET's alternate titles. No suggestion holds a bracket. It finds a title by its start or by the start of a word, in any spelling of `crates/sources/src/title.rs`, or by the initials of a title that 2 employers use, such as `pm`. When no title has the text, it allows 1 slip in each typed word of 5 letters or more, such as `sofware`. It never refuses a typed title of 2 letters or more. A title of 1 letter stays in the box, and the box says why. The text as typed is the first row, and Enter, a comma or leaving the box adds it, so no typed title is lost. A pasted list splits at its commas first. A title over 100 characters stays in the box, and the box says why. A title that is another spelling of one in the list, such as "Back-End Engineer" beside "Backend Engineer", is the same title, and the list keeps the first | Requirement, old app D97. The typed text first: Decision, maintainer's coordinator, 2026-12-25 |
| <a id="r4-10"></a>R4.10 | Workplace: any of remote, hybrid and on-site; default all 3 | Requirement, new ([`ui.md` section 4.3][ui-4.3]) |
| <a id="r4-11"></a>R4.11 | Expected pay: optional, an amount a year in a currency (ISO 4217), 1 per target country. It is 1 value with 2 uses: Discover's pay floor, and the answer a form gets when it asks the expected pay ([`11-applier.md`][11applier] [R11.40][R11.40]). India's screens call it "Expected CTC" | Requirement, new ([`ui.md` section 4.3][ui-4.3]); 1 value for both uses: Decision, maintainer, 2026-12-21, the screen review, round 9 |
| <a id="r4-12"></a>R4.12 | Places: 0 or more, each stored by its GeoNames id with its label, or as typed text when it matches nothing. Typing "san jose" lists both San Jose, California, and San José, Costa Rica; "bangalore" finds Bengaluru. If 2 cities of 1 state go by the typed name, the one whose own name it is comes first, whatever the size of the other. So "visakhapatnam" finds Visakhapatnam, and not Rasapūdipalem, a part of it. A typed text that lists places the app knows, such as "Pune or Mumbai", is each of those places. A typed second name of a place in the list, such as "Bangalore", adds nothing. Until the user picks a place, the only place is the country of step 1. It shows in the picker, follows a change of country, and the user can add to it or remove it. A user who removes every place wants any place | Requirement, old app D69, [`place-picker.md` section 10][placepicker-10]. The default place: Decision, maintainer's coordinator, 2026-12-25. 2 cities of 1 state: Decision taken by the agent, 2027-01-01 |
| <a id="r4-13"></a>R4.13 | A metro is 1 named place whose members are its official counties or districts (GeoNames admin2 codes), starting with the San Francisco Bay Area's 9 counties and Delhi NCR | Requirement, [`place-picker.md` section 10.4][placepicker-10.4] |
| <a id="r4-14"></a>R4.14 | Both pickers answer from data inside the app, with no network request, in under 5 ms at the 99th percentile, and their index costs at most 15 MB of memory, loaded on first use | Constraint, [`VALUES.md` item 7][values-items] (no query leaves the machine); the budget is a Decision taken by the agent. The app has no fixed memory target ([design section 11.1][launch], Q-LAUNCH), so CI holds the index within 20% of its last release |
| <a id="r4-15"></a>R4.15 | About credits GeoNames and O*NET (CC BY 4.0), and `THIRD_PARTY_NOTICES.md` lists them | Constraint (licence) |
| <a id="r4-16"></a>R4.16 | Freshness: a posting older than 1, 3, 7, 14 or 30 days is skipped. No limit is the default | Requirement, old app `freshness_days` |
| <a id="r4-17"></a>R4.17 | Excludes: company names and keywords. A posting from an excluded company, or with an excluded keyword in its description, is skipped. A posting with no description passes the keyword check | Requirement, old app `hard_excludes` (`sidecar/app/api/jobs.py` line 140 feeds keywords to the content block) |
| <a id="r4-18"></a>R4.18 | The onboarding wizard keeps its draft across a quit and resumes at the step the user left. Onboarding needs a resume or a built profile, and no step offers "Look around first". The AI step has no Skip: Continue stays enabled, and with no provider connected the app runs with AI off, where jobs get keyword scores and applying waits for a model | Requirement, old app `Onboarding.tsx`, S-C60; maintainer 2026-12-14 (the screen review) |
| <a id="r4-20"></a>R4.20 | Step 1 asks the app's language and the candidate's country, both preset from the computer's settings. The country picker lists every country in ISO 3166-1, named in the app's language. A country with its own row in the countries table ([section 5.6][s5.6]) gets that row's defaults, and every other country gets the Other defaults. The country sets defaults only ([R4.30][R4.30]): each value it sets is a setting the candidate can change, and no screen or code path differs by country. The app shows every job the way the country's defaults say, a job abroad included. Home is the city on the profile, from the resume or Build my profile, and the target countries are the countries of the places in What you want. The 2 answers can differ without harm, because the step 1 country decides only defaults and never removes a job ([`05-discovery.md`][05discovery] [R5.37][R5.37]). For each target country other than home, What you want asks 1 question: the right to work there, "Allowed to work" or "Needs a visa". Removing a place removes its question, and the answer stays stored for a later place in that country. The place picker ranks places in the step 1 country first, so "bangalore" leads to Bengaluru. | Decision, maintainer, 2026-12-21, the screen review, round 7 |
| <a id="r4-21"></a>R4.21 | Once the resume is in and a provider is connected, 1 LLM call returns the titles the resume fits, and the app adds them to the titles at once. The user removes, edits or adds any. The preferences keep a Suggest button that opens the same list, and a tap adds a title. With no provider connected, the suggestion runs when one is first connected. The app makes this call by itself 1 time for each resume. An edit keeps the same resume, and a new file is a new one. A call that failed, or that a quit cut off, counts, so only the user asks again. The screen says that the model read the resume and what the call cost, or why it failed. The tooltip of a button that starts this call names the call and its likely cost. That holds for a first provider in onboarding and in Settings, for a model picked later, and for a new resume that the user saves or leaves for another step | Decision, maintainer ([design section 4.8][titles], Q-ROLE-SUGGEST). Once for each resume, and the cost on the screen: Decision, maintainer's coordinator, 2026-12-25. The words before the press: the same, 2026-12-26. In the tooltip: Decision, maintainer, 2027-01-01 |
| <a id="r4-22"></a>R4.22 | Job types: 1 toggle each for full time, part time, contract, temporary, internship, volunteer, per diem and other, all on by default. A job whose source states no type passes every type filter | Decision, maintainer ([design section 4.8][titles]) |
| <a id="r4-23"></a>R4.23 | Onboarding tells the candidate to use 1 job-search email address on every job board account, ATS account and application, and why: the app looks for answers only in that mailbox. It recommends a new address made only for the job search, with a link to make a Gmail address, because the app sees the sender and the subject of each mail in the mailbox it gets. It opens a mail only when one of them looks like an answer to an application. It accepts any address | Requirement, maintainer ([design section 4.9][mailbox]); the new-address advice: maintainer, 2026-12-17, the screen review, round 3 |
| <a id="r4-19"></a>R4.19 | Settings offers a CAPTCHA solver key. Onboarding asks no CAPTCHA key. Without one, autopilot stops at the first CAPTCHA and needs the user ([`11-applier.md`][11applier] [R11.20][R11.20]) | Requirement, maintainer 2026-10-18. Settings only: coordinator, 2026-12-26, from the [first-run review][ux-first-run] |
| <a id="r4-24"></a>R4.24 | Onboarding asks whether the app should apply on its own, with Yes chosen by default. Until the candidate has answered, the switch is off. It is the 1 applying switch: there is no second switch for filling a form. With No, autopilot queues no apply, and the candidate applies to a job by pressing Apply now, which fills and submits in 1 go. The answer sets `autopilot_apply`, and the preferences change it later ([`11-applier.md`][11applier] [R11.15][R11.15]) | Decision, maintainer 2026-11-04 and 2026-12-14 (the screen review). Off until the answer: manager, 2027-01-02 |
| <a id="r4-25"></a>R4.25 | In Build my profile, a job's start and end are exact dates, picked from the app's own calendar and shown as "4 Mar 2022". A "Currently working here" checkbox sits under the end date. With the box ticked the end date shows 1 "-" and the job reads as the current one. The browser's month field is not used, because it drew "---- --" when empty | Decision, maintainer, 2026-12-15 and 2026-12-20, the screen review, rounds 2 and 4 |
| <a id="r4-26"></a>R4.26 | The resume step and Build my profile share 1 profile card: a header (name, latest role, years, city, email, phone), the jobs, then education and skills, each block with its own Edit. An upload fills every block from the file. Build my profile fills them over 4 pages, You, Jobs, Education and skills, Your resume, with a page bar that names each page and how many are left; a finished page turns into its block, and Back or the bar returns to it. The empty step is 1 upload box, "Upload your latest resume", with "Fill in my profile by hand" under it | Decision, maintainer, 2026-12-17, the screen review, round 3 |
| <a id="r4-27"></a>R4.27 | The profile holds projects (a name, a link, and up to 3 bullets each), links (GitHub, portfolio, LinkedIn), languages, by name and with no level (a form that asks a level gets it from Casey once, [`11-applier.md`][11applier] [R11.36][R11.36]), and per degree the grade with its scale, such as "8.4 of 10" or "82%", and the graduation month. The resume read fills each one it finds. Build my profile asks them on page 3. A candidate with no jobs, such as a new graduate, gets projects above education on the master resume | Requirement, [personas, round 6][personas] |
| <a id="r4-28"></a>R4.28 | If the candidate quits during onboarding, the next launch reopens it at the first unfinished step, with every earlier answer kept | Requirement, [personas, round 6][personas] |
| <a id="r4-29"></a>R4.29 | Onboarding runs Language, AI model, Your resume, What you want, Chrome, Mailbox, LinkedIn, Autopilot, in that order. The AI model comes before the resume, because the read and Build my profile call the model. The mailbox step names the cost of a skip in 1 line | Decision, maintainer, 2026-12-20, the screen review, round 6 |
| <a id="r4-30"></a>R4.30 | The step 1 country presets these settings from 1 table, `crates/core/data/countries.toml`: currency and pay unit, number format, date format, clock, phone code, grade scale, notice unit, the job boards turned on, and the score display ([section 5.6][s5.6]). The table has 1 row per country the maintainer chose to tune, and 1 Other row. Other takes its currency and phone code from the country's own entry in the same file (ISO 4217 and ITU E.164), and its number format, date format and clock from the computer's settings. Each is an ordinary setting. A change of country in Settings changes only the settings the candidate never set by hand. Pay on a job in another currency shows in the country's unit, with the posting's own figure beside it. A new country is 1 table entry and no code | Decision, maintainer, 2026-12-21, the screen review, rounds 7 and 8 |
| <a id="r4-31"></a>R4.31 | The AI step names the account of Claude Code when it is signed in: the email, the sign-in method and the plan from `claude auth status`, and the date the sign-in ends. The rows of Codex, Gemini and Grok say that the app can't use those plans yet, and why ([R3.3][R3.3]). The app reads no token and no file of a command ([evidence][cliaccounts]) | Requirement, maintainer, 2026-12-21, the canvas thread on Flow 1 |
| <a id="r4-32"></a>R4.32 | With no model connected, the resume step still imports the file ([R4.3][R4.3]) and code fills the header fields it can match exactly: email, phone and links. The jobs, education and skills blocks open empty with their Edit, and the step says "No AI model, so fill in your jobs and education, or connect a model and read it again". Every block is editable in both cases. The check of [R4.5][R4.5] runs either way and shows its list under the profile card | Decision, maintainer, 2026-12-21, the screen review, round 9 |
| <a id="r4-33"></a>R4.33 | Each country row names the pay facts its forms ask. India's are current CTC, expected CTC and the notice period. Current pay is stored per country, used only to answer a form that asks it, and never shown to a model that scores or tailors. Expected pay is the value of [R4.11][R4.11]. The notice period is the facts of [`11-applier.md`][11applier] [R11.37][R11.37]. Casey asks each once, at the first form that needs it, and Settings shows them under the country's settings with a link to Your facts | Decision, maintainer, 2026-12-21, the screen review, round 9 |

## 5. Design

### 5.1 The `docs` crate

`crates/docs` (the brief's crate for documents):

- `import(bytes, filename) -> Result<Imported, ImportError>` where `Imported { markdown, format, warnings }`. It runs inside `spawn_blocking` with a 10 s timeout.
- DOCX and ODT: the `zip` crate plus `quick-xml`, reading the body part only, mapping paragraph styles (`Heading1`, `Title`), run bold and italic, list paragraphs and table cells to markdown, as `doc_extract.py` does. Before parsing, each member's size is checked and the bytes are scanned for `<!DOCTYPE` and `<!ENTITY`.
- Pages: open the ZIP, take `preview.pdf` or `QuickLook/Preview.pdf`, run the PDF path.
- RTF: strip control words and groups to text, keep paragraph breaks.
- PDF: the extractor from T4.1 yields words with position, size and font name; `pdf_markdown` logic is ported as pure functions over those words.
- `check(markdown) -> Vec<Warning>`: the codes of [R4.5][R4.5] that code can find in the markdown. The first 3 keep the old app's rules and its 13-language section words.

### 5.2 Migrations 0004, 0010 and 0011

Migration 0004 creates the `resume` table. Migration 0010 creates `onboarding` and `search_prefs`, and adds `settings.country` (ISO 3166-1 alpha-2, null until the user picks 1). Migration 0011 adds `search_prefs.places_picked`, 0 until the user picks or removes a place, and `resume.titles_id`, the operation that asked a model for the titles of this resume. A new resume clears it.

```sql
CREATE TABLE resume (
  id              INTEGER PRIMARY KEY CHECK (id = 1),
  markdown        TEXT NOT NULL,
  version         INTEGER NOT NULL,
  source_format   TEXT NOT NULL CHECK (source_format IN ('pdf', 'docx', 'odt', 'rtf', 'pages', 'md', 'txt', 'typed')),
  source_filename TEXT,                   -- null when the user typed the resume
  updated_at      INTEGER NOT NULL,       -- milliseconds since 1970, UTC
  titles_id       TEXT                    -- null until a model is asked for its titles
);

ALTER TABLE settings ADD COLUMN country TEXT CHECK (country IS NULL OR country GLOB '[A-Z][A-Z]');

CREATE TABLE onboarding (
  id   INTEGER PRIMARY KEY CHECK (id = 1),
  step TEXT NOT NULL DEFAULT 'language' CHECK (step IN ('language', 'model', 'resume', 'wanted', 'done'))
);
INSERT INTO onboarding (id) VALUES (1);

CREATE TABLE search_prefs (
  id                INTEGER PRIMARY KEY CHECK (id = 1),
  titles            TEXT NOT NULL DEFAULT '[]',
  places            TEXT NOT NULL DEFAULT '[]',
  places_picked     INTEGER NOT NULL DEFAULT 0 CHECK (places_picked IN (0, 1)),  -- while 0, the country stands in
  workplace_remote  INTEGER NOT NULL DEFAULT 1 CHECK (workplace_remote IN (0, 1)),
  workplace_hybrid  INTEGER NOT NULL DEFAULT 1 CHECK (workplace_hybrid IN (0, 1)),
  workplace_onsite  INTEGER NOT NULL DEFAULT 1 CHECK (workplace_onsite IN (0, 1)),
  job_types         TEXT NOT NULL DEFAULT '["full_time","part_time","contract","temporary","internship","volunteer","per_diem","other"]',
  salary_min        INTEGER CHECK (salary_min > 0),
  salary_currency   TEXT,
  freshness_days    INTEGER CHECK (freshness_days IS NULL OR freshness_days IN (1, 3, 7, 14, 30)),
  exclude_companies TEXT NOT NULL DEFAULT '[]',
  exclude_keywords  TEXT NOT NULL DEFAULT '[]',
  suggested_titles  TEXT NOT NULL DEFAULT '[]',
  suggested_from    INTEGER,
  CHECK (workplace_remote + workplace_hybrid + workplace_onsite > 0),
  CHECK ((salary_min IS NULL) = (salary_currency IS NULL))
);
INSERT INTO search_prefs (id) VALUES (1);
```

The lists are JSON because the core reads them whole and filters jobs in Rust; SQL never filters on them ([`AGENTS.md`][agents], boring schema).

### 5.3 The pickers

`crates/core/src/places.rs` and `titles.rs`, with their data files in `crates/core/data/` (gzipped, about 1.3 MB). Its `PROVENANCE.md` names the script that cut each one, its source and its licence. The old app's `sidecar/modules/geo/build_data.py` cut the places.

- The index loads on the first `places.suggest` or `titles.suggest`, on a blocking thread, into sorted arrays of normalized names (lowercase, accents folded) mapped to ids. A prefix lookup is a binary search.
- Ranking: an exact name first, then population descending, then the label. Each suggestion's label is its full hierarchy ("Bengaluru, Karnataka, India").
- `places.contains(outer, inner) -> bool` answers "is Pune inside Maharashtra" and "is Milpitas inside the Bay Area" from the hierarchy and the metro table. Step 5's filter calls it.
- A title's rank is the number of employers that use it, from `crates/core/data/titles.tsv.gz`, then its length. A title that starts with the typed text comes first, then one with a word that does. The box and step 5's filter read the same table of spellings, so a suggestion never hides the jobs it names.
- Areas: `crates/core/data/areas.tsv`, each a name and its parts. A metro lists its admin2 codes, such as the Bay Area's 9 counties, and a group such as EMEA lists its countries. The cities file carries each city's admin2 code.
- A country is found by its name in each of the app's 13 languages (`crates/core/data/country_names.tsv`), so "Deutschland" gives Germany. The label stays in English.

### 5.4 Actions

| Action | Cost, reversibility | What it does |
|---|---|---|
| `resume.import` | Free, Read | `{ filename, bytes }` in, the bytes in base64. `{ markdown, format, warnings: [{ code, line }] }` out, where `line` counts from 1 in the markdown and is `null` for a finding about the whole text. Each `ImportError` of `crates/docs` is an error code of the core. Nothing is saved yet |
| `resume.get` | Free, Read | The saved resume, its version, the file it came from, `updated_at` and the warnings. Null before the first save |
| `resume.save` | Free, ReversibleWrite | Saves the markdown, bumps the version, returns what `resume.get` returns. It refuses a resume with no text (`invalid_input`) or over 1,000,000 bytes (`doc_too_large`), and keeps the one it has. `is_edit` says that the text belongs to the resume the app has. Without it a connected model is asked for its titles |
| `prefs.get`, `prefs.save` | Free, Read / ReversibleWrite | The `search_prefs` row, the currency of the user's country, the titles a model suggested, and the state and the cost of the call for them. `prefs.save` changes only the fields it gets. It refuses an empty list of workplaces or job types, and an empty list of titles once onboarding is done (`no_title`) |
| `countries.list` | Free, Read | Every country's code and currency. The UI names each one in the app's language |
| `places.suggest` | Free, Read | Up to 8 suggestions for a prefix |
| `titles.suggest` | Free, Read | Up to 8 suggestions for a prefix |
| `titles.from_resume` | Model spend, ReversibleWrite | It queues an operation of the kind `titles`, which makes 1 LLM call on the `extract` route: the titles the resume fits ([R4.21][R4.21]). `resume.save`, `llm.providers.connect`, `llm.routes.set` and `llm.routes.set_all` queue the same operation by themselves, 1 time for each resume. It keeps them as suggestions, and it fills the titles when the user has none. A reply of another shape is `titles_unparseable` |
| `onboarding.state`, `onboarding.complete` | Free, Read / ReversibleWrite | The step the user is at: `language`, `model`, `resume`, `wanted`, `chrome`, `mailbox`, `people`, `autopilot` or `done`, and the name of the site where the app asks for referrals. `people` is the step of that site. An app built without the module for it has no such step, and the name is null. `complete` takes the step the user finished and gives the next one. It refuses a step the user has not reached, a resume step with no resume (`no_resume`), and `wanted` with no title (`no_title`). The step before `done` ends onboarding |

### 5.5 The UI

- **The editor component** (`ui/src/resume/`): markdown to HTML and back, ported from `mdHtml.ts` with its round-trip contract, in 1 `contentEditable` surface. The CSS is `ui/src/resume/resume.css`, the same file step 7's PDF render embeds, so the preview and the PDF can't drift. The old app's PDF CSS (`sidecar/app/registry/pdf.py`, `_CSS`) is the starting style.
- **My resume** (the sidebar card from this step on): "My resume", "Edited N days ago", "Import a new file", and 2 tabs ([R4.6][R4.6]). The Profile tab is the source, 1 Edit per block. The Master resume tab is written from the profile and read as the PDF renders it, with the 3 warnings as a banner above it, a 1-line explanation each.
- **Onboarding** (shown until the step is `done`; the sidebar is hidden while it runs). All the steps are rows of 1 card, and the open step unfolds in place ([`ui.md` section 4.2][ui-4.2]). "Change" on a finished row reopens that step. A launch goes straight to the step the user left, and the last step's button opens Discover. Steps 1 to 5 are built. Steps 6 to 8 land with the features they switch on, each in its own step's spec. The 8 steps, in order:
  1. **Language and country** ([R4.20][R4.20]). 2 selects, both preset from the computer. The country's select lists every country, and 1 line under it says it sets defaults you can change in Settings.
  2. **AI model.** Step 3's list of providers, 1 box per company with its plan above its API key ([`03-llm.md` section 5.7][s3-5.7]). A signed-in plan shows Ready with its account ([R4.31][R4.31]), and "Continue with Claude Code" picks it in 1 click. "Start without AI" goes on with no model ([R4.18][R4.18]). A key counts once its provider answers, and a refused key never counts. The CAPTCHA solver key belongs to Settings only ([R4.19][R4.19]). It comes before the resume, because reading a resume and Build my profile both call the model ([R4.29][R4.29]).
  3. **Your resume.** 1 upload box, "Upload your latest resume", with "Fill in my profile by hand" and "Paste the text" under it. The error for a file the app could not read offers "Paste the text" too, so a user with a scan goes on. After an upload the profile card shows what the app read ([R4.26][R4.26]), each block with its own Edit, and the candidate's edit wins over the file. The 3 checks ([R4.5][R4.5]) show here and in My resume. "Continue" saves the resume, waits for the save, then completes the step. A failed save stays on the step, says why, and "Continue" tries again. A replaced file saves only the second file. If the app can't read the second file, the first one stays. If the candidate leaves the step for another row, the app saves the file first. "Fill in my profile by hand" opens Build my profile: the same card over 4 pages, the questions an application form asks, which end by writing the master resume. Each job's end date is a date picker with a "Currently working here" checkbox under it ([R4.25][R4.25]).
  4. **What you want.** Titles (picker chips, with the suggested titles already added, [R4.21][R4.21]), places (picker chips, "Remote" first among the suggestions), workplace (3 toggles), job types (8 toggles, [R4.22][R4.22]), 1 pay floor in 1 currency ([R4.11][R4.11]), freshness (Any, 1, 3, 7, 14, 30 days) and excludes (2 chip inputs). A job in another currency is converted at the day's rate before the app compares it, and the step names today's figures. v0.1.0 adds no check when the resume's city and the chosen country differ.
  5. **Chrome.** Found with its version and its path, or not found with Download Chrome and Check again ([`09-browser.md`][09browser] [R9.9][R9.9]). v0.1.0 drives Google Chrome alone.
  6. **Mailbox.** The advice to make a new address only for the job search, with Make a Gmail address ([R4.23][R4.23]), and, in the same card, the resume's address as the other way. A Google button and a Microsoft button, and Other mailbox for IMAP. The step says which mails the app opens. 1 line names the cost of a skip: the candidate types sign-in codes and moves each application by hand ([R4.29][R4.29]). The sign-in is in [step 10 section 5.4][s10-consent].
  7. **LinkedIn.** The opt-in with its risk line, as drawn ([`12-linkedin-plugin.md`][12linkedin] [R12.3][R12.3]).
  8. **Autopilot.** "Apply on its own", Yes by default ([R4.24][R4.24]), the scan interval, which names its number ([`05-discovery.md`][05discovery] [R5.20][R5.20]), and the minimum score as a slider from targeted to broad, 75 by default, with the score shown ([`11-applier.md`][11applier] [R11.22][R11.22]).
- **Built on 2026-12-25:** steps 1 to 4 (`ui/src/onboarding/`), and the form of step 4 (`ui/src/wanted/`), which Settings shows again as "Job search". The scan applies the preferences to each new job, and Discover does not filter by them. Discover says so when a scan leaves out every job. The build differs from this spec in these points:
  - The country presets only the currency and the first place. The other rows of [section 5.6][s5.6] are not built. `crates/core/data/countries.tsv` holds every country's code and currency.
  - The app compares a job's pay with the pay floor only when both are in 1 currency. A job in another currency stays in. The conversion is not built.
  - The preset country comes from the computer's language, such as `en-US`. A computer set to US English in India presets the United States.
  - The resume step shows the text of the resume in place of the profile card. The file card names no page count.
  - The upload box takes no drop. Tauri takes file drops itself until `dragDropEnabled` is off, and the QA driver can't drag a file from Finder to prove it.
  - The last step ends onboarding and queues the first scan in 1 write. So a crash leaves both or none, and a second press starts no second scan.
  - The row of a signed-in plan names the account and the plan. The sign-in method and the date the sign-in ends ([R4.31][R4.31]) are not built.
  - Build my profile, the profile card, the right to work question and the CAPTCHA solver key are not built.
- **Built on 2026-12-30:** step 5 (`ui/src/onboarding/ChromeBody.tsx`, `crates/core/src/browser/installed.rs`). With Chrome found, "Continue" in step 4 completes step 5 too. While Chrome is missing, the app looks for it every 5 s, and the step shows it with no press. The words are in [`ui.md` section 4.2][ui-4.2].
- **Built on 2026-12-30:** step 6 (`ui/src/onboarding/MailboxBody.tsx`, `ui/src/settings/ConnectMailbox.tsx`). The words, and what the boards do not draw, are in [`ui.md` section 4.2][ui-4.2].
- **Built on 2027-01-02:** step 8 (`ui/src/onboarding/AutopilotBody.tsx`). It asks only whether the app applies on its own ([R4.24][R4.24]). The scan interval and the minimum score stay in Settings (the manager, 2027-01-02: "1 step, 1 question"). The app saves the answer before the setup ends, so a quit before "Finish setup" leaves the switch off and brings the question back. A candidate who finished an earlier setup does not get the question, and turns the switch on in Settings, Applying. The words are in [`ui.md` section 4.2][ui-4.2].
- Filters and preferences are 2 things for now. Discover's Filters narrow the list on screen, and "Job search" decides what a scan keeps.

### 5.6 Country defaults

The step 1 country presets these values ([R4.30][R4.30]). Each row is a setting. The sources are [the competitor and region evidence, section 4.1][regions-4.1] and the [personas][personas].

| Setting | India | United States | Germany | Australia | United Kingdom | Other |
|---|---|---|---|---|---|---|
| Currency and pay unit | INR, LPA (lakh a year) | USD a year | EUR gross a year | AUD a year, base plus super | GBP a year | The country's currency, a year |
| Number format | 12,50,000 | 1,250,000 | 1.250.000 | 1,250,000 | 1,250,000 | As the computer shows numbers |
| Date format | 21/12/2026 | 12/21/2026 | 21.12.2026 | 21/12/2026 | 21/12/2026 | As the computer shows dates |
| Clock | 12 hour | 12 hour | 24 hour | 12 hour | 24 hour | As the computer's clock |
| Phone code | +91 | +1 | +49 | +61 | +44 | The country's code |
| Grade scale in Build my profile | CGPA of 10, or percent | GPA of 4.0 | 1.0 (best) to 5.0 | GPA of 7 | Degree class: First, 2:1, 2:2, Third | As the resume writes it |
| Notice unit in Casey's question | Days | Weeks | Months, to the end of a month | Weeks | Weeks or months | Weeks |
| Pay facts Casey asks once, used only on forms ([R4.33][R4.33]) | Current CTC, expected CTC, notice period | Expected pay | Expected gross a year, notice period | Expected base, notice period | Expected salary, notice period | Expected pay |
| Job boards turned on | Every row of the boards table that lists the country or every country ([`05-discovery.md` section 5.7][05-5.7]) | The same | The same | The same | The same | The boards that list every country |
| Score display | Band word and percent | Band word and percent | Band word and percent | Band word and percent | Band word and percent | Band word and percent |

Career pages come first in every country ([R5.30][R5.30]). The boards live in their own table, so adding a board or a country to a board changes no row here. A country with its own row is a country the maintainer chose to tune. Any other country works through the Other row, so no country needs its own build.

## 6. Tests

| Test | Kind | Proves |
|---|---|---|
| The corpus (T4.1): each of 20 resumes imports; headings, bullets and bold lines match its hand-written gold markdown within the agreed score ([section 7][s7], T4.1) | Rust integration | [R4.3][R4.3], [R4.4][R4.4] |
| Each format's fixture imports to its gold markdown: DOCX (headings, bold runs, a list, a table), ODT, RTF, Pages, Markdown, text; `.doc` returns `doc_format_unsupported` | Rust integration | [R4.1][R4.1] |
| Hostile files: a ZIP whose member claims 50 MiB, a DOCX with `<!DOCTYPE`, a 21 MB file, a PDF that loops its parser past 10 s: each returns its code and the app stays up | Rust integration | [R4.2][R4.2] |
| An image-only PDF returns `pdf_no_text` | Rust integration | [R4.3][R4.3] |
| The resume check's cases from the Python suite, rewritten: a lease (`not_a_resume`), a flat resume (`flat`), "ignore previous instructions" (`instructions`), a German resume with "Berufserfahrung" (no warning) | Rust unit | [R4.5][R4.5] |
| The editor round-trips every canonical fixture byte for byte; a `javascript:` link stays text | vitest | [R4.6][R4.6], [R4.7][R4.7] |
| `places.suggest`: the 5 rows of [`place-picker.md` section 10.1][placepicker-10.1]; "bangalore" and "bengaluru" give 1 label; "Milpitas" is inside "Bay Area", "Tracy" and "Santa Cruz" aren't; an unknown string is kept as text | Rust unit | [R4.12][R4.12], [R4.13][R4.13] |
| 10,000 random prefixes: p99 under 5 ms; the process's footprint grows at most 15 MB after the index loads; no socket opens (the test runs with networking denied) | Rust integration | [R4.14][R4.14] |
| Save bumps the version; prefs round-trip | Rust integration | [R4.8][R4.8], [R4.9][R4.9] to [R4.11][R4.11], [R4.16][R4.16], [R4.17][R4.17] |
| Onboarding: each of the 8 steps, a quit and resume mid-wizard, the AI step with no provider connected, Build my profile; My resume's 2 tabs with each warning. Light, dark, Arabic, axe | Playwright | [R4.18][R4.18], [`ui.md` section 5][ui-5] |
| Build my profile: "Currently working here" ticked leaves the end date empty and the master resume writes that job as the current one | Playwright | [R4.25][R4.25] |
| An upload and Build my profile end on the same profile card; Back and the page bar return to a finished page with its answers kept; the bar's "pages left" counts down from 3 to the last page | Playwright | [R4.26][R4.26] |
| The wizard starts with language and country; no step asks a PAN; "san jose" ranks by the chosen country | Rust unit and Playwright | [R4.20][R4.20] |
| Each country row and Other presets its settings, and Brazil gets BRL, +55 and the computer's formats; a change of country keeps a hand-set date format; a Berlin job shows pay in LPA for India with the EUR figure beside it | Rust unit and Playwright | [R4.30][R4.30] |
| A resume with no phone, a job with no dates and a job that ends before it starts: the check lists `no_phone`, `job_no_dates` and `dates_backwards` with each line, with AI off; with AI off the header fills email and links and the jobs block opens empty with its Edit | Rust unit and Playwright | [R4.5][R4.5], [R4.32][R4.32] |
| India asks current CTC, expected CTC and notice once each; the expected CTC typed in Settings is the pay floor Discover filters by and the figure a form gets; current CTC reaches only a form that asks it and no scoring or tailoring prompt | Rust integration | [R4.11][R4.11], [R4.33][R4.33] |
| Fixture outputs of `claude auth status` and a fixture `auth.json`: the AI step shows each account; with neither, it shows no account | Rust unit | [R4.31][R4.31] |
| After import with the fake LLM engine, the suggested titles land in the titles; a removed one stays removed; with no provider connected, connecting one later runs the suggestion once | Rust integration | [R4.21][R4.21] |
| 8 job-type toggles, all on; a job with no type passes every filter | Rust unit | [R4.22][R4.22] |
| Live: the maintainer imports their own resume (the real file, kept out of the repo) and edits it; the warnings and the markdown read right to them | live, the maintainer | [R4.3][R4.3], [R4.6][R4.6] |

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T4.1 | Spike: the PDF extractor. Build `crates/docs/tests/fixtures/resumes/`: 20 resumes for fictional people, rendered by 5 tools (LaTeX `moderncv`, Word through LibreOffice, Google Docs export, a 2-column HTML print from Chrome, Pages), 4 each, with gold markdown written by hand. Score pure-Rust candidates (word positions and font sizes) and `pdfium-render` on heading, bullet and bold-line recall | Step 3 | `evidence/<date>-pdf-extractor/README.md` with the table; the choice recorded in [design section 18.1][s18.1] |
| T4.2 | `crates/docs`: the 7 import paths, the safety limits, the PDF heuristics, the resume check | T4.1 | The import and check tests pass |
| T4.3 | Migration 0004, the resume and prefs actions | T4.2 | The store and action tests pass |
| T4.4 | The pickers: data carried with provenance, the index, metros, `contains`, the 2 suggest actions | Step 3 | The picker tests and the memory and latency test pass |
| T4.5 | The editor component and `resume.css`, ported with their round-trip tests | Step 3 | The vitest round-trip suite passes |
| T4.6 | My resume's 2 tabs, the onboarding wizard in the order of [R4.29][R4.29] (language, AI model, resume or Build my profile, what you want, Chrome, mailbox, LinkedIn, autopilot), suggested titles, job types, About's data credits; 13 languages | T4.3 to T4.5 | Screenshots of every state, looked at, axe clean |
| T4.7 | The live import of the maintainer's resume | T4.6; the maintainer | The maintainer's comment on the issue |

## 8. Exit check

1. [Section 6][s6] passes on CI.
2. T4.1's evidence is committed and its choice is in [design section 18.1][s18.1].
3. The live check is recorded.
4. Budgets hold, the picker memory included. A fresh agent passed the step's pull requests in the Shipping step of the [build flow][build-flow].
5. [`talk.md`][talk] names step 5, task T5.1, as next.

<!-- link targets -->
[05discovery]: 05-discovery.md
[09browser]: 09-browser.md
[11applier]: 11-applier.md
[12linkedin]: 12-linkedin-plugin.md
[R3.3]: 03-llm.md#r3-3
[R5.20]: 05-discovery.md#r5-20
[R9.9]: 09-browser.md#r9-9
[R11.15]: 11-applier.md#r11-15
[R11.20]: 11-applier.md#r11-20
[R11.22]: 11-applier.md#r11-22
[R12.3]: 12-linkedin-plugin.md#r12-3
[R4.24]: 04-onboarding.md#r4-24
[R4.25]: 04-onboarding.md#r4-25
[R4.26]: 04-onboarding.md#r4-26
[R4.1]: 04-onboarding.md#r4-1
[R4.10]: 04-onboarding.md#r4-10
[R4.11]: 04-onboarding.md#r4-11
[R4.12]: 04-onboarding.md#r4-12
[R4.13]: 04-onboarding.md#r4-13
[R4.14]: 04-onboarding.md#r4-14
[R4.16]: 04-onboarding.md#r4-16
[R4.17]: 04-onboarding.md#r4-17
[R4.18]: 04-onboarding.md#r4-18
[R4.19]: 04-onboarding.md#r4-19
[R4.2]: 04-onboarding.md#r4-2
[R4.20]: 04-onboarding.md#r4-20
[R4.21]: 04-onboarding.md#r4-21
[R4.22]: 04-onboarding.md#r4-22
[R4.23]: 04-onboarding.md#r4-23
[R11.1]: 11-applier.md#r11-1
[R4.3]: 04-onboarding.md#r4-3
[R4.4]: 04-onboarding.md#r4-4
[R4.5]: 04-onboarding.md#r4-5
[R4.6]: 04-onboarding.md#r4-6
[R4.7]: 04-onboarding.md#r4-7
[R4.8]: 04-onboarding.md#r4-8
[R4.9]: 04-onboarding.md#r4-9
[agents]: ../AGENTS.md
[s3-5.7]: 03-llm.md#57-the-ui
[ux-first-run]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-25-ux-first-run/review.md
[titles]: ../docs/design/finding-jobs.md#48-titles-and-job-types
[mailbox]: ../docs/design/finding-jobs.md#49-the-job-search-mailbox
[launch]: ../docs/design/product-and-build.md#111-the-ui-stacks
[brief]: ../docs/design/product-and-build.md#19-the-build
[placepicker-10]: ../../../finds-you-jobs/docs/internal/place-picker.md#10-the-design-settled-2026-10-13
[placepicker-10.1]: ../../../finds-you-jobs/docs/internal/place-picker.md#101-this-doc-went-in-circles-and-why
[placepicker-10.4]: ../../../finds-you-jobs/docs/internal/place-picker.md#104-the-calls-this-section-takes
[s6]: #6-tests
[s7]: #7-tasks
[status]: ../../../finds-you-jobs/docs/internal/status.md
[talk]: ../talk.md
[ui-4.2]: ui.md#42-onboarding
[s10-consent]: 10-mail.md#54-consent
[ui-4.3]: ui.md#43-discover
[ui-5]: ui.md#5-states-every-screen-shows
[values-items]: ../VALUES.md#what-we-stand-for
[R4.29]: 04-onboarding.md#r4-29
[s18.1]: ../docs/design/README.md#181-decisions-the-maintainer-made
[build-flow]: ../agents/build-flow.md#the-flow-for-a-build-step
[personas]: ../docs/design/product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011
[R4.30]: 04-onboarding.md#r4-30
[R4.31]: 04-onboarding.md#r4-31
[s5.6]: #56-country-defaults
[regions-4.1]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-21-competitors-and-regions/README.md#41-what-a-form-and-a-candidate-expect
[cliaccounts]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-21-competitors-and-regions/cli-accounts.md
[R5.30]: 05-discovery.md#r5-30
[R5.37]: 05-discovery.md#r5-37
[R11.36]: 11-applier.md#r11-36
[R4.32]: 04-onboarding.md#r4-32
[R4.33]: 04-onboarding.md#r4-33
[R11.40]: 11-applier.md#r11-40
[R11.37]: 11-applier.md#r11-37
[05-5.7]: 05-discovery.md#57-the-boards-table
