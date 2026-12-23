# Design rules: architecture, UI and phone

Read this file before a technical choice, an ADR, or a UI or phone change.

## Architecture

- [ADR 0001](../adr/0001-desktop-stack.md) decided the stack: a Rust core in a Tauri 2 app, driving headless Chrome over CDP on a profile of the app's own.
- Each new architecture decision gets an ADR in `coding-agent/adr/`, with its evidence and the options it beat.
- If code can answer a design question, build a prototype first, then delete the prototype.
- The project's terms are in [design section 22](../docs/design/README.md#22-terms). Every issue title and test name uses them.

## UI and phone

- **UI.** Build it fresh from the Daylight design: 2a light by default, 2b dark ([`specs/ui.md`](../specs/ui.md)). Each screen's design is the Claude Design canvas that [the build flow](build-flow.md#screens) links. Port no code from the old app's frontend, and import no design files into the app.
- **Phone.** The phone records decisions. The desktop does the work and stays the only source of truth ([`specs/14-mobile.md`](../specs/14-mobile.md)).
