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

## The old app: section names

- **Carried:** in `crates/docs/src/markdown.rs`, `SECTION_NOUNS` starts from the section names of `sidecar/app/resume_check.py`. In `crates/docs/src/check.rs`, `not_a_resume`, `flat` and `instructions` keep the rules of `resume_check.py`. 1 test text, the lease, comes from `sidecar/tests/app/test_resume_check.py`.
- **Source:** the old app, commit `b8d05a4`.
- **License:** AGPL-3.0, the same owner.
