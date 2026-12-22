# Design rules: architecture, UI and phone

Moved word for word from [`AGENTS.md`](../AGENTS.md). Read it before a technical choice, an ADR, or a UI or phone change.

## Architecture stays open

- Every technical choice is open. [Design section 18.2](../docs/design/README.md#182-open-areas-and-the-options-in-each) lists each area's options side by side, with a Lean in percent per option, until the maintainer decides.
- Per area, compare every candidate against what the spec demands, with measurements. Pick only after the comparison.
- The design stays divergent: each option with its measurements, side by side. Converge only when the maintainer asks.
- If code can answer a design question, `prototype` it, then delete the prototype.
- After a slice works, run `/improve-codebase-architecture`.
- Every architecture decision gets an ADR in `coding-agent/adr/`, with its evidence and the options it beat.

## UI and phone

- **UI.** Build it fresh from the Daylight design: 2a light by default, 2b dark ([`specs/ui.md`](../specs/ui.md)). The design export is in `coding-agent/design/`. Port no code from the old app's frontend, and import no design files into the app.
- **Phone.** The phone records decisions. The desktop does the work and stays the only source of truth ([`specs/14-mobile.md`](../specs/14-mobile.md)).
