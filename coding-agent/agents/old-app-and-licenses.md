# The old app, writing and licenses

Moved word for word from [`AGENTS.md`](../AGENTS.md). Read it before you read the old app, carry outside text or code, or write a spec or design doc.

## The old app

Read `~/dev/finds-you-jobs` (its latest release tag and `docs/internal/`) to learn what a feature does and which edge cases bit. Never modify it. Write fresh code and docs here. Carry prompt and playbook text only as a spec settles it, with a provenance line. No user data migrates.

## Sorting the old app's tests

The old app's tests are evidence. Sort each one:

| Kind | What you do |
|---|---|
| A product rule the user needs | A spec requirement and a fresh test |
| A useful example | Copy its input as a fixture, with a provenance line |
| A test of how the Python code was built | Leave it behind |
| A test that pins a known or suspected bug | A question in [`talk.md`](../talk.md) Open |

## Writing and licenses

- Mark every load-bearing position as a Constraint, a Requirement or a Decision.
- Write "never" and "we won't" only for a promise that protects the candidate ([design section 18](../docs/design/README.md#18-decisions-made)).
- v0.1 is the complete app, kept lean. Never scope it as a proof of concept.
- Core is AGPL-3.0-only. Carried material keeps its notices. Translated code records what was taken, with an exact pin, beside the code and in `THIRD_PARTY_NOTICES.md`.
