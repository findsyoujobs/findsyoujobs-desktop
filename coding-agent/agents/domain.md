# Domain docs

How the engineering skills read this repo's domain docs.

## Before exploring, read these

- **`coding-agent/docs/design/README.md` section 22**: the project's terms. 1 context, so 1 glossary.
- **`coding-agent/adr/`**: the ADRs that touch the area you work in.

If a file doesn't exist yet, proceed silently. The coordinator creates each one when the first term or decision lands.

## Where things go

- **Every architecture decision gets an ADR**, in `coding-agent/adr/`, numbered `0001-slug.md`. This repo records all of them, not only the rare, hard-to-reverse ones. Use Matt's ADR format.
- **Terms** go in `coding-agent/docs/design/README.md` section 22.
- **Open questions and live discussion** go in `coding-agent/talk.md`. Once an item is confirmed, move it to an ADR, the glossary, a spec, a design doc or code, and delete it from `talk.md`.
- **Rejected features** go in `coding-agent/out-of-scope/`, 1 file per concept.

## Use the glossary's vocabulary

When your output names a domain concept (an issue title, a test name, a hypothesis), use the glossary's term. Never drift to a synonym the glossary lists under _Avoid_.

## Flag ADR conflicts

If your output contradicts an ADR, say so, and say why it's worth reopening.
