# findsyoujobs

The old app `finds-you-jobs`, rebuilt from scratch. A single-user desktop app that does a job seeker's application work: it finds jobs, scores them, tailors the resume and cover letter, applies, asks for referrals on LinkedIn, and tracks everything. It runs on the user's machine, with no telemetry. v0.1.0 uses the user's own LLM key and needs no server of ours. v0.1.1 adds a server we host for phone sync and a managed version.

The shipping app today is the old app, [`finds-you-jobs`](https://github.com/SrinivasRavi/finds-you-jobs). This repo replaces it once it matches or beats it on the comparison table in [design section 19.2](coding-agent/docs/design/product-and-build.md#192-budgets-and-the-done-bar).

- Why: [`coding-agent/VALUES.md`](coding-agent/VALUES.md)
- Where it's going, version by version: [`coding-agent/docs/dream.md`](coding-agent/docs/dream.md)
- What and how: [`coding-agent/docs/design/README.md`](coding-agent/docs/design/README.md)
- The build, step by step: [`coding-agent/specs/`](coding-agent/specs/README.md)
- How agents work here: [`coding-agent/AGENTS.md`](coding-agent/AGENTS.md)

The experiments, the submit ledger and the docs this repo replaced live in the private lab repo, `findsyoujobs/findsyoujobs-lab`. The design docs link each piece of proof there by URL.

License: AGPL-3.0-only ([`LICENSE`](LICENSE)).
