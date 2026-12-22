# Third-party notices

Core is AGPL-3.0-only. This file records carried material, with its license and exact pin.

## pstack: the `unslop` skill

- **Carried:** the rules in `.claude/skills/unslop/SKILL.md`, down to the heading "Project rules for findsyoujobs". The text below that heading is ours.
- **Source:** [michael-denyer/pstack-claude](https://github.com/michael-denyer/pstack-claude), plugin version 0.9.108, commit `47c6f8020ad3a4dc533f220eb362a144bfac2153`.
- **License:** MIT, copyright 2026 Lauren Tan and 2026 Michael Denyer. The full text is in `.claude/skills/unslop/LICENSE`.

## K-Dense Scientific Agent Skills: the `scientific-critical-thinking` skill

- **Carried:** `.claude/skills/scientific-critical-thinking/`, `SKILL.md` and `references/`, unchanged. The hook `.claude/hooks/research_gate.py` is ours. It loads the skill before the first read or write of `submit-methods.md` in a session.
- **Source:** [K-Dense-AI/scientific-agent-skills](https://github.com/K-Dense-AI/scientific-agent-skills), skill version 1.5, commit `4c84072e38c381581b8217a314211d24cc20a4d3`.
- **License:** MIT, copyright 2025 K-Dense Inc. The full text is in `.claude/skills/scientific-critical-thinking/LICENSE`.
