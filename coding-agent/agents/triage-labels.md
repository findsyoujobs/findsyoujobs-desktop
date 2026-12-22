# Triage labels

The skills speak in terms of 5 triage roles. This repo uses Matt Pocock's default label for each.

| Label in mattpocock/skills | Label in our tracker | Meaning |
|---|---|---|
| `needs-triage` | `needs-triage` | The maintainer or a grilling session needs to evaluate this issue |
| `needs-info` | `needs-info` | Waits on the maintainer's answer to a `talk.md` Open item, named in the issue |
| `ready-for-agent` | `ready-for-agent` | Fully specified, ready for an AFK agent |
| `ready-for-human` | `ready-for-human` | Needs the maintainer's hands: a secret, an account, a live run on their accounts |
| `wontfix` | `wontfix` | Will not be actioned. The reason lives in `coding-agent/out-of-scope/` |

Category labels: `bug` and `enhancement`. Other labels: `step-01` to `step-14` (the build step), `v0.1` to `v0.3` (the version), `spike` (a measurement before the code that depends on it) and `accessibility`. A task deferred past its step has no label of its own: its title starts with "Deferred:" and its body names the trigger.

The board's columns show where a task is. The triage label shows who acts next. A card moves to Ready only with `ready-for-agent`.
