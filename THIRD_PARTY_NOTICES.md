# Third-party notices

Core is AGPL-3.0-only. This file records carried material, with its license and exact pin.

## pstack: the `unslop` skill

- **Carried:** the rules in `.claude/skills/unslop/SKILL.md`, down to the heading "Project rules for findsyoujobs". The text below that heading is ours.
- **Source:** [michael-denyer/pstack-claude](https://github.com/michael-denyer/pstack-claude), plugin version 0.9.108, commit `47c6f8020ad3a4dc533f220eb362a144bfac2153`.
- **License:** MIT, copyright 2026 Lauren Tan and 2026 Michael Denyer. The full text is in `.claude/skills/unslop/LICENSE`.

## The app's 2 fonts

- **Carried:** Plus Jakarta Sans, from `@fontsource/plus-jakarta-sans` 5.3.1, and Fredoka, from `@fontsource/fredoka` 5.3.1. The built app holds their `.woff2` and `.woff` files unchanged.
- **Source:** [tokotype/PlusJakartaSans](https://github.com/tokotype/PlusJakartaSans) and [hafontia/Fredoka-One](https://github.com/hafontia/Fredoka-One), both packaged by [Fontsource](https://fontsource.org).
- **License:** SIL Open Font License 1.1, copyright 2020 The Plus Jakarta Sans Project Authors and 2016 The Fredoka Project Authors. The full text is in each package's `LICENSE` file.

## The old app: Casey's prompt

- **Carried:** in `crates/core/src/agent/system.md`, the reply of 1 JSON object with its message and its 1 call, the limit of 8 calls, and the rules on spending, on invented facts and on interviews. They come from `SYSTEM` in `sidecar/app/chat/agent.py`, rewritten for the actions of this app.
- **Source:** the old app, commit `de98914`.
- **License:** AGPL-3.0, the same owner.

## The old app: section names

- **Carried:** in `crates/docs/src/markdown.rs`, `SECTION_NOUNS` starts from the section names of `sidecar/app/resume_check.py`. In `crates/docs/src/check.rs`, `not_a_resume`, `flat` and `instructions` keep the rules of `resume_check.py`. 1 test text, the lease, comes from `sidecar/tests/app/test_resume_check.py`.
- **Source:** the old app, commit `b8d05a4`.
- **License:** AGPL-3.0, the same owner.

## The old app: the registry of job boards

- **Carried:** in `crates/store/migrations/0018_registry.sql`, 282 of the 315 boards in `sidecar/modules/scraper/registry/portals-all.toml`. They are the Greenhouse, Ashby and Lever rows. On 2026-12-25 we read each of the 315 boards once. We left out those that were closed or listed 0 jobs, and took each name from the board, without words such as "Careers" and "Inc.". We wrote the names of HighLevel, Veeva and ION Group by hand.
- **Ours:** the 74 boards of the other 8 kinds. We found each one by reading the company's public board on 2026-12-25.
- **Source:** the old app at `v0.5.9-beta`, commit `401abc5`.
- **License:** AGPL-3.0, the same owner.

## career-ops: the scoring prompt

- **Carried:** in `crates/core/src/scoring/score.md`, the rules on evidence and gaps, the location conflict check, the score bands and the level change. They come through the old app's `sidecar/modules/scorer/score-job-skill.md` at `v0.5.9-beta`, rewritten in our words. The 2-pass match table, its 5 importance bands and 3 kinds of basis, the work authorization states and the rule on text aimed at an AI follow the later version of `modes/oferta.md` at commit `46fb5ac`.
- **Source:** [santifer/career-ops](https://github.com/santifer/career-ops), `modes/oferta.md` and `modes/_shared.md`, commit `8369b40`.
- **License:** MIT, copyright 2026 Santiago Fernández de Valderrama. The full text is in `crates/core/src/scoring/career-ops-LICENSE`.

## GeoNames: the places

- **Carried:** `cities.tsv.gz`, `aliases.tsv.gz`, `admin1.tsv.gz` and `countries.tsv` in `crates/core/data`, cut from the GeoNames dumps. `crates/core/data/PROVENANCE.md` says what each holds and what we changed.
- **Source:** [GeoNames](https://www.geonames.org).
- **License:** [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

## O\*NET: the job titles

- **Carried:** in `titles.tsv.gz` in `crates/core/data`, the titles of `Alternate Titles.txt` without the parts in brackets. The file also has titles from public job postings, and `crates/core/data/PROVENANCE.md` says why they need no license.
- **Source:** the [O\*NET 30.0 Database](https://www.onetcenter.org/database.html) by the U.S. Department of Labor, Employment and Training Administration (USDOL/ETA). O\*NET is a trademark of USDOL/ETA. We changed the data, and USDOL/ETA has not approved, endorsed or tested the change.
- **License:** [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

## Unicode CLDR: the names of the countries

- **Carried:** `country_names.tsv` in `crates/core/data`, the names of the countries in 13 languages.
- **Source:** the [Unicode Common Locale Data Repository](https://cldr.unicode.org), release 48.
- **License:** [Unicode License v3](https://www.unicode.org/license.txt), copyright 1991-2026 Unicode, Inc. The full text is in `crates/core/data/unicode-LICENSE`.

## The old app: the place picker

- **Carried:** `crates/core/src/places.rs` keeps the ranking of `sidecar/modules/geo/suggest.py`. `areas.tsv` and `names.tsv` start from `sidecar/modules/geo/regions.py`.
- **Source:** the old app, commit `da25ac6`.
- **License:** AGPL-3.0, the same owner.
